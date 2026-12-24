//! Commits Athena builds with plumbing (design §2.3, §5.5, §7.3).
//!
//! Athena writes to the user's repository only here. It writes blobs and trees through a temporary index
//! (the user's index and work tree are untouched), creates the commit with `commit-tree` (signed when
//! `commit.gpgsign` is set), runs the gate on it in process (plumbing commits run no hooks), and advances
//! the current branch with `git merge --ff-only`, which refuses rather than overwrite local edits. All of
//! it happens under the repository lock.

use crate::Athena;
use crate::state::{Lock, StateDir};
use anyhow::{Result, bail};
use athena_data::records::AnyRecord;
use athena_gate::{Scope, gate};
use athena_git::Git;
use athena_git::index::{IndexEdit, TempIndex};
use athena_git::records_branch::{Change, RecordsError, RecordsWorktree, RecordsWriter};

/// A file to add in a commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewFile {
    pub path: String,
    pub bytes: Vec<u8>,
}

impl NewFile {
    /// A record at its canonical path.
    pub fn record(record: &AnyRecord) -> NewFile {
        NewFile {
            path: record.canonical_path(),
            bytes: record.to_json().into_bytes(),
        }
    }
    pub fn text(path: impl Into<String>, text: impl Into<String>) -> NewFile {
        NewFile {
            path: path.into(),
            bytes: text.into().into_bytes(),
        }
    }
}

/// A commit message: subject, body, and trailers in git's trailer convention.
pub fn message(subject: &str, body: &str, trailers: &[(&str, String)]) -> String {
    let mut text = subject.trim().to_string();
    text.push_str("\n\n");
    if !body.trim().is_empty() {
        text.push_str(body.trim());
        text.push_str("\n\n");
    }
    for (key, value) in trailers {
        text.push_str(&format!("{key}: {value}\n"));
    }
    text
}

/// `text` without its `Athena-` trailer lines (those in the last paragraph); other trailers stay and
/// trailing blank lines are trimmed.
pub fn strip_athena_trailers(text: &str) -> String {
    let trimmed = text.trim_end();
    let (head, last) = match trimmed.rfind("\n\n") {
        Some(i) => (&trimmed[..i], &trimmed[i + 2..]),
        None => return format!("{trimmed}\n"),
    };
    let kept: Vec<&str> = last.lines().filter(|l| !l.starts_with("Athena-")).collect();
    let mut out = head.to_string();
    if !kept.is_empty() {
        out.push_str("\n\n");
        out.push_str(&kept.join("\n"));
    }
    out.push('\n');
    out
}

/// The message a commit on `parent` carries. After C0 (`parent`'s `athena.toml` names a `[history]
/// cutover_job`) Athena writes no `Athena-` trailers (D111); before it the message is unchanged. This is the
/// one place the choice is made, for every commit Athena builds.
pub fn message_for_parent(git: &Git, parent: &str, message: &str) -> String {
    if crate::gh::cutover_job_for(git, parent).is_some() {
        strip_athena_trailers(message)
    } else {
        message.to_string()
    }
}

/// Why a fast-forward did not happen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The branch moved while the commit was built; building again on the new tip may succeed.
    Moved,
    /// Local edits in the checkout conflict with the commit.
    LocalEdits(String),
}

/// The part of [`Athena`] that writes records: the repository and its state directory, nothing else. It is
/// what a background role holds, because the agent driver in [`Athena`] is not shared between threads.
#[derive(Debug, Clone, Copy)]
pub struct Committer<'a> {
    pub git: &'a Git,
    pub state: &'a StateDir,
}

impl Athena {
    fn committer(&self) -> Committer<'_> {
        Committer {
            git: &self.git,
            state: &self.state,
        }
    }

    /// Builds a commit of `tree` plus `files` on parent `parent`, and gates it. The commit is not yet on
    /// any branch.
    pub fn build_commit(
        &self,
        tree: &str,
        parent: &str,
        files: &[NewFile],
        message: &str,
    ) -> Result<String> {
        self.committer().build_commit(tree, parent, files, message)
    }

    /// Fast-forwards the current branch to `commit`, which must descend from `expected_head`.
    pub fn advance(
        &self,
        commit: &str,
        expected_head: &str,
    ) -> Result<std::result::Result<(), Refusal>> {
        self.committer().advance(commit, expected_head)
    }

    /// Commits `files` (records only) on top of the current branch, gated, and fast-forwards to it.
    /// Returns the new commit.
    pub fn commit_records(&self, files: &[NewFile], message: &str) -> Result<String> {
        self.committer().commit_records(files, message)
    }

    /// Like [`Athena::commit_records`], for records that depend on the commit they are built on, such as a
    /// score that reads the interventions there. `files` is called again whenever the branch moved.
    pub fn commit_records_with(
        &self,
        files: &dyn Fn(&str) -> Result<Vec<NewFile>>,
        message: &str,
    ) -> Result<String> {
        self.committer().commit_records_with(files, message)
    }

    /// [`Athena::commit_records_with`], gated under `scope`.
    pub fn commit_records_in(
        &self,
        files: &dyn Fn(&str) -> Result<Vec<NewFile>>,
        message: &str,
        scope: Scope,
    ) -> Result<String> {
        self.committer().commit_records_in(files, message, scope)
    }

    /// The records worktree's path, brought to the tip of the local records branch first when job records
    /// live on it (D111). A reader that needs a directory (the files of `status`, the steward's workspace,
    /// introspection) calls this before it reads. It takes only the worktree's own lock, never the
    /// repository lock, so a reader cannot wait on a landing. Before the cutover nothing is created.
    pub fn fresh_records_worktree(&self) -> std::path::PathBuf {
        let path = athena_data::paths::records_worktree(self.state.root());
        if let Ok(head) = self.head()
            && let Some(tip) = crate::store::records_tip_for(&self.git, &head)
        {
            let _ = RecordsWorktree::ensure_at(&self.git, &path, &tip);
        }
        path
    }

    /// [`Athena::commit_records_with`] for a caller that already holds the repository lock (`held`), as a
    /// landing does: taking it again in one process would never end.
    pub fn commit_records_held(
        &self,
        held: &Lock,
        files: &dyn Fn(&str) -> Result<Vec<NewFile>>,
        message: &str,
    ) -> Result<String> {
        self.committer()
            .commit_records_held(held, files, message, Scope::Commit)
    }
}

impl Committer<'_> {
    fn head(&self) -> Result<String> {
        match self.git.head()? {
            Some(head) => Ok(head),
            None => bail!(
                "the repository has no commits yet; commit athena.toml and defaults.toml first"
            ),
        }
    }

    /// Builds a commit of `tree` plus `files` on parent `parent`, and gates it. The commit is not yet on
    /// any branch.
    pub fn build_commit(
        &self,
        tree: &str,
        parent: &str,
        files: &[NewFile],
        message: &str,
    ) -> Result<String> {
        self.build_commit_in(tree, parent, files, message, Scope::Commit)
    }

    /// [`Committer::build_commit`], gated under `scope`.
    fn build_commit_in(
        &self,
        tree: &str,
        parent: &str,
        files: &[NewFile],
        message: &str,
        scope: Scope,
    ) -> Result<String> {
        let index = TempIndex::from_tree(self.git, tree)?;
        let mut edits = Vec::new();
        for file in files {
            let oid = self.git.hash_object_w(&file.bytes)?;
            edits.push(IndexEdit::Put {
                mode: "100644".into(),
                oid,
                path: file.path.clone(),
            });
        }
        index.apply(&edits)?;
        let new_tree = index.write_tree()?;
        let sign = self.git.signs_commits()?;
        let message = message_for_parent(self.git, parent, message);
        let commit = self.git.commit_tree(&new_tree, &[parent], &message, sign)?;
        let violations = gate(
            self.git,
            &athena_gate::Change::of_commit(self.git, &commit)?,
            scope,
        )?;
        if !violations.is_empty() {
            let list = violations
                .iter()
                .map(|v| format!("  - {v}"))
                .collect::<Vec<_>>()
                .join("\n");
            bail!(
                "the gate refused Athena's own commit {}:\n{list}",
                &commit[..12]
            );
        }
        Ok(commit)
    }

    /// Fast-forwards the current branch to `commit`, which must descend from `expected_head`.
    pub fn advance(
        &self,
        commit: &str,
        expected_head: &str,
    ) -> Result<std::result::Result<(), Refusal>> {
        if self.head()? != expected_head {
            return Ok(Err(Refusal::Moved));
        }
        match self.git.merge_ff_only(commit)? {
            Ok(()) => Ok(Ok(())),
            Err(stderr) => {
                if self.head()? != expected_head {
                    Ok(Err(Refusal::Moved))
                } else {
                    Ok(Err(Refusal::LocalEdits(stderr)))
                }
            }
        }
    }

    /// Commits `files` (records only) on top of the current branch, gated, and fast-forwards to it.
    /// Returns the new commit.
    pub fn commit_records(&self, files: &[NewFile], message: &str) -> Result<String> {
        self.commit_records_with(&|_head: &str| Ok(files.to_vec()), message)
    }

    /// Like [`Athena::commit_records`], for records that depend on the commit they are built on, such as a
    /// score that reads the interventions there. `files` is called again whenever the branch moved.
    pub fn commit_records_with(
        &self,
        files: &dyn Fn(&str) -> Result<Vec<NewFile>>,
        message: &str,
    ) -> Result<String> {
        self.commit_records_in(files, message, Scope::Commit)
    }

    /// [`Committer::commit_records_with`], gated under `scope`. It takes the repository lock; a caller that
    /// already holds it calls [`Committer::commit_records_held`].
    pub fn commit_records_in(
        &self,
        files: &dyn Fn(&str) -> Result<Vec<NewFile>>,
        message: &str,
        scope: Scope,
    ) -> Result<String> {
        let lock = self.state.lock_repository()?;
        self.commit_records_held(&lock, files, message, scope)
    }

    /// Writes records while the caller holds the repository lock (`held` is the proof: a second hold by one
    /// process would never end). After the cutover (D111) the records go to the `athena/records` branch and
    /// the work branch does not move; before it they are committed on the work branch as they always were.
    /// Returns the commit that holds the records.
    pub fn commit_records_held(
        &self,
        _held: &Lock,
        files: &dyn Fn(&str) -> Result<Vec<NewFile>>,
        message: &str,
        scope: Scope,
    ) -> Result<String> {
        let head = self.head()?;
        if crate::store::records_tip_for(self.git, &head).is_some() {
            return self.write_to_records_branch(&head, files, message, scope);
        }
        for _attempt in 0..3 {
            let head = self.head()?;
            let files = files(&head)?;
            let commit = self.build_commit_in(&head, &head, &files, message, scope)?;
            match self.advance(&commit, &head)? {
                Ok(()) => return Ok(commit),
                Err(Refusal::Moved) => continue,
                Err(Refusal::LocalEdits(stderr)) => bail!(
                    "could not add records to the branch: {stderr}. Records live only under records/; \
                     move any local edits there aside and run the command again"
                ),
            }
        }
        bail!("the branch kept moving while Athena committed its records; try again")
    }

    /// Whether the records branch has a remote to publish to: `origin` exists. Without one the branch is
    /// local only.
    fn records_remote(&self) -> Option<&'static str> {
        self.git
            .exit(["remote", "get-url", "origin"], None, &[])
            .ok()
            .filter(|o| o.code == Some(0))
            .map(|_| "origin")
    }

    /// Writes `files(head)` to the records branch as one commit and brings the records worktree to it. The
    /// files are computed from the branch tip on every attempt (a score reads the interventions there), the
    /// first write also copies the `records/` files the work branch holds and the branch lacks, and the gate
    /// judges the result as it judges a records commit on the work branch.
    fn write_to_records_branch(
        &self,
        head: &str,
        files: &dyn Fn(&str) -> Result<Vec<NewFile>>,
        message: &str,
        scope: Scope,
    ) -> Result<String> {
        let writer = RecordsWriter::new(self.git);
        let message = message_for_parent(self.git, head, message);
        let mut compute = |tip: Option<&str>| -> std::result::Result<Vec<Change>, RecordsError> {
            let mut changes = writer.leftovers(tip, head, "records")?;
            let new = files(head).map_err(|e| RecordsError::Failed(format!("{e:#}")))?;
            changes.extend(new.into_iter().map(|f| Change::put(f.path, f.bytes)));
            Ok(changes)
        };
        let mut check = |tip: Option<&str>, changes: &[Change]| {
            let new: Vec<NewFile> = changes
                .iter()
                .filter_map(|c| match c {
                    Change::Put { path, bytes } => Some(NewFile {
                        path: path.clone(),
                        bytes: bytes.clone(),
                    }),
                    _ => None,
                })
                .collect();
            self.gate_on_branch_records(head, tip, &new, &message, scope)
                .map_err(|e| RecordsError::Failed(format!("{e:#}")))
        };
        let commit =
            writer.append_computed(self.records_remote(), &message, &mut compute, &mut check)?;
        RecordsWorktree::ensure_at(
            self.git,
            &athena_data::paths::records_worktree(self.state.root()),
            &commit,
        )?;
        Ok(commit)
    }

    /// Runs the gate on the records `new` as if they were committed on the work branch at `head`, with the
    /// branch's own records (`tip`) in the tree they sit on: the checks that read a job's records (the
    /// closing score, the usage totals, the secret scan) see the same files they would on the work branch.
    /// Nothing is kept: the commits made for the check are unreferenced.
    fn gate_on_branch_records(
        &self,
        head: &str,
        tip: Option<&str>,
        new: &[NewFile],
        message: &str,
        scope: Scope,
    ) -> Result<()> {
        let index = TempIndex::from_tree(self.git, head)?;
        let mut edits = Vec::new();
        if let Some(tip) = tip {
            for entry in self.git.ls_tree_under(tip, "records")? {
                if entry.kind == "blob" {
                    edits.push(IndexEdit::Put {
                        mode: "100644".into(),
                        oid: entry.oid,
                        path: entry.path,
                    });
                }
            }
        }
        index.apply(&edits)?;
        let union = index.write_tree()?;
        let parent = self
            .git
            .commit_tree(&union, &[head], "records on the branch", false)?;
        self.build_commit_in(&union, &parent, new, message, scope)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_follow_the_trailer_convention() {
        let text = message(
            "Add a changelog",
            "Body text.",
            &[("Athena-Job", "x".into()), ("Athena-Class", "docs".into())],
        );
        assert_eq!(
            text,
            "Add a changelog\n\nBody text.\n\nAthena-Job: x\nAthena-Class: docs\n"
        );
    }

    #[test]
    fn stripping_removes_only_athena_trailers() {
        let text = message(
            "Subject",
            "Body text.",
            &[
                ("Athena-Job", "x".into()),
                ("Co-Authored-By", "A <a@example.org>".into()),
            ],
        );
        assert_eq!(
            strip_athena_trailers(&text),
            "Subject\n\nBody text.\n\nCo-Authored-By: A <a@example.org>\n"
        );
        let only = message("Subject", "", &[("Athena-Job", "x".into())]);
        assert_eq!(strip_athena_trailers(&only), "Subject\n");
        let body = message("Subject", "Body text.", &[("Athena-Job", "x".into())]);
        assert_eq!(strip_athena_trailers(&body), "Subject\n\nBody text.\n");
    }
}
