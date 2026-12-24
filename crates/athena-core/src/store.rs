//! Reading the records at a commit, and deriving state from them (design §5.1 principle 3).
//!
//! No record holds a mutable status. A job's state is a function of which of its records exist.

use crate::plan::Priority;
use anyhow::{Result, anyhow, bail};
use athena_data::records::{
    AnyRecord, Baseline, Candidate, Correction, Critique, DecisionState, DecisionStateKind,
    DefaultExpectations, FailureClass, HoldRecord, HoldState, HostError, Intervention,
    IntrospectionRecord, Invocation, Job, JobPlan, Outcome, OutcomeState, PriorityRecord,
    ProposalRecord, Reading, Replay, Request, Resolution, Restart, Role, Score, Verification,
    fold_decision_states,
};
use athena_data::{JobId, RecordId};
use athena_gate::records::RecordSet;
use athena_git::Git;
use std::collections::BTreeMap;
use std::path::Path;

/// Every record of one job.
#[derive(Debug, Clone, Default)]
pub struct JobRecords {
    pub id: Option<JobId>,
    pub request: Option<Request>,
    pub readings: Vec<Reading>,
    pub corrections: Vec<Correction>,
    /// The user's priority records, by `n` (`athena.priority/1`); the latest wins.
    pub priorities: Vec<PriorityRecord>,
    /// The user's hold records, by `n` (`athena.hold/1`); the latest wins. See [`JobRecords::on_hold`].
    pub holds: Vec<HoldRecord>,
    pub job: Option<Job>,
    /// The model invocations recorded under this job. This is a PARTIAL source for measuring usage: the
    /// steward's, the audience's and the auditor's runs are never in it (they are kept apart in
    /// [`Records::steward_runs`], [`Records::audience_runs`] and [`Records::auditor_runs`]). A measure of
    /// which roles ran must read [`Records::all_invocations`], not this list.
    pub invocations: Vec<Invocation>,
    pub candidate: Option<Candidate>,
    pub verification: Option<Verification>,
    pub outcome: Option<Outcome>,
    /// An outcome after `blocked`: the late landing, or the abandonment.
    pub later_outcome: Option<Outcome>,
    pub scores: Vec<Score>,
    /// The job's plans, by round (`athena.job-plan/1`).
    pub plans: Vec<JobPlan>,
    /// The critiques of those plans, by round (`athena.critique/1`).
    pub critiques: Vec<Critique>,
    /// The checks run on the base commit before the producer (`athena.baseline/1`). Recorded only.
    pub baseline: Option<Baseline>,
    /// The replay of the newest accepted readings through the candidate's reading rules (`athena.replay/1`).
    pub replay: Option<Replay>,
    pub briefs: BTreeMap<String, String>,
}

/// A job's state, derived from its records.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobState {
    /// Requested for later and not read yet (`athena ask --later`); `go` reads it.
    Queued,
    /// Read (or being read); waiting for `go`, a correction, or `close`.
    Proposed,
    /// No capability fits; waiting for a correction or `close`.
    Declined,
    /// Dispatched with no closing record: running, or interrupted if no process owns it.
    Dispatched,
    /// Verified, but the landing was refused by local edits; `go` retries it.
    Blocked,
    /// A terminal outcome.
    Closed(OutcomeState),
}

impl JobState {
    pub fn name(self) -> &'static str {
        match self {
            JobState::Queued => "queued",
            JobState::Proposed => "proposed",
            JobState::Declined => "declined",
            JobState::Dispatched => "dispatched",
            JobState::Blocked => "blocked",
            JobState::Closed(state) => state.as_str(),
        }
    }
}

impl JobRecords {
    pub fn id(&self) -> &JobId {
        self.id.as_ref().expect("job records always carry their id")
    }

    pub fn latest_reading(&self) -> Option<&Reading> {
        self.readings.last()
    }

    pub fn reading(&self, n: u32) -> Option<&Reading> {
        self.readings.iter().find(|r| r.n == n)
    }

    /// How soon the job should be worked, in order of precedence: the latest priority record
    /// (`athena priority`); a `Priority:` line in the request's words; urgent when the latest reading gave an
    /// urgent reason; else normal. Plan and status both read it here, so they cannot disagree.
    pub fn priority(&self) -> Priority {
        if let Some(p) = self
            .priorities
            .iter()
            .max_by_key(|p| p.n)
            .and_then(|p| Priority::parse(&p.priority))
        {
            return p;
        }
        let from_words = Priority::from_text(self.request.as_ref().map_or("", |r| r.text.as_str()));
        if from_words != Priority::Normal {
            return from_words;
        }
        if self
            .latest_reading()
            .is_some_and(|r| r.urgent_reason.is_some())
        {
            return Priority::Urgent;
        }
        Priority::Normal
    }

    /// The latest hold record (highest `n`), if the job has any.
    pub fn latest_hold(&self) -> Option<&HoldRecord> {
        self.holds.iter().max_by_key(|h| h.n)
    }

    /// True when the user has put the job on hold (`athena hold`) and not released it, and the job is one
    /// drain works: queued, proposed (read) or dispatched (interrupted). Drain never dispatches such a job,
    /// whatever its priority. A job that is closed, declined or blocked is not in drain's queue, so a hold on
    /// it changes nothing and is not reported.
    pub fn on_hold(&self) -> bool {
        self.latest_hold()
            .is_some_and(|h| h.state == HoldState::OnHold)
            && matches!(
                self.state(),
                JobState::Queued | JobState::Proposed | JobState::Dispatched
            )
    }

    /// True when the job has a verification record whose final verdict is a pass: the independent check of its
    /// candidate is done and accepted, whatever became of its landing. The drain's sweep of unmerged work
    /// ([`crate::steward::landable_from`]) reads it, so verified work is landed and never run again.
    pub fn verified_pass(&self) -> bool {
        self.verification
            .as_ref()
            .is_some_and(|v| v.final_verdict == athena_data::records::Verdict::Pass)
    }

    pub fn state(&self) -> JobState {
        if let Some(later) = &self.later_outcome {
            return JobState::Closed(later.state);
        }
        if let Some(outcome) = &self.outcome {
            return if outcome.state == OutcomeState::Blocked {
                JobState::Blocked
            } else {
                JobState::Closed(outcome.state)
            };
        }
        if self.job.is_some() {
            return JobState::Dispatched;
        }
        if self.readings.is_empty() && self.invocations.is_empty() {
            return JobState::Queued;
        }
        match self.latest_reading() {
            Some(r) if r.capability.is_none() => JobState::Declined,
            _ => JobState::Proposed,
        }
    }

    /// The authoritative score: the latest by time.
    pub fn latest_score(&self) -> Option<&Score> {
        self.scores.iter().max_by_key(|s| s.at)
    }

    /// The next invocation sequence number.
    pub fn next_seq(&self) -> u32 {
        self.invocations.iter().map(|i| i.seq).max().unwrap_or(0) + 1
    }

    /// The title to show: the latest reading's, else the request's first line
    /// that is not a Priority line ([`crate::plan::title_line`]).
    pub fn title(&self) -> String {
        match (self.latest_reading(), &self.request) {
            (Some(r), _) => r.title.clone(),
            (None, Some(req)) => {
                crate::truncate_at_word(crate::plan::title_line(&req.text), crate::SUBJECT_MAX)
            }
            _ => String::new(),
        }
    }

    /// The class of work, once read.
    pub fn class(&self) -> Option<&str> {
        self.job
            .as_ref()
            .and_then(|j| j.class_of_work.as_deref())
            .or_else(|| self.latest_reading().map(|r| r.class_of_work.as_str()))
    }

    /// The sum of every invocation's cost (best value or lower bound).
    pub fn spent_usd(&self) -> f64 {
        positive_zero(self.invocations.iter().map(|i| i.cost.best_lower()).sum())
    }

    fn add(&mut self, path: &str, record: AnyRecord) {
        match record {
            AnyRecord::Request(r) => self.request = Some(r),
            AnyRecord::Reading(r) => self.readings.push(*r),
            AnyRecord::Correction(c) => self.corrections.push(c),
            AnyRecord::Priority(p) => self.priorities.push(p),
            AnyRecord::Hold(h) => self.holds.push(h),
            AnyRecord::Job(j) => self.job = Some(*j),
            AnyRecord::Invocation(i) => self.invocations.push(*i),
            AnyRecord::Candidate(c) | AnyRecord::Candidate2(c) => self.candidate = Some(*c),
            AnyRecord::Verification(v) => self.verification = Some(*v),
            AnyRecord::Outcome(o) if o.after_blocked => self.later_outcome = Some(*o),
            AnyRecord::Outcome(o) => self.outcome = Some(*o),
            AnyRecord::Score(s) => self.scores.push(*s),
            AnyRecord::JobPlan(p) => self.plans.push(*p),
            AnyRecord::Critique(c) => self.critiques.push(*c),
            AnyRecord::Baseline(b) => self.baseline = Some(*b),
            AnyRecord::Replay(r) => self.replay = Some(*r),
            other => {
                let _ = (path, other);
            }
        }
    }

    fn sort(&mut self) {
        self.readings.sort_by_key(|r| r.n);
        self.corrections.sort_by_key(|c| c.n);
        self.priorities.sort_by_key(|p| p.n);
        self.holds.sort_by_key(|h| h.n);
        self.invocations.sort_by_key(|i| i.seq);
        self.scores.sort_by_key(|s| s.at);
        self.plans.sort_by_key(|p| p.round);
        self.critiques.sort_by_key(|c| c.round);
    }
}

/// `value`, with a negative zero (what summing no values gives) made positive, so nothing shows `$-0.00`.
pub fn positive_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

/// Every record at one commit.
///
/// Model invocations are split over four places: `jobs[..].invocations` (reader, producer, verifier, planner,
/// critic) and the three lists `steward_runs`, `audience_runs` and `auditor_runs`. The steward, audience and
/// auditor runs are NOT in any job's list. Anything that asks which roles ran, or how much, reads
/// [`Records::all_invocations`].
#[derive(Debug, Clone, Default)]
pub struct Records {
    pub jobs: BTreeMap<String, JobRecords>,
    pub interventions: Vec<Intervention>,
    pub restarts: Vec<Restart>,
    pub resolutions: Vec<Resolution>,
    /// Refused host calls, oldest first.
    pub host_errors: Vec<HostError>,
    /// Changes of a decision's state, oldest first; fold them with [`Records::decision_state`].
    pub decision_states: Vec<DecisionState>,
    /// What each default assumes and watches, oldest first.
    pub default_expectations: Vec<DefaultExpectations>,
    /// Introspections, oldest first.
    pub introspections: Vec<IntrospectionRecord>,
    /// The class registry: one record per class, oldest first.
    pub classes: Vec<FailureClass>,
    /// Every defaults-proposal record, oldest first; fold them with `proposals::current`.
    pub proposals: Vec<ProposalRecord>,
    /// Every class-label record (`crate::labeled`), in file order.
    pub class_labels: Vec<athena_data::records::ClassLabel>,
    /// Every recorded role definition, in file order.
    pub roles: Vec<athena_data::roles::RoleDefinition>,
    /// Every work item a role queued, in file order.
    pub work_items: Vec<athena_data::records::WorkItem>,
    /// Every decision on a work item (`crate::work_decisions`), in file order.
    pub work_decisions: Vec<athena_data::records::WorkDecision>,
    /// The steward's model invocations, oldest first. A steward run is no job, so its invocation is kept apart
    /// from `jobs` and never shows as work to do.
    pub steward_runs: Vec<Invocation>,
    /// Every audience rating, oldest first; the last is the latest.
    pub audience_ratings: Vec<athena_data::records::AudienceRating>,
    /// The audience's model invocations, oldest first, kept apart from `jobs` as the steward's are.
    pub audience_runs: Vec<Invocation>,
    /// Every audit of a job's outcome (`crate::auditor`), oldest first.
    pub audits: Vec<athena_data::records::Audit>,
    /// Every Hestia sweep (`crate::hestia`), oldest first; the last is the latest.
    pub hestia_sweeps: Vec<athena_data::records::HestiaSweep>,
    /// The auditor's model invocations, oldest first, kept apart from `jobs` as the audience's are.
    pub auditor_runs: Vec<Invocation>,
    /// Every code-health baseline (`crate::code_health`), oldest first; the last is the latest.
    pub code_health_baselines: Vec<athena_data::records::CodeHealthBaseline>,
    /// Every throughput review (`crate::hestia`), oldest first; the last is the latest.
    pub throughput_reviews: Vec<athena_data::records::ThroughputReview>,
    /// Every build measurement (`crate::disk`), oldest first; the last is the latest.
    pub build_measurements: Vec<athena_data::records::BuildMeasurement>,
    /// Every design-surface inventory (`crate::design_surface`), oldest first; the last is the latest.
    pub design_surfaces: Vec<athena_data::records::DesignSurface>,
    /// Every focus record (`athena focus`), by `n`; the last is the current focus.
    pub focus: Vec<athena_data::records::FocusRecord>,
    /// Landing records (`landings/`, written after each merge), oldest first. Read from the tree itself and
    /// from the local records branch; one that cannot be read is left out, so a missing branch reads as none.
    pub landings: Vec<athena_data::history::Landing>,
    /// Files that are not acceptable records, by path.
    pub invalid: Vec<String>,
}

/// The tip of the local records branch when job records live on it as seen from `treeish`: `treeish`'s
/// `athena.toml` names a `[history] cutover_job` and the branch exists. `None` before the cutover.
pub fn records_tip_for(git: &Git, treeish: &str) -> Option<String> {
    crate::gh::cutover_job_for(git, treeish)?;
    athena_git::records_branch::RecordsWriter::new(git)
        .tip()
        .ok()
        .flatten()
}

/// The checked record files that are current at `treeish`: [`RecordSet::current`] with the records branch
/// tip when records live on it ([`records_tip_for`]).
pub fn current_record_set(git: &Git, treeish: &str) -> Result<RecordSet> {
    let tip = records_tip_for(git, treeish);
    Ok(RecordSet::current(git, treeish, tip.as_deref())?)
}

/// The files under `landings/` in `treeish`, as (path, bytes); an absent directory or an unreadable file
/// counts nothing.
fn landing_files_in(git: &Git, treeish: &str) -> Vec<(String, Vec<u8>)> {
    let Ok(entries) = git.ls_tree_under(treeish, "landings") else {
        return Vec::new();
    };
    let entries: Vec<_> = entries.into_iter().filter(|e| e.kind == "blob").collect();
    let oids: Vec<String> = entries.iter().map(|e| e.oid.clone()).collect();
    let Ok(blobs) = git.cat_blobs(&oids) else {
        return Vec::new();
    };
    entries
        .into_iter()
        .map(|e| e.path)
        .zip(blobs)
        .collect::<Vec<_>>()
}

/// Every landing file [`Records::load`] reads: those in the tree itself, then those at the local records
/// branch's tip, as (path, bytes). The same path can appear twice; [`Records::from_parts`] drops repeated ids.
pub(crate) fn landing_files(git: &Git, treeish: &str) -> Vec<(String, Vec<u8>)> {
    let mut files = landing_files_in(git, treeish);
    if let Ok(Some(tip)) = athena_git::records_branch::RecordsWriter::new(git).tip() {
        files.extend(landing_files_in(git, &tip));
    }
    files
}

/// The files under `dir/<sub>` as (path relative to `dir`, bytes), sorted by path. An absent directory is empty.
fn read_files_under(dir: &Path, sub: &str) -> Result<Vec<(String, Vec<u8>)>> {
    fn walk(root: &Path, at: &Path, out: &mut Vec<(String, Vec<u8>)>) -> Result<()> {
        let Ok(entries) = std::fs::read_dir(at) else {
            return Ok(());
        };
        for entry in entries {
            let path = entry?.path();
            if path.is_dir() {
                walk(root, &path, out)?;
            } else {
                let relative = path
                    .strip_prefix(root)
                    .expect("walked paths are under the root")
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy().into_owned())
                    .collect::<Vec<_>>()
                    .join("/");
                out.push((relative, std::fs::read(&path)?));
            }
        }
        Ok(())
    }
    let mut files = Vec::new();
    walk(dir, &dir.join(sub), &mut files)?;
    files.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(files)
}

fn job_of(record: &AnyRecord) -> Option<&JobId> {
    match record {
        AnyRecord::Request(r) => Some(&r.job),
        AnyRecord::Reading(r) => Some(&r.job),
        AnyRecord::Correction(r) => Some(&r.job),
        AnyRecord::Priority(r) => Some(&r.job),
        AnyRecord::Hold(r) => Some(&r.job),
        AnyRecord::Job(r) => Some(&r.id),
        AnyRecord::Invocation(r) => Some(&r.job),
        AnyRecord::Candidate(r) | AnyRecord::Candidate2(r) => Some(&r.job),
        AnyRecord::Verification(r) => Some(&r.job),
        AnyRecord::Outcome(r) => Some(&r.job),
        AnyRecord::Score(r) => Some(&r.job),
        AnyRecord::JobPlan(r) => Some(&r.job),
        AnyRecord::Critique(r) => Some(&r.job),
        AnyRecord::Baseline(r) => Some(&r.job),
        AnyRecord::Replay(r) => Some(&r.job),
        _ => None,
    }
}

impl Records {
    /// Loads every record in `treeish`.
    pub fn load(git: &Git, treeish: &str) -> Result<Records> {
        let set = RecordSet::load(git, treeish)?;
        Ok(Records::from_parts(&set, &landing_files(git, treeish)))
    }

    /// Loads every record from an evidence snapshot directory (`records/` and `landings/` under `dir`), through
    /// the same assembly as [`Records::load`], so both give the same records for the same files.
    pub fn load_dir(dir: &Path) -> Result<Records> {
        let set = RecordSet::load_dir(dir)?;
        let landings = read_files_under(dir, "landings")?;
        Ok(Records::from_parts(&set, &landings))
    }

    /// Loads the current records (D111): the `athena/records` worktree at `worktree` when that directory
    /// exists, and `records/` in `treeish` (as [`Records::load`]) only when it is absent. An existing
    /// worktree is read as it is, even when empty, so a broken one is not hidden behind in-tree records.
    ///
    /// Landings come only from the worktree's `landings/`: they are not merged with the local records
    /// branch's tip as [`Records::load`] does, so the writer must keep the worktree at the branch tip.
    pub fn load_current(git: &Git, treeish: &str, worktree: &Path) -> Result<Records> {
        if worktree.is_dir() {
            Records::load_dir(worktree)
        } else {
            Records::current(git, treeish)
        }
    }

    /// Loads the current records at `treeish` (D111). Before the cutover, or with no local `athena/records`,
    /// this is [`Records::load`]. After it, job records live on the branch, so the records are the tip's
    /// `records/` files plus the `records/` files at `treeish` whose path the tip lacks (written to the work
    /// branch after the cutover and before records moved). It takes no lock and no network.
    ///
    /// [`Records::load`] keeps its meaning: every record in `treeish`, for the checks that judge a named
    /// commit. A reader of the current state calls this.
    pub fn current(git: &Git, treeish: &str) -> Result<Records> {
        let tip = records_tip_for(git, treeish);
        let set = RecordSet::current(git, treeish, tip.as_deref())?;
        Ok(Records::from_parts(&set, &landing_files(git, treeish)))
    }

    /// Assembles the records from the checked files under `records/` and the files under `landings/`.
    pub(crate) fn from_parts(set: &RecordSet, landing_files: &[(String, Vec<u8>)]) -> Records {
        let mut records = Records::default();
        for file in &set.files {
            if file.error.is_some() {
                records.invalid.push(file.path.clone());
                continue;
            }
            if let Some(name) = file.path.strip_suffix(".md")
                && let Some((dir, brief)) = name.rsplit_once('/')
                && let Some(job) = dir.rsplit('/').next().and_then(|id| JobId::parse(id).ok())
            {
                let entry = records.jobs.entry(job.as_str().to_string()).or_default();
                entry.id.get_or_insert(job);
                entry.briefs.insert(
                    brief.to_string(),
                    String::from_utf8_lossy(&file.bytes).into_owned(),
                );
                continue;
            }
            let Some(record) = file.record.clone() else {
                continue;
            };
            match record {
                AnyRecord::Intervention(i) => records.interventions.push(i),
                AnyRecord::Restart(r) => records.restarts.push(r),
                AnyRecord::Resolution(r) => records.resolutions.push(r),
                AnyRecord::HostError(h) => records.host_errors.push(h),
                AnyRecord::DecisionState(d) => records.decision_states.push(d),
                AnyRecord::DefaultExpectations(e) => records.default_expectations.push(e),
                AnyRecord::Introspection(i) => records.introspections.push(*i),
                AnyRecord::FailureClass(c) => records.classes.push(c),
                AnyRecord::DefaultsProposal(p) => records.proposals.push(*p),
                AnyRecord::ClassLabel(l) => records.class_labels.push(l),
                AnyRecord::Role(r) => records.roles.push(*r),
                AnyRecord::WorkItem(w) => records.work_items.push(*w),
                AnyRecord::WorkDecision(d) => records.work_decisions.push(d),
                AnyRecord::AudienceRating(a) => records.audience_ratings.push(*a),
                AnyRecord::Audit(a) => records.audits.push(*a),
                AnyRecord::HestiaSweep(s) => records.hestia_sweeps.push(*s),
                AnyRecord::CodeHealthBaseline(b) => records.code_health_baselines.push(b),
                AnyRecord::ThroughputReview(t) => records.throughput_reviews.push(*t),
                AnyRecord::BuildMeasurement(m) => records.build_measurements.push(*m),
                AnyRecord::DesignSurface(d) => records.design_surfaces.push(*d),
                AnyRecord::Focus(f) => records.focus.push(f),
                AnyRecord::Invocation(i) if i.role == Role::Auditor => {
                    records.auditor_runs.push(*i);
                }
                AnyRecord::Invocation(i) if i.role == Role::Steward => {
                    records.steward_runs.push(*i);
                }
                AnyRecord::Invocation(i) if i.role == Role::Audience => {
                    records.audience_runs.push(*i);
                }
                other => {
                    let job = job_of(&other)
                        .expect("every other record names its job")
                        .clone();
                    let entry = records.jobs.entry(job.as_str().to_string()).or_default();
                    entry.id.get_or_insert(job);
                    entry.add(&file.path, other);
                }
            }
        }
        for job in records.jobs.values_mut() {
            job.sort();
        }
        let mut landings: Vec<athena_data::history::Landing> = landing_files
            .iter()
            .filter_map(|(_, bytes)| {
                match athena_data::history::HistoryRecord::parse(&String::from_utf8_lossy(bytes)) {
                    Ok(athena_data::history::HistoryRecord::Landing(l)) => Some(l),
                    _ => None,
                }
            })
            .collect();
        landings.sort_by(|a, b| (a.created_at, &a.id).cmp(&(b.created_at, &b.id)));
        landings.dedup_by(|a, b| a.id == b.id);
        records.landings = landings;
        records.steward_runs.sort_by_key(|i| i.started_at);
        records.audience_runs.sort_by_key(|i| i.started_at);
        records.auditor_runs.sort_by_key(|i| i.started_at);
        records
            .audits
            .sort_by(|a, b| (a.at, &a.id).cmp(&(b.at, &b.id)));
        records
            .hestia_sweeps
            .sort_by(|a, b| (a.at, &a.id).cmp(&(b.at, &b.id)));
        records
            .audience_ratings
            .sort_by(|a, b| (a.at, &a.id).cmp(&(b.at, &b.id)));
        records
            .code_health_baselines
            .sort_by(|a, b| (a.at, &a.id).cmp(&(b.at, &b.id)));
        records
            .throughput_reviews
            .sort_by(|a, b| (a.at, &a.id).cmp(&(b.at, &b.id)));
        records
            .build_measurements
            .sort_by(|a, b| (a.at, &a.id).cmp(&(b.at, &b.id)));
        records
            .design_surfaces
            .sort_by(|a, b| (a.at, &a.id).cmp(&(b.at, &b.id)));
        records.focus.sort_by_key(|f| f.n);
        records.interventions.sort_by_key(|i| i.at);
        records.restarts.sort_by_key(|r| r.at);
        records
            .host_errors
            .sort_by(|a, b| (a.at, &a.id).cmp(&(b.at, &b.id)));
        records
            .decision_states
            .sort_by(|a, b| (a.at, &a.id).cmp(&(b.at, &b.id)));
        records
            .default_expectations
            .sort_by(|a, b| (a.at, &a.id).cmp(&(b.at, &b.id)));
        records
            .introspections
            .sort_by(|a, b| (a.at, &a.id).cmp(&(b.at, &b.id)));
        records
            .classes
            .sort_by(|a, b| (a.at, &a.id).cmp(&(b.at, &b.id)));
        records
            .proposals
            .sort_by(|a, b| (a.at, &a.record).cmp(&(b.at, &b.record)));
        records
    }

    /// Jobs other than the bootstrap, newest first.
    pub fn request_jobs(&self) -> Vec<&JobRecords> {
        let mut jobs: Vec<&JobRecords> =
            self.jobs.values().filter(|j| j.id().is_request()).collect();
        jobs.sort_by(|a, b| b.id().as_str().cmp(a.id().as_str()));
        jobs
    }

    /// Every model invocation in the records, from every place they are kept: each job's `invocations`, then
    /// `steward_runs`, `audience_runs` and `auditor_runs`. The steward, audience and auditor runs are in no
    /// job's list, so a usage measure that reads only `jobs[..].invocations` never sees those roles. Use this
    /// for any question of which roles ran or how often. A test (`all_invocations_covers_every_loaded_invocation`)
    /// fails if a record kind of invocation is loaded but missing here.
    pub fn all_invocations(&self) -> impl Iterator<Item = &Invocation> {
        self.jobs
            .values()
            .flat_map(|j| j.invocations.iter())
            .chain(self.steward_runs.iter())
            .chain(self.audience_runs.iter())
            .chain(self.auditor_runs.iter())
    }

    /// Resolves a job reference: a full id, a unique suffix, or `latest`.
    pub fn resolve(&self, reference: &str) -> Result<JobId> {
        if reference == "latest" {
            return self
                .request_jobs()
                .first()
                .map(|j| j.id().clone())
                .ok_or_else(|| {
                    anyhow!("there are no jobs yet; start one with `athena ask \"<request>\"`")
                });
        }
        if let Ok(id) = JobId::parse(reference)
            && self.jobs.contains_key(id.as_str())
        {
            return Ok(id);
        }
        let matches: Vec<&JobRecords> = self
            .jobs
            .values()
            .filter(|j| j.id().as_str().ends_with(reference))
            .collect();
        match matches.as_slice() {
            [one] => Ok(one.id().clone()),
            [] => bail!("no job matches {reference:?}; `athena status` lists them"),
            many => bail!(
                "{reference:?} matches {} jobs ({}); give more of the id",
                many.len(),
                many.iter()
                    .map(|j| j.id().as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        }
    }

    /// Interventions that name a job.
    pub fn interventions_for(&self, job: &JobId) -> Vec<&Intervention> {
        self.interventions
            .iter()
            .filter(|i| i.job.as_ref() == Some(job))
            .collect()
    }

    /// Whether a record id is already used.
    pub fn has_record_id(&self, id: &RecordId) -> bool {
        self.interventions.iter().any(|i| &i.id == id)
            || self.restarts.iter().any(|r| &r.id == id)
            || self.resolutions.iter().any(|r| &r.id == id)
            || self.host_errors.iter().any(|r| &r.id == id)
            || self.decision_states.iter().any(|r| &r.id == id)
            || self.default_expectations.iter().any(|r| &r.id == id)
            || self.introspections.iter().any(|r| &r.id == id)
            || self.classes.iter().any(|r| &r.id == id)
            || self.proposals.iter().any(|r| &r.record == id)
            || self.work_items.iter().any(|r| &r.id == id)
            || self.work_decisions.iter().any(|r| &r.id == id)
            || self.hestia_sweeps.iter().any(|r| &r.id == id)
            || self.throughput_reviews.iter().any(|r| &r.id == id)
            || self.build_measurements.iter().any(|r| &r.id == id)
            || self.design_surfaces.iter().any(|r| &r.id == id)
    }

    /// The current state of each decision, folded from its append-only state records.
    pub fn decision_state(&self) -> BTreeMap<String, DecisionStateKind> {
        fold_decision_states(&self.decision_states)
    }

    /// The current focus: the focus record with the highest `n`, if any was set.
    pub fn current_focus(&self) -> Option<&athena_data::records::FocusRecord> {
        self.focus.iter().max_by_key(|f| f.n)
    }

    /// The newest `athena.default-expectations/1` record for a default, if any.
    pub fn expectations_for(&self, default_id: &str) -> Option<&DefaultExpectations> {
        self.default_expectations
            .iter()
            .rfind(|e| e.default_id == default_id)
    }
}

/// Every [`Role`], for tests that must cover them all. A test (`all_roles_lists_every_role_variant`) fails when
/// a variant of `Role` is missing here, so a new role cannot slip past the tests that loop over this list.
#[cfg(test)]
pub(crate) const ALL_ROLES: [Role; 8] = [
    Role::Reader,
    Role::Producer,
    Role::Verifier,
    Role::Steward,
    Role::Audience,
    Role::Auditor,
    Role::Planner,
    Role::Critic,
];

#[cfg(test)]
mod tests {
    use super::*;
    use athena_data::records::{
        Critique, CritiqueVerdict, DeliverableAction, Demonstration, Finding, FindingSource,
        JobKind, JobPlan, Owner, PlanFile, Replay, Severity,
    };

    #[test]
    fn all_roles_lists_every_role_variant() {
        let source = include_str!("../../athena-data/src/records.rs");
        let body = source
            .split("pub enum Role {")
            .nth(1)
            .expect("the Role enum is in athena-data records.rs")
            .split("\n}")
            .next()
            .unwrap();
        let variants: Vec<&str> = body
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with("///") && !l.starts_with("#["))
            .map(|l| l.trim_end_matches(','))
            .collect();
        assert!(variants.len() >= 8, "enum scan found {variants:?}");
        assert_eq!(
            variants.len(),
            ALL_ROLES.len(),
            "ALL_ROLES must list every Role variant: {variants:?}"
        );
        for name in &variants {
            let role = Role::parse(&name.to_lowercase())
                .unwrap_or_else(|| panic!("Role::{name} is not parsed from its lower-case name"));
            assert!(ALL_ROLES.contains(&role), "ALL_ROLES lacks Role::{name}");
        }
        for (n, role) in ALL_ROLES.iter().enumerate() {
            assert!(!ALL_ROLES[..n].contains(role), "{role:?} is listed twice");
        }
    }

    fn job_id() -> JobId {
        JobId::parse("20261010-153012-k7q2").unwrap()
    }

    fn plan(round: u32) -> JobPlan {
        JobPlan {
            job: job_id(),
            round,
            at: "2026-10-10T15:30:12Z".parse().unwrap(),
            invocation_seq: 1,
            approach: "Add the records.".into(),
            decisions: vec![],
            files: vec![PlanFile {
                path: "a.md".into(),
                action: DeliverableAction::Create,
                purpose: "Hold it.".into(),
                governance: false,
                exists: false,
            }],
            steps: vec![],
            risks: vec![],
            dependents: vec![],
            demonstrations: vec![Demonstration {
                criterion: 1,
                method: "test".into(),
                command: "cargo test".into(),
                observes: "pass".into(),
                fails_without: None,
                seam: None,
            }],
            open_questions: vec![],
            producer_section_sha256: "d".repeat(64),
            resumed_from: None,
        }
    }

    fn critique(round: u32, verdict: CritiqueVerdict) -> Critique {
        Critique {
            job: job_id(),
            round,
            at: "2026-10-10T15:30:12Z".parse().unwrap(),
            invocation_seq: Some(2),
            agent_verdict: Some(verdict),
            final_verdict: verdict,
            findings: vec![Finding {
                severity: Severity::Minor,
                summary: "Vague.".into(),
                evidence: "step 1".into(),
                location: None,
                source: FindingSource::Critic,
            }],
            request_reading_mismatch: None,
            summary: None,
        }
    }

    fn dispatched() -> Job {
        Job {
            id: job_id(),
            kind: JobKind::Request,
            title: "Add a file".into(),
            class_of_work: None,
            capability: None,
            accepted_reading: None,
            accepted_by: None,
            owner: Owner {
                role: "athena".into(),
                capability: None,
                model: None,
                note: None,
            },
            verifier_model: None,
            caps: None,
            base_commit: None,
            config_sha256: None,
            defaults_sha256: None,
            athena: None,
            driver: None,
            brief_sha256: None,
            dispatched_at: None,
            request_path: None,
            request_sha256: None,
            cost: None,
            tokens: None,
            note: None,
            pin: None,
            dispatch_branch: None,
            allowed_paths: None,
        }
    }

    #[test]
    fn all_invocations_covers_every_loaded_invocation() {
        use crate::status::planning_cost_tests::invocation;
        use athena_gate::records::RecordFile;
        // One invocation record per role. Whichever list `from_parts` routes it to, it must come back out of
        // `all_invocations`; a fourth list added to `Records` without a place in `all_invocations` fails here.
        let roles = ALL_ROLES;
        let files: Vec<RecordFile> = roles
            .iter()
            .enumerate()
            .map(|(n, role)| {
                let record = AnyRecord::Invocation(Box::new(invocation(
                    &job_id(),
                    n as u32 + 1,
                    *role,
                    1.0,
                )));
                RecordFile {
                    path: record.canonical_path(),
                    record: Some(record),
                    error: None,
                    bytes: Vec::new(),
                }
            })
            .collect();
        let loaded = Records::from_parts(&RecordSet { files }, &[]);
        let mut seen: Vec<(u32, Role)> =
            loaded.all_invocations().map(|i| (i.seq, i.role)).collect();
        seen.sort_by_key(|(seq, _)| *seq);
        let want: Vec<(u32, Role)> = roles
            .iter()
            .enumerate()
            .map(|(n, r)| (n as u32 + 1, *r))
            .collect();
        assert_eq!(seen, want);
        // The three out-of-job roles are not in the job's own list: that is the trap the docs warn of.
        let in_jobs: Vec<Role> = loaded
            .jobs
            .values()
            .flat_map(|j| j.invocations.iter().map(|i| i.role))
            .collect();
        for role in [Role::Steward, Role::Audience, Role::Auditor] {
            assert!(!in_jobs.contains(&role), "{role:?} is kept outside jobs");
        }
    }

    #[test]
    fn plans_and_critiques_are_filed_under_their_job_and_do_not_close_it() {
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
        let records = [
            AnyRecord::Job(Box::new(dispatched())),
            // Written out of order to show that loading sorts by round.
            AnyRecord::Critique(Box::new(critique(2, CritiqueVerdict::Accept))),
            AnyRecord::JobPlan(Box::new(plan(2))),
            AnyRecord::JobPlan(Box::new(plan(1))),
            AnyRecord::Critique(Box::new(critique(1, CritiqueVerdict::Revise))),
        ];
        for record in &records {
            let path = dir.path().join(record.canonical_path());
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, record.to_json()).unwrap();
        }
        git.run(["add", "-A"]).unwrap();
        git.run(["commit", "-q", "-m", "Plan a job"]).unwrap();

        let loaded = Records::load(&git, "HEAD").unwrap();
        assert!(loaded.invalid.is_empty(), "{:?}", loaded.invalid);
        let job = &loaded.jobs[job_id().as_str()];
        assert_eq!(
            job.plans.iter().map(|p| p.round).collect::<Vec<_>>(),
            [1, 2]
        );
        assert_eq!(
            job.critiques.iter().map(|c| c.round).collect::<Vec<_>>(),
            [1, 2]
        );
        assert_eq!(job.critiques[0].final_verdict, CritiqueVerdict::Revise);
        assert!(job.outcome.is_none());
        assert_eq!(job.state(), JobState::Dispatched);
    }

    #[test]
    fn replay_record_loads_into_its_job() {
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
        let replay = Replay {
            job: job_id(),
            base_commit: "a".repeat(40),
            candidate_commit: "b".repeat(40),
            window: 50,
            total: 0,
            newly_refused: vec![],
            held: false,
            intended: false,
            no_replay: Some("no replay: no accepted readings in the history".into()),
        };
        for record in [
            AnyRecord::Job(Box::new(dispatched())),
            AnyRecord::Replay(Box::new(replay.clone())),
        ] {
            let path = dir.path().join(record.canonical_path());
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, record.to_json()).unwrap();
        }
        git.run(["add", "-A"]).unwrap();
        git.run(["commit", "-q", "-m", "Replay"]).unwrap();

        let loaded = Records::load(&git, "HEAD").unwrap();
        assert!(loaded.invalid.is_empty(), "{:?}", loaded.invalid);
        assert_eq!(loaded.jobs[job_id().as_str()].replay, Some(replay));
    }

    fn other_job_id() -> JobId {
        JobId::parse("20261011-090000-z4d8").unwrap()
    }

    fn write_job(root: &Path, id: JobId) {
        let mut job = dispatched();
        job.id = id;
        let record = AnyRecord::Job(Box::new(job));
        let path = root.join(record.canonical_path());
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, record.to_json()).unwrap();
    }

    fn repo_with_in_tree_job() -> (tempfile::TempDir, Git) {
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
        write_job(dir.path(), job_id());
        git.run(["add", "-A"]).unwrap();
        git.run(["commit", "-q", "-m", "A job"]).unwrap();
        (dir, git)
    }

    fn job_ids(records: &Records) -> Vec<String> {
        records.jobs.keys().cloned().collect()
    }

    #[test]
    fn load_current_reads_the_worktree_when_it_exists_and_the_tree_when_it_is_absent() {
        let (dir, git) = repo_with_in_tree_job();
        let worktree = tempfile::tempdir().unwrap();
        write_job(worktree.path(), other_job_id());

        let current = Records::load_current(&git, "HEAD", worktree.path()).unwrap();
        assert_eq!(job_ids(&current), vec![other_job_id().as_str().to_string()]);
        let same = Records::load_dir(worktree.path()).unwrap();
        assert_eq!(job_ids(&current), job_ids(&same));

        let absent = dir.path().join("no-such-worktree");
        let current = Records::load_current(&git, "HEAD", &absent).unwrap();
        let tree = Records::load(&git, "HEAD").unwrap();
        assert_eq!(job_ids(&current), job_ids(&tree));
        assert_eq!(job_ids(&current), vec![job_id().as_str().to_string()]);
    }

    fn request_record() -> AnyRecord {
        AnyRecord::Request(Request {
            job: job_id(),
            text: "Add a file".into(),
            received_at: "2026-10-10T15:30:12Z".parse().unwrap(),
            channel: "cli".into(),
        })
    }

    fn hold_record(n: u32, state: HoldState) -> AnyRecord {
        AnyRecord::Hold(HoldRecord {
            job: job_id(),
            n,
            at: "2026-10-10T15:30:12Z".parse().unwrap(),
            state,
        })
    }

    fn file_of(record: AnyRecord) -> athena_gate::records::RecordFile {
        athena_gate::records::RecordFile {
            path: record.canonical_path(),
            record: Some(record),
            error: None,
            bytes: Vec::new(),
        }
    }

    fn loaded(records: Vec<AnyRecord>) -> JobRecords {
        let files = records.into_iter().map(file_of).collect();
        let mut records = Records::from_parts(&RecordSet { files }, &[]);
        records.jobs.remove(job_id().as_str()).expect("the job")
    }

    #[test]
    fn holds_load_in_order_of_n() {
        // The release is listed before the hold it follows, to show that loading sorts by `n`.
        let job = loaded(vec![
            request_record(),
            hold_record(2, HoldState::Released),
            hold_record(1, HoldState::OnHold),
        ]);
        assert_eq!(job.holds.iter().map(|h| h.n).collect::<Vec<_>>(), [1, 2]);
        assert_eq!(job.latest_hold().unwrap().state, HoldState::Released);
        assert!(!job.on_hold());
        let job = loaded(vec![
            request_record(),
            hold_record(3, HoldState::OnHold),
            hold_record(2, HoldState::Released),
            hold_record(1, HoldState::OnHold),
        ]);
        assert_eq!(job.holds.iter().map(|h| h.n).collect::<Vec<_>>(), [1, 2, 3]);
        assert!(job.on_hold());
    }

    #[test]
    fn a_hold_counts_for_every_state_drain_works_and_for_no_other() {
        let on_hold = || hold_record(1, HoldState::OnHold);
        // Queued: a request and nothing else.
        let queued = loaded(vec![request_record(), on_hold()]);
        assert_eq!(queued.state(), JobState::Queued);
        assert!(queued.on_hold());
        // Without a hold record nothing is on hold.
        assert!(!loaded(vec![request_record()]).on_hold());
        // Proposed: read (here, an invocation exists); the hold still counts.
        let invocation =
            crate::status::planning_cost_tests::invocation(&job_id(), 1, Role::Reader, 1.0);
        let proposed = loaded(vec![
            request_record(),
            AnyRecord::Invocation(Box::new(invocation)),
            on_hold(),
        ]);
        assert_eq!(proposed.state(), JobState::Proposed);
        assert!(proposed.on_hold());
        // Dispatched (interrupted when no process owns it).
        let dispatched = loaded(vec![
            request_record(),
            AnyRecord::Job(Box::new(dispatched())),
            on_hold(),
        ]);
        assert_eq!(dispatched.state(), JobState::Dispatched);
        assert!(dispatched.on_hold());
        // Closed: not in drain's queue, so a hold on it is not reported.
        let outcome = |state| {
            AnyRecord::Outcome(Box::new(Outcome {
                job: job_id(),
                state,
                reason: "test".into(),
                at: "2026-10-10T15:30:12Z".parse().unwrap(),
                totals: None,
                branch: None,
                base_commit: None,
                candidate_commit: None,
                after_blocked: false,
                through_commit: None,
            }))
        };
        for state in [OutcomeState::Dropped, OutcomeState::Blocked] {
            let job = loaded(vec![request_record(), on_hold(), outcome(state)]);
            assert!(!job.on_hold(), "{state:?}");
        }
    }

    #[test]
    fn a_hold_in_the_records_worktree_is_loaded_by_load_current() {
        // `athena status` reads the records worktree when it exists; a hold written there must be seen.
        let (_dir, git) = repo_with_in_tree_job();
        let worktree = tempfile::tempdir().unwrap();
        for record in [request_record(), hold_record(1, HoldState::OnHold)] {
            let path = worktree.path().join(record.canonical_path());
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, record.to_json()).unwrap();
        }
        let current = Records::load_current(&git, "HEAD", worktree.path()).unwrap();
        assert!(current.invalid.is_empty(), "{:?}", current.invalid);
        let job = &current.jobs[job_id().as_str()];
        assert_eq!(job.holds.len(), 1);
        assert!(job.on_hold());
        // The tree at HEAD has no hold: the worktree is the source when it exists.
        let tree = Records::load(&git, "HEAD").unwrap();
        assert!(!tree.jobs[job_id().as_str()].on_hold());
    }

    /// A work repository after the cutover whose `records/` holds `job_id()`, with `athena/records` holding
    /// the same file (the import) and one more job that only the branch has.
    fn repo_with_records_on_the_branch() -> (tempfile::TempDir, Git, String) {
        use athena_git::records_branch::{Change, RecordsWriter};
        let (dir, git) = repo_with_in_tree_job();
        std::fs::write(
            dir.path().join("athena.toml"),
            crate::test_support::with_cutover_job(
                include_str!("../../../athena.toml"),
                Some(job_id().as_str()),
            ),
        )
        .unwrap();
        git.run(["add", "-A"]).unwrap();
        git.run(["commit", "-q", "-m", "Name the cutover job"])
            .unwrap();
        let writer = RecordsWriter::new(&git);
        let imported = writer.leftovers(None, "HEAD", "records").unwrap();
        let tip = writer.append("import", &imported).unwrap();
        let mut job = dispatched();
        job.id = other_job_id();
        let record = AnyRecord::Job(Box::new(job));
        let tip = {
            let _ = tip;
            writer
                .append(
                    "a record only the branch has",
                    &[Change::put(record.canonical_path(), record.to_json())],
                )
                .unwrap()
        };
        (dir, git, tip)
    }

    #[test]
    fn records_seam_current_sees_the_branch_and_the_tree_alike_and_the_worktree_agrees() {
        let (dir, git, tip) = repo_with_records_on_the_branch();
        let both = vec![
            job_id().as_str().to_string(),
            other_job_id().as_str().to_string(),
        ];
        // The tree at the head holds only the first job; the current records are the branch's.
        assert_eq!(
            job_ids(&Records::load(&git, "HEAD").unwrap()),
            vec![job_id().as_str().to_string()]
        );
        let current = Records::current(&git, "HEAD").unwrap();
        assert_eq!(job_ids(&current), both);
        assert!(current.invalid.is_empty(), "{:?}", current.invalid);

        // The worktree, brought to the tip, gives the same records.
        let worktree = dir.path().join("worktree");
        athena_git::records_branch::RecordsWorktree::ensure_at(&git, &worktree, &tip).unwrap();
        let from_worktree = Records::load_current(&git, "HEAD", &worktree).unwrap();
        assert_eq!(job_ids(&from_worktree), both);

        // A record the work branch committed after the cutover and the branch lacks is still returned.
        let mut late = dispatched();
        late.id = JobId::parse("20261012-090000-q9w3").unwrap();
        write_job(dir.path(), late.id.clone());
        git.run(["add", "-A"]).unwrap();
        git.run(["commit", "-q", "-m", "A record on the work branch"])
            .unwrap();
        assert_eq!(job_ids(&Records::current(&git, "HEAD").unwrap()).len(), 3);
        // Before the cutover `current` is `load`.
        let before = git.run(["rev-parse", "HEAD~2"]).unwrap().trim().to_string();
        assert_eq!(
            job_ids(&Records::current(&git, &before).unwrap()),
            job_ids(&Records::load(&git, &before).unwrap())
        );
    }

    /// Every non-test source file reads current records through `Records::current`. `Records::load` and
    /// `RecordSet::load` stay for the checks that judge one named commit's tree, listed here by file.
    #[test]
    fn records_seam_no_reader_still_loads_the_work_tree_by_hand() {
        const KEEP: [&str; 3] = [
            "athena-core/src/store.rs",
            "athena-gate/src/records.rs",
            "athena-gate/src/reconcile.rs",
        ];
        // Judges of a named commit's tree, and the fixture that reads back what it built.
        const ALSO_KEEP: [&str; 2] = [
            "athena-gate/src/history.rs",
            "athena-core/src/test_support.rs",
        ];
        fn walk(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    walk(&path, out);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    out.push(path);
                }
            }
        }
        let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut files = Vec::new();
        for krate in std::fs::read_dir(&crates).unwrap() {
            let src = krate.unwrap().path().join("src");
            if src.is_dir() {
                walk(&src, &mut files);
            }
        }
        let mut found = Vec::new();
        for file in files {
            let name = file.to_string_lossy().replace('\\', "/");
            if name.ends_with("/tests.rs")
                || name.contains("_tests.rs")
                || KEEP
                    .iter()
                    .chain(ALSO_KEEP.iter())
                    .any(|k| name.ends_with(k))
            {
                continue;
            }
            let text = std::fs::read_to_string(&file).unwrap();
            let live = text.split("#[cfg(test)]").next().unwrap();
            for (n, line) in live.lines().enumerate() {
                if line.contains("Records::load(") || line.contains("RecordSet::load(") {
                    found.push(format!("{name}:{}", n + 1));
                }
            }
        }
        assert!(
            found.is_empty(),
            "these readers load the work tree, not the current records (use `Records::current`): {found:?}"
        );
    }

    #[test]
    fn load_current_does_not_fall_back_when_the_worktree_is_empty() {
        let (_dir, git) = repo_with_in_tree_job();
        let worktree = tempfile::tempdir().unwrap();
        let current = Records::load_current(&git, "HEAD", worktree.path()).unwrap();
        assert!(current.jobs.is_empty());
        assert!(current.invalid.is_empty());
    }
}
