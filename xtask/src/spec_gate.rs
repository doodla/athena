//! `spec-gate`: refuses a push whose commit changes `BRIEF.md` or `docs/spec.toml` and leaves a BRIEF.md
//! heading or dated addendum with no `docs/spec.toml` requirement (decision D192).
//!
//! `xtask setup` installs it as a git pre-push hook (`hook_script`), and CI on main runs it with the base and
//! head of the push. For each pushed ref it asks git which paths the push changes. When neither file is
//! among them it prints a skip line and exits 0. Otherwise it writes both files as they are at the pushed
//! commit (not the working tree) to a temporary directory and runs the two coverage tests of
//! `xtask/tests/spec.rs` with `ATHENA_SPEC_ROOT` pointing at it, so the coverage rule lives in one place.
//! The test prints one `uncovered: <heading|addendum> <name>` line per gap, and this command repeats them.
//!
//! It reads only git objects, writes only a temporary directory, and never contacts a remote.

use anyhow::{Context, Result, anyhow, bail};
use std::collections::BTreeSet;
use std::path::Path;
use std::process::{Command, Stdio};

pub const USAGE: &str = "cargo run -p xtask -- spec-gate <old> <new>\n       \
     cargo run -p xtask -- spec-gate --pre-push <remote> <url>\n       \
     refuses a pushed commit that changes BRIEF.md or docs/spec.toml and leaves a BRIEF.md heading or addendum with no docs/spec.toml entry, and names each; a push that touches neither file is skipped. <old> and <new> are the base and head of a push (CI); --pre-push reads git's pre-push lines from stdin (the hook setup installs)";

/// The two files whose change makes the coverage check run.
const SPEC_FILES: [&str; 2] = ["BRIEF.md", "docs/spec.toml"];

/// The coverage tests of `xtask/tests/spec.rs` that spec-gate runs, by exact name.
const COVERAGE_TESTS: [&str; 2] = [
    "the_real_spec_passes",
    "the_real_spec_covers_every_heading_and_addendum_of_the_brief",
];

/// The second line of the generated hook. Setup replaces a pre-push hook that carries it (a moved workspace)
/// and leaves any other pre-push hook alone unless `--force`.
pub const HOOK_MARKER: &str = "# athena-spec-gate: written by `cargo run -p xtask -- setup` (D192)";

/// The text that starts each uncovered line of the coverage test's failure message.
const UNCOVERED_PREFIX: &str = "uncovered: ";

const SKIPPED: &str = "spec-gate: skipped, no pushed commit touches BRIEF.md or docs/spec.toml";

/// Whether `paths` (exact repository paths) include `BRIEF.md` or `docs/spec.toml`.
pub fn touches_spec(paths: &[String]) -> bool {
    paths.iter().any(|p| SPEC_FILES.contains(&p.as_str()))
}

/// The paths in `git ... -z` output: NUL-separated, so a path is never quoted or split.
pub fn parse_name_list(text: &str) -> Vec<String> {
    text.split('\0')
        .map(|p| p.trim_matches('\n'))
        .filter(|p| !p.is_empty())
        .map(str::to_string)
        .collect()
}

/// Whether `sha` is git's all-zero object name, which stands for "no such commit".
pub fn is_zero_sha(sha: &str) -> bool {
    !sha.is_empty() && sha.bytes().all(|b| b == b'0')
}

/// One line of git's pre-push input: what the local ref points at and what the remote ref pointed at.
#[derive(Debug, PartialEq, Eq)]
pub struct PushedRef {
    pub local_sha: String,
    pub remote_sha: String,
}

/// The pushed refs in git's pre-push input, one `<local ref> <local sha> <remote ref> <remote sha>` per line.
/// A blank line, a line without four fields and a delete (a zero local sha) are left out.
pub fn parse_pushed_refs(stdin: &str) -> Vec<PushedRef> {
    stdin
        .lines()
        .filter_map(|line| {
            let fields: Vec<&str> = line.split_whitespace().collect();
            let [_, local_sha, _, remote_sha] = fields.as_slice() else {
                return None;
            };
            (!is_zero_sha(local_sha)).then(|| PushedRef {
                local_sha: (*local_sha).to_string(),
                remote_sha: (*remote_sha).to_string(),
            })
        })
        .collect()
}

/// The `heading <name>` or `addendum <name>` entries of the coverage test's `uncovered: ` lines.
pub fn uncovered(output: &str) -> Vec<String> {
    output
        .lines()
        .filter_map(|l| l.trim_start().strip_prefix(UNCOVERED_PREFIX))
        .map(|rest| rest.trim_end().to_string())
        .collect()
}

/// The pre-push hook: a shell script that runs the working tree's `spec-gate` with git's arguments and
/// standard input. It exits with that command's status, so a refusal, a build failure or a missing cargo
/// each stop the push.
pub fn hook_script(workspace: &Path) -> Result<String> {
    let manifest = workspace.join("Cargo.toml");
    let shown = manifest.to_string_lossy();
    if shown.contains('\'') || shown.contains('\n') {
        bail!(
            "the workspace path {shown:?} holds a quote or a line break, which the pre-push hook cannot hold"
        );
    }
    Ok(format!(
        "#!/bin/sh\n\
         {HOOK_MARKER}\n\
         # Refuses a push that leaves BRIEF.md with no docs/spec.toml entry. Remove this file to turn it off.\n\
         if ! command -v cargo >/dev/null 2>&1 && [ -x \"${{CARGO_HOME:-$HOME/.cargo}}/bin/cargo\" ]; then\n    \
         PATH=\"${{CARGO_HOME:-$HOME/.cargo}}/bin:$PATH\"\n\
         fi\n\
         exec cargo run --quiet --locked --manifest-path '{shown}' -p xtask -- spec-gate --pre-push \"$@\"\n"
    ))
}

/// One push to judge: the commit it ends at, and the commit the remote ref was at (`None` when the ref is new).
struct Target {
    old: Option<String>,
    new: String,
}

/// Which of the two input forms the command was given.
enum Form {
    /// `<old> <new>`, as CI gives them.
    Range,
    /// `--pre-push <remote> <url>`, with git's lines on stdin.
    PrePush,
}

fn parse_args(args: &[String]) -> Result<(Form, Vec<Target>)> {
    match args {
        [flag, _remote, _url] if flag == "--pre-push" => {
            let stdin = std::io::read_to_string(std::io::stdin())
                .context("cannot read git's pre-push lines from standard input")?;
            let targets = parse_pushed_refs(&stdin)
                .into_iter()
                .map(|r| Target {
                    old: (!is_zero_sha(&r.remote_sha)).then_some(r.remote_sha),
                    new: r.local_sha,
                })
                .collect();
            Ok((Form::PrePush, targets))
        }
        [old, new] if !old.starts_with("--") => Ok((
            Form::Range,
            vec![Target {
                old: (!is_zero_sha(old)).then(|| old.clone()),
                new: new.clone(),
            }],
        )),
        _ => bail!("{USAGE}"),
    }
}

/// Runs git with `args` in the current directory. `Ok(None)` when git ran and exited non-zero.
fn git_try(args: &[&str]) -> Result<Option<Vec<u8>>> {
    let out = Command::new("git")
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .with_context(|| format!("could not run git {}", args.join(" ")))?;
    Ok(out.status.success().then_some(out.stdout))
}

/// Runs git with `args`; a non-zero exit is an error.
fn git(args: &[&str]) -> Result<Vec<u8>> {
    let out = Command::new("git")
        .args(args)
        .stdin(Stdio::null())
        .output()
        .with_context(|| format!("could not run git {}", args.join(" ")))?;
    if !out.status.success() {
        bail!(
            "git {} failed with {}: {}",
            args.join(" "),
            out.status,
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(out.stdout)
}

/// The commit `rev` names, with a tag peeled; `None` when `rev` is not a commit git has.
fn commit_of(rev: &str) -> Result<Option<String>> {
    let spec = format!("{rev}^{{commit}}");
    Ok(git_try(&["rev-parse", "--verify", "--quiet", &spec])?
        .map(|b| String::from_utf8_lossy(&b).trim().to_string()))
}

/// The paths a push to `new` changes, or `None` when they cannot be told and the check must run.
///
/// With an old commit git has, that is the diff from it. With no old commit, the pre-push form lists the
/// commits no remote-tracking ref has yet; the range form cannot tell (a first push, a recreated branch, a
/// force push or a shallow clone), so the check runs.
fn changed_paths(form: &Form, old: Option<&str>, new: &str) -> Result<Option<Vec<String>>> {
    let bytes = match (old, form) {
        (Some(old), _) => match commit_of(old)? {
            Some(old) => git(&["diff", "--no-renames", "-z", "--name-only", &old, new])?,
            None => return Ok(None),
        },
        (None, Form::PrePush) => git(&[
            "log",
            "--no-renames",
            "-z",
            "--name-only",
            "--format=",
            new,
            "--not",
            "--remotes",
        ])?,
        (None, Form::Range) => return Ok(None),
    };
    Ok(Some(parse_name_list(&String::from_utf8_lossy(&bytes))))
}

/// The file `path` as it is at `commit`.
fn blob_at(commit: &str, path: &str) -> Result<Vec<u8>> {
    let spec = format!("{commit}:{path}");
    git_try(&["show", &spec])?
        .ok_or_else(|| anyhow!("{path} does not exist at commit {}", short(commit)))
}

fn short(sha: &str) -> &str {
    sha.get(..12).unwrap_or(sha)
}

/// `spec-gate <old> <new>` and `spec-gate --pre-push <remote> <url>`: skip, pass or refuse as the module
/// documentation says. `workspace` is the repository the xtask crate lives in; the coverage tests run there.
pub fn command(args: &[String], workspace: &Path) -> Result<()> {
    let (form, targets) = parse_args(args)?;
    let mut to_check = BTreeSet::new();
    for target in &targets {
        let Some(new) = commit_of(&target.new)? else {
            if matches!(form, Form::Range) {
                bail!("{} is not a commit in this repository", target.new);
            }
            println!(
                "spec-gate: {} is not a commit; nothing to check",
                short(&target.new)
            );
            continue;
        };
        let touched = changed_paths(&form, target.old.as_deref(), &new)?;
        if touched.as_deref().is_none_or(touches_spec) {
            to_check.insert(new);
        }
    }
    if to_check.is_empty() {
        println!("{SKIPPED}");
        return Ok(());
    }
    for commit in &to_check {
        check_commit(commit, workspace)?;
    }
    Ok(())
}

/// Judges the two files at `commit` with the real coverage tests; an error is a refusal.
fn check_commit(commit: &str, workspace: &Path) -> Result<()> {
    let dir = tempfile::tempdir().context("cannot make a temporary directory")?;
    for path in SPEC_FILES {
        let file = dir.path().join(path);
        std::fs::create_dir_all(file.parent().expect("a spec file has a parent"))?;
        std::fs::write(&file, blob_at(commit, path)?)
            .with_context(|| format!("cannot write {}", file.display()))?;
    }
    let out = Command::new("cargo")
        .args(["test", "--locked", "-p", "xtask", "--test", "spec", "--"])
        .arg("--exact")
        .args(COVERAGE_TESTS)
        .current_dir(workspace)
        .env("ATHENA_SPEC_ROOT", dir.path())
        .stdin(Stdio::null())
        .output()
        .context("could not run cargo test for the spec coverage tests")?;
    let text = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    if out.status.success() {
        println!("spec-gate: ok {}", short(commit));
        return Ok(());
    }
    eprintln!("spec-gate: refused, {}:", short(commit));
    let names = uncovered(&text);
    if names.is_empty() {
        eprintln!("  the spec coverage tests failed for a reason other than an uncovered section:");
    } else {
        eprintln!(
            "  these BRIEF.md sections have no docs/spec.toml entry (add a requirement whose first source is the heading; mechanism none is allowed):"
        );
        for name in &names {
            eprintln!("  uncovered: {name}");
        }
    }
    eprintln!("\n{text}");
    bail!(
        "push refused: BRIEF.md and docs/spec.toml at {} fail the spec coverage tests (bypass once with git push --no-verify)",
        short(commit)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(list: &[&str]) -> Vec<String> {
        list.iter().map(|p| (*p).to_string()).collect()
    }

    #[test]
    fn touches_spec_matches_the_two_exact_paths_only() {
        assert!(touches_spec(&paths(&["BRIEF.md"])));
        assert!(touches_spec(&paths(&["README.md", "docs/spec.toml"])));
        for other in [
            "docs/spec.toml.bak",
            "x/BRIEF.md",
            "brief.md",
            "docs/BRIEF.md",
            "spec.toml",
        ] {
            assert!(!touches_spec(&paths(&[other])), "{other}");
        }
        assert!(!touches_spec(&[]));
    }

    #[test]
    fn parse_name_list_splits_on_nul_and_keeps_odd_names_whole() {
        assert_eq!(
            parse_name_list("a b.md\0\"q\".md\0BRIEF.md\0"),
            ["a b.md", "\"q\".md", "BRIEF.md"]
        );
        assert_eq!(parse_name_list("\n\0x\0\n\0y\0"), ["x", "y"]);
        assert!(parse_name_list("").is_empty());
    }

    #[test]
    fn zero_sha_is_only_all_zeros() {
        assert!(is_zero_sha("0000000000000000000000000000000000000000"));
        assert!(!is_zero_sha("0000000000000000000000000000000000000001"));
        assert!(!is_zero_sha(""));
    }

    #[test]
    fn parse_pushed_refs_reads_git_lines() {
        let zero = "0".repeat(40);
        let text = format!(
            "refs/heads/main aaaa refs/heads/main bbbb\n\
             refs/heads/new cccc refs/heads/new {zero}\n"
        );
        assert_eq!(
            parse_pushed_refs(&text),
            [
                PushedRef {
                    local_sha: "aaaa".into(),
                    remote_sha: "bbbb".into()
                },
                PushedRef {
                    local_sha: "cccc".into(),
                    remote_sha: zero.clone()
                },
            ]
        );
    }

    #[test]
    fn parse_pushed_refs_skips_deletes_blanks_and_malformed_lines() {
        let zero = "0".repeat(40);
        let text = format!(
            "(delete) {zero} refs/heads/gone bbbb\n\n   \nrefs/heads/x aaaa refs/heads/x\nrefs/heads/x aaaa refs/heads/x bbbb extra\n"
        );
        assert!(parse_pushed_refs(&text).is_empty());
        assert!(parse_pushed_refs("").is_empty());
    }

    #[test]
    fn uncovered_reads_one_name_per_line() {
        let output = "---- t stdout ----\nthread 't' panicked at x.rs:1:5:\nno requirement for these BRIEF.md sections:\nuncovered: heading Zeta, with \"quotes\"\nuncovered: addendum 2026-12-14: Probe\nnote: run with RUST_BACKTRACE\n";
        assert_eq!(
            uncovered(output),
            [
                "heading Zeta, with \"quotes\"",
                "addendum 2026-12-14: Probe"
            ]
        );
        assert!(uncovered("test result: ok").is_empty());
    }

    #[test]
    fn hook_script_runs_spec_gate_with_the_hook_arguments() {
        let script = hook_script(Path::new("/work/athena")).unwrap();
        assert!(script.starts_with("#!/bin/sh\n"));
        assert_eq!(script.lines().nth(1), Some(HOOK_MARKER));
        assert!(script.contains(
            "exec cargo run --quiet --locked --manifest-path '/work/athena/Cargo.toml' -p xtask -- spec-gate --pre-push \"$@\"\n"
        ));
    }

    #[test]
    fn hook_script_refuses_a_path_it_cannot_quote() {
        assert!(hook_script(Path::new("/work/it's")).is_err());
        assert!(hook_script(Path::new("/work/a\nb")).is_err());
    }

    #[test]
    fn arguments_other_than_the_two_forms_are_a_usage_error() {
        for args in [
            paths(&[]),
            paths(&["a"]),
            paths(&["a", "b", "c"]),
            paths(&["--pre-push", "origin"]),
            paths(&["--bogus", "b"]),
        ] {
            let err = command(&args, Path::new(".")).unwrap_err();
            assert!(
                format!("{err}").contains("spec-gate <old> <new>"),
                "{args:?}"
            );
        }
    }
}
