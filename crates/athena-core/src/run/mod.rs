//! `athena go`: dispatch, produce, verify independently, and land (design §2.3, §3.4, §7).

use crate::admission::{AdmissionInput, Changed, admit, is_governance, plan_findings};
use crate::capability::{Capability, ChangeList, JobConfig};
use crate::chain::latest_landed_job;
use crate::checks::{CheckContext, run_check};
use crate::commits::{NewFile, Refusal, message};
use crate::invocation::InvocationFacts;
use crate::land::{Dispatched, Plan, plan};
use crate::pin::{is_full_sha, mount};
use crate::reading::{
    BinaryChecker, NO_HISTORY_REASON, Proposal, ReadingChecker, ReplayCheckers, ReplayRun,
    ReserveStage, SCOPE_REASON_PREFIX, TreeRetrySeed, describe_scope_differences, earlier_misread,
    planning_resume_seed, replay, replay_cases, replay_declaration_of, replay_limit_percent,
    resumable_job, retried_job, retry_findings, scope_differences, stopped_as_misread,
    touches_reading_rules, tree_retry_seed,
};
use crate::scoring::{self, Happened, score, totals};
use crate::state::{NoStages, ResumeMark, ResumeStage, Stage, StageSink};
use crate::store::{JobRecords, JobState, Records};
use crate::verify::{
    MAP_PATH, VerdictInputs, Verified, VerifierFailure, judge_with_tree, mark_pre_existing,
    verified,
};
use crate::{Athena, Ui};
use anyhow::{Context, Result, bail};
use athena_agent::env::{EnvSpec, Side};
use athena_agent::policy::Policy;
use athena_context::briefs::{
    AcceptedReading, CandidateView, CheckResultView, CheckView, CriticInputs, DeliverableFact,
    EarlierRound, PlanRevision, PlannerInputs, ProducerInputs, REPLAY_BRIEF_MAX_LISTED, ReplayView,
    RetryFindings, RetrySeed, VerifierInputs, VerifierPlan, critic_brief, evidence_placeholder,
    planner_brief, producer_brief_with_evidence, producer_prompt_with_governing,
    producer_prompt_with_plan, render_plan_section, verifier_brief_with_evidence,
};
use athena_context::outputs::{
    CriticOutput, CritiqueVerdictOutput, DeliverableActionOutput, DependentKindOutput, PlanOutput,
    ProducerOutput, SeverityOutput, VerdictOutput, critic_schema, plan_schema, producer_schema,
    verdict_schema,
};
use athena_context::{
    CONTRACT, CRITIC_FRAME, Component, PLANNER_FRAME, PRODUCER_FRAME, VERIFIER_FRAME, compose,
};
use athena_data::records::{
    AcceptedBy, AnyRecord, Baseline, Build, Candidate, Caps, ChangeEntry, ChangeStatus, CheckRun,
    CriterionKind, Critique, CritiqueVerdict, DeliverableAction, Demonstration, DependentKind,
    Finding, FindingSource, Invocation, InvocationOutcome, Job, JobKind, JobPlan, NoChange,
    Outcome, OutcomeState, Owner, PinnedRepo, PlanDecision, PlanDependent, PlanFile, PlanRisk,
    PolicyViolation, ProducerReport, Reading, RejectedOption, Replay, ReportedCheck,
    ReportedCriterion, Revision, Role, Score, Severity, Totals, Verdict, Verification,
};
use athena_data::{JobId, sha256_hex};
use athena_gate::redact::Redactor;
use athena_git::MergeReport;
use athena_git::attrs::fingerprint;
use athena_git::index::{IndexEdit, TempIndex};
use athena_git::snapshot::{Snapshot, SnapshotRepo};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

mod candidate;
mod checks;
mod close;
mod format;
mod pin;
mod planning;
mod producer;
mod records_criteria;
mod send_back;
mod verification;

use candidate::Admitted;
use checks::{LoopWork, SnapExec, baseline_for};
use producer::{Flow, Reported};
use records_criteria::{RecordsLoop, RecordsRun, append_records_problems};
use verification::Checked;

/// The seam that lets another crate's tests choose the program a planned demonstration runs; see
/// `checks::demo_seam`. Only a `test-support` build has it.
#[cfg(feature = "test-support")]
pub use checks::demo_seam::{Guard as DemoRunnerGuard, install as install_demo_runner};
pub use close::{build_text, closing_subject};
/// The seam that lets another crate's tests choose the program a real-records run starts; see
/// `records_criteria::argv_seam`. Only a `test-support` build has it.
#[cfg(feature = "test-support")]
pub use records_criteria::argv_seam::{
    Guard as RecordsRunnerGuard, install as install_records_runner,
};
pub(crate) use send_back::{
    CheckFailure, append_check_failures, append_mirror_drift, append_missing_changelog,
    left_to_athena, send_back_text, send_back_text_full, send_back_text_scoped,
    send_back_text_with_replay, unmet_criteria,
};

/// How `go` ended.
#[derive(Debug, Clone)]
pub enum GoResult {
    /// Athena read the request, and the reading needs accepting: a queued request read for the first
    /// time, or a reading made again because the configuration changed since it.
    ///
    /// A reading stays valid across a configuration change unless the change bears on a reading: it is
    /// judged by [`athena_data::config::Config::reading_inputs`] (every `athena.toml` setting but
    /// `[parallel]` and `[landing]`, compared as parsed values) and by the bytes of `defaults.toml`
    /// (D38). When a relevant change forces a new reading, a caller that accepts by flag
    /// ([`AcceptedBy::Flag`], which `athena drain` uses) accepts it at once and runs the job if it has the
    /// same scope as the reading it replaces ([`crate::reading::same_scope`]: capability, class of work
    /// and acceptance criteria; the reader's guessed deliverable list is ignored, D225). A reading whose
    /// scope changed is returned here for the user to accept (a line names what differed), as is any
    /// reread for [`AcceptedBy::User`].
    Reread(Box<Proposal>),
    /// The job reached a terminal state, or `blocked`.
    Finished(Box<Finished>),
}

/// A job that reached a terminal state (or `blocked`).
#[derive(Debug, Clone)]
pub struct Finished {
    pub job: JobId,
    pub state: OutcomeState,
    pub reason: String,
    pub reading: Reading,
    pub prediction_commit: Option<String>,
    pub closing_commit: String,
    pub landed_commit: Option<String>,
    pub totals: Option<Totals>,
    pub score: Option<Score>,
    pub verification: Option<Verification>,
}

/// Everything a dispatched job accumulates before its closing commit.
struct Closing {
    files: Vec<NewFile>,
    new_invocations: Vec<Invocation>,
    candidate: Option<Candidate>,
    verification: Option<Verification>,
    /// Set only on a final verdict of pass.
    verified: Option<Verified>,
    happened: Happened,
    /// The plans of a planned job, one per critic round (each reviewed plan, not only the accepted one),
    /// written with the invocations.
    plans: Vec<JobPlan>,
    /// The critiques of those plans.
    critiques: Vec<Critique>,
    /// The checks run on the base commit before the producer. Recorded only.
    baseline: Option<Baseline>,
    /// The earlier job whose kept candidate this job resumed from; its resume mark is spent when this job closes.
    consumed_resume: Option<JobId>,
}

/// A built candidate on its way through the checks and the verifier: what [`Athena::check_and_verify`] takes
/// from the producer half, or from a resume.
struct Built {
    /// The base (prediction) commit.
    base: String,
    /// The candidate commit, on `base`.
    commit: String,
    /// The candidate's fingerprint against `base`.
    fingerprint: String,
    /// The sequence number the next invocation gets.
    seq: u32,
    report_gaps: Vec<String>,
    left_criteria: Vec<String>,
    /// The check results of an earlier run on this very candidate: the checks do not run again.
    recorded_checks: Option<Vec<CheckRun>>,
    /// The last replay the producer's loop measured, which the verification hold reuses when it covers the
    /// same candidate tree and the same accepted readings. `None` for a resumed candidate and for a job whose
    /// loop did not measure.
    loop_replay: Option<LoopReplay>,
    /// Athena's runs of the real-records criteria on the producer's last report, in their stored form, for the
    /// verifier's brief. Empty for a resumed candidate (no producer pass ran) and for a job with no such criterion.
    records_runs: Vec<RecordsRun>,
}

/// A replay of the newest accepted readings that the producer's loop measured while the producer could still
/// act on it (see [`Athena::loop_replay`]), with what the loop's send-back and the verification hold need.
///
/// Root cause it answers: nothing made the producer measure a new or tightened refusal rule against past
/// accepted readings while it worked. The replay ran once, after the producer finished, as a hold at
/// verification, so a rule that newly refused too many past readings was found only after the work was done.
#[derive(Debug, Clone)]
struct LoopReplay {
    /// The tree of the candidate commit the loop measured.
    tree: String,
    /// The accepted readings it replayed, newest first.
    cases: Vec<JobId>,
    /// The measurement. Never a `no replay` run: those are not kept.
    run: ReplayRun,
    /// What the send-back shows of the measurement.
    view: ReplayView,
    /// The limit in whole percent that applied.
    limit: usize,
}

impl LoopReplay {
    /// Whether this measurement stands for a candidate with `tree` replayed over `cases`: it was measured, and
    /// the tree and the readings are the same. Anything else is measured again.
    fn covers(&self, tree: &str, cases: &[JobId]) -> bool {
        self.run.no_replay.is_none() && self.tree == tree && self.cases == cases
    }
}

/// A stopped job's kept candidate that a retry resumes from.
struct ResumeSeed {
    job: JobId,
    mark: ResumeMark,
    /// True for a stale job's candidate: it is merged (three-way) onto the branch tip and the merged tree is
    /// checked and verified, instead of its changed files being copied over the new base.
    merge: bool,
}

/// The candidate a stale job kept, with the commit of the branch that stands in for its base.
struct StaleKept {
    id: JobId,
    candidate: Candidate,
    /// The candidate's commit.
    commit: String,
    /// The recorded base, or the commit of the branch with its tree after a landing rebuild.
    base: String,
}

/// What a retry of a stale job does with the candidate that job kept.
enum StaleSeed {
    /// The candidate merges cleanly onto the branch tip: it is re-checked and re-verified there, with no
    /// planner or producer run.
    Merge(Box<ResumeSeed>),
    /// The candidate conflicts with the tip: a producer run starts from git's conflicted merge.
    Conflict(StaleConflict),
}

/// A stale job's candidate that conflicts with the branch tip, and what the producer run that resolves it
/// starts from.
struct StaleConflict {
    job: JobId,
    /// The paths git reported as conflicted.
    paths: Vec<String>,
    /// A commit holding git's conflicted merge tree, which seeds the producer's working directory.
    seed_commit: String,
    /// The blocker and major findings of the stale job's verification, redacted.
    must_address: Vec<String>,
}

/// Whether `text` holds a conflict: a line that starts with the opening marker `<<<<<<< ` and a later line
/// that starts with the closing marker `>>>>>>> `. A Markdown underline made of `=` characters is not one, and
/// neither is empty text (a file that is absent or empty).
fn has_conflict_markers(text: &str) -> bool {
    let mut open = false;
    for line in text.lines() {
        if line.starts_with("<<<<<<< ") {
            open = true;
        } else if open && line.starts_with(">>>>>>> ") {
            return true;
        }
    }
    false
}

/// Whether an accepted reading has a Behavior criterion that asks for a failing run without the fix, such as
/// "a test fails without the fix" or "the new tests fail on the base". Such a job is planned even when judged
/// easy, because only a planned demonstration is run by Athena and shown to the verifier; a criterion the
/// verifier cannot observe is otherwise left to the producer's word.
///
/// The text is lowercased and every run of other characters becomes one space, so quotes, punctuation and
/// case do not matter. A criterion matches when it has a word starting `fail` (fail, fails, failing, failed)
/// and one of: `without the fix`, `without the change`, `without the mechanism`, `without the patch`,
/// `without it`, `before the fix`, `on the base`, or `without` right after that word. Content criteria
/// never match, nor does a `fail` word alone ("the build never fails").
fn asks_for_fails_without_run(reading: &Reading) -> bool {
    reading
        .acceptance_criteria
        .iter()
        .filter(|c| c.kind == CriterionKind::Behavior)
        .any(|c| asks_for_failing_run_without_the_fix(&c.text))
}

/// Whether `text` names a failing run without the fix; the wording rules are on [`asks_for_fails_without_run`].
fn asks_for_failing_run_without_the_fix(text: &str) -> bool {
    let lower = text.to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let normalized = format!(" {} ", words.join(" "));
    let fail_words: Vec<usize> = (0..words.len())
        .filter(|&i| words[i].starts_with("fail"))
        .collect();
    if fail_words.is_empty() {
        return false;
    }
    const ANCHORS: [&str; 7] = [
        " without the fix ",
        " without the change ",
        " without the mechanism ",
        " without the patch ",
        " without it ",
        " before the fix ",
        " on the base ",
    ];
    ANCHORS.iter().any(|a| normalized.contains(a))
        || fail_words
            .iter()
            .any(|&i| words.get(i + 1) == Some(&"without"))
}

impl Closing {
    fn new() -> Closing {
        Closing {
            consumed_resume: None,
            baseline: None,
            plans: Vec::new(),
            critiques: Vec::new(),
            files: Vec::new(),
            new_invocations: Vec::new(),
            candidate: None,
            verification: None,
            verified: None,
            happened: Happened::default(),
        }
    }
}

fn change_status(status: char) -> ChangeStatus {
    match status {
        'A' => ChangeStatus::Added,
        'D' => ChangeStatus::Deleted,
        'T' => ChangeStatus::TypeChanged,
        _ => ChangeStatus::Modified,
    }
}

/// What the verifier brief shows of a replay record and of what the reading declares about it. The declared
/// share and its reason are read from the reading by the same function the gate uses, so the verifier sees
/// the share that was applied. A share above 25% with no reason is shown as unsupported, and the 10% limit
/// applied to it.
fn replay_view(replay: &Replay, reading: &Reading) -> ReplayView {
    let declaration = replay_declaration_of(reading);
    ReplayView {
        total: replay.total as usize,
        newly_refused: replay
            .newly_refused
            .iter()
            .map(|r| (r.job.as_str().to_string(), r.reason.clone()))
            .collect(),
        held: replay.held,
        declared: declaration.effective_share(),
        reason: declaration
            .effective_share()
            .and(declaration.reason.clone()),
        unsupported: declaration.unsupported_share(),
        no_replay: replay.no_replay.clone(),
    }
}

/// The findings on a plan: Athena's own (minor ones only, here) first, then the critic's. A soundness finding
/// is an ordinary finding of the critic, with its own severity.
fn critic_findings(athena_findings: Vec<Finding>, critic: &CriticOutput) -> Vec<Finding> {
    let mut findings = athena_findings;
    findings.extend(critic.findings.iter().map(|f| Finding {
        severity: match f.severity {
            SeverityOutput::Blocker => Severity::Blocker,
            SeverityOutput::Major => Severity::Major,
            SeverityOutput::Minor => Severity::Minor,
            SeverityOutput::Nit => Severity::Nit,
        },
        summary: f.summary.clone(),
        evidence: format!("{} Fix: {}", f.evidence.trim(), f.fix.trim()),
        location: Some(f.location.clone()),
        source: FindingSource::Critic,
    }));
    findings
}

/// The plan's verdict: the critic's own, except that an accept with a blocker or major finding on the plan
/// (from either source) becomes revise.
fn plan_verdict(agent_verdict: CritiqueVerdict, findings: &[Finding]) -> CritiqueVerdict {
    if agent_verdict == CritiqueVerdict::Accept
        && findings
            .iter()
            .any(|f| matches!(f.severity, Severity::Blocker | Severity::Major))
    {
        CritiqueVerdict::Revise
    } else {
        agent_verdict
    }
}

/// Runs `command` to the end, killing it after `timeout`. An error says how it ended when it did not succeed.
fn run_bounded(
    command: &mut std::process::Command,
    timeout: std::time::Duration,
) -> std::result::Result<(), String> {
    let mut child =
        athena_agent::procs::retry_busy(|| command.spawn()).map_err(|e| e.to_string())?;
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(()),
            Ok(Some(status)) => return Err(format!("it exited with {status}")),
            Ok(None) if started.elapsed() >= timeout => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("it ran past {}s", timeout.as_secs()));
            }
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(200)),
            Err(e) => return Err(e.to_string()),
        }
    }
}

fn short(id: &str) -> &str {
    &id[..id.len().min(12)]
}

/// The commit that added a path, searching back from `rev`.
pub fn introducing_commit(athena: &Athena, rev: &str, path: &str) -> Result<Option<String>> {
    let out = athena
        .git
        .run(["log", "--format=%H", "--diff-filter=A", rev, "--", path])?;
    if let Some(found) = out.lines().last() {
        return Ok(Some(found.to_string()));
    }
    // After the cutover (D111) a record is on the records branch, not on the work branch.
    if rev == "HEAD"
        && athena
            .git
            .rev_parse(athena_git::records_branch::RECORDS_REF)?
            .is_some()
    {
        let out = athena.git.run([
            "log",
            "--format=%H",
            "--diff-filter=A",
            athena_git::records_branch::RECORDS_REF,
            "--",
            path,
        ])?;
        return Ok(out.lines().last().map(str::to_string));
    }
    Ok(None)
}

impl Athena {
    /// The branch tip, read once any landing rebuild in progress is finished.
    ///
    /// A landing rebuild (`resync_onto_merge`) holds the repository lock from before it reads the tip until
    /// the branch has moved. A dispatch that starts during it waits for the lock, then reads the new tip,
    /// so its evidence snapshot and the job's recorded base come from the rebuilt branch.
    ///
    /// The lock is taken for this read only and dropped at once: the records commit, the landing and the
    /// retry of a blocked landing take it again later in the same run, and a second hold by one process
    /// would never end. So the lock orders the read and nothing more; a rebuild that starts after it is
    /// covered by `land::equivalent_base`, which is safe because the rebuilt commits have equal trees.
    fn tip_after_rebuild(&self) -> Result<String> {
        let _lock = self.state.lock_repository()?;
        self.head()
    }

    /// `athena go`: runs a proposed job to its terminal state, or retries the landing of a blocked one.
    ///
    /// A job that ends `rejected` or `failed` is introspected at once, with no request from the user. The
    /// introspection never changes the result and never blocks `go` (`defaults-loop.md` section 3.1).
    pub fn go(&self, job_ref: &str, accepted_by: AcceptedBy, ui: &dyn Ui) -> Result<GoResult> {
        self.go_with_stages(job_ref, accepted_by, ui, &NoStages)
    }

    /// [`go`](Athena::go), reporting each stage the run enters to `stages`: the producer (again on each
    /// send-back), the checks, the verifier, and the landing of a blocked job.
    pub fn go_with_stages(
        &self,
        job_ref: &str,
        accepted_by: AcceptedBy,
        ui: &dyn Ui,
        stages: &dyn StageSink,
    ) -> Result<GoResult> {
        let result = self.go_job(job_ref, accepted_by, ui, stages)?;
        if let GoResult::Finished(finished) = &result {
            if matches!(
                finished.state,
                OutcomeState::Rejected | OutcomeState::Failed
            ) {
                self.introspect_job(&finished.job, ui);
            }
            // The steward runs beside the main flow: this only counts the task and may start it.
            self.note_finished(finished.state, ui);
            // The line watcher records a flag or a pause for the line; it never changes the result.
            self.watch_line(&finished.job, ui);
            // A misread verdict is not the end of the request: it is read again once, as a retry job
            // (`read_again_after_misread`), after this job's closing commit and hooks.
            if finished.state == OutcomeState::Failed {
                return self.read_again_after_misread(finished.clone(), accepted_by, ui, stages);
            }
        }
        Ok(result)
    }

    fn go_job(
        &self,
        job_ref: &str,
        accepted_by: AcceptedBy,
        ui: &dyn Ui,
        stages: &dyn StageSink,
    ) -> Result<GoResult> {
        self.refuse_if_stopped()?;
        self.state.registry().reap();
        let head = self.tip_after_rebuild()?;
        let records = Records::current(&self.git, &head)?;
        let id = records.resolve(job_ref)?;
        // A structural pass whose file is back under every limit is retired, not read or dispatched.
        self.retire_clean_structural_pass(&head, &records, &id, ui)?;
        let Some(_job_lock) = self.state.try_lock_job(&id)? else {
            bail!("job {id} is already running in another athena process");
        };
        let job = records.jobs.get(id.as_str()).expect("resolved").clone();
        match job.state() {
            JobState::Queued => {
                self.refuse_expired_login(ui)?;
                self.read_queued(&job, ui)
                    .map(|p| GoResult::Reread(Box::new(p)))
            }
            JobState::Blocked => {
                stages.enter(&id, Stage::Landing);
                self.retry_landing(&records, &job, ui)
                    .map(|f| GoResult::Finished(Box::new(f)))
            }
            JobState::Proposed => match job.latest_reading() {
                Some(reading) if reading.capability.is_some() => self.dispatch(
                    &head,
                    &records,
                    &job,
                    reading.clone(),
                    accepted_by,
                    Outputs { ui, stages },
                ),
                Some(_) => unreachable!("a reading without a capability is declined"),
                // The first read gave no reading (the reader failed): read it again, as for a queued job.
                None => {
                    self.refuse_expired_login(ui)?;
                    self.read_unread(&job, ui)
                        .map(|p| GoResult::Reread(Box::new(p)))
                }
            },
            JobState::Declined => bail!(
                "job {id} was declined: {}. Correct it with `athena correct {id} \"<line>\"`, or `athena close {id} --why \"...\"`",
                job.latest_reading()
                    .and_then(|r| r.decline_reason.clone())
                    .unwrap_or_default()
            ),
            JobState::Dispatched => {
                if self.running(id.as_str()) {
                    bail!("job {id} is running");
                }
                match crate::disk::read_any_hold(&self.state, &id) {
                    Some(crate::disk::AnyHold::Disk(low)) => bail!(
                        "job {id} is held: {}. A drain resumes it from its kept candidate once space is free; `athena retry {id}` does the same by hand, or `athena close {id} --why \"...\"` records what happened",
                        low.text()
                    ),
                    Some(crate::disk::AnyHold::SlotWait(wait)) => bail!(
                        "job {id} is held: {}. A drain resumes it when a build slot is free (from its kept candidate if it has one, from the start if not); `athena retry {id}` does the same by hand, or `athena close {id} --why \"...\"` records what happened",
                        wait.text()
                    ),
                    Some(crate::disk::AnyHold::Login(login)) => bail!(
                        "job {id} is held: {}. Re-authenticate, then a drain resumes it (from its kept candidate if it has one, from the start if not); `athena retry {id}` does the same by hand, or `athena close {id} --why \"...\"` records what happened",
                        login.text()
                    ),
                    None => {}
                }
                bail!(
                    "job {id} was interrupted: its process died before it closed. `athena retry {id}` reads it again to resume, or `athena close {id} --why \"...\"` records what happened"
                )
            }
            JobState::Closed(state) => bail!("job {id} is already closed ({})", state.as_str()),
        }
    }

    /// Refuses to start the reader when the agent login has already expired and cannot renew itself
    /// ([`Athena::login_gate`] with no time to run). The job keeps its state and no marker is written: a later
    /// drain asks again. Prints the `held` line and returns the [`LoginExpired`](crate::disk::LoginExpired) hold.
    pub fn refuse_expired_login(&self, ui: &dyn Ui) -> Result<()> {
        match self.login_gate(Duration::ZERO) {
            None => Ok(()),
            Some(expired) => {
                ui.line(&format!("held       {}", expired.text()));
                Err(expired.into())
            }
        }
    }

    /// The seed for a producer retry that starts from a rejected candidate, or `None` when the retry starts
    /// from the base. The request must be "try again on <job>" for a job that
    /// [`qualifies_for_tree_retry`](crate::reading::qualifies_for_tree_retry) (unmet content criteria, or
    /// blocking findings that cite only documentation files); the rejected candidate must
    /// still be in the repository; and the files agents see at `head` must be those the rejected job's base
    /// had (only `records/` differs), so that starting from the old candidate cannot undo later work.
    fn tree_seed(
        &self,
        records: &Records,
        request: &str,
        redactor: &Redactor,
        head: &str,
    ) -> Result<Option<TreeRetrySeed>> {
        let Some(seed) = tree_retry_seed(records, request, redactor)? else {
            return Ok(None);
        };
        if self.git.rev_parse(&seed.candidate_commit)?.is_none()
            || self.git.rev_parse(&seed.base_commit)?.is_none()
        {
            return Ok(None);
        }
        let changed = self.git.diff_tree(&seed.base_commit, head)?;
        if changed.iter().any(|c| !c.path.starts_with("records/")) {
            return Ok(None);
        }
        Ok(Some(seed))
    }

    /// The kept candidate of a stopped job that a retry resumes from. The request must be "try again on <job>"
    /// for a job that failed for an environment cause or was interrupted
    /// ([`resumable_job`]); its resume mark must exist, and the candidate and base commits must still be in
    /// the repository; and the files agents see at `head` must be those the job's base had (only `records/`
    /// differs), so that resuming cannot undo later work. Otherwise `None`: the retry plans and produces.
    fn resume_seed(
        &self,
        records: &Records,
        request: &str,
        head: &str,
    ) -> Result<Option<ResumeSeed>> {
        let Some(job) = resumable_job(records, request, &|j| self.running(j)) else {
            return Ok(None);
        };
        let Some(mark) = self.state.read_resume(&job) else {
            return Ok(None);
        };
        let Some(commit) = mark.candidate.candidate_commit.clone() else {
            return Ok(None);
        };
        if !mark.candidate.violations.is_empty()
            || self.git.rev_parse(&commit)?.is_none()
            || self.git.rev_parse(&mark.base_commit)?.is_none()
        {
            return Ok(None);
        }
        let changed = self.git.diff_tree(&mark.base_commit, head)?;
        if changed.iter().any(|c| !c.path.starts_with("records/")) {
            return Ok(None);
        }
        Ok(Some(ResumeSeed {
            job,
            mark,
            merge: false,
        }))
    }

    /// The kept candidate of the stale job `request` retries, when a retry can merge it: the request must be
    /// "try again on <job>" for a job closed `stale`, with a candidate that has a commit and no violations;
    /// the candidate commit and its base must still be in the repository, and the base must be an ancestor
    /// of `head` or have an equal-tree commit on `head`'s branch (`land::equivalent_base`, the lookup
    /// `land::plan` makes). `StaleKept::base` is that commit. Otherwise `None`.
    fn stale_kept(
        &self,
        records: &Records,
        request: &str,
        head: &str,
    ) -> Result<Option<StaleKept>> {
        let Some(id) = retried_job(records, request) else {
            return Ok(None);
        };
        let Some(job) = records.jobs.get(id.as_str()) else {
            return Ok(None);
        };
        if job.state() != JobState::Closed(OutcomeState::Stale) {
            return Ok(None);
        }
        let Some(candidate) = job.candidate.as_ref().filter(|c| c.violations.is_empty()) else {
            return Ok(None);
        };
        let Some(commit) = candidate.candidate_commit.clone() else {
            return Ok(None);
        };
        let base = candidate.base_commit.clone();
        if self.git.rev_parse(&commit)?.is_none() || self.git.rev_parse(&base)?.is_none() {
            return Ok(None);
        }
        // The base itself, or, after a landing rebuild, the commit of the branch that has its tree: the
        // same lookup `land::plan` makes. It is the merge base and the mark's base from here on.
        let Some(base) = crate::land::equivalent_base(&self.git, &base, head)? else {
            return Ok(None);
        };
        Ok(Some(StaleKept {
            id,
            candidate: candidate.clone(),
            commit,
            base,
        }))
    }

    /// The files a retry of the stale job `job` would carry, and the governed files the branch changed since
    /// the job's base: `Some` exactly when a retry merges the job's kept candidate onto the tip (see
    /// [`Athena::stale_seed`]), `None` when the job is not stale or has nothing to merge. Read-only. The
    /// drain asks it to decide whether to retry a stale job and what to say about it; the retry itself is
    /// `retry` and `go`, as by hand.
    pub fn stale_changes(&self, job: &str) -> Result<Option<crate::land::StaleChanges>> {
        let head = self.head()?;
        let records = Records::current(&self.git, &head)?;
        let Some(kept) = self.stale_kept(&records, &format!("try again on {job}"), &head)? else {
            return Ok(None);
        };
        let candidate: BTreeSet<String> = kept
            .candidate
            .changes
            .iter()
            .map(|change| change.path.clone())
            .collect();
        let main = crate::land::governed_changes_since(&self.git, &kept.base, &head)?;
        Ok(Some(crate::land::StaleChanges {
            candidate: candidate.into_iter().collect(),
            main,
        }))
    }

    /// What a retry of a stale job does with its kept candidate (see [`Athena::stale_kept`] for when it has
    /// one). The candidate is merged onto `head` (a three-way merge from that base): a clean merge is
    /// [`StaleSeed::Merge`], a conflict is [`StaleSeed::Conflict`] with git's conflicted tree as the seed.
    /// Otherwise `None`: the retry starts from the base, as any retry does. The job's resume mark is not
    /// used: a job that goes stale has none, so the candidate is read from the job's `candidate` record.
    fn stale_seed(
        &self,
        records: &Records,
        request: &str,
        redactor: &Redactor,
        head: &str,
    ) -> Result<Option<StaleSeed>> {
        let Some(StaleKept {
            id,
            candidate,
            commit,
            base,
        }) = self.stale_kept(records, request, head)?
        else {
            return Ok(None);
        };
        match self.git.merge_tree_report(&base, head, &commit)? {
            MergeReport::Clean(_) => Ok(Some(StaleSeed::Merge(Box::new(ResumeSeed {
                job: id,
                mark: ResumeMark {
                    stage: ResumeStage::Checks,
                    base_commit: base,
                    candidate,
                    check_runs: Vec::new(),
                    report_gaps: Vec::new(),
                    left_criteria: Vec::new(),
                },
                merge: true,
            })))),
            MergeReport::Conflicted { tree, paths } => {
                let seed_commit = self.git.commit_tree(
                    &tree,
                    &[head],
                    &format!(
                        "Conflicted merge of the candidate of job {id}\n\nNot on any branch; it seeds the producer of a retry.\n"
                    ),
                    false,
                )?;
                let must_address = retry_findings(records, request, redactor)?
                    .map(|(_, findings)| findings)
                    .unwrap_or_default();
                Ok(Some(StaleSeed::Conflict(StaleConflict {
                    job: id,
                    paths,
                    seed_commit,
                    must_address,
                })))
            }
        }
    }

    /// Resumes a stopped job's kept candidate in this job, with no planner and no producer run. The candidate's
    /// changes are applied again to this job's base, so the verifier's diff and the landing carry no records
    /// noise from the older base. Admission runs again on it. At the stage `Verifier` the check results
    /// of the earlier job are used, when the rebuilt candidate has the fingerprint the checks ran on; at any
    /// other stage, or when it differs, the checks run.
    ///
    /// For a stale job's candidate (`seed.merge`) the candidate is not copied but merged: the tree is the
    /// three-way merge of this job's base and the old candidate, from the old candidate's base, so a file both
    /// the branch and the candidate changed keeps both changes. The change list is the merged tree's against
    /// this job's base, and the checks always run on it. A merge that conflicts here, or that leaves the tree
    /// equal to the base (the branch already holds the changes), fails the job before any check.
    fn resume_candidate(
        &self,
        ctx: &RunContext<'_>,
        accepted: &AcceptedReading,
        seed: ResumeSeed,
        mut closing: Closing,
    ) -> Result<Closing> {
        let id = ctx.id().clone();
        let p = ctx.prediction.clone();
        let ResumeSeed {
            job: old_job,
            mark,
            merge,
        } = seed;
        let old_commit = mark
            .candidate
            .candidate_commit
            .clone()
            .context("the resume mark has no candidate commit")?;
        // A stale job's candidate is merged onto the branch tip (a three-way merge from the candidate's own
        // base), so the tip's changes to a file the candidate also changed are kept. The merged tree is the
        // candidate this job checks and verifies, and what is verified is what lands.
        let merged_tree = if merge {
            let Some(tree) = self.git.merge_tree(&mark.base_commit, &p, &old_commit)? else {
                closing.happened = self.failure(
                    ctx,
                    &format!(
                        "the kept candidate of job {old_job} no longer merges cleanly onto the branch tip"
                    ),
                );
                return Ok(closing);
            };
            if tree == self.git.tree_of(&p)? {
                closing.happened = self.failure(
                    ctx,
                    &format!(
                        "the branch already holds the candidate's changes of job {old_job}; nothing is left to land"
                    ),
                );
                return Ok(closing);
            }
            ctx.ui.line(&format!(
                "merge      job {old_job} went stale; its kept candidate merges cleanly onto the branch tip, and the merged tree is checked and verified, with no planner or producer run"
            ));
            Some(tree)
        } else {
            ctx.ui.line(&format!(
                "resume     job {old_job} kept its candidate; resuming it at the {} stage, with no planner or producer run",
                match mark.stage {
                    ResumeStage::Checks => "checks",
                    ResumeStage::Verifier => "verifier",
                }
            ));
            None
        };
        let changes = match &merged_tree {
            Some(tree) => self.git.diff_tree(&p, tree)?,
            None => self.git.diff_tree(&mark.base_commit, &old_commit)?,
        };
        let new_blobs: Vec<String> = changes
            .iter()
            .filter(|c| c.status != 'D')
            .map(|c| c.new_oid.clone())
            .collect();
        let sizes = self.git.blob_sizes(&new_blobs)?;
        let mut edits = Vec::new();
        let mut changed = Vec::new();
        for change in &changes {
            if change.status == 'D' {
                edits.push(IndexEdit::Remove {
                    path: change.path.clone(),
                });
            } else {
                edits.push(IndexEdit::Put {
                    mode: change.new_mode.clone(),
                    oid: change.new_oid.clone(),
                    path: change.path.clone(),
                });
            }
            changed.push(Changed {
                path: change.path.clone(),
                status: change_status(change.status),
                mode: change.new_mode.clone(),
                size: sizes.get(&change.new_oid).copied().unwrap_or(0),
            });
        }
        let tree = match merged_tree {
            Some(tree) => tree,
            None => {
                let index = TempIndex::from_tree(&self.git, &p)?;
                index.apply(&edits)?;
                index.write_tree()?
            }
        };
        let c = self.git.commit_tree(
            &tree,
            &[&p],
            &format!(
                "Candidate for job {id}\n\nNot on any branch; landing builds its own commit.\n"
            ),
            false,
        )?;
        let f = fingerprint(&self.git, &c, &p)?;
        let mut candidate = mark.candidate.clone();
        if merge {
            // The change list is the merged tree's against the new base: the candidate's own change, not the
            // old one against the old base.
            candidate.changes = changes
                .iter()
                .map(|change| ChangeEntry {
                    path: change.path.clone(),
                    status: change_status(change.status),
                    mode: (change.status != 'D').then(|| change.new_mode.clone()),
                    bytes: (change.status != 'D')
                        .then(|| sizes.get(&change.new_oid).copied().unwrap_or(0)),
                })
                .collect();
        }
        candidate.job = id.clone();
        candidate.base_commit = p.clone();
        candidate.base_fingerprint = Some(fingerprint(&self.git, &p, &p)?);
        candidate.previous_job = latest_landed_job(&self.git, &p)?;
        candidate.candidate_commit = Some(c.clone());
        candidate.candidate_tree = Some(tree);
        candidate.fingerprint = Some(f.clone());
        let jc = ctx.jc;
        let mut violations: Vec<PolicyViolation> = admit(&AdmissionInput {
            git: &self.git,
            base: &p,
            candidate: &c,
            changes: &changed,
            reading: ctx.reading,
            max_file_bytes: jc.config.records.max_file_bytes,
            personal_data: &jc.config.personal_data,
            config: &jc.config,
        })?;
        violations.extend(ctx.capability.admit(
            &ChangeList {
                entries: candidate.changes.clone(),
            },
            jc,
        ));
        ctx.ui.line(&format!(
            "candidate  {} · fingerprint {}…",
            candidate
                .changes
                .iter()
                .map(|e| e.path.clone())
                .collect::<Vec<_>>()
                .join(", "),
            &f[..18.min(f.len())]
        ));
        closing.happened.changed_paths = changes.iter().map(|c| c.path.clone()).collect();
        closing.consumed_resume = Some(old_job);
        if !violations.is_empty() {
            let summary = violations
                .iter()
                .map(|v| v.detail.clone())
                .collect::<Vec<_>>()
                .join("; ");
            candidate.violations = violations;
            closing.candidate = Some(candidate);
            let changed_paths = std::mem::take(&mut closing.happened.changed_paths);
            closing.happened =
                self.failure(ctx, &format!("admission refused the change: {summary}"));
            closing.happened.changed_paths = changed_paths;
            return Ok(closing);
        }
        closing.candidate = Some(candidate);
        let same_checks = mark.candidate.fingerprint.as_deref() == Some(f.as_str());
        let built = Built {
            base: p,
            commit: c,
            fingerprint: f,
            seq: ctx.next_seq(&closing),
            report_gaps: mark.report_gaps,
            left_criteria: mark.left_criteria,
            recorded_checks: (mark.stage == ResumeStage::Verifier && same_checks)
                .then_some(mark.check_runs),
            loop_replay: None,
            records_runs: Vec::new(),
        };
        self.write_resume_mark(ctx, &closing, &built);
        self.check_and_verify(ctx, accepted, closing, built)
    }

    /// Records where `built` stands, so that a job that stops (by the environment, or when its process dies)
    /// can be resumed from this candidate. A failure to write it is a warning: it costs the resume, not the job.
    fn write_resume_mark(&self, ctx: &RunContext<'_>, closing: &Closing, built: &Built) {
        let Some(candidate) = closing.candidate.clone() else {
            return;
        };
        let (stage, check_runs) = match &built.recorded_checks {
            Some(runs) => (ResumeStage::Verifier, runs.clone()),
            None => (ResumeStage::Checks, Vec::new()),
        };
        let mark = ResumeMark {
            stage,
            base_commit: built.base.clone(),
            candidate,
            check_runs,
            report_gaps: built.report_gaps.clone(),
            left_criteria: built.left_criteria.clone(),
        };
        if let Err(e) = self.state.write_resume(ctx.id(), &mark) {
            ctx.ui.line(&format!(
                "warning: could not record where this job stands, so a retry cannot resume it: {e:#}"
            ));
        }
    }

    /// Spends the resume marks when a job closes: the mark (and any hold marker) of the job this one resumed
    /// from, and this job's own unless it closed failed for an environment cause (which `athena retry`
    /// resumes from).
    fn settle_resume_marks(
        &self,
        id: &JobId,
        consumed: Option<&JobId>,
        state: OutcomeState,
        reason: &str,
    ) {
        if let Some(old) = consumed {
            self.state.remove_resume(old);
            crate::disk::clear_hold(&self.state, old);
        }
        if !(state == OutcomeState::Failed && crate::disk::is_environment_reason(reason)) {
            self.state.remove_resume(id);
        }
    }

    /// The kept work of a stopped producer that a retry resumes from: the request must be "try again on <job>"
    /// for a job that closed `timed_out`, or closed failed because its producer's login expired
    /// ([`crate::disk::keeps_unfinished_work`]); its progress note must exist, and so must its kept candidate commit
    /// (or, for a job that kept a work tree instead, that directory); and the files agents see at `head` must
    /// be those the job's base had (only `records/` differs), so that resuming cannot undo later work. The
    /// commit is preferred over the directory. Otherwise `None`: the retry starts from the base.
    fn timeout_seed(
        &self,
        records: &Records,
        request: &str,
        head: &str,
    ) -> Result<Option<TimeoutSeed>> {
        let Some(id) = retried_job(records, request) else {
            return Ok(None);
        };
        let Some(job) = records.jobs.get(id.as_str()) else {
            return Ok(None);
        };
        if !crate::disk::keeps_unfinished_work(
            job.state(),
            job.outcome.as_ref().map(|o| o.reason.as_str()),
        ) {
            return Ok(None);
        }
        let (Some(note), Some(base)) = (
            job.briefs.get("progress-note"),
            job.job.as_ref().and_then(|j| j.base_commit.clone()),
        ) else {
            return Ok(None);
        };
        if self.git.rev_parse(&base)?.is_none() {
            return Ok(None);
        }
        let mut commit = job
            .candidate
            .as_ref()
            .filter(|c| c.violations.is_empty())
            .and_then(|c| c.candidate_commit.clone());
        if let Some(c) = &commit
            && self.git.rev_parse(c)?.is_none()
        {
            commit = None;
        }
        let dir = Some(self.state.kept_work_dir(&id)).filter(|d| d.is_dir());
        if commit.is_none() && dir.is_none() {
            return Ok(None);
        }
        let changed = self.git.diff_tree(&base, head)?;
        if changed.iter().any(|c| !c.path.starts_with("records/")) {
            return Ok(None);
        }
        Ok(Some(TimeoutSeed {
            job: id,
            note: note.clone(),
            commit,
            dir,
        }))
    }

    /// Ends a producer that stopped before it finished, keeping what it did. `ended` says why: a deadline
    /// (the job closes `timed_out`) or an expired login (the job closes failed with the environment reason
    /// [`crate::disk::producer_stop_reason`] gives, so it stays an environment stop). The snapshot's change list becomes a
    /// candidate commit in the user's repository (the same commit shape as any candidate, built by
    /// [`Athena::build_candidate`]), recorded in the closing and named in the outcome reason and the progress
    /// note. No admission runs: the work is unfinished, and the retry's own candidate is admitted in full.
    /// Only when no commit can be built (an error) does the work tree move to the kept directory, outside the
    /// job's directory, which closing removes. A study's pinned checkout is mounted inside the work tree, so a
    /// pinned job keeps nothing. The note also lists the planned files with no change yet.
    fn keep_unfinished_work(
        &self,
        ctx: &RunContext<'_>,
        snapshot: &Snapshot,
        accepted: &AcceptedReading,
        reason: &str,
        ended: Ended,
        closing: &mut Closing,
    ) -> Result<()> {
        let id = ctx.id().clone();
        let changes: Vec<(char, String)> = snapshot
            .change_list()
            .unwrap_or_default()
            .into_iter()
            .map(|c| (c.status, c.path))
            .collect();
        let mut candidate_paths = BTreeSet::new();
        let kept = if ctx.pin_dir.is_some() {
            TimedOutKeep::Nothing("a pinned study keeps no work tree".to_string())
        } else {
            match self.build_candidate(ctx, snapshot, None) {
                Ok(built) => match built.candidate.candidate_commit.clone() {
                    Some(commit) => {
                        candidate_paths = built.paths;
                        closing.candidate = Some(built.candidate);
                        TimedOutKeep::Candidate(commit)
                    }
                    None => TimedOutKeep::Nothing("no file had been changed".to_string()),
                },
                Err(e) => {
                    let kept_dir = self.state.kept_work_dir(&id);
                    match std::fs::create_dir_all(kept_dir.parent().expect("has a parent"))
                        .and_then(|_| std::fs::rename(snapshot.dir(), &kept_dir))
                    {
                        Ok(()) => TimedOutKeep::Directory,
                        Err(io) => TimedOutKeep::Nothing(format!(
                            "no candidate could be built ({e:#}) and the work tree could not be moved ({io})"
                        )),
                    }
                }
            }
        };
        let changed: BTreeSet<&str> = changes.iter().map(|(_, p)| p.as_str()).collect();
        let still_to_do: Vec<String> = planned_paths(closing.plans.last(), accepted)
            .into_iter()
            .filter(|p| !changed.contains(p.as_str()))
            .collect();
        let mut texts = vec![timeout_note(&id, reason, &changes, &still_to_do, &kept)];
        ctx.redactor.redact_all(&mut texts)?;
        closing.files.push(NewFile::text(
            format!("{}/progress-note.md", id.dir()),
            texts.remove(0),
        ));
        let mut full = match ended {
            Ended::Deadline => format!("the producer did not complete: {reason}"),
            Ended::EnvironmentStop => crate::disk::producer_stop_reason(reason),
        };
        if let TimedOutKeep::Candidate(commit) = &kept {
            full.push_str(&format!(
                "; its edits are kept as candidate {}",
                short(commit)
            ));
        }
        closing.happened = self.failure(ctx, &full);
        closing.happened.changed_paths = candidate_paths;
        if ended == Ended::Deadline {
            closing.happened.state = Some(OutcomeState::TimedOut);
        }
        Ok(())
    }

    fn dispatch(
        &self,
        head: &str,
        records: &Records,
        job: &JobRecords,
        reading: Reading,
        accepted_by: AcceptedBy,
        Outputs { ui, stages }: Outputs<'_>,
    ) -> Result<GoResult> {
        let id = job.id().clone();
        // A paused line gets no new attempt until the owner lifts the pause (`scope_guard`).
        if let Some(pause) = self.line_pause(records, id.as_str()) {
            bail!("{}", self.pause_refusal(&pause));
        }
        let jc = JobConfig::at(&self.git, head)?;
        // The agent login, before the disk gate and before any agent runs (this includes the reader that a
        // changed configuration starts below). Asked with no time to run, so it holds only a login that has
        // already expired and cannot renew itself; each later stage asks for its own time limit. A hold here
        // commits nothing: the job stays proposed, a marker records it, and a later drain picks it up.
        if let Some(expired) = self.login_gate(Duration::ZERO) {
            crate::disk::write_login_hold(&self.state, &id, &expired);
            ui.line(&format!("held       {}", expired.text()));
            return Err(expired.into());
        }
        let redactor = self.redactor(&jc.config, Some(&id))?;
        // A structural pass is measured again here: a reading made on other numbers is read again.
        let fresh = self.fresh_structural(head, records, job.request.as_ref(), &redactor)?;
        let numbers_changed = fresh.as_ref().is_some_and(|f| f.stale_for(&reading));
        let config_changed = reading.config_sha256 != jc.config_sha256
            || reading.defaults_sha256 != jc.defaults_sha256;
        if config_changed || numbers_changed {
            // The re-read spends the reader only, bounded by its cap (`check_budget`), and starts no planning:
            // the next `go` is judged by the `Dispatch` preflight below before any other spend. An admission
            // check here would count every planning round and refuse corrections that are affordable.
            ui.line(if config_changed {
                "reading    the configuration that bears on a reading changed since this reading; reading again under the new configuration"
            } else {
                "reading    the file was measured again and its numbers changed since this reading; reading again"
            });
            let proposal = self.reread_after_configuration_change(&jc, records, job, ui)?;
            // A non-interactive caller (`--yes`, drain) accepts a reading that promises the same work; any
            // other reread waits for the user.
            let differences = match (&proposal.reader_error, &proposal.reading) {
                (None, Some(new)) => Some(scope_differences(&reading, new)),
                _ => None,
            };
            let same = differences.as_ref().is_some_and(Vec::is_empty);
            if accepted_by != AcceptedBy::Flag || !same {
                if accepted_by == AcceptedBy::Flag
                    && let Some(differences) = differences.filter(|d| !d.is_empty())
                {
                    ui.line(&format!(
                        "reading    the new reading differs from the one it replaces in: {}; it is left for a person",
                        describe_scope_differences(&differences)
                    ));
                }
                return Ok(GoResult::Reread(Box::new(proposal)));
            }
            ui.line(
                "reading    the new reading has the same scope as the one it replaces; accepted",
            );
            let new_head = self.tip_after_rebuild()?;
            let new_records = Records::current(&self.git, &new_head)?;
            let new_job = new_records
                .jobs
                .get(id.as_str())
                .context("the job vanished after it was read again")?
                .clone();
            let new_reading = proposal
                .reading
                .clone()
                .context("the new reading vanished")?;
            return self.dispatch(
                &new_head,
                &new_records,
                &new_job,
                new_reading,
                accepted_by,
                Outputs { ui, stages },
            );
        }
        // Free disk space, before anything is committed or any agent runs. When it stays low after the idle
        // build directories are removed, the job is held: it stays queued, not rejected, and a later drain
        // picks up the same job. A hold is an error from `go`; no state changed.
        // A shortfall that the folder of the job holding the build-folder slot explains is no hold: this job
        // reads and plans, then waits for the slot (`take_build_folder_or_hold`).
        if let Some(low) = self.dispatch_disk_gate(jc.config.min_free_gb(), &id, ui) {
            crate::disk::write_hold(&self.state, &id, &low);
            ui.line(&format!("held       {}", low.text()));
            return Err(low.into());
        }
        // With several jobs allowed in flight, each with its own worktree and build directory, the disk may
        // fit fewer than are allowed (design section 5). The extra start waits the same way: held, queued,
        // not failed. With one job at a time, or no other job running, this never holds.
        if let Some(low) = self.start_hold(&jc, records, &id, ui) {
            crate::disk::write_hold(&self.state, &id, &low);
            ui.line(&format!("held       {}", low.text()));
            return Err(low.into());
        }
        crate::disk::clear_hold(&self.state, &id);
        let capability_id = reading.capability.clone().expect("checked by the caller");
        let capability = self.capability(&capability_id)?;
        // In `hard` mode a reading marked hard is planned (the marking that escalates the producer,
        // job-planning.md section 9, D143), and so is one whose Behavior criteria ask for a failing run
        // without the fix: only a plan makes Athena run that demonstration and show it to the verifier.
        let planned = jc.config.job_plan.as_ref().is_some_and(|p| {
            p.plans(reading.hard_reason.is_some() || asks_for_fails_without_run(&reading))
        }) && !capability.pins_repo();
        // The whole path still to run (every planning round, the producer and the verifier) must be
        // affordable before anything is committed. This judges every job that reaches a planner or a
        // producer, including one whose reading was corrected or read again (those spend the reader only).
        self.preflight(&jc, job.spent_usd(), ReserveStage::Dispatch { planned })?;

        // A study's repository is pinned by the core, here, before anything is committed or any agent runs.
        let request_text = job.request.as_ref().map(|r| r.text.as_str()).unwrap_or("");
        let pinned = self.pin_repo(capability, &jc, &id, head, request_text)?;
        let retry_seed = self.tree_seed(records, request_text, &redactor, head)?;
        let resume = if retry_seed.is_none() && pinned.is_none() {
            self.timeout_seed(records, request_text, head)?
        } else {
            None
        };
        // A job that stopped for the environment, or was interrupted, after its candidate was built resumes from
        // that candidate: no planner and no producer run (`resume_candidate`).
        let resume_from = if pinned.is_none() {
            self.resume_seed(records, request_text, head)?
        } else {
            None
        };
        // A retry of a stale job merges the candidate that job kept onto the branch tip. A clean merge is
        // checked and verified again with no planner or producer run; a conflict starts a producer run from
        // git's conflicted merge. A pinned request, a missing candidate or a base with neither an ancestor nor
        // an equal-tree commit on the tip's branch leave the retry to start from the base.
        let stale = if pinned.is_none()
            && retry_seed.is_none()
            && resume.is_none()
            && resume_from.is_none()
        {
            self.stale_seed(records, request_text, &redactor, head)?
        } else {
            None
        };
        let (resume_from, stale_conflict) = match stale {
            Some(StaleSeed::Merge(seed)) => (Some(*seed), None),
            Some(StaleSeed::Conflict(conflict)) => (resume_from, Some(conflict)),
            None => (resume_from, None),
        };
        // The earlier job whose kept work this job builds on, if any. A preflight stop (below) leaves that
        // work alone.
        let earlier: Option<JobId> = retry_seed
            .as_ref()
            .map(|s| s.job.clone())
            .or_else(|| resume.as_ref().map(|r| r.job.clone()))
            .or_else(|| resume_from.as_ref().map(|r| r.job.clone()))
            .or_else(|| stale_conflict.as_ref().map(|c| c.job.clone()));
        // A retry that starts from the base still carries the blocker and major findings of the job it retries.
        let earlier_findings =
            if retry_seed.is_none() && resume.is_none() && stale_conflict.is_none() {
                retry_findings(records, request_text, &redactor)?
            } else {
                None
            };
        // The jobs the request names by id carry their recorded deliverables, out-of-scope items and changed
        // files into the producer brief. The retried job is carried too: the retry blocks print findings only.
        let cited_jobs = crate::reading::referenced_jobs(records, request_text, None, &redactor)?;

        // Every role reads the request from `job`: a structural pass carries the fresh numbers, not the ones it
        // was queued with. The stored request is unchanged.
        let fresh_job = fresh.as_ref().map(|f| f.refreshed_job(job));
        let job = fresh_job.as_ref().unwrap_or(job);

        // The evidence snapshot: a read-only copy of records/, landings/ and main's first-parent history,
        // outside the producer's working copy, so the producer and the verifier can check real records. It is
        // written before the brief that names it and before anything is committed; when it cannot be locked
        // read-only the dispatch fails here, and nothing was changed.
        let evidence = crate::snapshot::evidence_dir(&self.state, &id);
        crate::snapshot::write(&self.git, head, &evidence)?;
        // The stored brief names the snapshot with a placeholder (no machine path is committed); the text
        // sent to the agent has the real path.
        let evidence_stored = evidence_placeholder(id.as_str());
        let evidence_path = evidence.display().to_string();

        // The prediction commit: the accepted reading's job record and the producer brief, before any work.
        let producer_grant = capability.producer_grant(&jc);
        let checks = capability.checks(&jc);
        // The capability preflight (OLY-B-RUN-01): each program the checks run is looked up and recorded in
        // the job's note, in the prediction commit below, before any agent runs. A missing one stops the job
        // after that commit.
        let tools = crate::preflight::check_tools(&checks);
        let preflight_note = redactor.redact(&tools.note())?;
        let blocked = tools.stop_reason(earlier.as_ref());
        let accepted = AcceptedReading::new(&reading, &jc.defaults, is_governance);
        let check_views: Vec<CheckView> = checks
            .iter()
            .map(|c| CheckView {
                name: c.name.clone(),
                command: c.run.join(" "),
            })
            .collect();
        let brief = producer_brief_with_evidence(
            &ProducerInputs {
                job: id.as_str().to_string(),
                request: job
                    .request
                    .as_ref()
                    .map(|r| r.text.clone())
                    .unwrap_or_default(),
                reading: accepted.clone(),
                checks: check_views.clone(),
                commands: athena_agent::policy::describe_commands(&producer_grant.commands),
                pin: pinned.as_ref().map(|(record, _)| record.clone()),
                retry_from: match (&retry_seed, &resume, &stale_conflict) {
                    (Some(s), _, _) => Some(RetrySeed {
                        job: s.job.as_str().to_string(),
                        unmet: s.unmet.clone(),
                        findings: s.findings.clone(),
                        must_address: s.must_address.clone(),
                        progress_note: None,
                        candidate: None,
                        conflicts: Vec::new(),
                    }),
                    (None, Some(r), _) => Some(RetrySeed {
                        job: r.job.as_str().to_string(),
                        unmet: Vec::new(),
                        findings: Vec::new(),
                        must_address: Vec::new(),
                        progress_note: Some(r.note.clone()),
                        candidate: r.commit.as_deref().map(|c| short(c).to_string()),
                        conflicts: Vec::new(),
                    }),
                    (None, None, Some(conflict)) => Some(RetrySeed {
                        job: conflict.job.as_str().to_string(),
                        unmet: Vec::new(),
                        findings: Vec::new(),
                        must_address: conflict.must_address.clone(),
                        progress_note: None,
                        candidate: None,
                        conflicts: conflict.paths.clone(),
                    }),
                    (None, None, None) => None,
                },
                retry_findings: earlier_findings.map(|(job, findings)| RetryFindings {
                    job: job.as_str().to_string(),
                    findings,
                }),
                failure_classes: crate::introspect::counted_class_summaries(records),
                cited_jobs,
            },
            Some(&evidence_stored),
        );
        let dispatched_at = crate::now();
        let clock = RunClock::start();
        let budget = &jc.config.budget;
        let job_record = Job {
            id: id.clone(),
            kind: JobKind::Request,
            title: reading.title.clone(),
            class_of_work: Some(reading.class_of_work.clone()),
            capability: Some(capability_id.clone()),
            accepted_reading: Some(reading.n),
            accepted_by: Some(accepted_by),
            owner: Owner {
                role: "producer".into(),
                capability: Some(capability_id.clone()),
                model: Some(reading.producer_model.clone()),
                note: None,
            },
            verifier_model: Some(reading.verifier_model.clone()),
            caps: Some(Caps {
                job_usd: budget.job_usd,
                reader_usd: budget.reader_usd,
                producer_usd: budget.producer_usd,
                verifier_usd: budget.verifier_usd,
                producer_timeout_s: budget.producer_timeout_s,
                verifier_timeout_s: budget.verifier_timeout_s,
                check_timeout_s: budget.check_timeout_s,
            }),
            base_commit: Some(head.to_string()),
            config_sha256: Some(jc.config_sha256.clone()),
            defaults_sha256: Some(jc.defaults_sha256.clone()),
            athena: Some(self.build.clone()),
            driver: Some(self.driver.info()),
            brief_sha256: Some(sha256_hex(brief.as_bytes())),
            dispatched_at: Some(dispatched_at),
            request_path: None,
            request_sha256: None,
            cost: None,
            tokens: None,
            note: Some(preflight_note),
            pin: pinned.as_ref().map(|(record, _)| record.clone()),
            // The branch the job lands on; the empty string records a detached HEAD.
            dispatch_branch: Some(self.git.current_branch()?.unwrap_or_default()),
            // The files an accepted criterion allows the job to change, when one limits them.
            allowed_paths: accepted.allowed_paths(),
        };
        let files = vec![
            NewFile::record(&AnyRecord::Job(Box::new(job_record.clone()))),
            NewFile::text(format!("{}/brief-producer.md", id.dir()), brief.clone()),
        ];
        let written = self.commit_records(
            &files,
            &message(
                &format!("Dispatch: {}", reading.title),
                "The accepted reading's job record and the producer brief, committed before any work starts. The \
                 reading and its forecasts were committed earlier, when they were made.",
                &[("Athena-Job", id.as_str().to_string())],
            ),
        )?;
        // The job's base is a commit with the code. After the cutover the records are on the records branch
        // and the work branch did not move, so the base is the head the job was dispatched at (D111).
        let prediction = if crate::store::records_tip_for(&self.git, head).is_some() {
            head.to_string()
        } else {
            written
        };
        ui.line(&format!(
            "dispatched {id} · prediction commit {}",
            short(&prediction)
        ));
        if let (Some(paths), Some(criterion)) =
            (&job_record.allowed_paths, accepted.limiting_criterion())
        {
            ui.line(&format!(
                "scope      allowed paths: {} (from criterion \"{criterion}\")",
                paths.join(", ")
            ));
        }

        let mut job = job.clone();
        job.job = Some(job_record);
        let ctx = RunContext {
            jc: &jc,
            job: &job,
            reading: &reading,
            capability,
            redactor: &redactor,
            prediction: prediction.clone(),
            clock,
            ui,
            stages,
            pin_dir: pinned.map(|(_, dir)| dir),
            seed_commit: match &retry_seed {
                Some(s) => Some(s.candidate_commit.clone()),
                None => match &stale_conflict {
                    Some(conflict) => Some(conflict.seed_commit.clone()),
                    None => resume.as_ref().and_then(|r| r.commit.clone()),
                },
            },
            conflicts: stale_conflict
                .as_ref()
                .map(|conflict| conflict.paths.clone())
                .unwrap_or_default(),
            // A job stopped at the preflight did none of the work: it leaves the earlier job's kept work (and
            // its resume mark) alone, which `close_dispatched` would otherwise remove.
            resume: if blocked.is_some() { None } else { resume },
        };
        if let Some(reason) = &blocked {
            let mut closing = Closing::new();
            self.stop_preflight(&ctx, &mut closing, reason);
            return self.close_dispatched(&ctx, closing);
        }
        // Job planning (docs/design/job-planning.md): one accepted round, before the producer. The round
        // seeds the closing with its invocations, plan and critique, so the producer's invocation is
        // numbered after them and the budget check below counts what planning cost (review F1).
        if let Some(seed) = resume_from {
            // The resumed job's checks and verifier build in its folder, so it holds the slot too.
            let (folder, closing) = self.take_build_folder_or_hold(&ctx, Closing::new())?;
            let run = self.resume_candidate(&ctx, &accepted, seed, closing);
            let result = self.finish_dispatched(&ctx, run);
            drop(folder);
            return result;
        }
        let mut closing = Closing::new();
        // What the producer is sent is the stored brief with the placeholder replaced by the real path.
        let mut producer_prompt = brief.replace(&evidence_stored, &evidence_path);
        if planned {
            let seed = planning_resume_seed(records, request_text).map(|s| PlanRevision {
                previous: s.plan,
                findings: s.findings,
                resumed_from: Some(s.job),
            });
            // The planner must find the login alive for as long as it may run, or the job is held now.
            let planner_limit = Duration::from_secs(
                jc.config
                    .job_plan
                    .as_ref()
                    .map_or(0, |p| p.planner_timeout_s),
            );
            if let Some(expired) = self.login_gate(planner_limit) {
                return Err(self.hold_for_login(&ctx, closing, expired));
            }
            let section = match self.plan_round(
                &ctx,
                &accepted,
                &check_views,
                &mut closing,
                seed,
            )? {
                planning::Planned::Accepted(section) => section,
                planning::Planned::Stopped => return self.close_dispatched(&ctx, closing),
                planning::Planned::Misread { stop_text } => {
                    // The job closes as it always did on a misread. The run then reads the request again once
                    // (`read_again_after_misread`); a job that is itself that reread says so in its stop text.
                    let text = match earlier_misread(records, &job) {
                        Some(prev) => format!(
                            "{stop_text} The reading was already re-read once: job {prev} read this request again after a misread verdict."
                        ),
                        None => stop_text,
                    };
                    self.stop_planning(&ctx, &mut closing, &text);
                    return self.close_dispatched(&ctx, closing);
                }
            };
            producer_prompt = producer_prompt_with_plan(&producer_prompt, &section);
            let spent = ctx.spent(&closing);
            if let Err(e) = self.preflight(&jc, spent, ReserveStage::Run) {
                self.stop_planning(&ctx, &mut closing, &format!("{e}"));
                return self.close_dispatched(&ctx, closing);
            }
        }
        // The decisions that govern the files the plan and the deliverables expect to change, and the ones
        // whose log entries cite those files, so the producer reconciles the governed ones the first time and
        // searches the cited ones for statements its change reverses. It is added to the prompt only: the
        // stored brief and its hash are the ones committed at dispatch.
        producer_prompt = producer_prompt_with_governing(
            &producer_prompt,
            &self.governing_decisions(
                &ctx.prediction,
                &planned_paths(closing.plans.last(), &accepted),
            ),
        );
        // Only one job at a time builds in a job folder (the disk fits one). The job has read and planned; it
        // waits here, with no hold, no attempt used and no discard, until the folder is free.
        let (folder, closing) = self.take_build_folder_or_hold(&ctx, closing)?;
        let run = self.produce_and_verify(&ctx, &producer_prompt, &accepted, closing);
        let result = self.finish_dispatched(&ctx, run);
        // The folder goes with the job, on every way out: a verdict, a stop, a hold or an error.
        drop(folder);
        result
    }

    /// Takes the build-folder slot ([`Athena::take_build_folder`]) and leaves the wait out of the job's
    /// execution time. A wait that ends at the limit holds the job as a build-slot wait: records committed, no
    /// outcome, no attempt used, and a later drain runs it again. Any other error (the kill switch) passes on.
    fn take_build_folder_or_hold(
        &self,
        ctx: &RunContext<'_>,
        closing: Closing,
    ) -> Result<(crate::disk::BuildFolder, Closing)> {
        match self.take_build_folder(ctx.id(), ctx.ui) {
            Ok(folder) => {
                if let Some(wait) = folder.waited() {
                    ctx.clock.exclude(wait);
                }
                Ok((folder, closing))
            }
            Err(e) => match e.downcast_ref::<crate::disk::SlotWait>() {
                Some(wait) => {
                    let wait = *wait;
                    Err(self.hold_for_slot_wait(ctx, closing, wait))
                }
                None => Err(e),
            },
        }
    }

    /// Closes a job whose run can have pushed its CI branch (the resume path and the produce-and-verify
    /// path), then deletes that branch. The delete runs whatever the run ended in: a verdict of any outcome,
    /// a stop, or an error; a failed delete is a warning line only (see [`Athena::delete_ci_branch`]).
    fn finish_dispatched(&self, ctx: &RunContext<'_>, run: Result<Closing>) -> Result<GoResult> {
        let closed = run.and_then(|closing| self.close_dispatched(ctx, closing));
        self.delete_ci_branch(ctx.id(), ctx.ui);
        closed
    }
}

/// Where a run says what it is doing: progress lines, and the stage it enters.
#[derive(Clone, Copy)]
struct Outputs<'a> {
    ui: &'a dyn Ui,
    stages: &'a dyn StageSink,
}

/// The clock of one dispatched run: the monotonic time since dispatch, less the time spent waiting for the
/// build folder. `wall_time_execution` reads it, so a job that queued behind another job's whole build is
/// not recorded as slow to execute. The excluded time is kept as atomic nanoseconds, so the context stays
/// shareable across threads.
struct RunClock {
    start: Instant,
    excluded: AtomicU64,
}

impl RunClock {
    fn start() -> RunClock {
        RunClock {
            start: Instant::now(),
            excluded: AtomicU64::new(0),
        }
    }

    /// Leaves `wait` out of [`RunClock::elapsed`].
    fn exclude(&self, wait: Duration) {
        let nanos = u64::try_from(wait.as_nanos()).unwrap_or(u64::MAX);
        self.excluded.fetch_add(nanos, Ordering::Relaxed);
    }

    /// The time since the clock started, less the excluded time; never below zero.
    fn elapsed(&self) -> Duration {
        self.start
            .elapsed()
            .saturating_sub(Duration::from_nanos(self.excluded.load(Ordering::Relaxed)))
    }
}

/// What every phase of a dispatched job needs.
struct RunContext<'a> {
    jc: &'a JobConfig,
    job: &'a JobRecords,
    reading: &'a Reading,
    capability: &'a dyn Capability,
    redactor: &'a Redactor,
    prediction: String,
    clock: RunClock,
    ui: &'a dyn Ui,
    /// Told when the run enters the producer, the checks and the verifier.
    stages: &'a dyn StageSink,
    /// The pinned tree's checkout, mounted read-only into both agents' working directories.
    pin_dir: Option<PathBuf>,
    /// The candidate commit the producer's working directory is seeded from: a rejected candidate for a
    /// tree-seeded retry, or the candidate a timed out job kept for a resumed retry.
    seed_commit: Option<String>,
    /// The timed out job whose kept work seeds the producer's working directory, for a resumed retry.
    resume: Option<TimeoutSeed>,
    /// For a retry of a stale job whose candidate conflicts with the branch tip: the paths git reported as
    /// conflicted, whose conflict markers the producer must resolve. `check_and_verify` closes the job before
    /// the checks when one still holds markers. Empty for every other run.
    conflicts: Vec<String>,
}

/// The kept work of a stopped producer (a timed out job, or one whose login expired) and the progress note
/// it left. A retry starts from `commit`, the candidate the stop kept; `dir` is the fallback for a job that kept its work tree instead (an older
/// job, or one whose candidate could not be built).
struct TimeoutSeed {
    job: JobId,
    note: String,
    commit: Option<String>,
    dir: Option<PathBuf>,
}

/// Why a producer stopped before it finished, for [`Athena::keep_unfinished_work`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ended {
    /// It ran out of time or went silent: the job closes `timed_out`.
    Deadline,
    /// The environment stopped it (an expired login): the job closes failed with an environment reason.
    EnvironmentStop,
}

/// What a stopped producer's kept work was.
#[derive(Debug, Clone, PartialEq, Eq)]
enum TimedOutKeep {
    /// The edits, as this candidate commit.
    Candidate(String),
    /// The edits, as the moved work tree: no candidate commit could be built.
    Directory,
    /// Nothing, for this reason.
    Nothing(String),
}

/// The progress note of a producer that stopped before it finished: what stopped it, the files it had changed against
/// the base (status letter and path), what was kept, and the planned files with no change yet. A retry's
/// producer brief quotes it, so it is the one account of "what was done and what the plan still needs".
fn timeout_note(
    job: &JobId,
    reason: &str,
    changes: &[(char, String)],
    still_to_do: &[String],
    kept: &TimedOutKeep,
) -> String {
    let mut text = format!("# Progress note\n\nThe producer of job {job} stopped: {reason}.\n\n");
    if changes.is_empty() {
        text.push_str("No file had been changed.\n");
    } else {
        text.push_str(&format!(
            "Changed files ({}), against the base commit:\n\n",
            changes.len()
        ));
        for (status, path) in changes {
            text.push_str(&format!("- {status} {path}\n"));
        }
    }
    text.push('\n');
    match kept {
        TimedOutKeep::Candidate(commit) => text.push_str(&format!(
            "The edits are kept as candidate {}; `athena retry` starts the next producer from them.\n",
            short(commit)
        )),
        TimedOutKeep::Directory => text.push_str(
            "The edits were kept; `athena retry` starts the next producer from them.\n",
        ),
        TimedOutKeep::Nothing(why) => text.push_str(&format!(
            "Nothing was kept ({why}); a retry starts from the base.\n"
        )),
    }
    if still_to_do.is_empty() {
        text.push_str(
            "\nStill to do: no planned file is left without a change; finish the edits in progress, \
             run the checks and report.\n",
        );
    } else {
        text.push_str(
            "\nStill to do: the plan and the reading's deliverables expect changes to these files, which \
             have none yet:\n\n",
        );
        for path in still_to_do {
            text.push_str(&format!("- {path}\n"));
        }
    }
    text
}

impl RunContext<'_> {
    fn id(&self) -> &JobId {
        self.job.id()
    }
    fn spent(&self, closing: &Closing) -> f64 {
        self.job.spent_usd()
            + closing
                .new_invocations
                .iter()
                .map(|i| i.cost.best_lower())
                .sum::<f64>()
    }
    /// The number of the next invocation: after the job's recorded ones and those the closing holds.
    fn next_seq(&self, closing: &Closing) -> u32 {
        self.job.next_seq() + closing.new_invocations.len() as u32
    }
}

/// The seam tests use to give a routed check a ready-made result in place of a process. It is read first in
/// `SnapExec::exec`, so classification, the closing reason and the job state all stay in production code. It
/// is per thread, so parallel tests do not see each other's results.
#[cfg(test)]
pub(crate) mod check_seam {
    use crate::capability::CheckSpec;
    use athena_data::records::CheckRun;
    use std::cell::RefCell;
    use std::rc::Rc;

    /// Builds the result of one check from its spec.
    pub type Fake = Rc<dyn Fn(&CheckSpec) -> CheckRun>;

    thread_local! {
        static SEAM: RefCell<Option<Fake>> = const { RefCell::new(None) };
    }

    /// Clears the seam when dropped.
    pub struct Guard;

    impl Drop for Guard {
        fn drop(&mut self) {
            SEAM.with(|s| *s.borrow_mut() = None);
        }
    }

    pub fn install(fake: Fake) -> Guard {
        SEAM.with(|s| *s.borrow_mut() = Some(fake));
        Guard
    }

    pub fn current() -> Option<Fake> {
        SEAM.with(|s| s.borrow().clone())
    }
}

/// The seam tests use to give the CI read a fake `gh` runner and a sleeper that spends no time. With nothing
/// installed, this crate's own test build reads no CI result (`routing::NoCi`), so a test that gives the
/// repository a GitHub origin never reaches the real `gh` or waits. A build with the `test-support` feature
/// has the seam too, for the integration tests (see `test_support::install_github_fakes`), but with none
/// installed it reads through the real `gh`. Production builds do not have it. It is per thread.
#[cfg(any(test, feature = "test-support"))]
pub(crate) mod ci_seam {
    use crate::gh::Runner;
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::time::Duration;

    /// Called in place of a sleep between two reads of the CI run.
    pub type Sleeper = Rc<dyn Fn(Duration)>;

    type Pair = (Rc<dyn Runner>, Sleeper);

    thread_local! {
        static SEAM: RefCell<Option<Pair>> = const { RefCell::new(None) };
    }

    /// Clears the seam when dropped.
    pub struct Guard;

    impl Drop for Guard {
        fn drop(&mut self) {
            SEAM.with(|s| *s.borrow_mut() = None);
        }
    }

    pub fn install(runner: Rc<dyn Runner>, sleeper: Sleeper) -> Guard {
        SEAM.with(|s| *s.borrow_mut() = Some((runner, sleeper)));
        Guard
    }

    pub fn current() -> Option<Pair> {
        SEAM.with(|s| s.borrow().clone())
    }
}

/// How many times a report with unmet criteria goes back to the producer before the verifier judges it. A
/// configured check that fails on the work before the verifier ([`Athena::loop_check_failures`]) shares this
/// one send-back: it adds no loop and no count. So does a real-records criterion whose measure is constant
/// across items or outside its stated range ([`Athena::loop_records_criteria`]).
const PRODUCER_SEND_BACKS: u32 = 1;

/// The paths the candidate is expected to change: the accepted plan's files (when the job was planned)
/// and the accepted reading's deliverables, each once, in that order. A path written `./x` is `x`.
pub(crate) fn planned_paths(plan: Option<&JobPlan>, accepted: &AcceptedReading) -> Vec<String> {
    let mut paths: Vec<String> = Vec::new();
    let listed = plan
        .into_iter()
        .flat_map(|p| p.files.iter().map(|f| f.path.as_str()))
        .chain(
            accepted
                .deliverables
                .iter()
                .map(|(path, _, _)| path.as_str()),
        );
    for path in listed {
        let path = normal_path(path);
        if !paths.contains(&path) {
            paths.push(path);
        }
    }
    paths
}

/// The planned paths the candidate left unchanged without saying why: not in `changed` (the snapshot's
/// change list, which includes deleted files), and with no entry in the report's `unchanged_planned_files`
/// that names the path and gives a reason. A path is flagged once, in the order of `planned`.
///
/// This is the check that sends a candidate with a forgotten planned file back to the producer before
/// the verifier starts. It reads only paths, never file content.
pub(crate) fn unchanged_planned_files(
    report: &ProducerOutput,
    planned: &[String],
    changed: &[String],
) -> Vec<String> {
    let changed: BTreeSet<String> = changed.iter().map(|p| normal_path(p)).collect();
    planned
        .iter()
        .map(|p| normal_path(p))
        .filter(|path| !changed.contains(path))
        .filter(|path| {
            !report
                .unchanged_planned_files
                .iter()
                .any(|u| normal_path(&u.path) == *path && !u.reason.trim().is_empty())
        })
        .collect()
}

/// How many extra times a candidate with files outside the job's allowed paths, or without the `CHANGELOG.md`
/// its reading asks for, goes back to the producer, counted apart from [`PRODUCER_SEND_BACKS`]: a send-back for
/// unmet criteria does not use it up, so a change made outside the list (or a missing changelog) after that
/// send-back is still sent back before the verifier runs.
const SCOPE_SEND_BACKS: u32 = 1;

/// The changed paths outside the job's allowed paths, each once, in the order of `changed`. `allowed` is the
/// list stored on the job record (the accepted reading's deliverables) and `changed` is the snapshot's
/// change list, which includes deleted files. Both sides are compared as [`normal_path`] writes them. An
/// allowed entry ending in `/` is a directory and covers every path under it; any other entry covers
/// only that path.
///
/// This is the check that sends a candidate with a file outside its allowed paths back to the producer
/// before the verifier starts. It reads only paths, never file content.
pub(crate) fn outside_allowed_paths(allowed: &[String], changed: &[String]) -> Vec<String> {
    let allowed: Vec<String> = allowed.iter().map(|p| normal_path(p)).collect();
    let mut outside: Vec<String> = Vec::new();
    for path in changed.iter().map(|p| normal_path(p)) {
        let inside = allowed
            .iter()
            .any(|a| *a == path || (a.ends_with('/') && path.starts_with(a.as_str())));
        if !inside && !outside.contains(&path) {
            outside.push(path);
        }
    }
    outside
}

/// The closing reason of a job whose candidate changed `outside` files: it starts with
/// [`SCOPE_REASON_PREFIX`], names each file and the limiting criterion, and says to revert them, so the
/// retry's brief carries the fix (see [`crate::reading::retry_findings`]).
fn scope_reason(outside: &[String], criterion: &str) -> String {
    format!(
        "{SCOPE_REASON_PREFIX} {}. The accepted criterion \"{criterion}\" limits which files may change, \
         and the allowed paths are the deliverables the reading lists. Revert each of these files to its \
         base content, or delete it if it was added.",
        outside.join(", ")
    )
}

/// A path as compared: surrounding spaces and a leading `./` removed.
fn normal_path(path: &str) -> String {
    let path = path.trim();
    path.strip_prefix("./").unwrap_or(path).to_string()
}

impl Athena {
    /// Picks where the CI result of job `job` is read from and how long to wait for it, together, and runs
    /// `act` with both. The source and the wait are one choice, so a repository with no GitHub origin can
    /// never get a wait:
    ///
    /// - a nested run, or an origin that is not an https URL on github.com (none, a local path, another
    ///   host): [`crate::routing::NoCi`] with one read and no wait;
    /// - a GitHub origin: the push run on the job's CI branch, read through `gh`, once at first and then
    ///   every [`crate::routing::CI_POLL`] up to `wait_s` seconds. In a test build the runner and the sleeper
    ///   come from [`ci_seam`], and with none installed the choice is `NoCi`.
    ///
    /// The source borrows the client, which borrows the runner, so they live only inside this call.
    fn with_ci_source<T>(
        &self,
        job: &JobId,
        wait_s: u64,
        act: impl FnOnce(&dyn crate::ci_result::CiSource, crate::ci_result::Wait) -> T,
    ) -> T {
        self.with_ci_source_on(&crate::gh::ci_branch(job), wait_s, act)
    }

    /// The `owner/name` of the GitHub repository `origin` points at, when this is not a nested run and the
    /// origin is an https URL on github.com. `None` for any other repository: no CI result can be read there.
    fn github_origin(&self) -> Option<String> {
        if self.nested.is_some() {
            return None;
        }
        self.git
            .run(["remote", "get-url", "origin"])
            .ok()
            .and_then(|url| crate::gh::GhClient::origin_repository(&url))
    }

    /// Whether a CI result can be read for this repository (see [`Athena::github_origin`]).
    pub(super) fn has_github_origin(&self) -> bool {
        self.github_origin().is_some()
    }

    /// [`Athena::with_ci_source`] for the push runs on `branch`, which is the job's CI branch for the
    /// candidate's checks and another branch for a baseline lookup.
    pub(super) fn with_ci_source_on<T>(
        &self,
        branch: &str,
        wait_s: u64,
        act: impl FnOnce(&dyn crate::ci_result::CiSource, crate::ci_result::Wait) -> T,
    ) -> T {
        use crate::ci_result::Wait;
        let one_read = Wait {
            polls: 1,
            pause: std::time::Duration::ZERO,
        };
        let Some(repository) = self.github_origin() else {
            return act(&crate::routing::NoCi, one_read);
        };
        let wait = Wait {
            polls: crate::routing::ci_polls(wait_s),
            pause: std::time::Duration::ZERO,
        };
        let branch = branch.to_string();
        #[cfg(any(test, feature = "test-support"))]
        if let Some((runner, sleeper)) = ci_seam::current() {
            let client = crate::gh::GhClient::new(&*runner, repository);
            let source = client.ci_source(&branch);
            let sleep = move |pause: std::time::Duration| (*sleeper)(pause);
            let paced = crate::routing::Paced::new(&source, &sleep, crate::routing::CI_POLL);
            return act(&paced, wait);
        }
        #[cfg(test)]
        {
            act(&crate::routing::NoCi, one_read)
        }
        #[cfg(not(test))]
        {
            let runner = crate::gh::GhCli;
            let client = crate::gh::GhClient::new(&runner, repository);
            let source = client.ci_source(&branch);
            let paced =
                crate::routing::Paced::new(&source, &std::thread::sleep, crate::routing::CI_POLL);
            act(&paced, wait)
        }
    }

    /// The stages of a job after the reading is accepted, in order:
    ///
    /// 1. `baseline_stage` takes the baseline checks before the producer runs. Then the disk gate: low space
    ///    holds the job here, before the producer is started.
    /// 2. `producer_snapshot` and `producer_loop` run the producer and collect its report; a stop in
    ///    the loop closes the job here. The producer's worktree and build directory are a
    ///    [`crate::state::JobWorktree`], held until this function returns by any path.
    /// 3. `candidate_stage` admits the producer's work as a candidate commit; a refusal closes the job
    ///    here.
    /// 4. The producer's work tree is removed and the resume mark is written, so a job that stops for
    ///    the environment from here on is resumed from the candidate.
    /// 5. `check_and_verify` runs Athena's checks (see `checks.rs`), then the verifier stages (see
    ///    `verification.rs`), and returns the closing.
    fn produce_and_verify(
        &self,
        ctx: &RunContext<'_>,
        brief: &str,
        accepted: &AcceptedReading,
        mut closing: Closing,
    ) -> Result<Closing> {
        let id = ctx.id().clone();
        let job_dir = self.state.job_dir(&id);
        let p = ctx.prediction.clone();
        // After any planning invocations the closing already holds.
        let seq = ctx.next_seq(&closing);

        // The agent login, before the baseline build and the producer: a login that cannot renew itself and
        // ends inside the producer's time limit holds the job here, with no candidate and no resume mark,
        // and a job that cannot run spends no baseline build.
        let producer_limit = Duration::from_secs(producer::producer_deadline_s(ctx.jc));
        if let Some(expired) = self.login_gate(producer_limit) {
            return Err(self.hold_for_login(ctx, closing, expired));
        }
        self.baseline_stage(ctx, &job_dir, seq, &mut closing);
        // Free disk space, before the producer. The baseline builds on the base commit and the planner ran, so
        // the disk can be short now though it was not at dispatch. After the idle build directories are removed,
        // space that is still low holds the job as an environment stop, not a failure: no producer is started,
        // there is no candidate and no resume mark, and a later drain retries the job from the start.
        if let Some(low) = self.disk_gate(ctx.jc.config.min_free_gb(), &id, ctx.ui) {
            return Err(self.hold_for_disk(ctx, closing, low));
        }
        // The producer's worktree and build directory belong to this call: cleared now, removed on every way
        // out of the function (a verdict, a stop or an error), so a finished job leaves neither behind.
        let _worktree = self.state.job_worktree(&id);
        let prepared = self.producer_snapshot(ctx)?;
        let Reported {
            report,
            report_gaps,
            report_kept_in,
            left_criteria,
            loop_replay,
            records_runs,
            seq,
            snapshot,
            work,
        } = match self.producer_loop(ctx, brief, accepted, &mut closing, seq, prepared) {
            Ok(Flow::Go(reported)) => reported,
            Ok(Flow::Stop) => return Ok(closing),
            // The producer's last cargo command waited out the build slot: the job is held, with no
            // candidate and no attempt used, and a later drain runs it again from the base.
            Err(e) => {
                if let Some(wait) = e.downcast_ref::<crate::disk::SlotWait>() {
                    let wait = *wait;
                    return Err(self.hold_for_slot_wait(ctx, closing, wait));
                }
                return Err(e);
            }
        };

        let Admitted {
            commit: c,
            fingerprint: f,
        } = match self.candidate_stage(
            ctx,
            &mut closing,
            report,
            &report_gaps,
            &report_kept_in,
            &snapshot,
        )? {
            Flow::Go(admitted) => admitted,
            Flow::Stop => return Ok(closing),
        };
        let _ = crate::pin::remove_tree(&work);
        let built = Built {
            base: p,
            commit: c,
            fingerprint: f,
            seq,
            report_gaps,
            left_criteria,
            recorded_checks: None,
            loop_replay,
            records_runs,
        };
        // The candidate is built: from here a job that stops for the environment, or whose process dies, is
        // resumed from it by `athena retry`, with no planner and no producer run.
        self.write_resume_mark(ctx, &closing, &built);
        self.check_and_verify(ctx, accepted, closing, built)
    }

    /// The second half of a job: Athena's own checks, the gate before the verifier, the verifier and the
    /// verdict, for a built candidate. The producer's build directory is removed first. The free-disk check of
    /// the checks comes after that and only just before a check runs here (`SnapExec`), so a CI result that
    /// stands in for the checks is never held for disk. A resumed job at the verifier stage skips the checks
    /// and uses the recorded results.
    fn check_and_verify(
        &self,
        ctx: &RunContext<'_>,
        accepted: &AcceptedReading,
        mut closing: Closing,
        mut built: Built,
    ) -> Result<Closing> {
        let id = ctx.id().clone();
        let jc = ctx.jc;
        let job_dir = self.state.job_dir(&id);
        let capability_env = ctx.capability.env(jc);
        let p = built.base.clone();
        let c = built.commit.clone();
        let recorded_checks = built.recorded_checks.take();
        let loop_replay = built.loop_replay.take();

        // Files outside the job's allowed paths are found here too, before the decision gate, the pull request,
        // the checks and the verifier cost anything. The producer loop has already sent such a change back; a
        // change still outside, or a resumed candidate that never went through the loop, ends here. A resume at
        // the verifier stage passed this on its first run, and a nested run is judged by the outer job, whose
        // own check sees the combined change. The closing reason names each file and the fix, and the retry
        // brief carries it to the next producer (`reading::retry_findings`).
        if recorded_checks.is_none()
            && self.nested.is_none()
            && let (Some(allowed), Some(criterion)) = (
                ctx.job.job.as_ref().and_then(|j| j.allowed_paths.as_ref()),
                accepted.limiting_criterion(),
            )
        {
            let changed: Vec<String> = closing
                .candidate
                .as_ref()
                .map(|c| c.changes.iter().map(|e| e.path.clone()).collect())
                .unwrap_or_default();
            let revisions = closing
                .candidate
                .as_ref()
                .and_then(|c| c.producer_report.as_ref())
                .map_or(&[][..], |r| r.revisions.as_slice());
            let outside = crate::reading::scope_outside(revisions, allowed, &changed);
            if !outside.is_empty() {
                let changed_paths = std::mem::take(&mut closing.happened.changed_paths);
                closing.happened = self.failure(ctx, &scope_reason(&outside, criterion));
                closing.happened.changed_paths = changed_paths;
                closing.happened.verification_passed = None;
                return Ok(closing);
            }
        }

        // Decisions the change reverses are found here, at the producer's step, before the pull request, the
        // checks and the verifier cost anything. A resume at the verifier stage passed this on its first run,
        // and a nested run is judged by the outer job. The closing reason names each decision and the fix; the
        // retry brief carries it to the next producer (`reading::retry_findings`). The producer loop has
        // already sent a change back once with this message; a change still unreconciled ends here.
        if recorded_checks.is_none() && self.nested.is_none() {
            let changed: Vec<String> = closing
                .candidate
                .as_ref()
                .map(|c| c.changes.iter().map(|e| e.path.clone()).collect())
                .unwrap_or_default();
            if let Some(reason) = self.unreconciled_decisions(ctx, &p, &c, &changed) {
                let changed_paths = std::mem::take(&mut closing.happened.changed_paths);
                closing.happened = self.failure(ctx, &reason);
                closing.happened.changed_paths = changed_paths;
                closing.happened.verification_passed = None;
                return Ok(closing);
            }
        }

        // A retry of a stale job whose candidate conflicted with the branch tip started its producer from git's
        // conflicted merge. A conflict path that still holds an opening and a closing marker line was not
        // resolved, and markers in a text file can pass the checks, so the job ends here, before the pull
        // request, the checks and the verifier. Only the paths git listed are read. A path that git lists
        // without marker lines (modify/delete, rename, binary) is not seen by this check; the producer brief
        // asks for an explicit decision on it and the verifier judges the result. A path the producer deleted
        // reads as empty and has no markers.
        if recorded_checks.is_none() && self.nested.is_none() && !ctx.conflicts.is_empty() {
            let unresolved: Vec<&str> = ctx
                .conflicts
                .iter()
                .filter(|path| {
                    let text = self
                        .git
                        .show_file(&c, path)
                        .ok()
                        .flatten()
                        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
                        .unwrap_or_default();
                    has_conflict_markers(&text)
                })
                .map(String::as_str)
                .collect();
            if !unresolved.is_empty() {
                let changed_paths = std::mem::take(&mut closing.happened.changed_paths);
                closing.happened = self.failure(
                    ctx,
                    &format!(
                        "conflict markers are left in {}: the candidate of the stale job conflicts with the branch tip, and these files must be resolved with no `<<<<<<<` or `>>>>>>>` line left",
                        unresolved.join(", ")
                    ),
                );
                closing.happened.changed_paths = changed_paths;
                closing.happened.verification_passed = None;
                return Ok(closing);
            }
        }

        // The admitted candidate goes to the job's CI branch, so the repository's CI runs on it. The branch is
        // deleted when the job closes (`finish_dispatched`). The checks below read its push run, and a failure to
        // push is a warning line only: the checks then run here once the wait bound has passed.
        self.push_ci_branch(&id, &c, ctx.ui);

        // Verification starts: open or update the job's pull request now, so the host's checks run on the
        // candidate while the verifier works. It never merges, and a failure is a warning line only.
        self.early_pr(&id, &c, &ctx.reading.title, ctx.ui);

        // The verifier's snapshot: its own two-commit repository, base then candidate, with the base's
        // check-tool configuration in the working tree.
        let verify_dir = job_dir.join("verify");
        let (vsnap, tool_config_from_base, prepared) =
            self.verifier_snapshot(&verify_dir, &p, &c, ctx.pin_dir.as_deref())?;
        let check_env = athena_agent::env::build(
            &EnvSpec {
                agents: &jc.config.agents,
                job: id.as_str(),
                job_dir: &job_dir,
                snapshot: vsnap.dir(),
                side: Side::Verify,
                capability_env: &capability_env,
            },
            |key| std::env::var(key).ok(),
        )
        .map_err(anyhow::Error::msg)?;
        let registry = self.state.registry();
        let mut check_runs: Vec<CheckRun> = Vec::new();
        // The statement for the verifier when the check results came from the CI run for the candidate. A
        // resumed job takes its recorded checks and a nested run runs none, so neither carries one.
        let mut reuse: Option<String> = None;
        let mut cleanup: Vec<String> = Vec::new();
        let check_started = Instant::now();
        let changed_for_skip: Vec<String> = closing
            .candidate
            .as_ref()
            .map(|c| c.changes.iter().map(|e| e.path.clone()).collect())
            .unwrap_or_default();
        let resumed_checks = recorded_checks.is_some();
        if !resumed_checks {
            ctx.stages.enter(&id, Stage::Checks);
            // The checks build in their own directory, so the producer's build is idle now: it goes before
            // the first check starts, and the job never holds two full builds at once. A resumed job
            // removed it before it was held.
            self.free_producer_build(ctx, &id);
        }
        if let Some(runs) = recorded_checks {
            ctx.ui.line(
                "resume     the checks passed on this candidate in the job it resumes; they do not run again",
            );
            check_runs = runs;
        } else if self.nested.is_none() {
            // The plan's kind picks the checks and where each result comes from (`routing`). A study is
            // routed by its capability. Skipping is the path rule, which the route applies.
            let kind = if ctx.capability.id() == "study" {
                "study"
            } else {
                ctx.reading.class_of_work.as_str()
            };
            let route =
                crate::routing::route(Some(kind), ctx.capability.checks(jc), &changed_for_skip);
            if route.workflow_run {
                ctx.ui.line(
                    "routing    build job: the workflow's own run is required and not yet performed",
                );
            }
            let pipeline = jc.config.pipeline();
            // The slots' warm target directories exist from the first check on and are never removed with a job.
            self.state
                .ensure_slot_targets(pipeline.max_check_slots as usize)?;
            let exec = SnapExec {
                athena: self,
                snapshot: &vsnap,
                prepared: &prepared,
                env: &check_env,
                registry: &registry,
                job: id.as_str(),
                timeout: std::time::Duration::from_secs(jc.config.budget.check_timeout_s),
                redactor: ctx.redactor,
                cleanup: std::cell::RefCell::new(Vec::new()),
                id: &id,
                ui: ctx.ui,
                min_free_gb: jc.config.min_free_gb(),
                gated: std::cell::Cell::new(false),
                slots: crate::slots::SlotQueue::from_config(&self.state, &pipeline),
                job_dir: &job_dir,
                slot_max_gb: pipeline.slot_max_gb,
                in_loop: false,
            };
            // The candidate was pushed to the job's CI branch above: a GitHub origin gives its push run, read
            // up to `ci_wait_s`; any other repository gives no CI result, with one read and no wait. A green
            // run stands in for the checks, a red run fails them, and anything else runs them here.
            //
            // Free disk space, just before the first check runs here (`SnapExec`). Low space makes builds fail
            // in ways that look like faults in the work, so after the idle build directories are removed,
            // space that is still low holds the job: it is committed with its records and no outcome, stays
            // dispatched, and the next drain resumes it from the kept candidate. It is not a failure of the
            // work and no one needs to run `athena retry`. A CI result that stands in for the checks reaches
            // no check run, so it is never held for disk.
            let routed = self.with_ci_source(&id, jc.config.budget.ci_wait_s, |ci, wait| {
                crate::routing::run_routed_with_record(
                    &route,
                    &c,
                    &changed_for_skip,
                    ci,
                    &exec,
                    wait,
                )
            });
            let (runs, ci_record) = match routed {
                Ok(done) => done,
                Err(e) => {
                    if let Some(low) = e.downcast_ref::<crate::disk::LowDisk>() {
                        let low = *low;
                        let _ = crate::pin::remove_tree(&verify_dir);
                        return Err(self.hold_for_disk(ctx, closing, low));
                    }
                    // No build slot came free in time: the job is held the same way, with no attempt used.
                    if let Some(wait) = e.downcast_ref::<crate::disk::SlotWait>() {
                        let wait = *wait;
                        let _ = crate::pin::remove_tree(&verify_dir);
                        return Err(self.hold_for_slot_wait(ctx, closing, wait));
                    }
                    return Err(e);
                }
            };
            check_runs = runs;
            if let Some(record) = &ci_record {
                ctx.ui.line(&format!(
                    "ci         checks reused from {} for {c}",
                    record.run_address.as_deref().unwrap_or("the CI run")
                ));
                reuse = crate::verify::reuse_statement(record, &c);
            }
            cleanup.extend(exec.cleanup.into_inner());
        } else {
            for spec in ctx.capability.checks(jc) {
                check_runs.push(CheckRun {
                    name: spec.name.clone(),
                    command: spec.run.clone(),
                    exit_code: None,
                    passed: true,
                    tests_ran: None,
                    duration: athena_data::Quantity::measured(
                        0.0,
                        athena_data::Unit::Seconds,
                        "not run",
                    ),
                    output_tail: String::new(),
                    note: Some(
                        "not run: a nested run skips checks; the outer job runs its own".into(),
                    ),
                    failed_tests: Vec::new(),
                    reused: false,
                    revert_for: Vec::new(),
                    queued_s: None,
                    excused_tests: Vec::new(),
                });
            }
        }
        // A check that failed on this job's base commit and fails again is marked pre-existing. A baseline
        // taken on any other commit says nothing about this base.
        let usable_baseline = baseline_for(closing.baseline.as_ref(), p.as_str());
        if !resumed_checks {
            let checks_line: Vec<String> =
                check_runs.iter().map(crate::checks::log_entry).collect();
            ctx.ui.line(&format!(
                "checks     {} ({:.0}s)",
                checks_line.join(" · "),
                check_started.elapsed().as_secs_f64()
            ));
            // A failing test that also fails on the base does not count against the job (D222): the ones the
            // baseline run failed are recorded, and the rest are run again on the base, a bounded number of
            // times, so a test that fails there only sometimes is excused too.
            self.base_rerun(ctx, &job_dir, p.as_str(), &mut check_runs, usable_baseline)?;
            crate::verify::record_excused(&mut check_runs, usable_baseline);
            mark_pre_existing(&mut check_runs, usable_baseline);
            // A check killed at its deadline, with no new failure of any other kind, says nothing about the
            // work: a loaded machine does the same. The job closes as an environment stop that `athena
            // retry` resumes, and the verifier is not started. A real failure in another check still goes
            // on to be judged and rejected.
            if let Some(slow) = crate::checks::held_for_timeout(&check_runs, usable_baseline) {
                let took = slow.duration.value().unwrap_or(0.0).round() as u64;
                let reason = crate::disk::check_timeout_reason(
                    &slow.name,
                    took,
                    jc.config.budget.check_timeout_s,
                    &id,
                );
                let changed_paths = std::mem::take(&mut closing.happened.changed_paths);
                closing.happened = self.failure(ctx, &reason);
                closing.happened.changed_paths = changed_paths;
                closing.happened.verification_passed = None;
                let _ = crate::pin::remove_tree(&verify_dir);
                return Ok(closing);
            }
            // The producer's build directory went before the checks started. When every check passed, a stop
            // from here resumes at the verifier, with these results.
            if check_runs.iter().all(|r| r.passed) {
                built.recorded_checks = Some(check_runs.clone());
                self.write_resume_mark(ctx, &closing, &built);
            }
        }

        // The agent login, before the verifier stage (the replay's two builds are skipped too). A login that
        // cannot renew itself and ends inside the verifier's time limit holds the job; the resume mark written
        // above (or by the producer stage) stays, so the next drain resumes at the checks or the verifier with
        // no new producer run.
        let verifier_limit = Duration::from_secs(jc.config.budget.verifier_timeout_s);
        if let Some(expired) = self.login_gate(verifier_limit) {
            let _ = crate::pin::remove_tree(&verify_dir);
            return Err(self.hold_for_login(ctx, closing, expired));
        }

        // The replay of the newest accepted readings through the base and candidate reading rules. It runs
        // after the checks and the removal of the producer's build directory, and before the gate that
        // measures the disk for the verifier, because it builds twice and removes what it built. It calls no
        // model. A held replay fails the verdict (`judge`); the record is kept either way. This hold is the
        // backstop: the producer's loop measured the same replay while it worked (`loop_replay`), and the
        // hold reuses that measurement only for the same candidate tree and the same accepted readings.
        let replay_record = self.replay_stage(ctx, &id, &p, &c, &check_runs, loop_replay.as_ref());
        closing
            .files
            .push(NewFile::record(&AnyRecord::Replay(Box::new(
                replay_record.clone(),
            ))));

        self.verification_stage(
            ctx,
            accepted,
            closing,
            &built,
            Checked {
                vsnap,
                prepared,
                tool_config_from_base,
                check_runs,
                cleanup,
                replay_record,
                verify_dir,
                capability_env,
                reuse,
            },
        )
    }

    /// The replay record of this job: the newest accepted readings run through the base and candidate builds'
    /// reading rules. It never fails the job and never passes silently: when the replay cannot run, the record
    /// says `no replay: <reason>`. Everything the replay builds is removed before this returns.
    ///
    /// This is the hold at verification and the backstop. The producer's loop runs the same replay while the
    /// producer works ([`Athena::loop_replay`]); `loop_replay` is its last measurement, reused here only when
    /// it covers the same candidate tree and the same accepted readings.
    fn replay_stage(
        &self,
        ctx: &RunContext<'_>,
        id: &JobId,
        base: &str,
        candidate: &str,
        checks: &[CheckRun],
        loop_replay: Option<&LoopReplay>,
    ) -> Replay {
        let run = self.replay_run(ctx, id, base, candidate, checks, loop_replay);
        ctx.ui.line(&match &run.no_replay {
            Some(reason) => format!("replay     {reason}"),
            None => format!(
                "replay     {} of {} accepted readings newly refused{}",
                run.newly_refused.len(),
                run.total,
                if run.held { " (held)" } else { "" }
            ),
        });
        run.record(id, base, candidate)
    }

    fn replay_run(
        &self,
        ctx: &RunContext<'_>,
        id: &JobId,
        base: &str,
        candidate: &str,
        checks: &[CheckRun],
        loop_replay: Option<&LoopReplay>,
    ) -> ReplayRun {
        if !checks.iter().all(|r| r.passed) {
            return ReplayRun::none("a check failed");
        }
        let records = match self
            .head()
            .and_then(|head| Records::current(&self.git, &head))
        {
            Ok(records) => records,
            Err(error) => {
                return ReplayRun::none(&format!("the records could not be read: {error:#}"));
            }
        };
        let cases = replay_cases(&records, Some(id));
        if cases.is_empty() {
            return ReplayRun::none(NO_HISTORY_REASON);
        }
        // Same base, same tree and same readings give the same answer, so the loop's measurement stands in
        // for a second pair of builds. Any difference, or a loop run that was not measured, measures again.
        if let Some(prior) = loop_replay
            && let Ok(tree) = self.git.tree_of(candidate)
        {
            let ids: Vec<JobId> = cases.iter().map(|c| c.job.clone()).collect();
            if prior.covers(&tree, &ids) {
                return prior.run.clone();
            }
        }
        let dir = self.state.job_dir(id).join("replay");
        let timeout = std::time::Duration::from_secs(ctx.jc.config.budget.check_timeout_s);
        let run = match self.replay_checkers(base, candidate, &dir, &dir.join("target"), timeout) {
            Ok((base_checker, candidate_checker)) => replay(
                &cases,
                &*base_checker,
                &*candidate_checker,
                replay_declaration_of(ctx.reading).effective_share(),
            ),
            Err(reason) => ReplayRun::none(&reason),
        };
        let _ = crate::pin::remove_tree(&dir);
        run
    }

    /// The replay of the newest accepted readings, run inside the producer's loop on the work as it stands, so
    /// the producer can still act on the result.
    ///
    /// Root cause this closes: nothing made the producer measure a new or tightened refusal rule against past
    /// accepted readings while it worked. The replay ([`Athena::replay_stage`]) ran once, after the producer
    /// finished, as a hold at verification; a rule that newly refused too many past readings was rejected
    /// after the work was done, and the producer never saw the list or the share. Here the same replay (the
    /// same cases, checkers and limit) runs after each parsed report, and the loop sends the list and the
    /// share back to the producer.
    ///
    /// It runs only when the change list touches `crates/` or the Cargo files
    /// ([`touches_reading_rules`]): a change of documents only cannot alter the compiled reading rules. It
    /// builds the candidate commit, takes a [`crate::slots::Class::Producer`] build slot for the two builds
    /// (into the slot's warm target directory, cleaned afterwards as the checks do), and measures. The
    /// measurement is kept so the hold at verification reuses it for the same tree and readings.
    ///
    /// Anything that stops the replay from running prints `replay     in the loop: no replay: <reason>` and
    /// returns `None`: an empty history, low disk, no free slot, an unbuildable side. That is never a pass and
    /// never a send-back; the hold at verification still measures. Only the kill switch is an error.
    fn loop_replay(&self, ctx: &RunContext<'_>, snapshot: &Snapshot) -> Result<Option<LoopReplay>> {
        let id = ctx.id();
        let paths: Vec<String> = snapshot
            .change_list()?
            .into_iter()
            .map(|c| c.path)
            .collect();
        if !touches_reading_rules(&paths) {
            return Ok(None);
        }
        let skip = |reason: &str| -> Result<Option<LoopReplay>> {
            let run = ReplayRun::none(reason);
            ctx.ui.line(&format!(
                "replay     in the loop: {}",
                run.no_replay.unwrap_or_default()
            ));
            Ok(None)
        };
        let records = match self
            .head()
            .and_then(|head| Records::current(&self.git, &head))
        {
            Ok(records) => records,
            Err(error) => return skip(&format!("the records could not be read: {error:#}")),
        };
        let cases = replay_cases(&records, Some(id));
        if cases.is_empty() {
            return skip(NO_HISTORY_REASON);
        }
        let jc = ctx.jc;
        if self
            .disk_gate(jc.config.min_free_gb(), id, ctx.ui)
            .is_some()
        {
            return skip("free disk space is low");
        }
        let built = self.build_candidate(ctx, snapshot, None)?;
        let (Some(commit), Some(tree)) = (
            built.candidate.candidate_commit,
            built.candidate.candidate_tree,
        ) else {
            return skip("the change builds no candidate");
        };
        let base = ctx.prediction.as_str();

        // The two builds take a build slot, so they count against `max_check_slots` like any other build.
        let pipeline = jc.config.pipeline();
        self.state
            .ensure_slot_targets(pipeline.max_check_slots as usize)?;
        let slots = crate::slots::SlotQueue::from_config(&self.state, &pipeline);
        let slot = match slots.acquire(crate::slots::Class::Producer, &|| self.refuse_if_stopped())
        {
            Ok(slot) => slot,
            Err(error) if error.downcast_ref::<crate::disk::SlotWait>().is_some() => {
                return skip("no build slot was free within build_wait_s");
            }
            Err(error) => return Err(error),
        };
        if slot.waited()
            && self
                .disk_gate(jc.config.min_free_gb(), id, ctx.ui)
                .is_some()
        {
            return skip("free disk space is low");
        }
        let dir = self.state.job_dir(id).join("replay");
        let warm = match self
            .state
            .prepare_slot_target(slot.index(), checks::slot_limit_bytes(pipeline.slot_max_gb))
        {
            Ok(prepared) => {
                if let Some(bytes) = prepared.deleted_bytes {
                    ctx.ui.line(&format!(
                        "disk       build slot {} target directory held {}, over its {} GB limit: deleted, the next build is cold",
                        slot.index(),
                        crate::state::format_bytes(bytes),
                        pipeline.slot_max_gb
                    ));
                }
                Some(prepared.dir)
            }
            Err(error) => {
                ctx.ui.line(&format!(
                    "warning: build slot {} has no usable target directory, so the replay builds cold: {error:#}",
                    slot.index()
                ));
                None
            }
        };
        let target = warm.clone().unwrap_or_else(|| dir.join("target"));
        let timeout = std::time::Duration::from_secs(jc.config.budget.check_timeout_s);
        let checkers = self.replay_checkers(base, &commit, &dir, &target, timeout);
        if warm.is_some()
            && let Err(error) =
                crate::slots::clean_workspace_output(&dir.join("candidate-tree"), &target)
        {
            ctx.ui.line(&format!(
                "warning: could not clean build slot {}, so its target directory is deleted: {error:#}",
                slot.index()
            ));
            if let Err(error) = self.state.reset_slot_target(slot.index()) {
                ctx.ui.line(&format!(
                    "warning: could not delete build slot {}'s target directory: {error:#}",
                    slot.index()
                ));
            }
        }
        drop(slot);
        let declared = replay_declaration_of(ctx.reading).effective_share();
        let run = match checkers {
            Ok((base_checker, candidate_checker)) => {
                replay(&cases, &*base_checker, &*candidate_checker, declared)
            }
            Err(reason) => ReplayRun::none(&reason),
        };
        let _ = crate::pin::remove_tree(&dir);
        if let Some(reason) = &run.no_replay {
            ctx.ui.line(&format!("replay     in the loop: {reason}"));
            return Ok(None);
        }
        let limit = replay_limit_percent(declared);
        ctx.ui.line(&format!(
            "replay     in the loop: {} of {} accepted readings newly refused ({}%, limit {limit}%)",
            run.newly_refused.len(),
            run.total,
            run.newly_refused.len() * 100 / run.total.max(1),
        ));
        let view = replay_view(&run.record(id, base, &commit), ctx.reading);
        Ok(Some(LoopReplay {
            tree,
            cases: cases.iter().map(|c| c.job.clone()).collect(),
            run,
            view,
            limit,
        }))
    }

    /// The base and the candidate reading rules as checkers. In tests the seam comes first, before any other
    /// step. Otherwise each is a build of `athena` from that commit's visible files, in `dir`, probed for the
    /// `check-reading` subcommand. A nested run, a fake driver, a missing package, a failed build or a missing
    /// subcommand is an `Err` with the reason: `no replay`, never a pass. Both builds write into `target`.
    fn replay_checkers(
        &self,
        base: &str,
        candidate: &str,
        dir: &std::path::Path,
        target: &std::path::Path,
        timeout: std::time::Duration,
    ) -> std::result::Result<ReplayCheckers, String> {
        #[cfg(test)]
        if let Some(pair) = crate::replay_seam::current() {
            return Ok(pair);
        }
        if self.nested.is_some() {
            return Err("a nested run builds nothing".into());
        }
        if self.is_fake() {
            return Err("the driver is a fake, so nothing is built".into());
        }
        let mut checkers: Vec<std::rc::Rc<dyn ReadingChecker>> = Vec::new();
        for (side, rev) in [("base", base), ("candidate", candidate)] {
            let tree = dir.join(format!("{side}-tree"));
            crate::pin::remove_tree(&tree)
                .map_err(|e| format!("the {side} tree could not be cleared: {e}"))?;
            std::fs::create_dir_all(&tree)
                .map_err(|e| format!("the {side} tree could not be made: {e}"))?;
            athena_git::snapshot::materialize(&self.git, rev, rev, &tree)
                .map_err(|e| format!("the {side} tree could not be written: {e:#}"))?;
            if !tree.join("crates/athena-cli/Cargo.toml").is_file() {
                return Err(format!(
                    "the {side} tree has no athena-cli package to build"
                ));
            }
            let mut build = std::process::Command::new("cargo");
            build
                .args(["build", "-p", "athena-cli", "--bin", "athena", "--locked"])
                .current_dir(&tree)
                .env("CARGO_TARGET_DIR", target)
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null());
            run_bounded(&mut build, timeout)
                .map_err(|e| format!("the {side} build failed: {e}"))?;
            let bin = dir.join(format!("athena-{side}"));
            std::fs::copy(target.join("debug/athena"), &bin)
                .map_err(|e| format!("the {side} build left no binary: {e}"))?;
            let mut probe = std::process::Command::new(&bin);
            probe
                .args(["check-reading", "--help"])
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null());
            run_bounded(&mut probe, timeout)
                .map_err(|_| format!("the {side} build has no check-reading subcommand"))?;
            checkers.push(std::rc::Rc::new(BinaryChecker::new(bin)));
        }
        let candidate_checker = checkers.pop().expect("two checkers");
        let base_checker = checkers.pop().expect("two checkers");
        Ok((base_checker, candidate_checker))
    }

    /// Marks a failure before verification.
    fn failure(&self, ctx: &RunContext<'_>, reason: &str) -> Happened {
        ctx.ui.line(&format!("failed     {reason}"));
        Happened {
            verification_passed: Some(false),
            changed_paths: BTreeSet::new(),
            wall_time_execution_s: Some(ctx.clock.elapsed().as_secs_f64()),
            state: Some(OutcomeState::Failed),
            reason: None,
        }
        .with_reason(reason)
    }

    fn redact_report(&self, report: ProducerOutput, redactor: &Redactor) -> Result<ProducerReport> {
        let mut text = vec![report.summary.clone()];
        let lists = [
            &report.open_issues,
            &report.mistakes,
            &report.learnings,
            &report.desires,
        ];
        for list in lists {
            text.extend(list.iter().cloned());
        }
        for check in &report.checks_run {
            text.push(check.command.clone());
            text.push(check.note.clone().unwrap_or_default());
        }
        for check in &report.criteria_check {
            text.push(check.criterion.clone());
            text.push(check.evidence.clone());
        }
        if let Some(no_change) = &report.no_change {
            text.push(no_change.detail.clone());
        }
        for revision in &report.revisions {
            text.push(revision.what.clone());
            text.push(revision.reason.clone());
            text.push(revision.evidence.clone());
        }
        redactor.redact_all(&mut text)?;
        let mut it = text.into_iter();
        let summary = it.next().unwrap_or_default();
        let mut take = |n: usize| -> Vec<String> { it.by_ref().take(n).collect() };
        let open_issues = take(report.open_issues.len());
        let mistakes = take(report.mistakes.len());
        let learnings = take(report.learnings.len());
        let desires = take(report.desires.len());
        let mut checks_run = Vec::new();
        for check in &report.checks_run {
            let command = take(1).pop().unwrap_or_default();
            let note = take(1).pop().unwrap_or_default();
            checks_run.push(ReportedCheck {
                command,
                result: check.result.as_str().into(),
                note: (!note.trim().is_empty()).then_some(note),
            });
        }
        let mut criteria_check = Vec::new();
        for check in &report.criteria_check {
            let criterion = take(1).pop().unwrap_or_default();
            let evidence = take(1).pop().unwrap_or_default();
            criteria_check.push(ReportedCriterion {
                criterion,
                status: check.status.as_str().into(),
                evidence,
            });
        }
        let no_change = report.no_change.as_ref().map(|n| NoChange {
            kind: n.kind.as_str().into(),
            detail: take(1).pop().unwrap_or_default(),
        });
        // The reading is a draft: the producer's revisions are kept with their reason. Athena sets the agent;
        // one with a blank reason is dropped here, before anything is stored.
        let mut revisions = Vec::new();
        for revision in &report.revisions {
            let what = take(1).pop().unwrap_or_default();
            let reason = take(1).pop().unwrap_or_default();
            let evidence = take(1).pop().unwrap_or_default();
            revisions.push(Revision {
                what,
                reason,
                evidence,
                agent: Role::Producer,
                paths: revision.paths.clone(),
            });
        }
        let revisions = crate::reading::take_in_revisions(revisions);
        Ok(ProducerReport {
            summary,
            files: report.files,
            checks_run,
            criteria_check,
            open_issues,
            mistakes,
            learnings,
            desires,
            no_change,
            revisions,
        })
    }
}

impl Happened {
    fn with_reason(mut self, reason: &str) -> Happened {
        self.reason = Some(reason.to_string());
        self
    }
}

fn cost_text(record: &Invocation) -> String {
    match record.cost.value() {
        Some(v) => format!("${v:.2}"),
        None => format!("≤ ${:.2} (estimated)", record.cost.upper().unwrap_or(0.0)),
    }
}

/// A stale job's carry through the real core: `Athena::stale_changes`, `retry` and `go` over a real git
/// repository, with scripted agents. The drain's choice to ask for the carry is tested apart, in
/// `athena_cli::drain`'s `stale_carry_tests`.
///
/// The file shapes are those recorded for two jobs that went stale from a sibling's landing (their
/// `candidate.json` change lists and the change lists of the first sibling job named in their landing
/// records): `DISJOINT` is the shape of job 20261108-110309-qbwe with its sibling 20261027-011638-5h3e, which
/// share no file but the changelog, and `OVERLAPPING` is the shape of job 20261106-081018-0j4b with its sibling
/// 20261106-104038-cnaa, which both changed `crates/athena-core/src/checks.rs`. The changelog and decision log
/// files they also changed are left out, so the merge is not made harder than the files named here make it, and
/// file contents, requests and agents are made up: this is the recorded shape of the files, not a replay of
/// a real job.
#[cfg(test)]
mod stale_carry_tests {
    use super::*;
    use crate::capability::{CapabilityCard, CheckSpec, ToolGrant};
    use crate::{Quiet, test_support};
    use athena_agent::fake::{FakeTurn, Script};
    use athena_agent::{AgentInvocation, Usage};
    use athena_data::config::CheckKind;
    use athena_git::Git;
    use serde_json::json;
    use std::collections::BTreeMap;
    use std::sync::atomic::{AtomicBool, AtomicUsize};
    use std::sync::{Arc, Mutex};

    const CRITERION: &str = "the files describe the status view";
    const REQUEST: &str = "describe the status view";

    /// The files a stale job changed, and the files the sibling landing changed while it was verified.
    #[derive(Clone, Copy)]
    struct Shape {
        job: &'static [&'static str],
        sibling: &'static [&'static str],
    }

    const DISJOINT: Shape = Shape {
        job: &[
            "crates/athena-cli/src/display.rs",
            "crates/athena-cli/src/display/status_view.rs",
            "crates/athena-core/src/status.rs",
        ],
        sibling: &[
            "crates/athena-context/src/briefs.rs",
            "docs/design/structure-pass.md",
        ],
    };

    const OVERLAPPING: Shape = Shape {
        job: &[
            "crates/athena-core/src/checks.rs",
            "crates/athena-core/src/gh/client.rs",
            "crates/athena-core/src/gh/tests.rs",
        ],
        sibling: &[
            "crates/athena-core/src/checks.rs",
            "crates/athena-core/src/reading.rs",
        ],
    };

    const BASE: &str = "// base\n";
    const BY_JOB: &str = "// changed by the job\n";
    const BY_SIBLING: &str = "// changed by the sibling\n";
    /// What a producer makes of a file both sides changed.
    const RESOLVED: &str = "// changed by the sibling\n// changed by the job\n";

    /// A capability that edits files and runs one check that passes.
    struct Docs;

    impl Capability for Docs {
        fn id(&self) -> &'static str {
            "study"
        }
        fn card(&self) -> CapabilityCard {
            CapabilityCard {
                id: "study",
                purpose: "describe a demo.",
                when: "for a request to describe a demo.",
                produces: "files describing the demo.",
            }
        }
        fn producer_section(&self) -> athena_context::PromptAsset {
            PRODUCER_FRAME
        }
        fn verifier_section(&self) -> athena_context::PromptAsset {
            VERIFIER_FRAME
        }
        fn producer_grant(&self, _: &JobConfig) -> ToolGrant {
            ToolGrant {
                tools: vec!["Read".into()],
                commands: BTreeMap::new(),
                writes: true,
                permission_mode: "acceptEdits".into(),
            }
        }
        fn verifier_grant(&self, _: &JobConfig) -> ToolGrant {
            ToolGrant {
                tools: vec!["Read".into()],
                commands: BTreeMap::new(),
                writes: false,
                permission_mode: "dontAsk".into(),
            }
        }
        fn checks(&self, _: &JobConfig) -> Vec<CheckSpec> {
            vec![CheckSpec {
                name: "probe".into(),
                run: vec!["true".into()],
                kind: CheckKind::Command,
                skip_when_only: None,
            }]
        }
        fn env(&self, _: &JobConfig) -> BTreeMap<String, String> {
            BTreeMap::new()
        }
        fn admit(&self, _: &ChangeList, _: &JobConfig) -> Vec<PolicyViolation> {
            Vec::new()
        }
    }

    /// A UI that keeps every line, in order.
    #[derive(Default)]
    struct Lines(Mutex<Vec<String>>);

    impl Ui for Lines {
        fn line(&self, text: &str) {
            self.0.lock().unwrap().push(text.to_string());
        }
    }

    /// What the scripted agents did: how often each role ran, the producer prompts, and the one commit a
    /// sibling job's landing makes on the branch while the first job is verified.
    #[derive(Default)]
    struct Seen {
        planner: AtomicUsize,
        producer: AtomicUsize,
        verifier: AtomicUsize,
        producer_prompts: Mutex<Vec<String>>,
        reader_prompts: Mutex<Vec<String>>,
        /// Whether the sibling's commit is still to be made, at the next verifier turn.
        sibling_waits: AtomicBool,
    }

    impl Seen {
        fn runs(&self) -> (usize, usize, usize) {
            let get = |c: &AtomicUsize| c.load(Ordering::SeqCst);
            (get(&self.planner), get(&self.producer), get(&self.verifier))
        }
    }

    /// The script: a reader, a producer that changes the shape's job files (the first time) or resolves the
    /// conflict in the file both sides changed (the retry), and a verifier that passes. A verifier turn first
    /// makes the sibling's commit, if one is waiting, as another job's landing would between this job's
    /// dispatch and its landing.
    fn script(seen: Arc<Seen>, repo: PathBuf, shape: Shape) -> Script {
        let deliverables: Vec<serde_json::Value> = shape
            .job
            .iter()
            .map(|path| json!({ "path": path, "action": "modify", "p": 0.9 }))
            .collect();
        Box::new(move |spec: &AgentInvocation| {
            let mut turn = match spec.role {
                Role::Reader => {
                    seen.reader_prompts
                        .lock()
                        .unwrap()
                        .push(spec.user_prompt.clone());
                    let mut summary = "Describe the status view in its files.".to_string();
                    // A reading of a retry names the job it retries, as a reader that read the request would.
                    if let Some((_, after)) = spec.user_prompt.split_once("try again on ") {
                        let earlier: String = after
                            .chars()
                            .take_while(|c| c.is_ascii_alphanumeric() || *c == '-')
                            .collect();
                        summary =
                            format!("Describe the status view in its files, as job {earlier} did.");
                    }
                    FakeTurn::output(json!({
                        "title": "Describe the status view",
                        "summary": summary,
                        "class_of_work": "docs",
                        "capability": "study",
                        "decline_reason": null,
                        "producer_model": "claude-haiku-5-5",
                        "defaults_applied": [{ "id": "strangers", "how": "plain words" }],
                        "assumptions": [],
                        "question": null,
                        "acceptance_criteria": [{ "text": CRITERION, "kind": "content" }],
                        "deliverables": deliverables,
                        "out_of_scope": ["Other files"],
                        "forecast": {
                            "p_reading_accepted": 0.8,
                            "p_verification_passes": 0.7,
                            "p_user_intervenes": 0.1,
                            "cost_usd": { "p10": 0.05, "p50": 0.2, "p90": 0.8 },
                            "wall_time_s": { "p10": 5.0, "p50": 30.0, "p90": 300.0 },
                            "departures": null
                        }
                    }))
                }
                Role::Producer => {
                    let n = seen.producer.fetch_add(1, Ordering::SeqCst) + 1;
                    seen.producer_prompts
                        .lock()
                        .unwrap()
                        .push(spec.user_prompt.clone());
                    let mut t = FakeTurn::output(json!({
                        "summary": "Described the status view.",
                        "files": shape.job,
                        "checks_run": [],
                        "criteria_check": [
                            { "criterion": CRITERION, "status": "met", "evidence": "read it" }
                        ],
                        "open_issues": [], "mistakes": [], "learnings": [], "desires": []
                    }));
                    // The first producer changes every job file. A second one is seeded with git's merge and
                    // resolves the files both sides changed.
                    t.edits = if n == 1 {
                        shape
                            .job
                            .iter()
                            .map(|path| (path.to_string(), Some(BY_JOB.to_string())))
                            .collect()
                    } else {
                        shape
                            .job
                            .iter()
                            .filter(|path| shape.sibling.contains(path))
                            .map(|path| (path.to_string(), Some(RESOLVED.to_string())))
                            .collect()
                    };
                    t
                }
                Role::Verifier => {
                    seen.verifier.fetch_add(1, Ordering::SeqCst);
                    if seen.sibling_waits.swap(false, Ordering::SeqCst) {
                        let git = Git::at(&repo);
                        for path in shape.sibling {
                            std::fs::create_dir_all(repo.join(path).parent().unwrap()).unwrap();
                            std::fs::write(repo.join(path), BY_SIBLING).unwrap();
                        }
                        git.run(["add", "-A"]).unwrap();
                        git.run([
                            "commit",
                            "-q",
                            "-m",
                            "Land the sibling job\n\nAthena-Job: bootstrap",
                        ])
                        .unwrap();
                    }
                    FakeTurn::output(json!({
                        "verdict": "pass",
                        "criteria": [
                            { "criterion": CRITERION, "met": true, "evidence": "checked", "commands": [] }
                        ],
                        "findings": [],
                        "request_misread": false,
                        "request_misread_reason": null,
                        "summary": "Checked."
                    }))
                }
                Role::Planner | Role::Critic => {
                    seen.planner.fetch_add(1, Ordering::SeqCst);
                    unreachable!("planning is off in this repository")
                }
                Role::Steward => FakeTurn::output(json!({ "items": [] })),
                Role::Audience => FakeTurn::output(json!({ "rating": 3, "findings": [] })),
                Role::Auditor => FakeTurn::output(json!({ "summary": "Fine.", "findings": [] })),
            };
            turn.cost_usd = 0.01;
            turn.usage = Usage {
                input: 1,
                output: 1,
                cache_read: 1,
                cache_write: 1,
            };
            turn
        })
    }

    /// A repository with Athena's own configuration (no planning round, no pinned repository), its defaults,
    /// a README and the job files of `shape` as they stand before the job.
    fn repo(shape: Shape) -> tempfile::TempDir {
        let raw = include_str!("../../../../athena.toml");
        let mut in_job_plan = false;
        let config: String = raw
            .split_inclusive('\n')
            .filter(|line| {
                let key = line.trim_start();
                if key.starts_with('[') {
                    in_job_plan = key.trim_end() == "[job_plan]";
                }
                !(in_job_plan
                    || key.starts_with("repo_url")
                    || key.starts_with("repo_ref")
                    || key.starts_with("planner_revision_"))
            })
            .collect();
        let dir = tempfile::tempdir().unwrap();
        let git = Git::at(dir.path());
        git.run(["init", "-q", "-b", "main"]).unwrap();
        for (key, value) in [
            ("user.name", "Test User"),
            ("user.email", "noreply@example.com"),
            ("commit.gpgsign", "false"),
            ("core.hooksPath", "/dev/null"),
        ] {
            git.run(["config", key, value]).unwrap();
        }
        for (path, text) in [
            ("athena.toml", config.as_str()),
            ("defaults.toml", include_str!("../../../../defaults.toml")),
            ("README.md", "# Demo\n"),
        ] {
            std::fs::write(dir.path().join(path), text).unwrap();
        }
        for path in shape.job {
            std::fs::create_dir_all(dir.path().join(path).parent().unwrap()).unwrap();
            std::fs::write(dir.path().join(path), BASE).unwrap();
        }
        git.run(["add", "-A"]).unwrap();
        git.run([
            "commit",
            "-q",
            "-m",
            "Start a demo repository\n\nAthena-Job: bootstrap",
        ])
        .unwrap();
        dir
    }

    /// An Athena over `repo`, with a sibling landing waiting to be made as the first job is verified.
    fn athena_over(
        repo: &tempfile::TempDir,
        state: &tempfile::TempDir,
        seen: &Arc<Seen>,
        shape: Shape,
    ) -> Athena {
        seen.sibling_waits.store(true, Ordering::SeqCst);
        test_support::make_athena(
            &Git::at(repo.path()),
            &state.path().join("repo"),
            vec![Box::new(Docs)],
            script(seen.clone(), repo.path().to_path_buf(), shape),
        )
    }

    fn finished(result: GoResult) -> Finished {
        match result {
            GoResult::Finished(finished) => *finished,
            GoResult::Reread(_) => panic!("expected the job to finish"),
        }
    }

    fn at_head(athena: &Athena, path: &str) -> String {
        let bytes = athena.git.show_file("HEAD", path).unwrap().unwrap();
        String::from_utf8(bytes).unwrap()
    }

    fn records_of(athena: &Athena) -> Records {
        Records::current(&athena.git, &athena.head().unwrap()).unwrap()
    }

    /// The jobs of `records` that landed.
    fn landed_jobs(records: &Records) -> Vec<String> {
        records
            .jobs
            .iter()
            .filter(|(_, job)| job.state() == JobState::Closed(OutcomeState::Landed))
            .map(|(id, _)| id.clone())
            .collect()
    }

    #[test]
    fn a_job_that_goes_stale_on_a_disjoint_landing_is_carried_and_lands_with_no_producer_run() {
        let repo = repo(DISJOINT);
        let state = tempfile::tempdir().unwrap();
        let seen = Arc::new(Seen::default());
        // A sibling job lands its two files while this job's three files are verified.
        let athena = athena_over(&repo, &state, &seen, DISJOINT);
        let first = athena.ask(REQUEST, &Quiet).unwrap().job;
        let done = finished(athena.go(first.as_str(), AcceptedBy::User, &Quiet).unwrap());
        assert_eq!(done.state, OutcomeState::Stale, "{}", done.reason);
        assert!(
            done.reason.contains("governed content changed"),
            "{}",
            done.reason
        );
        assert_eq!(seen.runs(), (0, 1, 1));
        assert!(landed_jobs(&records_of(&athena)).is_empty());

        // The job's files and the branch's governed changes since its base are disjoint.
        let changes = athena
            .stale_changes(first.as_str())
            .unwrap()
            .expect("a stale job with a kept candidate");
        assert_eq!(changes.candidate, DISJOINT.job);
        assert_eq!(changes.main, DISJOINT.sibling);

        // The retry carries the candidate: no planner and no producer run, checks and verifier on the merge.
        let (retry, _) = athena.retry(first.as_str(), &Quiet).unwrap();
        assert_eq!(retry.reader_error, None);
        let request = records_of(&athena).jobs[retry.job.as_str()]
            .request
            .as_ref()
            .unwrap()
            .text
            .clone();
        assert_eq!(request, format!("try again on {first}"));
        let ui = Lines::default();
        let done = finished(
            athena
                .go(retry.job.as_str(), AcceptedBy::User, &ui)
                .unwrap(),
        );
        assert_eq!(done.state, OutcomeState::Landed, "{}", done.reason);
        assert_eq!(seen.runs(), (0, 1, 2), "no new producer run");
        let said = ui.0.lock().unwrap().clone();
        for step in ["merge      ", "checks     "] {
            assert!(
                said.iter().any(|l| l.starts_with(step)),
                "{step}: {said:#?}"
            );
        }
        assert!(done.verification.is_some());
        // The branch holds the sibling's files and the job's, and the retry is the landed job.
        for path in DISJOINT.job {
            assert_eq!(at_head(&athena, path), BY_JOB, "{path}");
        }
        for path in DISJOINT.sibling {
            assert_eq!(at_head(&athena, path), BY_SIBLING, "{path}");
        }
        assert_eq!(landed_jobs(&records_of(&athena)), [retry.job.to_string()]);
        // Nothing is stale any more: the first job is closed stale, and the retry is not a stale job.
        assert!(athena.stale_changes(retry.job.as_str()).unwrap().is_none());
    }

    #[test]
    fn a_job_that_goes_stale_on_an_overlapping_landing_gets_one_retry_with_its_request_kept_and_lands_nothing_before_it_is_verified()
     {
        let repo = repo(OVERLAPPING);
        let state = tempfile::tempdir().unwrap();
        let seen = Arc::new(Seen::default());
        // The sibling changes checks.rs, which this job changed too.
        let athena = athena_over(&repo, &state, &seen, OVERLAPPING);
        let first = athena.ask(REQUEST, &Quiet).unwrap().job;
        let done = finished(athena.go(first.as_str(), AcceptedBy::User, &Quiet).unwrap());
        assert_eq!(done.state, OutcomeState::Stale, "{}", done.reason);
        let changes = athena
            .stale_changes(first.as_str())
            .unwrap()
            .expect("a stale job with a kept candidate");
        assert_eq!(changes.candidate, OVERLAPPING.job);
        assert_eq!(changes.main, OVERLAPPING.sibling);
        // Nothing landed: no job is landed, and the branch holds only the sibling's change to checks.rs.
        assert!(landed_jobs(&records_of(&athena)).is_empty());
        let checks = "crates/athena-core/src/checks.rs";
        assert_eq!(at_head(&athena, checks), BY_SIBLING);
        assert_eq!(
            at_head(&athena, "crates/athena-core/src/gh/client.rs"),
            BASE
        );

        // One retry, with the request kept: it names the job it retries, and its producer is seeded with
        // the conflict and the original request.
        let (retry, _) = athena.retry(first.as_str(), &Quiet).unwrap();
        let records = records_of(&athena);
        assert_eq!(records.request_jobs().len(), 2, "the job and its one retry");
        assert_eq!(
            records.jobs[retry.job.as_str()]
                .request
                .as_ref()
                .unwrap()
                .text,
            format!("try again on {first}")
        );
        assert!(landed_jobs(&records).is_empty(), "the retry is not run yet");
        let done = finished(
            athena
                .go(retry.job.as_str(), AcceptedBy::User, &Quiet)
                .unwrap(),
        );
        assert_eq!(done.state, OutcomeState::Landed, "{}", done.reason);
        assert_eq!(seen.runs(), (0, 2, 2), "the conflict started a producer");
        // The retry's reader saw the original request, and its producer got the conflict and the goal.
        let readers = seen.reader_prompts.lock().unwrap().clone();
        assert!(
            readers.last().unwrap().contains(REQUEST),
            "{}",
            readers.last().unwrap()
        );
        let prompts = seen.producer_prompts.lock().unwrap().clone();
        assert!(
            prompts[1].contains("candidate conflicts with the branch tip")
                && prompts[1].contains("Describe the status view in its files")
                && prompts[1].contains(&format!("> {checks}")),
            "{}",
            prompts[1]
        );
        // The retry landed after its own checks and verifier, on the merged tree.
        assert_eq!(at_head(&athena, checks), RESOLVED);
        assert_eq!(
            at_head(&athena, "crates/athena-core/src/gh/client.rs"),
            BY_JOB
        );
        assert_eq!(landed_jobs(&records_of(&athena)), [retry.job.to_string()]);
    }
}

#[cfg(test)]
mod tests;
