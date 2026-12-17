//! The landing row: the work branch, the landed commit, the pull request flow of `land_pr`, and
//! `Athena::land_pr` with what follows a merge.

use super::early::{replace_early, wait_for_checks};
use super::remote::own_origin_repository;
use super::{
    Checks, GhClient, GitLandingRecords, GitRemote, HostErrorLog, LandingFacts, LandingRecords,
    NewPr, PAGES_WAIT_DELAY, PAGES_WAIT_LOOKS, PagesHost, PrDraft, PrHost, PrState, Remote, Runner,
    cutover_job_for, watch_pages,
};
use crate::pr::{
    Ancestry, Content, GitContent, Host, LinkState, PrLink, PushRequest, check_push, clear_early,
    load_early, load_link, load_link_any, load_link_or_adopt_early, observe_merge, record_bases,
    store_link,
};
use crate::state::StateDir;
use crate::{Athena, Ui};
use anyhow::{Context, Result, bail};
use athena_data::JobId;
use athena_data::records::{Verdict, WorkPhase};
use athena_git::{CommitText, Git};
use serde::Serialize;
use std::time::Duration;

/// The branch Athena pushes for a job: the only one the push guard allows.
pub fn work_branch(job: &JobId) -> String {
    format!("athena/{}", job.as_str())
}

/// The commit pushed as the work branch: the job's locally landed commit. It is found from the job's landing
/// record: the newest commit reachable from `head` that carries the job's `Athena-Job` trailer and the
/// verified content's `Athena-Verified-Content` trailer. It holds the verified change, the trailers and the
/// records. A job that is not landed locally has no such commit, and that is an error: nothing is pushed.
pub fn landed_commit(git: &Git, head: &str, job: &JobId, fingerprint: &str) -> Result<String> {
    let candidates = git.log_grep(head, &format!("^Athena-Verified-Content: {fingerprint}$"))?;
    for commit in candidates {
        let trailers = git.trailers(&git.message(&commit)?)?;
        let for_job = trailers
            .iter()
            .any(|(k, v)| k == "Athena-Job" && v == job.as_str());
        let verified = trailers
            .iter()
            .any(|(k, v)| k == "Athena-Verified-Content" && v == fingerprint);
        if for_job && verified {
            return Ok(commit);
        }
    }
    bail!(
        "job {job} is not landed on this branch, so there is no landed commit to push; run `athena go {job}` first"
    )
}

/// [`landed_commit`] for a job landed after C0 (D111), whose commits carry no trailers. The commit is found
/// from the job's records: the one that introduced `outcome-landed.json` (a retried landing), else
/// `outcome.json`, and only when it is reachable from `head` and its `verification.json` holds the
/// verified fingerprint.
pub fn landed_commit_from_records(
    git: &Git,
    head: &str,
    job: &JobId,
    fingerprint: &str,
) -> Result<String> {
    for name in ["outcome-landed.json", "outcome.json"] {
        let path = format!("{}/{name}", job.dir());
        let out = git.run(["log", "--format=%H", "--diff-filter=A", head, "--", &path])?;
        let Some(commit) = out.lines().last() else {
            continue;
        };
        let verification = git.show_file(commit, &format!("{}/verification.json", job.dir()))?;
        if verification.is_some_and(|b| String::from_utf8_lossy(&b).contains(fingerprint)) {
            return Ok(commit.to_string());
        }
    }
    bail!(
        "job {job} is not landed on this branch, so there is no landed commit to push; run `athena go {job}` first"
    )
}

/// The landed commit of `job`: by trailers before C0, by the job's records after it.
pub fn landed_commit_for(git: &Git, head: &str, job: &JobId, fingerprint: &str) -> Result<String> {
    if cutover_job_for(git, head).is_some() {
        landed_commit_from_records(git, head, job, fingerprint)
    } else {
        landed_commit(git, head, job, fingerprint)
    }
}

/// The squash text of `commit`: strict before C0, relaxed after it (no trailers are written).
pub fn squash_text_for(git: &Git, head: &str, commit: &str) -> Result<CommitText> {
    Ok(if cutover_job_for(git, head).is_some() {
        git.squash_text_relaxed(commit)?
    } else {
        git.squash_text(commit)?
    })
}

/// How long to wait for the checks.
pub struct Poll<'a> {
    /// How many times to ask, at least once.
    pub attempts: u32,
    pub delay: Duration,
    pub sleep: &'a dyn Fn(Duration),
}

impl std::fmt::Debug for Poll<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Poll")
            .field("attempts", &self.attempts)
            .field("delay", &self.delay)
            .finish_non_exhaustive()
    }
}

/// Everything `land_pr` needs for one job.
pub struct LandPr<'a> {
    pub state: &'a StateDir,
    pub job: &'a JobId,
    /// The branch the caller asks to push; the guard allows only [`work_branch`].
    pub branch: &'a str,
    /// The commit to push as the pull request's head: the job's locally landed commit (see [`landed_commit`]).
    pub commit: &'a str,
    pub verified_fingerprint: &'a str,
    /// The pull request's text. Its base is the host's default branch, read when the request is opened.
    pub pr: PrDraft<'a>,
    /// The message a squash merge carries: the job's title, and its trailers in the last paragraph.
    pub squash: &'a CommitText,
    pub host_name: &'a str,
    pub repository: &'a str,
    /// The `[landing] merge_via_rest` setting.
    pub merge_via_rest: bool,
    pub poll: Poll<'a>,
    pub ancestry: &'a dyn Ancestry,
    pub remote: &'a dyn Remote,
    pub host: &'a dyn PrHost,
    pub content: &'a dyn Content,
    /// Where the landing-intent and landing records are written (§5.2, §5.3 of
    /// `docs/design/records-history.md`). `Athena::land_pr` always passes one, built by
    /// [`GitLandingRecords::for_remote`]; `None` skips the records and is for tests of the rest of the flow.
    pub records: Option<&'a dyn LandingRecords>,
}

impl std::fmt::Debug for LandPr<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LandPr")
            .field("job", &self.job)
            .field("branch", &self.branch)
            .field("repository", &self.repository)
            .field("merge_via_rest", &self.merge_via_rest)
            .finish_non_exhaustive()
    }
}

/// What `land_pr` found or did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PrReport {
    pub link: PrLink,
    /// The checks, when the pull request was still open and they were read.
    pub checks: Option<Checks>,
    /// Whether this run asked the host to merge.
    pub merge_requested: bool,
    /// How many times the failed jobs were re-run: 0 or 1.
    pub reruns: u32,
    /// The first failing test's name, read from the failed job's log, when the checks were red.
    pub failing_test: Option<String>,
    /// Things the caller must be told that are not failures: a merge whose landing record was not written,
    /// naming the landing-intent record that reconciliation will use (§8.1).
    pub warnings: Vec<String>,
}

/// Runs the flow. With no stored link: guard and push the branch, open the pull request, store the link.
/// Then, while the pull request is open: look for a merge, else read the checks, and merge over REST only if
/// the setting is on and the checks are green. Checks are green only when no check run on the head is still
/// queued or in progress. A merge the host refuses with "Repository rule violations" while the checks are
/// pending again keeps reading the checks for what is left of the poll's look budget, and when a read is green
/// it asks for the merge again in this same call, so a poll that turns green merges in the same locked step. Only
/// a poll that ends with the checks still pending (or red) is a wait: the report has `checks` pending,
/// `merge_requested` set and a warning, and it is not an error. The same refusal with the checks settled stays
/// an error. The client logs each such refusal with the pending mark on the merge call's own entry, so the
/// watcher does not read it as a refused merge method.
///
/// `before_merge` runs once, while the pull request is open and its head is the job's commit, before the
/// checks are waited for and before the host is asked to merge. An error from it stops the landing there, with
/// nothing merged; the strings it returns are added to the report's warnings. `Athena::land_pr` passes the
/// check that the credential can write the work branches the rebuild will push.
pub fn land_pr_checked(
    job: &LandPr,
    before_merge: &dyn Fn() -> Result<Vec<String>>,
) -> Result<PrReport> {
    // The commit an early push left on the branch at verification start, if any.
    let early = load_early(job.state, job.job)?;
    let mut warnings = Vec::new();
    let mut link = match load_link_or_adopt_early(job.state, job.job)? {
        Some(link) => link,
        None => {
            let (link, note) = publish(job, early.as_deref())?;
            warnings.extend(note);
            link
        }
    };
    let mut checks = None;
    let mut merge_requested = false;
    let mut reruns = 0;
    let mut failing_test = None;
    observe_merge(job.host, job.content, &mut link, job.verified_fingerprint)?;
    if matches!(link.state, LinkState::Open | LinkState::Landed) {
        // Record, now that the landing commit is known, the earlier jobs this one is built on. The
        // reconciliation after the merge reads them from the link.
        let (bases, notes) = record_bases(job.state, job.ancestry, job.job, job.commit);
        warnings.extend(notes);
        link.base_jobs.extend(bases);
        link.base_jobs.sort();
        link.base_jobs.dedup();
    }
    if link.state == LinkState::Open {
        // The pull request's head is whatever its branch holds now, not the job's commit: a fix may have
        // been pushed since. Everything below judges and guards that head, and nothing replaces it.
        let Some(head) = job.remote.remote_head(job.branch)? else {
            bail!(
                "the pull request's branch {} is not on the remote, so its head cannot be judged",
                job.branch
            );
        };
        // The branch still holds the job's own early push: the landing commit replaces it, pinned to that
        // head, and the pull request opened early is kept. Any other head is judged below as before.
        let head = match early.as_deref() {
            Some(early_head) if head == early_head && head != job.commit => {
                warnings.push(replace_early(job, early_head)?);
                job.commit.to_string()
            }
            _ => head,
        };
        if early.is_some() && head == job.commit {
            clear_early(job.state, job.job)?;
        }
        link.head = head.clone();
        store_link(job.state, job.job, &link)?;
        if head != job.commit {
            let seen = job.host.checks(&head);
            let extras = job
                .remote
                .commits_after(job.commit, &head)
                .unwrap_or_default();
            let text = refusal_text(link.pr_number, job.commit, &head, &seen, &extras);
            bail!("{text}");
        }
    }
    if link.state == LinkState::Open {
        // Permission is read here, so a refusal stops the landing before anything is asked of the host: a
        // push refused after the merge would leave the merged pull request and the local branch apart.
        warnings.extend(before_merge()?);
        let waited = wait_for_checks(job, &link.head)?;
        let seen = waited.checks;
        reruns = waited.reruns;
        failing_test = waited.failing_test;
        warnings.extend(waited.notes);
        checks = Some(seen);
        // The merge gate: the setting is on and every check is green. Nothing else reaches the host's
        // merge endpoint.
        if job.merge_via_rest && seen == Checks::Green {
            // The landing-intent record is on the records branch of the remote before the host is asked to
            // merge (§5.2). An error here, such as a commit nothing verified, stops the landing before
            // anything is merged.
            let intent = match job.records {
                Some(records) => {
                    let base = records.base_tip(&job.host.default_branch()?)?;
                    let id = records.intent(link.pr_number, &link.head, &base)?;
                    Some((records, base, id))
                }
                None => None,
            };
            // The part of the poll's look budget the wait has not used. A merge refused while a check is
            // unfinished spends it reading the checks again, so the whole landing stays within one poll.
            let mut spare = job.poll.attempts.max(1).saturating_sub(waited.looks);
            let method = loop {
                match job.host.merge(link.pr_number, &link.head, job.squash) {
                    Ok(method) => {
                        merge_requested = true;
                        break Some(method);
                    }
                    // The host refused the merge by its repository rules. While a check is still running
                    // that is a wait, not a failure: the merge is possible once every check has finished.
                    // Any other refusal, or one with the checks settled, is returned as it came.
                    Err(refusal) if is_rule_violation(&refusal) => {
                        let mut read = job.host.check_report(&link.head)?;
                        if read.checks != Checks::Pending {
                            return Err(refusal);
                        }
                        spare = spare.saturating_sub(1);
                        // Keep reading while the budget lasts: a check that finishes inside the poll lets
                        // the merge go through in this same call, in the locked step, instead of leaving it
                        // to a later call. Only a green read asks the host to merge again.
                        while spare > 0 && read.checks == Checks::Pending {
                            (job.poll.sleep)(job.poll.delay);
                            read = job.host.check_report(&link.head)?;
                            spare -= 1;
                        }
                        if read.checks == Checks::Green {
                            warnings.extend(read.notes);
                            continue;
                        }
                        let record = intent
                            .as_ref()
                            .map(|(_, _, id)| {
                                format!("; landing-intent record {id} is on the records branch")
                            })
                            .unwrap_or_default();
                        warnings.push(format!(
                            "the host refused the merge by its repository rules while checks were not finished \
                             ({refusal:#}); waiting to merge{record}"
                        ));
                        checks = Some(Checks::Pending);
                        merge_requested = true;
                        break None;
                    }
                    Err(other) => return Err(other),
                }
            };
            if let Some(method) = method {
                observe_merge(job.host, job.content, &mut link, job.verified_fingerprint)?;
                if let Some((records, expected_base, intent)) = intent {
                    match (&link.state, &link.merged_commit) {
                    (LinkState::Landed, Some(host_commit)) => {
                        let facts = LandingFacts {
                            intent: intent.clone(),
                            expected_base,
                            pr_number: link.pr_number,
                            head: link.head.clone(),
                            host_commit: host_commit.clone(),
                            merge_method: method,
                        };
                        // The merge is done and stays done: a landing record that cannot be written is a
                        // warning, and reconciliation (§8.1) writes it from the intent.
                        match records.landing(&facts) {
                            Err(problem) => warnings.push(format!(
                                "the pull request was merged but its landing record could not be written \
                                 ({problem:#}); landing-intent record {intent} is on the records branch for reconciliation"
                            )),
                            // The cutover runs after the landing record, and a failure of it is a warning
                            // too: the merge and the record stay done, and the reconcile step of the next
                            // `athena land` or `athena status` finishes the import.
                            Ok(_) => match records.cutover(&facts.host_commit) {
                                Ok(Some(line)) => warnings.push(line),
                                Ok(None) => {}
                                Err(problem) => warnings.push(format!(
                                    "the cutover import did not finish ({problem:#}); the next `athena land` \
                                     or `athena status` tries it again"
                                )),
                            },
                        }
                    }
                    _ => warnings.push(format!(
                        "a merge was requested but not confirmed, so no landing record was written; \
                         landing-intent record {intent} is on the records branch for reconciliation"
                    )),
                }
                }
            }
        }
    }
    // The merge is done and stays done: closing the earlier pull requests it carries never fails the landing.
    if link.state == LinkState::Landed {
        warnings.extend(close_carried_prs(job, &link));
    }
    store_link(job.state, job.job, &link)?;
    Ok(PrReport {
        link,
        checks,
        merge_requested,
        reruns,
        failing_test,
        warnings,
    })
}

/// [`land_pr_checked`] with nothing checked before the merge.
pub fn land_pr(job: &LandPr) -> Result<PrReport> {
    land_pr_checked(job, &|| Ok(Vec::new()))
}

/// After `link`'s pull request merged, closes each earlier pull request it carries.
///
/// Root cause this ends: a job built on an unmerged job's branch had no recorded dependency, and nothing
/// looked at the earlier pull requests once the later one merged, so they stayed open although their
/// commits were in the default branch. The earlier jobs are the `base_jobs` of the link, followed through
/// each earlier link's own `base_jobs`, so a chain (A, then B on A, then C on B) closes every earlier pull
/// request when C lands.
///
/// An earlier pull request is closed only when the host reports it open and every commit of its head (as
/// the host reports it now, so a later push is judged too) is reachable from the merged commit, or from the
/// head the host was asked to merge. The second test covers a squash merge, whose commit has the default
/// branch as its only parent and so never has the earlier head as an ancestor, while the merge was guarded by
/// that head. A pull request that is merged or closed, or whose head holds a commit the merge does not carry,
/// is left alone. The head of a job's early candidate (never on its branch) and a stack replayed under new
/// hashes are not reachable, so those pull requests stay open.
///
/// Nothing here fails: every problem is returned as a warning line, and so is every pull request closed.
fn close_carried_prs(job: &LandPr, link: &PrLink) -> Vec<String> {
    let mut notes = Vec::new();
    let Some(merged) = link.merged_commit.as_deref() else {
        return notes;
    };
    let short = merged.chars().take(12).collect::<String>();
    let mut seen = std::collections::BTreeSet::from([job.job.as_str().to_string()]);
    let mut queue: std::collections::VecDeque<String> = link.base_jobs.iter().cloned().collect();
    while let Some(id) = queue.pop_front() {
        if !seen.insert(id.clone()) {
            continue;
        }
        let earlier = match JobId::parse(&id).map(|parsed| load_link_any(job.state, &parsed)) {
            Ok(Ok(Some(earlier))) => earlier,
            Ok(Ok(None)) => continue,
            Ok(Err(e)) => {
                notes.push(format!(
                    "the pull request link of job {id}, which job {} is built on, could not be read: {e:#}",
                    link.job
                ));
                continue;
            }
            Err(e) => {
                notes.push(format!(
                    "a base job of job {} is not a job id: {e}",
                    link.job
                ));
                continue;
            }
        };
        queue.extend(earlier.base_jobs.iter().cloned());
        if earlier.state != LinkState::Open || earlier.pr_number == link.pr_number {
            continue;
        }
        let number = earlier.pr_number;
        let status = match job.host.pr_status(number) {
            Ok(status) => status,
            Err(e) => {
                notes.push(format!(
                    "pull request #{number} (job {id}) was not closed: its state could not be read: {e:#}"
                ));
                continue;
            }
        };
        if status.state != PrState::Open {
            continue;
        }
        let mut carried = false;
        let mut unanswered = None;
        for descendant in [merged, link.head.as_str()] {
            match job.ancestry.is_ancestor(&status.head, descendant) {
                Ok(true) => {
                    carried = true;
                    break;
                }
                Ok(false) => {}
                Err(e) => unanswered = Some(e),
            }
        }
        if !carried {
            if let Some(e) = unanswered {
                notes.push(format!(
                    "pull request #{number} (job {id}) was left open: whether its head {} is carried by #{} \
                     could not be told: {e:#}",
                    status.head.chars().take(12).collect::<String>(),
                    link.pr_number
                ));
            }
            continue;
        }
        let comment = format!(
            "Closed by Athena: every commit of this pull request is carried by #{} (job {}), merged as {short}.",
            link.pr_number, link.job
        );
        match job.host.close_pr(number, &comment) {
            Ok(()) => notes.push(format!(
                "closed pull request #{number} (job {id}): every commit of it is carried by #{}, merged as {short}",
                link.pr_number
            )),
            Err(e) => notes.push(format!(
                "pull request #{number} (job {id}) is carried by #{} but could not be closed cleanly: {e:#}",
                link.pr_number
            )),
        }
    }
    notes
}

/// Whether the host refused a merge by its repository rules (GitHub: "Repository rule violations found").
/// The client uses the same test to mark such a refusal in the host-error log when checks were pending.
pub(super) fn is_rule_violation(refusal: &anyhow::Error) -> bool {
    format!("{refusal:#}").contains("Repository rule violations")
}

/// For a job whose landed commit is not on the current branch: when the job's pull request link already
/// exists, asks the host whether it merged and runs the merged-content check. Returns the report when the
/// link is no longer open (landed, or merged but not verified), and stores it. Returns `None` when there is
/// no link or the pull request is still open, so the caller keeps its "not landed" error. Nothing is pushed.
pub fn confirm_existing_merge(
    state: &StateDir,
    job: &JobId,
    host: &dyn Host,
    content: &dyn Content,
    verified_fingerprint: &str,
) -> Result<Option<PrReport>> {
    let Some(mut link) = load_link(state, job)? else {
        return Ok(None);
    };
    observe_merge(host, content, &mut link, verified_fingerprint)?;
    if link.state == LinkState::Open {
        return Ok(None);
    }
    store_link(state, job, &link)?;
    Ok(Some(PrReport {
        link,
        checks: None,
        merge_requested: false,
        reruns: 0,
        failing_test: None,
        warnings: Vec::new(),
    }))
}

/// The refusal for a pull request whose head is not the job's landing commit. It names the head, how its
/// checks stand (one look, so the old commit's result is never what is reported), each extra commit, and why
/// the head is refused. Nothing is merged or pushed.
fn refusal_text(
    number: u64,
    landed: &str,
    head: &str,
    checks: &Result<Checks>,
    extras: &[(String, String)],
) -> String {
    let short = |sha: &str| sha.chars().take(12).collect::<String>();
    let standing = match checks {
        Ok(Checks::Green) => "green".to_string(),
        Ok(Checks::Red) => "red".to_string(),
        Ok(Checks::Pending) => "pending".to_string(),
        Err(e) => format!("unreadable ({e:#})"),
    };
    let mut text = format!(
        "pull request #{number} is not merged: its current head {} is not the job's landing commit {}. \
         The checks of that head are {standing}.",
        short(head),
        short(landed)
    );
    if extras.is_empty() {
        text.push_str(&format!(
            "\nRefused head: {} (it adds no commit after the landing commit, so it is older than it or \
             unrelated to it).",
            short(head)
        ));
    } else {
        text.push_str("\nExtra commits after the landing commit:");
        for (sha, subject) in extras {
            text.push_str(&format!("\n  {} {subject}", short(sha)));
        }
    }
    text.push_str(
        "\nWhy it is refused: until the records-history build (D111) lands, a squash of a job's landing \
         plus any later commit is not a valid landing (it breaks the history check). This holds for a \
         declared intervention too. Athena did not merge it and did not replace the head with the job's \
         commit.",
    );
    text
}

fn publish(job: &LandPr, early: Option<&str>) -> Result<(PrLink, Option<String>)> {
    let allowed = work_branch(job.job);
    let commit = job.commit.to_string();
    let remote_head = job.remote.remote_head(job.branch)?;
    let mut note = None;
    let base = match (early, remote_head.as_deref()) {
        // An early push reached the branch but its pull request was not opened: replace that head.
        (Some(early_head), Some(head)) if head == early_head && head != commit => {
            let base = job.host.default_branch()?;
            note = Some(replace_early(job, early_head)?);
            base
        }
        _ => {
            check_push(
                job.ancestry,
                &PushRequest {
                    allowed_branch: &allowed,
                    branch: job.branch,
                    local_head: &commit,
                    remote_head: remote_head.as_deref(),
                },
            )?;
            let base = job.host.default_branch()?;
            job.remote.push(job.branch, &commit)?;
            base
        }
    };
    let pr_number = job.host.open_pr(&NewPr {
        title: job.pr.title,
        body: job.pr.body,
        head: job.pr.head,
        base: &base,
    })?;
    let link = PrLink {
        pr_number,
        host: job.host_name.to_string(),
        repository: job.repository.to_string(),
        head: commit,
        job: job.job.as_str().to_string(),
        state: LinkState::Open,
        merged_commit: None,
        base_jobs: Vec::new(),
    };
    store_link(job.state, job.job, &link)?;
    Ok((link, note))
}

/// The start of the message line that marks a commit kept as records only (see [`plan_rebase`]).
const RECORDS_ONLY_MARKER: &str = "Athena-Records-Only: ";

/// Whether `message` has a line that marks its commit as kept as records only.
fn has_records_only_marker(message: &str) -> bool {
    message
        .lines()
        .any(|line| line.starts_with(RECORDS_ONLY_MARKER))
}

/// The result of rebasing a job's landing commit onto the latest main (see [`plan_rebase`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rebase {
    /// Main is already part of the landing commit's history, or the landing commit is already part of
    /// main's: nothing moves.
    Current,
    /// The stack was replayed onto `onto`. `tip` is the new head of the whole stack, `landed` the new hash of
    /// the job's own landing commit, and `records_only` the old hashes of earlier commits that conflicted and
    /// were kept as records only.
    Moved {
        onto: String,
        landed: String,
        tip: String,
        records_only: Vec<String>,
    },
    /// The job is held back: its own landing commit conflicts with main (or is itself a records-only commit,
    /// so its code is not on the branch). Nothing is landed and nothing moves. `commit` is the commit at
    /// fault.
    Conflict { commit: String, text: String },
    /// The rebase could not be judged (main could not be fetched, the work branch is already published, or no
    /// landing commit was found). Nothing moves, and this is not a statement about the job.
    Unchecked(String),
}

/// The message a commit kept as records only carries: the old subject and body without the `Athena-*`
/// trailers (so the pre-C0 lookup by `Athena-Job` cannot select it), a line saying the code was held back, and
/// `Athena-Records-Only: <old commit>`. A message that already has the marker (a second rebase) keeps it and
/// gets no second one.
fn records_only_message(git: &Git, commit: &str) -> Result<String> {
    let message = git.message(commit)?;
    let marked = has_records_only_marker(&message);
    let kept: Vec<&str> = message
        .lines()
        .filter(|line| line.starts_with(RECORDS_ONLY_MARKER) || !line.starts_with("Athena-"))
        .collect();
    let mut text = kept.join("\n").trim_end().to_string();
    if !marked {
        text.push_str(&format!(
            "\n\nThe code of this commit was held back by a rebase conflict; only its records are kept.\n\n{RECORDS_ONLY_MARKER}{commit}"
        ));
    }
    text.push('\n');
    Ok(text)
}

/// Plans the rebase of the stack of landing commits ending at `head` onto `onto` (origin's main), for the
/// job whose own landing commit is `landed`. Nothing is moved: the new tip is returned.
///
/// Landing commits are stacked on one local branch, so the first-parent commits between the fork with `onto`
/// and `head` are replayed oldest first with a three-way merge each, keeping their messages. Then:
///
/// - A `landed` commit that is itself a records-only commit has no code to land: [`Rebase::Conflict`].
/// - `onto` is already an ancestor of `landed` (or `landed` of `onto`): [`Rebase::Current`].
/// - A conflict in `landed` itself: [`Rebase::Conflict`]. The job is held back.
/// - A conflict in any other commit: that commit is kept as records only. Its `records/` paths are carried
///   onto the new tip and its code paths are dropped, so no job's records leave the branch. A conflict in
///   that records-only merge is a [`Rebase::Conflict`] naming the commit.
///
/// Commits that replay cleanly, including earlier unlanded ones, are carried as they are. A replayed result
/// may hold governed content that differs from what was verified: deciding whether to re-check is for the
/// caller (build job 7); this function does not.
pub fn plan_rebase(git: &Git, onto: &str, head: &str, landed: &str, sign: bool) -> Result<Rebase> {
    if has_records_only_marker(&git.message(landed)?) {
        return Ok(Rebase::Conflict {
            commit: landed.to_string(),
            text: format!(
                "commit {landed} holds only the records of its job (its code was held back by an \
                 earlier rebase conflict), so there is no code to land"
            ),
        });
    }
    if git.is_ancestor(onto, landed)? || git.is_ancestor(landed, onto)? {
        return Ok(Rebase::Current);
    }
    if !git.is_ancestor(landed, head)? {
        bail!("the landing commit {landed} is not part of the branch head {head}");
    }
    let fork = git.run(["merge-base", onto, head])?.trim().to_string();
    let commits = git.run([
        "rev-list",
        "--reverse",
        "--first-parent",
        &format!("{fork}..{head}"),
    ])?;
    let conflict_text = |commit: &str| -> Result<String> {
        let subject = git.run(["log", "-1", "--format=%s", commit])?;
        Ok(format!(
            "commit {commit} (\"{}\") conflicts with {onto}",
            subject.trim()
        ))
    };
    let mut tip = onto.to_string();
    let mut new_landed = None;
    let mut records_only = Vec::new();
    for commit in commits.lines() {
        let parent =
            git.parents(commit)?.into_iter().next().with_context(|| {
                format!("commit {commit} has no parent, so it cannot be replayed")
            })?;
        match git.merge_tree(&parent, &tip, commit)? {
            Some(tree) => {
                if tree != git.tree_of(&tip)? {
                    // `%B` ends with a blank line; one newline keeps the message as it was written.
                    let message = format!("{}\n", git.message(commit)?.trim_end());
                    tip = git.commit_tree(&tree, &[&tip], &message, sign)?;
                }
            }
            None if commit == landed => {
                return Ok(Rebase::Conflict {
                    commit: commit.to_string(),
                    text: conflict_text(commit)?,
                });
            }
            None => {
                let note = records_only_message(git, commit)?;
                let image = git.commit_with_records(&parent, commit, &note, sign)?;
                if image != parent {
                    let Some(tree) = git.merge_tree(&parent, &tip, &image)? else {
                        return Ok(Rebase::Conflict {
                            commit: commit.to_string(),
                            text: format!(
                                "the records of an earlier commit conflict: {}",
                                conflict_text(commit)?
                            ),
                        });
                    };
                    if tree != git.tree_of(&tip)? {
                        tip = git.commit_tree(&tree, &[&tip], &note, sign)?;
                    }
                }
                records_only.push(commit.to_string());
            }
        }
        if commit == landed {
            new_landed = Some(tip.clone());
        }
    }
    let Some(new_landed) = new_landed else {
        bail!("the landing commit {landed} is not on the first-parent chain of {head}");
    };
    Ok(Rebase::Moved {
        onto: onto.to_string(),
        landed: new_landed,
        tip,
        records_only,
    })
}

/// Rebases the job's landing commit, with the stack under and over it, onto the latest `default_branch` of
/// `remote_name`, and moves the local branch to the result. It never pushes. Commits are signed when the
/// repository's configuration says so.
///
/// It is [`Rebase::Unchecked`], with nothing moved, when the job's work branch on the remote holds anything
/// but the job's own early push (a published head is not rewritten here), when main cannot be fetched, or
/// when the job has no landing commit on the branch. Otherwise it takes the repository lock, runs
/// [`plan_rebase`] and, for [`Rebase::Moved`], moves the branch with a keep-edits reset; a reset git refuses is
/// an error and the branch stays as it was.
pub fn rebase_job_branch(
    git: &Git,
    state: &StateDir,
    remote_name: &str,
    default_branch: &str,
    job: &JobId,
    verified_fingerprint: &str,
    ui: &dyn Ui,
) -> Result<Rebase> {
    let remote = GitRemote {
        git,
        name: remote_name,
    };
    let published = match remote.remote_head(&work_branch(job)) {
        Ok(published) => published,
        Err(problem) => {
            return Ok(Rebase::Unchecked(format!(
                "could not read the work branch on {remote_name}: {problem:#}"
            )));
        }
    };
    if let Some(published) = published
        && load_early(state, job)?.as_deref() != Some(published.as_str())
    {
        return Ok(Rebase::Unchecked(format!(
            "the work branch {} is already published at {published}; it is not rewritten",
            work_branch(job)
        )));
    }
    let onto = match git.fetch_remote_branch(remote_name, default_branch) {
        Ok(Some(onto)) => onto,
        Ok(None) => {
            return Ok(Rebase::Unchecked(format!(
                "{remote_name} has no branch {default_branch}"
            )));
        }
        Err(problem) => {
            return Ok(Rebase::Unchecked(format!(
                "could not fetch {default_branch} from {remote_name}: {problem}"
            )));
        }
    };
    let _lock = state.lock_repository()?;
    let Some(head) = git.head()? else {
        return Ok(Rebase::Unchecked("the branch has no commit".to_string()));
    };
    let landed = match landed_commit_for(git, &head, job, verified_fingerprint) {
        Ok(landed) => landed,
        Err(problem) => return Ok(Rebase::Unchecked(format!("{problem:#}"))),
    };
    let plan = plan_rebase(git, &onto, &head, &landed, git.signs_commits()?)?;
    if let Rebase::Moved { tip, .. } = &plan {
        match git.reset_keep(tip)? {
            Ok(()) => ui.line(&format!(
                "the branch was rebased onto {remote_name}/{default_branch} ({}); it held {} before",
                &onto[..onto.len().min(12)],
                &head[..head.len().min(12)]
            )),
            Err(stderr) => bail!(
                "could not move the branch onto {onto}: {}. The branch is unchanged; move the local \
                 edits aside and run the command again",
                stderr.trim()
            ),
        }
    }
    Ok(plan)
}

impl Athena {
    /// `athena land --pr <job>`: takes a verified job to an open pull request, or, when one exists, looks at
    /// it again (see the module text). The repository it targets is read from the repository's own origin
    /// through the OLY-B-BND-01 guard ([`own_origin_repository`]): origin must have one URL and be an https
    /// github.com URL.
    pub fn land_pr(
        &self,
        job_ref: &str,
        runner: &dyn Runner,
        poll: Poll<'_>,
        ui: &dyn Ui,
    ) -> Result<PrReport> {
        self.refuse_if_stopped()?;
        // Reconcile first (§8.1): a landing record missing from an earlier crash is written, or the commit is
        // reported unattributed. It never fails the landing.
        for line in self.reconcile(runner, ui).lines() {
            ui.line(&line);
        }
        let head = self.head()?;
        // The job comes from the `athena/records` worktree when it exists, else from `records/` at HEAD (D111).
        let worktree = athena_data::paths::records_worktree(self.state.root());
        let records = crate::store::Records::load_current(&self.git, &head, &worktree)?;
        let id = records.resolve(job_ref)?;
        let Some(_lock) = self.state.try_lock_job(&id)? else {
            bail!("job {id} is busy in another athena process");
        };
        let job = records.jobs.get(id.as_str()).expect("resolved");
        let verification = job
            .verification
            .as_ref()
            .with_context(|| format!("job {id} has no verification; it cannot be landed"))?;
        if verification.final_verdict != Verdict::Pass {
            bail!("job {id} did not pass verification; it cannot be landed");
        }
        let candidate = job
            .candidate
            .as_ref()
            .with_context(|| format!("job {id} has no candidate record"))?;
        let remote_name = "origin";
        // OLY-B-BND-01: the pull request, the pushes and the records all go to the repository's own origin.
        // A missing, doubled, mismatched or non-GitHub origin stops the landing here, before the remote and
        // the records sink are built.
        let (host_name, repository) = own_origin_repository(&self.git)?;
        let config = athena_gate::config_at(&self.git, Some(&head))?;
        let branch = work_branch(&id);
        let title = job.title();
        let body = format!(
            "{}\n\nVerified job {}.",
            verification.summary.as_deref().unwrap_or(&title),
            id.as_str()
        );
        let content = GitContent {
            git: &self.git,
            rules_commit: &candidate.base_commit,
            remote: remote_name,
        };
        let log = HostErrorLog::new(id.clone(), WorkPhase::Landing);
        let client = GhClient {
            log: Some(&log),
            ui: Some(ui),
            ..GhClient::new(runner, repository.clone())
        };
        let remote = GitRemote {
            git: &self.git,
            name: remote_name,
        };
        // The records sink is built here, on the production path, and its error stops the landing: a
        // landing never goes ahead without somewhere to write its records (§5.2).
        let sink = GitLandingRecords::for_remote(&self.git, remote_name)?;
        let landed = landed_commit_for(&self.git, &head, &id, &verification.verified_fingerprint);
        let landed_id = landed.as_ref().ok().cloned();
        let attempt = || -> Result<PrReport> {
            match landed {
                Ok(landed) => land_pr_checked(
                    &LandPr {
                        state: &self.state,
                        job: &id,
                        branch: &branch,
                        commit: &landed,
                        verified_fingerprint: &verification.verified_fingerprint,
                        pr: PrDraft {
                            title: &title,
                            body: &body,
                            head: &branch,
                        },
                        squash: &squash_text_for(&self.git, &head, &landed)?,
                        host_name: &host_name,
                        repository: &repository,
                        merge_via_rest: config.landing.merge_via_rest,
                        poll,
                        ancestry: &self.git,
                        remote: &remote,
                        host: &client,
                        content: &content,
                        records: Some(&sink),
                    },
                    &|| self.check_work_pushes(id.as_str(), &landed, ui),
                ),
                // The landed commit is not on this branch. If the job's pull request already exists, the
                // host may have merged it, and that confirms the landing without the local commit.
                Err(not_landed) => match confirm_existing_merge(
                    &self.state,
                    &id,
                    &client,
                    &content,
                    &verification.verified_fingerprint,
                )? {
                    Some(report) => Ok(report),
                    None => Err(not_landed),
                },
            }
        };
        let outcome = attempt();
        // The watcher runs at landing, after a host error or not: it records every refused call of this run
        // and puts a decision under review when a signal fires. It runs before the outcome is returned, so a
        // refusal that failed the landing is seen too. A failure of the watcher is shown, not allowed to hide
        // the landing's own result.
        if let Err(problem) = self.watch_landing(&log, ui) {
            ui.line(&format!(
                "warning: could not record host errors or watch the decisions: {problem:#}"
            ));
        }
        let report = outcome?;
        ui.line(&format!(
            "pull request #{} on {}/{}: {:?}",
            report.link.pr_number, report.link.host, report.link.repository, report.link.state
        ));
        let pages_poll = Poll {
            attempts: PAGES_WAIT_LOOKS,
            delay: PAGES_WAIT_DELAY,
            sleep: &std::thread::sleep,
        };
        self.after_merge(&report, landed_id.as_deref(), &client, &pages_poll, ui)?;
        Ok(report)
    }

    /// What follows a pull request's merge, in this order: the local branch is moved onto the merged commit,
    /// the Pages deploy is watched, and the code-health check runs (`crate::code_health`). The merge is done
    /// and stays done: a failed Pages watch or code-health check is shown, never returned as an error.
    ///
    /// The move is [`Athena::rebuild_after_merge`]: the work branches already pushed for the later jobs it
    /// replays are inputs to it, and the local branch moves only after those pushes succeed, so the next
    /// push of such a branch is a fast-forward. A refused push is an error that says the merge is done and
    /// that `athena land <job>` runs the rebuild again.
    pub(crate) fn after_merge(
        &self,
        report: &PrReport,
        landed: Option<&str>,
        pages: &dyn PagesHost,
        pages_poll: &Poll<'_>,
        ui: &dyn Ui,
    ) -> Result<()> {
        if report.link.state != LinkState::Landed {
            return Ok(());
        }
        // A merge the host made without the branch's commits (a squash or a rebase) leaves the local branch
        // beside main; bring it onto the merged commit so the next pull request opens clean.
        if let (Some(landed), Some(merged)) = (landed, &report.link.merged_commit) {
            self.rebuild_after_merge(&report.link.job, landed, merged, ui)?;
        }
        if let Some(merged) = &report.link.merged_commit
            && let Err(problem) = watch_pages(pages, merged, pages_poll, ui)
        {
            ui.line(&format!(
                "warning: could not watch the Pages deploy: {problem:#}"
            ));
        }
        self.code_health_after_landing(ui);
        Ok(())
    }
}

#[cfg(test)]
mod rebase_tests {
    use super::*;
    use crate::Quiet;
    use crate::land::fixtures::{self, File, plain};
    use crate::store::Records;

    const JOB_A: &str = "20261024-115923-02gf";
    const JOB_B: &str = "20261024-120000-0b0b";
    const JOB_C: &str = "20261024-121000-0c0c";
    const BASE: &str = "one\ntwo\nthree\n";
    const JOB_EDIT: &str = "one\nJOB\nthree\n";
    const MAIN_EDIT: &str = "one\nMAIN\nthree\n";

    fn fingerprint() -> String {
        "f".repeat(64)
    }

    fn id(text: &str) -> JobId {
        JobId::parse(text).unwrap()
    }

    /// A repository on `main` with one base commit holding `code.txt`.
    fn repo() -> (tempfile::TempDir, Git) {
        let dir = tempfile::tempdir().unwrap();
        let git = Git::isolated(dir.path());
        git.run(["init", "-q", "-b", "main"]).unwrap();
        fixtures::commit(&git, &[plain("code.txt", BASE)], "base");
        (dir, git)
    }

    /// The landing commit of `job`: its closing records, `extra` files, and the job trailers.
    fn job_commit(git: &Git, job: &str, extra: &[File]) -> String {
        let mut files = fixtures::landed(&id(job));
        files.extend(extra.iter().cloned());
        let message = format!(
            "Job {job}\n\nAthena-Job: {job}\nAthena-Verified-Content: {}\n",
            fingerprint()
        );
        fixtures::commit(git, &files, &message)
    }

    /// A commit that changes `path` on a side branch from `base`; `main` is checked out again afterwards.
    fn outside(git: &Git, base: &str, path: &str, text: &str) -> String {
        git.run(["checkout", "-q", "-b", "outside", base]).unwrap();
        let onto = fixtures::commit(git, &[plain(path, text)], "outside change");
        git.run(["checkout", "-q", "main"]).unwrap();
        onto
    }

    fn show(git: &Git, commit: &str, path: &str) -> Option<String> {
        git.show_file(commit, path)
            .unwrap()
            .map(|b| String::from_utf8(b).unwrap())
    }

    #[test]
    fn plan_rebase_clean_move() {
        let (_dir, git) = repo();
        let base = git.head().unwrap().unwrap();
        let job = job_commit(&git, JOB_A, &[plain("a.txt", "a\n")]);
        let onto = outside(&git, &base, "outside.txt", "o\n");
        let plan = plan_rebase(&git, &onto, &job, &job, false).unwrap();
        let Rebase::Moved {
            onto: moved_onto,
            landed,
            tip,
            records_only,
        } = plan
        else {
            panic!("expected Moved, got {plan:?}");
        };
        assert_eq!(moved_onto, onto);
        assert_eq!(landed, tip);
        assert!(records_only.is_empty());
        assert_ne!(landed, job);
        assert_eq!(git.parents(&landed).unwrap(), vec![onto.clone()]);
        assert_eq!(git.message(&landed).unwrap(), git.message(&job).unwrap());
        assert_eq!(show(&git, &tip, "outside.txt").as_deref(), Some("o\n"));
        assert_eq!(show(&git, &tip, "a.txt").as_deref(), Some("a\n"));
        // The plan moves nothing.
        assert_eq!(git.head().unwrap().unwrap(), job);
    }

    #[test]
    fn plan_rebase_already_current() {
        let (_dir, git) = repo();
        let base = git.head().unwrap().unwrap();
        let job = job_commit(&git, JOB_A, &[plain("a.txt", "a\n")]);
        assert_eq!(
            plan_rebase(&git, &base, &job, &job, false).unwrap(),
            Rebase::Current
        );
        // Main already holding the landing commit is current too.
        assert_eq!(
            plan_rebase(&git, &job, &job, &job, false).unwrap(),
            Rebase::Current
        );
    }

    #[test]
    fn plan_rebase_conflict_in_own_commit() {
        let (_dir, git) = repo();
        let base = git.head().unwrap().unwrap();
        let job = job_commit(&git, JOB_A, &[plain("code.txt", JOB_EDIT)]);
        let onto = outside(&git, &base, "code.txt", MAIN_EDIT);
        match plan_rebase(&git, &onto, &job, &job, false).unwrap() {
            Rebase::Conflict { commit, text } => {
                assert_eq!(commit, job);
                assert!(text.contains(&job), "{text}");
            }
            other => panic!("expected Conflict, got {other:?}"),
        }
    }

    /// Two stacked jobs: `b` edits `code.txt` (conflicting with the moved main when `b_conflicts`), `c` adds
    /// a disjoint file. Returns the repository, main's new tip, `b`'s and `c`'s landing commits.
    fn stack(b_conflicts: bool) -> (tempfile::TempDir, Git, String, String, String) {
        let (dir, git) = repo();
        let base = git.head().unwrap().unwrap();
        let b_code = if b_conflicts {
            plain("code.txt", JOB_EDIT)
        } else {
            plain("b.txt", "b\n")
        };
        let b = job_commit(&git, JOB_B, &[b_code]);
        let c = job_commit(&git, JOB_C, &[plain("c.txt", "c\n")]);
        let onto = outside(&git, &base, "code.txt", MAIN_EDIT);
        (dir, git, onto, b, c)
    }

    #[test]
    fn plan_rebase_earlier_conflict_is_records_only() {
        let (_dir, git, onto, b, c) = stack(true);
        let plan = plan_rebase(&git, &onto, &c, &c, false).unwrap();
        let Rebase::Moved {
            landed,
            tip,
            records_only,
            ..
        } = plan
        else {
            panic!("expected Moved, got {plan:?}");
        };
        assert_eq!(records_only, vec![b.clone()]);
        assert_eq!(landed, tip);
        // The chain is main, the records-only commit of b, then c.
        let carried = git.parents(&tip).unwrap().remove(0);
        assert_eq!(git.parents(&carried).unwrap(), vec![onto.clone()]);
        let message = git.message(&carried).unwrap();
        assert!(
            message.contains(&format!("Athena-Records-Only: {b}")),
            "{message}"
        );
        // b's code is dropped: main's text stands, and b's records are all there.
        assert_eq!(show(&git, &tip, "code.txt").as_deref(), Some(MAIN_EDIT));
        for (path, text) in fixtures::landed(&id(JOB_B)) {
            assert_eq!(show(&git, &tip, &path), Some(text), "{path}");
        }
        assert_eq!(show(&git, &tip, "c.txt").as_deref(), Some("c\n"));
        // The production loader still sees both jobs, and b's closing records.
        let records = Records::load(&git, &tip).unwrap();
        assert!(records.invalid.is_empty(), "{:?}", records.invalid);
        let held = records.jobs.get(JOB_B).expect("the held-back job loads");
        assert!(held.candidate.is_some());
        assert!(held.verification.is_some());
        assert!(held.outcome.is_some());
        assert!(records.jobs.contains_key(JOB_C));
    }

    #[test]
    fn plan_rebase_records_only_commit_is_a_hold() {
        let (_dir, git, onto, _b, c) = stack(true);
        let Rebase::Moved { tip, .. } = plan_rebase(&git, &onto, &c, &c, false).unwrap() else {
            panic!("expected Moved");
        };
        // The lookup by records, as after C0, finds the records-only commit as the job's landing commit.
        let carried = landed_commit_from_records(&git, &tip, &id(JOB_B), &fingerprint()).unwrap();
        assert!(git.is_ancestor(&onto, &carried).unwrap());
        let message = git.message(&carried).unwrap();
        assert!(message.contains("Athena-Records-Only: "), "{message}");
        assert!(!message.contains("Athena-Job"), "{message}");
        // It has no code to land: a hold, not Current, although main is its ancestor.
        match plan_rebase(&git, &onto, &tip, &carried, false).unwrap() {
            Rebase::Conflict { commit, .. } => assert_eq!(commit, carried),
            other => panic!("expected Conflict, got {other:?}"),
        }
        // The pre-C0 lookup by trailers does not find it either.
        assert!(landed_commit(&git, &tip, &id(JOB_B), &fingerprint()).is_err());
    }

    #[test]
    fn plan_rebase_clean_earlier_commit_is_carried() {
        let (_dir, git, onto, b, c) = stack(false);
        let Rebase::Moved {
            landed,
            tip,
            records_only,
            ..
        } = plan_rebase(&git, &onto, &c, &c, false).unwrap()
        else {
            panic!("expected Moved");
        };
        assert!(records_only.is_empty());
        assert_eq!(landed, tip);
        let rebased_b = git.parents(&tip).unwrap().remove(0);
        assert_ne!(rebased_b, b);
        assert_eq!(git.parents(&rebased_b).unwrap(), vec![onto]);
        assert_eq!(git.message(&rebased_b).unwrap(), git.message(&b).unwrap());
        assert_eq!(show(&git, &tip, "b.txt").as_deref(), Some("b\n"));
        assert_eq!(show(&git, &tip, "c.txt").as_deref(), Some("c\n"));
        assert_eq!(show(&git, &tip, "code.txt").as_deref(), Some(MAIN_EDIT));
    }

    #[test]
    fn plan_rebase_unrelated_history_is_an_error() {
        let (_dir, git) = repo();
        let base = git.head().unwrap().unwrap();
        git.run(["checkout", "-q", "--orphan", "other"]).unwrap();
        let job = job_commit(&git, JOB_A, &[plain("a.txt", "a\n")]);
        assert!(plan_rebase(&git, &base, &job, &job, false).is_err());
    }

    /// A bare origin, the work repository cloned from nothing but wired to it, and a state directory.
    struct World {
        tmp: tempfile::TempDir,
        bare: Git,
        work: Git,
        state: StateDir,
    }

    fn world() -> World {
        let tmp = tempfile::tempdir().unwrap();
        let dir = |name: &str| {
            let path = tmp.path().join(name);
            std::fs::create_dir_all(&path).unwrap();
            path
        };
        let bare = Git::isolated(dir("origin.git"));
        bare.run(["init", "-q", "--bare", "-b", "main"]).unwrap();
        let work = Git::isolated(dir("work"));
        work.run(["init", "-q", "-b", "main"]).unwrap();
        let url = bare.dir().to_str().unwrap().to_string();
        work.run(["remote", "add", "origin", &url]).unwrap();
        fixtures::commit(&work, &[plain("code.txt", BASE)], "base");
        work.run(["push", "-q", "origin", "main"]).unwrap();
        let state = StateDir::new(dir("state"));
        World {
            tmp,
            bare,
            work,
            state,
        }
    }

    impl World {
        /// Another clone pushes a commit to origin's main; returns it.
        fn move_main(&self, path: &str, text: &str) -> String {
            let path_dir = self.tmp.path().join("other");
            std::fs::create_dir_all(&path_dir).unwrap();
            let other = Git::isolated(path_dir);
            if other.head().unwrap().is_none() {
                let url = self.bare.dir().to_str().unwrap().to_string();
                other.run(["clone", "-q", &url, "."]).unwrap();
            }
            fixtures::commit(&other, &[plain(path, text)], "outside change");
            other.run(["push", "-q", "origin", "main"]).unwrap();
            other.head().unwrap().unwrap()
        }

        fn rebase(&self, job: &str) -> Rebase {
            rebase_job_branch(
                &self.work,
                &self.state,
                "origin",
                "main",
                &id(job),
                &fingerprint(),
                &Quiet,
            )
            .unwrap()
        }
    }

    #[test]
    fn rebase_job_branch_lands_second_job_on_the_moved_main() {
        let w = world();
        job_commit(&w.work, JOB_A, &[plain("a.txt", "a\n")]);
        let second = job_commit(&w.work, JOB_B, &[plain("b.txt", "b\n")]);
        let outside = w.move_main("outside.txt", "o\n");
        assert!(!w.work.commit_exists(&outside).unwrap(), "not fetched yet");
        let Rebase::Moved {
            onto,
            landed,
            tip,
            records_only,
        } = w.rebase(JOB_B)
        else {
            panic!("expected Moved");
        };
        assert_eq!(onto, outside);
        assert!(records_only.is_empty());
        assert_ne!(landed, second);
        // The local branch is at the new tip, and the second job's commit sits on main.
        assert_eq!(w.work.head().unwrap().unwrap(), tip);
        assert_eq!(landed, tip);
        assert!(w.work.is_ancestor(&outside, &landed).unwrap());
        // History is linear: no merge, one parent per new commit, the first job riding along.
        let range = format!("{outside}..{tip}");
        assert_eq!(
            w.work.run(["rev-list", "--merges", &range]).unwrap().trim(),
            ""
        );
        let commits = w.work.run(["rev-list", &range]).unwrap();
        assert_eq!(commits.lines().count(), 2);
        for commit in commits.lines() {
            assert_eq!(w.work.parents(commit).unwrap().len(), 1, "{commit}");
        }
        let subjects = w.work.run(["log", "--format=%s", &range]).unwrap();
        assert_eq!(
            subjects.lines().collect::<Vec<_>>(),
            [format!("Job {JOB_B}"), format!("Job {JOB_A}")]
        );
        assert_eq!(show(&w.work, &tip, "outside.txt").as_deref(), Some("o\n"));
        // Nothing was pushed.
        assert_eq!(w.bare.rev_parse("main").unwrap().unwrap(), outside);
        // Run again: the branch is current.
        assert_eq!(w.rebase(JOB_B), Rebase::Current);
    }

    #[test]
    fn rebase_job_branch_conflict_changes_nothing() {
        let w = world();
        job_commit(&w.work, JOB_A, &[plain("a.txt", "a\n")]);
        let second = job_commit(&w.work, JOB_B, &[plain("code.txt", JOB_EDIT)]);
        let outside = w.move_main("code.txt", MAIN_EDIT);
        match w.rebase(JOB_B) {
            Rebase::Conflict { commit, .. } => assert_eq!(commit, second),
            other => panic!("expected Conflict, got {other:?}"),
        }
        assert_eq!(w.work.head().unwrap().unwrap(), second);
        assert_eq!(w.bare.rev_parse("main").unwrap().unwrap(), outside);
        assert_eq!(show(&w.work, "HEAD", "code.txt").as_deref(), Some(JOB_EDIT));
    }

    #[test]
    fn rebase_job_branch_unchecked_when_origin_is_unreachable() {
        let w = world();
        let job = job_commit(&w.work, JOB_A, &[plain("a.txt", "a\n")]);
        let missing = w.tmp.path().join("missing.git");
        let missing = missing.to_str().unwrap();
        w.work
            .run(["remote", "set-url", "origin", missing])
            .unwrap();
        assert!(matches!(w.rebase(JOB_A), Rebase::Unchecked(_)));
        assert_eq!(w.work.head().unwrap().unwrap(), job);
    }

    #[test]
    fn rebase_job_branch_unchecked_for_a_published_head() {
        let w = world();
        let job = job_commit(&w.work, JOB_A, &[plain("a.txt", "a\n")]);
        let refname = format!("HEAD:refs/heads/{}", work_branch(&id(JOB_A)));
        w.work.run(["push", "-q", "origin", &refname]).unwrap();
        w.move_main("outside.txt", "o\n");
        match w.rebase(JOB_A) {
            Rebase::Unchecked(reason) => assert!(reason.contains("published"), "{reason}"),
            other => panic!("expected Unchecked, got {other:?}"),
        }
        assert_eq!(w.work.head().unwrap().unwrap(), job);
    }
}

/// The rebuild after a merge keeps the head a later job already pushed (`Athena::rebuild_after_merge`).
///
/// The world is a work repository with a bare origin, a cutover job landed through the real records sink,
/// and on top of it job B (merged by the host) and job C (published, its pull request open), a records-only
/// commit and an intervention: `c0 > H_B > X > R > I`. Only the host is faked; git, the records branch and the
/// landing flow are real. The jobs are built with test helpers, not through `ask` and `go`, so their commits
/// can differ from what the writers make; the writers' own output is rebuilt by the cutover fixture's tests.
#[cfg(test)]
mod keep_tests {
    use super::*;
    use crate::Quiet;
    use crate::gh::{LandingRecords, MergeMethod};
    use crate::land::fixtures::{self, File, plain};
    use crate::pr_check::check_pr_head;
    use crate::test_support::{FakeHost, land_through_pr, make_athena};
    use athena_agent::fake::FakeTurn;
    use athena_data::history::LandingKind;
    use athena_data::records::{
        AnyRecord, Build, Criterion, CriterionKind, DefaultApplied, Deliverable, DeliverableAction,
        DriverInfo, Forecast, Forecasts, Invocation, InvocationCaps, InvocationContext,
        InvocationOutcome, ModelUsage, OutcomeState, Quantiles, Reading, Role, Tokens,
        Verification,
    };
    use athena_data::{Quantity, RecordId, Unit};
    use athena_gate::attribution::{CutoverState, cutover_state};
    use athena_git::attrs::fingerprint;
    use std::collections::BTreeMap;
    use std::path::Path;

    const CUTOVER_JOB: &str = "20261024-114107-7z2t";
    const JOB_B: &str = "20261024-115923-02gf";
    const JOB_C: &str = "20261024-121000-0c0c";

    fn id(text: &str) -> JobId {
        JobId::parse(text).unwrap()
    }

    fn ts(text: &str) -> jiff::Timestamp {
        text.parse().unwrap()
    }

    fn file(record: AnyRecord) -> File {
        (record.canonical_path(), record.to_json())
    }

    /// The reading of `job`, recorded at `at`.
    fn reading(job: &JobId, at: &str) -> File {
        let forecast = Forecast {
            p_reading_accepted: 0.8,
            p_verification_passes: 0.8,
            p_user_intervenes: 0.15,
            cost_usd: Quantiles::new(0.2, 0.45, 1.1).unwrap(),
            wall_time_s: Quantiles::new(120.0, 240.0, 540.0).unwrap(),
        };
        file(AnyRecord::Reading(Box::new(Reading {
            job: job.clone(),
            n: 1,
            at: ts(at),
            invocation_seq: 1,
            base_commit: "0".repeat(40),
            config_sha256: "a".repeat(64),
            defaults_sha256: "b".repeat(64),
            defaults_version: 1,
            title: "Change a file".into(),
            summary: "Change a file.".into(),
            class_of_work: "code".into(),
            capability: Some("change".into()),
            decline_reason: None,
            producer_model: "m".into(),
            verifier_model: "v".into(),
            defaults_applied: vec![DefaultApplied {
                id: "tested".into(),
                how: "a test".into(),
            }],
            assumptions: vec![],
            question: None,
            acceptance_criteria: vec![Criterion {
                text: "the file changes".into(),
                kind: CriterionKind::Content,
            }],
            deliverables: vec![Deliverable {
                path: "a.txt".into(),
                action: DeliverableAction::Modify,
                p: 0.95,
            }],
            out_of_scope: vec![],
            forecasts: Forecasts {
                reader: forecast.clone(),
                reference: forecast,
            },
            departures: None,
            urgent_reason: None,
            hard_reason: None,
            producer_effort: None,
        })))
    }

    fn dispatch(job: &JobId, at: &str) -> File {
        let text = format!(
            "{{\"schema\":\"athena.job/1\",\"id\":\"{job}\",\"kind\":\"request\",\"title\":\"t\",\"class_of_work\":\"code\",\"capability\":\"change\",\"accepted_reading\":1,\"accepted_by\":\"user\",\"owner\":{{\"role\":\"producer\",\"capability\":null,\"model\":null,\"note\":null}},\"verifier_model\":\"v\",\"caps\":null,\"base_commit\":null,\"config_sha256\":null,\"defaults_sha256\":null,\"athena\":null,\"driver\":null,\"brief_sha256\":null,\"dispatched_at\":\"{at}\",\"request_path\":null,\"request_sha256\":null,\"cost\":null,\"tokens\":null,\"note\":null}}"
        );
        file(serde_json::from_str::<AnyRecord>(&text).unwrap())
    }

    fn invocation(job: &JobId, seq: u32, role: Role, start: &str) -> File {
        let tokens = |v: f64| Quantity::measured(v, Unit::Tokens, "result.usage");
        file(AnyRecord::Invocation(Box::new(Invocation {
            job: job.clone(),
            seq,
            role,
            driver: DriverInfo {
                name: "claude-code".into(),
                version: "2.1.299".into(),
            },
            athena: Build {
                version: "0.1.0".into(),
                source_commit: "0".repeat(40),
                dirty: false,
            },
            model: "m".into(),
            effort: None,
            context: InvocationContext {
                components: vec![],
                prompt_sha256: "0".repeat(64),
                prompt_tokens: Quantity::estimated(Some(1.0), Unit::Tokens, "estimate", None, None)
                    .unwrap(),
                host_baseline: Quantity::estimated(Some(600.0), Unit::Tokens, "E3", None, None)
                    .unwrap(),
                tools: vec![],
            },
            caps: InvocationCaps {
                max_budget_usd: 3.0,
                timeout_s: 1800,
            },
            started_at: ts(start),
            ended_at: ts("2026-10-24T13:00:00Z"),
            wall_time: Quantity::measured(60.0, Unit::Seconds, "athena clock"),
            tokens: Tokens {
                input: tokens(10.0),
                output: tokens(20.0),
                cache_read: tokens(30.0),
                cache_write: tokens(40.0),
            },
            models_used: BTreeMap::from([(
                "m".to_string(),
                ModelUsage {
                    input: 10,
                    output: 20,
                    cache_read: 30,
                    cache_write: 40,
                    cost_usd: 0.1,
                },
            )]),
            cost: Quantity::reported(0.1, Unit::Usd, "Claude Code total_cost_usd"),
            outcome: InvocationOutcome::Success,
            detail: None,
            turns: Some(3),
            commands_run: vec![],
            policy_denials: vec![],
            reading_attempt: None,
        })))
    }

    fn verification(job: &JobId, fingerprint: &str) -> File {
        file(AnyRecord::Verification(Box::new(Verification {
            job: job.clone(),
            candidate_commit: "c".repeat(40),
            verified_fingerprint: fingerprint.to_string(),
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

    /// The landing commit of `job` on the current branch: its reading, dispatch, producer invocation, closing
    /// records (the verification holds the real fingerprint of the commit's content, amended in) and a change
    /// to `path`. Returns the commit and the verified fingerprint.
    fn job_landing(git: &Git, job: &JobId, path: &str) -> (String, String) {
        let parent = git.head().unwrap().unwrap();
        let mut files = vec![
            reading(job, "2026-10-24T11:30:00Z"),
            dispatch(job, "2026-10-24T12:00:00Z"),
            invocation(job, 2, Role::Producer, "2026-10-24T12:30:00Z"),
            fixtures::candidate(job),
            fixtures::outcome(job, OutcomeState::Landed, false),
            verification(job, &"f".repeat(64)),
            plain(path, &format!("{path} by job {job}\n")),
        ];
        let first = fixtures::commit(git, &files, "Landing");
        let real = fingerprint(git, &first, &parent).unwrap();
        files[5] = verification(job, &real);
        for (path, text) in &files {
            std::fs::write(git.dir().join(path), text).unwrap();
        }
        git.run(["add", "-A"]).unwrap();
        git.run(["commit", "-q", "--amend", "-m", &format!("Landing {job}")])
            .unwrap();
        let sha = git.head().unwrap().unwrap();
        assert_eq!(fingerprint(git, &sha, &parent).unwrap(), real);
        (sha, real)
    }

    /// [`land_through_pr`] without the merge: the branch is pushed, the pull request opened and its link
    /// stored, and nothing else happens. The pull request stays open.
    fn publish_only(
        git: &Git,
        state_root: &Path,
        job: &JobId,
        landed: &str,
        base: &str,
        verified: &str,
    ) {
        let state = StateDir::new(state_root.to_path_buf());
        let branch = work_branch(job);
        let squash = squash_text_for(git, base, landed).unwrap();
        let remote = GitRemote {
            git,
            name: "origin",
        };
        let content = GitContent {
            git,
            rules_commit: base,
            remote: "origin",
        };
        let host = FakeHost::new(git);
        let nap = |_: Duration| {};
        let report = land_pr(&LandPr {
            state: &state,
            job,
            branch: &branch,
            commit: landed,
            verified_fingerprint: verified,
            pr: PrDraft {
                title: &squash.title,
                body: &squash.body,
                head: &branch,
            },
            squash: &squash,
            host_name: "github.com",
            repository: "example/project",
            merge_via_rest: false,
            poll: Poll {
                attempts: 1,
                delay: Duration::ZERO,
                sleep: &nap,
            },
            ancestry: git,
            remote: &remote,
            host: &host,
            content: &content,
            records: None,
        })
        .unwrap();
        assert_eq!(report.link.state, LinkState::Open);
    }

    /// [`land_through_pr`] with `before_merge` as the check, as `Athena::land_pr` passes one: the real records
    /// sink and a [`FakeHost`] that merges. Returns the result and how many times the host was asked to merge.
    fn land_checked(
        git: &Git,
        state_root: &Path,
        job: &JobId,
        landed: &str,
        base: &str,
        verified: &str,
        before_merge: &dyn Fn() -> Result<Vec<String>>,
    ) -> (Result<PrReport>, u32) {
        let state = StateDir::new(state_root.to_path_buf());
        let branch = work_branch(job);
        let squash = squash_text_for(git, base, landed).unwrap();
        let remote = GitRemote {
            git,
            name: "origin",
        };
        let content = GitContent {
            git,
            rules_commit: base,
            remote: "origin",
        };
        let sink = GitLandingRecords::for_remote(git, "origin").unwrap();
        let host = FakeHost::new(git);
        let nap = |_: Duration| {};
        let result = land_pr_checked(
            &LandPr {
                state: &state,
                job,
                branch: &branch,
                commit: landed,
                verified_fingerprint: verified,
                pr: PrDraft {
                    title: &squash.title,
                    body: &squash.body,
                    head: &branch,
                },
                squash: &squash,
                host_name: "github.com",
                repository: "example/project",
                merge_via_rest: true,
                poll: Poll {
                    attempts: 1,
                    delay: Duration::ZERO,
                    sleep: &nap,
                },
                ancestry: git,
                remote: &remote,
                host: &host,
                content: &content,
                records: Some(&sink),
            },
            before_merge,
        );
        (result, host.merge_calls())
    }

    /// A UI that keeps what it is told.
    #[derive(Default)]
    struct Said(std::cell::RefCell<Vec<String>>);

    impl Ui for Said {
        fn line(&self, text: &str) {
            self.0.borrow_mut().push(text.to_string());
        }
    }

    /// Whether the cutover import is on the records branch when job B is merged.
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Import {
        Shown,
        /// The configuration names the cutover job and its landing record exists, but the import does not.
        Missing,
    }

    struct World {
        _bare_dir: tempfile::TempDir,
        bare: Git,
        _work_dir: tempfile::TempDir,
        git: Git,
        state_dir: tempfile::TempDir,
        athena: crate::Athena,
        /// `C0`: the commit the host made for the cutover job, the base of everything below.
        c0: String,
        /// Job B's landing commit, the one the host squashed.
        h_b: String,
        /// Job C's landing commit, pushed as `athena/<C>` with its pull request open.
        x: String,
        /// The verified content of job C.
        fp_c: String,
        /// The records-only and the intervention commit after `x`.
        r: String,
        i: String,
        /// The verified content of job B.
        fp_b: String,
        /// The commit the host made for job B's pull request, on origin's main. Empty when job B is
        /// published and not merged (see [`World::unmerged`]).
        merged: String,
    }

    impl World {
        /// The world with job B merged by the host.
        fn new(import: Import) -> World {
            World::build(import, true)
        }

        /// The world before job B's merge: job B and job C are published with their pull requests open.
        fn unmerged() -> World {
            World::build(Import::Shown, false)
        }

        fn build(import: Import, merge_b: bool) -> World {
            let bare_dir = tempfile::tempdir().unwrap();
            let bare = Git::isolated(bare_dir.path());
            bare.run(["init", "-q", "--bare", "-b", "main"]).unwrap();
            let work_dir = tempfile::tempdir().unwrap();
            let git = Git::isolated(work_dir.path());
            git.run(["init", "-q", "-b", "main"]).unwrap();
            git.run(["remote", "add", "origin", bare_dir.path().to_str().unwrap()])
                .unwrap();
            fixtures::commit(&git, &[plain("a.txt", "a\n")], "start");
            git.run(["push", "-q", "origin", "main"]).unwrap();
            let state_dir = tempfile::tempdir().unwrap();
            let athena = make_athena(
                &git,
                &state_dir.path().join("repo"),
                Vec::new(),
                Box::new(|_| FakeTurn::output(serde_json::json!({}))),
            );

            // The cutover job: its pull request's squash is C0, its landing record is on the records
            // branch, and `athena.toml` at C0 names it.
            let base = git.head().unwrap().unwrap();
            let config = athena_gate::BUILTIN_CONFIG
                .lines()
                .map(|l| {
                    if l.starts_with("cutover_job = ") {
                        format!("cutover_job = \"{CUTOVER_JOB}\"")
                    } else {
                        l.to_string()
                    }
                })
                .collect::<Vec<_>>()
                .join("\n")
                + "\n";
            git.run(["checkout", "-q", "--detach", &base]).unwrap();
            let mut files = fixtures::landed(&id(CUTOVER_JOB));
            files.push(plain("pr7.txt", "pr7.txt"));
            files.push(plain("athena.toml", &config));
            let head = fixtures::commit(&git, &files, "Pull request 7");
            git.run(["checkout", "-q", "main"]).unwrap();
            let sink = GitLandingRecords::for_remote(&git, "origin").unwrap();
            let intent = sink.intent(7, &head, &base).unwrap();
            let c0 = git
                .commit_tree(&git.tree_of(&head).unwrap(), &[&base], "Squash", false)
                .unwrap();
            git.run(["update-ref", "refs/heads/main", &c0]).unwrap();
            git.run(["reset", "-q", "--hard", "main"]).unwrap();
            git.run(["push", "-q", "origin", "main"]).unwrap();
            sink.landing(&LandingFacts {
                intent,
                expected_base: base,
                pr_number: 7,
                head,
                host_commit: c0.clone(),
                merge_method: MergeMethod::Squash,
            })
            .unwrap();
            if import == Import::Shown {
                sink.cutover(&c0).unwrap();
            }

            // Jobs B and C, then a records-only commit and an intervention.
            let (h_b, _) = job_landing(&git, &id(JOB_B), "b.txt");
            let (x, fp_c) = job_landing(&git, &id(JOB_C), "c.txt");
            let r = fixtures::commit(
                &git,
                &[plain(
                    "records/introspections/2026-10/20261024-140000-bbbb.json",
                    "{}\n",
                )],
                "Records",
            );
            let intervention = RecordId::parse("20261024-141000-abcd").unwrap();
            let i = fixtures::commit(
                &git,
                &[
                    plain("hand.txt", "by hand\n"),
                    plain(
                        &format!(
                            "records/interventions/{}/{intervention}.json",
                            intervention.month()
                        ),
                        "{}\n",
                    ),
                ],
                "Intervention",
            );
            let state_root = state_dir.path().join("repo");
            // Job C is published, its pull request stays open. Job B is merged by the host.
            publish_only(&git, &state_root, &id(JOB_C), &x, &c0, &fp_c);
            let fp_b = fingerprint(&git, &h_b, &c0).unwrap();
            let merged = match import {
                _ if !merge_b => {
                    publish_only(&git, &state_root, &id(JOB_B), &h_b, &c0, &fp_b);
                    String::new()
                }
                Import::Shown => {
                    let report =
                        land_through_pr(&git, &state_root, &id(JOB_B), &h_b, &c0, &fp_b).unwrap();
                    assert_eq!(report.link.state, LinkState::Landed);
                    report.link.merged_commit.unwrap()
                }
                // A merge through the landing flow would write the missing import (the cutover hook runs
                // after the landing record), so the host's squash is made by hand here.
                Import::Missing => {
                    let squash = git
                        .commit_tree(&git.tree_of(&h_b).unwrap(), &[&c0], "Job B (#1)", false)
                        .unwrap();
                    git.run(["push", "-q", "origin", &format!("{squash}:refs/heads/main")])
                        .unwrap();
                    squash
                }
            };
            World {
                _bare_dir: bare_dir,
                bare,
                _work_dir: work_dir,
                git,
                state_dir,
                athena,
                c0,
                h_b,
                x,
                fp_c,
                r,
                i,
                fp_b,
                merged,
            }
        }

        fn state_root(&self) -> std::path::PathBuf {
            self.state_dir.path().join("repo")
        }

        fn head(&self) -> String {
            self.git.head().unwrap().unwrap()
        }

        fn branch_c(&self) -> String {
            work_branch(&id(JOB_C))
        }

        /// What a work branch holds on the bare origin.
        fn on_origin(&self, branch: &str) -> Option<String> {
            self.bare
                .rev_parse(&format!("refs/heads/{branch}"))
                .unwrap()
        }

        /// The rebuild after job B's merge, for a world in which the host merged it.
        fn rebuild(&self) -> Result<()> {
            assert!(!self.merged.is_empty(), "this world has no merged commit");
            self.rebuild_onto(&self.merged)
        }

        /// The rebuild onto `merged`, the commit the host made (a landing report holds it).
        fn rebuild_onto(&self, merged: &str) -> Result<()> {
            self.athena
                .rebuild_after_merge(JOB_B, &self.h_b, merged, &Quiet)
        }

        /// What every ref of the bare origin holds, as one text.
        fn origin_refs(&self) -> String {
            self.bare
                .run(["for-each-ref", "--format=%(refname) %(objectname)"])
                .unwrap()
        }

        /// Installs `body` as origin's receive-pack program, as a script that first appends a line to the
        /// marker file. Returns the marker's path; its line count is how many times git reached receive-pack.
        fn stand_in(&self, dir: &Path, body: &str) -> std::path::PathBuf {
            let marker = dir.join("marker");
            let script = dir.join("receive-pack");
            let text = format!("#!/bin/sh\necho called >> '{}'\n{body}\n", marker.display());
            athena_testkit::write_executable(&script, text);
            self.git
                .run([
                    "config",
                    "remote.origin.receivepack",
                    script.to_str().unwrap(),
                ])
                .unwrap();
            marker
        }

        /// A receive-pack that refuses every push the way a host refuses a credential without write access.
        fn deny_pushes(&self, dir: &Path) -> std::path::PathBuf {
            self.stand_in(
                dir,
                "echo 'remote: Permission to origin denied (HTTP 403)' >&2\nexit 1",
            )
        }

        /// A receive-pack whose first call fails with a network error and whose later calls are git's own.
        fn fail_first_push(&self, dir: &Path) -> std::path::PathBuf {
            let first = dir.join("first-done");
            self.stand_in(
                dir,
                &format!(
                    "if [ ! -e '{0}' ]; then\n  : > '{0}'\n  echo 'fatal: unable to connect to the host' >&2\n  exit 1\nfi\nexec git receive-pack \"$@\"",
                    first.display()
                ),
            )
        }

        /// Origin's own receive-pack again.
        fn allow_pushes(&self) {
            self.git
                .run(["config", "--unset", "remote.origin.receivepack"])
                .unwrap();
        }

        /// The marker's line count; no file is no call.
        fn calls(marker: &Path) -> usize {
            std::fs::read_to_string(marker).map_or(0, |text| text.lines().count())
        }

        /// The tree the plain rebuild (no keep) gives the current head.
        fn plain_tree(&self) -> String {
            let tip =
                crate::land::resync_tip(&self.git, &self.head(), &self.h_b, &self.merged, false)
                    .unwrap()
                    .unwrap();
            self.git.tree_of(&tip).unwrap()
        }

        /// The commits with two parents in `merged..head`.
        fn merges_after_merge(&self) -> usize {
            self.git
                .run([
                    "rev-list",
                    "--merges",
                    &format!("{}..{}", self.merged, self.head()),
                ])
                .unwrap()
                .lines()
                .count()
        }
    }

    #[test]
    fn a_rebuild_keeps_the_pushed_head_of_a_stacked_job_so_its_next_landing_is_a_fast_forward() {
        let w = World::new(Import::Shown);
        assert!(matches!(
            cutover_state(&w.git, CUTOVER_JOB).unwrap(),
            CutoverState::Shown { .. }
        ));
        let before = w.head();
        assert_eq!(before, w.i);
        // The host's squash of job B sits on C0 and does not descend from B's landing commit.
        assert_eq!(
            w.git.parents(&w.merged).unwrap(),
            std::slice::from_ref(&w.c0)
        );
        assert!(!w.git.is_ancestor(&w.merged, &before).unwrap());
        assert_eq!(w.on_origin(&w.branch_c()).as_deref(), Some(w.x.as_str()));
        assert_eq!(
            w.on_origin(&work_branch(&id(JOB_B))).as_deref(),
            Some(w.h_b.as_str())
        );

        w.rebuild().unwrap();

        let head = w.head();
        let pushed = w.on_origin(&w.branch_c()).expect("athena/<C> is on origin");
        assert_ne!(pushed, w.x, "the branch holds the replayed landing now");
        // The pushed head, the merge and the old head of the branch are all in the local history.
        assert!(w.git.is_ancestor(&w.merged, &head).unwrap());
        assert!(w.git.is_ancestor(&w.x, &head).unwrap());
        assert!(w.git.is_ancestor(&pushed, &head).unwrap());
        // The push was a fast-forward, and the guard of the next push agrees.
        assert!(w.git.is_ancestor(&w.x, &pushed).unwrap());
        let branch = w.branch_c();
        check_push(
            &w.git,
            &PushRequest {
                allowed_branch: &branch,
                branch: &branch,
                local_head: &pushed,
                remote_head: Some(&w.x),
            },
        )
        .unwrap();
        // The content is what the plain rebuild gives, and only the landing was published.
        assert_eq!(w.git.tree_of(&head).unwrap(), {
            // The rebuild moved the branch, so compute the plain tree from the old head.
            let tip = crate::land::resync_tip(&w.git, &before, &w.h_b, &w.merged, false)
                .unwrap()
                .unwrap();
            w.git.tree_of(&tip).unwrap()
        });
        assert!(
            !w.bare.commit_exists(&head).unwrap(),
            "R' and I' stay local"
        );
        assert!(!w.bare.commit_exists(&w.r).unwrap());
        assert!(!w.bare.commit_exists(&w.i).unwrap());
        assert_eq!(
            w.on_origin(&work_branch(&id(JOB_B))).as_deref(),
            Some(w.h_b.as_str()),
            "the merged job's own branch is not touched"
        );
        assert_eq!(
            w.bare.rev_parse("refs/heads/main").unwrap().as_deref(),
            Some(w.merged.as_str())
        );
        // The landed commit of job C is found from the records and is the pushed head.
        assert_eq!(
            landed_commit_for(&w.git, &head, &id(JOB_C), &w.fp_c).unwrap(),
            pushed
        );
        // The next pull request, cut from the merged commit, passes the CI head check with no offence.
        let report = check_pr_head(&w.git, &w.merged, &pushed).unwrap();
        assert!(report.passed(), "{:?}", report.offences);
        let kinds: Vec<_> = report
            .commits
            .iter()
            .map(|c| (c.kind, c.job.as_ref().map(|j| j.as_str().to_string())))
            .collect();
        assert_eq!(
            kinds,
            [
                (LandingKind::JobLanding, Some(JOB_B.to_string())),
                (LandingKind::JobLanding, Some(JOB_C.to_string())),
                (LandingKind::RecordsOnly, None),
                (LandingKind::JobLanding, Some(JOB_C.to_string())),
            ]
        );
        // And the real landing flow takes it: the pushed head is the landing commit, so the head check of
        // `land_pr` passes, the intent and the landing record are written for that range, and the host merges.
        let report = land_through_pr(
            &w.git,
            &w.state_root(),
            &id(JOB_C),
            &pushed,
            &w.merged,
            &w.fp_c,
        )
        .unwrap();
        assert_eq!(report.link.state, LinkState::Landed);
        assert!(report.link.merged_commit.is_some());
    }

    #[test]
    fn a_rejected_push_leaves_the_branch_where_it_was_and_the_next_attempt_succeeds() {
        let w = World::new(Import::Shown);
        let before = w.head();
        // The origin refuses the push: git cannot take the ref's lock.
        let lock = w
            ._bare_dir
            .path()
            .join("refs/heads")
            .join(format!("{}.lock", w.branch_c()));
        assert!(lock.parent().unwrap().is_dir());
        std::fs::write(&lock, "").unwrap();

        let err = w.rebuild().unwrap_err();
        let text = format!("{err:#}");
        assert!(text.contains("merged"), "{text}");
        assert!(text.contains(&w.branch_c()), "{text}");
        assert!(text.contains(&format!("athena land {JOB_B}")), "{text}");
        assert_eq!(w.head(), before, "the branch did not move");
        assert_eq!(
            w.git.run(["status", "--porcelain"]).unwrap().trim(),
            "",
            "the working tree is as it was"
        );
        assert_eq!(w.on_origin(&w.branch_c()).as_deref(), Some(w.x.as_str()));
        assert_eq!(
            w.bare.rev_parse("refs/heads/main").unwrap().as_deref(),
            Some(w.merged.as_str())
        );

        std::fs::remove_file(&lock).unwrap();
        w.rebuild().unwrap();
        let head = w.head();
        let pushed = w.on_origin(&w.branch_c()).unwrap();
        assert_ne!(pushed, w.x);
        assert!(w.git.is_ancestor(&w.x, &pushed).unwrap());
        assert!(w.git.is_ancestor(&pushed, &head).unwrap());
        assert!(w.git.is_ancestor(&w.merged, &head).unwrap());
        // A second run of the rebuild finds the branch already on the merged commit and does nothing.
        w.rebuild().unwrap();
        assert_eq!(w.head(), head);
        assert_eq!(w.on_origin(&w.branch_c()).as_deref(), Some(pushed.as_str()));
    }

    #[test]
    fn a_push_made_before_the_branch_moved_is_adopted_by_the_next_attempt() {
        let w = World::new(Import::Shown);
        let before = w.head();
        // A first attempt pushed the replayed landing, then the branch could not be moved.
        let published = BTreeMap::from([(
            w.x.clone(),
            crate::land::Published {
                branch: w.branch_c(),
                head: w.x.clone(),
            },
        )]);
        let first =
            crate::land::resync_tip_keeping(&w.git, &before, &w.h_b, &w.merged, &published, false)
                .unwrap()
                .unwrap();
        w.git
            .run([
                "push",
                "-q",
                "origin",
                &format!("{}:refs/heads/{}", first.pushes[0].commit, w.branch_c()),
            ])
            .unwrap();
        let pushed = w.on_origin(&w.branch_c()).unwrap();
        assert_ne!(pushed, w.x);

        w.rebuild().unwrap();
        assert_eq!(
            w.on_origin(&w.branch_c()).as_deref(),
            Some(pushed.as_str()),
            "nothing is pushed again"
        );
        assert!(w.git.is_ancestor(&pushed, &w.head()).unwrap());
        assert!(w.git.is_ancestor(&w.x, &w.head()).unwrap());
    }

    #[test]
    fn a_repository_with_no_origin_is_rebuilt_locally_and_pushes_nothing() {
        let w = World::new(Import::Shown);
        let planned = w.plain_tree();
        w.git.run(["remote", "remove", "origin"]).unwrap();
        // Only the missing origin skips the remote work: the cutover is still shown.
        assert!(matches!(
            cutover_state(&w.git, CUTOVER_JOB).unwrap(),
            CutoverState::Shown { .. }
        ));
        assert!(cutover_job_for(&w.git, &w.head()).is_some());

        w.rebuild().unwrap();

        let head = w.head();
        assert_eq!(w.git.tree_of(&head).unwrap(), planned);
        assert_eq!(w.merges_after_merge(), 0);
        assert!(w.git.is_ancestor(&w.merged, &head).unwrap());
        assert!(!w.git.is_ancestor(&w.h_b, &head).unwrap());
        assert!(!w.git.is_ancestor(&w.x, &head).unwrap());
        assert_eq!(w.on_origin(&w.branch_c()).as_deref(), Some(w.x.as_str()));
        assert_eq!(
            w.on_origin(&work_branch(&id(JOB_B))).as_deref(),
            Some(w.h_b.as_str())
        );
        assert_eq!(
            w.bare.rev_parse("refs/heads/main").unwrap().as_deref(),
            Some(w.merged.as_str())
        );
    }

    #[test]
    fn a_config_naming_a_cutover_job_without_a_shown_manifest_keeps_and_pushes_nothing() {
        let w = World::new(Import::Missing);
        // The configuration names the cutover job and the landing record exists; the import does not.
        assert_eq!(
            cutover_job_for(&w.git, &w.head()).as_deref(),
            Some(CUTOVER_JOB)
        );
        assert!(matches!(
            cutover_state(&w.git, CUTOVER_JOB).unwrap(),
            CutoverState::Pending { .. }
        ));
        let planned = w.plain_tree();

        w.rebuild().unwrap();

        let head = w.head();
        assert_eq!(w.git.tree_of(&head).unwrap(), planned);
        assert_eq!(w.merges_after_merge(), 0);
        assert!(!w.git.is_ancestor(&w.x, &head).unwrap());
        assert!(w.git.is_ancestor(&w.merged, &head).unwrap());
        assert_eq!(w.on_origin(&w.branch_c()).as_deref(), Some(w.x.as_str()));
    }

    /// Lands job B on `w` with `athena`'s real check of the work branches as the step before the merge.
    fn land_b(w: &World, ui: &Said) -> (Result<PrReport>, u32) {
        land_checked(
            &w.git,
            &w.state_root(),
            &id(JOB_B),
            &w.h_b,
            &w.c0,
            &w.fp_b,
            &|| w.athena.check_work_pushes(JOB_B, &w.h_b, ui),
        )
    }

    #[test]
    fn a_credential_that_cannot_write_a_stacked_branch_holds_the_landing_before_the_merge() {
        let w = World::unmerged();
        let before = w.head();
        let refs = w.origin_refs();

        // The same dry run, as the same user, is accepted while the credential can write.
        let said = Said::default();
        let allowed = w.athena.check_work_pushes(JOB_B, &w.h_b, &said).unwrap();
        assert!(allowed.is_empty(), "{allowed:?}");
        assert!(said.0.borrow().is_empty(), "{:?}", said.0.borrow());
        assert_eq!(w.origin_refs(), refs, "the dry run wrote nothing");

        // Now origin refuses every push with a 403.
        let dir = tempfile::tempdir().unwrap();
        let marker = w.deny_pushes(dir.path());
        let ui = Said::default();
        let (result, merges) = land_b(&w, &ui);

        let text = format!("{:#}", result.unwrap_err());
        assert!(text.contains(&w.branch_c()), "{text}");
        assert!(text.contains("write permission is missing"), "{text}");
        assert!(text.contains(&format!("athena land {JOB_B}")), "{text}");
        assert!(text.contains("not merged"), "{text}");
        assert_eq!(merges, 0, "the host was never asked to merge");
        assert_eq!(
            World::calls(&marker),
            1,
            "one dry run, for the stacked branch"
        );
        assert_eq!(w.head(), before, "the local branch did not move");
        assert_eq!(w.git.run(["status", "--porcelain"]).unwrap().trim(), "");
        assert_eq!(w.origin_refs(), refs, "nothing was written to origin");
        let link = crate::pr::load_link(&StateDir::new(w.state_root()), &id(JOB_B))
            .unwrap()
            .unwrap();
        assert_eq!(link.state, LinkState::Open);
        assert_eq!(link.merged_commit, None);

        // Once the credential can write, the same landing goes through and the rebuild moves the branch.
        w.allow_pushes();
        let (result, merges) = land_b(&w, &ui);
        let report = result.unwrap();
        assert_eq!(report.link.state, LinkState::Landed);
        assert_eq!(merges, 1);
        let merged = report.link.merged_commit.unwrap();
        w.rebuild_onto(&merged).unwrap();
        assert!(w.git.is_ancestor(&merged, &w.head()).unwrap());
        assert!(w.git.is_ancestor(&w.x, &w.head()).unwrap());
    }

    #[test]
    fn a_permission_refused_push_after_the_merge_leaves_the_branch_and_the_next_run_succeeds() {
        let w = World::new(Import::Shown);
        let before = w.head();
        let refs = w.origin_refs();
        let dir = tempfile::tempdir().unwrap();
        let marker = w.deny_pushes(dir.path());

        // The rebuild `athena land <job>` runs after a merge.
        let err = w.rebuild().unwrap_err();
        let text = format!("{err:#}");
        assert!(text.contains("merged and stays merged"), "{text}");
        assert!(text.contains(&w.branch_c()), "{text}");
        assert!(text.contains("write permission is missing"), "{text}");
        assert!(text.contains(&format!("athena land {JOB_B}")), "{text}");
        assert_eq!(World::calls(&marker), 1, "the push reached receive-pack");
        assert_eq!(w.head(), before, "the local branch stays on its old head");
        assert_eq!(w.git.run(["status", "--porcelain"]).unwrap().trim(), "");
        assert_eq!(w.origin_refs(), refs);

        // With write access back, the same command rebuilds.
        w.allow_pushes();
        w.rebuild().unwrap();
        let head = w.head();
        let pushed = w.on_origin(&w.branch_c()).unwrap();
        assert_ne!(pushed, w.x);
        assert!(w.git.is_ancestor(&w.x, &pushed).unwrap(), "a fast-forward");
        assert!(w.git.is_ancestor(&pushed, &head).unwrap());
        assert!(w.git.is_ancestor(&w.merged, &head).unwrap());
    }

    #[test]
    fn a_push_already_made_is_adopted_while_pushing_is_refused() {
        // A guard of the rebuild that exists before this check: pushes made by an earlier attempt are
        // adopted, so a rerun needs no write access when nothing is left to push.
        let w = World::new(Import::Shown);
        let published = BTreeMap::from([(
            w.x.clone(),
            crate::land::Published {
                branch: w.branch_c(),
                head: w.x.clone(),
            },
        )]);
        let first = crate::land::resync_tip_keeping(
            &w.git,
            &w.head(),
            &w.h_b,
            &w.merged,
            &published,
            false,
        )
        .unwrap()
        .unwrap();
        w.git
            .run([
                "push",
                "-q",
                "origin",
                &format!("{}:refs/heads/{}", first.pushes[0].commit, w.branch_c()),
            ])
            .unwrap();
        let pushed = w.on_origin(&w.branch_c()).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let marker = w.deny_pushes(dir.path());

        w.rebuild().unwrap();

        assert_eq!(World::calls(&marker), 0, "nothing was pushed again");
        assert_eq!(w.on_origin(&w.branch_c()).as_deref(), Some(pushed.as_str()));
        assert!(w.git.is_ancestor(&pushed, &w.head()).unwrap());
        assert!(w.git.is_ancestor(&w.merged, &w.head()).unwrap());
    }

    #[test]
    fn a_writable_origin_passes_the_work_push_check_and_the_landing_completes() {
        let w = World::unmerged();
        let refs = w.origin_refs();
        let ui = Said::default();

        let (result, merges) = land_b(&w, &ui);

        let report = result.unwrap();
        assert_eq!(report.link.state, LinkState::Landed);
        assert_eq!(merges, 1);
        assert!(report.warnings.is_empty(), "{:?}", report.warnings);
        assert!(ui.0.borrow().is_empty(), "{:?}", ui.0.borrow());
        let merged = report.link.merged_commit.unwrap();
        // The merge moved main and the records branch; the work branches are as they were.
        assert_ne!(w.origin_refs(), refs);
        assert_eq!(w.on_origin(&w.branch_c()).as_deref(), Some(w.x.as_str()));
        assert_eq!(
            w.on_origin(&work_branch(&id(JOB_B))).as_deref(),
            Some(w.h_b.as_str())
        );
        w.rebuild_onto(&merged).unwrap();
        assert!(w.git.is_ancestor(&merged, &w.head()).unwrap());
    }

    #[test]
    fn a_check_that_cannot_tell_is_a_warning_and_the_landing_goes_on() {
        let w = World::unmerged();
        let dir = tempfile::tempdir().unwrap();
        // The first call to receive-pack, the dry run, fails with a network error; later calls are git's own.
        let marker = w.fail_first_push(dir.path());
        let ui = Said::default();

        let (result, merges) = land_b(&w, &ui);

        let report = result.unwrap();
        assert_eq!(report.link.state, LinkState::Landed);
        assert_eq!(merges, 1);
        assert_eq!(report.warnings.len(), 1, "{:?}", report.warnings);
        let warning = &report.warnings[0];
        assert!(warning.contains(&w.branch_c()), "{warning}");
        assert!(warning.contains("could not be checked"), "{warning}");
        assert!(
            World::calls(&marker) >= 2,
            "the probe, then the host's pushes"
        );
    }

    #[test]
    fn a_repository_with_no_origin_checks_nothing() {
        let w = World::unmerged();
        w.git.run(["remote", "remove", "origin"]).unwrap();
        let refs = w.origin_refs();
        let ui = Said::default();

        let warnings = w.athena.check_work_pushes(JOB_B, &w.h_b, &ui).unwrap();

        assert!(warnings.is_empty(), "{warnings:?}");
        assert!(ui.0.borrow().is_empty(), "{:?}", ui.0.borrow());
        assert_eq!(w.origin_refs(), refs);
    }

    #[test]
    fn gits_own_error_for_a_missing_receive_pack_is_not_a_permission_refusal() {
        let w = World::unmerged();
        w.git
            .run([
                "config",
                "remote.origin.receivepack",
                "/nonexistent/receive-pack",
            ])
            .unwrap();
        let spec = format!("{}:refs/heads/{}", w.x, w.branch_c());
        let exit = w
            .git
            .exit(["push", "--dry-run", "origin", &spec], None, &[])
            .unwrap();
        assert_ne!(exit.code, Some(0));
        assert!(!exit.stderr.trim().is_empty());
        assert!(
            !crate::land::is_permission_refusal(&exit.stderr),
            "{}",
            exit.stderr
        );
        // So the check lets the landing go on, with a warning.
        let ui = Said::default();
        let warnings = w.athena.check_work_pushes(JOB_B, &w.h_b, &ui).unwrap();
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(
            warnings[0].contains("could not be checked"),
            "{}",
            warnings[0]
        );
    }
}
