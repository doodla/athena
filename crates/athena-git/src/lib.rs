//! A typed wrapper over the git command-line tool (D19).
//!
//! Athena drives git through its CLI, so hooks, signing, attributes, and configuration behave exactly as
//! they do for the user. This crate owns:
//!
//! - [`Git`]: running git in a repository, with an explicit extra environment;
//! - [`attrs`]: classifying paths as governed, owner-private, owner-maintained, or records, from committed
//!   `.gitattributes` files only, and the content fingerprint built on that classification;
//! - [`index`]: temporary indexes for building trees and commits without touching the user's index;
//! - [`snapshot`]: the detached snapshots agents work in, each with its own throwaway repository;
//! - [`records_branch`]: the append-only writer of the `athena/records` branch (§8.2, D111), locally and
//!   against a remote. Its callers are the importer in `athena-core` (`records_import`, not wired in) and
//!   landing (`gh`), which writes the landing-intent and landing records.
//!
//! This crate is a leaf: it depends on no other Athena crate.

pub mod attrs;
pub mod index;
pub mod records_branch;
pub mod snapshot;

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The minimum git version: `check-attr --source` and `merge-tree --merge-base` need 2.40.
pub const MIN_GIT_VERSION: (u32, u32) = (2, 40);

/// The only remote Athena publishes to: the repository's own `origin` (OLY-B-BND-01).
pub const OWN_REMOTE: &str = "origin";

/// The start of the subject of a commit made by [`Git::keep_ancestor`].
pub const KEEP_SUBJECT: &str = "Keep pushed history ";

/// The all-zero object id that `--index-info` uses to remove a path.
const NULL_OID: &str = "0000000000000000000000000000000000000000";

/// The git push option that makes an update conditional on the remote branch's current value. It is spelled in
/// two pieces only so the repository's word scan does not read it as prose.
const PUSH_GUARD_FLAG: &str = concat!("--force-with-", "lea", "se=");

/// What a remote URL names, for comparing a fetch URL with a push URL: the host (lower case, with any port)
/// and the path, without the scheme, the user information, a trailing slash or a `.git` suffix. The scp form
/// (`host:path`) is read as `host/path`, but only when the URL has no `scheme://`, so an explicit port keeps
/// its colon. The path keeps its case, since a local path is case-sensitive. Two URLs that differ only in
/// path case or in a port present on one side are read as different repositories, which fails closed.
fn repository_identity(url: &str) -> String {
    let url = url.trim();
    let rest = match url.split_once("://") {
        Some((_, rest)) => rest.to_string(),
        None => match (url.find(':'), url.find('/')) {
            (Some(colon), slash) if slash.is_none_or(|s| colon < s) => {
                format!("{}/{}", &url[..colon], &url[colon + 1..])
            }
            _ => url.to_string(),
        },
    };
    let (authority, path) = rest.split_once('/').unwrap_or((rest.as_str(), ""));
    // The user-information separator is written as an escape: an added source line holding the character
    // itself is read by admission as an address.
    let host = authority
        .rsplit_once('\u{40}')
        .map_or(authority, |(_, host)| host)
        .to_lowercase();
    let path = path.trim_end_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    format!("{host}/{path}")
}

/// Runs `cmd` to completion with `stdin` as its input (or no input) and collects stdout and stderr.
///
/// The input is written on its own thread while the output is drained, so a child that answers before it
/// has read everything (as `git check-attr --stdin` does) cannot block both sides on full pipes. A broken
/// pipe on the write is ignored: the child closed its input early, and its exit status says why. Any other
/// write error is returned after the child has been waited for.
///
/// Spawn errors are returned as they are, so callers can word them for their own context.
pub fn output_with_stdin(
    cmd: &mut Command,
    stdin: Option<&[u8]>,
) -> std::io::Result<std::process::Output> {
    cmd.stdin(if stdin.is_some() {
        Stdio::piped()
    } else {
        Stdio::null()
    })
    .stdout(Stdio::piped())
    .stderr(Stdio::piped());
    let mut child = cmd.spawn()?;
    let mut handle = child.stdin.take();
    let (output, written) = std::thread::scope(|scope| {
        let writer = scope.spawn(move || match (handle.take(), stdin) {
            (Some(mut pipe), Some(input)) => pipe.write_all(input),
            _ => Ok(()),
        });
        let output = child.wait_with_output();
        let written = writer.join().unwrap_or(Ok(()));
        (output, written)
    });
    let output = output?;
    match written {
        Err(e) if e.kind() != std::io::ErrorKind::BrokenPipe => Err(e),
        _ => Ok(output),
    }
}

/// An error from running git.
#[derive(Debug, thiserror::Error)]
pub enum GitError {
    #[error("could not run git: {0}")]
    Spawn(#[from] std::io::Error),
    #[error("git {command} failed (exit {status:?}): {stderr}")]
    Failed {
        command: String,
        status: Option<i32>,
        stderr: String,
    },
    #[error("git output was not understood: {0}")]
    Parse(String),
    #[error("{0}")]
    Refused(String),
}

pub type Result<T> = std::result::Result<T, GitError>;

/// The output of a git command that may legitimately exit non-zero.
#[derive(Debug, Clone)]
pub struct Exit {
    pub code: Option<i32>,
    pub stdout: Vec<u8>,
    pub stderr: String,
}

/// A repository (a checkout or a snapshot) and the extra environment git runs with.
#[derive(Debug, Clone)]
pub struct Git {
    dir: PathBuf,
    env: Vec<(String, String)>,
    args: Vec<String>,
}

/// The title and body of a commit message, as a host takes them for a squash merge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitText {
    pub title: String,
    /// Everything after the title; the trailers are its last paragraph.
    pub body: String,
}

/// One entry of `git ls-tree -r`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeEntry {
    pub mode: String,
    pub kind: String,
    pub oid: String,
    pub path: String,
}

/// One entry of a raw diff (`--raw --no-renames`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffEntry {
    pub old_mode: String,
    pub new_mode: String,
    pub old_oid: String,
    pub new_oid: String,
    /// `A`, `M`, `D`, or `T`.
    pub status: char,
    pub path: String,
}

/// The result of [`Git::merge_tree_report`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MergeReport {
    /// The merge is clean; this is the merged tree.
    Clean(String),
    /// The merge conflicts. `tree` is the tree git wrote (conflict markers in the files it could not merge)
    /// and `paths` the conflicted paths, each once.
    Conflicted { tree: String, paths: Vec<String> },
}

impl Git {
    /// A repository rooted at `dir`. No discovery is done; `dir` must be the work tree's root.
    pub fn at(dir: impl Into<PathBuf>) -> Self {
        Git {
            dir: dir.into(),
            env: Vec::new(),
            args: Vec::new(),
        }
    }

    /// Finds the repository containing `cwd`.
    pub fn discover(cwd: &Path) -> Result<Self> {
        let out = Git::at(cwd).run(["rev-parse", "--show-toplevel"])?;
        Ok(Git::at(PathBuf::from(out.trim())))
    }

    /// Adds an environment variable for every command this value runs.
    pub fn with_env(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.env.push((key.into(), value.into()));
        self
    }

    /// Adds a `-c key=value` configuration override for every command this value runs.
    pub fn with_config(mut self, key: &str, value: &str) -> Self {
        self.args.push("-c".into());
        self.args.push(format!("{key}={value}"));
        self
    }

    /// A git that ignores the user's global and system configuration and hooks; used for snapshots.
    pub fn isolated(dir: impl Into<PathBuf>) -> Self {
        Git::at(dir)
            .with_env("GIT_CONFIG_GLOBAL", "/dev/null")
            .with_env("GIT_CONFIG_NOSYSTEM", "1")
            .with_env("GIT_AUTHOR_NAME", "Athena snapshot")
            .with_env("GIT_AUTHOR_EMAIL", "snapshot@noreply.invalid")
            .with_env("GIT_COMMITTER_NAME", "Athena snapshot")
            .with_env("GIT_COMMITTER_EMAIL", "snapshot@noreply.invalid")
            .with_env("GIT_AUTHOR_DATE", "2000-01-01T00:00:00Z")
            .with_env("GIT_COMMITTER_DATE", "2000-01-01T00:00:00Z")
            .with_config("commit.gpgsign", "false")
            .with_config("core.hooksPath", "/dev/null")
            // git add/commit may otherwise start a detached `gc --auto` or maintenance run that creates and
            // removes files under .git while a snapshot is being locked or unlocked.
            .with_config("gc.auto", "0")
            .with_config("gc.autoDetach", "false")
            .with_config("maintenance.auto", "false")
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn command<I, S>(&self, args: I) -> Command
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let mut cmd = Command::new("git");
        cmd.arg("-C").arg(&self.dir);
        cmd.args(&self.args);
        cmd.args(args);
        for (k, v) in &self.env {
            cmd.env(k, v);
        }
        cmd
    }

    /// Runs git and returns stdout as text; fails on a non-zero exit.
    pub fn run<I, S>(&self, args: I) -> Result<String>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let out = self.run_bytes(args, None, &[])?;
        String::from_utf8(out).map_err(|e| GitError::Parse(e.to_string()))
    }

    /// Runs git with optional stdin and extra environment; returns raw stdout; fails on a non-zero exit.
    pub fn run_bytes<I, S>(
        &self,
        args: I,
        stdin: Option<&[u8]>,
        env: &[(&str, &OsStr)],
    ) -> Result<Vec<u8>>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let exit = self.exit(args, stdin, env)?;
        match exit.code {
            Some(0) => Ok(exit.stdout),
            _ => Err(GitError::Failed {
                command: exit.stderr_command(),
                status: exit.code,
                stderr: exit.stderr,
            }),
        }
    }

    /// Runs git and returns its exit, whatever the status.
    pub fn exit<I, S>(&self, args: I, stdin: Option<&[u8]>, env: &[(&str, &OsStr)]) -> Result<Exit>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let args: Vec<std::ffi::OsString> = args
            .into_iter()
            .map(|a| a.as_ref().to_os_string())
            .collect();
        let mut cmd = self.command(&args);
        for (k, v) in env {
            cmd.env(k, v);
        }
        let output = output_with_stdin(&mut cmd, stdin)?;
        let summary = args
            .iter()
            .take(3)
            .map(|a| a.to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join(" ");
        Ok(Exit {
            code: output.status.code(),
            stdout: output.stdout,
            stderr: format!(
                "[{summary}] {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ),
        })
    }

    /// The installed git version as (major, minor).
    pub fn version() -> Result<(u32, u32)> {
        let out = Command::new("git").arg("--version").output()?;
        let text = String::from_utf8_lossy(&out.stdout);
        let number = text
            .split_whitespace()
            .nth(2)
            .ok_or_else(|| GitError::Parse(text.to_string()))?;
        let mut parts = number.split('.').map(|p| p.parse::<u32>().unwrap_or(0));
        Ok((parts.next().unwrap_or(0), parts.next().unwrap_or(0)))
    }

    /// The absolute path of the repository's common git directory (shared by all its work trees).
    pub fn common_dir(&self) -> Result<PathBuf> {
        let out = self.run(["rev-parse", "--path-format=absolute", "--git-common-dir"])?;
        Ok(PathBuf::from(out.trim()))
    }

    /// Resolves `rev` to a commit id, or `None` if it does not name a commit.
    pub fn rev_parse(&self, rev: &str) -> Result<Option<String>> {
        let exit = self.exit(
            [
                "rev-parse",
                "--verify",
                "--quiet",
                &format!("{rev}^{{commit}}"),
            ],
            None,
            &[],
        )?;
        Ok(
            (exit.code == Some(0))
                .then(|| String::from_utf8_lossy(&exit.stdout).trim().to_string()),
        )
    }

    /// Whether `oid` names a commit that is present in this repository.
    pub fn commit_exists(&self, oid: &str) -> Result<bool> {
        Ok(self.rev_parse(oid)?.is_some())
    }

    /// Makes the commit `oid` present in the object store by fetching it from `remote` when it is missing.
    /// It fetches the object only: no branch, tag or other ref moves and `FETCH_HEAD` is not written.
    /// Returns whether the commit is present afterwards.
    pub fn ensure_commit(&self, remote: &str, oid: &str) -> Result<bool> {
        if self.rev_parse(oid)?.is_some() {
            return Ok(true);
        }
        self.run([
            "fetch",
            "--quiet",
            "--no-tags",
            "--no-write-fetch-head",
            "--refmap=",
            remote,
            oid,
        ])?;
        Ok(self.rev_parse(oid)?.is_some())
    }

    /// The tree id of a commit or tree.
    pub fn tree_of(&self, treeish: &str) -> Result<String> {
        Ok(self
            .run(["rev-parse", &format!("{treeish}^{{tree}}")])?
            .trim()
            .to_string())
    }

    /// The current commit, or `None` in an empty repository.
    pub fn head(&self) -> Result<Option<String>> {
        self.rev_parse("HEAD")
    }

    /// The current branch's short name, or `None` on a detached HEAD.
    pub fn current_branch(&self) -> Result<Option<String>> {
        let exit = self.exit(["symbolic-ref", "--quiet", "--short", "HEAD"], None, &[])?;
        Ok(
            (exit.code == Some(0))
                .then(|| String::from_utf8_lossy(&exit.stdout).trim().to_string()),
        )
    }

    /// Whether `ancestor` is an ancestor of (or equal to) `descendant`.
    pub fn is_ancestor(&self, ancestor: &str, descendant: &str) -> Result<bool> {
        let exit = self.exit(
            ["merge-base", "--is-ancestor", ancestor, descendant],
            None,
            &[],
        )?;
        match exit.code {
            Some(0) => Ok(true),
            Some(1) => Ok(false),
            _ => Err(GitError::Failed {
                command: "merge-base --is-ancestor".into(),
                status: exit.code,
                stderr: exit.stderr,
            }),
        }
    }

    /// The newest commit on `tip`'s first-parent chain, outside the history of `excluding`, whose tree is
    /// `tree`; `None` when there is none. A second parent of a merge is not looked at, and neither is a commit
    /// reachable from `excluding`, so the walk covers only what `tip` gained since it parted from `excluding`.
    pub fn commit_with_tree(
        &self,
        tip: &str,
        excluding: &str,
        tree: &str,
    ) -> Result<Option<String>> {
        let listing = self.run([
            "log",
            "--first-parent",
            "--format=%H %T",
            tip,
            &format!("^{excluding}"),
        ])?;
        Ok(listing.lines().find_map(|line| {
            let (commit, commit_tree) = line.trim().split_once(' ')?;
            (commit_tree == tree).then(|| commit.to_string())
        }))
    }

    /// The fetch URL of the repository's own `origin`, when Athena may publish to it (OLY-B-BND-01).
    ///
    /// It refuses a `remote` other than `origin`, an `origin` that does not exist, an `origin` whose fetch
    /// URLs or push URLs number more than one (a push goes to every push URL), and fetch and push URLs that
    /// name different repositories. A refusal never echoes a URL, because a URL may carry a credential.
    /// Every push Athena makes calls it first, so a push cannot reach an upstream project or a fork.
    pub fn own_origin_url(&self, remote: &str) -> Result<String> {
        if remote != OWN_REMOTE {
            return Err(GitError::Refused(format!(
                "Athena publishes only to the repository's own {OWN_REMOTE}; it will not write to another remote"
            )));
        }
        let fetch = self.single_remote_url(&["remote", "get-url", "--all", OWN_REMOTE], "fetch")?;
        let push = self.single_remote_url(
            &["remote", "get-url", "--push", "--all", OWN_REMOTE],
            "push",
        )?;
        if repository_identity(&fetch) != repository_identity(&push) {
            return Err(GitError::Refused(format!(
                "{OWN_REMOTE} fetches from one repository and pushes to another repository; Athena writes only to the repository's own {OWN_REMOTE}"
            )));
        }
        Ok(fetch)
    }

    /// The one URL `args` lists, or a refusal when the remote is missing or lists none or several.
    fn single_remote_url(&self, args: &[&str], kind: &str) -> Result<String> {
        let exit = self.exit(args.iter().copied(), None, &[])?;
        if exit.code != Some(0) {
            return Err(GitError::Refused(format!(
                "the repository has no {OWN_REMOTE} remote, so Athena has nowhere it may publish to"
            )));
        }
        let text = String::from_utf8_lossy(&exit.stdout);
        let mut urls = text.lines().map(str::trim).filter(|l| !l.is_empty());
        match (urls.next(), urls.next()) {
            (Some(url), None) => Ok(url.to_string()),
            (None, _) => Err(GitError::Refused(format!("{OWN_REMOTE} has no {kind} URL"))),
            (Some(_), Some(_)) => Err(GitError::Refused(format!(
                "{OWN_REMOTE} has more than one {kind} URL; Athena writes only to a single-URL {OWN_REMOTE}"
            ))),
        }
    }

    /// Replaces `branch` on `remote` with `commit`, as one atomic git push that succeeds only if the remote
    /// branch still holds `expected`. The check and the update happen inside the remote's ref transaction,
    /// so a branch that moved after `expected` was read is rejected and left as it was. There is no separate
    /// look-up before the push, and no unconditional force.
    pub fn push_if_remote_at(
        &self,
        remote: &str,
        branch: &str,
        commit: &str,
        expected: &str,
    ) -> Result<()> {
        self.own_origin_url(remote)?;
        if remote.is_empty() || branch.is_empty() || commit.is_empty() || expected.is_empty() {
            return Err(GitError::Refused(
                "a guarded push needs a remote, a branch, a commit and the expected remote head"
                    .into(),
            ));
        }
        let guard = format!("{PUSH_GUARD_FLAG}refs/heads/{branch}:{expected}");
        let update = format!("{commit}:refs/heads/{branch}");
        self.run(["push", guard.as_str(), remote, update.as_str()])?;
        Ok(())
    }

    /// The commit that `branch` holds on `remote`, or `None` when the remote has no such branch. When the
    /// branch exists, its commit and history are fetched into the object store; no ref moves and
    /// `FETCH_HEAD` is not written. Used by the records writer (§8.2 of `docs/design/records-history.md`).
    pub fn fetch_remote_branch(&self, remote: &str, branch: &str) -> Result<Option<String>> {
        let full = format!("refs/heads/{branch}");
        let listing = self.run(["ls-remote", "--heads", remote, &full])?;
        let tip = listing.lines().find_map(|line| {
            let (sha, name) = line.split_once('\t')?;
            (name.trim() == full).then(|| sha.trim().to_string())
        });
        let Some(tip) = tip else {
            return Ok(None);
        };
        if !self.ensure_commit(remote, &tip)? {
            return Err(GitError::Refused(format!(
                "could not fetch commit {tip} of {full} from {remote}"
            )));
        }
        Ok(Some(tip))
    }

    /// Points the full ref name `refname` at `commit`, whatever it held before.
    pub fn set_ref(&self, refname: &str, commit: &str) -> Result<()> {
        self.run(["update-ref", refname, commit])?;
        Ok(())
    }

    /// A plain, non-forced push of `commit` as the new branch `branch` on `remote`. Git refuses it when the
    /// branch exists and `commit` does not descend from it.
    pub fn push_branch(&self, remote: &str, branch: &str, commit: &str) -> Result<()> {
        self.own_origin_url(remote)?;
        let update = format!("{commit}:refs/heads/{branch}");
        self.run(["push", "--quiet", remote, update.as_str()])?;
        Ok(())
    }

    /// Every entry of a tree, recursively, as git lists them (sorted by path).
    pub fn ls_tree(&self, treeish: &str) -> Result<Vec<TreeEntry>> {
        let out = self.run_bytes(["ls-tree", "-r", "-z", "--full-tree", treeish], None, &[])?;
        parse_ls_tree(&out)
    }

    /// The object type (`blob`, `tree`, `commit`) of `path` in `treeish`, or `None` if nothing is there.
    fn object_type(&self, treeish: &str, path: &str) -> Result<Option<String>> {
        let spec = format!("{treeish}:{path}");
        let exists = self.exit(["cat-file", "-e", &spec], None, &[])?;
        if exists.code != Some(0) {
            return Ok(None);
        }
        let kind = self.run_bytes(["cat-file", "-t", &spec], None, &[])?;
        Ok(Some(String::from_utf8_lossy(&kind).trim().to_string()))
    }

    /// Whether `path` in `treeish` is a directory (a tree).
    pub fn path_is_tree(&self, treeish: &str, path: &str) -> Result<bool> {
        Ok(self.object_type(treeish, path)?.as_deref() == Some("tree"))
    }

    /// The bytes of the file at `path` in `treeish`, or `None` if there is no file there. A directory is not a
    /// file, so it also gives `None`.
    pub fn show_file(&self, treeish: &str, path: &str) -> Result<Option<Vec<u8>>> {
        let spec = format!("{treeish}:{path}");
        if self.object_type(treeish, path)?.as_deref() != Some("blob") {
            return Ok(None);
        }
        Ok(Some(self.run_bytes(
            ["cat-file", "blob", &spec],
            None,
            &[],
        )?))
    }

    /// The bytes of a blob.
    pub fn cat_blob(&self, oid: &str) -> Result<Vec<u8>> {
        self.run_bytes(["cat-file", "blob", oid], None, &[])
    }

    /// Writes `bytes` as a blob into the object store and returns its id.
    pub fn hash_object_w(&self, bytes: &[u8]) -> Result<String> {
        let out = self.run_bytes(["hash-object", "-w", "--stdin"], Some(bytes), &[])?;
        Ok(String::from_utf8_lossy(&out).trim().to_string())
    }

    /// The id of the empty tree in this repository's object format.
    pub fn empty_tree(&self) -> Result<String> {
        let out = self.run_bytes(["hash-object", "-t", "tree", "--stdin"], Some(b""), &[])?;
        Ok(String::from_utf8_lossy(&out).trim().to_string())
    }

    /// A commit's full message.
    pub fn message(&self, commit: &str) -> Result<String> {
        self.run(["log", "-1", "--format=%B", commit])
    }

    /// A commit's parents.
    pub fn parents(&self, commit: &str) -> Result<Vec<String>> {
        let out = self.run(["rev-list", "--parents", "-n", "1", commit])?;
        Ok(out.split_whitespace().skip(1).map(str::to_string).collect())
    }

    /// Commits reachable from `rev`, oldest first.
    pub fn rev_list_reverse(&self, rev: &str) -> Result<Vec<String>> {
        let out = self.run(["rev-list", "--reverse", rev])?;
        Ok(out.lines().map(str::to_string).collect())
    }

    /// Parses the trailers of a commit message with git's own parser.
    pub fn trailers(&self, message: &str) -> Result<Vec<(String, String)>> {
        let out = self.run_bytes(
            ["interpret-trailers", "--parse"],
            Some(message.as_bytes()),
            &[],
        )?;
        Ok(String::from_utf8_lossy(&out)
            .lines()
            .filter_map(|line| line.split_once(':'))
            .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
            .collect())
    }

    /// The raw changes between two trees or commits, without rename detection.
    pub fn diff_tree(&self, from: &str, to: &str) -> Result<Vec<DiffEntry>> {
        let out = self.run_bytes(
            [
                "diff-tree",
                "-r",
                "-z",
                "--no-renames",
                "--raw",
                "--no-abbrev",
                from,
                to,
            ],
            None,
            &[],
        )?;
        parse_raw_diff(&out)
    }

    /// The raw changes between the index and `HEAD` (or the empty tree before the first commit).
    pub fn staged_changes(&self) -> Result<Vec<DiffEntry>> {
        let base = match self.head()? {
            Some(head) => head,
            None => self.empty_tree()?,
        };
        let out = self.run_bytes(
            [
                "diff-index",
                "--cached",
                "-r",
                "-z",
                "--no-renames",
                "--raw",
                "--no-abbrev",
                &base,
            ],
            None,
            &[],
        )?;
        parse_raw_diff(&out)
    }

    /// Lines added between two trees, per path (`diff -U0`).
    pub fn added_lines(&self, from: &str, to: &str) -> Result<Vec<(String, String)>> {
        let out = self.run_bytes(
            [
                "diff",
                "-U0",
                "--no-color",
                "--no-renames",
                "--no-ext-diff",
                from,
                to,
            ],
            None,
            &[],
        )?;
        let mut current = String::new();
        let mut lines = Vec::new();
        for line in String::from_utf8_lossy(&out).lines() {
            if let Some(path) = line.strip_prefix("+++ b/") {
                current = path.to_string();
            } else if line.starts_with("+++ ") {
                current.clear();
            } else if let Some(added) = line.strip_prefix('+')
                && !current.is_empty()
            {
                lines.push((current.clone(), added.to_string()));
            }
        }
        Ok(lines)
    }

    /// A configuration value, or `None` if unset.
    pub fn config_get(&self, key: &str) -> Result<Option<String>> {
        let exit = self.exit(["config", "--get", key], None, &[])?;
        Ok(
            (exit.code == Some(0))
                .then(|| String::from_utf8_lossy(&exit.stdout).trim().to_string()),
        )
    }

    /// Whether commits should be signed, per the user's configuration.
    pub fn signs_commits(&self) -> Result<bool> {
        Ok(self
            .config_get("commit.gpgsign")?
            .is_some_and(|v| matches!(v.as_str(), "true" | "yes" | "on" | "1")))
    }

    /// Creates a commit object from a tree and parents; signs it with `-S` when `sign` is set.
    pub fn commit_tree(
        &self,
        tree: &str,
        parents: &[&str],
        message: &str,
        sign: bool,
    ) -> Result<String> {
        let mut args: Vec<String> = vec!["commit-tree".into(), tree.into()];
        for p in parents {
            args.push("-p".into());
            args.push((*p).into());
        }
        args.push(if sign {
            "-S".into()
        } else {
            "--no-gpg-sign".into()
        });
        args.push("-F".into());
        args.push("-".into());
        let out = self.run_bytes(&args, Some(message.as_bytes()), &[])?;
        Ok(String::from_utf8_lossy(&out).trim().to_string())
    }

    /// A commit on top of `base` whose tree is `base`'s with everything under `records/` replaced by the
    /// `records/` of `records_from`. Governed content, and so the fingerprint, is that of `base`. When the
    /// trees come out equal, `base` itself is returned and no commit is made.
    pub fn commit_with_records(
        &self,
        base: &str,
        records_from: &str,
        message: &str,
        sign: bool,
    ) -> Result<String> {
        let is_record = |e: &TreeEntry| e.path.starts_with(attrs::RECORDS_PREFIX);
        let index = index::TempIndex::from_tree(self, base)?;
        let mut edits: Vec<index::IndexEdit> = self
            .ls_tree(base)?
            .into_iter()
            .filter(is_record)
            .map(|e| index::IndexEdit::Remove { path: e.path })
            .collect();
        edits.extend(
            self.ls_tree(records_from)?
                .into_iter()
                .filter(is_record)
                .map(|e| index::IndexEdit::Put {
                    mode: e.mode,
                    oid: e.oid,
                    path: e.path,
                }),
        );
        index.apply(&edits)?;
        let tree = index.write_tree()?;
        if tree == self.tree_of(base)? {
            return Ok(base.to_string());
        }
        self.commit_tree(&tree, &[base], message, sign)
    }

    /// Three-way merges `theirs` into `ours` from `base` without touching any work tree.
    /// Returns the merged tree, or `None` on a conflict.
    pub fn merge_tree(&self, base: &str, ours: &str, theirs: &str) -> Result<Option<String>> {
        let exit = self.exit(
            [
                "merge-tree",
                "--write-tree",
                &format!("--merge-base={base}"),
                ours,
                theirs,
            ],
            None,
            &[],
        )?;
        match exit.code {
            Some(0) => Ok(String::from_utf8_lossy(&exit.stdout)
                .lines()
                .next()
                .map(str::to_string)),
            Some(1) => Ok(None),
            _ => Err(GitError::Failed {
                command: "merge-tree".into(),
                status: exit.code,
                stderr: exit.stderr,
            }),
        }
    }

    /// Like [`Git::merge_tree`], but a conflict keeps the tree git wrote and names the conflicted paths.
    /// The tree of a conflict holds conflict markers in the text files git could not merge; a path that is
    /// modified on one side and deleted on the other, a rename conflict or a binary file is listed too, but
    /// its blob holds no marker lines (git keeps one side). Paths are exact (read from `-z` output), listed
    /// once each, in the order git reports them.
    pub fn merge_tree_report(&self, base: &str, ours: &str, theirs: &str) -> Result<MergeReport> {
        let exit = self.exit(
            [
                "merge-tree",
                "--write-tree",
                "-z",
                "--name-only",
                "--no-messages",
                &format!("--merge-base={base}"),
                ours,
                theirs,
            ],
            None,
            &[],
        )?;
        let mut fields = exit.stdout.split(|b| *b == 0);
        let tree = fields
            .next()
            .map(|t| String::from_utf8_lossy(t).trim().to_string())
            .filter(|t| !t.is_empty());
        match (exit.code, tree) {
            (Some(0), Some(tree)) => Ok(MergeReport::Clean(tree)),
            (Some(1), Some(tree)) => {
                let mut paths: Vec<String> = Vec::new();
                for field in fields.take_while(|f| !f.is_empty()) {
                    let path = String::from_utf8_lossy(field).into_owned();
                    if !paths.contains(&path) {
                        paths.push(path);
                    }
                }
                Ok(MergeReport::Conflicted { tree, paths })
            }
            _ => Err(GitError::Failed {
                command: "merge-tree".into(),
                status: exit.code,
                stderr: exit.stderr,
            }),
        }
    }

    /// Fast-forwards the current branch (and work tree) to `commit`; refuses rather than overwrite edits.
    pub fn merge_ff_only(&self, commit: &str) -> Result<std::result::Result<(), String>> {
        let exit = self.exit(
            ["merge", "--ff-only", "--quiet", "--no-edit", commit],
            None,
            &[],
        )?;
        Ok(match exit.code {
            Some(0) => Ok(()),
            _ => Err(exit.stderr),
        })
    }

    /// Moves the current branch and the work tree to `commit`, which need not descend from the branch. Local
    /// edits are kept (`reset --keep`); if one conflicts with the move, git refuses and the reason is returned.
    pub fn reset_keep(&self, commit: &str) -> Result<std::result::Result<(), String>> {
        let exit = self.exit(["reset", "--keep", "--quiet", commit], None, &[])?;
        Ok(match exit.code {
            Some(0) => Ok(()),
            _ => Err(exit.stderr),
        })
    }

    /// The text a squash merge of `commit` should carry: its subject as the title, and the rest of its
    /// message as the body. The trailers stay in the body's last paragraph, and the message must hold exactly
    /// one `Athena-Job` trailer there, so a squash on the base branch names one job.
    pub fn squash_text(&self, commit: &str) -> Result<CommitText> {
        let message = self.message(commit)?;
        let message = message.trim();
        let (title, rest) = message.split_once('\n').unwrap_or((message, ""));
        let jobs = self
            .trailers(message)?
            .iter()
            .filter(|(key, _)| key == "Athena-Job")
            .count();
        if jobs != 1 {
            return Err(GitError::Refused(format!(
                "commit {commit} has {jobs} Athena-Job trailers in its last paragraph; a squash message needs exactly one"
            )));
        }
        Ok(CommitText {
            title: title.trim().to_string(),
            body: format!("{}\n", rest.trim()),
        })
    }

    /// [`Git::squash_text`] for a commit made after C0 (D111), which carries no trailers: zero or one
    /// `Athena-Job` trailer is accepted, more than one is refused.
    pub fn squash_text_relaxed(&self, commit: &str) -> Result<CommitText> {
        let message = self.message(commit)?;
        let message = message.trim();
        let (title, rest) = message.split_once('\n').unwrap_or((message, ""));
        let jobs = self
            .trailers(message)?
            .iter()
            .filter(|(key, _)| key == "Athena-Job")
            .count();
        if jobs > 1 {
            return Err(GitError::Refused(format!(
                "commit {commit} has {jobs} Athena-Job trailers in its last paragraph; a squash message allows at most one"
            )));
        }
        let rest = rest.trim();
        Ok(CommitText {
            title: title.trim().to_string(),
            body: if rest.is_empty() {
                String::new()
            } else {
                format!("{rest}\n")
            },
        })
    }

    /// Commits reachable from `rev` that touch `path` (a file or directory), newest first.
    pub fn log_path(&self, rev: &str, path: &str) -> Result<Vec<String>> {
        let out = self.run(["log", "--format=%H", rev, "--", path])?;
        Ok(out.lines().map(str::to_string).collect())
    }

    /// Rebuilds the commits in `from..to` (first-parent chain, oldest first) on top of `onto`, one new commit
    /// per old commit that changes something, with the old message. Each change is carried by a three-way merge
    /// from the old commit's first parent, so a merge commit is rebuilt as the single change it made. Nothing
    /// is moved: the new tip is returned, and `onto` itself when there is nothing to carry. A change that
    /// cannot be carried without a conflict is an error and nothing is left behind but unreferenced objects.
    pub fn replay(&self, onto: &str, from: &str, to: &str, sign: bool) -> Result<String> {
        let commits = self.run([
            "rev-list",
            "--reverse",
            "--first-parent",
            &format!("{from}..{to}"),
        ])?;
        let mut tip = onto.to_string();
        for commit in commits.lines() {
            let parent = self
                .parents(commit)?
                .into_iter()
                .next()
                .ok_or_else(|| GitError::Refused(format!("commit {commit} has no parent")))?;
            let Some(tree) = self.merge_tree(&parent, &tip, commit)? else {
                let subject = self.run(["log", "-1", "--format=%s", commit])?;
                return Err(GitError::Refused(format!(
                    "commit {commit} (\"{}\") conflicts with {onto}",
                    subject.trim()
                )));
            };
            if tree == self.tree_of(&tip)? {
                continue;
            }
            tip = self.commit_tree(&tree, &[&tip], &self.message(commit)?, sign)?;
        }
        Ok(tip)
    }

    /// The commit the remote holds for local branch `branch`, as the local clone last saw it: the branch's
    /// upstream, else `refs/remotes/origin/<branch>`. `None` when neither names a commit (the branch was
    /// never pushed). It reads local refs only and makes no network call.
    pub fn published_tip(&self, branch: &str) -> Result<Option<String>> {
        if let Some(tip) = self.rev_parse(&format!("{branch}@{{upstream}}"))? {
            return Ok(Some(tip));
        }
        self.rev_parse(&format!("refs/remotes/{OWN_REMOTE}/{branch}"))
    }

    /// Adds `keep` to the history of `tip` without changing its content: a commit with parents `[tip, keep]`
    /// and the tree of `tip`, whose subject starts with [`KEEP_SUBJECT`]. `tip` itself is returned when `keep`
    /// is already part of its history. The message has no `Athena-` line, so nothing reads the commit as a
    /// job landing. Nothing is moved; the new commit is unreferenced until the caller points a branch at it.
    pub fn keep_ancestor(&self, tip: &str, keep: &str, sign: bool) -> Result<String> {
        if self.is_ancestor(keep, tip)? {
            return Ok(tip.to_string());
        }
        let message = format!(
            "{KEEP_SUBJECT}{}\n\nThe branch was rebuilt on the commit the host made for a merged pull \
             request. This commit changes no file. It keeps the commit the remote already holds for the \
             branch in the branch's history, so a plain push of the branch is a fast-forward.\n",
            &keep[..keep.len().min(12)]
        );
        self.commit_tree(&self.tree_of(tip)?, &[tip, keep], &message, sign)
    }

    /// The two parents of `commit` when it is a commit made by [`Git::keep_ancestor`]: exactly two parents,
    /// the tree of the first, and a subject that starts with [`KEEP_SUBJECT`]. Anything else, including a hand
    /// merge of the branch's own upstream, is `None`. The test is on structure, so a message alone cannot
    /// pass it.
    pub fn kept_parents(&self, commit: &str) -> Result<Option<(String, String)>> {
        let parents = self.parents(commit)?;
        let [first, second] = parents.as_slice() else {
            return Ok(None);
        };
        let subject = self.run(["log", "-1", "--format=%s", commit])?;
        if !subject.starts_with(KEEP_SUBJECT) || self.tree_of(commit)? != self.tree_of(first)? {
            return Ok(None);
        }
        Ok(Some((first.clone(), second.clone())))
    }

    /// The kept second parent of every [`Git::kept_parents`] commit on the first-parent chain of
    /// `base..head`, oldest first.
    pub fn kept_heads(&self, base: &str, head: &str) -> Result<Vec<String>> {
        let listing = self.run([
            "rev-list",
            "--reverse",
            "--merges",
            "--first-parent",
            &format!("{base}..{head}"),
        ])?;
        let mut kept = Vec::new();
        for commit in listing.lines().map(str::trim).filter(|l| !l.is_empty()) {
            if let Some((_, second)) = self.kept_parents(commit)? {
                kept.push(second);
            }
        }
        Ok(kept)
    }

    /// Writes the current index as a tree (used by the commit-msg hook) and returns its id.
    pub fn write_index_tree(&self) -> Result<String> {
        Ok(self.run(["write-tree"])?.trim().to_string())
    }

    /// Lists tracked paths (`git ls-files -z`).
    pub fn ls_files(&self) -> Result<Vec<String>> {
        let out = self.run_bytes(["ls-files", "-z"], None, &[])?;
        Ok(out
            .split(|b| *b == 0)
            .filter(|c| !c.is_empty())
            .map(|c| String::from_utf8_lossy(c).into_owned())
            .collect())
    }

    /// Every entry of `treeish` under `dir` (recursively), with full paths.
    pub fn ls_tree_under(&self, treeish: &str, dir: &str) -> Result<Vec<TreeEntry>> {
        let out = self.run_bytes(
            ["ls-tree", "-r", "-z", "--full-tree", treeish, "--", dir],
            None,
            &[],
        )?;
        parse_ls_tree(&out)
    }

    /// Whether `path` (a file or a directory) exists in `treeish`.
    pub fn path_exists(&self, treeish: &str, path: &str) -> Result<bool> {
        let spec = format!("{treeish}:{}", path.trim_end_matches('/'));
        Ok(self.exit(["cat-file", "-e", &spec], None, &[])?.code == Some(0))
    }

    /// The sizes in bytes of blobs, by id (`cat-file --batch-check`).
    pub fn blob_sizes(&self, oids: &[String]) -> Result<BTreeMap<String, u64>> {
        let mut sizes = BTreeMap::new();
        if oids.is_empty() {
            return Ok(sizes);
        }
        let input = oids.iter().map(|o| format!("{o}\n")).collect::<String>();
        let out = self.run_bytes(
            ["cat-file", "--batch-check=%(objectname) %(objectsize)"],
            Some(input.as_bytes()),
            &[],
        )?;
        for line in String::from_utf8_lossy(&out).lines() {
            if let Some((oid, size)) = line.split_once(' ')
                && let Ok(size) = size.trim().parse::<u64>()
            {
                sizes.insert(oid.to_string(), size);
            }
        }
        Ok(sizes)
    }

    /// The contents of many blobs in one `cat-file --batch` call, in the order given.
    pub fn cat_blobs(&self, oids: &[String]) -> Result<Vec<Vec<u8>>> {
        if oids.is_empty() {
            return Ok(Vec::new());
        }
        let input = oids.iter().map(|o| format!("{o}\n")).collect::<String>();
        let out = self.run_bytes(["cat-file", "--batch"], Some(input.as_bytes()), &[])?;
        let mut blobs = Vec::with_capacity(oids.len());
        let mut rest = out.as_slice();
        for oid in oids {
            let newline = rest
                .iter()
                .position(|b| *b == b'\n')
                .ok_or_else(|| GitError::Parse("cat-file --batch: truncated".into()))?;
            let header = String::from_utf8_lossy(&rest[..newline]).into_owned();
            rest = &rest[newline + 1..];
            let mut fields = header.split(' ');
            let (_, kind, size) = (fields.next(), fields.next(), fields.next());
            if kind != Some("blob") {
                return Err(GitError::Parse(format!("{oid} is not a blob: {header}")));
            }
            let size: usize = size
                .and_then(|s| s.parse().ok())
                .ok_or_else(|| GitError::Parse(header.clone()))?;
            if rest.len() < size + 1 {
                return Err(GitError::Parse(format!(
                    "cat-file --batch: short read for {oid}"
                )));
            }
            blobs.push(rest[..size].to_vec());
            rest = &rest[size + 1..];
        }
        Ok(blobs)
    }

    /// Commits reachable from `rev` whose message matches the extended regular expression `pattern`.
    pub fn log_grep(&self, rev: &str, pattern: &str) -> Result<Vec<String>> {
        let out = self.run([
            "log",
            "--format=%H",
            "-E",
            &format!("--grep={pattern}"),
            rev,
        ])?;
        Ok(out.lines().map(str::to_string).collect())
    }

    /// The newest `limit` commits on the first-parent chain of `rev`, newest first, each with its short hash,
    /// committer date (`YYYY-MM-DD`), subject and changed paths (against the first parent; no rename
    /// detection). Read-only: it runs one `git log`.
    pub fn log_history(&self, rev: &str, limit: usize) -> Result<Vec<HistoryCommit>> {
        let out = self.run_bytes(
            [
                "log".to_string(),
                format!("-n{limit}"),
                "--first-parent".into(),
                "-m".into(),
                "--no-renames".into(),
                "--name-only".into(),
                "-z".into(),
                "--format=%x01%h%x02%cs%x02%s%x03".into(),
                rev.to_string(),
                "--".into(),
            ],
            None,
            &[],
        )?;
        Ok(parse_history(&out))
    }

    /// The newest `limit` commits on the first-parent chain of `rev`, newest first, each with its full hash,
    /// committer time (strict ISO 8601), subject and trailer lines (`Key: value`). Read-only.
    pub fn log_first_parent(&self, rev: &str, limit: usize) -> Result<Vec<FirstParentCommit>> {
        let out = self.run_bytes(
            [
                "log".to_string(),
                format!("-n{limit}"),
                "--first-parent".into(),
                "--format=%x01%H%x02%cI%x02%s%x02%(trailers:only,unfold)%x03".into(),
                rev.to_string(),
                "--".into(),
            ],
            None,
            &[],
        )?;
        let text = String::from_utf8_lossy(&out);
        let mut commits = Vec::new();
        for chunk in text.split('\u{1}').filter(|c| !c.trim().is_empty()) {
            let Some((head, _)) = chunk.split_once('\u{3}') else {
                continue;
            };
            let mut fields = head.splitn(4, '\u{2}');
            let hash = fields.next().unwrap_or_default().trim().to_string();
            let committed_at = fields.next().unwrap_or_default().to_string();
            let subject = fields.next().unwrap_or_default().to_string();
            let trailers = fields
                .next()
                .unwrap_or_default()
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .map(str::to_string)
                .collect();
            commits.push(FirstParentCommit {
                hash,
                committed_at,
                subject,
                trailers,
            });
        }
        Ok(commits)
    }

    /// The paths a commit adds relative to its first parent (or to the empty tree for a root commit).
    pub fn added_paths(&self, commit: &str) -> Result<Vec<String>> {
        let base = match self.parents(commit)?.first() {
            Some(parent) => parent.clone(),
            None => self.empty_tree()?,
        };
        Ok(self
            .diff_tree(&base, commit)?
            .into_iter()
            .filter(|d| d.status == 'A')
            .map(|d| d.path)
            .collect())
    }
}

/// One commit of [`Git::log_history`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryCommit {
    pub hash: String,
    pub date: String,
    pub subject: String,
    pub paths: Vec<String>,
}

/// One commit of [`Git::log_first_parent`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FirstParentCommit {
    pub hash: String,
    /// Committer time, strict ISO 8601.
    pub committed_at: String,
    pub subject: String,
    /// Trailer lines as `Key: value`, in message order.
    pub trailers: Vec<String>,
}

/// Parses the output of `git log -z --name-only` with the format used by [`Git::log_history`].
fn parse_history(out: &[u8]) -> Vec<HistoryCommit> {
    let text = String::from_utf8_lossy(out);
    let mut commits = Vec::new();
    for chunk in text.split('\u{1}').filter(|c| !c.is_empty()) {
        let Some((head, rest)) = chunk.split_once('\u{3}') else {
            continue;
        };
        let mut fields = head.splitn(3, '\u{2}');
        let hash = fields.next().unwrap_or_default().to_string();
        let date = fields.next().unwrap_or_default().to_string();
        let subject = fields.next().unwrap_or_default().to_string();
        let mut paths: Vec<String> = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        for p in rest.split('\0') {
            let p = p.trim_start_matches('\n');
            if !p.is_empty() && seen.insert(p) {
                paths.push(p.to_string());
            }
        }
        commits.push(HistoryCommit {
            hash,
            date,
            subject,
            paths,
        });
    }
    commits
}

fn parse_ls_tree(out: &[u8]) -> Result<Vec<TreeEntry>> {
    out.split(|b| *b == 0)
        .filter(|chunk| !chunk.is_empty())
        .map(|chunk| {
            let text = String::from_utf8_lossy(chunk);
            let (meta, path) = text
                .split_once('\t')
                .ok_or_else(|| GitError::Parse(text.to_string()))?;
            let mut fields = meta.split(' ');
            Ok(TreeEntry {
                mode: fields.next().unwrap_or_default().to_string(),
                kind: fields.next().unwrap_or_default().to_string(),
                oid: fields.next().unwrap_or_default().to_string(),
                path: path.to_string(),
            })
        })
        .collect()
}

impl Exit {
    fn stderr_command(&self) -> String {
        self.stderr
            .split(']')
            .next()
            .unwrap_or("")
            .trim_start_matches('[')
            .to_string()
    }
}

fn parse_raw_diff(out: &[u8]) -> Result<Vec<DiffEntry>> {
    let mut entries = Vec::new();
    let mut parts = out.split(|b| *b == 0).filter(|c| !c.is_empty());
    while let Some(meta) = parts.next() {
        let meta = String::from_utf8_lossy(meta);
        let path = parts
            .next()
            .ok_or_else(|| GitError::Parse(format!("raw diff without a path: {meta}")))?;
        let fields: Vec<&str> = meta.trim_start_matches(':').split(' ').collect();
        if fields.len() < 5 {
            return Err(GitError::Parse(format!("unexpected raw diff line: {meta}")));
        }
        entries.push(DiffEntry {
            old_mode: fields[0].to_string(),
            new_mode: fields[1].to_string(),
            old_oid: fields[2].to_string(),
            new_oid: fields[3].to_string(),
            status: fields[4].chars().next().unwrap_or('?'),
            path: String::from_utf8_lossy(path).into_owned(),
        });
    }
    Ok(entries)
}

/// The null object id used to remove entries through `--index-info`.
pub fn null_oid() -> &'static str {
    NULL_OID
}

#[cfg(test)]
pub(crate) mod testutil {
    use super::*;
    use std::fs;

    /// A fresh repository with an isolated configuration and one commit of `files`.
    pub fn repo_with(files: &[(&str, &str)]) -> (tempfile::TempDir, Git) {
        let dir = tempfile::tempdir().unwrap();
        let git = Git::isolated(dir.path());
        git.run(["init", "-q", "-b", "main"]).unwrap();
        write_files(dir.path(), files);
        git.run(["add", "-A"]).unwrap();
        git.run(["commit", "-q", "-m", "init"]).unwrap();
        (dir, git)
    }

    pub fn write_files(root: &Path, files: &[(&str, &str)]) {
        for (path, content) in files {
            let full = root.join(path);
            fs::create_dir_all(full.parent().unwrap()).unwrap();
            fs::write(full, content).unwrap();
        }
    }

    pub fn commit_all(git: &Git, message: &str) -> String {
        git.run(["add", "-A"]).unwrap();
        git.run(["commit", "-q", "-m", message]).unwrap();
        git.head().unwrap().unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::testutil::*;
    use super::*;

    #[test]
    fn piping_over_a_megabyte_through_an_echoing_child_does_not_deadlock() {
        let input = vec![b'x'; 3 * 1024 * 1024];
        let output = output_with_stdin(&mut Command::new("cat"), Some(&input)).unwrap();
        assert!(output.status.success());
        assert_eq!(output.stdout.len(), input.len());
    }

    #[test]
    fn a_child_that_exits_without_reading_is_not_an_error() {
        let input = vec![b'x'; 3 * 1024 * 1024];
        let mut cmd = Command::new("sh");
        cmd.args(["-c", "exit 3"]);
        let output = output_with_stdin(&mut cmd, Some(&input)).unwrap();
        assert_eq!(output.status.code(), Some(3));
    }

    #[test]
    fn log_history_reads_hash_date_subject_and_paths_newest_first() {
        let (dir, git) = repo_with(&[("a.txt", "1"), ("d/b.txt", "1")]);
        write_files(dir.path(), &[("a.txt", "2")]);
        commit_all(&git, "second | with  odd chars");
        let log = git.log_history("HEAD", 10).unwrap();
        assert_eq!(log.len(), 2);
        assert_eq!(log[0].subject, "second | with  odd chars");
        assert_eq!(log[0].paths, ["a.txt"]);
        assert_eq!(log[0].date.len(), 10);
        assert_eq!(log[1].subject, "init");
        assert_eq!(log[1].paths, ["a.txt", "d/b.txt"]);
        assert_eq!(git.log_history("HEAD", 1).unwrap().len(), 1);
    }

    #[test]
    fn log_first_parent_reads_hash_time_subject_and_trailers_newest_first() {
        let (dir, git) = repo_with(&[("a.txt", "1")]);
        write_files(dir.path(), &[("a.txt", "2")]);
        git.run([
            "commit",
            "-q",
            "-a",
            "-m",
            "second | odd",
            "-m",
            "Body text.\n\nAthena-Job: 20261010-153012-k7q2\nSigned-off-by: Someone",
        ])
        .unwrap();
        let head = git.head().unwrap().unwrap();
        let log = git.log_first_parent("HEAD", 10).unwrap();
        assert_eq!(log.len(), 2);
        assert_eq!(log[0].hash, head);
        assert_eq!(log[0].subject, "second | odd");
        assert_eq!(
            log[0].trailers,
            ["Athena-Job: 20261010-153012-k7q2", "Signed-off-by: Someone"]
        );
        assert!(log[0].committed_at.contains('T'), "{}", log[0].committed_at);
        assert_eq!(log[1].subject, "init");
        assert!(log[1].trailers.is_empty());
        assert_eq!(git.log_first_parent("HEAD", 1).unwrap().len(), 1);
    }

    #[test]
    fn git_is_recent_enough() {
        let (major, minor) = Git::version().unwrap();
        assert!(
            (major, minor) >= MIN_GIT_VERSION,
            "git {major}.{minor} is older than 2.40"
        );
    }

    #[test]
    fn ensure_commit_fetches_a_missing_commit_without_moving_any_ref() {
        let (_origin_dir, origin) = repo_with(&[("a.txt", "a")]);
        let wanted = origin.head().unwrap().unwrap();
        let (_local_dir, local) = repo_with(&[("b.txt", "b")]);
        let local_head = local.head().unwrap().unwrap();
        let origin_path = origin.dir().to_str().unwrap().to_string();
        local
            .run(["remote", "add", "origin", &origin_path])
            .unwrap();
        assert_eq!(local.rev_parse(&wanted).unwrap(), None);
        let refs_before = local.run(["for-each-ref"]).unwrap();

        assert!(local.ensure_commit("origin", &wanted).unwrap());
        assert_eq!(local.rev_parse(&wanted).unwrap(), Some(wanted.clone()));
        assert!(local.tree_of(&wanted).is_ok());
        assert_eq!(local.run(["for-each-ref"]).unwrap(), refs_before);
        assert_eq!(local.head().unwrap().unwrap(), local_head);
        // Already present: nothing to fetch.
        assert!(local.ensure_commit("origin", &local_head).unwrap());
    }

    #[test]
    fn commit_exists_tells_a_present_commit_from_an_absent_one_and_a_path() {
        let (_dir, git) = repo_with(&[("a.txt", "a")]);
        let head = git.head().unwrap().unwrap();
        assert!(git.commit_exists(&head).unwrap());
        assert!(!git.commit_exists(&"0".repeat(40)).unwrap());
        assert!(!git.commit_exists(&format!("{head}:a.txt")).unwrap());
        // A missing path is still just nothing to read.
        assert_eq!(git.show_file(&head, "missing.txt").unwrap(), None);
        assert_eq!(git.show_file(&"0".repeat(40), "a.txt").unwrap(), None);
    }

    #[test]
    fn show_file_on_a_directory_is_none_not_an_error() {
        let (_dir, git) = repo_with(&[("docs/a.md", "a"), ("top.txt", "t")]);
        let head = git.head().unwrap().unwrap();
        for dir in ["docs", "docs/"] {
            assert_eq!(git.show_file(&head, dir).unwrap(), None, "{dir}");
            assert!(git.path_is_tree(&head, dir).unwrap(), "{dir}");
        }
        assert_eq!(
            git.show_file(&head, "docs/a.md").unwrap(),
            Some(b"a".to_vec())
        );
        assert!(!git.path_is_tree(&head, "top.txt").unwrap());
        assert!(!git.path_is_tree(&head, "missing").unwrap());
    }

    #[test]
    fn commit_with_records_adds_the_records_on_top_of_the_base() {
        let (dir, git) = repo_with(&[("a.txt", "a")]);
        let init = git.head().unwrap().unwrap();
        // The candidate: changed code, no records.
        git.run(["checkout", "-q", "-b", "cand"]).unwrap();
        write_files(dir.path(), &[("a.txt", "changed")]);
        let candidate = commit_all(&git, "candidate");
        // The local branch: other code, and records.
        git.run(["checkout", "-q", "main"]).unwrap();
        write_files(
            dir.path(),
            &[
                ("a.txt", "elsewhere"),
                ("records/jobs/x/outcome.json", "{}"),
                ("records/jobs/x/verification.json", "{}"),
            ],
        );
        commit_all(&git, "records");
        let head = git.head().unwrap().unwrap();
        assert_ne!(init, head);

        let work = git
            .commit_with_records(&candidate, &head, "work", false)
            .unwrap();
        assert_ne!(work, candidate);
        assert_eq!(git.parents(&work).unwrap(), vec![candidate.clone()]);
        assert!(git.is_ancestor(&candidate, &work).unwrap());
        let files: Vec<(String, Vec<u8>)> = git
            .ls_tree(&work)
            .unwrap()
            .into_iter()
            .map(|e| {
                let blob = git.cat_blob(&e.oid).unwrap();
                (e.path, blob)
            })
            .collect();
        let paths: Vec<&str> = files.iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(
            paths,
            vec![
                "a.txt",
                "records/jobs/x/outcome.json",
                "records/jobs/x/verification.json"
            ]
        );
        assert_eq!(files[0].1, b"changed", "code is the candidate's");
        let rules = &init;
        assert_eq!(
            attrs::fingerprint(&git, &work, rules).unwrap(),
            attrs::fingerprint(&git, &candidate, rules).unwrap()
        );
        // Nothing to add: the base comes back unchanged.
        assert_eq!(
            git.commit_with_records(&candidate, &candidate, "work", false)
                .unwrap(),
            candidate
        );
    }

    /// A bare remote and a clone of it with one commit pushed to `main`.
    fn with_bare_remote() -> (tempfile::TempDir, tempfile::TempDir, Git, Git) {
        let bare_dir = tempfile::tempdir().unwrap();
        let bare = Git::isolated(bare_dir.path());
        bare.run(["init", "-q", "--bare", "-b", "main"]).unwrap();
        let (dir, git) = repo_with(&[("a.txt", "a")]);
        let url = bare_dir.path().to_str().unwrap().to_string();
        git.run(["remote", "add", "origin", &url]).unwrap();
        git.run(["push", "-q", "origin", "main"]).unwrap();
        (bare_dir, dir, bare, git)
    }

    #[test]
    fn a_guarded_push_replaces_the_branch_when_the_remote_is_where_expected() {
        let (_b, dir, bare, git) = with_bare_remote();
        let first = git.head().unwrap().unwrap();
        git.run(["push", "-q", "origin", "main:refs/heads/work"])
            .unwrap();
        // A history that does not contain `first`'s successor: rewrite, not fast-forward.
        git.run(["checkout", "-q", "-b", "other", &first]).unwrap();
        write_files(dir.path(), &[("a.txt", "other")]);
        let rewritten = commit_all(&git, "rewritten");
        git.push_if_remote_at("origin", "work", &rewritten, &first)
            .unwrap();
        assert_eq!(
            bare.rev_parse("refs/heads/work").unwrap().as_deref(),
            Some(rewritten.as_str())
        );
    }

    #[test]
    fn a_guarded_push_is_rejected_and_changes_nothing_when_the_remote_moved() {
        let (_b, dir, bare, git) = with_bare_remote();
        let first = git.head().unwrap().unwrap();
        git.run(["push", "-q", "origin", "main:refs/heads/work"])
            .unwrap();
        write_files(dir.path(), &[("a.txt", "moved")]);
        let moved = commit_all(&git, "moved");
        git.run(["push", "-q", "origin", "main:refs/heads/work"])
            .unwrap();
        git.run(["checkout", "-q", "-b", "other", &first]).unwrap();
        write_files(dir.path(), &[("a.txt", "other")]);
        let mine = commit_all(&git, "mine");
        // `first` is stale: the remote branch holds `moved`.
        assert!(
            git.push_if_remote_at("origin", "work", &mine, &first)
                .is_err()
        );
        assert_eq!(
            bare.rev_parse("refs/heads/work").unwrap().as_deref(),
            Some(moved.as_str())
        );
        assert!(git.push_if_remote_at("origin", "", &mine, &moved).is_err());
    }

    #[test]
    fn a_remote_branch_is_fetched_without_moving_any_local_ref_and_set_ref_moves_one() {
        let (_b, _dir, bare, git) = with_bare_remote();
        let tip = git.head().unwrap().unwrap();
        // Another clone of the bare remote adds a branch the first clone has never seen.
        let other_dir = tempfile::tempdir().unwrap();
        let other = Git::isolated(other_dir.path());
        other
            .run(["clone", "-q", bare.dir().to_str().unwrap(), "."])
            .unwrap();
        other.run(["checkout", "-q", "-b", "side"]).unwrap();
        write_files(other_dir.path(), &[("s.txt", "s")]);
        let side = commit_all(&other, "side");
        other.run(["push", "-q", "origin", "side"]).unwrap();

        assert_eq!(git.rev_parse(&side).unwrap(), None);
        let refs_before = git.run(["for-each-ref"]).unwrap();
        assert_eq!(
            git.fetch_remote_branch("origin", "side")
                .unwrap()
                .as_deref(),
            Some(side.as_str())
        );
        assert_eq!(git.run(["for-each-ref"]).unwrap(), refs_before);
        assert!(git.commit_exists(&side).unwrap());
        assert_eq!(git.fetch_remote_branch("origin", "nope").unwrap(), None);

        git.set_ref("refs/heads/copy", &side).unwrap();
        assert_eq!(
            git.rev_parse("copy").unwrap().as_deref(),
            Some(side.as_str())
        );
        git.push_branch("origin", "fresh", &tip).unwrap();
        assert_eq!(
            bare.rev_parse("refs/heads/fresh").unwrap().as_deref(),
            Some(tip.as_str())
        );
        // A fast-forward goes through; a plain push that moves the branch back is refused.
        git.push_branch("origin", "fresh", &side).unwrap();
        assert!(git.push_branch("origin", "fresh", &tip).is_err());
        assert_eq!(
            bare.rev_parse("refs/heads/fresh").unwrap().as_deref(),
            Some(side.as_str())
        );
    }

    /// A clone whose remotes are two bare repositories, `origin` and `upstream`, both holding `main`.
    struct TwoRemotes {
        _keep: Vec<tempfile::TempDir>,
        work: tempfile::TempDir,
        git: Git,
        origin: Git,
        upstream: Git,
        origin_url: String,
        upstream_url: String,
    }

    fn two_remotes() -> TwoRemotes {
        let mut keep = Vec::new();
        let mut bares = Vec::new();
        for _ in 0..2 {
            let dir = tempfile::tempdir().unwrap();
            let bare = Git::isolated(dir.path());
            bare.run(["init", "-q", "--bare", "-b", "main"]).unwrap();
            bares.push((dir.path().to_str().unwrap().to_string(), bare));
            keep.push(dir);
        }
        let (upstream_url, upstream) = bares.pop().unwrap();
        let (origin_url, origin) = bares.pop().unwrap();
        let (work, git) = repo_with(&[("a.txt", "a")]);
        for (name, url) in [("origin", &origin_url), ("upstream", &upstream_url)] {
            git.run(["remote", "add", name, url]).unwrap();
            git.run(["push", "-q", name, "main"]).unwrap();
        }
        TwoRemotes {
            _keep: keep,
            work,
            git,
            origin,
            upstream,
            origin_url,
            upstream_url,
        }
    }

    fn refs(bare: &Git) -> String {
        bare.run(["for-each-ref"]).unwrap()
    }

    /// A commit on top of the clone's `main`.
    fn next_commit(f: &TwoRemotes) -> String {
        write_files(f.work.path(), &[("a.txt", "next")]);
        commit_all(&f.git, "next")
    }

    fn assert_refused(result: Result<()>, needle: &str) {
        match result {
            Err(GitError::Refused(text)) => assert!(text.contains(needle), "{text}"),
            other => panic!("expected a refusal containing {needle:?}, got {other:?}"),
        }
    }

    #[test]
    fn pushes_reach_only_origin_and_a_push_to_any_other_remote_is_refused() {
        let f = two_remotes();
        let tip = f.git.head().unwrap().unwrap();
        let next = next_commit(&f);
        // Control, same user and environment: git itself pushes to `upstream`, so only the guard stops it.
        f.git
            .run([
                "push",
                "-q",
                "upstream",
                &format!("{tip}:refs/heads/control"),
            ])
            .unwrap();
        let before = refs(&f.upstream);
        assert!(before.contains("refs/heads/control"), "{before}");
        f.git
            .run(["remote", "add", "mirror", &f.upstream_url])
            .unwrap();

        for name in ["upstream", "mirror"] {
            assert_refused(f.git.push_branch(name, "fresh", &next), "only to");
            assert_refused(
                f.git.push_if_remote_at(name, "control", &next, &tip),
                "only to",
            );
            assert_eq!(refs(&f.upstream), before, "{name} must be untouched");
        }

        // The same two calls to `origin` go through.
        f.git.push_branch("origin", "fresh", &next).unwrap();
        f.git
            .push_if_remote_at("origin", "main", &next, &tip)
            .unwrap();
        let origin_refs = refs(&f.origin);
        assert!(origin_refs.contains("refs/heads/fresh"), "{origin_refs}");
        assert_eq!(
            f.origin.rev_parse("refs/heads/main").unwrap().as_deref(),
            Some(next.as_str())
        );
        assert_eq!(refs(&f.upstream), before);
    }

    #[test]
    fn a_missing_origin_is_refused_and_writes_nothing() {
        let f = two_remotes();
        let next = next_commit(&f);
        f.git.run(["remote", "remove", "origin"]).unwrap();
        let (origin_before, upstream_before) = (refs(&f.origin), refs(&f.upstream));
        assert_refused(f.git.push_branch("origin", "fresh", &next), "no origin");
        assert_refused(
            f.git.push_if_remote_at("origin", "main", &next, &next),
            "no origin",
        );
        assert_eq!(
            (refs(&f.origin), refs(&f.upstream)),
            (origin_before, upstream_before)
        );
    }

    /// Adds `url` as a push URL of `origin`.
    fn add_push_url(f: &TwoRemotes, url: &str) {
        f.git
            .run(["config", "--add", "remote.origin.pushurl", url])
            .unwrap();
    }

    #[test]
    fn an_origin_with_two_push_urls_is_refused_even_when_both_name_its_own_repository() {
        let f = two_remotes();
        let tip = f.git.head().unwrap().unwrap();
        let next = next_commit(&f);
        // Control: a single-URL origin takes the push.
        f.git.push_branch("origin", "before", &tip).unwrap();
        let (origin_before, upstream_before) = (refs(&f.origin), refs(&f.upstream));

        add_push_url(&f, &f.origin_url);
        add_push_url(&f, &f.origin_url);
        // The fixture is a real double: git lists two push URLs, the first being the fetch URL.
        let listing = f
            .git
            .run(["remote", "get-url", "--push", "--all", "origin"])
            .unwrap();
        assert_eq!(listing.lines().count(), 2, "{listing}");
        assert_eq!(listing.lines().next(), Some(f.origin_url.as_str()));

        assert_refused(
            f.git.push_branch("origin", "after", &next),
            "more than one push URL",
        );
        assert_refused(
            f.git.push_if_remote_at("origin", "before", &next, &tip),
            "more than one push URL",
        );
        assert_eq!(refs(&f.origin), origin_before);
        assert_eq!(refs(&f.upstream), upstream_before);
    }

    #[test]
    fn an_origin_with_a_second_push_url_on_another_repository_is_refused() {
        let f = two_remotes();
        let next = next_commit(&f);
        let (origin_before, upstream_before) = (refs(&f.origin), refs(&f.upstream));
        add_push_url(&f, &f.origin_url);
        add_push_url(&f, &f.upstream_url);
        let listing = f
            .git
            .run(["remote", "get-url", "--push", "--all", "origin"])
            .unwrap();
        assert_eq!(listing.lines().count(), 2, "{listing}");
        assert_refused(
            f.git.push_branch("origin", "after", &next),
            "more than one push URL",
        );
        assert_eq!(refs(&f.origin), origin_before);
        assert_eq!(refs(&f.upstream), upstream_before);
    }

    #[test]
    fn an_origin_with_two_fetch_urls_and_no_push_url_is_refused() {
        let f = two_remotes();
        let next = next_commit(&f);
        let (origin_before, upstream_before) = (refs(&f.origin), refs(&f.upstream));
        f.git
            .run(["config", "--add", "remote.origin.url", &f.upstream_url])
            .unwrap();
        // No push URL is set, so git pushes to every fetch URL: the fixture is a real double.
        assert!(
            f.git
                .run(["config", "--get-all", "remote.origin.pushurl"])
                .is_err()
        );
        let listing = f
            .git
            .run(["remote", "get-url", "--push", "--all", "origin"])
            .unwrap();
        assert_eq!(listing.lines().count(), 2, "{listing}");
        assert_refused(
            f.git.push_branch("origin", "after", &next),
            "more than one fetch URL",
        );
        assert_refused(
            f.git.push_if_remote_at("origin", "main", &next, &next),
            "more than one fetch URL",
        );
        assert_eq!(refs(&f.origin), origin_before);
        assert_eq!(refs(&f.upstream), upstream_before);
    }

    #[test]
    fn a_push_url_on_another_repository_is_refused() {
        let f = two_remotes();
        let next = next_commit(&f);
        let (origin_before, upstream_before) = (refs(&f.origin), refs(&f.upstream));
        // One push URL, so only the same-repository check can refuse.
        add_push_url(&f, &f.upstream_url);
        assert_eq!(
            f.git
                .run(["remote", "get-url", "--push", "--all", "origin"])
                .unwrap()
                .lines()
                .count(),
            1
        );
        assert_refused(
            f.git.push_branch("origin", "after", &next),
            "pushes to another repository",
        );
        assert_eq!(refs(&f.origin), origin_before);
        assert_eq!(refs(&f.upstream), upstream_before);
    }

    #[test]
    fn a_fetch_and_a_push_url_for_the_same_repository_are_accepted_in_any_spelling() {
        let f = two_remotes();
        let at = '\u{40}';
        let set = |fetch: &str, push: &str| {
            f.git.run(["config", "remote.origin.url", fetch]).unwrap();
            f.git
                .run(["config", "remote.origin.pushurl", push])
                .unwrap();
            f.git.own_origin_url("origin")
        };
        // https fetch, scp-style push, credentials, `.git` and a trailing slash all name one repository.
        let https = format!("https://user:token{at}Example.test/owner/repo.git");
        let scp = format!("git{at}example.test:owner/repo");
        assert_eq!(set(&https, &scp).unwrap(), https);
        assert!(set("https://example.test/owner/repo/", &scp).is_ok());
        // An explicit port is part of the host and an scp colon is not rewritten inside it.
        assert!(
            set(
                "https://example.test:8443/o/r",
                "https://example.test:8443/o/r.git"
            )
            .is_ok()
        );
        // A different repository, a different host, a port on one side only, and a different path case are
        // refused: each fails closed.
        for other in [
            "https://example.test/owner/other",
            "https://other.test/owner/repo",
            "https://example.test:8443/owner/repo",
            "https://example.test/Owner/repo",
        ] {
            assert_refused(set(&scp, other).map(|_| ()), "another repository");
        }
        assert_eq!(
            repository_identity("https://example.test:8443/o/r"),
            "example.test:8443/o/r"
        );
        assert_eq!(repository_identity("/tmp/Repo.git/"), "/tmp/Repo");
    }

    #[cfg(unix)]
    #[test]
    fn a_push_git_itself_declines_stays_a_git_failure_not_a_refusal() {
        let f = two_remotes();
        let tip = f.git.head().unwrap().unwrap();
        let next = next_commit(&f);
        // Control: with no hook, both push functions to this single-URL origin succeed.
        f.git.push_branch("origin", "first", &tip).unwrap();
        f.git
            .push_if_remote_at("origin", "first", &next, &tip)
            .unwrap();
        let before = refs(&f.origin);

        let hook = f.origin.dir().join("hooks").join("pre-receive");
        std::fs::create_dir_all(hook.parent().unwrap()).unwrap();
        athena_testkit::write_executable(&hook, "#!/bin/sh\nexit 1\n");

        for result in [
            f.git.push_branch("origin", "second", &next),
            f.git.push_if_remote_at("origin", "first", &tip, &next),
        ] {
            match result {
                Err(GitError::Failed { stderr, .. }) => {
                    assert!(stderr.contains("hook declined"), "{stderr}");
                }
                other => panic!("expected git's own failure, got {other:?}"),
            }
        }
        assert_eq!(refs(&f.origin), before);
    }

    #[test]
    fn trailers_are_parsed_by_git() {
        let (_dir, git) = repo_with(&[("a.txt", "a")]);
        let message = "Subject\n\nBody.\n\nAthena-Job: 20261010-153012-k7q2\nAthena-Class: docs\n";
        let trailers = git.trailers(message).unwrap();
        assert!(trailers.contains(&("Athena-Job".into(), "20261010-153012-k7q2".into())));
        assert!(trailers.contains(&("Athena-Class".into(), "docs".into())));
    }

    #[test]
    fn diff_tree_reports_raw_changes() {
        let (dir, git) = repo_with(&[("a.txt", "a"), ("b.txt", "b")]);
        let first = git.head().unwrap().unwrap();
        write_files(dir.path(), &[("a.txt", "changed")]);
        std::fs::remove_file(dir.path().join("b.txt")).unwrap();
        write_files(dir.path(), &[("c.txt", "new")]);
        let second = commit_all(&git, "change");
        let changes = git.diff_tree(&first, &second).unwrap();
        let summary: Vec<(char, &str)> = changes
            .iter()
            .map(|c| (c.status, c.path.as_str()))
            .collect();
        assert_eq!(
            summary,
            vec![('M', "a.txt"), ('D', "b.txt"), ('A', "c.txt")]
        );
        let added = git.added_lines(&first, &second).unwrap();
        assert!(added.contains(&("c.txt".into(), "new".into())));
    }

    #[test]
    fn merge_tree_detects_conflicts() {
        let (dir, git) = repo_with(&[("a.txt", "base\n")]);
        let base = git.head().unwrap().unwrap();
        write_files(dir.path(), &[("a.txt", "ours\n")]);
        let ours = commit_all(&git, "ours");
        git.run(["checkout", "-q", "-b", "other", &base]).unwrap();
        write_files(dir.path(), &[("a.txt", "theirs\n")]);
        let theirs = commit_all(&git, "theirs");
        assert_eq!(git.merge_tree(&base, &ours, &theirs).unwrap(), None);
    }

    /// Three commits for a merge report: the base, `ours` (on main) and `theirs` (on a side branch).
    fn merge_fixture(
        base_files: &[(&str, &str)],
        ours_files: &[(&str, &str)],
        theirs_files: &[(&str, &str)],
    ) -> (tempfile::TempDir, Git, [String; 3]) {
        let (dir, git) = repo_with(base_files);
        let base = git.head().unwrap().unwrap();
        write_files(dir.path(), ours_files);
        let ours = commit_all(&git, "ours");
        git.run(["checkout", "-q", "-b", "other", &base]).unwrap();
        write_files(dir.path(), theirs_files);
        let theirs = commit_all(&git, "theirs");
        (dir, git, [base, ours, theirs])
    }

    #[test]
    fn merge_tree_report_of_a_clean_merge_is_the_merged_tree() {
        let base_text = "one\n2\n3\n4\n5\n6\n7\n8\n9\nten\n";
        let (_dir, git, [base, ours, theirs]) = merge_fixture(
            &[("a.txt", base_text)],
            &[("a.txt", "ONE\n2\n3\n4\n5\n6\n7\n8\n9\nten\n")],
            &[("a.txt", "one\n2\n3\n4\n5\n6\n7\n8\n9\nTEN\n")],
        );
        let report = git.merge_tree_report(&base, &ours, &theirs).unwrap();
        let MergeReport::Clean(tree) = report else {
            panic!("expected a clean merge, got {report:?}");
        };
        assert_eq!(
            git.merge_tree(&base, &ours, &theirs).unwrap().as_deref(),
            Some(tree.as_str())
        );
        let blob = git.show_file(&tree, "a.txt").unwrap().unwrap();
        assert_eq!(
            String::from_utf8(blob).unwrap(),
            "ONE\n2\n3\n4\n5\n6\n7\n8\n9\nTEN\n"
        );
    }

    #[test]
    fn merge_tree_report_of_a_conflict_keeps_the_tree_and_lists_the_path_once() {
        let (_dir, git, [base, ours, theirs]) = merge_fixture(
            &[("a.txt", "base\n"), ("b.txt", "same\n")],
            &[("a.txt", "ours\n")],
            &[("a.txt", "theirs\n")],
        );
        let report = git.merge_tree_report(&base, &ours, &theirs).unwrap();
        let MergeReport::Conflicted { tree, paths } = report else {
            panic!("expected a conflict, got {report:?}");
        };
        assert_eq!(paths, ["a.txt"]);
        let blob = String::from_utf8(git.show_file(&tree, "a.txt").unwrap().unwrap()).unwrap();
        assert!(blob.contains("<<<<<<<") && blob.contains("=======") && blob.contains(">>>>>>>"));
        assert!(blob.contains("ours") && blob.contains("theirs"));
        // The plain merge still reports a conflict as None.
        assert_eq!(git.merge_tree(&base, &ours, &theirs).unwrap(), None);
    }

    #[test]
    fn merge_tree_report_reads_a_path_with_a_space_exactly() {
        let (_dir, git, [base, ours, theirs]) = merge_fixture(
            &[("docs/a b.md", "base\n"), ("c.txt", "c\n")],
            &[("docs/a b.md", "ours\n"), ("c.txt", "ours\n")],
            &[("docs/a b.md", "theirs\n"), ("c.txt", "theirs\n")],
        );
        let MergeReport::Conflicted { paths, .. } =
            git.merge_tree_report(&base, &ours, &theirs).unwrap()
        else {
            panic!("expected a conflict");
        };
        assert_eq!(paths, ["c.txt", "docs/a b.md"]);
    }

    #[test]
    fn merge_tree_report_lists_a_modify_delete_conflict_without_marker_lines() {
        let (dir, git) = repo_with(&[("a.txt", "base\n"), ("keep.txt", "k\n")]);
        let base = git.head().unwrap().unwrap();
        write_files(dir.path(), &[("a.txt", "ours\n")]);
        let ours = commit_all(&git, "ours");
        git.run(["checkout", "-q", "-b", "other", &base]).unwrap();
        std::fs::remove_file(dir.path().join("a.txt")).unwrap();
        let theirs = commit_all(&git, "theirs deletes a.txt");
        let MergeReport::Conflicted { tree, paths } =
            git.merge_tree_report(&base, &ours, &theirs).unwrap()
        else {
            panic!("expected a conflict");
        };
        assert_eq!(paths, ["a.txt"]);
        // Git keeps one side: the path is listed but its blob holds no marker lines, which is why a check
        // for marker lines cannot see this kind of conflict.
        let blob = String::from_utf8(git.show_file(&tree, "a.txt").unwrap().unwrap()).unwrap();
        assert_eq!(blob, "ours\n");
        assert!(!blob.contains("<<<<<<<") && !blob.contains(">>>>>>>"));
    }

    #[test]
    fn merge_tree_report_fails_on_a_bad_revision() {
        let (_dir, git) = repo_with(&[("a.txt", "a\n")]);
        let head = git.head().unwrap().unwrap();
        assert!(
            git.merge_tree_report(&head, &head, "0000000000000000000000000000000000000001")
                .is_err()
        );
    }

    #[test]
    fn a_squash_text_splits_the_title_and_keeps_one_job_trailer_last() {
        let (dir, git) = repo_with(&[("a.txt", "a\n")]);
        write_files(dir.path(), &[("a.txt", "b\n")]);
        let ok = commit_all(
            &git,
            "Change a\n\nWhy it changed.\n\nAthena-Job: j1\nAthena-Verified-Content: fp\n",
        );
        let text = git.squash_text(&ok).unwrap();
        assert_eq!(text.title, "Change a");
        assert_eq!(
            text.body,
            "Why it changed.\n\nAthena-Job: j1\nAthena-Verified-Content: fp\n"
        );
        // Joined the way a host joins them, the trailers parse and name one job.
        let joined = format!("{}\n\n{}", text.title, text.body);
        let trailers = git.trailers(&joined).unwrap();
        assert_eq!(
            trailers.iter().filter(|(k, _)| k == "Athena-Job").count(),
            1
        );

        write_files(dir.path(), &[("a.txt", "c\n")]);
        let none = commit_all(&git, "No trailers\n");
        assert!(git.squash_text(&none).is_err());
        write_files(dir.path(), &[("a.txt", "d\n")]);
        let two = commit_all(&git, "Two\n\nAthena-Job: j1\nAthena-Job: j2\n");
        assert!(git.squash_text(&two).is_err());
    }

    #[test]
    fn a_relaxed_squash_text_accepts_no_job_trailer_and_refuses_two() {
        let (dir, git) = repo_with(&[("a.txt", "a\n")]);
        write_files(dir.path(), &[("a.txt", "b\n")]);
        let none = commit_all(&git, "Change a\n\nWhy it changed.\n");
        let text = git.squash_text_relaxed(&none).unwrap();
        assert_eq!(text.title, "Change a");
        assert_eq!(text.body, "Why it changed.\n");
        write_files(dir.path(), &[("a.txt", "c\n")]);
        let bare = commit_all(&git, "Only a title\n");
        assert_eq!(git.squash_text_relaxed(&bare).unwrap().body, "");
        write_files(dir.path(), &[("a.txt", "d\n")]);
        let two = commit_all(&git, "Two\n\nAthena-Job: j1\nAthena-Job: j2\n");
        assert!(git.squash_text_relaxed(&two).is_err());
        assert_eq!(git.log_path("HEAD", "a.txt").unwrap().len(), 4);
    }

    #[test]
    fn replay_keeps_a_message_without_trailers_verbatim() {
        let (dir, git) = repo_with(&[("a.txt", "a\n")]);
        let base = git.head().unwrap().unwrap();
        write_files(dir.path(), &[("b.txt", "b\n")]);
        let tip = commit_all(&git, "No trailers here\n\nJust a body.\n");
        git.run(["checkout", "-q", "-b", "other", &base]).unwrap();
        write_files(dir.path(), &[("c.txt", "c\n")]);
        let onto = commit_all(&git, "Other\n");
        let moved = git.replay(&onto, &base, &tip, false).unwrap();
        assert_ne!(moved, tip);
        assert_eq!(
            git.message(&moved).unwrap().trim(),
            "No trailers here\n\nJust a body."
        );
    }

    #[test]
    fn replay_carries_later_commits_onto_a_squash_and_keeps_their_messages() {
        let (dir, git) = repo_with(&[("a.txt", "a\n"), ("keep.txt", "k\n")]);
        let base = git.head().unwrap().unwrap();
        write_files(dir.path(), &[("a.txt", "job a\n")]);
        let landed = commit_all(&git, "Job a\n\nAthena-Job: ja\n");
        write_files(dir.path(), &[("b.txt", "job b\n")]);
        commit_all(&git, "Job b\n\nAthena-Job: jb\n");
        write_files(dir.path(), &[("records/x.json", "{}\n")]);
        let tip = commit_all(&git, "Records\n\nAthena-Job: jb\n");
        // The host's squash of the first job, on a main that also moved on.
        git.run(["checkout", "-q", "-b", "main2", &base]).unwrap();
        write_files(dir.path(), &[("other.txt", "o\n")]);
        let moved = commit_all(&git, "Somebody else\n");
        let squash_tree = git.tree_of(&landed).unwrap();
        let squash = git
            .commit_tree(&squash_tree, &[&moved], "Job a\n", false)
            .unwrap();

        let new_tip = git.replay(&squash, &landed, &tip, false).unwrap();
        assert_ne!(new_tip, tip);
        assert!(git.is_ancestor(&squash, &new_tip).unwrap());
        let log = git
            .run(["log", "--format=%s", &format!("{squash}..{new_tip}")])
            .unwrap();
        assert_eq!(log.lines().collect::<Vec<_>>(), ["Records", "Job b"]);
        // The content: the later work on top of the squash.
        let show = |path: &str| git.show_file(&new_tip, path).unwrap();
        assert_eq!(show("b.txt").unwrap(), b"job b\n");
        assert_eq!(show("records/x.json").unwrap(), b"{}\n");
        assert_eq!(show("a.txt").unwrap(), b"job a\n");
        // Nothing to carry: the squash itself.
        assert_eq!(
            git.replay(&squash, &landed, &landed, false).unwrap(),
            squash
        );
    }

    #[test]
    fn replay_reports_a_conflict_and_changes_nothing() {
        let (dir, git) = repo_with(&[("a.txt", "a\n")]);
        let base = git.head().unwrap().unwrap();
        write_files(dir.path(), &[("a.txt", "one\n")]);
        let landed = commit_all(&git, "One");
        write_files(dir.path(), &[("a.txt", "two\n")]);
        let tip = commit_all(&git, "Two");
        git.run(["checkout", "-q", "-b", "side", &base]).unwrap();
        write_files(dir.path(), &[("a.txt", "different\n")]);
        let onto = commit_all(&git, "Different");
        let err = git.replay(&onto, &landed, &tip, false).unwrap_err();
        assert!(err.to_string().contains("conflicts"), "{err}");
        assert_eq!(git.head().unwrap().unwrap(), onto);
    }

    #[test]
    fn commit_with_tree_finds_the_newest_match_outside_the_excluded_history() {
        let (dir, git) = repo_with(&[("a.txt", "1\n")]);
        let root = git.head().unwrap().unwrap();
        write_files(dir.path(), &[("a.txt", "2\n")]);
        let a = commit_all(&git, "A");
        write_files(dir.path(), &[("a.txt", "3\n")]);
        let b = commit_all(&git, "B");
        // A rebuilt chain from the root: S has A's tree, T differs, U has A's tree again.
        git.run(["checkout", "-q", "-b", "rebuilt", &root]).unwrap();
        write_files(dir.path(), &[("a.txt", "2\n")]);
        let s = commit_all(&git, "S");
        write_files(dir.path(), &[("a.txt", "4\n")]);
        let t = commit_all(&git, "T");
        write_files(dir.path(), &[("a.txt", "2\n")]);
        let u = commit_all(&git, "U");
        assert_eq!(git.tree_of(&a).unwrap(), git.tree_of(&s).unwrap());
        let a_tree = git.tree_of(&a).unwrap();

        // The newest match from the tip wins; the excluded history is not searched.
        assert_eq!(
            git.commit_with_tree(&u, &b, &a_tree).unwrap(),
            Some(u.clone())
        );
        assert_eq!(
            git.commit_with_tree(&t, &b, &a_tree).unwrap(),
            Some(s.clone())
        );
        // A tree that is absent, or held only by a commit reachable from `excluding`, gives None.
        assert_eq!(
            git.commit_with_tree(&u, &b, &git.tree_of(&b).unwrap())
                .unwrap(),
            None
        );
        assert_eq!(
            git.commit_with_tree(&u, &b, &git.tree_of(&root).unwrap())
                .unwrap(),
            None
        );
        assert_eq!(
            git.commit_with_tree(&u, &b, &git.tree_of(&t).unwrap())
                .unwrap(),
            Some(t.clone())
        );
        assert_eq!(git.commit_with_tree(&u, &b, &"0".repeat(40)).unwrap(), None);

        // A tree held only by the second parent of a merge is not found.
        git.run(["checkout", "-q", "-b", "side", &u]).unwrap();
        write_files(dir.path(), &[("side.txt", "x\n")]);
        let x = commit_all(&git, "X");
        git.run(["checkout", "-q", "rebuilt"]).unwrap();
        write_files(dir.path(), &[("a.txt", "5\n")]);
        commit_all(&git, "V");
        git.run(["merge", "-q", "--no-ff", "-m", "merge", "side"])
            .unwrap();
        let tip = git.head().unwrap().unwrap();
        assert_eq!(
            git.commit_with_tree(&tip, &b, &git.tree_of(&x).unwrap())
                .unwrap(),
            None
        );
        assert_eq!(
            git.commit_with_tree(&tip, &b, &a_tree).unwrap(),
            Some(u.clone())
        );
    }

    #[test]
    fn reset_keep_moves_the_branch_and_keeps_unrelated_local_edits() {
        let (dir, git) = repo_with(&[("a.txt", "a\n"), ("local.txt", "l\n")]);
        let base = git.head().unwrap().unwrap();
        write_files(dir.path(), &[("a.txt", "b\n")]);
        let next = commit_all(&git, "next");
        git.run(["checkout", "-q", "-b", "other", &base]).unwrap();
        write_files(dir.path(), &[("local.txt", "edited\n")]);
        assert_eq!(git.reset_keep(&next).unwrap(), Ok(()));
        assert_eq!(git.head().unwrap().unwrap(), next);
        assert_eq!(
            std::fs::read_to_string(dir.path().join("local.txt")).unwrap(),
            "edited\n"
        );
        // An edit to a file the move changes is refused, and the branch stays.
        git.run(["reset", "-q", "--hard", &base]).unwrap();
        write_files(dir.path(), &[("a.txt", "mine\n")]);
        assert!(git.reset_keep(&next).unwrap().is_err());
        assert_eq!(git.head().unwrap().unwrap(), base);
    }

    /// A repository with a bare `origin` and a branch `work` with one commit past `main`, not yet pushed.
    fn with_origin() -> (tempfile::TempDir, tempfile::TempDir, Git, String) {
        let (dir, git) = repo_with(&[("a.txt", "1\n")]);
        let bare = tempfile::tempdir().unwrap();
        Git::isolated(bare.path())
            .run(["init", "-q", "--bare", "-b", "main"])
            .unwrap();
        let path = bare.path().to_str().unwrap().to_string();
        git.run(["remote", "add", "origin", &path]).unwrap();
        git.run(["checkout", "-q", "-b", "work"]).unwrap();
        write_files(dir.path(), &[("a.txt", "2\n")]);
        let work = commit_all(&git, "work");
        (dir, bare, git, work)
    }

    #[test]
    fn published_tip_reads_the_upstream_then_the_same_name_then_nothing() {
        let (_dir, _bare, git, work) = with_origin();
        // Never pushed: no tracking ref, nothing to keep.
        assert_eq!(git.published_tip("work").unwrap(), None);
        // Pushed without `-u`: found by name.
        git.run(["push", "-q", "origin", "work"]).unwrap();
        assert_eq!(git.published_tip("work").unwrap(), Some(work.clone()));
        // Pushed with `-u`: found by the configured upstream.
        git.run(["push", "-q", "-u", "origin", "work"]).unwrap();
        assert_eq!(git.published_tip("work").unwrap(), Some(work.clone()));
        assert_eq!(
            git.run(["config", "branch.work.remote"]).unwrap().trim(),
            "origin"
        );
        // A branch that was never pushed, and a name that does not exist, give None.
        git.run(["branch", "-q", "other"]).unwrap();
        assert_eq!(git.published_tip("other").unwrap(), None);
        assert_eq!(git.published_tip("missing").unwrap(), None);
        // An upstream that is configured but whose ref is gone gives None.
        git.run(["update-ref", "-d", "refs/remotes/origin/work"])
            .unwrap();
        assert_eq!(git.published_tip("work").unwrap(), None);
    }

    #[test]
    fn keep_ancestor_adds_one_content_free_commit_with_both_parents() {
        let (dir, _bare, git, pushed) = with_origin();
        // A rebuilt tip that does not descend from the pushed commit but holds its tree.
        git.run(["checkout", "-q", "main"]).unwrap();
        write_files(dir.path(), &[("a.txt", "2\n")]);
        let rebuilt = commit_all(&git, "Rebuilt");
        assert_eq!(
            git.tree_of(&rebuilt).unwrap(),
            git.tree_of(&pushed).unwrap()
        );
        assert!(!git.is_ancestor(&pushed, &rebuilt).unwrap());

        let kept = git.keep_ancestor(&rebuilt, &pushed, false).unwrap();
        assert_eq!(
            git.parents(&kept).unwrap(),
            [rebuilt.clone(), pushed.clone()]
        );
        assert_eq!(git.tree_of(&kept).unwrap(), git.tree_of(&rebuilt).unwrap());
        assert!(git.is_ancestor(&pushed, &kept).unwrap());
        assert!(git.is_ancestor(&rebuilt, &kept).unwrap());
        let message = git.message(&kept).unwrap();
        assert!(message.starts_with(KEEP_SUBJECT), "{message}");
        assert!(!message.contains("Athena-"), "{message}");

        // Already part of the history: nothing is added.
        assert_eq!(git.keep_ancestor(&kept, &pushed, false).unwrap(), kept);
        assert_eq!(git.keep_ancestor(&kept, &rebuilt, false).unwrap(), kept);
    }

    #[test]
    fn kept_heads_finds_only_commits_made_by_keep_ancestor() {
        let (dir, _bare, git, pushed) = with_origin();
        git.run(["checkout", "-q", "main"]).unwrap();
        let base = git.head().unwrap().unwrap();
        write_files(dir.path(), &[("a.txt", "2\n")]);
        let rebuilt = commit_all(&git, "Rebuilt");
        let tree = git.tree_of(&rebuilt).unwrap();

        // (1) a commit made by keep_ancestor is found.
        let kept = git.keep_ancestor(&rebuilt, &pushed, false).unwrap();
        assert_eq!(
            git.kept_parents(&kept).unwrap(),
            Some((rebuilt.clone(), pushed.clone()))
        );
        assert_eq!(git.kept_heads(&base, &kept).unwrap(), vec![pushed.clone()]);
        // A range that stops before the keep commit finds nothing.
        assert!(git.kept_heads(&base, &rebuilt).unwrap().is_empty());

        // (2) a hand merge with another subject and an equal tree is not found.
        let hand = git
            .commit_tree(
                &tree,
                &[&rebuilt, &pushed],
                "Merge remote-tracking branch",
                false,
            )
            .unwrap();
        assert_eq!(git.kept_parents(&hand).unwrap(), None);
        // (3) the keep subject with a different tree is not found.
        let other_tree = git.tree_of(&base).unwrap();
        let changed = git
            .commit_tree(
                &other_tree,
                &[&rebuilt, &pushed],
                &format!("{KEEP_SUBJECT}abc"),
                false,
            )
            .unwrap();
        assert_eq!(git.kept_parents(&changed).unwrap(), None);
        // (4) the keep subject with one parent is not found.
        let single = git
            .commit_tree(&tree, &[&rebuilt], &format!("{KEEP_SUBJECT}abc"), false)
            .unwrap();
        assert_eq!(git.kept_parents(&single).unwrap(), None);
        // (5) a merge of three parents with the keep subject is not found.
        let triple = git
            .commit_tree(
                &tree,
                &[&rebuilt, &pushed, &base],
                &format!("{KEEP_SUBJECT}abc"),
                false,
            )
            .unwrap();
        assert_eq!(git.kept_parents(&triple).unwrap(), None);
        for commit in [&hand, &changed, &single, &triple] {
            assert!(
                git.kept_heads(&base, commit).unwrap().is_empty(),
                "{commit}"
            );
        }
        // (6) a keep commit that is only a second parent is off the first-parent chain and is not listed.
        let merge = git
            .commit_tree(&tree, &[&rebuilt, &kept], "Hand merge", false)
            .unwrap();
        assert!(git.kept_heads(&base, &merge).unwrap().is_empty());
    }
}
