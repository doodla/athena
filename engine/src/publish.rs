//! The only way out. Every push and every write to GitHub goes through `Publisher::send`, which scans first.

use crate::config::Owner;
use crate::git::{self, Git, remote_commit};
use crate::home::{Home, write_atomic};
use crate::outage;
use anyhow::{Context, Result, bail};
use serde::Deserialize;
use serde_json::Value;
use std::fmt;
use std::io::Write;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const WITHHELD: &str = "[withheld]";

pub struct Publisher {
    url: String,
    never_publish: Vec<String>,
    scanner: Option<PathBuf>,
    scanner_settings: PathBuf,
}

pub enum Outgoing<'a> {
    /// Push `commit` to `branch`. What `public` contains is known to be on the remote already; everything else in the
    /// commit's history is scanned.
    Push {
        git: &'a Git,
        commit: &'a str,
        public: Option<&'a str>,
        branch: &'a str,
        force: bool,
    },
    DeleteBranch {
        git: &'a Git,
        branch: &'a str,
    },
    /// A write through GitHub's REST API.
    GitHub {
        method: &'a str,
        path: &'a str,
        body: Value,
    },
}

/// Something that must not leave this machine. It says where, never what.
#[derive(Debug)]
pub struct Leak(pub Vec<String>);

impl fmt::Display for Leak {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "not published, because of {}", self.0.join("; "))
    }
}
impl std::error::Error for Leak {}

/// One line of text and where it stands.
pub struct Line {
    place: String,
    text: String,
}

pub fn lines(place: &str, text: &str) -> Vec<Line> {
    text.lines().map(|text| Line { place: place.to_owned(), text: text.to_owned() }).collect()
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Found {
    #[serde(rename = "RuleID")]
    rule: String,
    start_line: usize,
    /// Never to be printed or kept.
    #[serde(default)]
    secret: String,
}

/// The scanner's settings are its own rules and nothing else. Given by name, so that it looks for no other.
const SCANNER_SETTINGS: &str = "[extend]\nuseDefault = true\n";

impl Publisher {
    pub fn new(home: &Home, owner: &Owner) -> Result<Publisher> {
        let scanner_settings = home.0.join("gitleaks.toml");
        write_atomic(&scanner_settings, SCANNER_SETTINGS.as_bytes())?;
        let never_publish = owner.never_publish.iter().filter(|text| !text.trim().is_empty()).cloned().collect();
        Ok(Publisher { url: owner.repo.clone(), never_publish, scanner: owner.scanner()?, scanner_settings })
    }

    pub fn send(&self, outgoing: Outgoing) -> Result<Value> {
        match outgoing {
            Outgoing::Push { git, commit, public, branch, force } => {
                let mut text = lines("the branch name", branch);
                text.extend(added_by(git, commit, public)?);
                self.refuse_leaks(&text)?;
                let refspec = format!("{}{commit}:refs/heads/{branch}", if force { "+" } else { "" });
                git::patiently(&self.url, || {
                    let pushed = git.push(&self.url, &refspec);
                    // What the remote holds afterwards is what counts: some proxies report errors for pushes that worked.
                    if remote_commit(&self.url, branch)?.as_deref() == Some(commit) {
                        return Ok(Value::Null);
                    }
                    pushed?;
                    bail!("git push to {branch} reported no error, but the branch does not hold {commit}")
                })
            }
            Outgoing::DeleteBranch { git, branch } => {
                self.refuse_leaks(&lines("the branch name", branch))?;
                if remote_commit(&self.url, branch)?.is_some() {
                    git.push(&self.url, &format!(":refs/heads/{branch}"))?;
                }
                Ok(Value::Null)
            }
            Outgoing::GitHub { method, path, body } => {
                let mut text = lines("the address", path);
                collect_text(&body, "the text for GitHub", &mut text);
                self.refuse_leaks(&text)?;
                github(&["--method", method, path, "--input", "-"], &body.to_string())
            }
        }
    }

    fn refuse_leaks(&self, text: &[Line]) -> Result<()> {
        let leaks = self.scan(text)?;
        if leaks.is_empty() { Ok(()) } else { Err(Leak(leaks).into()) }
    }

    /// Where the text holds a secret or a string the user never wants published.
    pub fn scan(&self, text: &[Line]) -> Result<Vec<String>> {
        let whole: String = text.iter().map(|line| format!("{}\n", line.text)).collect();
        let place = |number: usize| text.get(number).map_or("the text", |line| line.place.as_str());
        let mut leaks = Vec::new();
        for found in self.private_strings(&whole) {
            let number = whole[..found.start].matches('\n').count();
            leaks.push(format!("a private string (never_publish in owner.toml) in {}", place(number)));
        }
        if let Some(scanner) = &self.scanner {
            for found in self.run_scanner(scanner, &whole)? {
                leaks.push(format!(
                    "what looks like a secret ({}) in {}",
                    found.rule,
                    place(found.start_line.max(1) - 1)
                ));
            }
        }
        leaks.sort();
        leaks.dedup();
        Ok(leaks)
    }

    /// Where the text holds strings of `never_publish`, in upper or lower case, from the first to the last. Places that
    /// overlap are one.
    fn private_strings(&self, text: &str) -> Vec<Range<usize>> {
        let (folded, origins) = fold(text);
        let mut found: Vec<Range<usize>> = Vec::new();
        for private in &self.never_publish {
            let private = fold(private).0;
            for (at, _) in folded.match_indices(&private) {
                found.push(origins[at].start..origins[at + private.len() - 1].end);
            }
        }
        found.sort_by_key(|place| place.start);
        found.dedup_by(|next, last| {
            let overlap = next.start < last.end;
            if overlap {
                last.end = last.end.max(next.end);
            }
            overlap
        });
        found
    }

    /// The text with private strings and secrets taken out.
    pub fn withhold(&self, text: &str) -> Result<String> {
        let mut text = text.to_owned();
        for place in self.private_strings(&text).into_iter().rev() {
            text.replace_range(place, WITHHELD);
        }
        if let Some(scanner) = &self.scanner {
            for found in self.run_scanner(scanner, &text)?.iter().filter(|found| !found.secret.is_empty()) {
                text = text.replace(&found.secret, WITHHELD);
            }
        }
        // A secret that is still found, perhaps because it was encoded, takes the whole text with it.
        Ok(if self.scan(&lines("", &text))?.is_empty() { text } else { WITHHELD.into() })
    }

    fn run_scanner(&self, scanner: &Path, text: &str) -> Result<Vec<Found>> {
        let mut child = Command::new(scanner)
            .args(["stdin", "--no-banner", "--ignore-gitleaks-allow", "--log-level", "error"])
            .args(["--report-format", "json", "--report-path", "-", "--config"])
            .arg(&self.scanner_settings)
            // Away from the repository, where a .gitleaksignore could lie.
            .current_dir("/")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .with_context(|| format!("cannot run the secret scanner {}", scanner.display()))?;
        let mut stdin = child.stdin.take().expect("piped");
        let output = std::thread::scope(|scope| {
            // A scanner that stops reading early shows in its exit code.
            scope.spawn(move || drop(stdin.write_all(text.as_bytes())));
            child.wait_with_output()
        })?;
        let report: Option<Vec<Found>> = serde_json::from_slice(&output.stdout).ok();
        match (output.status.code(), report) {
            (Some(0), found) => Ok(found.unwrap_or_default()),
            (Some(_), Some(found)) if !found.is_empty() => Ok(found),
            (code, _) => bail!(
                "the secret scanner failed ({}), so nothing was published: {}",
                code.map_or("killed".into(), |code| format!("exit {code}")),
                String::from_utf8_lossy(&output.stderr).trim()
            ),
        }
    }
}

/// The text with the difference between upper and lower case taken out, and for each of its bytes the place of the
/// character it came from. By way of upper case, because some letters have two lower-case forms.
fn fold(text: &str) -> (String, Vec<Range<usize>>) {
    let (mut folded, mut origins) = (String::with_capacity(text.len()), Vec::with_capacity(text.len()));
    for (at, letter) in text.char_indices() {
        folded.extend(letter.to_uppercase().flat_map(char::to_lowercase));
        origins.resize(folded.len(), at..at + letter.len_utf8());
    }
    (folded, origins)
}

/// Every line, file name and message that the commits not in `public` add.
pub fn added_by(git: &Git, commit: &str, public: Option<&str>) -> Result<Vec<Line>> {
    let mut list = vec!["rev-list", commit];
    if let Some(public) = public {
        list.extend(["--not", public]);
    }
    let mut text = Vec::new();
    for commit in git.run(&list)?.lines() {
        let about = git.run(&["show", "-s", "--format=%an%n%ae%n%cn%n%ce%n%B", commit])?;
        text.extend(lines("the commit message", &about));
        // -m: a merge is compared with each of its parents, so nothing added in the merge itself is missed.
        let compare = ["diff-tree", "-m", "-r", "--root", "--no-renames", "--no-commit-id"];
        for name in git.names(&[&compare[..], &["--name-only", "-z", commit]].concat())? {
            text.extend(lines(&format!("the file name {name}"), &name));
        }
        let patch = ["-p", "--text", "--no-ext-diff", "--no-textconv", "-U0", commit];
        text.extend(added_lines(&git.run(&[&compare[..], &patch].concat())?));
    }
    Ok(text)
}

/// Reads a diff without context lines. Lines are counted, so that no content can pass for a header.
fn added_lines(diff: &str) -> Vec<Line> {
    let mut text = Vec::new();
    let (mut path, mut number, mut left) = (String::new(), 0, 0);
    for line in diff.split('\n') {
        if left > 0 {
            if line.starts_with('\\') {
                continue; // "\ No newline at end of file"
            }
            left -= 1;
            if let Some(added) = line.strip_prefix('+') {
                text.push(Line { place: format!("{path}, line {number}"), text: added.to_owned() });
                number += 1;
            }
        } else if let Some(name) = line.strip_prefix("+++ ") {
            // Only to say where a line stands. Names are scanned from a list of their own.
            let name = name.trim_matches(['"', '\t']);
            path = name.strip_prefix("b/").unwrap_or(name).to_owned();
        } else if let Some(header) = line.strip_prefix("@@ -") {
            let mut counts = header.split([' ', '+', '@']).filter(|part| !part.is_empty()).map(range);
            let (removed, added) = (counts.next().unwrap_or((0, 0)), counts.next().unwrap_or((0, 0)));
            number = added.0;
            left = removed.1 + added.1;
        }
    }
    text
}

/// "12,3" starts at 12 and is 3 long; "12" is 1 long.
fn range(text: &str) -> (usize, usize) {
    let (start, length) = text.split_once(',').unwrap_or((text, "1"));
    (start.parse().unwrap_or(0), length.parse().unwrap_or(0))
}

fn collect_text(value: &Value, place: &str, text: &mut Vec<Line>) {
    match value {
        Value::String(string) => text.extend(lines(place, string)),
        Value::Array(values) => values.iter().for_each(|value| collect_text(value, place, text)),
        Value::Object(fields) => {
            for (name, value) in fields {
                collect_text(value, &format!("the {name} for GitHub"), text);
            }
        }
        _ => (),
    }
}

/// Reads from GitHub. Writing is `Publisher::send`.
pub fn github_read(path: &str) -> Result<Value> {
    git::patiently("https://", || github(&["--method", "GET", path], ""))
}

/// Runs `gh api`. The answer is JSON, or text for logs.
fn github(args: &[&str], input: &str) -> Result<Value> {
    let mut child = Command::new("gh")
        .arg("api")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("cannot run gh, which the github host needs")?;
    let mut stdin = child.stdin.take().expect("piped");
    stdin.write_all(input.as_bytes()).context("cannot hand the request to gh")?;
    drop(stdin);
    let output = child.wait_with_output()?;
    let text = String::from_utf8_lossy(&output.stdout);
    if !output.status.success() {
        let errors = String::from_utf8_lossy(&output.stderr);
        let message = format!("gh api {} failed: {} {}", args.join(" "), errors.trim(), text.trim());
        return Err(outage::remote_error(&errors, message));
    }
    Ok(serde_json::from_str(&text).unwrap_or_else(|_| Value::String(text.into_owned())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{self, commit_file};
    use serde_json::json;

    fn publisher(url: &str) -> Publisher {
        let settings = testing::temp("scanner").join("gitleaks.toml");
        std::fs::write(&settings, SCANNER_SETTINGS).unwrap();
        let never_publish = vec!["ann@home.example".into()];
        Publisher { url: url.into(), never_publish, scanner: testing::gitleaks(), scanner_settings: settings }
    }

    /// Put together here so that no scanner takes this file for a leak.
    fn fake_key() -> String {
        ["AKIA", "Z7QK3MPLX4NV2RTB"].concat()
    }

    #[test]
    fn a_private_string_is_found_wherever_it_hides() {
        let dir = testing::temp("private");
        let (git, start) = testing::mirror(&dir);
        let url = dir.join("remote.git").display().to_string();
        let publisher = publisher(&url);
        let push = |commit: &str, branch: &str| {
            publisher.send(Outgoing::Push { git: &git, commit, public: Some(&start), branch, force: true })
        };
        let in_text = commit_file(&git, &start, "a.txt", "1\n2\nwrite to ann@home.example");
        let in_name = commit_file(&git, &start, "ann@home.example.txt", "x");
        std::fs::create_dir_all(git.dir.with_extension("work").join("ann@home.example b")).unwrap();
        let in_odd_name = commit_file(&git, &start, "ann@home.example b/x.txt", "x");
        let in_capitals = commit_file(&git, &start, "a.txt", "write to Ann@Home.EXAMPLE");
        let in_binary = commit_file(&git, &start, "a.bin", "\0\0ann@home.example\0");
        let clean = commit_file(&git, &start, "a.txt", "++ nothing here\n-- at all\n");
        let message = git.commit_tree(&git.tree(&clean).unwrap(), &[&start], "for ann@home.example").unwrap();
        let removed_again = commit_file(&git, &in_text, "a.txt", "gone");
        for (commit, place) in [
            (&in_text, "a.txt, line 3"),
            (&in_name, "the file name ann@home.example.txt"),
            (&in_odd_name, "the file name ann@home.example b/x.txt"),
            (&in_capitals, "a.txt, line 1"),
            (&in_binary, "a.bin, line 1"),
            (&message, "the commit message"),
            (&removed_again, "a.txt, line 3"),
        ] {
            let error = push(commit, "small/x").unwrap_err();
            let leak = error.downcast_ref::<Leak>().unwrap_or_else(|| panic!("{error:#}"));
            assert!(leak.0.iter().any(|leak| leak.ends_with(place)), "{leak} should name {place}");
        }
        assert!(push(&clean, "small/ann@home.example").unwrap_err().is::<Leak>());
        assert_eq!(remote_commit(&url, "small/x").unwrap(), None, "nothing got out");
        push(&clean, "small/x").unwrap();
        assert_eq!(remote_commit(&url, "small/x").unwrap(), Some(clean));
        publisher.send(Outgoing::DeleteBranch { git: &git, branch: "small/x" }).unwrap();
        assert_eq!(remote_commit(&url, "small/x").unwrap(), None);
        let body = json!({"title": "t", "body": "see\nann@home.example"});
        let error = publisher.send(Outgoing::GitHub { method: "POST", path: "repos/o/r/pulls", body }).unwrap_err();
        assert_eq!(error.downcast::<Leak>().unwrap().0.len(), 1);
    }

    #[test]
    fn private_strings_are_withheld_in_upper_and_lower_case() {
        let mut publisher = Publisher { scanner: None, ..publisher("unused") };
        publisher.never_publish = ["Jörg Strauß", "home.example", "ann@home", "ΟΔΟΣ"].map(str::to_owned).into();
        for (text, left) in [
            ("İ ask JÖRG STRAUSS or jörg strauß!", "İ ask [withheld] or [withheld]!"),
            ("to ANN@Home.Example now", "to [withheld] now"),
            ("οδος 1, οδοσ 2", "[withheld] 1, [withheld] 2"),
            ("Nothing Private", "Nothing Private"),
        ] {
            assert_eq!(publisher.withhold(text).unwrap(), left);
            assert_eq!(publisher.scan(&lines("t", text)).unwrap().is_empty(), text == left, "{text}");
        }
    }

    #[test]
    fn a_secret_is_found_and_cannot_be_excused_from_inside_the_repository() {
        if testing::gitleaks().is_none() {
            return eprintln!("not checked: gitleaks is not installed");
        }
        let publisher = publisher("unused");
        let line = format!("key = \"{}\" # gitleaks:allow", fake_key());
        let leaks =
            publisher.scan(&[lines("a", "fine"), lines("b", &line)].into_iter().flatten().collect::<Vec<_>>()).unwrap();
        assert_eq!(leaks, ["what looks like a secret (aws-access-token) in b"]);
        assert_eq!(publisher.withhold(&line).unwrap(), "key = \"[withheld]\" # gitleaks:allow");
        let binary = format!("\0\u{1}ELF\0{}\0", fake_key());
        assert_eq!(publisher.scan(&lines("c", &binary)).unwrap().len(), 1);
        assert_eq!(publisher.withhold("ask ann@home.example now").unwrap(), "ask [withheld] now");
    }

    #[test]
    fn a_scanner_that_fails_lets_nothing_through() {
        let broken = Publisher { scanner: Some("/bin/false".into()), ..publisher("unused") };
        let error = broken.scan(&lines("a", "fine")).unwrap_err();
        assert!(error.to_string().contains("scanner failed"), "{error}");
    }

    #[test]
    fn content_cannot_pass_for_a_diff_header() {
        let diff = "diff --git a/x b/x\n--- a/x\n+++ b/x\n@@ -1 +1,2 @@\n--- a/q\n+++ b/q\n+two\n";
        let found: Vec<_> = added_lines(diff).into_iter().map(|line| format!("{}|{}", line.place, line.text)).collect();
        assert_eq!(found, ["x, line 1|++ b/q", "x, line 2|two"]);
    }
}
