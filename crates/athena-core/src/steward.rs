//! The steward: a role that runs in the background every few finished tasks, looks at what Athena has done,
//! and queues work items (`docs/design/roles-and-ladder.md`).
//!
//! The steward calls a model. Athena builds it a read-only workspace (the code, a copy of `records/`, and a
//! log of recent commits), starts it through the same driver and tool policy as every other role, and records
//! the invocation (role, usage, cost) beside the work items. The model reads, and reports work items as
//! structured output. It cannot change anything: its Bash is `git` reads and `gh` reads, enforced by the tool
//! policy (`athena_agent::policy`).
//!
//! Athena, not the model, decides what happens to a report. Each item is validated (known sources, existing
//! jobs, stable keys), items whose key is already recorded are dropped, and every remaining item goes through
//! [`decide`]: the requirements ladder (`athena_data::roles::may_change`) queues a request for a rung at or
//! below the role's limit, which then runs as a job under the normal checks and the independent verifier. A
//! finding above the limit is only recorded. The owner is asked about an item only when it carries a brief,
//! which the steward writes for an environment change or a token Athena lacks.

use crate::Athena;
use crate::capability::{JobConfig, ToolGrant};
use crate::commits::{Committer, NewFile, message};
use crate::state::StateDir;
use crate::store::{JobRecords, JobState, Records};
use anyhow::{Context, Result, bail};
use athena_agent::env::Side;
use athena_context::briefs::plain_boundary_text;
use athena_context::outputs::{
    RefKindOutput, RungOutput, StewardBriefOutput, StewardItemOutput, StewardKindOutput,
    StewardOutput, steward_schema,
};
use athena_context::{Composed, steward_system_prompt};
use athena_data::records::{
    AnyRecord, AudienceRating, Invocation, InvocationOutcome, OutcomeState, OwnerBrief, RefKind,
    Reference, Request, Role, WorkDecisionState, WorkItem, WorkItemKind,
};
use athena_data::roles::{Ladder, RoleDefinition, steward};
use athena_data::{JobId, RecordId};
use athena_gate::records::RecordSet;
use athena_git::Git;
use athena_git::snapshot::{Snapshot, SnapshotRepo};
use jiff::Timestamp;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

// ---------------------------------------------------------------------------------------------------------
// Cadence

fn counter_path(state: &StateDir) -> PathBuf {
    state.root().join("steward-count")
}

/// Finished tasks counted since the steward last started.
pub fn finished_since_run(state: &StateDir) -> u32 {
    std::fs::read_to_string(counter_path(state))
        .ok()
        .and_then(|text| text.trim().parse().ok())
        .unwrap_or(0)
}

/// Counts one finished task. Returns true, and starts the count again, when `cadence` tasks have finished.
pub fn tick(state: &StateDir, cadence: u32) -> Result<bool> {
    let _lock = state.lock_repository()?;
    let count = finished_since_run(state) + 1;
    let due = count >= cadence;
    std::fs::write(
        counter_path(state),
        format!("{}\n", if due { 0 } else { count }),
    )
    .context("writing the steward's counter")?;
    Ok(due)
}

// ---------------------------------------------------------------------------------------------------------
// Running in the background

static RUNNING: Mutex<Vec<JoinHandle<()>>> = Mutex::new(Vec::new());

/// Runs `work` on its own thread and returns at once.
pub fn spawn_background(work: impl FnOnce() + Send + 'static) {
    let handle = std::thread::spawn(work);
    RUNNING.lock().unwrap().push(handle);
}

/// Waits for every background run to end. A program calls it before it exits, so a run is not cut off;
/// the main flow never calls it.
pub fn wait_for_background() {
    let handles: Vec<JoinHandle<()>> = std::mem::take(&mut *RUNNING.lock().unwrap());
    for handle in handles {
        let _ = handle.join();
    }
}

fn error_path(state: &StateDir) -> PathBuf {
    state.root().join("steward-error.txt")
}

impl Athena {
    /// Called when a job finishes. A landed or rejected job counts toward the steward's cadence, and the
    /// steward starts in the background when its count is reached. This never waits for the steward. A nested
    /// run never starts it: no model call happens outside a job's own records and budget.
    pub(crate) fn note_finished(&self, state: OutcomeState, ui: &dyn crate::Ui) {
        // A landing is a moment to look at the code's health. This only queues requests, so a nested run
        // does it too; a rejected or failed job is no landing.
        if matches!(state, OutcomeState::Landed) {
            self.code_health_after_landing(ui);
        }
        if self.nested.is_some() || !matches!(state, OutcomeState::Landed | OutcomeState::Rejected)
        {
            return;
        }
        let role = steward(crate::now());
        match tick(&self.state, role.cadence_tasks) {
            Ok(false) => {}
            Ok(true) => {
                ui.line(&format!(
                    "steward    started in the background ({} finished tasks)",
                    role.cadence_tasks
                ));
                let git = self.git.clone();
                let state = self.state.clone();
                let driver = Arc::clone(&self.driver);
                let build = self.build.clone();
                let athena_bin = self.athena_bin.clone();
                spawn_background(move || {
                    // The steward needs the repository, the state directory, and the driver; it builds its own
                    // handle on them, because the capabilities of the command that started it stay with it.
                    let athena = Athena {
                        git,
                        state,
                        driver,
                        capabilities: Vec::new(),
                        build,
                        athena_bin,
                        nested: None,
                        pinner: Box::new(crate::pin::GitPinner),
                        jev: None,
                    };
                    let view = GitView { git: &athena.git };
                    let outcome = run(&athena, &view, &RequestQueue, &role, crate::now());
                    let path = error_path(&athena.state);
                    match outcome {
                        Ok(_) => {
                            let _ = std::fs::remove_file(path);
                        }
                        Err(error) => {
                            let _ = std::fs::write(path, format!("{error:#}\n"));
                        }
                    }
                });
            }
            Err(error) => ui.line(&format!("steward    not started: {error:#}")),
        }
    }
}

// ---------------------------------------------------------------------------------------------------------
// What the steward looks at

/// A source the steward reads: a stable name, and where it lies in the steward's workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Source {
    pub name: &'static str,
    pub paths: &'static [&'static str],
}

/// Where the git log goes in the workspace.
pub const GIT_LOG_FILE: &str = "GIT-LOG.txt";

/// How many recent commits the git log file lists.
pub const GIT_LOG_COMMITS: u32 = 200;

/// The sources the steward reads in its workspace. The names are what a blind spot is keyed on, so they never
/// change with a failure's wording.
pub const SOURCES: [Source; 7] = [
    Source {
        name: "jobs",
        paths: &["records/jobs"],
    },
    Source {
        name: "events",
        paths: &[
            "records/interventions",
            "records/restarts",
            "records/host-errors",
            "records/resolutions",
        ],
    },
    Source {
        name: "introspections",
        paths: &["records/introspections"],
    },
    Source {
        name: "class-registry",
        paths: &["records/failure-classes"],
    },
    Source {
        name: "decisions",
        paths: &["records/decision-states", "records/default-expectations"],
    },
    Source {
        name: "git-log",
        paths: &[GIT_LOG_FILE],
    },
    Source {
        name: "code",
        paths: &["."],
    },
];

/// The one source read through `gh` rather than in the workspace.
pub const GITHUB_SOURCE: &str = "github";

/// Every name a blind spot may use for a source.
pub fn source_names() -> Vec<&'static str> {
    SOURCES
        .iter()
        .map(|s| s.name)
        .chain([GITHUB_SOURCE])
        .collect()
}

/// Where the steward reads Athena's state. An error is a blind spot: the steward says so, and goes on.
pub trait View: Sync {
    /// Every record, where it lives.
    fn records(&self) -> Result<Records>;
    /// Writes the read-only workspace into `dir`, which must not exist yet. Returns the sources, by name, that
    /// could not be written.
    fn workspace(&self, dir: &Path) -> Result<Vec<&'static str>>;
}

/// The real view: the records and code at the current commit.
#[derive(Debug)]
pub struct GitView<'a> {
    pub git: &'a Git,
}

impl GitView<'_> {
    fn head(&self) -> Result<String> {
        self.git
            .head()?
            .context("the repository has no commits yet")
    }
}

impl View for GitView<'_> {
    fn records(&self) -> Result<Records> {
        Records::load(self.git, &self.head()?)
    }

    /// The workspace holds the visible files of the commit as a one-commit repository of its own (what the
    /// producer sees: no private paths, no `records/`), a copy of `records/`, and `GIT-LOG.txt`, the subjects
    /// of the last commits. The full object history is not given: private paths stay hidden.
    fn workspace(&self, dir: &Path) -> Result<Vec<&'static str>> {
        let head = self.head()?;
        let mut unreadable = Vec::new();
        if Snapshot::create(self.git, &head, &head, dir, SnapshotRepo::Base).is_err() {
            unreadable.push("code");
            std::fs::create_dir_all(dir)?;
        }
        match RecordSet::load(self.git, &head) {
            Ok(set) => {
                for file in &set.files {
                    let full = dir.join(&file.path);
                    if let Some(parent) = full.parent() {
                        std::fs::create_dir_all(parent)?;
                    }
                    std::fs::write(full, &file.bytes)?;
                }
            }
            Err(_) => unreadable.extend(["jobs", "events", "introspections", "class-registry"]),
        }
        // A source with no records yet is an empty directory, not a missing one. `decisions` is empty whenever
        // nothing is committed under its paths at the head: `RecordSet::load` copies every committed blob, so
        // an empty directory is never a copy fault.
        for path in SOURCES.iter().flat_map(|s| s.paths) {
            if path.starts_with("records/") {
                std::fs::create_dir_all(dir.join(path))?;
            }
        }
        let log = self.git.run([
            "log",
            "-n",
            &GIT_LOG_COMMITS.to_string(),
            "--date=short",
            "--format=%h %ad %s",
            &head,
        ]);
        match log {
            Ok(text) => std::fs::write(dir.join(GIT_LOG_FILE), text)?,
            Err(_) => unreadable.push("git-log"),
        }
        unreadable.dedup();
        Ok(unreadable)
    }
}

/// The path that names the records as a source.
pub const RECORDS_SOURCE: &str = "records/";

// ---------------------------------------------------------------------------------------------------------
// Changes the steward proposes

/// A change the steward wants to make to one rung of the ladder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProposedChange {
    pub kind: WorkItemKind,
    /// Stable for the same finding, so the steward does not raise it twice.
    pub key: String,
    pub title: String,
    pub rung: Ladder,
    pub source: Reference,
    pub evidence: Vec<Reference>,
    /// The request queued when the steward may change this rung itself.
    pub request: String,
    /// The owner's brief, written only for an environment change or a token or credential Athena lacks. A
    /// change with a brief goes to the owner at any rung and is never applied; a change without one is
    /// decided by the steward and never reaches the owner ([`decide`]).
    pub brief: Option<OwnerBrief>,
}

/// A request queued to apply a change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueuedRequest {
    pub job: JobId,
    pub file: NewFile,
}

/// How a change is applied. It never edits files: it queues a request, which runs as a job under Athena's
/// checks and the independent verifier.
pub trait Applier {
    fn apply(&self, change: &ProposedChange, taken: &BTreeSet<String>) -> Result<QueuedRequest>;
}

/// The channel of a request the steward queued.
pub const REQUEST_CHANNEL: &str = "steward";

/// The channel `athena ask --later` records for a request the user deferred.
pub const USER_QUEUE_CHANNEL: &str = "cli";

/// The channels whose queued requests `athena drain` works: the steward's and the user's own deferred
/// requests. A request on any other channel is left alone.
pub const DRAINED_CHANNELS: [&str; 2] = [REQUEST_CHANNEL, USER_QUEUE_CHANNEL];

/// A job waiting to be worked: a request queued for the drain (see [`DRAINED_CHANNELS`]), or a job a work
/// decision approved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueuedWork {
    pub job: JobId,
    pub title: String,
    /// True when the job has a stored reading that passed the text-only reading checks (it waits in state
    /// proposed), so it is run without a second reading. A request in state proposed that has no stored
    /// reading (its reader failed, or both readings were refused) is not marked read: the drain reads it,
    /// unless its last two reads were refused by the same reading rule (see [`set_aside_work`]).
    pub read: bool,
}

/// Whether the latest reading of `job` is a re-read after a settings change that changed the scope: it was
/// made under a different `athena.toml` or `defaults.toml` than the reading before it, it does not promise
/// the same work ([`crate::reading::same_scope`]), and no correction answers the earlier reading. A person's
/// `athena correct` stores a correction for the reading it replaces, so its new reading is not counted here;
/// the re-read that follows a settings change stores none. Such a re-read needs a person to run `athena go`.
fn reread_changed_scope(job: &JobRecords) -> bool {
    let [.., previous, latest] = job.readings.as_slice() else {
        return false;
    };
    let settings_changed = previous.config_sha256 != latest.config_sha256
        || previous.defaults_sha256 != latest.defaults_sha256;
    settings_changed
        && previous.capability.is_some()
        && !crate::reading::same_scope(previous, latest)
        && !job.corrections.iter().any(|c| c.n == previous.n)
}

/// The ids of the open requests the steward queued (channel [`REQUEST_CHANNEL`]): the ones waiting to be
/// worked, in state queued or proposed. The drain gives these a guaranteed turn ([`crate::plan::Improvement`]).
/// A request on any other channel, and one that is running or closed, is not listed. Ordered by job id.
pub fn improvement_requests(records: &Records) -> Vec<String> {
    let mut ids: Vec<String> = records
        .jobs
        .values()
        .filter(|j| matches!(j.state(), JobState::Queued | JobState::Proposed))
        .filter(|j| {
            j.request
                .as_ref()
                .is_some_and(|r| r.channel == REQUEST_CHANNEL)
        })
        .map(|j| j.id().as_str().to_string())
        .collect();
    ids.sort();
    ids
}

/// The open requests of the drained channels (the steward's and `ask --later`'s), oldest first, ties by job
/// id. A request stays open until it is run or closed, so one that `athena plan` or a person has already read
/// is listed too: reading does not take it out of the queue. A request that no capability fits (declined),
/// one that is running or has run (dispatched, blocked or closed), and one on any other channel are left out.
///
/// A request in state proposed is listed by what its latest reading shows:
/// - a stored reading that passes the text-only reading checks ([`crate::reading::check_reading_text`]; the
///   check of the deliverable paths against the repository is not repeated here) is marked
///   [`QueuedWork::read`], so it runs without a second reading;
/// - no stored reading (the reader gave none) is listed unread, so the drain reads it like a queued request
///   (one whose last two reads were refused by the same rule is still listed: its next read is told which rule
///   refused the last two, and after a third refusal [`set_aside_work`] says the drain does not read it again
///   and closes it as deemed impossible);
/// - a stored reading that fails a check is left out until a person runs `athena go`;
/// - a re-read after a settings change that changed the scope is left out until a person runs `athena go`
///   (a reading made by `athena correct` is not held back).
pub fn queued_work(records: &Records) -> Vec<QueuedWork> {
    let mut found: Vec<(Timestamp, QueuedWork)> = records
        .jobs
        .values()
        .filter_map(|j| {
            let state = j.state();
            if !matches!(state, JobState::Queued | JobState::Proposed) {
                return None;
            }
            let request = j
                .request
                .as_ref()
                .filter(|r| DRAINED_CHANNELS.contains(&r.channel.as_str()))?;
            let mut read = false;
            if state == JobState::Proposed {
                if reread_changed_scope(j) {
                    return None;
                }
                if let Some(latest) = j.latest_reading() {
                    if crate::reading::check_reading_text(latest, &request.text)
                        != crate::reading::ReadingCheck::Accept
                    {
                        return None;
                    }
                    read = true;
                }
            }
            Some((
                request.received_at,
                QueuedWork {
                    job: j.id().clone(),
                    title: j.title(),
                    read,
                },
            ))
        })
        .collect();
    found.sort_by(|a, b| (a.0, a.1.job.as_str()).cmp(&(b.0, b.1.job.as_str())));
    found.into_iter().map(|(_, work)| work).collect()
}

/// The requests of the drained channels that are deemed impossible to read, oldest first, ties by job id,
/// each with its reason ([`crate::reading::set_aside_reason`]): no stored reading, the last three reads
/// refused by the same reading rule, and not on hold. [`queued_work`] still lists them; the drain does not read
/// them again, and its settle step closes each ([`crate::Athena::settle_lines`]). A person asks again with the
/// request reworded.
pub fn set_aside_work(records: &Records) -> Vec<(JobId, String)> {
    let mut found: Vec<(Timestamp, JobId, String)> = records
        .jobs
        .values()
        .filter_map(|j| {
            let reason = crate::reading::set_aside_reason(j)?;
            let at = j.request.as_ref()?.received_at;
            Some((at, j.id().clone(), reason))
        })
        .collect();
    found.sort_by(|a, b| (a.0, a.1.as_str()).cmp(&(b.0, b.1.as_str())));
    found
        .into_iter()
        .map(|(_, job, reason)| (job, reason))
        .collect()
}

// ---------------------------------------------------------------------------------------------------------
// Holds that have an exit, the improvement requests that take a turn, and where a request came from

/// How many days a dependent waits, after the last event that ended the chance of a retry, before it is closed.
/// A constant, not a setting: a setting would need a schema change.
pub const HELD_STALE_DAYS: i64 = 14;

const DAY_SECONDS: i64 = 86_400;

/// How the jobs ended, for the dependency rule: [`crate::reading::job_history`], with a job the ladder closed
/// as deemed impossible ended as failed, not dropped (its work will never land, so what depends on it stays
/// held). The drain and [`stale_holds`] read the one history, so they cannot disagree.
pub fn dependency_history(records: &Records) -> Vec<crate::plan::JobEnd> {
    let impossible = crate::scope_guard::deemed_impossible_jobs(records);
    let mut history = crate::reading::job_history(records);
    for end in history.iter_mut().filter(|e| impossible.contains(&e.id)) {
        end.ending = crate::plan::Ending::Failed("deemed impossible".into());
    }
    history
}

/// What [`stale_holds`] finds to do about a request held by a dependency.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StaleAction {
    /// Queue "try again on `failed`": `failed` is the newest failed job in the chain of `dependency`, which
    /// `dependent` waits on.
    RetryDependency {
        dependency: String,
        failed: String,
        dependent: String,
    },
    /// Close the open request `id`: what it waits on will not land. `reason` starts `deemed impossible:`, so
    /// what depends on it stays held.
    CloseDependent { id: String, reason: String },
}

fn closed_at(job: &JobRecords) -> Option<Timestamp> {
    job.later_outcome
        .as_ref()
        .or(job.outcome.as_ref())
        .map(|o| o.at)
}

fn whole_days(from: Timestamp, now: Timestamp) -> i64 {
    (now.as_second() - from.as_second()) / DAY_SECONDS
}

/// The exit for a request held by a dependency that failed (rule of decision D213).
///
/// Root cause it addresses: a request that declares `Depends on <job>` waits while that job was rejected, failed,
/// timed out or went stale with no landed retry, and nothing ended the wait. The ladder retries a line only
/// after two failed attempts, so a step rejected once was never retried and its dependents were held for weeks.
///
/// For each open request on a drained channel that is not on hold, and each declared dependency that
/// [`crate::plan::unmet_dependency`] reports unmet, take the dependency's chain: the job and every job linked
/// to it by "try again on":
///
/// 1. A chain job that is still open (queued, proposed, declined, dispatched or blocked): nothing to do; the
///    frontier names it as what the request waits on.
/// 2. No retry is wanted when the chain holds [`crate::scope_guard::GIVE_UP_ATTEMPTS`] failed jobs, or a job the
///    ladder deemed impossible, or a retry that someone closed without running it. Once the wait has lasted
///    [`HELD_STALE_DAYS`] (counted from the latest of the request's arrival and those events), the request and
///    every open request that depends on it, directly or not, are closed.
/// 3. Otherwise a retry of the newest failed job in the chain is queued, at once.
///
/// Pure: `now` is an argument and nothing is written. A dependency that is not unmet (landed, or ended in a
/// way the plan counts as done, such as a verified job whose pull request the host has not taken) gets no
/// action here.
pub fn stale_holds(records: &Records, now: Timestamp) -> Vec<StaleAction> {
    use crate::store::JobState as S;
    let history = dependency_history(records);
    let impossible = crate::scope_guard::deemed_impossible_jobs(records);
    let mut open: Vec<&JobRecords> = records
        .jobs
        .values()
        .filter(|j| matches!(j.state(), S::Queued | S::Proposed) && !j.on_hold())
        .filter(|j| {
            j.request
                .as_ref()
                .is_some_and(|r| DRAINED_CHANNELS.contains(&r.channel.as_str()))
        })
        .collect();
    open.sort_by_key(|j| (j.request.as_ref().map(|r| r.received_at), j.id().clone()));
    let declared = |job: &JobRecords| -> Vec<String> {
        let text = job.request.as_ref().map_or("", |r| r.text.as_str());
        crate::reading::dependency_ids_in(text)
            .into_iter()
            .map(|id| id.as_str().to_string())
            .filter(|id| id != job.id().as_str())
            .collect()
    };
    let mut actions: Vec<StaleAction> = Vec::new();
    let mut closing: BTreeSet<String> = BTreeSet::new();
    let mut retrying: BTreeSet<String> = BTreeSet::new();
    for job in &open {
        let id = job.id().as_str();
        if closing.contains(id) {
            continue;
        }
        let arrived = job.request.as_ref().map(|r| r.received_at);
        for dep in declared(job) {
            if crate::plan::retries(id, &dep, &history)
                || crate::plan::unmet_dependency(&dep, &history).is_none()
            {
                continue;
            }
            // The chain: the dependency and every job linked to it, directly or not, by "try again on".
            let mut chain: Vec<String> = vec![dep.clone()];
            let mut at = 0;
            while at < chain.len() {
                let parent = chain[at].clone();
                for end in history
                    .iter()
                    .filter(|e| e.retry_of.as_deref() == Some(parent.as_str()))
                {
                    if !chain.contains(&end.id) {
                        chain.push(end.id.clone());
                    }
                }
                at += 1;
            }
            let members: Vec<&JobRecords> = chain
                .iter()
                .filter_map(|c| records.jobs.get(c.as_str()))
                .collect();
            if members.iter().any(|m| {
                matches!(
                    m.state(),
                    S::Queued | S::Proposed | S::Declined | S::Dispatched | S::Blocked
                )
            }) {
                continue;
            }
            let failed: Vec<(&JobRecords, Timestamp)> = members
                .iter()
                .filter(|m| {
                    matches!(
                        m.state(),
                        S::Closed(
                            OutcomeState::Rejected
                                | OutcomeState::Failed
                                | OutcomeState::TimedOut
                                | OutcomeState::Stale
                        )
                    )
                })
                .filter_map(|m| Some((*m, closed_at(m)?)))
                .collect();
            let deemed: Vec<&&JobRecords> = members
                .iter()
                .filter(|m| impossible.iter().any(|i| i == m.id().as_str()))
                .collect();
            let turned_down: Vec<(&JobRecords, Timestamp)> = members
                .iter()
                .filter(|m| {
                    history
                        .iter()
                        .any(|e| e.id == m.id().as_str() && e.retry_of.is_some())
                        && !impossible.iter().any(|i| i == m.id().as_str())
                        && matches!(
                            m.state(),
                            S::Closed(
                                OutcomeState::Dropped
                                    | OutcomeState::Declined
                                    | OutcomeState::Abandoned
                                    | OutcomeState::Closed
                            )
                        )
                })
                .filter_map(|m| Some((*m, closed_at(m)?)))
                .collect();
            let why = if !deemed.is_empty() {
                Some("it was deemed impossible".to_string())
            } else if failed.len() >= crate::scope_guard::GIVE_UP_ATTEMPTS {
                Some(format!(
                    "{} attempts failed, the most the drain makes",
                    failed.len()
                ))
            } else {
                turned_down.iter().max_by_key(|(_, at)| *at).map(|(m, at)| {
                    format!(
                        "its retry {} was closed on {} without running",
                        m.id(),
                        &at.to_string()[..10]
                    )
                })
            };
            let Some(why) = why else {
                // A retry is wanted: queue one of the newest failed job, once for the chain.
                if let Some((newest, _)) = failed.iter().max_by_key(|(m, at)| (*at, m.id().clone()))
                    && retrying.insert(newest.id().as_str().to_string())
                {
                    actions.push(StaleAction::RetryDependency {
                        dependency: dep.clone(),
                        failed: newest.id().as_str().to_string(),
                        dependent: id.to_string(),
                    });
                }
                continue;
            };
            let since = [arrived]
                .into_iter()
                .flatten()
                .chain(failed.iter().map(|(_, at)| *at))
                .chain(turned_down.iter().map(|(_, at)| *at))
                .chain(deemed.iter().filter_map(|m| closed_at(m)))
                .max()
                .unwrap_or(now);
            let days = whole_days(since, now);
            if days < HELD_STALE_DAYS {
                continue;
            }
            actions.push(StaleAction::CloseDependent {
                id: id.to_string(),
                reason: format!(
                    "deemed impossible: it depends on {dep}, which has no landed retry and none is wanted ({why}); it has waited {days} days (the limit is {HELD_STALE_DAYS}). Ask again without that dependency"
                ),
            });
            closing.insert(id.to_string());
            // What waits on a closed request waits for nothing: close it in the same pass.
            let mut at = vec![id.to_string()];
            while let Some(parent) = at.pop() {
                for other in &open {
                    let other_id = other.id().as_str();
                    if closing.contains(other_id) || !declared(other).contains(&parent) {
                        continue;
                    }
                    closing.insert(other_id.to_string());
                    actions.push(StaleAction::CloseDependent {
                        id: other_id.to_string(),
                        reason: format!(
                            "deemed impossible: it depends on {parent}, which was closed because {dep} will not land"
                        ),
                    });
                    at.push(other_id.to_string());
                }
            }
            break;
        }
    }
    actions
}

/// The improvement requests that take no guaranteed turn ([`crate::plan::Improvement::stale`]): old
/// requirement-mechanism requests (a whole line `Spec requirement: <id>`) and old one-off root-cause requests
/// (a cause recorded in fewer than [`crate::plan::REPEAT_URGENT_JOBS`] jobs), received at least
/// [`HELD_STALE_DAYS`] before `now`. The Steward's requests, a recurring cause and a throughput design request
/// are never stale. Found by what the records link, never by channel or title.
pub fn stale_improvements(
    records: &Records,
    improvement: &crate::plan::Improvement,
    now: Timestamp,
) -> BTreeSet<String> {
    improvement
        .items
        .iter()
        .filter(|id| {
            let Some(request) = records
                .jobs
                .get(id.as_str())
                .and_then(|j| j.request.as_ref())
            else {
                return false;
            };
            if request.channel == REQUEST_CHANNEL
                || whole_days(request.received_at, now) < HELD_STALE_DAYS
            {
                return false;
            }
            let spec = spec_requirement_in(&request.text).is_some();
            let one_off = improvement
                .cause_jobs
                .get(id.as_str())
                .is_some_and(|jobs| *jobs < crate::plan::REPEAT_URGENT_JOBS);
            spec || one_off
        })
        .cloned()
        .collect()
}

/// The requirement id on a whole line `Spec requirement: <id>` of a request, if it holds one.
fn spec_requirement_in(text: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let rest = line.trim().strip_prefix(crate::hestia::SPEC_LINE)?.trim();
        (!rest.is_empty()).then(|| rest.to_string())
    })
}

/// The most links followed to find where a request came from.
const ORIGIN_HOPS: usize = 5;

/// Where the request `id` came from, found by what the records link, in this order: a whole line
/// `Spec requirement: <id>` (a requirement); text that cites the id of a recorded introspection (the root
/// cause of the job it is about); a retry ("try again on <job>", the origin of that job); a request of the
/// steward that cites a job; any other request on a channel the user queues on (a person's). The channel alone
/// never decides: Athena's own reviews file their requests on that channel too. The records hold only the
/// channel for a request, not a name, so a person's request is `person (cli)`.
pub fn request_origin(records: &Records, id: &str) -> crate::plan::Origin {
    origin_following(records, id, &mut Vec::new())
}

fn origin_following(records: &Records, id: &str, seen: &mut Vec<String>) -> crate::plan::Origin {
    use crate::plan::{Origin, OriginKind};
    let athena = Origin {
        kind: OriginKind::Athena,
        label: "Athena".into(),
        request: None,
    };
    let Some(request) = records.jobs.get(id).and_then(|j| j.request.as_ref()) else {
        return athena;
    };
    if seen.len() >= ORIGIN_HOPS || seen.iter().any(|s| s == id) {
        return athena;
    }
    seen.push(id.to_string());
    let text = request.text.as_str();
    if let Some(requirement) = spec_requirement_in(text) {
        return Origin {
            kind: OriginKind::Requirement,
            label: format!("requirement {requirement}"),
            request: None,
        };
    }
    let mut about: Vec<String> = Vec::new();
    for introspection in records
        .introspections
        .iter()
        .filter(|i| text.contains(i.id.as_str()))
    {
        if let Some(job) = &introspection.job
            && !about.iter().any(|a| a == job.as_str())
            && about.len() < crate::reading::MAX_REFERENCED_JOBS
        {
            about.push(job.as_str().to_string());
        }
    }
    if records
        .introspections
        .iter()
        .any(|i| text.contains(i.id.as_str()))
    {
        let request = about
            .first()
            .and_then(|job| origin_following(records, job, seen).request);
        let label = if about.is_empty() {
            "root cause".to_string()
        } else {
            format!("root cause of job {}", about.join(", "))
        };
        return Origin {
            kind: OriginKind::RootCause,
            label,
            request,
        };
    }
    if let Some(retried) = crate::reading::retried_job(records, text) {
        let mut origin = origin_following(records, retried.as_str(), seen);
        origin.label = format!("{}, retry of {retried}", origin.label);
        return origin;
    }
    if request.channel == REQUEST_CHANNEL {
        let cited = crate::reading::job_ids_in(text)
            .into_iter()
            .find(|job| job.as_str() != id && records.jobs.contains_key(job.as_str()));
        return match cited {
            Some(job) => Origin {
                kind: OriginKind::Athena,
                label: format!("Athena steward, about job {job}"),
                request: origin_following(records, job.as_str(), seen).request,
            },
            None => Origin {
                label: "Athena steward".into(),
                ..athena
            },
        };
    }
    if request.channel == USER_QUEUE_CHANNEL {
        return Origin {
            kind: OriginKind::Person,
            label: format!("person ({USER_QUEUE_CHANNEL})"),
            request: Some(id.to_string()),
        };
    }
    athena
}

/// What the frontier needs from the records about the requests `ids`: where each came from and, for a request
/// that owes a diagnosed read ([`crate::reading::RefusalRung::Diagnose`]), since when. The date is the end of
/// the newest reader run on it, else when it was received.
pub fn frontier_facts(
    records: &Records,
    ids: &[String],
    now: Timestamp,
) -> crate::plan::FrontierFacts {
    let mut facts = crate::plan::FrontierFacts::default();
    for id in ids {
        let Some(job) = records.jobs.get(id.as_str()) else {
            continue;
        };
        facts
            .origins
            .insert(id.clone(), request_origin(records, id));
        if crate::reading::refusal_rung(job) == crate::reading::RefusalRung::Diagnose {
            let since = job
                .invocations
                .iter()
                .filter(|i| i.role == Role::Reader)
                .map(|i| i.ended_at)
                .max()
                .or(job.request.as_ref().map(|r| r.received_at));
            if let Some(since) = since {
                facts.owed_since.insert(
                    id.clone(),
                    format!(
                        "owes a diagnosed read since {} ({} days)",
                        &since.to_string()[..10],
                        whole_days(since, now)
                    ),
                );
            }
        }
    }
    facts
}

/// The jobs of the drained channels that were interrupted (for example by a restart): dispatched, with no
/// closing record and no process working on them (`running` says which are), oldest first. Drain retries
/// them. A job that a later request already retries ("try again on <job>") is left out, so it is retried
/// once. A job on any other channel is left alone.
pub fn interrupted_work(records: &Records, running: &dyn Fn(&str) -> bool) -> Vec<QueuedWork> {
    let retried: BTreeSet<String> = records
        .jobs
        .values()
        .filter_map(|j| crate::reading::retried_job(records, &j.request.as_ref()?.text))
        .map(|id| id.as_str().to_string())
        .collect();
    let mut found: Vec<(Timestamp, QueuedWork)> = records
        .jobs
        .values()
        .filter_map(|j| {
            if j.state() != JobState::Dispatched
                || running(j.id().as_str())
                || retried.contains(j.id().as_str())
            {
                return None;
            }
            let request = j
                .request
                .as_ref()
                .filter(|r| DRAINED_CHANNELS.contains(&r.channel.as_str()))?;
            Some((
                request.received_at,
                QueuedWork {
                    job: j.id().clone(),
                    title: j.title(),
                    read: false,
                },
            ))
        })
        .collect();
    found.sort_by(|a, b| (a.0, a.1.job.as_str()).cmp(&(b.0, b.1.job.as_str())));
    found.into_iter().map(|(_, work)| work).collect()
}

/// A verified job whose pull request the host has not merged: the work [`Athena::landable_work`] lists for the
/// drain's sweep. It needs landing and nothing else; it is never run again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LandableWork {
    pub job: JobId,
    pub title: String,
    /// True when the job is blocked (verified, landing refused by local edits): the sweep retries its landing
    /// first. False when `go` recorded it landed locally and only the host's merge is missing.
    pub blocked: bool,
    /// Older candidates on the same line of work, oldest first. Only the newest candidate of a line is
    /// landed, so a second copy of the same work cannot merge; these are named in a note.
    pub also: Vec<JobId>,
}

/// The jobs whose pull-request branch a merge already carried: every job in the `base_jobs` of a landed link,
/// and every job in the `base_jobs` of those jobs' own links, as `close_carried_prs` (in `gh/landing.rs`)
/// walks them. Such a job's change is in the default branch, so its own pull request needs no merge.
pub fn carried_jobs(links: &[(JobId, crate::pr::PrLink)]) -> BTreeSet<String> {
    let by_job: std::collections::HashMap<&str, &crate::pr::PrLink> =
        links.iter().map(|(id, l)| (id.as_str(), l)).collect();
    let mut queue: Vec<&str> = links
        .iter()
        .filter(|(_, l)| l.state == crate::pr::LinkState::Landed)
        .flat_map(|(_, l)| l.base_jobs.iter().map(String::as_str))
        .collect();
    let mut carried = BTreeSet::new();
    while let Some(job) = queue.pop() {
        if carried.insert(job.to_string())
            && let Some(link) = by_job.get(job)
        {
            queue.extend(link.base_jobs.iter().map(String::as_str));
        }
    }
    carried
}

/// The verified jobs a drain still has to land, chosen from `records` alone (no host is asked).
///
/// Root cause this list fixes: a merge was tied to the drain run that started the job's pull request, not to
/// the job's state. The work list a run builds when it starts ([`approved_work`], [`queued_work`],
/// [`interrupted_work`]) holds jobs that still have something to run. A job that passed verification and then
/// waited on its pull request (the checks were pending when the run's poll ended) is none of those, so no later
/// run merged it. This list is built from the job's state and is used in `RealSteps::unmerged` and
/// `drain_with` (`crates/athena-cli/src/drain.rs`), not in `queue()`, which feeds the plan that orders new
/// work; a verified job needs no plan, only a landing.
///
/// A job is listed when its final verdict is a pass, its request is on one of [`DRAINED_CHANNELS`], and it is
/// either blocked (the landing was refused locally), or recorded landed (`go` records that before the pull
/// request merges) while `open` holds its pull-request link, which is still open (no landing record names it,
/// and the caller read the link). It is left out when `carried` names it (a landed merge carried its branch)
/// or when its line of work is done: an attempt of its line was accepted, which includes a job whose link
/// the host took. A job with no link, a closed job that did not land, a job still dispatched (an unfinished
/// attempt: [`interrupted_work`] reads it again) and a job on another channel are never listed.
///
/// Per line of work only the newest candidate is listed; the older ones are named in its `also`. Oldest
/// first, ties by job id.
pub fn landable_from(
    records: &Records,
    open: &std::collections::HashMap<String, crate::pr::PrLink>,
    carried: &BTreeSet<String>,
) -> Vec<LandableWork> {
    let candidates: Vec<&JobRecords> = records
        .jobs
        .values()
        .filter(|j| j.verified_pass())
        .filter(|j| {
            j.request
                .as_ref()
                .is_some_and(|r| DRAINED_CHANNELS.contains(&r.channel.as_str()))
        })
        .filter(|j| !carried.contains(j.id().as_str()))
        .filter(|j| match j.state() {
            JobState::Blocked => true,
            JobState::Closed(OutcomeState::Landed) => open.contains_key(j.id().as_str()),
            _ => false,
        })
        .collect();
    if candidates.is_empty() {
        return Vec::new();
    }
    // The lines of work are the scope guard's, with this sweep's own rule for "not taken by the host": only
    // a job whose link is open reads as an attempt that did not land. A job whose link the host took, or
    // whose pull request merged other content, reads as accepted, so its line is done.
    let requests =
        crate::scope_guard::request_records_with(records, &|j| open.contains_key(j.id().as_str()));
    let lines = crate::scope_guard::group_lines(&requests);
    let mut by_line: std::collections::BTreeMap<usize, Vec<&JobRecords>> = Default::default();
    for job in candidates {
        let at = requests.iter().position(|r| r.id == job.id().as_str());
        let line = at.and_then(|at| lines.iter().position(|l| l.contains(&at)));
        if let Some(line) = line {
            let attempts = crate::scope_guard::line_attempts(&requests, &lines[line]);
            if attempts
                .iter()
                .any(|a| a.verdict == crate::scope_guard::Verdict::Accepted)
            {
                continue;
            }
        }
        // A candidate that is in no request line stands alone.
        by_line
            .entry(line.unwrap_or(usize::MAX - by_line.len()))
            .or_default()
            .push(job);
    }
    let received = |j: &JobRecords| j.request.as_ref().map(|r| r.received_at);
    let mut found: Vec<(Timestamp, LandableWork)> = Vec::new();
    for mut jobs in by_line.into_values() {
        jobs.sort_by(|a, b| (received(a), a.id().as_str()).cmp(&(received(b), b.id().as_str())));
        let Some(newest) = jobs.pop() else {
            continue;
        };
        let Some(at) = received(newest) else {
            continue;
        };
        found.push((
            at,
            LandableWork {
                job: newest.id().clone(),
                title: newest.title(),
                blocked: newest.state() == JobState::Blocked,
                also: jobs.iter().map(|j| j.id().clone()).collect(),
            },
        ));
    }
    found.sort_by(|a, b| (a.0, a.1.job.as_str()).cmp(&(b.0, b.1.job.as_str())));
    found.into_iter().map(|(_, work)| work).collect()
}

impl Athena {
    /// The verified jobs whose pull request the host has not merged, for the drain's sweep ([`landable_from`]).
    /// It reads the jobs' pull-request link files and the landing records and asks no host. `open` is every job
    /// recorded landed that has no job-landing record and whose link is open; `carried` comes from every
    /// landed link's `base_jobs`. A link that cannot be read leaves its job out, as the scope guard does.
    pub fn landable_work(&self, records: &Records) -> Vec<LandableWork> {
        let landed: std::collections::HashSet<&str> = records
            .landings
            .iter()
            .flat_map(|l| l.commits.iter())
            .filter(|c| c.kind == athena_data::history::LandingKind::JobLanding)
            .filter_map(|c| c.job.as_ref().map(|j| j.as_str()))
            .collect();
        let open: std::collections::HashMap<String, crate::pr::PrLink> = records
            .jobs
            .values()
            .filter(|j| j.state() == JobState::Closed(OutcomeState::Landed))
            .filter(|j| !landed.contains(j.id().as_str()))
            .filter_map(|j| {
                let link = crate::pr::load_link_any(&self.state, j.id())
                    .ok()
                    .flatten()?;
                (link.state == crate::pr::LinkState::Open)
                    .then(|| (j.id().as_str().to_string(), link))
            })
            .collect();
        let (links, _skipped) = crate::pr::all_links(&self.state);
        landable_from(records, &open, &carried_jobs(&links))
    }
}

/// What the drain does with one job a leftover in-flight row names ([`leftover_row_outcome`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LeftoverRow {
    /// The job has no record at the commit the drain reads.
    NoRecord,
    /// The job is not dispatched (its state is named), so it is not interrupted.
    NotInterrupted(String),
    /// A process still works on the job (a registry process or a held job lock): left alone.
    Live,
    /// A later request already retries the job (the newest such job is named): not retried again.
    AlreadyRetried(String),
    /// The job's request is on a channel the drain does not work (named).
    OtherChannel(String),
    /// The job is interrupted: [`interrupted_work`] lists it, and the drain retries it.
    Retry,
}

/// What the drain does with the job a leftover in-flight row names. It is built on the same tests as
/// [`interrupted_work`] (state dispatched, no process working on it, no later request that retries it, a
/// request on one of [`DRAINED_CHANNELS`]), so a note made from it cannot disagree with the jobs the drain
/// lists: [`LeftoverRow::Retry`] is returned exactly when `interrupted_work` lists the job. `worked_on` says
/// whether a live process works on a job. It only reads.
pub fn leftover_row_outcome(
    records: &Records,
    job: &str,
    worked_on: &dyn Fn(&str) -> bool,
) -> LeftoverRow {
    let Some(record) = records.jobs.get(job) else {
        return LeftoverRow::NoRecord;
    };
    let state = record.state();
    if state != JobState::Dispatched {
        return LeftoverRow::NotInterrupted(state.name().to_string());
    }
    if worked_on(job) {
        return LeftoverRow::Live;
    }
    let retried_by = records
        .jobs
        .values()
        .filter(|j| {
            j.request
                .as_ref()
                .and_then(|r| crate::reading::retried_job(records, &r.text))
                .is_some_and(|id| id.as_str() == job)
        })
        .map(|j| j.id().as_str().to_string())
        .max();
    if let Some(new) = retried_by {
        return LeftoverRow::AlreadyRetried(new);
    }
    match &record.request {
        Some(request) if DRAINED_CHANNELS.contains(&request.channel.as_str()) => LeftoverRow::Retry,
        Some(request) => LeftoverRow::OtherChannel(request.channel.clone()),
        // `interrupted_work` lists only a job with a request, so a job without one is not retried.
        None => LeftoverRow::OtherChannel("none (the job has no request record)".into()),
    }
}

/// The jobs that a work decision records as approved and that are still in state proposed: read, waiting for
/// `go`. A job that has run or been closed is not listed. Oldest decision first.
pub fn approved_work(records: &Records) -> Vec<QueuedWork> {
    let mut found: Vec<(Timestamp, QueuedWork)> = records
        .work_items
        .iter()
        .filter_map(|item| {
            let decision = crate::work_decisions::decision_of(records, item)?;
            let WorkDecisionState::Approved { job } = &decision.decision else {
                return None;
            };
            let record = records.jobs.get(job.as_str())?;
            (record.state() == JobState::Proposed).then(|| {
                (
                    decision.at,
                    QueuedWork {
                        job: job.clone(),
                        title: record.title(),
                        read: true,
                    },
                )
            })
        })
        .collect();
    found.sort_by(|a, b| (a.0, a.1.job.as_str()).cmp(&(b.0, b.1.job.as_str())));
    found.into_iter().map(|(_, work)| work).collect()
}

/// A request Athena writes for itself on the steward channel. It is the only way to build the text of one:
/// the fields are private and [`StewardRequest::new`] checks the finished text against the parse `athena plan`
/// uses for a request that has not been read ([`crate::reading::request_text_acceptance`] and
/// [`crate::reading::request_text_touches`]). A request with no acceptance bullet, with no path, or whose body
/// would be read as extra acceptance cannot be built, so `athena plan` never refuses it for lacking acceptance.
///
/// The text is: an optional `Priority:` line, the title, the body, an `Acceptance:` section of `- ` bullets
/// and a `Files:` line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StewardRequest {
    text: String,
}

impl StewardRequest {
    /// Builds the request. `title` is one line. `body` is free text, and none of its lines may start like a
    /// bullet (`-`, `*` or a number and a dot), because `athena plan` would read them as acceptance.
    /// `acceptance` is at least one non-blank single line, and `files` at least one path (a directory ends
    /// with `/`).
    ///
    /// The title, body and acceptance are run through [`plain_boundary_text`], so a word the admission
    /// scan rejects is reworded (the one running Athena becomes "the person running Athena") instead of
    /// making the request unworkable. A path with such a word cannot be reworded and is refused.
    pub fn new(
        priority: Option<crate::plan::Priority>,
        title: &str,
        body: &str,
        acceptance: &[String],
        files: &[String],
    ) -> Result<Self, String> {
        // The finished text is read by admission's boundary scan, so any boundary word in the words the
        // model or a source gave is reworded here. A path cannot be reworded, so one with a hit is refused.
        let title = plain_boundary_text(title.trim())?;
        let title = title.as_str();
        let body = plain_boundary_text(body)?;
        let acceptance = acceptance
            .iter()
            .map(|a| plain_boundary_text(a.trim()))
            .collect::<Result<Vec<_>, _>>()?;
        let acceptance: Vec<&str> = acceptance.iter().map(|a| a.as_str()).collect();
        for path in files {
            if let Some(hit) = athena_context::briefs::boundary_scan(path).first() {
                return Err(format!(
                    "the path {path:?} holds `{}`, which a request may not hold",
                    hit.term
                ));
            }
        }
        if title.is_empty() || title.contains('\n') {
            return Err("a steward request has a one-line title".into());
        }
        if acceptance.is_empty() || acceptance.iter().any(|a| a.is_empty() || a.contains('\n')) {
            return Err(
                "a steward request has at least one acceptance bullet, each one line".into(),
            );
        }
        if files.is_empty() || !files.iter().all(|f| crate::reading::looks_like_path(f)) {
            return Err("a steward request names at least one file, each a path".into());
        }
        let mut text = String::new();
        if let Some(p) = priority {
            text.push_str(&format!("Priority: {}\n\n", p.as_str()));
        }
        text.push_str(title);
        text.push_str("\n\n");
        if !body.trim().is_empty() {
            text.push_str(body.trim_end());
            text.push_str("\n\n");
        }
        text.push_str("Acceptance:\n");
        for bullet in &acceptance {
            text.push_str(&format!("- {bullet}\n"));
        }
        text.push_str(&format!("\nFiles: {}\n", files.join(", ")));
        let wanted: Vec<String> = acceptance.iter().map(|a| format!("- {a}")).collect();
        if crate::reading::request_text_acceptance(&text) != wanted {
            return Err("the body has lines that start like acceptance bullets".into());
        }
        let touched = crate::reading::request_text_touches(&text);
        if let Some(missing) = files.iter().find(|f| !touched.contains(f)) {
            return Err(format!("{missing:?} would not be read as a file"));
        }
        Ok(StewardRequest { text })
    }

    /// The request for a change the steward proposed, from the words the model gave. Bullets in the words
    /// become the acceptance and paths in them the files; where the words have none, the acceptance is that
    /// the change is made with fmt, clippy and test passing, and the file is the change's source.
    pub fn from_change(change: &ProposedChange) -> Result<Self, String> {
        let text = change.request.trim();
        let mut lines = text.lines();
        let first = lines.next().unwrap_or("").trim();
        let title = bullet_text(first).unwrap_or(first).to_string();
        let mut body: Vec<&str> = Vec::new();
        let mut acceptance: Vec<String> = Vec::new();
        for line in lines {
            let line = line.trim();
            let lower = line.to_lowercase();
            if lower == "acceptance:" || lower.starts_with("files:") {
                continue;
            }
            if let Some(bullet) = bullet_text(line) {
                acceptance.push(bullet.to_string());
            } else {
                body.push(line);
            }
        }
        if acceptance.is_empty() {
            acceptance = vec![
                format!("The change is made as described: {}", change.title.trim()),
                "No unrelated behavior changes; the existing tests pass".into(),
                "fmt, clippy and test pass".into(),
            ];
        }
        let mut files = crate::reading::request_text_touches(text);
        if files.is_empty() {
            let source = change.source.value.trim();
            files.push(if crate::reading::looks_like_path(source) {
                source.to_string()
            } else {
                "records/".to_string()
            });
        }
        Self::new(None, &title, &body.join("\n"), &acceptance, &files)
    }

    /// The text to record as the request.
    pub fn render(&self) -> String {
        self.text.clone()
    }
}

/// The words of a bullet line (`- x`, `* x` or `1. x`), without its marker.
fn bullet_text(line: &str) -> Option<&str> {
    let rest = line
        .strip_prefix("- ")
        .or_else(|| line.strip_prefix("* "))
        .or_else(|| {
            line.split_once(". ")
                .filter(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
                .map(|(_, rest)| rest)
        })?;
    let rest = rest.trim();
    (!rest.is_empty()).then_some(rest)
}

/// The real applier: a queued request, as `athena ask --later` writes one.
#[derive(Debug)]
pub struct RequestQueue;

impl Applier for RequestQueue {
    fn apply(&self, change: &ProposedChange, taken: &BTreeSet<String>) -> Result<QueuedRequest> {
        let mut id = RecordId::generate(crate::now());
        while taken.contains(id.as_str()) {
            id = RecordId::generate(crate::now());
        }
        let job = JobId::Id(id);
        let text = StewardRequest::from_change(change)
            .map_err(|e| anyhow::anyhow!("the request for {:?}: {e}", change.key))?
            .render();
        let request = Request {
            job: job.clone(),
            text,
            received_at: crate::now(),
            channel: REQUEST_CHANNEL.into(),
        };
        Ok(QueuedRequest {
            job,
            file: NewFile::record(&AnyRecord::Request(request)),
        })
    }
}

/// What became of a proposed change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    /// The role may change the rung itself: a request was queued for it.
    Applied(QueuedRequest),
    /// Nothing was applied; only the work item was recorded. The item carries a brief when the owner must
    /// supply an environment change or a token, and then it reaches the owner at any rung. Without a brief
    /// (the rung is above the role's limit) it reaches no owner surface.
    Proposed,
}

/// Decides a proposed change by the ladder. The work item is returned in both cases, so the finding is
/// recorded once; an applied change cites the queued request in its evidence.
pub fn decide(
    role: &RoleDefinition,
    change: &ProposedChange,
    applier: &dyn Applier,
    taken: &BTreeSet<String>,
    now: Timestamp,
) -> Result<(Decision, WorkItem)> {
    let mut evidence = change.evidence.clone();
    // A brief means the steward judged that the fix needs an environment change or a token the owner must
    // supply. That is the owner's, whatever the rung, so it is never applied. With no brief the steward
    // decides: it is applied inside its limit, and above it only recorded, without reaching the owner.
    let owner_bound = change.brief.is_some();
    let decision = if !owner_bound && role.may_change(change.rung) {
        let queued = applier.apply(change, taken)?;
        evidence.push(Reference::job(&queued.job));
        Decision::Applied(queued)
    } else {
        Decision::Proposed
    };
    let brief = match decision {
        Decision::Proposed => change.brief.clone(),
        Decision::Applied(_) => None,
    };
    // The owner's surfaces list only a work item of kind `Proposal`, so a briefed item of any kind is
    // recorded as one; its title, key and evidence still show where it came from.
    let kind = if owner_bound {
        WorkItemKind::Proposal
    } else {
        change.kind
    };
    let item = WorkItem {
        id: RecordId::generate(now),
        at: now,
        role: role.name.clone(),
        kind,
        key: change.key.clone(),
        title: change.title.clone(),
        rung: change.rung,
        source: change.source.clone(),
        evidence,
        brief,
    };
    Ok((decision, item))
}

// ---------------------------------------------------------------------------------------------------------
// Findings

/// The key of the blind spot for a source. It is made from the source's name alone, never from the text of
/// an error, so the same failure on the next run has the same key and is not queued again.
pub fn blind_spot_key(source: &str) -> String {
    format!("blind-spot:{source}")
}

/// The change for a source that could not be read. It is on the lowest rung, so the role queues a request to
/// find out why and make the source readable.
pub fn blind_spot_change(source: &str, title: &str) -> ProposedChange {
    ProposedChange {
        kind: WorkItemKind::BlindSpot,
        key: blind_spot_key(source),
        title: title.to_string(),
        rung: Ladder::Implementation,
        source: Reference::path(source),
        evidence: Vec::new(),
        request: blind_spot_request(source, title),
        brief: None,
    }
}

/// The change for a source that could not be read because the environment lacks a token or credential Athena
/// cannot supply, such as a missing `GH_TOKEN`. It carries the owner's brief (whose `if_yes` names what the
/// owner must do), so [`decide`] records it for the owner at any rung and never applies it. It is a proposal
/// with the source as its evidence, and its key differs from [`blind_spot_key`]'s, so a plain blind spot
/// recorded earlier for the same source does not hide it.
pub fn blind_spot_needing_owner(source: &str, title: &str, brief: OwnerBrief) -> ProposedChange {
    ProposedChange {
        kind: WorkItemKind::Proposal,
        key: format!("{}:owner-action", blind_spot_key(source)),
        title: title.to_string(),
        rung: Ladder::Implementation,
        source: Reference::path(source),
        evidence: vec![Reference::path(source)],
        request: blind_spot_request(source, title),
        brief: Some(brief),
    }
}

/// The request text for a blind spot, built through [`StewardRequest`]. It names the source's paths in the
/// workspace (or `crates/` for a source that has none to name).
fn blind_spot_request(source: &str, title: &str) -> String {
    let mut files: Vec<String> = SOURCES
        .iter()
        .filter(|s| s.name == source)
        .flat_map(|s| s.paths.iter().map(|p| p.to_string()))
        .filter(|p| crate::reading::looks_like_path(p))
        .collect();
    if files.is_empty() {
        files.push("crates/".to_string());
    }
    let acceptance = [
        format!("The cause of the failure to read {source} is found and written down"),
        format!("{source} is readable by the steward, or the notes say why it cannot be"),
        "fmt, clippy and test pass".to_string(),
    ];
    StewardRequest::new(
        None,
        &format!("Make the {source} source readable to the steward"),
        &format!("The steward could not read {source}: {title}. Find out why, and make it readable, or record why it cannot be."),
        &acceptance,
        &files,
    )
    .expect("a blind-spot request is well formed")
    .render()
}

/// Jobs that ended rejected or failed, grouped by class of work. Only groups of two or more repeat. The
/// steward is given this count as an input; it decides what the repeats mean.
pub fn repeated_failures(records: &Records) -> BTreeMap<String, Vec<JobId>> {
    let mut by_class: BTreeMap<String, Vec<JobId>> = BTreeMap::new();
    for job in records.request_jobs() {
        let ended_badly = job
            .outcome
            .as_ref()
            .is_some_and(|o| matches!(o.state, OutcomeState::Rejected | OutcomeState::Failed));
        let class = job.job.as_ref().and_then(|j| j.class_of_work.clone());
        if let (true, Some(class)) = (ended_badly, class) {
            by_class.entry(class).or_default().push(job.id().clone());
        }
    }
    by_class.retain(|_, jobs| jobs.len() >= 2);
    for jobs in by_class.values_mut() {
        jobs.sort();
    }
    by_class
}

// ---------------------------------------------------------------------------------------------------------
// The model's report, validated

/// The most work items one run may queue.
pub const MAX_ITEMS: usize = 20;

const MAX_TITLE: usize = 200;
const MAX_KEY: usize = 120;
const MAX_REQUEST: usize = 4000;
/// The fewest distinct instances a non-blind-spot item may cite: one instance is not a general weakness.
const MIN_EVIDENCE: usize = 2;

fn ladder(rung: RungOutput) -> Ladder {
    match rung {
        RungOutput::OwnerGoals => Ladder::OwnerGoals,
        RungOutput::BriefRequirements => Ladder::BriefRequirements,
        RungOutput::DesignDecisions => Ladder::DesignDecisions,
        RungOutput::DefaultsConventions => Ladder::DefaultsConventions,
        RungOutput::Implementation => Ladder::Implementation,
    }
}

/// Checks a reference the model gave: a job must exist, a commit must look like one, a path must stay inside
/// the workspace.
fn check_reference(
    kind: RefKindOutput,
    value: &str,
    records: &Records,
) -> Result<Reference, String> {
    let value = value.trim();
    match kind {
        RefKindOutput::Job => match JobId::parse(value) {
            Ok(id) if records.jobs.contains_key(id.as_str()) => Ok(Reference::job(&id)),
            _ => Err(format!("{value:?} is not a job in the records")),
        },
        RefKindOutput::Commit => {
            if (7..=40).contains(&value.len())
                && value
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            {
                Ok(Reference::commit(value))
            } else {
                Err(format!("{value:?} is not a commit id"))
            }
        }
        RefKindOutput::Path => {
            if value.is_empty()
                || value.starts_with('/')
                || value.starts_with('~')
                || value.contains('\n')
                || value.split('/').any(|part| part == "..")
            {
                Err(format!("{value:?} is not a path inside the workspace"))
            } else {
                Ok(Reference::path(value))
            }
        }
    }
}

fn check_key(key: &str) -> Result<String, String> {
    let key = key.trim();
    if key.is_empty() || key.len() > MAX_KEY {
        return Err(format!("a key is 1 to {MAX_KEY} characters"));
    }
    if !key
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b":_./,-".contains(&b))
    {
        return Err(format!(
            "{key:?}: a key has letters, digits, and : _ . / , - only"
        ));
    }
    // A key is stored and compared as written, so it is refused, not reworded.
    if let Some(hit) = athena_context::briefs::boundary_scan(key).first() {
        return Err(format!(
            "{key:?}: a key may not hold `{}`; use a plain key",
            hit.term
        ));
    }
    if key.starts_with("blind-spot:") {
        return Err(format!(
            "{key:?}: blind-spot keys are made by Athena from the source's name"
        ));
    }
    Ok(key.to_string())
}

/// What validation made of a report.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Validated {
    pub changes: Vec<ProposedChange>,
    /// Why each item that was dropped was dropped.
    pub rejected: Vec<String>,
}

/// Validates the steward's items against the records and the role's limit. An invalid item is dropped with a
/// reason and does not stop the others. A blind spot's key and rung are Athena's: the key is made from the
/// source's name, so it does not depend on the model's wording.
pub fn validate_items(
    items: Vec<StewardItemOutput>,
    role: &RoleDefinition,
    records: &Records,
) -> Validated {
    let mut out = Validated::default();
    for (n, item) in items.into_iter().enumerate() {
        if n >= MAX_ITEMS {
            out.rejected.push(format!(
                "item {}: a run queues at most {MAX_ITEMS} items",
                n + 1
            ));
            continue;
        }
        match validate_item(item, role, records) {
            Ok(change) => out.changes.push(change),
            Err(reason) => out.rejected.push(format!("item {}: {reason}", n + 1)),
        }
    }
    out
}

fn validate_item(
    item: StewardItemOutput,
    role: &RoleDefinition,
    records: &Records,
) -> Result<ProposedChange, String> {
    // The title is stored in the work item and copied into requests, so it is reworded here, before the
    // length check, because the plain wording can be longer.
    let title = plain_boundary_text(item.title.trim())?;
    if title.is_empty() || title.contains('\n') || title.chars().count() > MAX_TITLE {
        return Err(format!(
            "a title is one line of 1 to {MAX_TITLE} characters"
        ));
    }
    if item.kind == StewardKindOutput::BlindSpot {
        let source = item.source.value.trim();
        if !source_names().contains(&source) {
            return Err(format!(
                "{source:?} is not a source; the sources are {}",
                source_names().join(", ")
            ));
        }
        // A blind spot with a brief is a missing token or environment the owner must supply.
        return match item.brief {
            Some(raw) => {
                let brief = check_brief(raw)
                    .map_err(|e| format!("{}: brief: {e}", blind_spot_key(source)))?;
                Ok(blind_spot_needing_owner(source, &title, brief))
            }
            None => Ok(blind_spot_change(source, &title)),
        };
    }
    let key = check_key(&item.key)?;
    if item.evidence.is_empty() {
        return Err(format!(
            "{key}: an item that is not a blind spot cites its evidence"
        ));
    }
    let source = check_reference(item.source.kind, &item.source.value, records)
        .map_err(|e| format!("{key}: source: {e}"))?;
    let evidence = item
        .evidence
        .iter()
        .map(|e| check_reference(e.kind, &e.value, records))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("{key}: evidence: {e}"))?;
    // One instance is not a general weakness. A repeated failure counts distinct jobs only, since a path or
    // a commit id is not checked to exist; a proposal counts distinct references other than its own source,
    // which says where the idea came from and not that the weakness is general.
    let mut instances: Vec<&Reference> = Vec::new();
    for reference in &evidence {
        let counts = match item.kind {
            StewardKindOutput::RepeatedFailure => reference.kind == RefKind::Job,
            _ => *reference != source,
        };
        if counts && !instances.contains(&reference) {
            instances.push(reference);
        }
    }
    if instances.len() < MIN_EVIDENCE {
        let unit = match item.kind {
            StewardKindOutput::RepeatedFailure => "job instance(s)",
            _ => "reference(s) other than its source",
        };
        return Err(format!(
            "{key}: evidence holds {} distinct {unit}; one instance is not a general weakness, so cite at \
             least {MIN_EVIDENCE}",
            instances.len()
        ));
    }
    let rung = ladder(item.rung);
    let request = plain_boundary_text(item.request.unwrap_or_default().trim())
        .map_err(|e| format!("{key}: request: {e}"))?;
    let brief = item
        .brief
        .map(|b| check_brief(b).map_err(|e| format!("{key}: brief: {e}")))
        .transpose()?;
    // A briefed item goes to the owner and is never applied, so it needs no request.
    if role.may_change(rung) && brief.is_none() && request.is_empty() {
        return Err(format!(
            "{key}: rung {} is at or below your limit, so the item needs a request to queue",
            rung.as_str()
        ));
    }
    if request.chars().count() > MAX_REQUEST {
        return Err(format!(
            "{key}: a request is at most {MAX_REQUEST} characters"
        ));
    }
    Ok(ProposedChange {
        kind: match item.kind {
            StewardKindOutput::RepeatedFailure => WorkItemKind::RepeatedFailure,
            _ => WorkItemKind::Proposal,
        },
        key,
        title,
        rung,
        source,
        evidence,
        request,
        brief,
    })
}

/// The most words one field of a brief may hold, so the whole card stays short enough for the decisions page.
const MAX_BRIEF_WORDS: usize = 20;

/// Checks the five fields of a brief: each is one non-empty line of at most [`MAX_BRIEF_WORDS`] words, and
/// none holds a word the admission scan refuses (it is reworded, as a title is).
fn check_brief(raw: StewardBriefOutput) -> Result<OwnerBrief, String> {
    let field = |name: &str, text: String| -> Result<String, String> {
        let text = plain_boundary_text(text.trim()).map_err(|e| format!("{name}: {e}"))?;
        let words = text.split_whitespace().count();
        if text.is_empty() || text.contains('\n') || words > MAX_BRIEF_WORDS {
            return Err(format!(
                "{name} is one line of 1 to {MAX_BRIEF_WORDS} words"
            ));
        }
        Ok(text)
    };
    Ok(OwnerBrief {
        question: field("question", raw.question)?,
        if_yes: field("if_yes", raw.if_yes)?,
        if_no: field("if_no", raw.if_no)?,
        cost: field("cost", raw.cost)?,
        recommendation: field("recommendation", raw.recommendation)?,
    })
}

// ---------------------------------------------------------------------------------------------------------
// The brief

/// The steward's user prompt: what is in its workspace, what Athena counted, and what is already queued.
pub fn brief(
    role: &RoleDefinition,
    readable: &[&str],
    unreadable: &[&str],
    failures: &BTreeMap<String, Vec<JobId>>,
    known_keys: &BTreeSet<String>,
    audience: Option<&AudienceRating>,
) -> String {
    let mut text = String::from("# Steward run\n\n");
    text.push_str(
        "You work read-only in the current directory, which holds Athena's code, a copy of `records/`, and \
         `GIT-LOG.txt` (recent commit subjects; the full history is not available). Inspect it with Read, \
         Grep, Glob, `git log|show|diff|status`, and `ls`. Read GitHub with `gh run list|view`, \
         `gh pr list|view`, and `gh api <endpoint>` (GET only). Nothing else runs.\n\n",
    );
    text.push_str(&format!(
        "## Your limit\n\nYou may change rungs at or below `{}` yourself: for those, give a `request` that \
         says what to do, and Athena queues it as a job. Above that, Athena only records your item and does \
         not ask the owner. The top two rungs are never changed by a role. The owner decides only an item \
         that carries a `brief`: write one when the fix needs an environment change or a token or credential \
         Athena lacks, whatever the rung, and put what the owner must do in `if_yes`. Decide everything else \
         yourself, with a null `brief`.\n\n",
        role.highest_rung.as_str()
    ));
    text.push_str("## Sources\n\n");
    for source in SOURCES.iter().filter(|s| readable.contains(&s.name)) {
        text.push_str(&format!("- {}: {}\n", source.name, source.paths.join(", ")));
    }
    text.push_str(&format!(
        "\n## GitHub\n\nThe source `{GITHUB_SOURCE}` is CI runs, pull requests, and deploys, read with `gh`. If \
         `gh` fails or has no access (no `GH_TOKEN` or `GITHUB_TOKEN` set), report a blind spot with source \
         `{GITHUB_SOURCE}`. When the cause is a missing token, give it a `brief` whose `if_yes` names setting it.\n"
    ));
    if !unreadable.is_empty() {
        text.push_str(&format!(
            "\nAthena could not write these sources and has already reported them: {}.\n",
            unreadable.join(", ")
        ));
    }
    text.push_str(
        "\nFor any other source you cannot read, report a blind spot whose `source.value` is that source's \
         name. Its key is made from the name.\n\n",
    );
    text.push_str("## Counted by Athena (an input, not a finding)\n\n");
    if failures.is_empty() {
        text.push_str("No class of work has two or more rejected or failed jobs.\n");
    }
    for (class, jobs) in failures {
        let ids: Vec<&str> = jobs.iter().map(JobId::as_str).collect();
        text.push_str(&format!(
            "- class `{class}`: {} jobs ended rejected or failed: {}\n",
            jobs.len(),
            ids.join(", ")
        ));
    }
    text.push('\n');
    text.push_str(&crate::audience::brief_section(audience));
    text.push_str("\n## Already queued (do not report these again)\n\n");
    if known_keys.is_empty() {
        text.push_str("Nothing yet.\n");
    }
    for key in known_keys.iter().rev().take(200) {
        text.push_str(&format!("- {key}\n"));
    }
    text.push_str(
        "\n## Your report\n\nReturn `items`: at most 20, empty when there is nothing to report. Each cites \
         its source and evidence by reference (a job id that exists, a path in the workspace, or a commit \
         id); copy no data. A key is stable for the same finding.\n",
    );
    text
}

// ---------------------------------------------------------------------------------------------------------
// Recording the invocation

fn pending_dir(state: &StateDir) -> PathBuf {
    state.root().join("steward-pending")
}

/// Keeps an invocation's record until a commit carries it. A run that queues nothing makes no commit, so
/// its record waits for the next one.
fn stash_invocation(state: &StateDir, record: &Invocation) -> Result<()> {
    let dir = pending_dir(state);
    std::fs::create_dir_all(&dir)?;
    let any = AnyRecord::Invocation(Box::new(record.clone()));
    std::fs::write(
        dir.join(format!("{}.json", record.job.as_str())),
        any.to_json(),
    )
    .context("keeping the steward's invocation record")
}

/// The invocation records waiting for a commit, with the files that hold them.
fn pending_invocations(state: &StateDir) -> Vec<(PathBuf, NewFile)> {
    let Ok(entries) = std::fs::read_dir(pending_dir(state)) else {
        return Vec::new();
    };
    let mut found: Vec<(PathBuf, NewFile)> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let bytes = std::fs::read(entry.path()).ok()?;
            let record: AnyRecord = serde_json::from_slice(&bytes).ok()?;
            matches!(&record, AnyRecord::Invocation(i) if i.role == Role::Steward)
                .then(|| (entry.path(), NewFile::record(&record)))
        })
        .collect();
    found.sort_by(|a, b| a.0.cmp(&b.0));
    found
}

/// Removes a run's directory in the state directory when the run ends, however it ends.
struct Cleanup(PathBuf);

impl Drop for Cleanup {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

// ---------------------------------------------------------------------------------------------------------
// A run

/// What a run did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    /// Work items queued, by key.
    pub queued: Vec<String>,
    /// Requests queued to apply a change the role may make itself.
    pub applied: Vec<JobId>,
    /// Items of the model's report that failed validation, with the reason.
    pub rejected: Vec<String>,
}

/// What the model said, validated.
struct Consulted {
    changes: Vec<ProposedChange>,
    rejected: Vec<String>,
}

/// Runs the model once over a fresh workspace, records the invocation, and validates its report.
fn consult(
    athena: &Athena,
    view: &dyn View,
    role: &RoleDefinition,
    records: &Records,
    now: Timestamp,
) -> Result<(Consulted, Vec<&'static str>)> {
    let head = athena.head()?;
    let jc = JobConfig::at(&athena.git, &head)?;
    // The run is no job, but it has an id of its own: its scratch directory and its invocation record are
    // named by it.
    let job = JobId::Id(RecordId::generate(now));
    let job_dir = athena.state.job_dir(&job);
    let _cleanup = Cleanup(job_dir.clone());
    let workspace = job_dir.join("workspace");
    let unreadable = view.workspace(&workspace)?;
    let readable: Vec<&str> = SOURCES
        .iter()
        .map(|s| s.name)
        .filter(|name| !unreadable.contains(name))
        .collect();
    let known_keys: BTreeSet<String> = records.work_items.iter().map(|w| w.key.clone()).collect();
    let user_prompt = brief(
        role,
        &readable,
        &unreadable,
        &repeated_failures(records),
        &known_keys,
        crate::audience::latest(records),
    );
    let composed: Composed = steward_system_prompt(&role.prompt, role.version);
    let grant = ToolGrant {
        tools: vec!["Read".into(), "Grep".into(), "Glob".into(), "Bash".into()],
        commands: BTreeMap::from([
            (
                "git".to_string(),
                ["status", "diff", "log", "show"].map(String::from).to_vec(),
            ),
            (
                "gh".to_string(),
                ["run", "pr", "api"].map(String::from).to_vec(),
            ),
            ("ls".to_string(), vec!["*".to_string()]),
        ]),
        writes: false,
        permission_mode: "dontAsk".into(),
    };
    // The steward borrows the verifier's model and budget (docs/design/roles-and-ladder.md).
    let spec = athena.agent_spec(
        &jc,
        &job,
        1,
        Role::Steward,
        &jc.config.models.verifier,
        &composed,
        user_prompt,
        &grant,
        &workspace,
        Side::Read,
        &BTreeMap::new(),
        jc.config.budget.verifier_usd,
        jc.config.budget.verifier_timeout_s,
        steward_schema(),
    )?;
    let facts = crate::invocation::InvocationFacts {
        job: &job,
        spec: &spec,
        composed: &composed,
        config: &jc.config,
        fake: athena.is_fake(),
    };
    let redactor = athena.redactor(&jc.config, Some(&job))?;
    let (output, record) = match athena.invoke_and_record(&facts, &redactor)? {
        Ok(done) => done,
        Err(error) => bail!("the steward could not run: {error}"),
    };
    // The invocation cost money whatever the model said, so its record is kept before anything else.
    stash_invocation(&athena.state, &record)?;
    if output.outcome != InvocationOutcome::Success {
        bail!(
            "the steward did not complete: {}",
            record.detail.as_deref().unwrap_or("no detail")
        );
    }
    let report: StewardOutput = serde_json::from_value(output.structured.unwrap_or_default())
        .context("the steward returned no valid report")?;
    let mut validated = validate_items(report.items, role, records);
    // What the model wrote goes into records, so it is redacted first.
    let mut text: Vec<String> = validated
        .changes
        .iter()
        .flat_map(|c| [c.title.clone(), c.request.clone()])
        .collect();
    redactor.redact_all(&mut text)?;
    let mut text = text.into_iter();
    for change in validated.changes.iter_mut() {
        change.title = text.next().unwrap_or_default();
        change.request = text.next().unwrap_or_default();
    }
    Ok((
        Consulted {
            changes: validated.changes,
            rejected: validated.rejected,
        },
        unreadable,
    ))
}

/// One steward run: reads through `view`, asks the model, queues work items through [`decide`], and commits
/// them with the role definition (when it is not yet recorded) and the invocation records in one records
/// commit. Does nothing, and commits nothing, when there is nothing to queue. A nested run makes no model
/// call and does nothing.
pub fn run(
    athena: &Athena,
    view: &dyn View,
    applier: &dyn Applier,
    role: &RoleDefinition,
    now: Timestamp,
) -> Result<Report> {
    if athena.nested.is_some() {
        return Ok(Report::default());
    }
    let mut candidates: Vec<ProposedChange> = Vec::new();
    let mut rejected: Vec<String> = Vec::new();
    let mut known_keys: BTreeSet<String> = BTreeSet::new();
    let mut taken_jobs: BTreeSet<String> = BTreeSet::new();
    let mut role_recorded = false;

    match view.records() {
        Ok(records) => {
            known_keys = records.work_items.iter().map(|w| w.key.clone()).collect();
            taken_jobs = records.jobs.keys().cloned().collect();
            taken_jobs.extend(
                records
                    .steward_runs
                    .iter()
                    .map(|i| i.job.as_str().to_string()),
            );
            role_recorded = records
                .roles
                .iter()
                .any(|r| r.name == role.name && r.version == role.version);
            for path in &records.invalid {
                candidates.push(blind_spot_change(
                    path,
                    "A record file could not be read as a record",
                ));
            }
            let (consulted, unreadable) = consult(athena, view, role, &records, now)?;
            for source in unreadable {
                candidates.push(blind_spot_change(
                    source,
                    "Athena could not write it to the steward's workspace",
                ));
            }
            candidates.extend(consulted.changes);
            rejected = consulted.rejected;
        }
        Err(_) => candidates.push(blind_spot_change(
            RECORDS_SOURCE,
            "The records could not be read",
        )),
    }

    let mut items: Vec<WorkItem> = Vec::new();
    let mut requests: Vec<QueuedRequest> = Vec::new();
    let mut seen = known_keys;
    for change in candidates {
        if !seen.insert(change.key.clone()) {
            continue;
        }
        let (decision, item) = decide(role, &change, applier, &taken_jobs, now)?;
        item.validate()
            .map_err(|reason| anyhow::anyhow!("work item {}: {reason}", item.key))?;
        if let Decision::Applied(queued) = decision {
            taken_jobs.insert(queued.job.as_str().to_string());
            requests.push(queued);
        }
        items.push(item);
    }
    if items.is_empty() {
        return Ok(Report {
            rejected,
            ..Report::default()
        });
    }

    let mut files: Vec<NewFile> = Vec::new();
    let mut trailers: Vec<(&str, String)> = Vec::new();
    if !role_recorded {
        let record = AnyRecord::Role(Box::new(role.clone()));
        trailers.push(("Athena-Record", record.canonical_path()));
        files.push(NewFile::record(&record));
    }
    for item in &items {
        let record = AnyRecord::WorkItem(Box::new(item.clone()));
        trailers.push(("Athena-Record", record.canonical_path()));
        files.push(NewFile::record(&record));
    }
    for queued in &requests {
        trailers.push(("Athena-Job", queued.job.as_str().to_string()));
        files.push(queued.file.clone());
    }
    let waiting = pending_invocations(&athena.state);
    for (_, file) in &waiting {
        trailers.push(("Athena-Record", file.path.clone()));
        files.push(file.clone());
    }
    let subject = format!(
        "Steward: {} work item(s), {} request(s) queued",
        items.len(),
        requests.len()
    );
    let committer = Committer {
        git: &athena.git,
        state: &athena.state,
    };
    committer.commit_records(
        &files,
        &message(
            &subject,
            "Work items from the steward's model-backed look at everything Athena has done. Each cites its \
             source and evidence by reference.",
            &trailers,
        ),
    )?;
    for (path, _) in waiting {
        let _ = std::fs::remove_file(path);
    }
    Ok(Report {
        queued: items.iter().map(|i| i.key.clone()).collect(),
        applied: requests.into_iter().map(|q| q.job).collect(),
        rejected,
    })
}

/// True when a reference is a job.
pub fn is_job(reference: &Reference) -> bool {
    reference.kind == RefKind::Job
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pr::LinkState;
    use athena_context::outputs::StewardRefOutput;
    use std::cell::RefCell;
    use std::collections::HashMap;

    fn at() -> Timestamp {
        "2026-10-14T12:00:00Z".parse().unwrap()
    }

    fn structural_requests(athena: &Athena) -> Vec<String> {
        crate::code_health::tests::open_requests(athena)
            .into_iter()
            .filter(|t| t.starts_with(crate::code_health::STRUCTURAL_MARKER))
            .collect()
    }

    #[derive(Default)]
    struct Said(RefCell<Vec<String>>);

    impl crate::Ui for Said {
        fn line(&self, text: &str) {
            self.0.borrow_mut().push(text.to_string());
        }
    }

    #[test]
    fn note_finished_checks_code_health_after_a_landing_and_only_then() {
        use crate::code_health::tests::{big_file, land, set_up};
        let (_dir, _state, mut athena) = set_up();
        let now = crate::now();
        land(
            &athena,
            &[("crates/x/src/big.rs", big_file())],
            "j1",
            now,
            0,
        );

        // A rejected or failed job is no landing: nothing is checked or queued.
        let ui = Said::default();
        athena.note_finished(OutcomeState::Rejected, &ui);
        athena.note_finished(OutcomeState::Failed, &ui);
        assert!(ui.0.borrow().is_empty(), "{:?}", ui.0.borrow());
        assert!(structural_requests(&athena).is_empty());

        // A landed job is checked, and the file over its limit gets one request.
        athena.note_finished(OutcomeState::Landed, &ui);
        assert!(ui.0.borrow().iter().any(|l| l.starts_with("code health")));
        let requests = structural_requests(&athena);
        assert_eq!(requests.len(), 1, "{requests:?}");
        assert!(requests[0].starts_with("Structural pass: crates/x/src/big.rs"));

        // A nested run does it too: it only queues requests and calls no model.
        athena.nested = Some("20261026-100000-aaaa".into());
        athena.note_finished(OutcomeState::Landed, &ui);
        assert_eq!(
            structural_requests(&athena).len(),
            1,
            "the open request is not queued twice"
        );
    }

    fn strings(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn steward_request_builder_refuses_what_athena_plan_would_refuse() {
        let ok = strings(&["It works"]);
        let files = strings(&["crates/x/src/a.rs"]);
        assert!(StewardRequest::new(None, "Title", "", &[], &files).is_err());
        assert!(StewardRequest::new(None, "Title", "", &strings(&["  "]), &files).is_err());
        assert!(StewardRequest::new(None, "Title", "", &strings(&["a\nb"]), &files).is_err());
        assert!(StewardRequest::new(None, "Title", "", &ok, &[]).is_err());
        assert!(StewardRequest::new(None, "Title", "", &ok, &strings(&["word"])).is_err());
        assert!(StewardRequest::new(None, "", "", &ok, &files).is_err());
        assert!(StewardRequest::new(None, "A\nB", "", &ok, &files).is_err());
        assert!(
            StewardRequest::new(None, "Title", "text\n- stray bullet", &ok, &files).is_err(),
            "a body bullet would be read as acceptance"
        );
        assert!(StewardRequest::new(None, "Title", "1. stray", &ok, &files).is_err());
        let text = StewardRequest::new(
            Some(crate::plan::Priority::High),
            "Title",
            "Some words.",
            &ok,
            &files,
        )
        .unwrap()
        .render();
        assert_eq!(
            text,
            "Priority: high\n\nTitle\n\nSome words.\n\nAcceptance:\n- It works\n\nFiles: crates/x/src/a.rs\n"
        );
        assert_eq!(
            crate::reading::request_text_acceptance(&text),
            ["- It works"]
        );
        assert_eq!(
            crate::reading::request_text_touches(&text),
            ["crates/x/src/a.rs"]
        );
    }

    #[test]
    fn steward_request_from_a_change_keeps_the_models_bullets_and_paths() {
        let mut c = change(Ladder::Implementation);
        c.request =
            "Fix the parser\n\nIn crates/x/src/p.rs please\nAcceptance:\n1. It parses\n* It is tested".into();
        let text = StewardRequest::from_change(&c).unwrap().render();
        assert_eq!(
            crate::reading::request_text_acceptance(&text),
            ["- It parses", "- It is tested"]
        );
        assert_eq!(
            crate::reading::request_text_touches(&text),
            ["crates/x/src/p.rs"]
        );
        assert_eq!(text.matches("Acceptance:").count(), 1, "{text}");
    }

    #[test]
    fn steward_requests_from_every_writer_pass_the_plan_parse() {
        use crate::code_health::{
            BUSY_FILE_LINES, Breach, CodeHealth, FileHealth, MAX_FN_LINES, design_review_text,
            structural_text,
        };
        let file = FileHealth {
            path: "crates/x/src/big.rs".into(),
            lines: 2100,
            longest_fn: 210,
            longest_fn_name: "sprawl".into(),
            weekly_landings: 1,
            citations: 1,
            limit_lines: BUSY_FILE_LINES,
            limit_fn: MAX_FN_LINES,
            breaches: vec![
                Breach::FileLength { lines: 2100 },
                Breach::FunctionLength {
                    name: "sprawl".into(),
                    lines: 210,
                },
            ],
        };
        let health = CodeHealth {
            files: vec![file.clone()],
            suite_seconds: Some(12.0),
        };
        let landing = crate::code_health::Landing {
            at: 0,
            files: vec!["crates/x/src/big.rs".into()],
        };
        let mut texts: Vec<(String, String)> = vec![
            ("structural pass".into(), structural_text(&file)),
            (
                "design review".into(),
                design_review_text(&health, &Records::default(), &[landing], 10),
            ),
        ];
        // The writers that go through the queue: an introspection follow-up and a blind spot, a model-written
        // request with no bullets and no path, and one with both.
        let queue = RequestQueue;
        let mut bare = change(Ladder::Implementation);
        bare.source = Reference::path("records/jobs");
        let mut full = change(Ladder::Implementation);
        full.request = "Follow up\n\nAcceptance:\n- It is done\nFiles: crates/x/src/a.rs".into();
        let mut changes = vec![
            ("bare follow-up".to_string(), bare),
            ("full follow-up".to_string(), full),
        ];
        for source in source_names() {
            changes.push((
                format!("blind spot {source}"),
                blind_spot_change(source, "boom"),
            ));
        }
        for (name, c) in &changes {
            let queued = queue.apply(c, &BTreeSet::new()).unwrap();
            let AnyRecord::Request(request) =
                AnyRecord::parse(&queued.file.path, &queued.file.bytes).unwrap()
            else {
                panic!("{name}: not a request");
            };
            assert_eq!(request.channel, REQUEST_CHANNEL);
            texts.push((name.clone(), request.text));
        }
        for (name, text) in &texts {
            let acceptance = crate::reading::request_text_acceptance(text);
            let touches = crate::reading::request_text_touches(text);
            assert!(!acceptance.is_empty(), "{name} has no acceptance:\n{text}");
            assert!(!touches.is_empty(), "{name} names no file:\n{text}");
            assert!(text.contains("\nAcceptance:\n- "), "{name}:\n{text}");
            assert!(text.contains("\nFiles: "), "{name}:\n{text}");
            // What `athena plan` makes of it: the acceptance is not missing.
            let mut entry = crate::plan::PlanEntry::bare("x", name);
            entry.goal = text.lines().find(|l| !l.trim().is_empty()).unwrap().into();
            entry.acceptance = acceptance;
            entry.touches = touches;
            assert!(
                !entry.missing().contains(&"acceptance"),
                "{name} is refused for acceptance"
            );
        }
    }

    fn change(rung: Ladder) -> ProposedChange {
        ProposedChange {
            kind: WorkItemKind::Proposal,
            key: format!("proposal:{}", rung.as_str()),
            title: "A change".into(),
            rung,
            source: Reference::path("records/jobs"),
            evidence: vec![Reference::job(
                &JobId::parse("20261010-153012-k7q2").unwrap(),
            )],
            request: "Make the change.".into(),
            brief: Some(owner_brief()),
        }
    }

    /// A change the steward decides itself: no environment or token need, so no brief.
    fn plain_change(rung: Ladder) -> ProposedChange {
        ProposedChange {
            brief: None,
            ..change(rung)
        }
    }

    fn token_brief() -> OwnerBrief {
        OwnerBrief {
            question: "Can you set GH_TOKEN where Athena runs?".into(),
            if_yes: "You set GH_TOKEN, then approve the work to make GitHub readable.".into(),
            if_no: "The steward stays blind to CI runs and pull requests.".into(),
            cost: "A few minutes of your time.".into(),
            recommendation: "Yes: without it the steward cannot read GitHub.".into(),
        }
    }

    fn owner_brief() -> OwnerBrief {
        OwnerBrief {
            question: "Should the steward retry a failed check once?".into(),
            if_yes: "A failed check runs a second time.".into(),
            if_no: "A failed check stops the job at once.".into(),
            cost: "About one more minute per failure.".into(),
            recommendation: "Yes: most failures here pass on the second run.".into(),
        }
    }

    fn brief_output() -> StewardBriefOutput {
        StewardBriefOutput {
            question: "Should the steward retry a failed check once?".into(),
            if_yes: "A failed check runs a second time.".into(),
            if_no: "A failed check stops the job at once.".into(),
            cost: "About one more minute per failure.".into(),
            recommendation: "Yes: most failures here pass on the second run.".into(),
        }
    }

    /// An applier that counts its calls and writes nothing.
    #[derive(Default)]
    struct Counting(RefCell<u32>);

    impl Applier for Counting {
        fn apply(&self, _: &ProposedChange, _: &BTreeSet<String>) -> Result<QueuedRequest> {
            *self.0.borrow_mut() += 1;
            Ok(QueuedRequest {
                job: JobId::parse("20261014-120000-aaaa").unwrap(),
                file: NewFile::text("records/x", ""),
            })
        }
    }

    #[test]
    fn an_unbriefed_change_above_the_limit_is_recorded_without_a_brief_and_not_applied() {
        // No environment or token need, so no brief: the steward decides, and the owner is not asked.
        let role = steward(at());
        for rung in [
            Ladder::OwnerGoals,
            Ladder::BriefRequirements,
            Ladder::DesignDecisions,
        ] {
            let applier = Counting::default();
            let (decision, item) =
                decide(&role, &plain_change(rung), &applier, &BTreeSet::new(), at()).unwrap();
            assert_eq!(decision, Decision::Proposed, "{rung:?}");
            assert_eq!(*applier.0.borrow(), 0, "{rung:?} is not applied");
            assert_eq!(item.rung, rung);
            assert_eq!(item.evidence.len(), 1, "the evidence is cited");
            assert_eq!(item.brief, None, "{rung:?} carries no brief");
            assert!(item.validate().is_ok());
            // The owner's list does not hold it.
            let mut records = Records::default();
            records.roles.push(role.clone());
            records.work_items.push(item);
            assert!(
                crate::work_decisions::open_proposals(&records).is_empty(),
                "{rung:?} is not listed"
            );
        }
    }

    #[test]
    fn a_briefed_change_goes_to_the_owner_at_every_rung_and_is_never_applied() {
        let role = steward(at());
        for rung in Ladder::ALL {
            let applier = Counting::default();
            let (decision, item) =
                decide(&role, &change(rung), &applier, &BTreeSet::new(), at()).unwrap();
            assert_eq!(decision, Decision::Proposed, "{rung:?}");
            assert_eq!(*applier.0.borrow(), 0, "{rung:?} is not applied");
            assert_eq!(item.kind, WorkItemKind::Proposal);
            assert_eq!(item.brief, Some(owner_brief()), "{rung:?} keeps the brief");
            assert!(item.validate().is_ok());
            let mut records = Records::default();
            records.roles.push(role.clone());
            records.work_items.push(item.clone());
            let open = crate::work_decisions::open_proposals(&records);
            assert_eq!(open.len(), 1, "{rung:?} is listed");
            assert_eq!(open[0].brief, Some(owner_brief()));
        }
    }

    #[test]
    fn a_briefed_item_of_any_kind_is_recorded_as_a_proposal() {
        let role = steward(at());
        let mut c = change(Ladder::Implementation);
        c.kind = WorkItemKind::RepeatedFailure;
        c.key = "repeat:token".into();
        let (_, item) = decide(&role, &c, &Counting::default(), &BTreeSet::new(), at()).unwrap();
        assert_eq!(item.kind, WorkItemKind::Proposal);
        assert_eq!(item.key, "repeat:token");
        // Without a brief the kind is kept.
        let mut plain = plain_change(Ladder::Implementation);
        plain.kind = WorkItemKind::RepeatedFailure;
        let (_, item) =
            decide(&role, &plain, &Counting::default(), &BTreeSet::new(), at()).unwrap();
        assert_eq!(item.kind, WorkItemKind::RepeatedFailure);
    }

    #[test]
    fn a_missing_token_blind_spot_carries_its_brief_and_reaches_the_owner() {
        let role = steward(at());
        let change = blind_spot_needing_owner("github", "gh has no GH_TOKEN", token_brief());
        assert_eq!(change.key, "blind-spot:github:owner-action");
        assert_ne!(change.key, blind_spot_key("github"));
        assert_eq!(change.rung, Ladder::Implementation);
        let applier = Counting::default();
        let (decision, item) = decide(&role, &change, &applier, &BTreeSet::new(), at()).unwrap();
        assert_eq!(decision, Decision::Proposed);
        assert_eq!(*applier.0.borrow(), 0, "no request is queued");
        assert_eq!(item.kind, WorkItemKind::Proposal);
        assert_eq!(item.brief, Some(token_brief()));
        assert_eq!(item.source, Reference::path("github"));
        assert!(item.validate().is_ok());
        let mut records = Records::default();
        records.roles.push(role);
        records.work_items.push(item);
        assert_eq!(crate::work_decisions::open_proposals(&records).len(), 1);
    }

    #[test]
    fn an_applied_change_does_not_carry_the_brief() {
        let role = steward(at());
        let (decision, item) = decide(
            &role,
            &plain_change(Ladder::Implementation),
            &Counting::default(),
            &BTreeSet::new(),
            at(),
        )
        .unwrap();
        assert!(matches!(decision, Decision::Applied(_)));
        assert_eq!(item.brief, None);
    }

    #[test]
    fn a_briefed_item_needs_no_request_and_a_plain_in_limit_item_still_does() {
        let role = steward(at());
        let records = records_with_job("20261010-153012-k7q2");
        // In limit, with a brief and no request: accepted, since it is never applied.
        let mut briefed = item(
            StewardKindOutput::RepeatedFailure,
            "repeat:needs-token",
            RungOutput::Implementation,
        );
        briefed.request = None;
        // In limit, no brief, no request: refused.
        let mut plain = item(
            StewardKindOutput::RepeatedFailure,
            "repeat:plain",
            RungOutput::Implementation,
        );
        plain.request = None;
        plain.brief = None;
        // A github blind spot with a brief becomes the owner-action change; without one it is the plain one.
        let mut spot = item(
            StewardKindOutput::BlindSpot,
            "ignored",
            RungOutput::OwnerGoals,
        );
        spot.source = StewardRefOutput {
            kind: RefKindOutput::Path,
            value: "github".into(),
        };
        spot.evidence.clear();
        let mut plain_spot = spot.clone();
        plain_spot.brief = None;
        let valid = validate_items(vec![briefed, plain, spot, plain_spot], &role, &records);
        assert_eq!(valid.rejected.len(), 1, "{:?}", valid.rejected);
        assert!(valid.rejected[0].contains("repeat:plain"));
        assert_eq!(valid.changes.len(), 3);
        assert_eq!(valid.changes[0].brief, Some(owner_brief()));
        assert_eq!(valid.changes[1].key, "blind-spot:github:owner-action");
        assert_eq!(valid.changes[1].brief, Some(owner_brief()));
        assert_eq!(valid.changes[2].key, "blind-spot:github");
        assert_eq!(valid.changes[2].brief, None);
        // A bad field in a blind spot's brief drops the item.
        let mut bad = item(
            StewardKindOutput::BlindSpot,
            "ignored",
            RungOutput::OwnerGoals,
        );
        bad.source.value = "github".into();
        bad.evidence.clear();
        bad.brief = Some(StewardBriefOutput {
            cost: " ".into(),
            ..brief_output()
        });
        let invalid = validate_items(vec![bad], &role, &records);
        assert!(invalid.changes.is_empty());
        assert!(invalid.rejected[0].contains("brief: cost"), "{invalid:?}");
    }

    #[test]
    fn the_steward_output_parser_reads_the_five_brief_fields() {
        let role = steward(at());
        let records = records_with_job("20261010-153012-k7q2");
        let json = serde_json::json!({ "items": [{
            "kind": "proposal", "key": "proposal:retry", "title": "Retry a failed check",
            "rung": "design-decisions",
            "source": { "kind": "path", "value": "records/jobs" },
            "evidence": [
                { "kind": "job", "value": "20261010-153012-k7q2" },
                { "kind": "job", "value": "20261011-153012-k7q3" }
            ],
            "request": null,
            "brief": {
                "question": "Should the steward retry a failed check once?",
                "if_yes": "A failed check runs a second time.",
                "if_no": "A failed check stops the job at once.",
                "cost": "About one more minute per failure.",
                "recommendation": "Yes: most failures here pass on the second run."
            }
        }] });
        let output: StewardOutput = serde_json::from_value(json).unwrap();
        let valid = validate_items(output.items, &role, &records);
        assert!(valid.rejected.is_empty(), "{:?}", valid.rejected);
        assert_eq!(valid.changes[0].brief, Some(owner_brief()));
        // A brief with an empty or multi-line field drops the item with a reason.
        for bad in [" ", "one\ntwo"] {
            let mut raw = item(
                StewardKindOutput::Proposal,
                "proposal:retry",
                RungOutput::DesignDecisions,
            );
            raw.brief = Some(StewardBriefOutput {
                cost: bad.into(),
                ..brief_output()
            });
            let valid = validate_items(vec![raw], &role, &records);
            assert!(valid.changes.is_empty());
            assert!(
                valid.rejected[0].contains("brief: cost"),
                "{:?}",
                valid.rejected
            );
        }
    }

    #[test]
    fn a_change_on_a_lower_rung_is_applied() {
        let role = steward(at());
        for rung in [Ladder::DefaultsConventions, Ladder::Implementation] {
            let applier = Counting::default();
            let (decision, item) =
                decide(&role, &plain_change(rung), &applier, &BTreeSet::new(), at()).unwrap();
            assert!(matches!(decision, Decision::Applied(_)), "{rung:?}");
            assert_eq!(*applier.0.borrow(), 1);
            assert!(
                item.evidence.iter().any(is_job),
                "the item cites the queued request"
            );
        }
    }

    #[test]
    fn a_role_with_a_higher_limit_still_cannot_change_the_top_two_rungs() {
        let mut role = steward(at());
        role.highest_rung = Ladder::OwnerGoals;
        let applier = Counting::default();
        let (decision, _) = decide(
            &role,
            &plain_change(Ladder::BriefRequirements),
            &applier,
            &BTreeSet::new(),
            at(),
        )
        .unwrap();
        assert_eq!(decision, Decision::Proposed);
        assert_eq!(*applier.0.borrow(), 0);
    }

    #[test]
    fn a_blind_spot_names_its_source_and_its_key_ignores_the_failure_text() {
        let role = steward(at());
        let a = blind_spot_change("github", "gh: HTTP 401 at 12:00:01");
        let b = blind_spot_change("github", "gh: HTTP 502 at 12:07:44, try again");
        assert_eq!(a.key, "blind-spot:github");
        assert_eq!(a.key, b.key, "the key does not carry error text");
        assert_ne!(a.title, b.title);
        let (decision, item) =
            decide(&role, &a, &Counting::default(), &BTreeSet::new(), at()).unwrap();
        assert!(matches!(decision, Decision::Applied(_)));
        assert_eq!(item.kind, WorkItemKind::BlindSpot);
        assert_eq!(item.source, Reference::path("github"));
        assert!(item.validate().is_ok());
    }

    /// The second job `item()` cites.
    const SECOND_JOB: &str = "20261011-153012-k7q3";

    fn records_with_jobs(ids: &[&str]) -> Records {
        let mut records = Records::default();
        for id in ids {
            records.jobs.insert(
                id.to_string(),
                crate::store::JobRecords {
                    id: Some(JobId::parse(id).unwrap()),
                    ..Default::default()
                },
            );
        }
        records
    }

    /// The records `item()` cites: the given job and a second one.
    fn records_with_job(id: &str) -> Records {
        records_with_jobs(&[id, SECOND_JOB])
    }

    fn item(kind: StewardKindOutput, key: &str, rung: RungOutput) -> StewardItemOutput {
        StewardItemOutput {
            kind,
            key: key.into(),
            title: "Two jobs failed the same way".into(),
            rung,
            source: StewardRefOutput {
                kind: RefKindOutput::Path,
                value: "records/jobs".into(),
            },
            evidence: vec![
                StewardRefOutput {
                    kind: RefKindOutput::Job,
                    value: "20261010-153012-k7q2".into(),
                },
                StewardRefOutput {
                    kind: RefKindOutput::Job,
                    value: SECOND_JOB.into(),
                },
            ],
            request: Some("Add the convention.".into()),
            brief: Some(brief_output()),
        }
    }

    #[test]
    fn a_valid_item_becomes_a_proposed_change() {
        let role = steward(at());
        let records = records_with_job("20261010-153012-k7q2");
        let valid = validate_items(
            vec![item(
                StewardKindOutput::RepeatedFailure,
                "repeat:docs",
                RungOutput::DefaultsConventions,
            )],
            &role,
            &records,
        );
        assert!(valid.rejected.is_empty(), "{:?}", valid.rejected);
        let change = &valid.changes[0];
        assert_eq!(change.kind, WorkItemKind::RepeatedFailure);
        assert_eq!(change.rung, Ladder::DefaultsConventions);
        assert_eq!(change.request, "Add the convention.");
        assert_eq!(
            change.evidence,
            vec![
                Reference::job(&JobId::parse("20261010-153012-k7q2").unwrap()),
                Reference::job(&JobId::parse(SECOND_JOB).unwrap()),
            ]
        );
    }

    /// The word for the one who runs Athena, built from fragments so no tracked file holds it.
    fn boundary_word() -> String {
        ["oper", "ator"].concat()
    }

    /// The text of the request a queued file holds.
    fn queued_text(file: &NewFile) -> String {
        match AnyRecord::parse(&file.path, &file.bytes).unwrap() {
            AnyRecord::Request(request) => request.text,
            other => panic!("not a request: {other:?}"),
        }
    }

    #[test]
    fn a_steward_proposal_with_a_boundary_word_is_written_without_it() {
        let word = boundary_word();
        let role = steward(at());
        let records = records_with_job("20261010-153012-k7q2");
        let mut raw = item(
            StewardKindOutput::Proposal,
            "proposal:recurring-duty",
            RungOutput::DefaultsConventions,
        );
        raw.title = format!("Tell the {word} when a duty recurs");
        raw.request = Some(format!(
            "Ask the {word} before each run.\n- The {word} is told\nFiles: records/jobs"
        ));
        // No brief: the steward decides this itself (a brief would send it to the owner instead).
        raw.brief = None;
        // The seed trips the admission scan, so the test would fail if nothing cleaned it.
        assert!(!crate::reading::scan_request_input(&raw.title).is_empty());

        let valid = validate_items(vec![raw.clone()], &role, &records);
        assert!(valid.rejected.is_empty(), "{:?}", valid.rejected);
        let change = &valid.changes[0];
        assert!(change.title.contains("the person running Athena"));

        // Applied: the queued request holds no boundary word and passes the admission scan.
        let (decision, work_item) =
            decide(&role, change, &RequestQueue, &BTreeSet::new(), at()).unwrap();
        let Decision::Applied(queued) = decision else {
            panic!("the change is on a rung the role may change");
        };
        let text = queued_text(&queued.file);
        assert!(
            athena_context::briefs::boundary_scan(&text).is_empty(),
            "{text}"
        );
        assert!(crate::reading::scan_request_input(&text).is_empty());
        assert!(text.contains("the person running Athena"), "{text}");
        assert!(athena_context::briefs::boundary_scan(&work_item.title).is_empty());

        // Proposed only (above the role's limit): the stored work item is clean too.
        raw.key = "proposal:above".into();
        raw.rung = RungOutput::DesignDecisions;
        let valid = validate_items(vec![raw], &role, &records);
        let (decision, work_item) = decide(
            &role,
            &valid.changes[0],
            &RequestQueue,
            &BTreeSet::new(),
            at(),
        )
        .unwrap();
        assert_eq!(decision, Decision::Proposed);
        assert!(athena_context::briefs::boundary_scan(&work_item.title).is_empty());
        assert!(work_item.title.contains("the person running Athena"));
    }

    #[test]
    fn a_key_or_path_with_a_boundary_word_is_refused_with_the_word_named() {
        let word = boundary_word();
        let role = steward(at());
        let records = records_with_job("20261010-153012-k7q2");
        let valid = validate_items(
            vec![item(
                StewardKindOutput::Proposal,
                &format!("proposal:{word}"),
                RungOutput::DesignDecisions,
            )],
            &role,
            &records,
        );
        assert!(valid.changes.is_empty());
        assert!(valid.rejected[0].contains(&word), "{:?}", valid.rejected);

        let err = StewardRequest::new(
            None,
            "Title",
            "",
            &strings(&["fmt passes"]),
            &[format!("crates/{word}/")],
        )
        .unwrap_err();
        assert!(err.contains(&word), "{err}");
    }

    #[test]
    fn invalid_items_are_dropped_with_a_reason_and_do_not_stop_the_rest() {
        let role = steward(at());
        let records = records_with_job("20261010-153012-k7q2");
        let mut no_evidence = item(
            StewardKindOutput::Proposal,
            "a",
            RungOutput::DesignDecisions,
        );
        no_evidence.evidence.clear();
        let mut unknown_job = item(
            StewardKindOutput::Proposal,
            "b",
            RungOutput::DesignDecisions,
        );
        unknown_job.evidence[0].value = "20200101-000000-zzzz".into();
        let mut bad_path = item(
            StewardKindOutput::Proposal,
            "c",
            RungOutput::DesignDecisions,
        );
        bad_path.source.value = "../outside".into();
        let mut bad_commit = item(
            StewardKindOutput::Proposal,
            "d",
            RungOutput::DesignDecisions,
        );
        bad_commit.evidence[0] = StewardRefOutput {
            kind: RefKindOutput::Commit,
            value: "not-a-sha".into(),
        };
        let mut no_request = item(
            StewardKindOutput::RepeatedFailure,
            "e",
            RungOutput::Implementation,
        );
        no_request.request = None;
        no_request.brief = None;
        let reserved = item(
            StewardKindOutput::Proposal,
            "blind-spot:github",
            RungOutput::DesignDecisions,
        );
        let spaced = item(
            StewardKindOutput::Proposal,
            "has space",
            RungOutput::DesignDecisions,
        );
        let mut multiline = item(
            StewardKindOutput::Proposal,
            "f",
            RungOutput::DesignDecisions,
        );
        multiline.title = "one\ntwo".into();
        let good = item(
            StewardKindOutput::Proposal,
            "good",
            RungOutput::DesignDecisions,
        );
        let valid = validate_items(
            vec![
                no_evidence,
                unknown_job,
                bad_path,
                bad_commit,
                no_request,
                reserved,
                spaced,
                multiline,
                good,
            ],
            &role,
            &records,
        );
        assert_eq!(valid.rejected.len(), 8, "{:#?}", valid.rejected);
        assert_eq!(valid.changes.len(), 1);
        assert_eq!(valid.changes[0].key, "good");
        // A proposal above the limit needs no request.
        let mut proposal = item(
            StewardKindOutput::Proposal,
            "p",
            RungOutput::DesignDecisions,
        );
        proposal.request = None;
        assert_eq!(
            validate_items(vec![proposal], &role, &records)
                .changes
                .len(),
            1
        );
    }

    fn evidence_of(kind: RefKindOutput, value: &str) -> StewardRefOutput {
        StewardRefOutput {
            kind,
            value: value.into(),
        }
    }

    #[test]
    fn one_instance_is_not_a_general_weakness() {
        let role = steward(at());
        let records = records_with_job("20261010-153012-k7q2");
        let first = "20261010-153012-k7q2";
        let job = |id: &str| evidence_of(RefKindOutput::Job, id);

        // Each refused item has the evidence given, the kind given, and a valid key, request and rung.
        let make = |kind: StewardKindOutput, evidence: Vec<StewardRefOutput>| {
            let mut raw = item(kind, "weak:one", RungOutput::Implementation);
            raw.evidence = evidence;
            raw
        };
        let refused = [
            // A repeated failure with one job.
            make(StewardKindOutput::RepeatedFailure, vec![job(first)]),
            // A proposal with one job.
            make(StewardKindOutput::Proposal, vec![job(first)]),
            // A path pads a repeated failure but is not a counted instance.
            make(
                StewardKindOutput::RepeatedFailure,
                vec![
                    job(first),
                    evidence_of(RefKindOutput::Path, "docs/spec.toml"),
                ],
            ),
            // A commit id is not checked to exist, so it is not counted either.
            make(
                StewardKindOutput::RepeatedFailure,
                vec![job(first), evidence_of(RefKindOutput::Commit, "abcdef1")],
            ),
            // The same job twice, once with spaces around it, counts once.
            make(
                StewardKindOutput::RepeatedFailure,
                vec![job(first), job(&format!(" {first} "))],
            ),
            // A proposal that echoes its own source (`records/jobs`) adds no instance.
            make(
                StewardKindOutput::Proposal,
                vec![
                    job(first),
                    evidence_of(RefKindOutput::Path, " records/jobs "),
                ],
            ),
        ];
        for raw in refused {
            let valid = validate_items(vec![raw.clone()], &role, &records);
            assert!(
                valid.changes.is_empty(),
                "accepted {:?} with {:?}",
                raw.kind,
                raw.evidence
            );
            let reason = &valid.rejected[0];
            assert!(reason.contains("weak:one"), "{reason}");
            assert!(reason.contains("not a general weakness"), "{reason}");
            assert!(reason.contains("1 distinct"), "{reason}");
        }

        let accepted = [
            // A repeated failure with two distinct jobs.
            make(
                StewardKindOutput::RepeatedFailure,
                vec![job(first), job(SECOND_JOB)],
            ),
            // A proposal with a job and a document.
            make(
                StewardKindOutput::Proposal,
                vec![
                    job(first),
                    evidence_of(RefKindOutput::Path, "docs/spec.toml"),
                ],
            ),
            // A proposal may rest on two documents.
            make(
                StewardKindOutput::Proposal,
                vec![
                    evidence_of(RefKindOutput::Path, "BRIEF.md"),
                    evidence_of(RefKindOutput::Path, "docs/spec.toml"),
                ],
            ),
        ];
        for raw in accepted {
            let valid = validate_items(vec![raw], &role, &records);
            assert!(valid.rejected.is_empty(), "{:?}", valid.rejected);
            assert_eq!(valid.changes.len(), 1);
        }

        // A blind spot is Athena's own report that a source cannot be read, so it needs no evidence.
        let mut spot = item(
            StewardKindOutput::BlindSpot,
            "ignored",
            RungOutput::OwnerGoals,
        );
        spot.source = evidence_of(RefKindOutput::Path, "github");
        spot.evidence.clear();
        spot.brief = None;
        let valid = validate_items(vec![spot], &role, &records);
        assert!(valid.rejected.is_empty(), "{:?}", valid.rejected);
        assert_eq!(valid.changes.len(), 1);
    }

    #[test]
    fn a_blind_spot_must_name_a_known_source_and_its_key_is_made_from_the_name() {
        let role = steward(at());
        let records = Records::default();
        let mut spot = item(
            StewardKindOutput::BlindSpot,
            "whatever the model wrote",
            RungOutput::OwnerGoals,
        );
        spot.source = StewardRefOutput {
            kind: RefKindOutput::Path,
            value: "github".into(),
        };
        spot.evidence.clear();
        spot.brief = None;
        spot.title = "gh said: HTTP 401 at 12:00:01".into();
        let valid = validate_items(vec![spot.clone()], &role, &records);
        let change = &valid.changes[0];
        assert_eq!(change.key, "blind-spot:github");
        assert_eq!(change.rung, Ladder::Implementation, "the rung is Athena's");
        assert_eq!(change.source, Reference::path("github"));
        spot.source.value = "the moon".into();
        let invalid = validate_items(vec![spot], &role, &records);
        assert!(invalid.changes.is_empty());
        assert_eq!(invalid.rejected.len(), 1);
    }

    #[test]
    fn a_run_queues_at_most_twenty_items() {
        let role = steward(at());
        let records = records_with_job("20261010-153012-k7q2");
        let items: Vec<StewardItemOutput> = (0..25)
            .map(|n| {
                item(
                    StewardKindOutput::Proposal,
                    &format!("k{n}"),
                    RungOutput::DesignDecisions,
                )
            })
            .collect();
        let valid = validate_items(items, &role, &records);
        assert_eq!(valid.changes.len(), MAX_ITEMS);
        assert_eq!(valid.rejected.len(), 5);
    }

    #[test]
    fn the_brief_names_the_sources_the_failures_and_the_queued_keys() {
        let role = steward(at());
        let failures = BTreeMap::from([(
            "docs".to_string(),
            vec![
                JobId::parse("20261010-153012-k7q2").unwrap(),
                JobId::parse("20261011-153012-k7q3").unwrap(),
            ],
        )]);
        let known = BTreeSet::from(["blind-spot:github".to_string()]);
        let names: Vec<&str> = SOURCES.iter().map(|s| s.name).collect();
        let text = brief(&role, &names, &["git-log"], &failures, &known, None);
        assert!(text.contains("## Audience rating"));
        assert!(text.contains("No audience rating"));
        for name in [
            "jobs",
            "events",
            "introspections",
            "class-registry",
            "decisions",
        ] {
            assert!(text.contains(&format!("- {name}: records/")), "{name}");
        }
        assert!(text.contains("- git-log: GIT-LOG.txt"));
        assert!(text.contains("class `docs`: 2 jobs"));
        assert!(text.contains("- blind-spot:github"));
        assert!(
            text.contains("could not write these sources and has already reported them: git-log")
        );
        assert!(text.contains("`defaults-conventions`"));
        let readable: Vec<&str> = names.iter().copied().filter(|n| *n != "git-log").collect();
        let without = brief(
            &role,
            &readable,
            &["git-log"],
            &BTreeMap::new(),
            &BTreeSet::new(),
            None,
        );
        assert!(!without.contains("- git-log: GIT-LOG.txt"));
        assert!(without.contains("No class of work"));
    }

    #[test]
    fn improvement_requests_are_the_open_steward_channel_requests_only() {
        let mut records = Records::default();
        let mut add = |id: &str, channel: &str, closed: bool| {
            let job = JobId::parse(id).unwrap();
            let at: Timestamp = "2026-11-01T12:00:00Z".parse().unwrap();
            let outcome = closed.then(|| athena_data::records::Outcome {
                job: job.clone(),
                state: athena_data::records::OutcomeState::Abandoned,
                reason: "closed".into(),
                at,
                totals: None,
                branch: None,
                base_commit: None,
                candidate_commit: None,
                after_blocked: false,
                through_commit: None,
            });
            records.jobs.insert(
                id.to_string(),
                crate::store::JobRecords {
                    id: Some(job.clone()),
                    request: Some(Request {
                        job,
                        text: format!("Do {id}."),
                        received_at: at,
                        channel: channel.into(),
                    }),
                    outcome,
                    ..Default::default()
                },
            );
        };
        add("20261101-120000-bbbb", REQUEST_CHANNEL, false);
        add("20261101-120000-aaaa", REQUEST_CHANNEL, false);
        add("20261101-120000-cccc", USER_QUEUE_CHANNEL, false);
        add("20261101-120000-dddd", REQUEST_CHANNEL, true);
        assert_eq!(
            improvement_requests(&records),
            ["20261101-120000-aaaa", "20261101-120000-bbbb"],
            "the open steward-channel requests; not the cli one, not the closed one"
        );
    }

    /// Adds a request job on `channel` with `text`: dispatched (it has a job record), or closed.
    fn add_request_job(records: &mut Records, id: &str, channel: &str, text: &str, closed: bool) {
        let job = JobId::parse(id).unwrap();
        let at: Timestamp = "2026-11-01T12:00:00Z".parse().unwrap();
        let AnyRecord::Job(record) = crate::status::records_worktree_tests::job_record(id, "c")
        else {
            unreachable!("job_record builds a job record");
        };
        let outcome = closed.then(|| athena_data::records::Outcome {
            job: job.clone(),
            state: OutcomeState::Abandoned,
            reason: "closed".into(),
            at,
            totals: None,
            branch: None,
            base_commit: None,
            candidate_commit: None,
            after_blocked: false,
            through_commit: None,
        });
        records.jobs.insert(
            id.to_string(),
            crate::store::JobRecords {
                id: Some(job.clone()),
                request: Some(Request {
                    job,
                    text: text.into(),
                    received_at: at,
                    channel: channel.into(),
                }),
                job: Some(*record),
                outcome,
                ..Default::default()
            },
        );
    }

    /// Adds a request job with a job record, made `minute` past noon, that ended as `outcome` (none: still
    /// dispatched) and whose verification passed or failed.
    fn add_verified_job(
        records: &mut Records,
        id: &str,
        channel: &str,
        text: &str,
        minute: u32,
        outcome: Option<OutcomeState>,
        pass: bool,
    ) {
        add_request_job(records, id, channel, text, false);
        let at: Timestamp = format!("2026-11-01T12:{minute:02}:00Z").parse().unwrap();
        let record = records.jobs.get_mut(id).unwrap();
        record.request.as_mut().unwrap().received_at = at;
        record.outcome = outcome.map(|state| athena_data::records::Outcome {
            job: JobId::parse(id).unwrap(),
            state,
            reason: "ended".into(),
            at,
            totals: None,
            branch: None,
            base_commit: None,
            candidate_commit: None,
            after_blocked: false,
            through_commit: None,
        });
        record.verification = Some(athena_data::records::Verification {
            job: JobId::parse(id).unwrap(),
            candidate_commit: "0".repeat(40),
            verified_fingerprint: "0".repeat(64),
            tool_config_from_base: vec![],
            checks: vec![],
            check_cleanup: vec![],
            verifier_invocation: None,
            criteria: vec![],
            findings: vec![],
            request_reading_mismatch: None,
            agent_verdict: None,
            final_verdict: if pass {
                athena_data::records::Verdict::Pass
            } else {
                athena_data::records::Verdict::Fail
            },
            reasons: vec![],
            inputs: vec![],
            summary: None,
        });
    }

    fn pr_link(
        job: &str,
        number: u64,
        state: crate::pr::LinkState,
        bases: &[&str],
    ) -> crate::pr::PrLink {
        crate::pr::PrLink {
            pr_number: number,
            host: "github.com".into(),
            repository: "example/project".into(),
            head: "a".repeat(40),
            job: job.into(),
            state,
            merged_commit: None,
            base_jobs: bases.iter().map(|b| b.to_string()).collect(),
        }
    }

    fn listed(work: &[LandableWork]) -> Vec<String> {
        work.iter().map(|w| w.job.as_str().to_string()).collect()
    }

    const A: &str = "20261101-120000-aaa1";
    const B: &str = "20261101-120001-aaa2";
    const C: &str = "20261101-120002-aaa3";
    const D: &str = "20261101-120003-aaa4";

    #[test]
    fn unmerged_work_lists_a_blocked_verified_job_and_an_open_unlanded_one() {
        let mut records = Records::default();
        // A: `go` recorded it landed, its pull request is open. B: verified, landing blocked.
        add_verified_job(
            &mut records,
            A,
            "cli",
            "Do a.",
            1,
            Some(OutcomeState::Landed),
            true,
        );
        add_verified_job(
            &mut records,
            B,
            "steward",
            "Do b.",
            2,
            Some(OutcomeState::Blocked),
            true,
        );
        let open = HashMap::from([(A.to_string(), pr_link(A, 7, LinkState::Open, &[]))]);
        let work = landable_from(&records, &open, &BTreeSet::new());
        assert_eq!(listed(&work), [A, B], "oldest first");
        assert!(!work[0].blocked && work[1].blocked);
        assert_eq!(work[0].title, records.jobs[A].title());
        // With no open link A is not listed; B is blocked, so it needs no link.
        let work = landable_from(&records, &HashMap::new(), &BTreeSet::new());
        assert_eq!(listed(&work), [B]);
    }

    #[test]
    fn unmerged_work_leaves_out_taken_closed_unfinished_carried_and_other_channel_jobs() {
        let mut records = Records::default();
        let mut id = 0;
        let mut add = |records: &mut Records, outcome, pass, channel: &str| {
            id += 1;
            let job = format!("20261101-12{id:02}00-b{id:03}");
            let text = format!("Do thing {}.", "x".repeat(id));
            add_verified_job(records, &job, channel, &text, id as u32, outcome, pass);
            job
        };
        let landed = Some(OutcomeState::Landed);
        let open_job = add(&mut records, landed, true, "cli");
        let taken = add(&mut records, landed, true, "cli");
        let merged_other = add(&mut records, landed, true, "cli");
        let carried = add(&mut records, landed, true, "cli");
        let dispatched = add(&mut records, None, true, "cli");
        let failed = add(&mut records, Some(OutcomeState::Failed), true, "cli");
        let rejected = add(&mut records, Some(OutcomeState::Rejected), true, "cli");
        let abandoned = add(&mut records, Some(OutcomeState::Abandoned), true, "cli");
        let web = add(&mut records, Some(OutcomeState::Blocked), true, "web");
        let unverified = add(&mut records, Some(OutcomeState::Blocked), false, "cli");
        // A queued request: no job record, no outcome, no verification.
        add_request_job(
            &mut records,
            "20261101-125900-ccc1",
            "cli",
            "Queued work.",
            false,
        );
        records.jobs.get_mut("20261101-125900-ccc1").unwrap().job = None;
        // `open` is what the caller reads from the link files: only open links are in it. `taken` has a
        // landed link and `merged_other` one merged with other content, so neither is in `open`.
        let open = HashMap::from([
            (
                open_job.clone(),
                pr_link(&open_job, 1, LinkState::Open, &[]),
            ),
            (carried.clone(), pr_link(&carried, 4, LinkState::Open, &[])),
        ]);
        // A landed pull request carried `carried`'s branch.
        let links = vec![
            (
                JobId::parse(&taken).unwrap(),
                pr_link(&taken, 2, LinkState::Landed, &[&carried]),
            ),
            (
                JobId::parse(&merged_other).unwrap(),
                pr_link(&merged_other, 3, LinkState::MergedUnverified, &[]),
            ),
        ];
        let work = landable_from(&records, &open, &carried_jobs(&links));
        assert_eq!(
            listed(&work),
            [open_job.as_str()],
            "only the open, uncarried landed job"
        );
        for left_out in [
            &dispatched,
            &failed,
            &rejected,
            &abandoned,
            &web,
            &unverified,
        ] {
            assert!(
                !listed(&work).contains(left_out),
                "{left_out} must not be listed"
            );
        }
        // The same jobs with every other kind of link and state still list only the open one.
        assert_eq!(
            landable_from(&records, &open, &BTreeSet::new()).len(),
            2,
            "uncarried, both open ones"
        );
    }

    #[test]
    fn unmerged_work_lists_only_the_newest_candidate_of_a_line_and_nothing_of_a_done_line() {
        let mut records = Records::default();
        // A and B ask the same words, and both are landed locally with an open pull request.
        add_verified_job(
            &mut records,
            A,
            "cli",
            "Do the same.",
            1,
            Some(OutcomeState::Landed),
            true,
        );
        add_verified_job(
            &mut records,
            B,
            "cli",
            "Do the same.",
            2,
            Some(OutcomeState::Landed),
            true,
        );
        let mut open = HashMap::from([
            (A.to_string(), pr_link(A, 1, LinkState::Open, &[])),
            (B.to_string(), pr_link(B, 2, LinkState::Open, &[])),
        ]);
        let work = landable_from(&records, &open, &BTreeSet::new());
        assert_eq!(listed(&work), [B], "one landing for the line");
        assert_eq!(work[0].also, [JobId::parse(A).unwrap()]);
        // The host takes B: the line is done, so A would be a second copy and is not listed.
        open.remove(B);
        assert!(landable_from(&records, &open, &BTreeSet::new()).is_empty());
        // A third job asks the same words later and is landed by the host: the line is done too.
        add_verified_job(
            &mut records,
            C,
            "cli",
            "Do the same.",
            3,
            Some(OutcomeState::Landed),
            true,
        );
        open.remove(C);
        assert!(landable_from(&records, &open, &BTreeSet::new()).is_empty());
    }

    #[test]
    fn carried_jobs_follow_the_base_jobs_of_landed_links_down_a_stack() {
        let id = |s: &str| JobId::parse(s).unwrap();
        // D landed carrying C, whose branch was built on B, which was built on A. An open link's own
        // `base_jobs` carries nothing until its pull request lands.
        let links = vec![
            (id(D), pr_link(D, 4, LinkState::Landed, &[C])),
            (id(C), pr_link(C, 3, LinkState::Open, &[B])),
            (id(B), pr_link(B, 2, LinkState::Open, &[A])),
            (id(A), pr_link(A, 1, LinkState::Open, &[])),
        ];
        let carried = carried_jobs(&links);
        assert_eq!(
            carried,
            BTreeSet::from([A.to_string(), B.to_string(), C.to_string()])
        );
        // Nothing landed: nothing is carried.
        let none = vec![(id(C), pr_link(C, 3, LinkState::Open, &[B]))];
        assert!(carried_jobs(&none).is_empty());
    }

    #[test]
    fn leftover_row_outcome_says_what_the_drain_does_with_each_job_and_agrees_with_interrupted_work()
     {
        const LIVE: &str = "20261101-120000-aaa1";
        const GONE: &str = "20261101-120001-aaa2";
        const STEWARD: &str = "20261101-120002-aaa3";
        const RETRIED: &str = "20261101-120003-aaa4";
        const CLOSED: &str = "20261101-120004-aaa5";
        const WEB: &str = "20261101-120005-aaa6";
        const MISSING: &str = "20261101-120006-aaa7";
        const RETRY_OF_RETRIED: &str = "20261101-120007-aaa8";
        let mut records = Records::default();
        add_request_job(&mut records, LIVE, USER_QUEUE_CHANNEL, "Do live.", false);
        add_request_job(&mut records, GONE, USER_QUEUE_CHANNEL, "Do gone.", false);
        add_request_job(&mut records, STEWARD, REQUEST_CHANNEL, "Do steward.", false);
        add_request_job(
            &mut records,
            RETRIED,
            USER_QUEUE_CHANNEL,
            "Do retried.",
            false,
        );
        add_request_job(&mut records, CLOSED, USER_QUEUE_CHANNEL, "Do closed.", true);
        add_request_job(&mut records, WEB, "web", "Do web.", false);
        add_request_job(
            &mut records,
            RETRY_OF_RETRIED,
            USER_QUEUE_CHANNEL,
            &format!("try again on {RETRIED}"),
            true,
        );
        let worked_on = |job: &str| job == LIVE;
        let outcome = |job: &str| leftover_row_outcome(&records, job, &worked_on);
        assert_eq!(outcome(LIVE), LeftoverRow::Live);
        assert_eq!(outcome(GONE), LeftoverRow::Retry);
        assert_eq!(outcome(STEWARD), LeftoverRow::Retry);
        assert_eq!(
            outcome(RETRIED),
            LeftoverRow::AlreadyRetried(RETRY_OF_RETRIED.into())
        );
        assert_eq!(
            outcome(CLOSED),
            LeftoverRow::NotInterrupted("abandoned".into())
        );
        assert_eq!(outcome(WEB), LeftoverRow::OtherChannel("web".into()));
        assert_eq!(outcome(MISSING), LeftoverRow::NoRecord);

        // Retry is exactly what `interrupted_work` lists.
        let listed: Vec<String> = interrupted_work(&records, &worked_on)
            .iter()
            .map(|w| w.job.as_str().to_string())
            .collect();
        for job in [LIVE, GONE, STEWARD, RETRIED, CLOSED, WEB, MISSING] {
            assert_eq!(
                outcome(job) == LeftoverRow::Retry,
                listed.contains(&job.to_string()),
                "{job}: {listed:?}"
            );
        }
        // The channel filter is the one the drain has always had.
        assert_eq!(DRAINED_CHANNELS, ["steward", "cli"]);
    }

    #[test]
    fn a_dispatched_job_whose_process_is_alive_is_not_listed_as_interrupted() {
        const JOB: &str = "20261101-120000-aaa1";
        let mut records = Records::default();
        add_request_job(&mut records, JOB, USER_QUEUE_CHANNEL, "Do it.", false);
        let ids = |running: bool| -> Vec<String> {
            interrupted_work(&records, &|_| running)
                .iter()
                .map(|w| w.job.as_str().to_string())
                .collect()
        };
        assert_eq!(ids(false), [JOB]);
        assert!(ids(true).is_empty());
    }

    #[test]
    fn unread_steward_and_cli_requests_are_queued_work_oldest_first() {
        let mut records = Records::default();
        let mut add = |id: &str, channel: &str, at: &str, closed: bool| {
            let job = JobId::parse(id).unwrap();
            let outcome = closed.then(|| athena_data::records::Outcome {
                job: job.clone(),
                state: athena_data::records::OutcomeState::Abandoned,
                reason: "closed".into(),
                at: at.parse().unwrap(),
                totals: None,
                branch: None,
                base_commit: None,
                candidate_commit: None,
                after_blocked: false,
                through_commit: None,
            });
            records.jobs.insert(
                id.to_string(),
                crate::store::JobRecords {
                    id: Some(job.clone()),
                    request: Some(Request {
                        job,
                        text: format!("Do {id}."),
                        received_at: at.parse().unwrap(),
                        channel: channel.into(),
                    }),
                    outcome,
                    ..Default::default()
                },
            );
        };
        add(
            "20261016-120000-bbbb",
            REQUEST_CHANNEL,
            "2026-10-16T12:00:00Z",
            false,
        );
        add(
            "20261015-120000-aaaa",
            REQUEST_CHANNEL,
            "2026-10-15T12:00:00Z",
            false,
        );
        add(
            "20261014-120000-cccc",
            USER_QUEUE_CHANNEL,
            "2026-10-14T12:00:00Z",
            false,
        );
        // Same time as the cli request above: the tie goes by job id.
        add(
            "20261014-120000-cccb",
            USER_QUEUE_CHANNEL,
            "2026-10-14T12:00:00Z",
            false,
        );
        // Not queued any more, and another channel: both left out.
        add(
            "20261013-120000-dddd",
            USER_QUEUE_CHANNEL,
            "2026-10-13T12:00:00Z",
            true,
        );
        add("20261012-120000-eeee", "web", "2026-10-12T12:00:00Z", false);
        let queued = queued_work(&records);
        let ids: Vec<&str> = queued.iter().map(|q| q.job.as_str()).collect();
        assert_eq!(
            ids,
            [
                "20261014-120000-cccb",
                "20261014-120000-cccc",
                "20261015-120000-aaaa",
                "20261016-120000-bbbb",
            ]
        );
        assert_eq!(queued[2].title, "Do 20261015-120000-aaaa.");
    }

    #[test]
    fn set_aside_work_lists_requests_refused_three_times_oldest_first_and_queued_work_keeps_them() {
        use crate::status::reading_rule_tests::{job_id, reading_invocation};
        const RULE: (&str, &str) = ("check_reading_references", "relies on repo paths");
        let mut records = Records::default();
        let mut add = |n: u32, channel: &str, text: &str, at: &str, closed: bool, reads: u32| {
            let job = job_id(n);
            let at: Timestamp = at.parse().unwrap();
            let mut invocations = Vec::new();
            for read in 0..reads {
                for attempt in 1..=2 {
                    invocations.push(reading_invocation(
                        n,
                        read * 2 + attempt,
                        1000 + i64::from(read * 2 + attempt),
                        attempt,
                        Some(RULE),
                    ));
                }
            }
            let outcome = closed.then(|| athena_data::records::Outcome {
                job: job.clone(),
                state: athena_data::records::OutcomeState::Abandoned,
                reason: "closed".into(),
                at,
                totals: None,
                branch: None,
                base_commit: None,
                candidate_commit: None,
                after_blocked: false,
                through_commit: None,
            });
            records.jobs.insert(
                job.as_str().to_string(),
                crate::store::JobRecords {
                    id: Some(job.clone()),
                    request: Some(Request {
                        job,
                        text: text.into(),
                        received_at: at,
                        channel: channel.into(),
                    }),
                    invocations,
                    outcome,
                    ..Default::default()
                },
            );
        };
        add(
            3,
            REQUEST_CHANNEL,
            "Do three.",
            "2026-10-16T12:00:00Z",
            false,
            3,
        );
        add(
            2,
            USER_QUEUE_CHANNEL,
            "try again on 20261001-000009-bbbb",
            "2026-10-15T12:00:00Z",
            false,
            3,
        );
        add(4, "web", "Do four.", "2026-10-14T12:00:00Z", false, 3);
        add(
            5,
            USER_QUEUE_CHANNEL,
            "Do five.",
            "2026-10-13T12:00:00Z",
            true,
            3,
        );
        // Refused twice is owed one diagnosed read, not set aside.
        add(
            6,
            USER_QUEUE_CHANNEL,
            "Do six.",
            "2026-10-12T12:00:00Z",
            false,
            2,
        );
        let set_aside = set_aside_work(&records);
        let ids: Vec<&str> = set_aside.iter().map(|(j, _)| j.as_str()).collect();
        assert_eq!(ids, ["20261001-000002-aaaa", "20261001-000003-aaaa"]);
        assert!(
            set_aside[0].1.starts_with("deemed impossible:"),
            "{}",
            set_aside[0].1
        );
        // The queue listing still holds them, and the one refused once.
        let queued = queued_work(&records);
        let queued_ids: Vec<&str> = queued.iter().map(|q| q.job.as_str()).collect();
        assert_eq!(
            queued_ids,
            [
                "20261001-000006-aaaa",
                "20261001-000002-aaaa",
                "20261001-000003-aaaa"
            ]
        );
        assert!(queued.iter().all(|q| !q.read));
    }

    const REREAD_JOB: &str = "20261016-120000-bbbb";
    const REREAD_REQUEST: &str =
        "Add a greeting.\n\nAcceptance:\n- the greeting prints\n\nFiles: src/a.rs";

    /// A stored reading of `REREAD_JOB`, numbered `n`, made under the settings `hash` names, with one
    /// deliverable at `path`.
    fn stored_reading(n: u32, hash: &str, path: &str) -> athena_data::records::Reading {
        use athena_data::records::{
            Criterion, CriterionKind, Deliverable, DeliverableAction, Forecast, Forecasts,
            Quantiles,
        };
        let forecast = Forecast {
            p_reading_accepted: 0.8,
            p_verification_passes: 0.7,
            p_user_intervenes: 0.1,
            cost_usd: Quantiles::new(0.2, 0.5, 1.5).unwrap(),
            wall_time_s: Quantiles::new(100.0, 300.0, 900.0).unwrap(),
        };
        athena_data::records::Reading {
            job: JobId::parse(REREAD_JOB).unwrap(),
            n,
            at: "2026-10-16T12:00:00Z".parse().unwrap(),
            invocation_seq: n,
            base_commit: "a".repeat(40),
            config_sha256: hash.repeat(64),
            defaults_sha256: "c".repeat(64),
            defaults_version: 1,
            title: "Add a greeting".into(),
            summary: "Add a greeting.".into(),
            class_of_work: "feature".into(),
            capability: Some("change".into()),
            decline_reason: None,
            producer_model: "producer".into(),
            verifier_model: "verifier".into(),
            defaults_applied: vec![],
            assumptions: vec![],
            question: None,
            acceptance_criteria: vec![Criterion {
                text: "the greeting prints".into(),
                kind: CriterionKind::Content,
            }],
            deliverables: vec![Deliverable {
                path: path.into(),
                action: DeliverableAction::Modify,
                p: 0.9,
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
        }
    }

    /// Records holding `REREAD_JOB` in state proposed with `readings`, and a correction for each `n` in
    /// `corrected`.
    fn proposed_with(readings: Vec<athena_data::records::Reading>, corrected: &[u32]) -> Records {
        let job = JobId::parse(REREAD_JOB).unwrap();
        let mut records = Records::default();
        records.jobs.insert(
            REREAD_JOB.to_string(),
            JobRecords {
                id: Some(job.clone()),
                request: Some(Request {
                    job: job.clone(),
                    text: REREAD_REQUEST.into(),
                    received_at: "2026-10-16T12:00:00Z".parse().unwrap(),
                    channel: USER_QUEUE_CHANNEL.into(),
                }),
                readings,
                corrections: corrected
                    .iter()
                    .map(|n| athena_data::records::Correction {
                        job: job.clone(),
                        n: *n,
                        at: "2026-10-16T12:30:00Z".parse().unwrap(),
                        kind: athena_data::records::CorrectionKind::Correction,
                        text: "use src/b.rs".into(),
                        intervention: RecordId::parse("20261016-123000-1abc").unwrap(),
                    })
                    .collect(),
                ..Default::default()
            },
        );
        records
    }

    #[test]
    fn a_proposed_request_with_a_passing_stored_reading_is_listed_read() {
        let records = proposed_with(vec![stored_reading(1, "b", "src/a.rs")], &[]);
        let queued = queued_work(&records);
        assert_eq!(queued.len(), 1);
        assert!(queued[0].read, "{queued:?}");
    }

    #[test]
    fn a_proposed_request_with_no_stored_reading_is_listed_unread() {
        // An invocation without a reading is what a reader failure leaves: state proposed, nothing stored.
        let mut records = proposed_with(vec![], &[]);
        records.jobs.get_mut(REREAD_JOB).unwrap().invocations.push(
            crate::status::planning_cost_tests::invocation(
                &JobId::parse(REREAD_JOB).unwrap(),
                1,
                athena_data::records::Role::Reader,
                0.1,
            ),
        );
        assert_eq!(records.jobs[REREAD_JOB].state(), JobState::Proposed);
        let queued = queued_work(&records);
        assert_eq!(queued.len(), 1);
        assert!(!queued[0].read, "{queued:?}");
    }

    #[test]
    fn a_reread_after_a_settings_change_with_a_changed_scope_is_left_for_a_person() {
        let records = proposed_with(
            vec![
                stored_reading(1, "b", "src/a.rs"),
                stored_reading(2, "d", "src/lib.rs"),
            ],
            &[],
        );
        assert!(queued_work(&records).is_empty());
    }

    #[test]
    fn a_persons_correction_under_changed_settings_is_not_held_back() {
        let records = proposed_with(
            vec![
                stored_reading(1, "b", "src/a.rs"),
                stored_reading(2, "d", "src/lib.rs"),
            ],
            &[1],
        );
        let queued = queued_work(&records);
        assert_eq!(queued.len(), 1);
        assert!(queued[0].read, "{queued:?}");
    }

    #[test]
    fn a_reread_after_a_settings_change_with_the_same_scope_is_listed_read() {
        let records = proposed_with(
            vec![
                stored_reading(1, "b", "src/a.rs"),
                stored_reading(2, "d", "src/a.rs"),
            ],
            &[],
        );
        let queued = queued_work(&records);
        assert_eq!(queued.len(), 1);
        assert!(queued[0].read, "{queued:?}");
    }

    #[test]
    fn a_new_reading_with_a_different_scope_under_the_same_settings_is_listed_read() {
        let records = proposed_with(
            vec![
                stored_reading(1, "b", "src/a.rs"),
                stored_reading(2, "b", "src/lib.rs"),
            ],
            &[],
        );
        let queued = queued_work(&records);
        assert_eq!(queued.len(), 1);
        assert!(queued[0].read, "{queued:?}");
    }

    #[test]
    fn a_stored_reading_that_fails_a_reading_check_is_left_for_a_person() {
        let mut reading = stored_reading(1, "b", "src/a.rs");
        // A behavior criterion with no command to run is refused by the evidence check.
        reading.acceptance_criteria = vec![athena_data::records::Criterion {
            text: "the producer's report lists the caller-check Grep".into(),
            kind: athena_data::records::CriterionKind::Behavior,
        }];
        let request = REREAD_REQUEST;
        assert!(
            matches!(
                crate::reading::check_reading_text(&reading, request),
                crate::reading::ReadingCheck::Refuse(_)
            ),
            "the seeded reading must fail a check for this test to show anything"
        );
        let records = proposed_with(vec![reading], &[]);
        assert!(queued_work(&records).is_empty());
    }

    #[test]
    fn the_counter_fires_on_the_fifth_task_and_not_the_fourth() {
        let dir = tempfile::tempdir().unwrap();
        let state = StateDir::new(dir.path().join("repo"));
        for n in 1..=4 {
            assert!(!tick(&state, 5).unwrap(), "task {n}");
            assert_eq!(finished_since_run(&state), n);
        }
        assert!(tick(&state, 5).unwrap(), "the fifth");
        assert_eq!(finished_since_run(&state), 0, "and the count starts again");
        assert!(!tick(&state, 5).unwrap());
    }

    /// A scratch repository with one commit holding `files`; returns it with its directory.
    fn scratch_repo(files: &[(&str, String)]) -> (tempfile::TempDir, Git) {
        let dir = tempfile::tempdir().unwrap();
        let git = Git::isolated(dir.path());
        git.run(["init", "-q", "-b", "main"]).unwrap();
        std::fs::write(dir.path().join("README.md"), "readme\n").unwrap();
        for (path, text) in files {
            let full = dir.path().join(path);
            std::fs::create_dir_all(full.parent().unwrap()).unwrap();
            std::fs::write(full, text).unwrap();
        }
        git.run(["add", "-A"]).unwrap();
        git.run(["commit", "-q", "-m", "c0"]).unwrap();
        (dir, git)
    }

    fn files_under(dir: &Path) -> Vec<PathBuf> {
        let mut found = Vec::new();
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                found.extend(files_under(&path));
            } else {
                found.push(path);
            }
        }
        found
    }

    #[test]
    fn the_decisions_source_holds_decision_records_when_committed_and_is_an_empty_directory_when_not()
     {
        // The source is only a copy of what is committed under its paths: an empty source means no decision
        // record is committed at the head. Decision D84 is design text in docs/decisions.md, not a record.
        let state = athena_data::records::DecisionState {
            id: RecordId::parse("20261013-193000-zzzz").unwrap(),
            at: "2026-10-13T19:30:00Z".parse().unwrap(),
            decision: "D84".into(),
            state: athena_data::records::DecisionStateKind::UnderReview,
            signal: Some("x".into()),
            firing_records: vec![],
            decision_job: None,
        };
        let record = athena_data::records::AnyRecord::DecisionState(state);
        let path = record.canonical_path();
        let (dir, git) = scratch_repo(&[(path.as_str(), record.to_json())]);
        let work = tempfile::tempdir().unwrap();
        let with = work.path().join("with");
        GitView { git: &git }.workspace(&with).unwrap();
        assert!(with.join(&path).is_file(), "{path} is in the workspace");
        assert!(with.join("records/default-expectations").is_dir());

        let (_empty_dir, empty_git) = scratch_repo(&[]);
        let without = work.path().join("without");
        GitView { git: &empty_git }.workspace(&without).unwrap();
        for source_path in SOURCES[4].paths {
            let source_dir = without.join(source_path);
            assert!(source_dir.is_dir(), "{source_path} exists");
            assert!(
                files_under(&source_dir).is_empty(),
                "{source_path} is empty"
            );
        }
        drop(dir);
    }

    #[test]
    fn a_background_run_does_not_block_the_caller() {
        let (release, wait) = std::sync::mpsc::channel::<()>();
        let (done, finished) = std::sync::mpsc::channel::<()>();
        spawn_background(move || {
            wait.recv().unwrap();
            done.send(()).unwrap();
        });
        // We are here while the run is still waiting: spawning did not block.
        assert!(finished.try_recv().is_err());
        release.send(()).unwrap();
        finished.recv().unwrap();
        wait_for_background();
    }

    // -----------------------------------------------------------------------------------------------------
    // Holds with an exit, stale improvement requests, and where a request came from

    const DEP: &str = "20261031-100000-aaaa";
    const DEP_RETRY: &str = "20261101-100000-bbbb";
    const WAITING: &str = "20261102-100000-cccc";
    const BEHIND: &str = "20261102-110000-dddd";

    fn day(n: i64) -> Timestamp {
        let start: Timestamp = "2026-11-01T00:00:00Z".parse().unwrap();
        start + jiff::SignedDuration::from_hours(24 * n)
    }

    /// Adds a request job `id` on `channel`, received at day `received`, that ended as `ended` (state, reason, day)
    /// or is still open.
    fn request_job(
        records: &mut Records,
        id: &str,
        channel: &str,
        text: &str,
        received: i64,
        ended: Option<(OutcomeState, &str, i64)>,
    ) {
        let job = JobId::parse(id).unwrap();
        records.jobs.insert(
            id.to_string(),
            crate::store::JobRecords {
                id: Some(job.clone()),
                request: Some(Request {
                    job: job.clone(),
                    text: text.into(),
                    received_at: day(received),
                    channel: channel.into(),
                }),
                outcome: ended.map(|(state, reason, at)| athena_data::records::Outcome {
                    job: job.clone(),
                    state,
                    reason: reason.into(),
                    at: day(at),
                    totals: None,
                    branch: None,
                    base_commit: None,
                    candidate_commit: None,
                    after_blocked: false,
                    through_commit: None,
                }),
                ..Default::default()
            },
        );
    }

    /// A step rejected on day 0 and a request that depends on it, received on day 1.
    fn rejected_step_and_dependent() -> Records {
        let mut records = Records::default();
        request_job(
            &mut records,
            DEP,
            USER_QUEUE_CHANNEL,
            "Build step A9",
            0,
            Some((OutcomeState::Rejected, "rejected", 0)),
        );
        request_job(
            &mut records,
            WAITING,
            USER_QUEUE_CHANNEL,
            &format!("Build step A10\nDepends on {DEP}"),
            1,
            None,
        );
        records
    }

    fn closes(actions: &[StaleAction]) -> Vec<&str> {
        actions
            .iter()
            .filter_map(|a| match a {
                StaleAction::CloseDependent { id, .. } => Some(id.as_str()),
                StaleAction::RetryDependency { .. } => None,
            })
            .collect()
    }

    #[test]
    fn stale_holds_retry_a_rejected_dependency_at_once() {
        let records = rejected_step_and_dependent();
        // The day after the rejection: no waiting period for the retry.
        assert_eq!(
            stale_holds(&records, day(1)),
            [StaleAction::RetryDependency {
                dependency: DEP.into(),
                failed: DEP.into(),
                dependent: WAITING.into(),
            }]
        );
        // A retry that is open is what the request waits on: nothing more is queued.
        let mut with_retry = records.clone();
        request_job(
            &mut with_retry,
            DEP_RETRY,
            USER_QUEUE_CHANNEL,
            &format!("try again on {DEP}"),
            1,
            None,
        );
        assert_eq!(stale_holds(&with_retry, day(30)), []);
    }

    #[test]
    fn stale_holds_do_not_requeue_a_retry_a_person_closed() {
        let mut records = rejected_step_and_dependent();
        request_job(
            &mut records,
            DEP_RETRY,
            USER_QUEUE_CHANNEL,
            &format!("try again on {DEP}"),
            1,
            Some((OutcomeState::Dropped, "closed: not now", 2)),
        );
        for at in [2, 3, 10, 15] {
            let actions = stale_holds(&records, day(at));
            assert!(
                !actions
                    .iter()
                    .any(|a| matches!(a, StaleAction::RetryDependency { .. })),
                "day {at}: no retry again once one was closed without running: {actions:?}"
            );
        }
        // The wait is counted from the close, so it has not lasted the limit on day 15.
        assert_eq!(stale_holds(&records, day(15)), []);
        let actions = stale_holds(&records, day(17));
        assert_eq!(closes(&actions), [WAITING]);
        let StaleAction::CloseDependent { reason, .. } = &actions[0] else {
            unreachable!()
        };
        assert!(reason.starts_with("deemed impossible:"), "{reason}");
        assert!(
            reason.contains(DEP) && reason.contains("was closed on"),
            "{reason}"
        );
    }

    #[test]
    fn stale_holds_close_dependents_after_the_limit_when_no_retry_is_possible() {
        let mut records = rejected_step_and_dependent();
        // Four failed attempts in the chain: the most the drain makes.
        let chain = [
            ("20261101-100000-b001", DEP),
            ("20261101-110000-b002", "20261101-100000-b001"),
            ("20261101-120000-b003", "20261101-110000-b002"),
        ];
        for (n, (id, of)) in chain.iter().enumerate() {
            request_job(
                &mut records,
                id,
                USER_QUEUE_CHANNEL,
                &format!("try again on {of}"),
                1,
                Some((OutcomeState::Rejected, "rejected", 2 + n as i64)),
            );
        }
        request_job(
            &mut records,
            BEHIND,
            USER_QUEUE_CHANNEL,
            &format!("Build step A11\nDepends on {WAITING}"),
            1,
            None,
        );
        assert_eq!(stale_holds(&records, day(6)), []);
        let actions = stale_holds(&records, day(30));
        assert_eq!(closes(&actions), [WAITING, BEHIND]);
        for action in &actions {
            let StaleAction::CloseDependent { reason, .. } = action else {
                panic!("{action:?}")
            };
            assert!(reason.starts_with("deemed impossible:"), "{reason}");
        }
        let StaleAction::CloseDependent { reason, .. } = &actions[0] else {
            unreachable!()
        };
        assert!(
            reason.contains(DEP) && reason.contains("4 attempts"),
            "{reason}"
        );
    }

    #[test]
    fn stale_holds_close_what_waits_on_a_job_the_ladder_deemed_impossible() {
        let mut records = rejected_step_and_dependent();
        request_job(
            &mut records,
            DEP,
            USER_QUEUE_CHANNEL,
            "Build step A9",
            0,
            Some((
                OutcomeState::Dropped,
                "closed: deemed impossible: its last 3 reads were refused",
                0,
            )),
        );
        assert_eq!(stale_holds(&records, day(5)), []);
        assert_eq!(closes(&stale_holds(&records, day(20))), [WAITING]);
    }

    #[test]
    fn stale_holds_take_no_action_on_a_dependency_that_is_not_unmet() {
        let mut records = rejected_step_and_dependent();
        // Landed: met. Abandoned (for example a verified job the host never took): the plan counts it as done.
        for state in [OutcomeState::Landed, OutcomeState::Abandoned] {
            request_job(
                &mut records,
                DEP,
                USER_QUEUE_CHANNEL,
                "Build step A9",
                0,
                Some((state, "ended", 0)),
            );
            assert_eq!(stale_holds(&records, day(90)), [], "{state:?}");
        }
        // A request on hold, or on another channel, is left alone.
        let mut records = rejected_step_and_dependent();
        records
            .jobs
            .get_mut(WAITING)
            .unwrap()
            .request
            .as_mut()
            .unwrap()
            .channel = "web".into();
        assert_eq!(stale_holds(&records, day(90)), []);
    }

    fn improvement_of_items(ids: &[&str], cause: &[(&str, usize)]) -> crate::plan::Improvement {
        crate::plan::Improvement {
            items: ids.iter().map(|s| s.to_string()).collect(),
            cause_jobs: cause.iter().map(|(k, v)| (k.to_string(), *v)).collect(),
            ..Default::default()
        }
    }

    #[test]
    fn stale_improvements_are_old_requirement_and_one_off_cause_requests_only() {
        let spec = format!("Give R-1 a mechanism\n\n{}R-1\n", crate::hestia::SPEC_LINE);
        let mut records = Records::default();
        request_job(
            &mut records,
            "20261001-100000-s001",
            USER_QUEUE_CHANNEL,
            &spec,
            0,
            None,
        );
        request_job(
            &mut records,
            "20261001-100000-s002",
            USER_QUEUE_CHANNEL,
            &spec,
            20,
            None,
        );
        request_job(
            &mut records,
            "20261001-100000-c001",
            USER_QUEUE_CHANNEL,
            "Fix a cause",
            0,
            None,
        );
        request_job(
            &mut records,
            "20261001-100000-c002",
            USER_QUEUE_CHANNEL,
            "Fix a repeated cause",
            0,
            None,
        );
        request_job(
            &mut records,
            "20261001-100000-t001",
            USER_QUEUE_CHANNEL,
            "Design the speed-up",
            0,
            None,
        );
        request_job(
            &mut records,
            "20261001-100000-w001",
            REQUEST_CHANNEL,
            "Steward finding",
            0,
            None,
        );
        let items = [
            "20261001-100000-s001",
            "20261001-100000-s002",
            "20261001-100000-c001",
            "20261001-100000-c002",
            "20261001-100000-t001",
            "20261001-100000-w001",
        ];
        let improvement = improvement_of_items(
            &items,
            &[
                ("20261001-100000-c001", 2),
                ("20261001-100000-c002", crate::plan::REPEAT_URGENT_JOBS),
            ],
        );
        let stale = stale_improvements(&records, &improvement, day(25));
        assert_eq!(
            stale.iter().map(String::as_str).collect::<Vec<_>>(),
            ["20261001-100000-c001", "20261001-100000-s001"],
            "old requirement item and old one-off cause; not a recent one, a recurring cause, a design request or the steward's"
        );
    }

    #[test]
    fn frontier_origin_follows_record_links_not_the_channel() {
        use athena_data::records::{IntrospectionStatus, IntrospectionTrigger, PreventionKind};
        let person = "20261101-090000-pppp";
        let mut records = Records::default();
        request_job(
            &mut records,
            person,
            USER_QUEUE_CHANNEL,
            "Make the plan show the frontier",
            0,
            None,
        );
        request_job(
            &mut records,
            "20261101-090100-rrrr",
            USER_QUEUE_CHANNEL,
            &format!("Give R-7 a mechanism\n\n{}R-7\n", crate::hestia::SPEC_LINE),
            1,
            None,
        );
        let introspection_id = RecordId::parse("20261102-090000-1abc").unwrap();
        records
            .introspections
            .push(athena_data::records::IntrospectionRecord {
                id: introspection_id.clone(),
                at: day(2),
                trigger: IntrospectionTrigger::Rejection,
                job: Some(JobId::parse(person).unwrap()),
                intervention: None,
                class_of_work: "code".into(),
                category: "rejected".into(),
                what_happened: None,
                failure_class: None,
                new_class: false,
                earlier_cases: Vec::new(),
                decisions_matched: Vec::new(),
                cause: Some("a cause".into()),
                prevention_kind: Some(PreventionKind::CodeCheck),
                prevention: None,
                proposed_request: None,
                evidence: None,
                status: IntrospectionStatus::Recorded,
                failure: None,
                flags: Vec::new(),
                other_causes: Vec::new(),
                open_hypotheses: Vec::new(),
                contradictions: Vec::new(),
                dropped_ids: Vec::new(),
                planning_stopped: false,
                from_jev: false,
                jev: None,
            });
        request_job(
            &mut records,
            "20261102-100000-cccc",
            USER_QUEUE_CHANNEL,
            &format!("Fix the cause\n\nSee introspection {introspection_id}."),
            2,
            None,
        );
        request_job(
            &mut records,
            "20261103-100000-tttt",
            USER_QUEUE_CHANNEL,
            &format!("try again on {person}"),
            3,
            None,
        );
        request_job(
            &mut records,
            "20261103-110000-ssss",
            REQUEST_CHANNEL,
            &format!("Look again at job {person}"),
            3,
            None,
        );
        use crate::plan::OriginKind::*;
        let of = |id: &str| request_origin(&records, id);
        let p = of(person);
        assert_eq!(
            (p.kind, p.label.as_str(), p.request.as_deref()),
            (Person, "person (cli)", Some(person))
        );
        let r = of("20261101-090100-rrrr");
        assert_eq!(
            (r.kind, r.label.as_str(), r.request),
            (Requirement, "requirement R-7", None)
        );
        let c = of("20261102-100000-cccc");
        assert_eq!(c.kind, RootCause);
        assert_eq!(c.label, format!("root cause of job {person}"));
        assert_eq!(c.request.as_deref(), Some(person));
        let t = of("20261103-100000-tttt");
        assert_eq!(t.kind, Person);
        assert!(
            t.label.ends_with(&format!("retry of {person}")),
            "{}",
            t.label
        );
        assert_eq!(t.request.as_deref(), Some(person));
        let s = of("20261103-110000-ssss");
        assert_eq!(s.kind, Athena);
        assert_eq!(s.request.as_deref(), Some(person));
        // Facts: the same origins, and the owed-read age only for a request owing one.
        let ids: Vec<String> = records.jobs.keys().cloned().collect();
        let facts = frontier_facts(&records, &ids, day(5));
        assert_eq!(facts.origins.len(), ids.len());
        assert!(facts.owed_since.is_empty());
    }
}
