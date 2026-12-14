//! `xtask spec-gate` (decision D192): a pushed commit that changes BRIEF.md or docs/spec.toml is refused when a
//! BRIEF.md heading or dated addendum has no docs/spec.toml requirement, and the refusal names each one. A
//! push that touches neither file is skipped.
//!
//! Every test builds a temporary git repository that holds copies of the real BRIEF.md and docs/spec.toml,
//! commits edits to them, and runs the built `xtask` binary there. The binary runs the real coverage tests of
//! `xtask/tests/spec.rs` on the two files as committed, so there is no stand-in for the rule under test.

use std::collections::BTreeSet;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const ZERO: &str = "0000000000000000000000000000000000000000";

fn real_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf()
}

/// A git command in `dir` that reads no global or system configuration and no inherited repository
/// variables, with a fixed identity (the word `tester`, with no at-sign).
fn hermetic(program: &mut Command, dir: &Path) {
    program
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_AUTHOR_NAME", "tester")
        .env("GIT_AUTHOR_EMAIL", "tester")
        .env("GIT_COMMITTER_NAME", "tester")
        .env("GIT_COMMITTER_EMAIL", "tester");
    for var in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_INDEX_FILE",
        "GIT_CONFIG_COUNT",
        "GIT_CONFIG_PARAMETERS",
        "ATHENA_SPEC_ROOT",
    ] {
        program.env_remove(var);
    }
}

fn git(dir: &Path, args: &[&str]) -> String {
    let mut cmd = Command::new("git");
    hermetic(&mut cmd, dir);
    let out = cmd.args(args).output().unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// The result of one `spec-gate` run: its exit code and its standard output and error together.
struct Run {
    code: i32,
    text: String,
}

impl Run {
    /// The distinct `uncovered: ...` entries in the output (the summary repeats the test's own lines).
    fn uncovered(&self) -> BTreeSet<String> {
        self.text
            .lines()
            .map(str::trim)
            .filter(|l| l.starts_with("uncovered: "))
            .map(str::to_string)
            .collect()
    }
}

/// A temporary repository with the real BRIEF.md and docs/spec.toml committed as `base`.
struct Repo {
    dir: tempfile::TempDir,
    brief: String,
    spec: String,
    base: String,
}

impl Repo {
    fn new() -> Self {
        Self::with_spec(&std::fs::read_to_string(real_root().join("docs/spec.toml")).unwrap())
    }

    fn with_spec(spec: &str) -> Self {
        let dir = tempfile::tempdir().unwrap();
        git(dir.path(), &["init", "-q", "-b", "main"]);
        let brief = std::fs::read_to_string(real_root().join("BRIEF.md")).unwrap();
        let mut repo = Repo {
            dir,
            brief: brief.clone(),
            spec: spec.to_string(),
            base: String::new(),
        };
        repo.write("BRIEF.md", &brief);
        repo.write("docs/spec.toml", spec);
        repo.base = repo.commit("base");
        repo
    }

    fn path(&self) -> &Path {
        self.dir.path()
    }

    fn write(&self, path: &str, text: &str) {
        let file = self.path().join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }

    /// Commits everything and returns the new commit.
    fn commit(&self, message: &str) -> String {
        git(self.path(), &["add", "-A"]);
        git(self.path(), &["commit", "-q", "-m", message]);
        git(self.path(), &["rev-parse", "HEAD"])
    }

    /// Commits a BRIEF.md with `heading` (a `## ` line) and `body` appended.
    fn add_section(&self, heading: &str, body: &str) -> String {
        self.write(
            "BRIEF.md",
            &format!("{}\n## {heading}\n\n{body}\n", self.brief),
        );
        self.commit("add a section")
    }

    /// Commits a docs/spec.toml requirement (mechanism none) that sources `heading` and quotes `body`.
    fn cover_section(&self, heading: &str, body: &str) -> String {
        let entry = format!(
            "\n[[requirement]]\nid = \"GATE-PROBE-01\"\nmechanism = \"none\"\nowner = \"Athena\"\nmeasure = \"Shown by the spec-gate test; status: not shown\"\nstatement = \"The probe section states one plain thing.\"\nkind = \"requirement\"\nstatus = \"active\"\n[[requirement.source]]\nheading = \"{heading}\"\nquote = '''{body}'''\n"
        );
        self.write("docs/spec.toml", &format!("{}{entry}", self.spec));
        self.commit("cover the section")
    }

    /// Runs `xtask spec-gate <args>` in the repository, with `stdin` on its standard input.
    fn gate_with_input(&self, args: &[&str], stdin: &str) -> Run {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_xtask"));
        hermetic(&mut cmd, self.path());
        let mut child = cmd
            .arg("spec-gate")
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(stdin.as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        Run {
            code: out.status.code().unwrap_or(-1),
            text: format!(
                "{}\n{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            ),
        }
    }

    /// Runs `xtask spec-gate <old> <new>`, the form CI uses.
    fn gate(&self, old: &str, new: &str) -> Run {
        self.gate_with_input(&[old, new], "")
    }

    /// Runs the pre-push form with one line of git's input.
    fn gate_pre_push(&self, local: &str, remote: &str) -> Run {
        let line = format!("refs/heads/main {local} refs/heads/main {remote}\n");
        self.gate_with_input(&["--pre-push", "origin", "unused-url"], &line)
    }
}

const HEADING: &str = "Zeta pre-push probe";
const BODY: &str = "The probe section states one plain thing for the gate test.";
const ADDENDUM: &str = "2026-12-14: Zeta probe addendum";

#[test]
fn refuses_a_new_brief_heading_with_no_spec_entry() {
    let repo = Repo::new();
    let head = repo.add_section(HEADING, BODY);
    let run = repo.gate(&repo.base, &head);
    assert_eq!(run.code, 1, "{}", run.text);
    assert!(run.text.contains("spec-gate: refused"), "{}", run.text);
    assert!(
        run.text.contains(&format!("uncovered: heading {HEADING}")),
        "{}",
        run.text
    );
}

#[test]
fn refuses_a_new_dated_addendum_with_no_spec_entry() {
    let repo = Repo::new();
    let head = repo.add_section(ADDENDUM, BODY);
    let run = repo.gate(&repo.base, &head);
    assert_eq!(run.code, 1, "{}", run.text);
    assert!(
        run.text
            .contains(&format!("uncovered: addendum {ADDENDUM}")),
        "{}",
        run.text
    );
}

#[test]
fn the_refusal_names_only_the_uncovered_sections() {
    let repo = Repo::new();
    repo.write(
        "BRIEF.md",
        &format!(
            "{}\n## {HEADING}\n\n{BODY}\n\n## {ADDENDUM}\n\nAnother plain thing.\n",
            repo.brief
        ),
    );
    let head = repo.commit("two sections");
    let run = repo.gate(&repo.base, &head);
    assert_eq!(run.code, 1, "{}", run.text);
    let expected: BTreeSet<String> = [
        format!("uncovered: heading {HEADING}"),
        format!("uncovered: addendum {ADDENDUM}"),
    ]
    .into();
    assert_eq!(run.uncovered(), expected, "{}", run.text);
}

#[test]
fn passes_when_the_new_section_has_a_spec_entry_with_mechanism_none() {
    let repo = Repo::new();
    let uncovered = repo.add_section(HEADING, BODY);
    // The control: the same edit without the entry is refused.
    let control = repo.gate(&repo.base, &uncovered);
    assert_eq!(control.code, 1, "{}", control.text);
    let covered = repo.cover_section(HEADING, BODY);
    let run = repo.gate(&repo.base, &covered);
    assert_eq!(run.code, 0, "{}", run.text);
    assert!(run.text.contains("spec-gate: ok"), "{}", run.text);
    assert!(run.uncovered().is_empty(), "{}", run.text);
}

#[test]
fn skips_a_range_that_touches_neither_file() {
    // A docs/spec.toml that does not parse: only the spec test would notice.
    let repo = Repo::with_spec("this is [not toml");
    repo.write("README.md", "a note\n");
    let readme_only = repo.commit("a readme");
    let run = repo.gate(&repo.base, &readme_only);
    assert_eq!(run.code, 0, "{}", run.text);
    assert!(run.text.contains("spec-gate: skipped"), "{}", run.text);
    assert!(run.text.contains("BRIEF.md"), "{}", run.text);
    assert!(run.text.contains("docs/spec.toml"), "{}", run.text);
    assert!(!run.text.contains("spec-gate: ok"), "{}", run.text);
    assert!(
        !run.text.contains("test result"),
        "the spec test ran: {}",
        run.text
    );

    // The control: a one-byte change to BRIEF.md makes the same repository run the check, which fails.
    repo.write("BRIEF.md", &format!("{}\n", repo.brief));
    let touched = repo.commit("touch the brief");
    let control = repo.gate(&readme_only, &touched);
    assert_eq!(control.code, 1, "{}", control.text);
    assert!(
        control.text.contains("spec-gate: refused"),
        "{}",
        control.text
    );
}

#[test]
fn a_zero_old_sha_in_the_ci_form_runs_the_check() {
    let repo = Repo::with_spec("this is [not toml");
    repo.write("README.md", "a note\n");
    let head = repo.commit("a readme");
    let run = repo.gate(ZERO, &head);
    assert_eq!(run.code, 1, "{}", run.text);
    assert!(run.text.contains("spec-gate: refused"), "{}", run.text);
    // With a valid spec the same range passes.
    let good = Repo::new();
    let run = good.gate(ZERO, &good.base);
    assert_eq!(run.code, 0, "{}", run.text);
    assert!(run.text.contains("spec-gate: ok"), "{}", run.text);
}

#[test]
fn an_unknown_old_sha_runs_the_check() {
    let repo = Repo::with_spec("this is [not toml");
    repo.write("README.md", "a note\n");
    let head = repo.commit("a readme");
    let run = repo.gate("1111111111111111111111111111111111111111", &head);
    assert_eq!(run.code, 1, "{}", run.text);
    assert!(run.text.contains("spec-gate: refused"), "{}", run.text);
}

#[test]
fn the_pre_push_form_reads_ref_lines_from_stdin() {
    let repo = Repo::new();
    let head = repo.add_section(HEADING, BODY);
    // An update of an existing ref is diffed against the remote's commit.
    let run = repo.gate_pre_push(&head, &repo.base);
    assert_eq!(run.code, 1, "{}", run.text);
    assert!(
        run.text.contains(&format!("uncovered: heading {HEADING}")),
        "{}",
        run.text
    );
    // A delete (a zero local sha) is skipped.
    let run = repo.gate_pre_push(ZERO, &repo.base);
    assert_eq!(run.code, 0, "{}", run.text);
    assert!(run.text.contains("spec-gate: skipped"), "{}", run.text);
    // No lines at all is skipped.
    let run = repo.gate_with_input(&["--pre-push", "origin", "unused-url"], "");
    assert_eq!(run.code, 0, "{}", run.text);
    // A remote commit this repository does not have means the check runs.
    let run = repo.gate_pre_push(&head, "2222222222222222222222222222222222222222");
    assert_eq!(run.code, 1, "{}", run.text);
    // Update of a ref that touches neither file is skipped.
    repo.write("README.md", "a note\n");
    let readme = repo.commit("a readme");
    let run = repo.gate_pre_push(&readme, &head);
    assert_eq!(run.code, 0, "{}", run.text);
    assert!(run.text.contains("spec-gate: skipped"), "{}", run.text);
}

#[test]
fn a_new_branch_is_judged_by_the_commits_no_remote_ref_has() {
    let repo = Repo::with_spec("this is [not toml");
    repo.write("README.md", "a note\n");
    let readme = repo.commit("a readme");
    // With no remote-tracking ref every commit is new, and the base touches both files: the check runs.
    let run = repo.gate_pre_push(&readme, ZERO);
    assert_eq!(run.code, 1, "{}", run.text);
    // Once a remote-tracking ref has the base, only the README commit is new: skipped.
    git(
        repo.path(),
        &["update-ref", "refs/remotes/origin/main", &repo.base],
    );
    let run = repo.gate_pre_push(&readme, ZERO);
    assert_eq!(run.code, 0, "{}", run.text);
    assert!(run.text.contains("spec-gate: skipped"), "{}", run.text);
}

#[test]
fn a_range_form_with_the_wrong_number_of_arguments_is_a_usage_error() {
    let repo = Repo::new();
    let run = repo.gate_with_input(&["only-one"], "");
    assert_eq!(run.code, 1, "{}", run.text);
    assert!(run.text.contains("spec-gate <old> <new>"), "{}", run.text);
}
