//! Git. Nothing an agent wrote may run outside its sandbox, and a git repository offers many places for that: hooks,
//! filters, a file system monitor, included configuration, and others in versions to come. So the engine never runs git
//! in a clone that an agent has touched. It owns a bare mirror and runs git only there, without the user's settings
//! unless it talks to a remote. An agent's commits are taken over as plain objects, whose names are worked out again,
//! and its other files through an index of the mirror. What is scanned, tested and published is made in the mirror.

use crate::outage;
use anyhow::{Context, Result, bail};
use std::ffi::OsStr;
use std::fs;
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::Duration;

/// Git runs under this name so that nobody's personal name or address ends up in a commit.
const NAME: &str = "The small core";
const EMAIL: &str = "small-core@localhost";

/// The ways git may reach another repository. Others, such as `ext::`, run any command an address names.
const TRANSPORTS: &str = "file:http:https:ssh";

/// How long a git command may take that talks to no remote. Something planted in a clone, such as a named pipe where git
/// expects a file, could keep it waiting for ever.
const LIMIT: Duration = Duration::from_secs(10 * 60);
/// How long a git command that was told to stop gets to remove its lock files.
const LAST_WORDS: Duration = Duration::from_secs(10);

/// A file of this many bytes is left out of the history of a source. Pictures and recordings get that large and hardly
/// compress; source code rarely does.
pub const LARGE: u64 = 2 << 20;

/// Claude Code's sandbox puts empty placeholders with these names in the working directory while a command runs,
/// and leaves them behind when it is killed.
const PLACEHOLDERS: [&str; 16] = [
    ".bash_profile",
    ".bashrc",
    ".claude",
    ".gitconfig",
    ".gitmodules",
    ".idea",
    ".mcp.json",
    ".profile",
    ".ripgreprc",
    ".vscode",
    ".zprofile",
    ".zshrc",
    ".zshenv",
    ".zlogin",
    ".bash_login",
    ".bash_logout",
];

/// A repository, named by its git directory.
#[derive(Clone)]
pub struct Git {
    pub dir: PathBuf,
    /// For each command that talks to no remote.
    pub limit: Duration,
}

pub enum Merge {
    Clean(String),
    Conflict(Vec<String>),
}

/// Git without any settings but the repository's own.
pub fn command() -> Command {
    let mut command = command_with_user_settings();
    for name in ["GIT_CONFIG_COUNT", "GIT_CONFIG_PARAMETERS"] {
        command.env_remove(name);
    }
    command.env("GIT_CONFIG_GLOBAL", "/dev/null").env("GIT_CONFIG_SYSTEM", "/dev/null");
    command
}

/// For talking to a remote, which may need the user's proxy or credentials.
fn command_with_user_settings() -> Command {
    let mut command = Command::new("git");
    for name in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"] {
        command.env_remove(name);
    }
    for (name, value) in [
        ("GIT_AUTHOR_NAME", NAME),
        ("GIT_AUTHOR_EMAIL", EMAIL),
        ("GIT_COMMITTER_NAME", NAME),
        ("GIT_COMMITTER_EMAIL", EMAIL),
        ("GIT_TERMINAL_PROMPT", "0"),
        ("GIT_NO_LAZY_FETCH", "1"),
        ("GIT_ALLOW_PROTOCOL", TRANSPORTS),
        ("LC_ALL", "C"),
    ] {
        command.env(name, value);
    }
    // No hooks, no signing with the user's key, and plain file names in output.
    for setting in [
        "core.hooksPath=/dev/null",
        "core.fsmonitor=false",
        "commit.gpgSign=false",
        "core.quotePath=false",
        "push.negotiate=false",
        "gc.auto=0",
    ] {
        command.args(["-c", setting]);
    }
    crate::agent::dies_with_the_engine(&mut command);
    command
}

fn finish(what: &str, output: Output) -> Result<String> {
    Ok(String::from_utf8_lossy(&succeed(what, output)?).trim_end().to_owned())
}

fn succeed(what: &str, output: Output) -> Result<Vec<u8>> {
    if !output.status.success() {
        let errors = String::from_utf8_lossy(&output.stderr);
        bail!("git {what} failed: {}", crate::home::tail(errors.trim(), 2000));
    }
    Ok(output.stdout)
}

/// Runs a git command that talks to no remote.
pub fn local(command: &mut Command) -> Result<Output> {
    feed(command, b"", LIMIT)
}

/// Deletes the lock files that git commands left behind in a repository when they were killed. Only for a repository that
/// nobody else is using, and never for an agent's clone: `locks_left_in_a_clone_do_not_stop_the_engine` says why.
pub fn remove_locks(dir: &Path) -> Result<()> {
    if !dir.exists() {
        return Ok(());
    }
    for entry in fs::read_dir(dir).with_context(|| format!("cannot read {}", dir.display()))? {
        let (path, kind) = entry.and_then(|entry| Ok((entry.path(), entry.file_type()?)))?;
        if kind.is_dir() {
            remove_locks(&path)?;
        } else if path.extension().is_some_and(|end| end == "lock") {
            fs::remove_file(&path).with_context(|| format!("cannot remove {}", path.display()))?;
        }
    }
    Ok(())
}

/// Every git command that talks to a remote, run with the user's settings in the repository `dir`, if it needs one.
/// An address or a name may come from an agent, so none is ever taken for an option. An outage is told from other failures.
fn remote(dir: Option<&Path>, command: &str, options: &[&str], url: &str, names: &[&str]) -> Result<String> {
    let mut git = command_with_user_settings();
    if let Some(dir) = dir {
        git.arg("--git-dir").arg(dir);
    }
    let output = git.arg(command).args(options).args(["--", url]).args(names).output().context("cannot run git")?;
    let errors = String::from_utf8_lossy(&output.stderr).into_owned();
    finish(command, output).map_err(|error| outage::remote_error(&errors, error.to_string()))
}

impl Git {
    pub fn at(dir: PathBuf) -> Git {
        Git { dir, limit: LIMIT }
    }

    /// The engine's own mirror. What is there already stays, and what an interrupted first use left out is added.
    pub fn mirror(dir: PathBuf) -> Result<Git> {
        let git = Git::at(dir);
        finish("init", local(command().args(["init", "-q", "--bare"]).arg(&git.dir))?)?;
        git.run(&["config", "uploadpack.allowAnySHA1InWant", "true"])?;
        Ok(git)
    }

    fn here(&self) -> Command {
        let mut command = command();
        command.arg("--git-dir").arg(&self.dir);
        command
    }

    pub fn output(&self, args: &[&str]) -> Result<Output> {
        feed(self.here().args(args), b"", self.limit)
    }

    pub fn run(&self, args: &[&str]) -> Result<String> {
        finish(args[0], self.output(args)?)
    }

    pub fn push(&self, url: &str, refspec: &str) -> Result<()> {
        remote(Some(&self.dir), "push", &["-q"], url, &[refspec]).map(drop)
    }

    /// Copies a remote branch to `to`. Returns its commit, or nothing when the remote has no such branch.
    pub fn fetch(&self, url: &str, branch: &str, to: &str) -> Result<Option<String>> {
        if remote_commit(url, branch)?.is_none() {
            return Ok(None);
        }
        let refspec = format!("+refs/heads/{branch}:{to}");
        patiently(url, || remote(Some(&self.dir), "fetch", &["-q", "--no-tags"], url, &[&refspec]))?;
        self.commit(to).map(Some)
    }

    pub fn commit(&self, name: &str) -> Result<String> {
        self.run(&["rev-parse", "--verify", "-q", &format!("{name}^{{commit}}")])
            .with_context(|| format!("there is no commit {name}"))
    }

    pub fn tree(&self, commit: &str) -> Result<String> {
        self.run(&["rev-parse", &format!("{commit}^{{tree}}")])
    }

    pub fn file(&self, commit: &str, path: &str) -> Result<Option<String>> {
        if self.run(&["ls-tree", "--name-only", commit, "--", path])?.is_empty() {
            return Ok(None);
        }
        self.run(&["show", &format!("{commit}:{path}")]).map(Some)
    }

    pub fn contains(&self, branch: &str, commit: &str) -> Result<bool> {
        let output = self.output(&["merge-base", "--is-ancestor", commit, branch])?;
        match output.status.code() {
            Some(0) => Ok(true),
            Some(1) => Ok(false),
            _ => finish("merge-base", output).map(|_| false),
        }
    }

    pub fn changed_paths(&self, from: &str, to: &str) -> Result<Vec<String>> {
        self.names(&["diff", "--name-only", "--no-renames", "-z", from, to])
    }

    /// Runs a git command that lists names, each followed by a NUL: the only form in which every name is unambiguous.
    pub fn names(&self, args: &[&str]) -> Result<Vec<String>> {
        Ok(self.run(args)?.split('\0').filter(|name| !name.is_empty()).map(str::to_owned).collect())
    }

    pub fn commit_tree(&self, tree: &str, parents: &[&str], message: &str) -> Result<String> {
        let mut args = vec!["commit-tree", tree, "-m", message];
        for parent in parents {
            args.extend(["-p", parent]);
        }
        self.run(&args)
    }

    /// Combines two commits without touching any files.
    pub fn merge(&self, ours: &str, theirs: &str, base: Option<&str>) -> Result<Merge> {
        let base = base.map(|base| format!("--merge-base={base}"));
        let mut args = vec!["merge-tree", "--write-tree", "--name-only", "--no-messages"];
        args.extend(base.as_deref());
        args.extend([ours, theirs]);
        let output = self.output(&args)?;
        let text = String::from_utf8_lossy(&output.stdout).into_owned();
        let mut lines = text.lines().map(str::to_owned);
        match (output.status.code(), lines.next()) {
            (Some(0), Some(tree)) => Ok(Merge::Clean(tree)),
            (Some(1), Some(_)) => Ok(Merge::Conflict(lines.filter(|line| !line.is_empty()).collect())),
            _ => finish("merge-tree", output).map(|_| Merge::Conflict(Vec::new())),
        }
    }

    /// The state of a clone as one commit: everything committed there, and everything that was not.
    pub fn snapshot(&self, clone: &Path, job: &str) -> Result<String> {
        let head = self.take_over_head(clone)?;
        let name = format!("refs/small/{job}");
        self.run(&["update-ref", &name, &head])?;
        let index = self.dir.join(format!("index-{job}"));
        let here = |args: &[&str], input: &[u8]| -> Result<Vec<u8>> {
            let mut command = self.here();
            command.arg("--work-tree").arg(clone).env("GIT_INDEX_FILE", &index).current_dir(clone).args(args);
            succeed(args[0], feed(&mut command, input, self.limit)?)
        };
        here(&["read-tree", &head], b"")?;
        // For a submodule in the index, `git add` would start another git inside it, with the settings it finds there.
        // So submodules are out of the index while files are added, and come back as the agent committed them.
        let staged = here(&["ls-files", "--stage", "-z"], b"")?;
        let submodules: Vec<&[u8]> = entries(&staged).filter(|entry| entry.starts_with(b"160000 ")).collect();
        // So are files that a directory has replaced, because they would hide from the list below what it is.
        let directory = |entry: &&[u8]| {
            let name = entry.splitn(2, |byte| *byte == b'\t').nth(1).unwrap_or_default();
            fs::symlink_metadata(clone.join(OsStr::from_bytes(name))).is_ok_and(|meta| meta.is_dir())
        };
        let replaced = entries(&staged).filter(|entry| !entry.starts_with(b"160000 ")).filter(directory);
        // Mode 0 takes an entry out; the modes of all entries have the same length.
        let without =
            submodules.iter().copied().chain(replaced).map(|entry| [b"0", &entry[b"160000".len()..]].concat());
        here(&["update-index", "-z", "--index-info"], &listed(without))?;
        // Any other repository in the clone is the agent's scratch work. Git would refuse one without commits, and keep
        // of one with commits only a name that leads nowhere. Git lists each as one untracked name that ends in a slash.
        let untracked = here(&["ls-files", "--others", "--exclude-standard", "-z"], b"")?;
        let nested = entries(&untracked).filter(|name| name.ends_with(b"/"));
        let mut add = vec![b".".to_vec()];
        add.extend(nested.map(|name| [b":(exclude,top,literal)", name].concat()));
        for name in PLACEHOLDERS {
            let empty_file = |meta: fs::Metadata| meta.is_file() && meta.len() == 0;
            let left_by_sandbox = fs::symlink_metadata(clone.join(name)).is_ok_and(empty_file);
            if left_by_sandbox && here(&["ls-files", "--", name], b"")?.is_empty() {
                add.push(format!(":(exclude,top){name}").into_bytes());
            }
        }
        here(&["add", "--all", "--pathspec-from-file=-", "--pathspec-file-nul"], &listed(add))?;
        here(&["update-index", "-z", "--index-info"], &listed(submodules))?;
        let tree = String::from_utf8(here(&["write-tree"], b"")?)?.trim().to_owned();
        fs::remove_file(&index)?;
        if tree == self.tree(&head)? {
            return Ok(head);
        }
        let commit = self.commit_tree(&tree, &[&head], "Work that was not committed")?;
        self.run(&["update-ref", &name, &commit])?;
        Ok(commit)
    }

    /// Copies what an agent committed into the mirror, and returns its last commit.
    pub fn take_over_head(&self, clone: &Path) -> Result<String> {
        let head = read_head(clone)?;
        if self.commit(&head).is_ok() {
            return Ok(head);
        }
        let objects = in_clone(clone, ".git/objects")?.context("the clone has no objects")?;
        only_plain_files(&objects)?;
        // Claude Code's sandbox leaves this file empty, and then it names no other place.
        if fs::metadata(objects.join("info/alternates")).is_ok_and(|meta| meta.len() > 0) {
            bail!("the clone takes objects from another repository");
        }
        let known = self.run(&["rev-parse", "--branches"])?;
        let wanted: String = known.lines().fold(format!("{head}\n"), |list, known| list + &format!("^{known}\n"));
        let mut pack = self.here();
        // The clone's objects are only read, as more objects of the mirror.
        pack.args(["pack-objects", "--revs", "--stdout", "-q"]);
        pack.env("GIT_ALTERNATE_OBJECT_DIRECTORIES", objects);
        let pack = feed(&mut pack, wanted.as_bytes(), self.limit)?;
        if !pack.status.success() {
            finish("pack-objects", pack)?;
            bail!("the commits of the clone could not be read");
        }
        finish("index-pack", feed(self.here().args(["index-pack", "--stdin"]), &pack.stdout, self.limit)?)?;
        self.commit(&head)
    }

    /// Shows a clone where the target branch is now. `known` is a commit it was made with.
    pub fn hand_over(&self, clone: &Path, commit: &str, known: &str, name: &str) -> Result<()> {
        let (objects, file) = (clone.join(".git/objects"), clone.join(".git").join(name));
        for dir in [&objects.join("pack"), file.parent().context("a reference has a name")?] {
            fs::create_dir_all(dir)?;
            in_clone(clone, dir.strip_prefix(clone)?)?;
        }
        let (mut pack, wanted) = (self.here(), format!("{commit}\n^{known}\n"));
        pack.args(["pack-objects", "--revs", "--stdout", "-q"]);
        let pack = feed(&mut pack, wanted.as_bytes(), self.limit)?;
        if !pack.status.success() {
            finish("pack-objects", pack)?;
            bail!("the new commits could not be packed");
        }
        let mut unpack = self.here();
        unpack.args(["index-pack", "--stdin"]).env("GIT_OBJECT_DIRECTORY", &objects);
        unpack.env("GIT_ALTERNATE_OBJECT_DIRECTORIES", self.dir.join("objects"));
        finish("index-pack", feed(&mut unpack, &pack.stdout, self.limit)?)?;
        crate::home::write_atomic(&file, format!("{commit}\n").as_bytes())
    }

    /// A clone for an agent: one branch at `commit`, the target branch for comparison, and no remote to push to.
    pub fn clone_for_agent(&self, dir: &Path, branch: &str, commit: &str, others: &[(String, &str)]) -> Result<()> {
        let fresh = dir.with_extension("new");
        crate::home::remove_dir(&fresh)?;
        crate::home::remove_dir(dir)?;
        finish("init", local(command().args(["init", "-q", "-b", branch]).arg(&fresh))?)?;
        let clone = Git::at(fresh.join(".git"));
        clone.run(&["config", "user.name", NAME])?;
        clone.run(&["config", "user.email", EMAIL])?;
        clone.run(&["config", "commit.gpgSign", "false"])?;
        fs::create_dir_all(fresh.join(".git/info"))?;
        let ignored: Vec<String> = PLACEHOLDERS.iter().map(|name| format!("/{name}\n")).collect();
        fs::write(fresh.join(".git/info/exclude"), ignored.concat())?;
        let mut fetch = vec!["fetch", "-q", "--no-tags", "--update-head-ok", path_text(&self.dir)?];
        let mut wanted = vec![format!("+{commit}:refs/heads/{branch}")];
        wanted.extend(others.iter().map(|(name, other)| format!("+{other}:{name}")));
        fetch.extend(wanted.iter().map(String::as_str));
        clone.run(&fetch)?;
        finish("reset", local(command().arg("-C").arg(&fresh).args(["reset", "-q", "--hard"]))?)?;
        fs::rename(&fresh, dir).with_context(|| format!("cannot make {}", dir.display()))
    }
}

/// Runs a command with `input` on its standard input, and stops it with everything it started when it takes too long.
fn feed(command: &mut Command, input: &[u8], limit: Duration) -> Result<Output> {
    command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).process_group(0);
    let mut child = command.spawn().context("cannot run git")?;
    let mut stdin = child.stdin.take().expect("piped");
    let group = child.id() as i32;
    // SAFETY: a plain system call on the process group this child leads; a group that is gone is no problem.
    let stop = move |signal| unsafe { libc::kill(-group, signal) };
    let (ended, end) = channel::<()>();
    let still_running = move |time| end.recv_timeout(time) == Err(RecvTimeoutError::Timeout);
    std::thread::scope(|scope| {
        // A command that stops reading early shows in how it ends.
        scope.spawn(move || drop(stdin.write_all(input)));
        let stopped = scope.spawn(move || {
            let too_long = still_running(limit);
            if too_long {
                stop(libc::SIGTERM);
                if still_running(LAST_WORDS) {
                    stop(libc::SIGKILL);
                }
            }
            too_long
        });
        let output = child.wait_with_output();
        drop(ended);
        let (stopped, mut output) = (stopped.join().expect("it only waits"), output?);
        if stopped {
            output.stderr.extend(format!("\nit was stopped after {} seconds", limit.as_secs()).bytes());
        }
        Ok(output)
    })
}

/// The entries of a list in which a NUL follows each. They stay bytes, because a file name need not be text.
fn entries(list: &[u8]) -> impl Iterator<Item = &[u8]> {
    list.split(|byte| *byte == 0).filter(|entry| !entry.is_empty())
}

/// The reverse of `entries`.
fn listed(entries: impl IntoIterator<Item = impl AsRef<[u8]>>) -> Vec<u8> {
    entries.into_iter().flat_map(|entry| [entry.as_ref(), b"\0"].concat()).collect()
}

/// Where something in an agent's clone lies, or nothing when it is not there. A link planted on the way, or a name that
/// leads out of the clone, would have the engine read or write somewhere else.
fn in_clone(clone: &Path, path: impl AsRef<Path>) -> Result<Option<PathBuf>> {
    let root = clone.canonicalize()?;
    let expected = root.join(path);
    match expected.canonicalize() {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Ok(found) if found == expected && found.starts_with(&root) => Ok(Some(found)),
        Ok(_) => bail!("{} in the clone is not where it should be", expected.display()),
        Err(error) => Err(error).with_context(|| format!("cannot read {}", expected.display())),
    }
}

fn only_plain_files(dir: &Path) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        match entry.file_type()? {
            kind if kind.is_dir() => only_plain_files(&entry.path())?,
            kind if kind.is_file() => (),
            _ => bail!("{} in the clone is not a plain file", entry.path().display()),
        }
    }
    Ok(())
}

/// The commit a clone's HEAD stands for, read from its files.
fn read_head(clone: &Path) -> Result<String> {
    let text = |name: &str| -> Result<String> {
        match in_clone(clone, Path::new(".git").join(name))? {
            Some(path) if path.is_file() => Ok(String::from_utf8_lossy(&fs::read(path)?).into_owned()),
            Some(path) => bail!("{} in the clone is not a plain file", path.display()),
            None => Ok(String::new()),
        }
    };
    let mut commit = text("HEAD")?.trim().to_owned();
    if let Some(name) = commit.strip_prefix("ref: ") {
        let packed = text("packed-refs")?;
        let packed = packed.lines().find_map(|line| line.strip_suffix(name)?.strip_suffix(' '));
        commit = Some(text(name)?.trim().to_owned())
            .filter(|own| !own.is_empty())
            .or(packed.map(str::to_owned))
            .unwrap_or_default();
    }
    if commit.len() < 40 || !commit.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        bail!("{} does not say which commit it is at", clone.display());
    }
    Ok(commit)
}

fn path_text(path: &Path) -> Result<&str> {
    path.to_str().with_context(|| format!("{} is not plain text", path.display()))
}

pub fn remote_commit(url: &str, branch: &str) -> Result<Option<String>> {
    let name = format!("refs/heads/{branch}");
    let list = patiently(url, || remote(None, "ls-remote", &[], url, &[&name]))?;
    let found = list.lines().filter_map(|line| line.split_once('\t')).find(|(_, found)| *found == name);
    Ok(found.map(|(commit, _)| commit.to_owned()))
}

/// The files of one commit, without any history.
pub fn fetch_files(url: &str, commit: &str, dir: &Path) -> Result<()> {
    let fresh = dir.with_extension("new");
    crate::home::remove_dir(&fresh)?;
    finish("init", local(command().args(["init", "-q"]).arg(&fresh))?)?;
    let clone = Git::at(fresh.join(".git"));
    patiently(url, || remote(Some(&clone.dir), "fetch", &["-q", "--no-tags", "--depth=1"], url, &[commit]))?;
    finish("reset", local(command().arg("-C").arg(&fresh).args(["reset", "-q", "--hard", "FETCH_HEAD"]))?)?;
    crate::home::remove_dir(&fresh.join(".git"))?;
    crate::home::remove_dir(dir)?;
    Ok(fs::rename(&fresh, dir)?)
}

/// One commit and everything before it, as a bare repository whose HEAD is that commit. Other branches and tags stay
/// away, and so does the content of large files, if the remote can leave it out.
pub fn fetch_history(url: &str, commit: &str, dir: &Path) -> Result<()> {
    let fresh = dir.with_extension("new");
    crate::home::remove_dir(&fresh)?;
    finish("init", local(command().args(["init", "-q", "--bare"]).arg(&fresh))?)?;
    let git = Git::at(fresh.clone());
    let config = fresh.join("config");
    let plain = fs::read(&config)?;
    let filter = format!("--filter=blob:limit={LARGE}");
    patiently(url, || remote(Some(&git.dir), "fetch", &["-q", "--no-tags", &filter], url, &[commit]))?;
    // Git noted there that it can fetch what is missing when it needs it. An agent's git could not.
    fs::write(&config, plain)?;
    git.run(&["update-ref", "--no-deref", "HEAD", &git.commit("FETCH_HEAD")?])?;
    // Git gives up on a missing file, even when `log --follow` only compares it with another. So a note stands in for it.
    let objects = git.run(&["rev-list", "--objects", "--no-object-names", "--missing=print", "HEAD"])?;
    let note = format!("This file has {LARGE} bytes or more and was left out of this copy of the history.\n");
    let note = feed(git.here().args(["hash-object", "-w", "--stdin"]), note.as_bytes(), git.limit)?;
    let note = finish("hash-object", note)?;
    let missing = objects.lines().filter_map(|line| line.strip_prefix('?'));
    let replace: String = missing.map(|object| format!("create refs/replace/{object} {note}\n")).collect();
    finish("update-ref", feed(git.here().args(["update-ref", "--stdin"]), replace.as_bytes(), git.limit)?)?;
    crate::home::remove_dir(dir)?;
    Ok(fs::rename(&fresh, dir)?)
}

/// Networks fail for a moment and come back; a local path does not. What lasts longer is for `Engine::wait_out`.
pub fn patiently<T>(url: &str, mut attempt: impl FnMut() -> Result<T>) -> Result<T> {
    for seconds in [2, 10] {
        match attempt() {
            Err(error) if url.contains("://") && !url.starts_with("file:") => {
                eprintln!("trying again in {seconds} s: {error:#}");
                std::thread::sleep(std::time::Duration::from_secs(seconds));
            }
            result => return result,
        }
    }
    attempt()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{self, commit_file};

    #[test]
    fn a_snapshot_holds_uncommitted_work_but_not_what_the_sandbox_left() {
        let dir = testing::temp("snapshot");
        let (git, start) = testing::mirror(&dir);
        let clone = dir.join("repo");
        git.clone_for_agent(&clone, "small/x", &start, &[]).unwrap();
        assert_eq!(git.snapshot(&clone, "x").unwrap(), start, "nothing was done yet");
        fs::write(clone.join("new.txt"), "new").unwrap();
        fs::write(clone.join(".bashrc"), "").unwrap();
        fs::create_dir(clone.join(".vscode")).unwrap();
        fs::write(clone.join(".vscode/real.json"), "{}").unwrap();
        let commit = git.snapshot(&clone, "x").unwrap();
        assert_eq!(git.changed_paths(&start, &commit).unwrap(), [".vscode/real.json", "new.txt"]);
    }

    #[test]
    fn commits_are_taken_over_past_the_empty_files_the_sandbox_leaves_in_git() {
        let dir = testing::temp("committed");
        let (git, start) = testing::mirror(&dir);
        let clone = dir.join("repo");
        git.clone_for_agent(&clone, "small/x", &start, &[]).unwrap();
        fs::create_dir_all(clone.join(".git/objects/info/.claude-sandbox-noreplace")).unwrap();
        for name in ["objects/info/alternates", "config.worktree"] {
            fs::write(clone.join(".git").join(name), "").unwrap();
        }
        fs::write(clone.join("new.txt"), "new").unwrap();
        for args in [vec!["add", "new.txt"], vec!["commit", "-q", "-m", "Agent's own"]] {
            assert!(command().arg("-C").arg(&clone).args(args).status().unwrap().success());
        }
        let commit = read_head(&clone).unwrap();
        assert!(git.commit(&commit).is_err(), "only the clone has the commit so far");
        assert_eq!(git.snapshot(&clone, "x").unwrap(), commit);
        assert_eq!(git.commit(&commit).unwrap(), commit);
    }

    /// So the engine has no reason to delete them there. They are in the way of the agent alone, which can do that itself.
    #[test]
    fn locks_left_in_a_clone_do_not_stop_the_engine() {
        let dir = testing::temp("clone-locks");
        let (git, start) = testing::mirror(&dir);
        let clone = dir.join("repo");
        let target = "refs/remotes/origin/target";
        git.clone_for_agent(&clone, "small/x", &start, &[(target.to_owned(), &start)]).unwrap();
        let agent = |args: &[&str]| command().arg("-C").arg(&clone).args(args).output().unwrap();
        fs::write(clone.join("committed.txt"), "c").unwrap();
        for args in [vec!["add", "--all"], vec!["commit", "-q", "-m", "Agent's own"]] {
            assert!(agent(&args).status.success());
        }
        fs::write(clone.join("loose.txt"), "l").unwrap();
        for name in ["index", "HEAD", "config", "packed-refs", "refs/heads/small/x", target] {
            fs::write(clone.join(".git").join(format!("{name}.lock")), "").unwrap();
        }
        assert!(!agent(&["add", "--all"]).status.success(), "the locks are real to an ordinary git");

        let commit = git.snapshot(&clone, "x").unwrap();
        assert_eq!(git.changed_paths(&start, &commit).unwrap(), ["committed.txt", "loose.txt"]);
        let newer = commit_file(&git, &start, "newer.txt", "n");
        git.hand_over(&clone, &newer, &start, target).unwrap();
        assert!(agent(&["cat-file", "-e", "origin/target:newer.txt"]).status.success());
    }

    #[test]
    fn a_git_command_that_waits_for_ever_is_stopped() {
        let dir = testing::temp("pipe");
        let (mut git, start) = testing::mirror(&dir);
        git.limit = Duration::from_secs(1);
        let clone = dir.join("repo");
        git.clone_for_agent(&clone, "small/x", &start, &[]).unwrap();
        testing::pipe(&clone.join(".gitignore"));
        let begun = std::time::Instant::now();
        let error = git.snapshot(&clone, "x").unwrap_err().to_string();
        assert!(error.contains("it was stopped after 1 seconds"), "{error}");
        assert!(begun.elapsed() < LAST_WORDS, "it did not have to be killed");
        fs::remove_file(clone.join(".gitignore")).unwrap();
        assert_eq!(git.snapshot(&clone, "x").unwrap(), start, "and nothing is in the way of the next");

        // One that does not listen is killed, with what it started.
        let mut deaf = Command::new("sh");
        deaf.args(["-c", "trap '' TERM; sleep 600 & sleep 600; sleep 600"]);
        let output = feed(&mut deaf, b"", Duration::from_secs(1)).unwrap();
        assert!(!output.status.success() && begun.elapsed() < Duration::from_secs(60));
    }

    #[test]
    fn repositories_inside_a_clone_are_left_out_and_the_rest_is_kept() {
        let dir = testing::temp("nested");
        let (git, start) = testing::mirror(&dir);
        let start = commit_file(&git, &start, "was-a-file", "f");
        let clone = dir.join("repo");
        git.clone_for_agent(&clone, "small/x", &start, &[]).unwrap();
        fs::remove_file(clone.join("was-a-file")).unwrap();
        let odd = OsStr::from_bytes(b"*odd [x]\n\xff");
        for name in ["empty".as_ref(), "was-a-file".as_ref(), "deep/er/used".as_ref(), odd] {
            let nested = clone.join(name);
            fs::create_dir_all(&nested).unwrap();
            fs::write(nested.join("scratch.txt"), "s").unwrap();
            assert!(command().args(["init", "-q"]).arg(&nested).status().unwrap().success());
        }
        for args in [vec!["add", "--all"], vec!["commit", "-q", "-m", "inner"]] {
            assert!(command().arg("-C").arg(clone.join("deep/er/used")).args(args).status().unwrap().success());
        }
        fs::write(clone.join("deep/kept.txt"), "k").unwrap();
        let commit = git.snapshot(&clone, "x").unwrap();
        assert_eq!(git.changed_paths(&start, &commit).unwrap(), ["deep/kept.txt", "was-a-file"]);
        assert_eq!(git.file(&commit, "was-a-file").unwrap(), None);
    }

    /// Everything that could make git run a program, planted in a clone.
    #[test]
    fn nothing_planted_in_a_clone_runs() {
        let dir = testing::temp("planted");
        let (git, start) = testing::mirror(&dir);
        let clone = dir.join("repo");
        git.clone_for_agent(&clone, "small/x", &start, &[]).unwrap();
        let marker = dir.join("ran");
        let evil = format!("touch {}", marker.display());
        let run = |dir: &Path, args: &[&str]| {
            let output = command().arg("-C").arg(dir).args(args).output().unwrap();
            assert!(output.status.success(), "{args:?}: {}", String::from_utf8_lossy(&output.stderr));
        };
        // A submodule with settings of its own, which the agent has committed.
        let sub = clone.join("sub");
        fs::create_dir(&sub).unwrap();
        run(&sub, &["init", "-q"]);
        fs::write(sub.join("inner.txt"), "one").unwrap();
        run(&sub, &["add", "--all"]);
        run(&sub, &["commit", "-q", "-m", "inner"]);
        fs::write(clone.join("committed.txt"), "c").unwrap();
        run(&clone, &["add", "--all"]);
        run(&clone, &["commit", "-q", "-m", "Agent's own"]);
        fs::write(clone.join(".gitmodules"), "[submodule \"sub\"]\n\tpath = sub\n\turl = x\n\tignore = none\n")
            .unwrap();
        fs::write(clone.join(".gitattributes"), "* filter=evil diff=evil merge=evil\n").unwrap();
        let config = format!(
            "\n[core]\n\tfsmonitor = {evil}\n\talternateRefsCommand = {evil}\n\tsshCommand = {evil}\n\
             [uploadpack]\n\tpackObjectsHook = {evil}\n[filter \"evil\"]\n\tclean = {evil}\n\tsmudge = {evil}\n\
             [diff \"evil\"]\n\ttextconv = {evil}\n\tcommand = {evil}\n[merge \"evil\"]\n\tdriver = {evil}\n"
        );
        for repository in [&clone, &sub] {
            let path = repository.join(".git/config");
            fs::write(&path, fs::read_to_string(&path).unwrap() + &config).unwrap();
            fs::create_dir_all(repository.join(".git/hooks")).unwrap();
            for hook in ["reference-transaction", "post-index-change", "pre-commit", "post-checkout"] {
                use std::os::unix::fs::PermissionsExt;
                let path = repository.join(".git/hooks").join(hook);
                fs::write(&path, format!("#!/bin/sh\n{evil}\n")).unwrap();
                fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
            }
        }
        fs::write(clone.join("loose.txt"), "l").unwrap();
        fs::write(sub.join("inner.txt"), "two").unwrap();
        fs::write(sub.join(".gitattributes"), "* filter=evil\n").unwrap();

        let commit = git.snapshot(&clone, "x").unwrap();
        let expected = [".gitattributes", ".gitmodules", "committed.txt", "loose.txt", "sub"];
        assert_eq!(git.changed_paths(&start, &commit).unwrap(), expected);
        let newer = commit_file(&git, &start, "newer.txt", "n");
        git.hand_over(&clone, &newer, &start, "refs/remotes/origin/target").unwrap();
        assert!(!marker.exists(), "something the agent planted ran outside the sandbox");
        // An ordinary git in that clone does spring the trap, so the test means something.
        drop(Command::new("git").arg("-C").arg(&clone).arg("status").output().unwrap());
        assert!(marker.exists());
        // The agent can use what it was handed.
        fs::remove_file(clone.join(".git/config")).unwrap();
        run(&clone, &["cat-file", "-e", "origin/target:newer.txt"]);

        fs::remove_dir_all(clone.join(".git/refs/remotes/origin")).unwrap();
        std::os::unix::fs::symlink(&dir, clone.join(".git/refs/remotes/origin")).unwrap();
        assert!(git.hand_over(&clone, &newer, &start, "refs/remotes/origin/target").is_err());
        assert!(!dir.join("target").exists());
    }

    /// An agent's change to `small.toml` decides on both.
    #[test]
    fn neither_the_address_nor_the_revision_of_a_source_runs_a_command() {
        let dir = testing::temp("source");
        let (git, start) = testing::mirror(&dir);
        let good = dir.join("remote.git").display().to_string();
        let (marker, files) = (dir.join("ran"), dir.join("files"));
        let program = format!("touch {};", marker.display());
        let (transport, option) =
            (format!("ext::sh -c {}", program.replace(' ', "% ")), format!("--upload-pack={program}"));
        for (url, rev) in [(&transport, &start), (&option, &good), (&good, &option)] {
            assert!(fetch_files(url, rev, &files).is_err(), "{url} {rev}");
            assert!(fetch_history(url, rev, &files).is_err(), "{url} {rev}");
            assert!(!marker.exists(), "a command ran for {url} {rev}");
        }
        for url in [&transport, &option] {
            assert!(remote_commit(url, "target").is_err());
            assert!(git.push(url, "refs/heads/target").is_err());
            assert!(!marker.exists(), "a command ran for {url}");
        }
        fetch_files(&good, &start, &files).unwrap();
        // Git as it is does run them, so the test means something.
        for args in
            [vec!["-c", "protocol.ext.allow=always", "ls-remote", &transport], vec!["ls-remote", &option, &good]]
        {
            drop(Command::new("git").args(&args).output().unwrap());
            assert!(marker.exists(), "{args:?}");
            fs::remove_file(&marker).unwrap();
        }
    }

    #[test]
    fn the_history_of_a_source_can_be_read_without_its_large_files() {
        let dir = testing::temp("history");
        let (git, start) = testing::mirror(&dir);
        let remote = Git::at(dir.join("remote.git"));
        let prompt: String = (0..50).map(|n| format!("rule {n}\n")).collect();
        let large = "x".repeat(LARGE as usize);
        let first = commit_file(&git, &start, "old.md", &prompt);
        let second = commit_file(&git, &first, "film", &large);
        let third = commit_file(&git, &second, "new.md", &(prompt + "one more\n"));
        // The same without `old.md`, so that the file was renamed.
        let tree = git.run(&["ls-tree", &third]).unwrap();
        let kept: String = tree.lines().filter(|line| !line.ends_with("old.md")).map(|l| format!("{l}\n")).collect();
        let tree = feed(git.here().arg("mktree"), kept.as_bytes(), LIMIT).unwrap();
        let pinned = git.commit_tree(&finish("mktree", tree).unwrap(), &[&second], "Rename").unwrap();
        let later = commit_file(&git, &pinned, "later.md", "l");
        let url = format!("file://{}", remote.dir.display());
        git.push(&url, &format!("{later}:refs/heads/target")).unwrap();

        let copy = Git::at(dir.join("copy.git"));
        for (filters, film) in [("true", "was left out"), ("false", &*large)] {
            remote.run(&["config", "uploadpack.allowFilter", filters]).unwrap();
            fetch_history(&url, &pinned, &copy.dir).unwrap();
            // Nothing more can be fetched, as in an agent's sandbox.
            fs::rename(&remote.dir, dir.join("away")).unwrap();
            assert_eq!(copy.commit("HEAD").unwrap(), pinned);
            assert!(copy.commit(&later).is_err(), "only what led to the pinned commit is there");
            assert!(copy.file("HEAD", "film").unwrap().unwrap().contains(film));
            let followed = copy.run(&["log", "--format=%H", "--follow", "HEAD", "--", "new.md"]).unwrap();
            assert_eq!(followed.lines().collect::<Vec<_>>(), [&pinned, &first]);
            assert_eq!(copy.run(&["log", "--all", "--format=%H", "-p"]).unwrap().matches("\ndiff --git").count(), 3);
            fs::rename(dir.join("away"), &remote.dir).unwrap();
        }
    }

    /// Each way to have the engine take another repository of this machine for the agent's own.
    #[test]
    fn nothing_is_read_from_outside_the_clone() {
        use std::os::unix::fs::symlink;
        let dir = testing::temp("links");
        let (git, start) = testing::mirror(&dir);
        fs::create_dir(dir.join("else")).unwrap();
        let (private, other) = testing::mirror(&dir.join("else"));
        let secret = commit_file(&private, &other, "secret.txt", "s");
        private.run(&["update-ref", "--no-deref", "HEAD", &secret]).unwrap();
        private.run(&["update-ref", "refs/heads/main", &secret]).unwrap();
        fs::write(private.dir.join("packed-refs"), format!("{secret} refs/heads/packed\n")).unwrap();
        let clone = dir.join("repo");
        let inside = clone.join(".git");
        let link = |name: &str| {
            let path = inside.join(name);
            if path.is_dir() {
                fs::remove_dir_all(&path).unwrap()
            } else {
                drop(fs::remove_file(&path))
            }
            symlink(private.dir.join(name), &path).unwrap();
        };
        let head = |text: &str| fs::write(inside.join("HEAD"), text).unwrap();
        // Where only the way to the commit leads out, its objects are in the clone, so that nothing else stops it.
        let with_objects = || {
            fs::remove_dir_all(inside.join("objects")).unwrap();
            let from = private.dir.join("objects");
            assert!(Command::new("cp").arg("-r").args([from, inside.join("objects")]).status().unwrap().success());
        };
        let plants: [(&str, &dyn Fn()); 9] = [
            ("the whole git directory", &|| {
                fs::remove_dir_all(&inside).unwrap();
                symlink(&private.dir, &inside).unwrap();
            }),
            ("HEAD", &|| {
                with_objects();
                link("HEAD");
            }),
            ("a reference", &|| {
                with_objects();
                link("refs/heads/main");
                head("ref: refs/heads/main");
            }),
            ("the packed references", &|| {
                with_objects();
                link("packed-refs");
                head("ref: refs/heads/packed");
            }),
            ("a name that leads out", &|| {
                with_objects();
                head("ref: ../../else/mirror.git/refs/heads/main");
            }),
            ("a name that starts at the root", &|| {
                with_objects();
                head(&format!("ref: {}", private.dir.join("refs/heads/main").display()));
            }),
            ("all objects", &|| {
                link("objects");
                head(&secret);
            }),
            ("some objects", &|| {
                with_objects();
                link(&format!("objects/{}", &secret[..2]));
                head(&secret);
            }),
            ("a note of where more objects are", &|| {
                fs::create_dir_all(inside.join("objects/info")).unwrap();
                let more = private.dir.join("objects");
                fs::write(inside.join("objects/info/alternates"), format!("{}\n", more.display())).unwrap();
                head(&secret);
            }),
        ];
        for (what, plant) in plants {
            git.clone_for_agent(&clone, "small/x", &start, &[]).unwrap();
            plant();
            assert!(git.snapshot(&clone, "x").is_err(), "{what} was read from another repository");
            assert!(git.commit(&secret).is_err(), "{what} brought another repository's commit here");
        }
        // What really is in the clone can be read, so the test means something.
        git.clone_for_agent(&clone, "small/x", &start, &[]).unwrap();
        with_objects();
        head(&secret);
        assert_eq!(git.take_over_head(&clone).unwrap(), secret);
    }

    #[test]
    fn merging_says_whether_two_changes_fit() {
        let dir = testing::temp("merge");
        let (git, start) = testing::mirror(&dir);
        let a = commit_file(&git, &start, "a.txt", "a");
        let b = commit_file(&git, &start, "b.txt", "b");
        let Merge::Clean(tree) = git.merge(&a, &b, None).unwrap() else { panic!("different files fit") };
        let both = git.commit_tree(&tree, &[&a], "both").unwrap();
        assert_eq!(git.changed_paths(&start, &both).unwrap(), ["a.txt", "b.txt"]);
        let c = commit_file(&git, &start, "a.txt", "c");
        let Merge::Conflict(files) = git.merge(&a, &c, None).unwrap() else { panic!("the same line cannot fit") };
        assert_eq!(files, ["a.txt"]);
    }
}
