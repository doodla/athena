//! Git. The engine works in its own bare mirror of the repository and never runs git with the configuration of a
//! clone an agent could write to: hooks or filters planted there would run outside the sandbox. An agent's work is
//! read from its files and its commits; what is published is made here.

use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// Git runs under this name so that nobody's personal name or address ends up in a commit.
const NAME: &str = "The small core";
const EMAIL: &str = "small-core@localhost";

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
}

pub enum Merge {
    Clean(String),
    Conflict(Vec<String>),
}

pub fn command() -> Command {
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
        ("LC_ALL", "C"),
    ] {
        command.env(name, value);
    }
    // No hooks, no signing with the user's key, and plain file names in output.
    for setting in [
        "core.hooksPath=/dev/null",
        "commit.gpgSign=false",
        "core.quotePath=false",
        "push.negotiate=false",
        "gc.auto=0",
    ] {
        command.args(["-c", setting]);
    }
    command
}

fn finish(what: &str, output: Output) -> Result<String> {
    if !output.status.success() {
        let errors = String::from_utf8_lossy(&output.stderr);
        bail!(
            "git {what} failed: {}",
            crate::home::tail(errors.trim(), 2000)
        );
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .trim_end()
        .to_owned())
}

impl Git {
    /// The engine's own mirror, made on first use.
    pub fn mirror(dir: PathBuf) -> Result<Git> {
        let git = Git { dir };
        if !git.dir.join("HEAD").exists() {
            let output = command()
                .args(["init", "-q", "--bare"])
                .arg(&git.dir)
                .output()
                .context("cannot run git")?;
            finish("init", output)?;
        }
        git.run(&["config", "uploadpack.allowAnySHA1InWant", "true"])?;
        Ok(git)
    }

    fn here(&self) -> Command {
        let mut command = command();
        command.arg("--git-dir").arg(&self.dir);
        command
    }

    pub fn output(&self, args: &[&str]) -> Result<Output> {
        self.here().args(args).output().context("cannot run git")
    }

    pub fn run(&self, args: &[&str]) -> Result<String> {
        finish(args[0], self.output(args)?)
    }

    /// Copies a remote branch to `to`. Returns its commit, or nothing when the remote has no such branch.
    pub fn fetch(&self, url: &str, branch: &str, to: &str) -> Result<Option<String>> {
        if remote_commit(url, branch)?.is_none() {
            return Ok(None);
        }
        patiently(url, || {
            self.run(&[
                "fetch",
                "-q",
                "--no-tags",
                url,
                &format!("+refs/heads/{branch}:{to}"),
            ])
        })?;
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
        if self
            .run(&["ls-tree", "--name-only", commit, "--", path])?
            .is_empty()
        {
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
        let list = self.run(&["diff", "--name-only", "--no-renames", "-z", from, to])?;
        Ok(list
            .split('\0')
            .filter(|path| !path.is_empty())
            .map(str::to_owned)
            .collect())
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
            (Some(1), Some(_)) => Ok(Merge::Conflict(
                lines.filter(|line| !line.is_empty()).collect(),
            )),
            _ => finish("merge-tree", output).map(|_| Merge::Conflict(Vec::new())),
        }
    }

    /// The state of a clone as one commit: everything committed there, and everything that was not.
    pub fn snapshot(&self, clone: &Path, job: &str) -> Result<String> {
        let name = format!("refs/small/{job}");
        self.run(&[
            "fetch",
            "-q",
            "--no-tags",
            path_text(clone)?,
            &format!("+HEAD:{name}"),
        ])?;
        let head = self.commit(&name)?;
        let index = self.dir.join(format!("index-{job}"));
        let here = |args: &[&str]| -> Result<String> {
            let mut command = self.here();
            command
                .arg("--work-tree")
                .arg(clone)
                .env("GIT_INDEX_FILE", &index)
                .current_dir(clone)
                .args(args);
            finish(args[0], command.output().context("cannot run git")?)
        };
        here(&["read-tree", &head])?;
        let mut add = vec!["add".to_owned(), "--all".into(), "--".into(), ".".into()];
        for name in PLACEHOLDERS {
            let empty_file = |meta: std::fs::Metadata| meta.is_file() && meta.len() == 0;
            let left_by_sandbox = std::fs::symlink_metadata(clone.join(name)).is_ok_and(empty_file);
            if left_by_sandbox && here(&["ls-files", "--", name])?.is_empty() {
                add.push(format!(":(exclude,top){name}"));
            }
        }
        here(&add.iter().map(String::as_str).collect::<Vec<_>>())?;
        let tree = here(&["write-tree"])?;
        std::fs::remove_file(&index)?;
        if tree == self.tree(&head)? {
            return Ok(head);
        }
        let commit = self.commit_tree(&tree, &[&head], "Work that was not committed")?;
        self.run(&["update-ref", &name, &commit])?;
        Ok(commit)
    }

    /// A clone for an agent: one branch at `commit`, the target branch for comparison, and no remote to push to.
    pub fn clone_for_agent(
        &self,
        dir: &Path,
        branch: &str,
        commit: &str,
        others: &[(String, &str)],
    ) -> Result<()> {
        let fresh = dir.with_extension("new");
        crate::home::remove_dir(&fresh)?;
        crate::home::remove_dir(dir)?;
        let output = command()
            .args(["init", "-q", "-b", branch])
            .arg(&fresh)
            .output()
            .context("cannot run git")?;
        finish("init", output)?;
        let clone = Git {
            dir: fresh.join(".git"),
        };
        clone.run(&["config", "user.name", NAME])?;
        clone.run(&["config", "user.email", EMAIL])?;
        clone.run(&["config", "commit.gpgSign", "false"])?;
        std::fs::create_dir_all(fresh.join(".git/info"))?;
        let ignored: Vec<String> = PLACEHOLDERS
            .iter()
            .map(|name| format!("/{name}\n"))
            .collect();
        std::fs::write(fresh.join(".git/info/exclude"), ignored.concat())?;
        self.give(&clone, commit, &format!("refs/heads/{branch}"))?;
        for (name, other) in others {
            self.give(&clone, other, name)?;
        }
        let output = command()
            .arg("-C")
            .arg(&fresh)
            .args(["reset", "-q", "--hard"])
            .output()?;
        finish("reset", output)?;
        std::fs::rename(&fresh, dir).with_context(|| format!("cannot make {}", dir.display()))
    }

    /// Puts a commit of this repository into another one under `name`.
    pub fn give(&self, other: &Git, commit: &str, name: &str) -> Result<()> {
        let refspec = format!("+{commit}:{name}");
        other
            .run(&[
                "fetch",
                "-q",
                "--no-tags",
                "--update-head-ok",
                "--no-recurse-submodules",
                path_text(&self.dir)?,
                &refspec,
            ])
            .map(drop)
    }
}

fn path_text(path: &Path) -> Result<&str> {
    path.to_str()
        .with_context(|| format!("{} is not plain text", path.display()))
}

pub fn remote_commit(url: &str, branch: &str) -> Result<Option<String>> {
    let name = format!("refs/heads/{branch}");
    let list = patiently(url, || {
        let output = command()
            .args(["ls-remote", url, &name])
            .output()
            .context("cannot run git")?;
        finish("ls-remote", output)
    })?;
    let found = list
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .find(|(_, found)| *found == name);
    Ok(found.map(|(commit, _)| commit.to_owned()))
}

/// The files of one commit, without any history.
pub fn fetch_files(url: &str, commit: &str, dir: &Path) -> Result<()> {
    let fresh = dir.with_extension("new");
    crate::home::remove_dir(&fresh)?;
    let output = command()
        .args(["init", "-q"])
        .arg(&fresh)
        .output()
        .context("cannot run git")?;
    finish("init", output)?;
    for args in [
        &["fetch", "-q", "--no-tags", "--depth=1", url, commit][..],
        &["reset", "-q", "--hard", "FETCH_HEAD"],
    ] {
        patiently(url, || {
            finish(
                args[0],
                command().arg("-C").arg(&fresh).args(args).output()?,
            )
        })?;
    }
    crate::home::remove_dir(&fresh.join(".git"))?;
    crate::home::remove_dir(dir)?;
    Ok(std::fs::rename(&fresh, dir)?)
}

/// Networks fail for a moment and come back; a local path does not.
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
    use std::fs;

    #[test]
    fn a_snapshot_holds_uncommitted_work_but_not_what_the_sandbox_left() {
        let dir = testing::temp("snapshot");
        let (git, start) = testing::mirror(&dir);
        let clone = dir.join("repo");
        git.clone_for_agent(&clone, "small/x", &start, &[]).unwrap();
        assert_eq!(
            git.snapshot(&clone, "x").unwrap(),
            start,
            "nothing was done yet"
        );
        fs::write(clone.join("new.txt"), "new").unwrap();
        fs::write(clone.join(".bashrc"), "").unwrap();
        fs::create_dir(clone.join(".vscode")).unwrap();
        fs::write(clone.join(".vscode/real.json"), "{}").unwrap();
        // A filter in the agent's own configuration must not run.
        fs::write(clone.join(".gitattributes"), "* filter=evil\n").unwrap();
        let marker = dir.join("ran");
        let evil = format!(
            "\n[filter \"evil\"]\n\tclean = touch {} && cat\n",
            marker.display()
        );
        let config = clone.join(".git/config");
        fs::write(&config, fs::read_to_string(&config).unwrap() + &evil).unwrap();
        let commit = git.snapshot(&clone, "x").unwrap();
        let paths = git.changed_paths(&start, &commit).unwrap();
        assert_eq!(paths, [".gitattributes", ".vscode/real.json", "new.txt"]);
        assert!(!marker.exists());
    }

    #[test]
    fn merging_says_whether_two_changes_fit() {
        let dir = testing::temp("merge");
        let (git, start) = testing::mirror(&dir);
        let a = commit_file(&git, &start, "a.txt", "a");
        let b = commit_file(&git, &start, "b.txt", "b");
        let Merge::Clean(tree) = git.merge(&a, &b, None).unwrap() else {
            panic!("different files fit")
        };
        let both = git.commit_tree(&tree, &[&a], "both").unwrap();
        assert_eq!(
            git.changed_paths(&start, &both).unwrap(),
            ["a.txt", "b.txt"]
        );
        let c = commit_file(&git, &start, "a.txt", "c");
        let Merge::Conflict(files) = git.merge(&a, &c, None).unwrap() else {
            panic!("the same line cannot fit")
        };
        assert_eq!(files, ["a.txt"]);
    }
}
