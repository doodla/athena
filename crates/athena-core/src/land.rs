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
//! governed change after the rebuild still makes the job stale. The rebuild also keeps the commit the remote
//! already holds for the branch as an ancestor of the new tip (`resync_tip_keeping`), so a later push of the
//! branch is a fast-forward and needs no merge by hand.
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

use crate::gh::verification_id;
use crate::store::Records;
use crate::verify::Verified;
use crate::{Athena, Ui};
use anyhow::{Context, Result, bail};
use athena_data::history::LandingKind;
use athena_data::records::AnyRecord;
use athena_data::{JobId, RecordId};
use athena_gate::invariant::classify_pre_merge;
use athena_git::Git;
use athena_git::attrs::{classification_changes, fingerprint};
use std::collections::BTreeSet;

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
///
/// This is the replay alone. A branch that was pushed also needs its pushed head kept as history, which
/// [`resync_tip_keeping`] does; [`Athena::resync_onto_merge`] uses that one.
pub fn resync_tip(
    git: &Git,
    head: &str,
    landed: &str,
    merged: &str,
    sign: bool,
) -> Result<Option<String>> {
    resync_tip_keeping(git, head, landed, merged, sign, None)
}

/// [`resync_tip`] that also keeps `pushed`, the commit the remote already holds for the branch, in the
/// history of the rebuilt tip.
///
/// The replay makes new commits, so the commits the branch had pushed are no longer behind the rebuilt tip.
/// A plain push of the branch is then not a fast-forward of what the remote holds, and the push has to be
/// merged by hand. Here the rebuilt tip gets one content-free commit ([`Git::keep_ancestor`]) whose second
/// parent is `pushed`, so both `merged` and `pushed` are ancestors of the tip and its tree is the replayed
/// tree. Nothing is kept when `pushed` is `None`, when it is not on `head` (a foreign commit is not imported),
/// or when it is already behind the rebuilt tip (for example it is part of `merged`): the tip is the replay.
pub fn resync_tip_keeping(
    git: &Git,
    head: &str,
    landed: &str,
    merged: &str,
    sign: bool,
    pushed: Option<&str>,
) -> Result<Option<String>> {
    if git.is_ancestor(merged, head)? || !branch_holds(git, landed, head)? {
        return Ok(None);
    }
    let rebuilt = git.replay(merged, landed, head, sign)?;
    match pushed {
        Some(pushed) if git.is_ancestor(pushed, head)? => {
            Ok(Some(git.keep_ancestor(&rebuilt, pushed, sign)?))
        }
        _ => Ok(Some(rebuilt)),
    }
}

/// Whether `landed` is part of the branch's own history at `head`: an ancestor of it, and not only reachable
/// through history a resync kept (see [`resync_tip_keeping`]). The kept stack holds the commits the job had
/// when it was pushed; they are not the branch's own commits any more, since the rebuild replaced them, and a
/// replay measured from one of them would walk down into the base branch's history. A `landed` that is only
/// behind a kept head is treated as absent, as it was before the history was kept.
fn branch_holds(git: &Git, landed: &str, head: &str) -> Result<bool> {
    if !git.is_ancestor(landed, head)? {
        return Ok(false);
    }
    let mut behind_a_keep = false;
    for kept in git.kept_heads(landed, head)? {
        behind_a_keep |= git.is_ancestor(landed, &kept)?;
    }
    if !behind_a_keep {
        return Ok(true);
    }
    let chain = git.run(["rev-list", "--first-parent", head])?;
    Ok(chain.lines().any(|commit| commit == landed))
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
///
/// The range is [`pr_range`]: the history a landing resync kept (see [`resync_tip_keeping`]) is not part of
/// the pull request, so the earlier jobs it holds are not named again.
pub fn pr_commits(git: &Git, remote_base: &str, head: &str) -> Result<Vec<PrCommit>> {
    let listing = pr_range(git, remote_base, head)?;
    let mut commits = Vec::new();
    for sha in &listing {
        commits.push(classify_commit(git, remote_base, head, sha)?);
    }
    if commits.is_empty() {
        bail!(
            "the PR head {head} adds no commit to the remote base {remote_base}; nothing to record"
        );
    }
    Ok(commits)
}

/// The commits of the pull request `remote_base..head`, oldest first, as `rev-list` lists them, less the
/// history a landing resync kept. A resync (see [`resync_tip_keeping`]) ends the rebuilt branch in a commit
/// that changes no file and has the branch's pushed head as its second parent (`Git::kept_heads` finds each
/// one). That old stack was classified when its own pull request was; it is not part of the next one, so
/// each kept head is excluded. A range with no such commit is listed exactly as `remote_base..head`.
/// [`pr_commits`] and `check_pr_head` both use this, so they judge the same commits.
pub(crate) fn pr_range(git: &Git, remote_base: &str, head: &str) -> Result<Vec<String>> {
    let mut args = vec![
        "rev-list".to_string(),
        "--reverse".to_string(),
        format!("{remote_base}..{head}"),
    ];
    args.extend(
        git.kept_heads(remote_base, head)?
            .into_iter()
            .map(|kept| format!("^{kept}")),
    );
    let listing = git.run(&args)?;
    Ok(listing
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::to_string)
        .collect())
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
    /// Moves the current branch onto the commit the host made for a merged pull request (see
    /// [`resync_tip_keeping`]). The commit the remote already holds for the branch (its upstream, else
    /// `origin/<branch>`, as this clone last saw it) stays in the branch's history, so a plain push of the
    /// branch is still a fast-forward and needs no merge by hand. Local edits in the checkout are kept; if one
    /// is in the way of the move, the branch stays as it was and the error says so.
    pub fn resync_onto_merge(&self, landed: &str, merged: &str, ui: &dyn Ui) -> Result<()> {
        let _lock = self.state.lock_repository()?;
        let head = self.head()?;
        let sign = self.git.signs_commits()?;
        let rebuild = || -> Result<Option<String>> {
            let pushed = match self.git.current_branch()? {
                Some(branch) => self.git.published_tip(&branch)?,
                None => None,
            };
            resync_tip_keeping(&self.git, &head, landed, merged, sign, pushed.as_deref())
        };
        let Some(tip) = rebuild().with_context(|| {
            format!(
                "could not rebuild the branch on the merged commit {merged}; the branch is unchanged \
                 (it still holds {head})"
            )
        })?
        else {
            return Ok(());
        };
        match self.git.reset_keep(&tip)? {
            Ok(()) => {
                let kept = match self.git.kept_parents(&tip)? {
                    Some((_, pushed)) => format!(
                        "; it keeps the pushed commit {} as history",
                        &pushed[..pushed.len().min(12)]
                    ),
                    None => String::new(),
                };
                ui.line(&format!(
                    "the branch was rebuilt on the merged commit {}; it held {} before{kept}",
                    &merged[..merged.len().min(12)],
                    &head[..head.len().min(12)]
                ));
                Ok(())
            }
            Err(stderr) => bail!(
                "could not move the branch onto the merged commit: {}. The branch is unchanged; move \
                 the local edits aside and run the command again",
                stderr.trim()
            ),
        }
    }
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

    /// A branch that landed job A, then job B, then B's records (pushed there), then a hand edit; and a base
    /// branch that moved on by itself.
    struct Pushed {
        _dir: tempfile::TempDir,
        git: Git,
        start: String,
        moved: String,
        landed: String,
        job_b: String,
        pushed: String,
        head: String,
    }

    fn pushed_branch() -> Pushed {
        let (dir, git) = repo();
        let root = dir.path();
        std::fs::write(root.join("a.txt"), "1\n2\n3\n").unwrap();
        git.run(["commit", "-q", "-am", "lines"]).unwrap();
        let start = git.head().unwrap().unwrap();
        let landed = commit_message(
            &git,
            root,
            "a.txt",
            "A\n2\n3\n",
            "Job A\n\nAthena-Job: ja\n",
        );
        let job_b = commit_message(
            &git,
            root,
            "a.txt",
            "B\n2\n3\n",
            "Job B\n\nAthena-Job: jb\n",
        );
        let pushed = commit_message(
            &git,
            root,
            "records/b.json",
            "{}\n",
            "Records\n\nAthena-Job: jb\n",
        );
        let head = commit_message(&git, root, "notes.txt", "hand\n", "Hand edit\n");
        git.run(["checkout", "-q", "-b", "origin-main", &start])
            .unwrap();
        let moved = commit_message(&git, root, "other.txt", "o\n", "Other work");
        git.run(["checkout", "-q", "main"]).unwrap();
        Pushed {
            _dir: dir,
            git,
            start,
            moved,
            landed,
            job_b,
            pushed,
            head,
        }
    }

    /// What the host makes when it squash-merges `commit` onto `onto`, whose base is `base`.
    fn host_squash(git: &Git, base: &str, onto: &str, commit: &str) -> String {
        let text = git.squash_text(commit).unwrap();
        let tree = git.merge_tree(base, onto, commit).unwrap().unwrap();
        git.commit_tree(
            &tree,
            &[onto],
            &format!("{}\n\n{}", text.title, text.body),
            false,
        )
        .unwrap()
    }

    fn first_parent_subjects(git: &Git, range: &str) -> Vec<String> {
        git.run(["log", "--first-parent", "--format=%s", range])
            .unwrap()
            .lines()
            .map(str::to_string)
            .collect()
    }

    #[test]
    fn a_resync_keeps_the_pushed_history_as_an_ancestor_for_each_merge_method() {
        let b = pushed_branch();
        let git = &b.git;
        // The two ways the host merges: a squash commit, and the landed commit replayed (a rebase merge).
        let squash = host_squash(git, &b.start, &b.moved, &b.landed);
        let rebased = git.replay(&b.moved, &b.start, &b.landed, false).unwrap();
        assert_ne!(rebased, b.landed);
        for (method, merged) in [("squash", squash), ("rebase", rebased)] {
            // The replay alone (the old behavior) loses the pushed commit: a push of it is not a fast-forward.
            let replayed = resync_tip(git, &b.head, &b.landed, &merged, false)
                .unwrap()
                .unwrap();
            assert!(git.is_ancestor(&merged, &replayed).unwrap(), "{method}");
            assert!(!git.is_ancestor(&b.pushed, &replayed).unwrap(), "{method}");

            let tip = resync_tip_keeping(git, &b.head, &b.landed, &merged, false, Some(&b.pushed))
                .unwrap()
                .unwrap();
            assert!(git.is_ancestor(&b.pushed, &tip).unwrap(), "{method}");
            assert!(git.is_ancestor(&merged, &tip).unwrap(), "{method}");
            assert_eq!(
                git.tree_of(&tip).unwrap(),
                git.tree_of(&replayed).unwrap(),
                "{method}"
            );
            assert_eq!(
                git.kept_parents(&tip).unwrap(),
                Some((replayed.clone(), b.pushed.clone())),
                "{method}"
            );
            // Everything after the merged commit is still replayed in order, with the keep commit on top.
            let subjects = first_parent_subjects(git, &format!("{merged}..{tip}"));
            assert!(
                subjects[0].starts_with(athena_git::KEEP_SUBJECT),
                "{subjects:?}"
            );
            assert_eq!(subjects[1..], ["Hand edit", "Records", "Job B"], "{method}");
            // A second run changes nothing.
            assert_eq!(
                resync_tip_keeping(git, &tip, &b.landed, &merged, false, Some(&b.pushed)).unwrap(),
                None,
                "{method}"
            );
        }
    }

    #[test]
    fn a_branch_with_nothing_pushed_is_rebuilt_without_a_keep_commit() {
        let b = pushed_branch();
        let git = &b.git;
        let merged = host_squash(git, &b.start, &b.moved, &b.landed);
        let replayed = resync_tip(git, &b.head, &b.landed, &merged, false)
            .unwrap()
            .unwrap();
        // Nothing pushed.
        let keep = |pushed: Option<&str>| {
            resync_tip_keeping(git, &b.head, &b.landed, &merged, false, pushed)
                .unwrap()
                .unwrap()
        };
        assert_eq!(keep(None), replayed);
        // The pushed commit is already part of the merged commit's history (a local main that tracks origin).
        assert_eq!(keep(Some(&b.moved)), replayed);
        assert_eq!(keep(Some(&b.start)), replayed);
        // The pushed commit is not on the branch: a foreign commit is not imported.
        git.run(["checkout", "-q", "-b", "foreign", &b.moved])
            .unwrap();
        let foreign = commit_message(git, git.dir(), "f.txt", "f\n", "Foreign");
        git.run(["checkout", "-q", "main"]).unwrap();
        assert_eq!(keep(Some(&foreign)), replayed);
        assert_eq!(git.kept_parents(&replayed).unwrap(), None);
    }

    #[test]
    fn two_landings_with_open_pull_requests_keep_the_pushed_tip() {
        let b = pushed_branch();
        let git = &b.git;
        // Job A merges first, with job B's pull request still open.
        let merged_a = host_squash(git, &b.start, &b.moved, &b.landed);
        let tip_a = resync_tip_keeping(git, &b.head, &b.landed, &merged_a, false, Some(&b.pushed))
            .unwrap()
            .unwrap();
        assert!(git.is_ancestor(&b.pushed, &tip_a).unwrap());
        // Job B's pull request still holds the commit it had before the rebuild. That commit is behind the
        // kept history only, not on the branch's own line, so it is treated as absent: nothing moves, as it
        // did before the history was kept, and no error is raised.
        let merged_b = host_squash(git, &b.landed, &merged_a, &b.job_b);
        assert_eq!(
            resync_tip_keeping(git, &tip_a, &b.job_b, &merged_b, false, Some(&b.pushed)).unwrap(),
            None
        );
        // Landed again from the rebuilt branch, job B's commit is on the branch's own line: it merges on top
        // of A's squash, and the pushed tip is kept again.
        let rebuilt_b = git
            .run([
                "log",
                "--first-parent",
                "--format=%H %s",
                &format!("{merged_a}..{tip_a}"),
            ])
            .unwrap()
            .lines()
            .find_map(|l| l.strip_suffix(" Job B").map(str::to_string))
            .unwrap();
        let merged_b = host_squash(
            git,
            &git.parents(&rebuilt_b).unwrap()[0],
            &merged_a,
            &rebuilt_b,
        );
        let tip_b = resync_tip_keeping(git, &tip_a, &rebuilt_b, &merged_b, false, Some(&b.pushed))
            .unwrap()
            .unwrap();
        for ancestor in [&b.pushed, &merged_a, &merged_b] {
            assert!(git.is_ancestor(ancestor, &tip_b).unwrap(), "{ancestor}");
        }
        assert_eq!(
            git.show_file(&tip_b, "a.txt").unwrap().unwrap(),
            b"B\n2\n3\n"
        );
        assert_eq!(
            git.show_file(&tip_b, "notes.txt").unwrap().unwrap(),
            b"hand\n"
        );
        assert!(
            first_parent_subjects(git, &format!("{merged_b}..{tip_b}"))[0]
                .starts_with(athena_git::KEEP_SUBJECT)
        );
    }

    #[test]
    fn the_next_pull_request_after_a_keep_names_only_its_own_job() {
        let (_dir, git, base) = pr_repo();
        let job_a = JobId::parse(PR_JOB).unwrap();
        let job_c = JobId::parse("20261024-130000-abcd").unwrap();
        let rid = |text: &str| athena_data::RecordId::parse(text).unwrap();
        let intervention = |id: &str, file: &str| {
            let id = rid(id);
            vec![
                plain(file, "by hand\n"),
                plain(
                    &format!("records/interventions/{}/{id}.json", id.month()),
                    "{}\n",
                ),
            ]
        };
        // The branch as it was pushed, a day older than the rebuilt commits made below: an intervention,
        // job A's landing, an intervention after it, and a records-only commit.
        let old = git
            .clone()
            .with_env("GIT_COMMITTER_DATE", "1999-12-31T00:00:00Z")
            .with_env("GIT_AUTHOR_DATE", "1999-12-31T00:00:00Z");
        let i1 = fixtures::commit(
            &old,
            &intervention("20261024-121000-abcd", "a.txt"),
            "Intervention one",
        );
        let mut landing = fixtures::landed(&job_a);
        landing.push(plain("a.txt", "landed by A\n"));
        let la = fixtures::commit(&old, &landing, "Landing A");
        let i2 = fixtures::commit(
            &old,
            &intervention("20261024-122000-abcd", "b.txt"),
            "Intervention two",
        );
        let pushed = fixtures::commit(
            &old,
            &[plain(
                "records/introspections/2026-10/20261024-123000-abcd.json",
                "{}\n",
            )],
            "Records",
        );
        // The host squashes job A's pull request onto a base that moved on.
        git.run(["checkout", "-q", "-b", "moved", &base]).unwrap();
        let moved = fixtures::commit(&git, &[plain("other.txt", "o\n")], "Other work");
        git.run(["checkout", "-q", "main"]).unwrap();
        let merged = {
            let tree = git.merge_tree(&base, &moved, &la).unwrap().unwrap();
            git.commit_tree(&tree, &[&moved], "Landing A (#1)\n", false)
                .unwrap()
        };
        let replayed = resync_tip(&git, &pushed, &la, &merged, false)
            .unwrap()
            .unwrap();
        let tip = resync_tip_keeping(&git, &pushed, &la, &merged, false, Some(&pushed))
            .unwrap()
            .unwrap();
        assert_ne!(tip, replayed);
        git.run(["reset", "-q", "--hard", &tip]).unwrap();
        // Job C lands on the rebuilt branch.
        let mut landing_c = fixtures::landed(&job_c);
        landing_c.push(plain("c.txt", "landed by C\n"));
        let lc = fixtures::commit(&git, &landing_c, "Landing C");

        // Without the exclusion the pull request would list job A's whole old stack again.
        let all = git.run(["rev-list", &format!("{merged}..{lc}")]).unwrap();
        assert!(all.lines().any(|l| l == la) && all.lines().any(|l| l == i1));
        let commits = pr_commits(&git, &merged, &lc).unwrap();
        let listed: Vec<&str> = commits.iter().map(|c| c.sha.as_str()).collect();
        for old_commit in [&i1, &la, &i2, &pushed] {
            assert!(!listed.contains(&old_commit.as_str()), "{old_commit}");
        }
        assert_eq!(listed.len(), 4, "{listed:?}");
        assert_eq!(listed[2], tip);
        assert_eq!(listed[3], lc);
        assert_eq!(
            kinds(&commits),
            [
                LandingKind::DeclaredIntervention,
                LandingKind::RecordsOnly,
                LandingKind::RecordsOnly,
                LandingKind::JobLanding,
            ]
        );
        let named: Vec<&JobId> = commits.iter().filter_map(|c| c.job.as_ref()).collect();
        assert_eq!(named, [&job_c]);

        // The gate judges the old stack and the keep commit one by one, and accepts each.
        for sha in [&i1, &la, &i2, &pushed, &tip] {
            let covered = classify_pre_merge(&git, sha).unwrap();
            assert!(covered.is_ok(), "{sha}: {:?}", covered.err());
        }
        // The keep commit changes no governed content.
        assert_eq!(first_governed_change(&git, &replayed, &tip).unwrap(), None);

        // A merge that is not a keep commit hides nothing: another subject, or another tree.
        let hand = git
            .commit_tree(
                &git.tree_of(&replayed).unwrap(),
                &[&replayed, &pushed],
                "Merge upstream",
                false,
            )
            .unwrap();
        let other_tree = git
            .commit_tree(
                &git.tree_of(&moved).unwrap(),
                &[&replayed, &pushed],
                &format!("{}abc", athena_git::KEEP_SUBJECT),
                false,
            )
            .unwrap();
        for commit in [&hand, &other_tree] {
            let range = pr_range(&git, &merged, commit).unwrap();
            assert!(range.contains(&la), "{commit}");
        }
        assert!(!pr_range(&git, &merged, &lc).unwrap().contains(&la));
    }
}
