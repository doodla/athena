//! The landing decision (design §7.3; M7).
//!
//! ```text
//! H := tip of the user's current branch
//! require the current branch is the branch the job was dispatched from   else stale
//! require P is an ancestor of H, or a commit of H's first-parent chain has P's tree   else stale
//! (below, P is that commit when the branch was rebuilt: see `equivalent_base`)
//! require the athena-* classification of every path in P ∪ H ∪ C is the same under P's and H's rules
//! if H == P:                                     tree := tree(C)
//! elif fingerprint(H; P) == fingerprint(P; P):   tree := merge-tree --merge-base P H C
//! else:                                          stale (governed base content changed)
//! assert fingerprint(tree; P) == F               (the landed content is the verified content)
//! ```
//!
//! A job lands only on the branch it was dispatched from, even when its base commit is an ancestor of
//! another branch's tip. The dispatch branch is recorded in the job record (`dispatch_branch`). A job
//! dispatched on a detached HEAD has the empty string there; it names no branch, so it never lands. A
//! branch job finished on a detached HEAD does not land either. A job record made before the field
//! existed has no dispatch branch, and that job keeps the older rule: only the ancestor check applies.
//!
//! Before any of this, landing needs the working copy on a branch: [`refuse_detached`] stops a detached
//! HEAD with an error naming the commit and the branch the job needs, so nothing is recorded or committed.
//!
//! A landing rebuild (`resync_tip`) replaces the branch tip with commits that hold the same trees, so a
//! job that passed before it has a base that is no longer an ancestor of the tip though no governed content
//! moved. The equal-tree commit stands in for the base, and every later check runs from it, so a real
//! governed change after the rebuild still makes the job stale.
//!
//! The caller adds the closing records to the tree, gates the commit, and fast-forwards; a refused
//! fast-forward makes the job `blocked`.
//!
//! A stale job is not lost. `athena retry <job>` merges the candidate the job kept onto the branch tip
//! (`Athena::stale_seed` in `run`): a clean merge is checked and verified again as a new job, with no
//! planner or producer run, and a conflict goes to a producer run seeded from the conflicted merge. The new
//! job lands through this same rule, so the last line above still holds for it: its landed content must equal
//! the content verified on the merged tree, and a landing whose fingerprint differs is refused. What makes a
//! job stale is unchanged.

use crate::gh::{GitRemote, Remote, cutover_job_for, verification_id, work_branch};
use crate::pr::{PushRequest, check_push};
use crate::store::Records;
use crate::verify::Verified;
use crate::{Athena, Ui};
use anyhow::{Context, Result, bail};
use athena_data::history::LandingKind;
use athena_data::records::AnyRecord;
use athena_data::{JobId, RecordId};
use athena_gate::attribution::{CutoverState, cutover_state};
use athena_gate::invariant::classify_pre_merge;
use athena_git::attrs::{classification_changes, fingerprint};
use athena_git::{Git, OWN_REMOTE};
use std::collections::{BTreeMap, BTreeSet};

/// What landing on the current tip would do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Plan {
    /// Land this tree (the candidate's, or the candidate replayed over records-only changes).
    Tree(String),
    /// The job cannot land on this tip; it must be verified again.
    Stale(String),
    /// The checked-out branch is not the one the job was dispatched from; nothing lands here. The text
    /// names the dispatch branch.
    OtherBranch(String),
}

/// The branch a job was dispatched from, as its job record holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Dispatched {
    /// The record has no dispatch branch (made before the field existed): no branch check.
    Unknown,
    /// HEAD was on this branch at dispatch.
    Branch(String),
    /// HEAD was detached at dispatch (recorded as an empty branch name).
    Detached,
}

impl Dispatched {
    /// Reads the record's `dispatch_branch`: absent is `Unknown`, empty is `Detached`.
    pub fn from_record(recorded: Option<&str>) -> Self {
        match recorded {
            None => Dispatched::Unknown,
            Some("") => Dispatched::Detached,
            Some(name) => Dispatched::Branch(name.to_string()),
        }
    }
}

/// The working-copy precondition of landing: HEAD must be on a branch. A detached HEAD stops landing with
/// an error that names the commit HEAD is at and the branch the job needs, before any record or commit is
/// built. Without this check a detached HEAD surfaced further on as a stale outcome committed onto the
/// detached commit, or as a job without a verification.
///
/// A different checked-out branch is not refused here: `plan` handles it with its own text.
pub fn refuse_detached(git: &Git, expected: &Dispatched) -> Result<()> {
    if git.current_branch()?.is_some() {
        return Ok(());
    }
    let at = git.head()?.unwrap_or_default();
    let at = &at[..at.len().min(12)];
    let wanted = match expected {
        Dispatched::Branch(name) => format!("branch `{name}` (the job's dispatch branch)"),
        Dispatched::Detached | Dispatched::Unknown => "a checked-out branch".to_string(),
    };
    bail!(
        "the working copy's HEAD is detached at {at}; landing needs {wanted} checked out; nothing \
         landed. Check the branch out, then run again"
    )
}

/// The branch `id` was dispatched from, read from its job record at `head`. A `head` that lacks the job
/// (a HEAD detached on an older commit) falls back to the first local branch, in name order, whose tip
/// holds a job record with a dispatch branch. The result is `Unknown` when no record names one.
pub fn dispatched_from(git: &Git, head: &str, id: &JobId) -> Result<Dispatched> {
    let records = Records::load(git, head)?;
    if let Some(job) = records.jobs.get(id.as_str()).and_then(|j| j.job.as_ref()) {
        return Ok(Dispatched::from_record(job.dispatch_branch.as_deref()));
    }
    let path = format!("{}/job.json", id.dir());
    let listed = git.run(["for-each-ref", "--format=%(refname:short)", "refs/heads"])?;
    let mut branches: Vec<&str> = listed.lines().filter(|b| !b.is_empty()).collect();
    branches.sort_unstable();
    for branch in branches {
        let Some(bytes) = git.show_file(branch, &path)? else {
            continue;
        };
        if let Ok(AnyRecord::Job(job)) = AnyRecord::parse(&path, &bytes)
            && job
                .dispatch_branch
                .as_deref()
                .is_some_and(|b| !b.is_empty())
        {
            return Ok(Dispatched::from_record(job.dispatch_branch.as_deref()));
        }
    }
    Ok(Dispatched::Unknown)
}

/// The commit of the branch at `head` that stands in for a job's base commit `base`, or `None` when the
/// branch holds none.
///
/// `base` itself when it is an ancestor of `head`. Otherwise the branch was rebuilt after the job was
/// dispatched (a landing rebuild replays the later commits onto the commit the host made, see
/// [`resync_tip`]), and the commit that replaced the base has the base's tree: the newest commit on `head`'s
/// first-parent chain, outside the history of `base`, whose tree equals the base's. An equal tree is the
/// whole claim: every check after this one compares trees, so it gives the result it would give for the
/// base. A rebuild that changed the base's content (the host merged other work in, or the job was
/// squashed together with another one) leaves no such commit, and the job stays stale.
///
/// The walk follows first parents only and stops at `base`'s own history, so a rebuilt branch costs the
/// length of the rebuilt section; only a head that shares no history with `base` is walked whole.
pub fn equivalent_base(git: &Git, base: &str, head: &str) -> Result<Option<String>> {
    if git.is_ancestor(base, head)? {
        return Ok(Some(base.to_string()));
    }
    git.commit_with_tree(head, base, &git.tree_of(base)?)
        .map_err(Into::into)
}

/// Decides how `verified` lands on `head`, the tip of the checked-out branch. A job dispatched from a
/// branch lands only while that branch is checked out.
pub fn plan(git: &Git, verified: &Verified, head: &str, dispatched: &Dispatched) -> Result<Plan> {
    let p = verified.base();
    let c = verified.candidate();
    match dispatched {
        Dispatched::Unknown => {}
        Dispatched::Detached => {
            return Ok(Plan::OtherBranch(
                "the job was dispatched on a detached HEAD (recorded as an empty branch name), which \
                 names no branch to land on; nothing landed"
                    .into(),
            ));
        }
        Dispatched::Branch(name) => match git.current_branch()? {
            Some(current) if current == *name => {}
            Some(current) => {
                return Ok(Plan::OtherBranch(format!(
                    "the job was dispatched on branch `{name}`, but branch `{current}` is checked out; \
                     nothing landed"
                )));
            }
            None => {
                return Ok(Plan::OtherBranch(format!(
                    "the job was dispatched on branch `{name}`, but HEAD is detached; nothing landed"
                )));
            }
        },
    }
    // From here on `p` is the base itself, or the commit of a rebuilt branch that stands in for it.
    let Some(equivalent) = equivalent_base(git, p, head)? else {
        return Ok(Plan::Stale(
            "the job's base commit is no longer an ancestor of the branch".into(),
        ));
    };
    let p = equivalent.as_str();
    let mut paths: BTreeSet<String> = BTreeSet::new();
    for treeish in [p, head, c] {
        paths.extend(git.ls_tree(treeish)?.into_iter().map(|e| e.path));
    }
    let paths: Vec<String> = paths.into_iter().collect();
    let moved = classification_changes(git, p, head, &paths)?;
    if !moved.is_empty() {
        return Ok(Plan::Stale(format!(
            "exclusion rules changed since dispatch (first: {})",
            moved[0]
        )));
    }
    let tree = if head == p {
        git.tree_of(c)?
    } else if fingerprint(git, head, p)? == fingerprint(git, p, p)? {
        match git.merge_tree(p, head, c)? {
            Some(tree) => tree,
            None => {
                return Ok(Plan::Stale(
                    "replaying the candidate over the records added since dispatch conflicted"
                        .into(),
                ));
            }
        }
    } else {
        let by = match first_governed_change(git, p, head)? {
            Some((commit, subject)) => format!(" (first by {} \"{subject}\")", &commit[..12]),
            None => String::new(),
        };
        return Ok(Plan::Stale(format!(
            "governed content changed on the branch since dispatch{by}; nothing landed, and that \
             change is untouched"
        )));
    };
    let landed = fingerprint(git, &tree, p)?;
    if landed != verified.fingerprint() {
        bail!(
            "the content to land ({landed}) differs from the verified content ({}); refusing to land",
            verified.fingerprint()
        );
    }
    Ok(Plan::Tree(tree))
}

/// Where the local branch should move after the host merged a job's pull request, or `None` when it need not.
///
/// A squash (or a rebase) merge makes a commit that does not descend from the branch's commits, so the job's
/// landed commit `landed` stays on the local branch but never reaches the base branch's history, and the next
/// pull request cut from the branch conflicts with it. The fix is to rebuild: the commits after `landed` (later
/// landed jobs, records, hand work) are replayed, in order and with their messages, on top of `merged`, the
/// commit the host made. The result holds everything the branch held. A conflict is an error and nothing moves.
///
/// `None` when `merged` is already part of `head` (a merge commit that was pulled, or an earlier resync), or
/// when `landed` is not on `head` (there is nothing of the job to replace).
pub fn resync_tip(
    git: &Git,
    head: &str,
    landed: &str,
    merged: &str,
    sign: bool,
) -> Result<Option<String>> {
    Ok(resync_tip_keeping(git, head, landed, merged, &BTreeMap::new(), sign)?.map(|r| r.tip))
}

/// A work branch on the remote that holds a commit the rebuild replays: the branch and the commit it holds
/// now. The head may differ from the replayed commit when an earlier attempt of the rebuild already pushed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Published {
    pub branch: String,
    pub head: String,
}

/// One push the rebuild needs: `commit` goes to `branch`, which holds `expected` now. It is always a plain
/// push: `expected` is an ancestor of `commit`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Push {
    pub branch: String,
    pub commit: String,
    pub expected: String,
}

/// The result of [`resync_tip_keeping`]: the new tip of the local branch and the pushes to make before the
/// branch moves there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rebuilt {
    pub tip: String,
    pub pushes: Vec<Push>,
}

/// [`resync_tip`] that also keeps the commits already pushed to a work branch.
///
/// Root cause this ends: the head of a work branch on the remote was not an input to the rebuild, and the
/// push was treated as the last step. A later job whose landing commit `X` was pushed (an open pull request
/// stacked on the merged one) was replayed to a new commit `X'` that has no link to `X`, so the next push to
/// its branch was not a fast-forward and the landing was refused.
///
/// `published` maps a commit of `landed..head` (first-parent chain) to the work branch that holds it. For
/// such a commit `X` whose branch still holds exactly `X`, the rebuild first adds a keep commit `K` (the tree
/// of the tip so far, parents: that tip and `X`) and then replays `X` on `K`. The result `X'` has `X` as an
/// ancestor, so `X'` is a fast-forward of the branch: it is returned as a [`Push`], and nothing is pushed
/// here. `K` holds no change of its own, so the gate reads it as a records-only commit. When the branch
/// already holds a descendant of `merged` whose tree is what the replay gives (an earlier attempt pushed it),
/// that commit is adopted and nothing is pushed. With an empty map the result is that of [`resync_tip`].
///
/// `None` when `merged` is already part of `head`, or when `landed` is not on `head`.
pub fn resync_tip_keeping(
    git: &Git,
    head: &str,
    landed: &str,
    merged: &str,
    published: &BTreeMap<String, Published>,
    sign: bool,
) -> Result<Option<Rebuilt>> {
    if git.is_ancestor(merged, head)? || !git.is_ancestor(landed, head)? {
        return Ok(None);
    }
    let mut tip = merged.to_string();
    let mut from = landed.to_string();
    let mut pushes = Vec::new();
    if !published.is_empty() {
        let chain = git.run([
            "rev-list",
            "--reverse",
            "--first-parent",
            &format!("{landed}..{head}"),
        ])?;
        for commit in chain.lines().map(str::trim).filter(|l| !l.is_empty()) {
            let Some(found) = published.get(commit) else {
                continue;
            };
            let prev = git.parents(commit)?.into_iter().next().with_context(|| {
                format!("commit {commit} has no parent, so it cannot be replayed")
            })?;
            let before = git.replay(&tip, &from, &prev, sign)?;
            let trial = git.replay(&before, &prev, commit, sign)?;
            let adopted = found.head != commit
                && git.is_ancestor(merged, &found.head).unwrap_or(false)
                && git
                    .tree_of(&found.head)
                    .is_ok_and(|tree| git.tree_of(&trial).is_ok_and(|want| tree == want));
            tip = if adopted {
                found.head.clone()
            } else if found.head == commit && trial != before {
                let keep = git.commit_tree(
                    &git.tree_of(&before)?,
                    &[&before, commit],
                    &keep_message(commit),
                    sign,
                )?;
                let replayed = git.replay(&keep, &prev, commit, sign)?;
                pushes.push(Push {
                    branch: found.branch.clone(),
                    commit: replayed.clone(),
                    expected: commit.to_string(),
                });
                replayed
            } else {
                trial
            };
            from = commit.to_string();
        }
    }
    let tip = git.replay(&tip, &from, head, sign)?;
    Ok(Some(Rebuilt { tip, pushes }))
}

/// The message of a keep commit: it holds no change and no `Athena-` trailer.
fn keep_message(commit: &str) -> String {
    format!(
        "Keep the pushed commit {commit}\n\nThe host merged the pull request without the commits of \
         this branch. This commit holds no change; it keeps the pushed head of a later job's work \
         branch in the history, so that the next push of that branch is a fast-forward.\n"
    )
}

/// One commit of a pull request, classified by what it contains (§5.3 of
/// `docs/design/records-history.md`). `job` and `verification` are set exactly for
/// [`LandingKind::JobLanding`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrCommit {
    pub sha: String,
    pub tree: String,
    pub kind: LandingKind,
    /// The job whose closing records the commit adds.
    pub job: Option<JobId>,
    /// The record that verifies that job's work.
    pub verification: Option<RecordId>,
}

/// The commits of a pull request, oldest first: every commit in `remote_base..head` (§5.3), each classified
/// from its content alone. Messages are never read. A commit is judged against its first parent, under the
/// first parent's exclusion rules (the gate's own view of it), by the first rule that applies:
///
/// 1. It adds the closing records of a job (`athena_gate::invariant::closing_jobs`, the single source of
///    truth for "this commit lands a job"): [`LandingKind::JobLanding`], carrying that job and its
///    verification record, which must be in the commit's tree. A job whose recorded outcome is not landed
///    does not count, so the commit that adds a blocked outcome is records only, and the later commit that
///    adds `outcome-landed.json` is the landing. The records of a held job (a candidate with no
///    verification and no outcome) do not count either: they claim no landing. Closing records of more
///    than one job are an error.
/// 2. It adds an intervention record (`records/interventions/<month>/<id>.json`):
///    [`LandingKind::DeclaredIntervention`].
/// 3. Otherwise, if the governed fingerprint changed, nothing covers the change: an error.
/// 4. Otherwise it touched only records and paths the rules exclude: [`LandingKind::RecordsOnly`]. An owner
///    path counts only where the rules exclude it, so one without the exclusion falls under rule 3.
///
/// An error names the commit's sha, the base and the head, and nothing is recorded: a commit nothing
/// verified must not be written into a landing record. An empty range is an error too.
///
/// The head is always the landing commit: the candidate that `go` pushes early, when verification starts, is
/// replaced by the landing commit before the head is judged (`gh::land_pr`), so it never appears here.
pub fn pr_commits(git: &Git, remote_base: &str, head: &str) -> Result<Vec<PrCommit>> {
    let listing = git.run(["rev-list", "--reverse", &format!("{remote_base}..{head}")])?;
    let mut commits = Vec::new();
    for sha in listing.lines().map(str::trim).filter(|l| !l.is_empty()) {
        commits.push(classify_commit(git, remote_base, head, sha)?);
    }
    if commits.is_empty() {
        bail!(
            "the PR head {head} adds no commit to the remote base {remote_base}; nothing to record"
        );
    }
    Ok(commits)
}

/// Classifies the one commit `sha` of the range `remote_base..head` by the rules of [`pr_commits`], which
/// calls this for each commit. It is public so a caller can judge every commit and report all the bad ones
/// rather than only the first.
pub fn classify_commit(git: &Git, remote_base: &str, head: &str, sha: &str) -> Result<PrCommit> {
    let between = || {
        format!(
            "commit {sha} lies between the remote base and the PR head (base {remote_base}, head {head})"
        )
    };
    let covered = match classify_pre_merge(git, sha)? {
        Ok(covered) => covered,
        Err(uncovered) => bail!("{} and {}", between(), uncovered.clause()),
    };
    let verification = match &covered.job {
        Some(job) => Some(verification_id(job, sha)?),
        None => None,
    };
    Ok(PrCommit {
        sha: sha.to_string(),
        tree: covered.tree,
        kind: covered.kind,
        job: covered.job,
        verification,
    })
}

impl Athena {
    /// Moves the current branch onto the commit the host made for a merged pull request (see [`resync_tip`]).
    /// Local edits in the checkout are kept; if one is in the way of the move, the branch stays as it was and
    /// the error says so.
    ///
    /// This form pushes nothing and keeps no pushed head; see [`Athena::rebuild_after_merge`].
    pub fn resync_onto_merge(&self, landed: &str, merged: &str, ui: &dyn Ui) -> Result<()> {
        self.rebuild(None, "", landed, merged, ui)
    }

    /// [`Athena::resync_onto_merge`] for the job `job` whose pull request the host merged, with the work
    /// branches on the repository's own origin as an input.
    ///
    /// Root cause this ends: the remote head of a work branch was not an input to the rebuild, and the push
    /// was treated as the last step, so the local branch moved before anything was pushed and diverged from a
    /// branch already pushed (an open pull request stacked on the merged one). Now, when the gate's own
    /// cutover state is shown (see `published_heads`) the heads of those branches are read first, the rebuild
    /// keeps each (see [`resync_tip_keeping`]), the work branches are pushed as plain fast-forwards, and only
    /// then does the local branch move. A repository without an origin, or one whose cutover is not shown,
    /// is rebuilt as before and nothing is pushed.
    ///
    /// Whether the credential can write those branches at all is the other input, and it is read before the
    /// merge, by [`Athena::check_work_pushes`]: a refusal there stops the landing with the pull request still
    /// open, so the branch never has to be left behind a merge.
    ///
    /// A refused push leaves the local branch where it was. The pull request stays merged, and `athena land
    /// <job>` runs the rebuild again; pushes already made are adopted, not repeated.
    pub fn rebuild_after_merge(
        &self,
        job: &str,
        landed: &str,
        merged: &str,
        ui: &dyn Ui,
    ) -> Result<()> {
        if self.git.own_origin_url(OWN_REMOTE).is_err() {
            return self.rebuild(None, job, landed, merged, ui);
        }
        let remote = GitRemote {
            git: &self.git,
            name: OWN_REMOTE,
        };
        self.rebuild(Some(&remote), job, landed, merged, ui)
    }

    /// The rebuild. With no `remote`, or nothing published, it is one locked step: replay and move. Otherwise
    /// the order is: read the heads (no lock), plan (under the lock, local objects only), push (no lock, so a
    /// slow push never blocks another command), then move the branch under the lock again, only if the head
    /// is still what was planned from.
    fn rebuild(
        &self,
        remote: Option<&dyn Remote>,
        job: &str,
        landed: &str,
        merged: &str,
        ui: &dyn Ui,
    ) -> Result<()> {
        let read_at = self.head()?;
        let published = match remote {
            Some(remote) => self.published_heads(remote, &read_at, landed, merged, ui),
            None => BTreeMap::new(),
        };
        let sign = self.git.signs_commits()?;
        let (head, rebuilt) = {
            let _lock = self.state.lock_repository()?;
            let head = self.head()?;
            if !published.is_empty() && head != read_at {
                bail!(
                    "the pull request is merged and stays merged, but the branch moved while the work \
                     branches were read (it held {read_at}, now {head}); nothing was pushed and the \
                     branch is unchanged. Run `athena land {job}` to run the rebuild again"
                );
            }
            let rebuilt = resync_tip_keeping(&self.git, &head, landed, merged, &published, sign)
                .with_context(|| {
                    format!(
                        "could not rebuild the branch on the merged commit {merged}; the branch is \
                         unchanged (it still holds {head})"
                    )
                })?;
            if published.is_empty() {
                let Some(rebuilt) = rebuilt else {
                    return Ok(());
                };
                return self.move_branch(&head, &rebuilt.tip, merged, false, ui);
            }
            (head, rebuilt)
        };
        let Some(Rebuilt { tip, pushes }) = rebuilt else {
            return Ok(());
        };
        let remote = remote.expect("a published head is read only through a remote");
        for push in &pushes {
            let refused = |problem: String, from_remote: bool| {
                // The credential's refusal is named as such, so the person reading it knows to fix the
                // permission before running the command again.
                let permission = if from_remote && is_permission_refusal(&problem) {
                    format!(
                        "; the credential cannot write {}: write permission is missing",
                        push.branch
                    )
                } else {
                    String::new()
                };
                anyhow::anyhow!(
                    "the pull request is merged and stays merged, but {} on origin was not updated \
                     ({problem}{permission}); the local branch is unchanged (it still holds {head}). \
                     Run `athena land {job}` to run the rebuild again",
                    push.branch
                )
            };
            check_push(
                &self.git,
                &PushRequest {
                    allowed_branch: &push.branch,
                    branch: &push.branch,
                    local_head: &push.commit,
                    remote_head: Some(&push.expected),
                },
            )
            .map_err(|problem| refused(problem.to_string(), false))?;
            remote
                .push(&push.branch, &push.commit)
                .map_err(|problem| refused(format!("{problem:#}"), true))?;
            ui.line(&format!(
                "{} now holds {}, a fast-forward of the commit it held ({})",
                push.branch,
                &push.commit[..push.commit.len().min(12)],
                &push.expected[..push.expected.len().min(12)]
            ));
        }
        let _lock = self.state.lock_repository()?;
        let now = self.head()?;
        if now != head {
            bail!(
                "the pull request is merged and stays merged and the work branches are updated, but \
                 the branch moved during the push (it held {head}, now {now}) and is unchanged. Run \
                 `athena land {job}` to run the rebuild again"
            );
        }
        let after_push = !pushes.is_empty();
        self.move_branch(&head, &tip, merged, after_push, ui)
    }

    /// Moves the branch and the work tree to `tip`, keeping local edits.
    fn move_branch(
        &self,
        head: &str,
        tip: &str,
        merged: &str,
        after_push: bool,
        ui: &dyn Ui,
    ) -> Result<()> {
        match self.git.reset_keep(tip)? {
            Ok(()) => {
                ui.line(&format!(
                    "the branch was rebuilt on the merged commit {}; it held {} before",
                    &merged[..merged.len().min(12)],
                    &head[..head.len().min(12)]
                ));
                Ok(())
            }
            Err(stderr) => {
                let note = if after_push {
                    "; the work branches were already updated, and running the command again adopts them"
                } else {
                    ""
                };
                bail!(
                    "could not move the branch onto the merged commit: {}. The branch is unchanged; move \
                     the local edits aside and run the command again{note}",
                    stderr.trim()
                )
            }
        }
    }

    /// The work branches on origin that hold a commit the rebuild replays, keyed by that commit.
    ///
    /// Only the commits of `landed..head` that the gate reads as a job landing (`classify_pre_merge`) are
    /// looked at, so the merged job's own landing and branch are never read or touched. Nothing is kept
    /// unless the gate's own cutover state is shown: `[history] cutover_job` is read at `head`,
    /// [`athena_gate::attribution::cutover_state`] must be `Shown` and its `c0` an ancestor of `head`. A
    /// config that names a cutover job while the import is not on the records branch keeps nothing: the
    /// old rules still apply then. A read that fails is shown as one line and that branch keeps nothing.
    fn published_heads(
        &self,
        remote: &dyn Remote,
        head: &str,
        landed: &str,
        merged: &str,
        ui: &dyn Ui,
    ) -> BTreeMap<String, Published> {
        if !matches!(self.git.is_ancestor(merged, head), Ok(false)) {
            return BTreeMap::new();
        }
        self.stacked_heads(remote, head, landed, ui)
    }

    /// The part of [`Athena::published_heads`] that needs no merged commit: the work branches on origin of the
    /// later jobs that land on `landed..head`. It is what the rebuild will push, and what
    /// [`Athena::check_work_pushes`] probes before the merge, so the two cannot name different branches.
    fn stacked_heads(
        &self,
        remote: &dyn Remote,
        head: &str,
        landed: &str,
        ui: &dyn Ui,
    ) -> BTreeMap<String, Published> {
        let mut found = BTreeMap::new();
        let git = &self.git;
        if !matches!(git.is_ancestor(landed, head), Ok(true)) {
            return found;
        }
        let Some(cutover) = cutover_job_for(git, head) else {
            return found;
        };
        match cutover_state(git, &cutover) {
            Ok(CutoverState::Shown { c0 }) if git.is_ancestor(&c0, head).unwrap_or(false) => {}
            Ok(_) => return found,
            Err(problem) => {
                ui.line(&format!(
                    "no pushed work branch is kept: the cutover state could not be read ({problem:#})"
                ));
                return found;
            }
        }
        let chain = match git.run([
            "rev-list",
            "--reverse",
            "--first-parent",
            &format!("{landed}..{head}"),
        ]) {
            Ok(chain) => chain,
            Err(problem) => {
                ui.line(&format!(
                    "no pushed work branch is kept: the commits could not be listed ({problem})"
                ));
                return found;
            }
        };
        for commit in chain.lines().map(str::trim).filter(|l| !l.is_empty()) {
            let Ok(Ok(covered)) = classify_pre_merge(git, commit) else {
                continue;
            };
            let (LandingKind::JobLanding, Some(job)) = (covered.kind, covered.job) else {
                continue;
            };
            let branch = work_branch(&job);
            let read = || -> Result<Option<String>> {
                let Some(head) = remote.remote_head(&branch)? else {
                    return Ok(None);
                };
                Ok(git.ensure_commit(OWN_REMOTE, &head)?.then_some(head))
            };
            match read() {
                Ok(Some(head)) => {
                    found.insert(commit.to_string(), Published { branch, head });
                }
                Ok(None) => {}
                Err(problem) => ui.line(&format!(
                    "{branch} is not kept: its head on origin could not be read ({problem:#})"
                )),
            }
        }
        found
    }

    /// Reads, before the pull request is merged, whether the credential git pushes with can write to origin.
    ///
    /// Root cause this ends: landing did not know whether the credential could write the work branches, and
    /// treated the push as the last step, so a refusal was found only after the host had merged. For each
    /// work branch the rebuild will push (see `stacked_heads`) this runs `git push --dry-run` of the commit
    /// the branch already holds on origin. That is an up-to-date no-op that writes no ref and sends no object,
    /// yet it asks receive-pack the same question a real push asks. A permission-shaped refusal (see
    /// [`is_permission_refusal`]) is an error naming the branch, and the caller stops before the merge. Any
    /// other failure is a warning in the returned list: it says nothing about permission, and the real push
    /// reports its own error.
    ///
    /// It shows credential-level write access at this moment. It does not show a branch rule, the `workflow`
    /// scope, a non-fast-forward or a lock; those still reach the rebuild's refused push. Nothing is written
    /// to origin, and a repository without an origin has nothing to check.
    pub(crate) fn check_work_pushes(
        &self,
        job: &str,
        landed: &str,
        ui: &dyn Ui,
    ) -> Result<Vec<String>> {
        if self.git.own_origin_url(OWN_REMOTE).is_err() {
            return Ok(Vec::new());
        }
        let remote = GitRemote {
            git: &self.git,
            name: OWN_REMOTE,
        };
        let head = self.head()?;
        let mut warnings = Vec::new();
        for published in self.stacked_heads(&remote, &head, landed, ui).values() {
            match dry_run_push(&self.git, &published.branch, &published.head) {
                Probe::Allowed => {}
                Probe::Refused(said) => bail!(
                    "the credential cannot write {} on origin: write permission is missing. The pull \
                     request was not merged and the local branch is unchanged. Git said: {}. Give the \
                     credential write access to the repository, then run `athena land {job}` again",
                    published.branch,
                    first_lines(&said)
                ),
                Probe::Unknown(why) => warnings.push(format!(
                    "write permission on {} could not be checked ({why}); the landing goes on and the \
                     push reports its own error",
                    published.branch
                )),
            }
        }
        Ok(warnings)
    }
}

/// What a dry-run push said about the credential.
enum Probe {
    /// Git accepted the push as it would send it.
    Allowed,
    /// Git's own refusal, which is shaped like a missing permission.
    Refused(String),
    /// A failure that says nothing about permission, or git did not run.
    Unknown(String),
}

/// `git push --dry-run` of `commit` to `branch` on origin. The guard of OLY-B-BND-01 runs first, as for every
/// push. With `commit` the head origin already holds, the push is an up-to-date no-op that writes nothing.
fn dry_run_push(git: &Git, branch: &str, commit: &str) -> Probe {
    if let Err(problem) = git.own_origin_url(OWN_REMOTE) {
        return Probe::Unknown(problem.to_string());
    }
    let spec = format!("{commit}:refs/heads/{branch}");
    match git.exit(["push", "--dry-run", OWN_REMOTE, &spec], None, &[]) {
        Ok(exit) if exit.code == Some(0) => Probe::Allowed,
        Ok(exit) if is_permission_refusal(&exit.stderr) => Probe::Refused(exit.stderr),
        Ok(exit) => Probe::Unknown(format!(
            "git exited {}: {}",
            exit.code
                .map_or_else(|| "without a status".to_string(), |c| c.to_string()),
            first_lines(&exit.stderr)
        )),
        Err(problem) => Probe::Unknown(problem.to_string()),
    }
}

/// The first three non-empty lines of git's text, on one line.
fn first_lines(text: &str) -> String {
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .take(3)
        .collect();
    lines.join(" / ")
}

/// Whether git's push error `text` says the credential may not write: an HTTP 403 or 401, or one of the
/// phrases a host uses for it. The numbers must stand alone (not next to a letter or digit), so a commit id
/// or a job id holding `403` never matches. The wording is the host's documented one, not measured here.
pub(crate) fn is_permission_refusal(text: &str) -> bool {
    const PHRASES: [&str; 7] = [
        "forbidden",
        "unauthorized",
        "permission denied",
        "permission to ",
        "write access to repository not granted",
        "authentication failed",
        "invalid username or password",
    ];
    let lower = text.to_ascii_lowercase();
    if PHRASES.iter().any(|phrase| lower.contains(phrase)) {
        return true;
    }
    let bytes = lower.as_bytes();
    ["403", "401"].iter().any(|code| {
        lower.match_indices(code).any(|(at, _)| {
            let before = at.checked_sub(1).map(|i| bytes[i]);
            let after = bytes.get(at + code.len()).copied();
            !before.is_some_and(|b| b.is_ascii_alphanumeric())
                && !after.is_some_and(|b| b.is_ascii_alphanumeric())
        })
    })
}

/// The first commit after `base` on the way to `head` that changed governed content, with its subject.
fn first_governed_change(git: &Git, base: &str, head: &str) -> Result<Option<(String, String)>> {
    let before = fingerprint(git, base, base)?;
    let commits = git.run([
        "rev-list",
        "--reverse",
        "--first-parent",
        &format!("{base}..{head}"),
    ])?;
    for commit in commits.lines() {
        if fingerprint(git, commit, base)? != before {
            let subject = git.run(["log", "-1", "--format=%s", commit])?;
            return Ok(Some((commit.to_string(), subject.trim().to_string())));
        }
    }
    Ok(None)
}

/// Job records for tests that need a pull request holding a real job landing.
#[cfg(test)]
pub(crate) mod fixtures {
    use athena_data::records::{
        AnyRecord, Candidate, Outcome, OutcomeState, Totals, Verdict, Verification,
    };
    use athena_data::{JobId, Quantity, Unit};
    use athena_git::Git;
    use std::collections::BTreeMap;

    /// A file to commit: its path and its text.
    pub type File = (String, String);

    fn file(record: AnyRecord) -> File {
        (record.canonical_path(), record.to_json())
    }

    pub fn candidate(job: &JobId) -> File {
        file(AnyRecord::Candidate(Box::new(Candidate {
            job: job.clone(),
            base_commit: "0".repeat(40),
            base_fingerprint: None,
            previous_job: None,
            candidate_commit: Some("c".repeat(40)),
            candidate_tree: None,
            changes: vec![],
            fingerprint: Some("f".repeat(64)),
            violations: vec![],
            producer_report: None,
        })))
    }

    pub fn verification(job: &JobId) -> File {
        file(AnyRecord::Verification(Box::new(Verification {
            job: job.clone(),
            candidate_commit: "c".repeat(40),
            verified_fingerprint: "f".repeat(64),
            tool_config_from_base: vec![],
            checks: vec![],
            check_cleanup: vec![],
            verifier_invocation: None,
            criteria: vec![],
            findings: vec![],
            request_reading_mismatch: None,
            agent_verdict: Some(Verdict::Pass),
            final_verdict: Verdict::Pass,
            reasons: vec![],
            inputs: vec![],
            summary: None,
        })))
    }

    /// `outcome.json`, or `outcome-<state>.json` when `after_blocked`.
    pub fn outcome(job: &JobId, state: OutcomeState, after_blocked: bool) -> File {
        let zero = || Quantity::reported(0.0, Unit::Usd, "sum");
        file(AnyRecord::Outcome(Box::new(Outcome {
            job: job.clone(),
            state,
            reason: "test".into(),
            at: "2026-10-24T12:00:00Z".parse().unwrap(),
            totals: Some(Totals {
                cost_all: zero(),
                cost_execution: zero(),
                wall_time_execution: None,
                tokens: BTreeMap::new(),
                invocations: 0,
            }),
            branch: None,
            base_commit: None,
            candidate_commit: None,
            after_blocked,
            through_commit: None,
        })))
    }

    /// The closing records of a job that landed in one commit.
    pub fn landed(job: &JobId) -> Vec<File> {
        vec![
            candidate(job),
            verification(job),
            outcome(job, OutcomeState::Landed, false),
        ]
    }

    /// Writes `files` under the work tree of `git`, stages everything and commits with `message`; returns
    /// the new commit.
    pub fn commit(git: &Git, files: &[File], message: &str) -> String {
        for (path, text) in files {
            let full = git.dir().join(path);
            std::fs::create_dir_all(full.parent().unwrap()).unwrap();
            std::fs::write(full, text).unwrap();
        }
        git.run(["add", "-A"]).unwrap();
        git.run(["commit", "-q", "-m", message]).unwrap();
        git.head().unwrap().unwrap()
    }

    /// A file with a fixed text, for governed or owner changes.
    pub fn plain(path: &str, text: &str) -> File {
        (path.to_string(), text.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::verify::{Judgment, verified};
    use athena_data::records::{OutcomeState, Verdict};
    use fixtures::plain;

    fn repo() -> (tempfile::TempDir, Git) {
        let dir = tempfile::tempdir().unwrap();
        let git = Git::isolated(dir.path());
        git.run(["init", "-q", "-b", "main"]).unwrap();
        std::fs::write(
            dir.path().join(".gitattributes"),
            "/PRIVATE.md athena-exclude\n",
        )
        .unwrap();
        std::fs::write(dir.path().join("a.txt"), "a\n").unwrap();
        git.run(["add", "-A"]).unwrap();
        git.run(["commit", "-q", "-m", "base"]).unwrap();
        (dir, git)
    }

    fn commit(git: &Git, dir: &std::path::Path, path: &str, text: &str) -> String {
        std::fs::write(dir.join(path), text).unwrap();
        git.run(["add", "-A"]).unwrap();
        git.run(["commit", "-q", "-m", path]).unwrap();
        git.head().unwrap().unwrap()
    }

    fn pass(base: &str, candidate: &str, fingerprint: &str) -> Verified {
        let judgment = Judgment {
            criteria: vec![],
            findings: vec![],
            agent_verdict: Some(Verdict::Pass),
            final_verdict: Verdict::Pass,
            reasons: vec![],
        };
        verified(&judgment, base, candidate, fingerprint).unwrap()
    }

    /// A base P and a candidate C on a side branch, with C's fingerprint.
    fn base_and_candidate() -> (tempfile::TempDir, Git, String, String, String) {
        let (dir, git) = repo();
        let p = git.head().unwrap().unwrap();
        git.run(["checkout", "-q", "-b", "candidate"]).unwrap();
        let c = commit(&git, dir.path(), "a.txt", "changed\n");
        git.run(["checkout", "-q", "main"]).unwrap();
        let f = fingerprint(&git, &c, &p).unwrap();
        (dir, git, p, c, f)
    }

    fn merge_base(git: &Git, a: &str, b: &str) -> String {
        git.run(["merge-base", a, b]).unwrap().trim().to_string()
    }

    fn commit_message(
        git: &Git,
        dir: &std::path::Path,
        path: &str,
        text: &str,
        message: &str,
    ) -> String {
        let full = dir.join(path);
        std::fs::create_dir_all(full.parent().unwrap()).unwrap();
        std::fs::write(full, text).unwrap();
        git.run(["add", "-A"]).unwrap();
        git.run(["commit", "-q", "-m", message]).unwrap();
        git.head().unwrap().unwrap()
    }

    #[test]
    fn after_a_squash_the_branch_is_rebuilt_on_it_and_the_next_pull_request_is_clean() {
        let (dir, git) = repo();
        let root = dir.path();
        std::fs::write(root.join("a.txt"), "1\n2\n3\n").unwrap();
        git.run(["commit", "-q", "-am", "lines"]).unwrap();
        let start = git.head().unwrap().unwrap();
        // The branch: job A lands, then job B (which edits A's line again), then B's records, then a hand edit.
        let landed = commit_message(
            &git,
            root,
            "a.txt",
            "A\n2\n3\n",
            "Job A\n\nAthena-Job: ja\n",
        );
        commit_message(
            &git,
            root,
            "a.txt",
            "B\n2\n3\n",
            "Job B\n\nAthena-Job: jb\n",
        );
        commit_message(
            &git,
            root,
            "records/b.json",
            "{}\n",
            "Records\n\nAthena-Job: jb\n",
        );
        let head = commit_message(&git, root, "notes.txt", "hand\n", "Hand edit\n");

        // The host squashes job A's pull request onto main, which also gained a commit of its own.
        git.run(["checkout", "-q", "-b", "origin-main", &start])
            .unwrap();
        commit_message(&git, root, "other.txt", "o\n", "Other work");
        let moved = git.head().unwrap().unwrap();
        let text = git.squash_text(&landed).unwrap();
        let squash_tree = git.merge_tree(&start, &moved, &landed).unwrap().unwrap();
        let squash = git
            .commit_tree(
                &squash_tree,
                &[&moved],
                &format!("{}\n\n{}", text.title, text.body),
                false,
            )
            .unwrap();
        git.run(["checkout", "-q", "main"]).unwrap();
        assert!(!git.is_ancestor(&squash, &head).unwrap());

        // Without the rebuild, a pull request cut from the branch conflicts with the squash.
        let before = merge_base(&git, &squash, &head);
        assert_eq!(git.merge_tree(&before, &squash, &head).unwrap(), None);

        let tip = resync_tip(&git, &head, &landed, &squash, false)
            .unwrap()
            .expect("the branch must move");
        assert!(git.is_ancestor(&squash, &tip).unwrap());
        // Later landed jobs, records and hand work are kept, in order, with their messages.
        let subjects = git
            .run(["log", "--format=%s", &format!("{squash}..{tip}")])
            .unwrap();
        assert_eq!(
            subjects.lines().collect::<Vec<_>>(),
            ["Hand edit", "Records", "Job B"]
        );
        let show =
            |path: &str| String::from_utf8(git.show_file(&tip, path).unwrap().unwrap()).unwrap();
        assert_eq!(show("a.txt"), "B\n2\n3\n");
        assert_eq!(show("records/b.json"), "{}\n");
        assert_eq!(show("notes.txt"), "hand\n");
        assert_eq!(show("other.txt"), "o\n");
        let job_b = git.message(&format!("{tip}~2")).unwrap();
        assert!(
            git.trailers(&job_b)
                .unwrap()
                .contains(&("Athena-Job".into(), "jb".into()))
        );

        // Move the branch there; the next job's pull request branch merges with main without a conflict.
        git.run(["reset", "-q", "--hard", &tip]).unwrap();
        commit_message(&git, root, "next.txt", "n\n", "Job C\n\nAthena-Job: jc\n");
        let next = git.head().unwrap().unwrap();
        let base_of_next = merge_base(&git, &squash, &next);
        assert_eq!(base_of_next, squash);
        assert!(
            git.merge_tree(&base_of_next, &squash, &next)
                .unwrap()
                .is_some()
        );

        // A second run changes nothing, and a branch that does not hold the job's commit is left alone.
        assert_eq!(
            resync_tip(&git, &next, &landed, &squash, false).unwrap(),
            None
        );
        assert_eq!(
            resync_tip(&git, &squash, &landed, &squash, false).unwrap(),
            None
        );
    }

    #[test]
    fn a_squash_the_later_work_cannot_be_carried_over_is_an_error_that_moves_nothing() {
        let (dir, git) = repo();
        let root = dir.path();
        let landed = commit_message(&git, root, "a.txt", "A\n", "Job A\n\nAthena-Job: ja\n");
        let head = commit_message(&git, root, "a.txt", "B\n", "Job B\n\nAthena-Job: jb\n");
        // The host's squash differs from the landed commit in the very line job B changes.
        git.run(["checkout", "-q", "-b", "side", "HEAD~2"]).unwrap();
        let squash = commit_message(&git, root, "a.txt", "squash differs\n", "Job A (#1)\n");
        git.run(["checkout", "-q", "main"]).unwrap();
        let err = resync_tip(&git, &head, &landed, &squash, false).unwrap_err();
        assert!(err.to_string().contains("conflicts"), "{err}");
        assert_eq!(git.head().unwrap().unwrap(), head);
    }

    /// A branch `start > A > X (job B, pushed) > hand edit`, and the host's squash of A onto `start`.
    /// Returns (git, landed A, X, head, squash).
    fn stacked_branch() -> (tempfile::TempDir, Git, String, String, String, String) {
        let (dir, git) = repo();
        let root = dir.path();
        let start = git.head().unwrap().unwrap();
        let landed = commit_message(&git, root, "a.txt", "A\n", "Job A\n\nAthena-Job: ja\n");
        let pushed = commit_message(&git, root, "b.txt", "B\n", "Job B\n\nAthena-Job: jb\n");
        let head = commit_message(&git, root, "notes.txt", "hand\n", "Hand edit\n");
        let squash = git
            .commit_tree(
                &git.tree_of(&landed).unwrap(),
                &[&start],
                "Job A (#1)\n",
                false,
            )
            .unwrap();
        (dir, git, landed, pushed, head, squash)
    }

    fn published_at(head: &str) -> BTreeMap<String, Published> {
        BTreeMap::from([(
            head.to_string(),
            Published {
                branch: "athena/jb".into(),
                head: head.to_string(),
            },
        )])
    }

    #[test]
    fn keeping_with_nothing_published_is_the_plain_resync() {
        let (_dir, git, landed, pushed, head, squash) = stacked_branch();
        let plain = resync_tip(&git, &head, &landed, &squash, false)
            .unwrap()
            .expect("the branch must move");
        let kept = resync_tip_keeping(&git, &head, &landed, &squash, &BTreeMap::new(), false)
            .unwrap()
            .expect("the branch must move");
        assert_eq!(kept.tip, plain);
        assert!(kept.pushes.is_empty());
        // A published commit that is not on the replayed chain changes nothing either.
        let elsewhere = published_at(&landed);
        let kept = resync_tip_keeping(&git, &head, &landed, &squash, &elsewhere, false)
            .unwrap()
            .expect("the branch must move");
        assert_eq!(
            git.tree_of(&kept.tip).unwrap(),
            git.tree_of(&plain).unwrap()
        );
        assert!(kept.pushes.is_empty());
        assert!(!git.is_ancestor(&pushed, &kept.tip).unwrap());
        // Nothing to do when the merge is already part of the head.
        assert_eq!(
            resync_tip_keeping(&git, &plain, &landed, &squash, &BTreeMap::new(), false).unwrap(),
            None
        );
    }

    #[test]
    fn a_published_landing_becomes_the_second_parent_of_a_keep_commit_and_only_it_is_pushed() {
        let (_dir, git, landed, pushed, head, squash) = stacked_branch();
        let plain = resync_tip(&git, &head, &landed, &squash, false)
            .unwrap()
            .unwrap();
        let kept = resync_tip_keeping(&git, &head, &landed, &squash, &published_at(&pushed), false)
            .unwrap()
            .expect("the branch must move");
        // The same content as the plain rebuild.
        assert_eq!(
            git.tree_of(&kept.tip).unwrap(),
            git.tree_of(&plain).unwrap()
        );
        // One push: the replayed landing, a fast-forward of the commit that was pushed.
        assert_eq!(kept.pushes.len(), 1, "{kept:?}");
        let push = &kept.pushes[0];
        assert_eq!(
            (push.branch.as_str(), push.expected.as_str()),
            ("athena/jb", pushed.as_str())
        );
        assert!(git.is_ancestor(&pushed, &push.commit).unwrap());
        assert!(git.is_ancestor(&squash, &push.commit).unwrap());
        assert!(git.is_ancestor(&push.commit, &kept.tip).unwrap());
        // The commit after the landing is not published.
        assert!(!git.is_ancestor(&head, &push.commit).unwrap());
        let published = git
            .run(["log", "--format=%s", &format!("{squash}..{}", push.commit)])
            .unwrap();
        assert!(!published.contains("Hand edit"), "{published}");
        // One merge, the keep commit: the first parent's tree, the pushed commit as the second parent.
        let merges = git
            .run(["rev-list", "--merges", &format!("{squash}..{}", kept.tip)])
            .unwrap();
        let keep = merges.trim();
        assert_eq!(merges.lines().count(), 1, "{merges}");
        assert_eq!(
            git.parents(keep).unwrap(),
            [squash.clone(), pushed.clone()],
            "the keep commit joins the merged commit and the pushed commit"
        );
        assert_eq!(git.tree_of(keep).unwrap(), git.tree_of(&squash).unwrap());
        assert!(!git.message(keep).unwrap().contains("Athena-"));
        assert_eq!(git.parents(&push.commit).unwrap(), [keep.to_string()]);
        // Without the keep, the pushed commit is no ancestor of the rebuilt branch.
        assert!(!git.is_ancestor(&pushed, &plain).unwrap());
    }

    #[test]
    fn a_head_pushed_by_an_earlier_attempt_is_reused_not_pushed_again() {
        let (_dir, git, landed, pushed, head, squash) = stacked_branch();
        let first =
            resync_tip_keeping(&git, &head, &landed, &squash, &published_at(&pushed), false)
                .unwrap()
                .unwrap();
        let pushed_before = first.pushes[0].commit.clone();
        // The branch holds what the first attempt pushed, and the local branch never moved.
        let mut after = published_at(&pushed);
        after.get_mut(&pushed).unwrap().head = pushed_before.clone();
        let second = resync_tip_keeping(&git, &head, &landed, &squash, &after, false)
            .unwrap()
            .unwrap();
        assert!(second.pushes.is_empty(), "{second:?}");
        assert!(git.is_ancestor(&pushed_before, &second.tip).unwrap());
        assert!(git.is_ancestor(&pushed, &second.tip).unwrap());
        assert_eq!(
            git.tree_of(&second.tip).unwrap(),
            git.tree_of(&first.tip).unwrap()
        );
        // A head of that branch that holds other content is not adopted: the replay is made as without a keep.
        let other = git
            .commit_tree(&git.tree_of(&landed).unwrap(), &[&squash], "other\n", false)
            .unwrap();
        after.get_mut(&pushed).unwrap().head = other.clone();
        let third = resync_tip_keeping(&git, &head, &landed, &squash, &after, false)
            .unwrap()
            .unwrap();
        assert!(third.pushes.is_empty());
        assert!(!git.is_ancestor(&other, &third.tip).unwrap());
    }

    #[test]
    fn a_verified_candidate_lands_on_its_base() {
        // M7 (allows): a verified candidate lands.
        let (_dir, git, p, c, f) = base_and_candidate();
        assert_eq!(
            plan(&git, &pass(&p, &c, &f), &p, &Dispatched::Unknown).unwrap(),
            Plan::Tree(git.tree_of(&c).unwrap())
        );
    }

    #[test]
    fn a_job_lands_when_the_dispatch_branch_is_checked_out() {
        // The allowing side of the branch rule: on the dispatch branch the job lands, with the head at
        // the base and after a commit that changed only an excluded path (the replay case).
        let (dir, git, p, c, f) = base_and_candidate();
        let main = Dispatched::Branch("main".into());
        assert_eq!(
            plan(&git, &pass(&p, &c, &f), &p, &main).unwrap(),
            Plan::Tree(git.tree_of(&c).unwrap())
        );
        let head = commit(&git, dir.path(), "PRIVATE.md", "private\n");
        let Plan::Tree(tree) = plan(&git, &pass(&p, &c, &f), &head, &main).unwrap() else {
            panic!("the job must land over the excluded change")
        };
        assert_eq!(fingerprint(&git, &tree, &p).unwrap(), f);
        // The replay kept the excluded file next to the candidate's change.
        let at = |path: &str| {
            git.run(["cat-file", "-p", &format!("{tree}:{path}")])
                .unwrap()
        };
        assert_eq!(at("PRIVATE.md"), "private\n");
        assert_eq!(at("a.txt"), "changed\n");
    }

    #[test]
    fn a_job_dispatched_elsewhere_is_refused_on_another_branch() {
        // The base is an ancestor of the other branch's tip, so only the branch rule refuses.
        let (_dir, git, p, c, f) = base_and_candidate();
        git.run(["checkout", "-q", "-b", "other"]).unwrap();
        assert!(git.is_ancestor(&p, &git.head().unwrap().unwrap()).unwrap());
        let Plan::OtherBranch(reason) = plan(
            &git,
            &pass(&p, &c, &f),
            &p,
            &Dispatched::Branch("main".into()),
        )
        .unwrap() else {
            panic!("the job must not land on another branch")
        };
        assert!(
            reason.contains("`main`") && reason.contains("`other`"),
            "{reason}"
        );
        // The same call without the recorded branch lands, which is what the rule changes.
        assert!(matches!(
            plan(&git, &pass(&p, &c, &f), &p, &Dispatched::Unknown).unwrap(),
            Plan::Tree(_)
        ));
    }

    #[test]
    fn the_branch_rule_is_checked_before_the_ancestor_rule() {
        let (dir, git, p, c, f) = base_and_candidate();
        git.run(["checkout", "-q", "--orphan", "rewritten"])
            .unwrap();
        let head = commit(&git, dir.path(), "b.txt", "unrelated\n");
        let decided = plan(
            &git,
            &pass(&p, &c, &f),
            &head,
            &Dispatched::Branch("main".into()),
        )
        .unwrap();
        assert!(matches!(decided, Plan::OtherBranch(_)), "{decided:?}");
    }

    #[test]
    fn a_working_copy_on_a_branch_passes_the_precondition() {
        let (_dir, git, ..) = base_and_candidate();
        for expected in [
            Dispatched::Branch("main".into()),
            Dispatched::Detached,
            Dispatched::Unknown,
        ] {
            refuse_detached(&git, &expected).unwrap();
        }
    }

    #[test]
    fn a_detached_head_is_refused_naming_the_commit_and_the_branch() {
        let (_dir, git, p, ..) = base_and_candidate();
        git.run(["checkout", "-q", "--detach"]).unwrap();
        let error = refuse_detached(&git, &Dispatched::Branch("main".into())).unwrap_err();
        let text = format!("{error:#}");
        assert!(text.contains("detached"), "{text}");
        assert!(text.contains(&p[..12]), "{text}");
        assert!(text.contains("`main`"), "{text}");
        assert!(text.contains("nothing landed"), "{text}");
        assert!(!text.contains("verification"), "{text}");
    }

    #[test]
    fn a_detached_head_is_refused_when_the_dispatch_branch_is_not_known() {
        let (_dir, git, p, ..) = base_and_candidate();
        git.run(["checkout", "-q", "--detach"]).unwrap();
        for expected in [Dispatched::Detached, Dispatched::Unknown] {
            let text = format!("{:#}", refuse_detached(&git, &expected).unwrap_err());
            assert!(
                text.contains("detached") && text.contains(&p[..12]),
                "{text}"
            );
            assert!(text.contains("a checked-out branch"), "{text}");
            assert!(!text.contains("verification"), "{text}");
        }
    }

    #[test]
    fn a_job_with_no_record_anywhere_has_an_unknown_dispatch_branch() {
        let (_dir, git, p, ..) = base_and_candidate();
        let id = JobId::parse("20261010-120000-abcd").unwrap();
        assert_eq!(dispatched_from(&git, &p, &id).unwrap(), Dispatched::Unknown);
    }

    #[test]
    fn a_job_dispatched_on_a_detached_head_never_lands() {
        let (_dir, git, p, c, f) = base_and_candidate();
        let Plan::OtherBranch(reason) =
            plan(&git, &pass(&p, &c, &f), &p, &Dispatched::Detached).unwrap()
        else {
            panic!("a detached dispatch names no branch to land on")
        };
        assert!(reason.contains("detached HEAD"), "{reason}");
    }

    #[test]
    fn a_branch_job_finished_on_a_detached_head_is_refused() {
        let (_dir, git, p, c, f) = base_and_candidate();
        git.run(["checkout", "-q", "--detach"]).unwrap();
        let Plan::OtherBranch(reason) = plan(
            &git,
            &pass(&p, &c, &f),
            &p,
            &Dispatched::Branch("main".into()),
        )
        .unwrap() else {
            panic!("a detached HEAD is not the dispatch branch")
        };
        assert!(
            reason.contains("`main`") && reason.contains("detached"),
            "{reason}"
        );
    }

    #[test]
    fn the_dispatch_branch_is_read_from_the_record() {
        assert_eq!(Dispatched::from_record(None), Dispatched::Unknown);
        assert_eq!(Dispatched::from_record(Some("")), Dispatched::Detached);
        assert_eq!(
            Dispatched::from_record(Some("main")),
            Dispatched::Branch("main".into())
        );
    }

    #[test]
    fn landing_refuses_content_that_differs_from_the_verified_content() {
        // M7 (blocks): landing after the candidate changed.
        let (_dir, git, p, c, _f) = base_and_candidate();
        let wrong = fingerprint(&git, &p, &p).unwrap();
        assert!(plan(&git, &pass(&p, &c, &wrong), &p, &Dispatched::Unknown).is_err());
    }

    #[test]
    fn a_base_that_is_no_longer_an_ancestor_makes_the_job_stale() {
        // M7 (blocks): landing when the base is no longer an ancestor.
        let (dir, git, p, c, f) = base_and_candidate();
        git.run(["checkout", "-q", "--orphan", "rewritten"])
            .unwrap();
        let rewritten = commit(&git, dir.path(), "b.txt", "history was rewritten\n");
        assert!(matches!(
            plan(&git, &pass(&p, &c, &f), &rewritten, &Dispatched::Unknown).unwrap(),
            Plan::Stale(_)
        ));
    }

    /// A job's base P sits on a landed commit L, with a later commit Q on top. The host squashes L into a
    /// commit M that has L's tree and lies beside the branch, and the branch is rebuilt on M with the real
    /// [`resync_tip`] and `reset --hard`. Returns the repository, P, the candidate C (from P), C's
    /// fingerprint and the rebuilt tip.
    fn rebuilt_after_a_squash() -> (tempfile::TempDir, Git, String, String, String, String) {
        let (dir, git) = repo();
        let root = dir.path();
        let start = git.head().unwrap().unwrap();
        let landed = commit(&git, root, "l.txt", "landed\n");
        let p = commit(&git, root, "PRIVATE.md", "p1\n");
        let q = commit(&git, root, "PRIVATE.md", "p2\n");
        git.run(["checkout", "-q", "-b", "candidate", &p]).unwrap();
        let c = commit(&git, root, "a.txt", "changed\n");
        git.run(["checkout", "-q", "main"]).unwrap();
        let f = fingerprint(&git, &c, &p).unwrap();
        let merged = git
            .commit_tree(&git.tree_of(&landed).unwrap(), &[&start], "Squash", false)
            .unwrap();
        let tip = resync_tip(&git, &q, &landed, &merged, false)
            .unwrap()
            .expect("the branch must move");
        git.run(["reset", "-q", "--hard", &tip]).unwrap();
        assert!(!git.is_ancestor(&p, &tip).unwrap());
        (dir, git, p, c, f, tip)
    }

    #[test]
    fn a_job_lands_after_a_squash_rebuild_leaves_its_base_with_an_equal_tree() {
        let (_dir, git, p, c, f, tip) = rebuilt_after_a_squash();
        // The rebuilt branch holds a commit with the base's tree, and the lookup finds it.
        let stand_in = equivalent_base(&git, &p, &tip).unwrap().unwrap();
        assert_ne!(stand_in, p);
        assert_eq!(git.tree_of(&stand_in).unwrap(), git.tree_of(&p).unwrap());
        // A base that is an ancestor stands for itself.
        assert_eq!(
            equivalent_base(&git, &stand_in, &tip).unwrap(),
            Some(stand_in.clone())
        );
        let main = Dispatched::Branch("main".into());
        let Plan::Tree(tree) = plan(&git, &pass(&p, &c, &f), &tip, &main).unwrap() else {
            panic!("the job must land on the rebuilt branch")
        };
        assert_eq!(fingerprint(&git, &tree, &p).unwrap(), f);
        let at = |path: &str| {
            git.run(["cat-file", "-p", &format!("{tree}:{path}")])
                .unwrap()
        };
        // The later commit's excluded change is kept next to the candidate's change.
        assert_eq!(at("PRIVATE.md"), "p2\n");
        assert_eq!(at("a.txt"), "changed\n");
        assert_eq!(at("l.txt"), "landed\n");
    }

    #[test]
    fn a_governed_change_after_the_rebuilt_base_still_makes_the_job_stale() {
        let (dir, git, p, c, f, _tip) = rebuilt_after_a_squash();
        let root = dir.path();
        let main = Dispatched::Branch("main".into());
        // A governed edit on the rebuilt branch.
        commit_message(&git, root, "l.txt", "edited\n", "governed edit");
        let head = git.head().unwrap().unwrap();
        let Plan::Stale(reason) = plan(&git, &pass(&p, &c, &f), &head, &main).unwrap() else {
            panic!("a governed change after the base must make the job stale")
        };
        assert!(reason.contains("governed content changed"), "{reason}");
        assert!(reason.contains("governed edit"), "{reason}");
        // Undone, the change leaves the governed content as it was, and the job lands.
        commit_message(&git, root, "l.txt", "landed\n", "revert the governed edit");
        let head = git.head().unwrap().unwrap();
        assert!(matches!(
            plan(&git, &pass(&p, &c, &f), &head, &main).unwrap(),
            Plan::Tree(_)
        ));
        // The base's own tree at the head (the excluded file back as it was at the base): the head stands in
        // for the base and the candidate's tree lands as it is.
        commit_message(&git, root, "PRIVATE.md", "p1\n", "back to the base");
        let head = git.head().unwrap().unwrap();
        assert_eq!(
            git.tree_of(&head).unwrap(),
            git.tree_of(&p).unwrap(),
            "the head has the base's tree again"
        );
        assert_eq!(
            equivalent_base(&git, &p, &head).unwrap(),
            Some(head.clone())
        );
        assert_eq!(
            plan(&git, &pass(&p, &c, &f), &head, &main).unwrap(),
            Plan::Tree(git.tree_of(&c).unwrap())
        );
    }

    #[test]
    fn a_squash_with_a_different_tree_or_one_that_holds_the_base_leaves_the_job_stale() {
        let stale = |git: &Git, p: &str, c: &str, f: &str, head: &str| {
            let Plan::Stale(reason) = plan(
                git,
                &pass(p, c, f),
                head,
                &Dispatched::Branch("main".into()),
            )
            .unwrap() else {
                panic!("the job must be stale")
            };
            assert!(reason.contains("no longer an ancestor"), "{reason}");
        };
        // (a) The host's commit holds other work too: the replayed base has another tree.
        let (dir, git) = repo();
        let root = dir.path();
        let start = git.head().unwrap().unwrap();
        let landed = commit(&git, root, "l.txt", "landed\n");
        let p = commit(&git, root, "PRIVATE.md", "p1\n");
        let q = commit(&git, root, "PRIVATE.md", "p2\n");
        git.run(["checkout", "-q", "-b", "candidate", &p]).unwrap();
        let c = commit(&git, root, "a.txt", "changed\n");
        git.run(["checkout", "-q", "main"]).unwrap();
        let f = fingerprint(&git, &c, &p).unwrap();
        git.run(["checkout", "-q", "-b", "host", &start]).unwrap();
        commit(&git, root, "l.txt", "landed\n");
        let merged = commit(&git, root, "other.txt", "other\n");
        git.run(["checkout", "-q", "main"]).unwrap();
        let tip = resync_tip(&git, &q, &landed, &merged, false)
            .unwrap()
            .unwrap();
        git.run(["reset", "-q", "--hard", &tip]).unwrap();
        assert!(!git.is_ancestor(&p, &tip).unwrap());
        assert_eq!(equivalent_base(&git, &p, &tip).unwrap(), None);
        stale(&git, &p, &c, &f, &tip);

        // (b) The squash holds the base itself (the job was dispatched before the landed one finished):
        // no commit of the rebuilt branch has the base's tree.
        let (dir, git) = repo();
        let root = dir.path();
        let start = git.head().unwrap().unwrap();
        let p = commit(&git, root, "PRIVATE.md", "p1\n");
        let landed = commit(&git, root, "l.txt", "landed\n");
        let q = commit(&git, root, "PRIVATE.md", "p2\n");
        git.run(["checkout", "-q", "-b", "candidate", &p]).unwrap();
        let c = commit(&git, root, "a.txt", "changed\n");
        git.run(["checkout", "-q", "main"]).unwrap();
        let f = fingerprint(&git, &c, &p).unwrap();
        let merged = git
            .commit_tree(&git.tree_of(&landed).unwrap(), &[&start], "Squash", false)
            .unwrap();
        let tip = resync_tip(&git, &q, &landed, &merged, false)
            .unwrap()
            .unwrap();
        git.run(["reset", "-q", "--hard", &tip]).unwrap();
        assert!(!git.is_ancestor(&p, &tip).unwrap());
        assert_eq!(equivalent_base(&git, &p, &tip).unwrap(), None);
        stale(&git, &p, &c, &f, &tip);
    }

    #[test]
    fn a_job_lands_after_plan_rebase_moves_its_base_onto_an_equal_tree() {
        let build = |onto_file: Option<(&str, &str)>| {
            let (dir, git) = repo();
            let root = dir.path();
            let start = git.head().unwrap().unwrap();
            let landed = commit(&git, root, "l.txt", "landed\n");
            let p = commit(&git, root, "PRIVATE.md", "p1\n");
            let q = commit(&git, root, "PRIVATE.md", "p2\n");
            git.run(["checkout", "-q", "-b", "candidate", &p]).unwrap();
            let c = commit(&git, root, "a.txt", "changed\n");
            git.run(["checkout", "-q", "main"]).unwrap();
            let f = fingerprint(&git, &c, &p).unwrap();
            git.run(["checkout", "-q", "-b", "host", &start]).unwrap();
            let onto = match onto_file {
                Some((path, text)) => commit(&git, root, path, text),
                None => git
                    .commit_tree(&git.tree_of(&start).unwrap(), &[&start], "Same tree", false)
                    .unwrap(),
            };
            git.run(["checkout", "-q", "main"]).unwrap();
            let crate::gh::Rebase::Moved { tip, .. } =
                crate::gh::plan_rebase(&git, &onto, &q, &landed, false).unwrap()
            else {
                panic!("the stack must move")
            };
            git.reset_keep(&tip).unwrap().unwrap();
            assert!(!git.is_ancestor(&p, &tip).unwrap());
            let main = Dispatched::Branch("main".into());
            let planned = plan(&git, &pass(&p, &c, &f), &tip, &main).unwrap();
            (planned, git, f, p, dir)
        };
        // Onto a commit with the fork's tree, the replayed commits keep their trees.
        let (planned, git, f, p, _dir) = build(None);
        let Plan::Tree(tree) = planned else {
            panic!("the job must land: {planned:?}")
        };
        assert_eq!(fingerprint(&git, &tree, &p).unwrap(), f);
        // Onto a commit with new content, the base's tree is gone from the branch.
        let (planned, ..) = build(Some(("other.txt", "other\n")));
        let Plan::Stale(reason) = planned else {
            panic!("the job must be stale: {planned:?}")
        };
        assert!(reason.contains("no longer an ancestor"), "{reason}");
    }

    #[test]
    fn a_changed_exclusion_rule_makes_the_job_stale() {
        // M7 (blocks): landing after an exclusion rule changed.
        let (dir, git, p, c, f) = base_and_candidate();
        let head = commit(
            &git,
            dir.path(),
            ".gitattributes",
            "/PRIVATE.md athena-exclude\n/a.txt athena-exclude\n",
        );
        assert!(matches!(
            plan(&git, &pass(&p, &c, &f), &head, &Dispatched::Unknown).unwrap(),
            Plan::Stale(_)
        ));
    }

    // ---- pr_commits: classification by content, with no trailers anywhere ----

    const PR_JOB: &str = "20261024-115923-02gf";

    /// A repository with `owner/` excluded by a nested rule and `lacking/` carrying a rules file that
    /// excludes nothing there; returns the base commit the pull request is cut from.
    fn pr_repo() -> (tempfile::TempDir, Git, String) {
        let (dir, git) = repo();
        fixtures::commit(
            &git,
            &[
                plain("owner/.gitattributes", "* athena-exclude\n"),
                plain("lacking/.gitattributes", "*.tmp athena-exclude\n"),
            ],
            "rules",
        );
        let base = git.head().unwrap().unwrap();
        (dir, git, base)
    }

    fn kinds(commits: &[PrCommit]) -> Vec<LandingKind> {
        commits.iter().map(|c| c.kind).collect()
    }

    /// The error `pr_commits` gives for `base..HEAD`; it must name `sha`.
    fn refusal(git: &Git, base: &str, sha: &str) -> String {
        let head = git.head().unwrap().unwrap();
        let error = pr_commits(git, base, &head).unwrap_err().to_string();
        assert!(error.contains(sha), "{error}");
        error
    }

    #[test]
    fn a_realistic_range_is_classified_from_content_alone() {
        let (_dir, git, base) = pr_repo();
        let job = JobId::parse(PR_JOB).unwrap();
        let job_dir = job.dir();
        let rid = |text: &str| athena_data::RecordId::parse(text).unwrap();
        let mut shas = vec![
            fixtures::commit(
                &git,
                &[plain(&format!("{job_dir}/reading-1.json"), "{}\n")],
                "Reading",
            ),
            fixtures::commit(
                &git,
                &[plain(&format!("{job_dir}/job.json"), "{}\n")],
                "Dispatch",
            ),
            fixtures::commit(
                &git,
                &[plain(
                    "records/introspections/2026-10/20261024-120000-abcd.json",
                    "{}\n",
                )],
                "Introspection",
            ),
            fixtures::commit(&git, &[plain("owner/notes.md", "mine\n")], "Owner path"),
        ];
        let intervention = rid("20261024-121000-abcd");
        shas.push(fixtures::commit(
            &git,
            &[
                plain("a.txt", "by hand\n"),
                plain(
                    &format!(
                        "records/interventions/{}/{intervention}.json",
                        intervention.month()
                    ),
                    "{}\n",
                ),
            ],
            "Intervention",
        ));
        let mut landing = fixtures::landed(&job);
        landing.push(plain("a.txt", "landed by a job\n"));
        shas.push(fixtures::commit(&git, &landing, "Landing"));
        let head = git.head().unwrap().unwrap();

        // The landing's records really parse, so the classification below is not an accident.
        let files = athena_gate::jobs::JobFiles::load(&git, &head, &job).unwrap();
        assert!(
            files.candidate.is_some() && files.verification.is_some() && files.outcome.is_some()
        );

        let commits = pr_commits(&git, &base, &head).unwrap();
        assert_eq!(
            commits.iter().map(|c| c.sha.clone()).collect::<Vec<_>>(),
            shas
        );
        assert_eq!(
            kinds(&commits),
            [
                LandingKind::RecordsOnly,
                LandingKind::RecordsOnly,
                LandingKind::RecordsOnly,
                LandingKind::RecordsOnly,
                LandingKind::DeclaredIntervention,
                LandingKind::JobLanding,
            ]
        );
        for c in &commits[..5] {
            assert_eq!((&c.job, &c.verification), (&None, &None), "{}", c.sha);
        }
        let last = &commits[5];
        assert_eq!(last.job.as_ref(), Some(&job));
        assert_eq!(last.verification.as_ref(), Some(&rid(PR_JOB)));
        assert_eq!(last.tree, git.tree_of(&last.sha).unwrap());
    }

    #[test]
    fn a_blocked_outcome_is_records_only_and_the_later_landed_outcome_is_the_landing() {
        let (_dir, git, base) = pr_repo();
        let job = JobId::parse(PR_JOB).unwrap();
        let blocked = fixtures::commit(
            &git,
            &[
                fixtures::candidate(&job),
                fixtures::verification(&job),
                fixtures::outcome(&job, OutcomeState::Blocked, false),
            ],
            "Blocked",
        );
        let landed = fixtures::commit(
            &git,
            &[
                fixtures::outcome(&job, OutcomeState::Landed, true),
                plain("a.txt", "landed on retry\n"),
            ],
            "Retry",
        );
        let commits = pr_commits(&git, &base, &landed).unwrap();
        assert_eq!(
            kinds(&commits),
            [LandingKind::RecordsOnly, LandingKind::JobLanding]
        );
        assert_eq!(commits[0].sha, blocked);
        assert_eq!((&commits[0].job, &commits[0].verification), (&None, &None));
        assert_eq!(commits[1].job.as_ref(), Some(&job));
        assert!(commits[1].verification.is_some());
    }

    #[test]
    fn governed_change_that_is_neither_an_intervention_nor_closing_records_is_refused() {
        let (_dir, git, base) = pr_repo();
        let bad = fixtures::commit(&git, &[plain("a.txt", "hand edit\n")], "Hand edit");
        let error = refusal(&git, &base, &bad);
        assert!(error.contains("changes governed content"), "{error}");
    }

    #[test]
    fn a_landing_without_a_verification_is_refused() {
        let (_dir, git, base) = pr_repo();
        let job = JobId::parse(PR_JOB).unwrap();
        let bad = fixtures::commit(
            &git,
            &[
                fixtures::candidate(&job),
                fixtures::outcome(&job, OutcomeState::Landed, false),
                plain("a.txt", "landed, unverified\n"),
            ],
            "Landing",
        );
        let error = refusal(&git, &base, &bad);
        assert!(error.contains("without its verification"), "{error}");
    }

    #[test]
    fn a_landing_whose_outcome_is_blocked_is_refused_not_counted() {
        let (_dir, git, base) = pr_repo();
        let job = JobId::parse(PR_JOB).unwrap();
        let bad = fixtures::commit(
            &git,
            &[
                fixtures::candidate(&job),
                fixtures::verification(&job),
                fixtures::outcome(&job, OutcomeState::Blocked, false),
                plain("a.txt", "work that never landed\n"),
            ],
            "Blocked with work",
        );
        let error = refusal(&git, &base, &bad);
        assert!(error.contains("changes governed content"), "{error}");
    }

    #[test]
    fn an_owner_path_without_the_exclusion_is_refused() {
        let (_dir, git, base) = pr_repo();
        fixtures::commit(&git, &[plain("owner/notes.md", "excluded\n")], "Excluded");
        let bad = fixtures::commit(
            &git,
            &[plain("lacking/notes.md", "not excluded\n")],
            "Not excluded",
        );
        refusal(&git, &base, &bad);
    }

    #[test]
    fn an_empty_range_is_an_error() {
        let (_dir, git, base) = pr_repo();
        let error = pr_commits(&git, &base, &base).unwrap_err().to_string();
        assert!(error.contains("nothing to record"), "{error}");
    }
}
