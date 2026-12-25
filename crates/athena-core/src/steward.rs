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
use athena_git::snapshot::{Snapshot, SnapshotRepo, visible_history};
use athena_git::{Git, HistoryCommit};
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
// The weekly design review: when it starts

/// Days between two weekly reviews.
pub const REVIEW_DAYS: i64 = 7;

/// The fewest commits to one area in the window for the area trigger.
pub const AREA_PATCHES: usize = 8;

/// How many times its usual share of the commits an area must reach in the window for the area trigger.
pub const AREA_RISE: usize = 2;

/// The fewest commits before the window for the area trigger: a share of a short log says nothing.
pub const AREA_BASELINE_COMMITS: usize = 40;

/// The most requests one review queues.
pub const MAX_REVIEW_REQUESTS: usize = 3;

/// How many first-parent commits are read to find [`GIT_LOG_COMMITS`] visible ones.
pub const GIT_LOG_SCAN: usize = 400;

const REVIEW_SECONDS: i64 = REVIEW_DAYS * 86_400;

/// The key prefix of a request the weekly review queues.
pub const REVIEW_KEY: &str = "review:";

/// The key prefix of the report on an earlier review request: recorded, never queued.
pub const OUTCOME_KEY: &str = "review-outcome:";

fn last_review_path(state: &StateDir) -> PathBuf {
    state.root().join("steward-last-review")
}

/// When the last weekly review started. None before the first look, or when the file cannot be read.
pub fn last_review(state: &StateDir) -> Option<Timestamp> {
    std::fs::read_to_string(last_review_path(state))
        .ok()
        .and_then(|text| text.trim().parse().ok())
}

/// Records that a weekly review started at `at`.
pub fn set_last_review(state: &StateDir, at: Timestamp) -> Result<()> {
    std::fs::create_dir_all(state.root()).context("creating the state directory")?;
    std::fs::write(last_review_path(state), format!("{at}\n"))
        .context("writing the steward's last-review time")
}

/// The areas of the code a changed path belongs to: the production Rust file itself (under `crates/*/src/`
/// or `xtask/src/`, not a test file) and, when it lies below a subdirectory of `src/`, that module directory
/// (ending with `/`). Any other path names no area.
pub fn areas_of(path: &str) -> Vec<String> {
    if !path.ends_with(".rs") {
        return Vec::new();
    }
    let parts: Vec<&str> = path.split('/').collect();
    let below = match parts.as_slice() {
        ["crates", _, "src", rest @ ..] if !rest.is_empty() => 3,
        ["xtask", "src", rest @ ..] if !rest.is_empty() => 2,
        _ => return Vec::new(),
    };
    let file = parts[parts.len() - 1];
    if file == "tests.rs" || file.ends_with("_tests.rs") {
        return Vec::new();
    }
    let mut areas = vec![path.to_string()];
    if parts.len() > below + 1 {
        areas.push(format!("{}/", parts[..=below].join("/")));
    }
    areas
}

/// When a commit was made on main, None when its time does not parse.
fn commit_time(commit: &HistoryCommit) -> Option<Timestamp> {
    commit.committed_at.trim().parse().ok()
}

/// How often one area was patched in the window, against how often before it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AreaRise {
    pub area: String,
    /// Commits in the window that touch the area.
    pub in_window: usize,
    /// Commits in the window.
    pub window_commits: usize,
    /// Commits before the window that touch the area.
    pub earlier: usize,
    /// Commits before the window.
    pub earlier_commits: usize,
}

impl AreaRise {
    /// Whether the area is patched again and again: at least [`AREA_PATCHES`] commits in the window, a log
    /// before the window of at least [`AREA_BASELINE_COMMITS`] commits, and a share of the window's commits at
    /// least [`AREA_RISE`] times its share of the earlier ones. In whole numbers:
    /// `in_window / window_commits >= AREA_RISE * earlier / earlier_commits`.
    pub fn fires(&self) -> bool {
        self.in_window >= AREA_PATCHES
            && self.earlier_commits >= AREA_BASELINE_COMMITS
            && self.in_window * self.earlier_commits
                >= AREA_RISE * self.earlier * self.window_commits
    }
}

/// Why a review starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReviewWhy {
    /// [`REVIEW_DAYS`] have passed since the last review.
    Week,
    /// One area is patched again and again; the area's name.
    Area(String),
}

/// A review that is due.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewDue {
    pub why: ReviewWhy,
    /// The window starts here: the last review, or seven days back when that is longer ago.
    pub since: Timestamp,
    /// The areas patched at least three times in the window, those that fire first, then by count.
    pub rises: Vec<AreaRise>,
}

/// The areas touched in the commits made after `since` (and no later than `now`), each with its share of the
/// earlier commits. A commit whose time does not parse is not counted.
fn area_rises(history: &[HistoryCommit], since: Timestamp, now: Timestamp) -> Vec<AreaRise> {
    let mut window: BTreeMap<String, usize> = BTreeMap::new();
    let mut earlier: BTreeMap<String, usize> = BTreeMap::new();
    let (mut window_commits, mut earlier_commits) = (0, 0);
    for commit in history {
        let Some(at) = commit_time(commit) else {
            continue;
        };
        if at > now {
            continue;
        }
        let areas: BTreeSet<String> = commit.paths.iter().flat_map(|p| areas_of(p)).collect();
        let (counts, total) = if at > since {
            (&mut window, &mut window_commits)
        } else {
            (&mut earlier, &mut earlier_commits)
        };
        *total += 1;
        for area in areas {
            *counts.entry(area).or_default() += 1;
        }
    }
    let mut rises: Vec<AreaRise> = window
        .into_iter()
        .filter(|(_, n)| *n >= 3)
        .map(|(area, in_window)| AreaRise {
            earlier: earlier.get(&area).copied().unwrap_or(0),
            area,
            in_window,
            window_commits,
            earlier_commits,
        })
        .collect();
    rises.sort_by(|a, b| {
        b.fires()
            .cmp(&a.fires())
            .then(b.in_window.cmp(&a.in_window))
            .then(a.area.cmp(&b.area))
    });
    rises.truncate(12);
    rises
}

/// Whether a weekly review is due, from the time of the last one, the commits on main (None when they could
/// not be read: only the weekly trigger can fire then) and the time now. Pure; [`claim_review`] reads and
/// writes the last-review time. No last review, or one in the future, is never due.
pub fn review_due(
    last: Option<Timestamp>,
    history: Option<&[HistoryCommit]>,
    now: Timestamp,
) -> Option<ReviewDue> {
    let last = last?;
    let age = now.as_second() - last.as_second();
    if age < 0 {
        return None;
    }
    let since = Timestamp::from_second(last.as_second().max(now.as_second() - REVIEW_SECONDS))
        .unwrap_or(last);
    let rises = history
        .map(|h| area_rises(h, since, now))
        .unwrap_or_default();
    let why = if age >= REVIEW_SECONDS {
        ReviewWhy::Week
    } else {
        ReviewWhy::Area(rises.iter().find(|r| r.fires())?.area.clone())
    };
    Some(ReviewDue { why, since, rises })
}

/// Decides whether a weekly review starts now, and claims it: when it is due, the last-review time is
/// written before the model runs, so two finished jobs close together cannot start two reviews. The first
/// look, with no time recorded, only records `now` and starts nothing. A call before the next review is due
/// writes nothing.
pub fn claim_review(
    state: &StateDir,
    history: Option<&[HistoryCommit]>,
    now: Timestamp,
) -> Result<Option<ReviewDue>> {
    let _lock = state.lock_repository()?;
    let Some(last) = last_review(state) else {
        set_last_review(state, now)?;
        return Ok(None);
    };
    let due = review_due(Some(last), history, now);
    if due.is_some() {
        set_last_review(state, now)?;
    }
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
        let counted = match tick(&self.state, role.cadence_tasks) {
            Ok(due) => due,
            Err(error) => {
                ui.line(&format!("steward    not started: {error:#}"));
                return;
            }
        };
        // The weekly design review is claimed here, before the run is spawned, so the time is recorded
        // once whichever job finishes next.
        let history = GitView { git: &self.git }.history();
        let review = match claim_review(&self.state, history.as_deref(), crate::now()) {
            Ok(review) => review,
            Err(error) => {
                ui.line(&format!("steward    not started: {error:#}"));
                None
            }
        };
        match (counted, review) {
            (false, None) => {}
            (counted, review) => {
                let mut why: Vec<String> = Vec::new();
                if counted {
                    why.push(format!("{} finished tasks", role.cadence_tasks));
                }
                match &review {
                    Some(ReviewDue {
                        why: ReviewWhy::Week,
                        ..
                    }) => why.push("weekly review".into()),
                    Some(ReviewDue {
                        why: ReviewWhy::Area(area),
                        ..
                    }) => why.push(format!("area {area} rising")),
                    None => {}
                }
                ui.line(&format!(
                    "steward    started in the background ({})",
                    why.join(", ")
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
                    let outcome = run_pass(
                        &athena,
                        &view,
                        &RequestQueue,
                        &role,
                        crate::now(),
                        Some(review),
                    );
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
    /// The last [`GIT_LOG_COMMITS`] commits on main, newest first, with the paths a commit changed that agents
    /// may see: what `GIT-LOG.txt` lists. None when they cannot be read; the weekly review is then the only
    /// one that can start.
    fn history(&self) -> Option<Vec<HistoryCommit>> {
        None
    }
}

/// The commits `GIT-LOG.txt` lists: first-parent commits of `head` with their visible paths only (the filter
/// `HISTORY.txt` uses), so the steward sees no more than the planner.
fn git_log_commits(git: &Git, head: &str) -> athena_git::Result<Vec<HistoryCommit>> {
    visible_history(git, head, head, GIT_LOG_SCAN, GIT_LOG_COMMITS as usize)
}

/// The text of `GIT-LOG.txt`: one block per commit, `<short hash> <commit time> <subject>` then one indented
/// line per changed path.
fn git_log_text(commits: &[HistoryCommit]) -> String {
    let mut out = format!(
        "# Last {GIT_LOG_COMMITS} commits on main (newest first): short hash, commit time, subject, changed paths.\n\
         # Paths hidden from agents are left out; a commit that changed only such paths is not listed.\n\n"
    );
    for commit in commits {
        out.push_str(&format!(
            "{} {} {}\n",
            commit.hash, commit.committed_at, commit.subject
        ));
        if commit.paths.is_empty() {
            out.push_str("    (no paths)\n");
        }
        for path in &commit.paths {
            out.push_str(&format!("    {path}\n"));
        }
    }
    if commits.is_empty() {
        out.push_str("(no commits)\n");
    }
    out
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
    /// producer sees: no private paths, no `records/`), a copy of `records/`, and `GIT-LOG.txt`, the last
    /// commits on main with their times, subjects and changed paths. The full object history is not given:
    /// private paths stay hidden, in the log too.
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
        match git_log_commits(self.git, &head) {
            Ok(commits) => std::fs::write(dir.join(GIT_LOG_FILE), git_log_text(&commits))?,
            Err(_) => unreadable.push("git-log"),
        }
        unreadable.dedup();
        Ok(unreadable)
    }

    fn history(&self) -> Option<Vec<HistoryCommit>> {
        git_log_commits(self.git, &self.head().ok()?).ok()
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
/// the same work ([`crate::reading::same_scope`]: capability, class of work and acceptance criteria; the
/// guessed deliverable list is ignored), and no correction answers the earlier reading. A person's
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
/// - a re-read after a settings change that changed the scope (its capability, class of work or acceptance
///   criteria differ from the reading before it; a different file list alone is no change) is left out until
///   a person runs `athena go` (a reading made by `athena correct` is not held back).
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
/// The most jobs Athena writes on the `Evidence:` line of a review request.
const MAX_EVIDENCE_LINE: usize = 5;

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
    validate_items_for(items, role, records, false)
}

/// What a key says about an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum KeyClass {
    Routine,
    /// A request of the weekly review.
    Review,
    /// The report on an earlier review request.
    Outcome,
}

fn key_class(key: &str) -> KeyClass {
    if key.starts_with(OUTCOME_KEY) {
        KeyClass::Outcome
    } else if key.starts_with(REVIEW_KEY) {
        KeyClass::Review
    } else {
        KeyClass::Routine
    }
}

/// [`validate_items`] for a run that may be a weekly review (`review`). Only in a review run may a key start
/// with `review:` or `review-outcome:`. A review request is kind repeated-failure at a rung the role may
/// change, with no brief (nobody is asked), and cites at least two jobs; at most [`MAX_REVIEW_REQUESTS`] of
/// them are accepted, counted after the ones whose key is already recorded or repeated in the report, which
/// take no slot and are rejected.
pub fn validate_items_for(
    items: Vec<StewardItemOutput>,
    role: &RoleDefinition,
    records: &Records,
    review: bool,
) -> Validated {
    let known: BTreeSet<&str> = records.work_items.iter().map(|w| w.key.as_str()).collect();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut slots = 0;
    let mut out = Validated::default();
    for (n, item) in items.into_iter().enumerate() {
        if n >= MAX_ITEMS {
            out.rejected.push(format!(
                "item {}: a run queues at most {MAX_ITEMS} items",
                n + 1
            ));
            continue;
        }
        match validate_item(item, role, records, review) {
            Ok(change) if review && key_class(&change.key) == KeyClass::Review => {
                if known.contains(change.key.as_str()) || !seen.insert(change.key.clone()) {
                    out.rejected.push(format!(
                        "item {}: {}: already recorded, so it is not queued again",
                        n + 1,
                        change.key
                    ));
                } else if slots >= MAX_REVIEW_REQUESTS {
                    out.rejected.push(format!(
                        "item {}: {}: a weekly review queues at most {MAX_REVIEW_REQUESTS} requests",
                        n + 1,
                        change.key
                    ));
                } else {
                    slots += 1;
                    out.changes.push(change);
                }
            }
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
    review: bool,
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
    let class = key_class(&key);
    if class != KeyClass::Routine {
        if !review {
            return Err(format!(
                "{key}: a key starting `{REVIEW_KEY}` or `{OUTCOME_KEY}` is for the weekly review, and this \
                 run is not one"
            ));
        }
        if item.brief.is_some() {
            return Err(format!(
                "{key}: a review item asks no owner, so it has no brief"
            ));
        }
        let (wanted, name) = match class {
            KeyClass::Outcome => (StewardKindOutput::Proposal, "proposal"),
            _ => (StewardKindOutput::RepeatedFailure, "repeated-failure"),
        };
        if item.kind != wanted {
            return Err(format!("{key}: this review item is kind {name}"));
        }
    }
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
    if class == KeyClass::Outcome && role.may_change(rung) {
        return Err(format!(
            "{key}: a report on an earlier review request is recorded above your limit and queues \
             nothing, so give it a rung above `{}`",
            role.highest_rung.as_str()
        ));
    }
    let mut request = plain_boundary_text(item.request.unwrap_or_default().trim())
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
    match class {
        KeyClass::Routine => {}
        KeyClass::Outcome => {}
        KeyClass::Review => {
            if !role.may_change(rung) {
                return Err(format!(
                    "{key}: a review request is at a rung you may change (at or below `{}`), so that it \
                     is queued and built like any other",
                    role.highest_rung.as_str()
                ));
            }
            // A request that follows up or depends on a job is refused by the reading, so it is refused
            // here, with the reason. Citing a job as evidence is not a dependency.
            if !crate::reading::followed_up_ids(&request).is_empty()
                || !crate::reading::dependency_ids_in(&request).is_empty()
            {
                return Err(format!(
                    "{key}: a review request does not follow up on or depend on a job; cite the jobs on \
                     its `Evidence:` line instead"
                ));
            }
            // Athena writes the evidence into the request, before the length check, so the finished text is
            // what is checked.
            let mut jobs: Vec<&str> = Vec::new();
            for reference in evidence.iter().filter(|r| r.kind == RefKind::Job) {
                if !jobs.contains(&reference.value.as_str()) {
                    jobs.push(reference.value.as_str());
                }
            }
            jobs.truncate(MAX_EVIDENCE_LINE);
            request = format!(
                "{}\n\nEvidence: {}",
                request.trim_end(),
                jobs.iter()
                    .map(|j| format!("job {j}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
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

/// What the weekly design review adds to the brief.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewBrief {
    pub why: ReviewWhy,
    /// The window starts here.
    pub since: Timestamp,
    /// The day of this review, `YYYY-MM-DD`: the last part of a request's key.
    pub date: String,
    /// The areas patched at least three times in the window.
    pub rises: Vec<AreaRise>,
    /// Each earlier review request: key, title and the day it was queued.
    pub earlier_requests: Vec<(String, String, String)>,
    /// Each earlier report on a review request: key and title.
    pub earlier_outcomes: Vec<(String, String)>,
    /// The repeated causes Athena already files requests for ([`cause_lines`]).
    pub causes: Vec<String>,
}

/// One line for each repeated cause of the error review, the newest 30: the cause, how many jobs it was seen
/// in, and the request that addresses it. A cause text that cannot be reworded is withheld.
pub fn cause_lines(causes: &[crate::hestia::RepeatedCause]) -> Vec<String> {
    let start = causes.len().saturating_sub(30);
    causes[start..]
        .iter()
        .map(|c| {
            let text = plain_boundary_text(c.cause.trim())
                .unwrap_or_else(|_| "cause text withheld".to_string());
            let request = match &c.request {
                Some(r) => format!("request {} ({})", r.job, r.state),
                None => "no request yet; Athena files one".to_string(),
            };
            format!("{text} ({} jobs; {request})", c.jobs.len())
        })
        .collect()
}

/// The weekly review's section of the brief.
fn review_section(review: &ReviewBrief) -> String {
    let mut text = String::from("\n## Weekly review\n\n");
    let trigger = match &review.why {
        ReviewWhy::Week => format!("{REVIEW_DAYS} days have passed since the last review"),
        ReviewWhy::Area(area) => format!("`{area}` is patched again and again"),
    };
    text.push_str(&format!(
        "This run is also Athena's weekly design review. It started because {trigger}. The window is the \
         commits made after {}. Review Athena's week: read the changes to main, the job outcomes, the \
         interventions and the restarts, and the design notes. Name the areas that keep getting patched, one \
         failure at a time, and the design fact underneath each; then queue at most {MAX_REVIEW_REQUESTS} \
         design-level requests for Athena to build.\n\n",
        review.since
    ));
    text.push_str(
        "Read, in this workspace:\n\
         - `GIT-LOG.txt`: the last 200 commits on main, newest first, each with its commit time and the files \
         it changed. A landed job is one commit, so count patches by the files, not by a commit tag.\n\
         - `records/jobs`: each job's request, outcome and failed checks.\n\
         - `records/interventions` and `records/restarts`: the times a person stepped in by hand, and the \
         restarts.\n\
         - `docs/design`: the design notes. A note that names the deeper fix for an area and was never built \
         is the best evidence.\n\n",
    );
    if review.rises.is_empty() {
        text.push_str("Counted by Athena: no area was patched three times in the window.\n\n");
    } else {
        text.push_str(
            "Counted by Athena (commits in the window / earlier commits touching the area):\n",
        );
        for r in &review.rises {
            text.push_str(&format!(
                "- `{}`: {} of {} in the window, {} of {} before it\n",
                r.area, r.in_window, r.window_commits, r.earlier, r.earlier_commits
            ));
        }
        text.push('\n');
    }
    text.push_str(&format!(
        "Each request is an item with key `{REVIEW_KEY}<area>:{date}` (a short area slug), kind \
         `repeated-failure`, the `implementation` rung, a null `brief`, and a `request` that says the design \
         change to build, names the files to change as `Files:`, and gives bullets for acceptance. Cite at \
         least two jobs as evidence; Athena adds them to the request as an `Evidence:` line. Do not write \
         'follow up' or 'depends on' a job in a request. The owner is not asked: the requests are queued and \
         built like any other. Athena accepts at most {MAX_REVIEW_REQUESTS} and rejects the rest, so choose the \
         best.\n\n",
        date = review.date
    ));
    text.push_str("### Did the patching fall?\n\n");
    if review.earlier_requests.is_empty() {
        text.push_str("No earlier review request exists yet.\n\n");
    } else {
        text.push_str(
            "For each area an earlier review request named, count the patches to that area since that \
             request (the changed files in `GIT-LOG.txt` and the jobs in `records/jobs`) against the same \
             length of time before it, and report whether the count fell. Report it as an item with key \
             `review-outcome:<area>:<request-date>:<review-date>` (the request's day and this review's day), \
             kind `proposal`, the `design-decisions` rung, a null `brief` and a null `request`; its evidence \
             cites at least two jobs or paths and its title says the two counts. Where the request's job has \
             not landed, say 'not built yet' and give no fall. Earlier review requests:\n",
        );
        for (key, title, date) in &review.earlier_requests {
            text.push_str(&format!("- {key} ({date}): {title}\n"));
        }
        text.push('\n');
    }
    if !review.earlier_outcomes.is_empty() {
        text.push_str("Already reported (a key reported again is dropped):\n");
        for (key, title) in review.earlier_outcomes.iter().rev().take(60) {
            text.push_str(&format!("- {key}: {title}\n"));
        }
        text.push('\n');
    }
    text.push_str("### Causes Athena already files requests for\n\n");
    if review.causes.is_empty() {
        text.push_str("None yet.\n");
    } else {
        text.push_str(
            "Athena's error review files a request for each of these repeated causes. Do not queue a review \
             request that restates one; cite them as evidence of repeated patching instead.\n",
        );
        for line in &review.causes {
            text.push_str(&format!("- {line}\n"));
        }
    }
    text
}

/// The steward's user prompt: what is in its workspace, what Athena counted, and what is already queued.
/// With `review`, it also holds the weekly design review's section.
pub fn brief(
    role: &RoleDefinition,
    readable: &[&str],
    unreadable: &[&str],
    failures: &BTreeMap<String, Vec<JobId>>,
    known_keys: &BTreeSet<String>,
    audience: Option<&AudienceRating>,
    review: Option<&ReviewBrief>,
) -> String {
    let mut text = String::from("# Steward run\n\n");
    text.push_str(
        "You work read-only in the current directory, which holds Athena's code, a copy of `records/`, and \
         `GIT-LOG.txt` (the last commits on main: commit time, subject and changed files; the full history \
         is not available). Inspect it with Read, \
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
    if let Some(review) = review {
        text.push_str(&review_section(review));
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
    review: Option<&ReviewBrief>,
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
        review,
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
    let mut validated = validate_items_for(report.items, role, records, review.is_some());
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
///
/// A run is also the weekly design review when one is due ([`claim_review`]): the brief then holds the review
/// section and the report may hold review requests.
pub fn run(
    athena: &Athena,
    view: &dyn View,
    applier: &dyn Applier,
    role: &RoleDefinition,
    now: Timestamp,
) -> Result<Report> {
    run_pass(athena, view, applier, role, now, None)
}

/// The review as the run's `ReviewBrief`, from the records.
fn review_brief(due: &ReviewDue, records: &Records, now: Timestamp) -> ReviewBrief {
    let by_prefix = |prefix: &str| -> Vec<&WorkItem> {
        let mut items: Vec<&WorkItem> = records
            .work_items
            .iter()
            .filter(|w| w.key.starts_with(prefix))
            .collect();
        items.sort_by_key(|w| w.at);
        items
    };
    ReviewBrief {
        why: due.why.clone(),
        since: due.since,
        date: now.strftime("%Y-%m-%d").to_string(),
        rises: due.rises.clone(),
        earlier_requests: by_prefix(REVIEW_KEY)
            .into_iter()
            .map(|w| {
                (
                    w.key.clone(),
                    w.title.clone(),
                    w.at.strftime("%Y-%m-%d").to_string(),
                )
            })
            .collect(),
        earlier_outcomes: by_prefix(OUTCOME_KEY)
            .into_iter()
            .map(|w| (w.key.clone(), w.title.clone()))
            .collect(),
        causes: cause_lines(&crate::hestia::repeated_causes(records)),
    }
}

/// [`run`], with the review decided already when `decided` is set (the caller claimed it, as
/// `note_finished` does before it starts the run); otherwise the review is claimed here, once the records
/// can be read.
fn run_pass(
    athena: &Athena,
    view: &dyn View,
    applier: &dyn Applier,
    role: &RoleDefinition,
    now: Timestamp,
    decided: Option<Option<ReviewDue>>,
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
            let due = match decided {
                Some(due) => due,
                None => claim_review(&athena.state, view.history().as_deref(), now)?,
            };
            let review = due.as_ref().map(|d| review_brief(d, &records, now));
            let (consulted, unreadable) =
                consult(athena, view, role, &records, now, review.as_ref())?;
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
        let text = brief(&role, &names, &["git-log"], &failures, &known, None, None);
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

    /// `stored_reading` with its one criterion's text replaced. The deliverable list is the reader's guess
    /// and no longer decides whether a re-read changed the scope (D225), so a later reading that must count
    /// as a changed scope differs in a criterion.
    fn stored_reading_with_criterion(
        n: u32,
        hash: &str,
        path: &str,
        text: &str,
    ) -> athena_data::records::Reading {
        let mut reading = stored_reading(n, hash, path);
        reading.acceptance_criteria[0].text = text.into();
        reading
    }

    #[test]
    fn a_reread_after_a_settings_change_with_a_changed_scope_is_left_for_a_person() {
        // The criterion differs (the file list differs too, which alone would change nothing).
        let records = proposed_with(
            vec![
                stored_reading(1, "b", "src/a.rs"),
                stored_reading_with_criterion(2, "d", "src/lib.rs", "the greeting prints twice"),
            ],
            &[],
        );
        assert!(queued_work(&records).is_empty());
    }

    #[test]
    fn a_persons_correction_under_changed_settings_is_not_held_back() {
        // As above, a changed criterion would hold the re-read; the correction for reading 1 lifts the hold.
        let records = proposed_with(
            vec![
                stored_reading(1, "b", "src/a.rs"),
                stored_reading_with_criterion(2, "d", "src/lib.rs", "the greeting prints twice"),
            ],
            &[1],
        );
        let queued = queued_work(&records);
        assert_eq!(queued.len(), 1);
        assert!(queued[0].read, "{queued:?}");
    }

    #[test]
    fn a_reread_after_a_settings_change_with_the_same_scope_is_listed_read() {
        // Only the guessed file list differs from reading 1: same capability, class and criteria.
        let records = proposed_with(
            vec![
                stored_reading(1, "b", "src/a.rs"),
                stored_reading(2, "d", "src/other.rs"),
            ],
            &[],
        );
        let queued = queued_work(&records);
        assert_eq!(queued.len(), 1);
        assert!(queued[0].read, "{queued:?}");
    }

    #[test]
    fn a_structural_pass_reread_whose_limit_numbers_moved_under_new_settings_is_listed_read() {
        // Code health writes the limit criterion and replaces it on every reading of a structural pass, so
        // a moved number beside a changed configuration hash is no change of scope.
        let limit = |lines: u32| {
            format!(
                "{}, as measured by code health: {lines} production lines",
                crate::code_health::LIMIT_CRITERION_PREFIX
            )
        };
        let first = stored_reading_with_criterion(1, "b", "src/a.rs", &limit(2001));
        let second = stored_reading_with_criterion(2, "d", "src/a.rs", &limit(2100));
        let records = proposed_with(vec![first, second], &[]);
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
    // The weekly design review

    fn days_before(at: Timestamp, days: i64) -> Timestamp {
        Timestamp::from_second(at.as_second() - days * 86_400).unwrap()
    }

    fn review_now() -> Timestamp {
        "2026-12-24T12:00:00Z".parse().unwrap()
    }

    fn commit(hash: &str, at: Timestamp, paths: &[&str]) -> HistoryCommit {
        HistoryCommit {
            hash: hash.into(),
            date: at.to_string()[..10].to_string(),
            committed_at: at.to_string(),
            subject: format!("change {hash}"),
            paths: paths.iter().map(|p| p.to_string()).collect(),
        }
    }

    /// A log with `window_total` commits after `since` and `earlier_total` before it. The first `*_hits` of
    /// each touch `path`; the others touch only a document.
    fn log_around(
        since: Timestamp,
        path: &str,
        (window_hits, window_total): (usize, usize),
        (earlier_hits, earlier_total): (usize, usize),
    ) -> Vec<HistoryCommit> {
        let mut log = Vec::new();
        for i in 0..window_total {
            let at = Timestamp::from_second(since.as_second() + 60 * (i as i64 + 1)).unwrap();
            let paths: &[&str] = if i < window_hits {
                &[path]
            } else {
                &["docs/a.md"]
            };
            log.push(commit(&format!("w{i}"), at, paths));
        }
        for i in 0..earlier_total {
            let at = Timestamp::from_second(since.as_second() - 60 * (i as i64 + 1)).unwrap();
            let paths: &[&str] = if i < earlier_hits {
                &[path]
            } else {
                &["docs/a.md"]
            };
            log.push(commit(&format!("e{i}"), at, paths));
        }
        log
    }

    fn fires(log: &[HistoryCommit], since: Timestamp) -> bool {
        matches!(
            review_due(Some(since), Some(log), review_now()),
            Some(ReviewDue {
                why: ReviewWhy::Area(_),
                ..
            })
        )
    }

    #[test]
    fn an_area_is_a_production_rust_file_or_its_module_directory() {
        assert_eq!(
            areas_of("crates/x/src/m/a.rs"),
            ["crates/x/src/m/a.rs", "crates/x/src/m/"]
        );
        assert_eq!(areas_of("crates/x/src/a.rs"), ["crates/x/src/a.rs"]);
        assert_eq!(
            areas_of("xtask/src/b/c/d.rs"),
            ["xtask/src/b/c/d.rs", "xtask/src/b/"]
        );
        for path in [
            "crates/x/src/tests.rs",
            "crates/x/src/m/tests.rs",
            "crates/x/src/run_pin_tests.rs",
            "crates/x/tests/t.rs",
            "docs/a.md",
            "CHANGELOG.md",
            "crates/x/src/data.json",
            "build.rs",
        ] {
            assert!(areas_of(path).is_empty(), "{path}");
        }
    }

    #[test]
    fn the_weekly_trigger_fires_after_seven_days_and_not_before() {
        let now = review_now();
        let dir = tempfile::tempdir().unwrap();
        let state = StateDir::new(dir.path().join("repo"));
        set_last_review(&state, days_before(now, 8)).unwrap();
        let due = claim_review(&state, None, now).unwrap();
        assert_eq!(due.map(|d| d.why), Some(ReviewWhy::Week));
        assert_eq!(last_review(&state), Some(now), "the claim is recorded");
        assert_eq!(
            claim_review(&state, None, now).unwrap(),
            None,
            "a second call before seven days starts nothing"
        );

        let dir = tempfile::tempdir().unwrap();
        let state = StateDir::new(dir.path().join("repo"));
        let six = days_before(now, 6);
        set_last_review(&state, six).unwrap();
        assert_eq!(claim_review(&state, None, now).unwrap(), None);
        assert_eq!(last_review(&state), Some(six), "nothing is written");
        // The line is at seven days.
        let seven = days_before(now, 7);
        assert!(review_due(Some(seven), None, now).is_some());
        assert!(
            review_due(
                Some(Timestamp::from_second(seven.as_second() + 1).unwrap()),
                None,
                now
            )
            .is_none()
        );
        // A stamp in the future is never due.
        assert!(
            review_due(
                Some(Timestamp::from_second(now.as_second() + 60).unwrap()),
                None,
                now
            )
            .is_none()
        );
    }

    #[test]
    fn a_first_look_seeds_the_stamp_and_starts_nothing() {
        let now = review_now();
        let dir = tempfile::tempdir().unwrap();
        let state = StateDir::new(dir.path().join("repo"));
        assert_eq!(last_review(&state), None);
        assert_eq!(claim_review(&state, None, now).unwrap(), None);
        assert_eq!(last_review(&state), Some(now));
        // An unreadable stamp is a first look too.
        std::fs::write(last_review_path(&state), "not a time\n").unwrap();
        assert_eq!(claim_review(&state, None, now).unwrap(), None);
        assert_eq!(last_review(&state), Some(now));
    }

    #[test]
    fn the_area_trigger_fires_on_a_burst_and_not_on_steady_churn() {
        let now = review_now();
        // The stamp is a day old, so the weekly trigger cannot help.
        let since = days_before(now, 1);
        let hot = "crates/x/src/a.rs";
        assert!(
            fires(&log_around(since, hot, (8, 16), (5, 100)), since),
            "a burst"
        );
        assert!(
            !fires(&log_around(since, hot, (8, 16), (50, 100)), since),
            "steady churn"
        );
        assert!(
            !fires(&log_around(since, hot, (7, 16), (0, 100)), since),
            "one under the floor"
        );
        // A touch from before the stamp is not in the window.
        let mut before = log_around(since, hot, (7, 16), (0, 100));
        before.push(commit("old", days_before(since, 1), &[hot]));
        assert!(!fires(&before, since), "a touch before the stamp");
        assert!(
            !fires(&log_around(since, hot, (8, 16), (0, 39)), since),
            "a short baseline"
        );
        assert!(
            fires(&log_around(since, hot, (8, 16), (0, 40)), since),
            "the shortest baseline"
        );
        for other in [
            "crates/x/src/tests.rs",
            "crates/x/src/a_tests.rs",
            "crates/x/tests/t.rs",
            "docs/design/x.md",
            "CHANGELOG.md",
        ] {
            assert!(
                !fires(&log_around(since, other, (12, 16), (0, 100)), since),
                "{other}"
            );
        }
        // A module directory counts the touches of all its files.
        let mut log = log_around(since, "docs/a.md", (0, 0), (0, 100));
        for (i, file) in ["a.rs", "b.rs", "c.rs"].iter().cycle().take(8).enumerate() {
            let at = Timestamp::from_second(since.as_second() + 60 * (i as i64 + 1)).unwrap();
            log.push(commit(
                &format!("m{i}"),
                at,
                &[&format!("crates/x/src/m/{file}")],
            ));
        }
        for i in 0..8 {
            let at = Timestamp::from_second(since.as_second() + 3600 + 60 * i).unwrap();
            log.push(commit(&format!("d{i}"), at, &["docs/a.md"]));
        }
        let due = review_due(Some(since), Some(&log), now).unwrap();
        assert_eq!(due.why, ReviewWhy::Area("crates/x/src/m/".into()));
        assert_eq!(due.since, since);
        assert!(
            due.rises
                .iter()
                .any(|r| r.area == "crates/x/src/m/a.rs" && r.in_window == 3)
        );

        // Claimed: the stamp is rewritten, and the next call starts nothing.
        let dir = tempfile::tempdir().unwrap();
        let state = StateDir::new(dir.path().join("repo"));
        set_last_review(&state, since).unwrap();
        let log = log_around(since, hot, (8, 16), (5, 100));
        assert!(claim_review(&state, Some(&log), now).unwrap().is_some());
        assert_eq!(last_review(&state), Some(now));
        assert_eq!(claim_review(&state, Some(&log), now).unwrap(), None);
    }

    #[test]
    fn the_drain_rs_counts_of_18_to_24_december_do_not_fire_the_area_trigger() {
        // drain.rs was in 11 of the 33 commits of 18 to 24 December and 29 of the 167 before (read from
        // HISTORY.txt): 1.9 times its usual share, under the 2 times the rule asks for.
        let now = review_now();
        let since = days_before(now, 6);
        let path = "crates/athena-cli/src/drain.rs";
        assert!(!fires(&log_around(since, path, (11, 33), (29, 167)), since));
        assert!(fires(&log_around(since, path, (14, 33), (29, 167)), since));
    }

    #[test]
    fn a_trigger_with_no_history_leaves_only_the_weekly_one() {
        let now = review_now();
        assert!(review_due(Some(days_before(now, 1)), None, now).is_none());
        assert!(review_due(Some(days_before(now, 8)), None, now).is_some());
    }

    #[test]
    fn the_git_log_and_history_leave_out_hidden_paths() {
        let (dir, git) = scratch_repo(&[
            ("secret/.gitattributes", "* athena-exclude\n".to_string()),
            ("secret/plan.md", "plan\n".to_string()),
            ("src/a.rs", "fn a() {}\n".to_string()),
        ]);
        let write_commit = |path: &str, text: &str, subject: &str| {
            let full = dir.path().join(path);
            std::fs::create_dir_all(full.parent().unwrap()).unwrap();
            std::fs::write(full, text).unwrap();
            git.run(["add", "-A"]).unwrap();
            git.run(["commit", "-q", "-m", subject]).unwrap();
        };
        write_commit("secret/x.md", "x\n", "secret only");
        write_commit("records/jobs/x.json", "{}\n", "records only");
        write_commit("src/a.rs", "fn a() { 1; }\n", "visible");
        let view = GitView { git: &git };
        let history = view.history().unwrap();
        let subjects: Vec<&str> = history.iter().map(|c| c.subject.as_str()).collect();
        assert_eq!(subjects, ["visible", "c0"]);
        assert_eq!(history[0].paths, ["src/a.rs"]);
        for c in &history {
            assert!(
                c.committed_at.parse::<Timestamp>().is_ok(),
                "{}",
                c.committed_at
            );
            assert!(commit_time(c).is_some());
            assert!(
                c.paths
                    .iter()
                    .all(|p| !p.contains("secret") && !p.starts_with("records"))
            );
        }
        let work = tempfile::tempdir().unwrap();
        let workspace = work.path().join("ws");
        assert!(view.workspace(&workspace).unwrap().is_empty());
        let text = std::fs::read_to_string(workspace.join(GIT_LOG_FILE)).unwrap();
        assert!(text.contains("\n    src/a.rs\n"), "{text}");
        assert!(text.contains(&history[0].committed_at), "{text}");
        assert!(!text.contains("secret"), "{text}");
        assert!(!text.contains("records/"), "{text}");
        assert!(
            !text.contains("secret only") && !text.contains("records only"),
            "the hidden-only commits are not listed: {text}"
        );
    }

    // -- validation of a review report

    fn review_item(key: &str, jobs: &[&str], request: &str) -> StewardItemOutput {
        StewardItemOutput {
            kind: StewardKindOutput::RepeatedFailure,
            key: key.into(),
            title: format!("The design fact under {key}"),
            rung: RungOutput::Implementation,
            source: StewardRefOutput {
                kind: RefKindOutput::Path,
                value: "records/jobs".into(),
            },
            evidence: jobs
                .iter()
                .map(|j| StewardRefOutput {
                    kind: RefKindOutput::Job,
                    value: j.to_string(),
                })
                .collect(),
            request: Some(request.into()),
            brief: None,
        }
    }

    const JOB_A: &str = "20261010-153012-k7q2";
    const REVIEW_REQUEST: &str = "Make restart recovery one state machine\n\nThe restart paths were patched seven times.\n\n- Every restart path calls the one function\n- fmt, clippy and test pass\n\nFiles: crates/athena-core/src/steward.rs";

    fn four_review_items() -> Vec<StewardItemOutput> {
        ["review:a", "review:b", "review:c", "review:d"]
            .iter()
            .map(|k| review_item(k, &[JOB_A, SECOND_JOB], REVIEW_REQUEST))
            .collect()
    }

    fn work_item(key: &str, kind: WorkItemKind) -> WorkItem {
        WorkItem {
            id: RecordId::generate(at()),
            at: at(),
            role: "steward".into(),
            kind,
            key: key.into(),
            title: format!("Earlier {key}"),
            rung: Ladder::Implementation,
            source: Reference::path("records/jobs"),
            evidence: vec![Reference::path("records/jobs")],
            brief: None,
        }
    }

    #[test]
    fn a_review_accepts_three_requests_and_rejects_the_fourth_with_a_reason() {
        let role = steward(at());
        let records = records_with_job(JOB_A);
        let valid = validate_items_for(four_review_items(), &role, &records, true);
        let keys: Vec<&str> = valid.changes.iter().map(|c| c.key.as_str()).collect();
        assert_eq!(keys, ["review:a", "review:b", "review:c"]);
        assert_eq!(valid.rejected.len(), 1, "{:?}", valid.rejected);
        assert!(
            valid.rejected[0].contains("review:d"),
            "{:?}",
            valid.rejected
        );
        assert!(
            valid.rejected[0].contains("at most 3"),
            "{:?}",
            valid.rejected
        );
        for change in &valid.changes {
            assert_eq!(change.kind, WorkItemKind::RepeatedFailure);
            assert_eq!(change.rung, Ladder::Implementation);
            assert!(change.brief.is_none());
            assert!(
                change
                    .request
                    .ends_with(&format!("Evidence: job {JOB_A}, job {SECOND_JOB}")),
                "{}",
                change.request
            );
        }
    }

    #[test]
    fn a_routine_run_is_not_capped_at_three() {
        let role = steward(at());
        let records = records_with_job(JOB_A);
        let items: Vec<StewardItemOutput> = (0..4)
            .map(|n| {
                item(
                    StewardKindOutput::Proposal,
                    &format!("k{n}"),
                    RungOutput::DesignDecisions,
                )
            })
            .collect();
        for review in [false, true] {
            let valid = validate_items_for(items.clone(), &role, &records, review);
            assert_eq!(
                valid.changes.len(),
                4,
                "review {review}: {:?}",
                valid.rejected
            );
        }
    }

    #[test]
    fn a_review_item_citing_one_instance_is_rejected() {
        let role = steward(at());
        let records = records_with_job(JOB_A);
        let one = review_item("review:a", &[JOB_A, JOB_A], REVIEW_REQUEST);
        let valid = validate_items_for(vec![one], &role, &records, true);
        assert!(valid.changes.is_empty());
        assert!(
            valid.rejected[0].contains("one instance is not a general weakness"),
            "{:?}",
            valid.rejected
        );
    }

    #[test]
    fn a_review_item_with_a_brief_is_rejected() {
        let role = steward(at());
        let records = records_with_job(JOB_A);
        let mut request = review_item("review:a", &[JOB_A, SECOND_JOB], REVIEW_REQUEST);
        request.brief = Some(brief_output());
        let mut outcome = review_item(
            "review-outcome:a:2026-12-24:2026-12-31",
            &[JOB_A, SECOND_JOB],
            "",
        );
        outcome.kind = StewardKindOutput::Proposal;
        outcome.rung = RungOutput::DesignDecisions;
        outcome.request = None;
        outcome.brief = Some(brief_output());
        let valid = validate_items_for(vec![request, outcome], &role, &records, true);
        assert!(valid.changes.is_empty(), "{:?}", valid.changes);
        assert_eq!(valid.rejected.len(), 2);
        for reason in &valid.rejected {
            assert!(reason.contains("asks no owner"), "{reason}");
        }
    }

    #[test]
    fn a_review_key_outside_a_review_run_is_rejected() {
        let role = steward(at());
        let records = records_with_job(JOB_A);
        let valid = validate_items(four_review_items(), &role, &records);
        assert!(valid.changes.is_empty());
        assert_eq!(valid.rejected.len(), 4);
        assert!(
            valid.rejected[0].contains("weekly review"),
            "{:?}",
            valid.rejected
        );
    }

    #[test]
    fn a_review_item_of_kind_proposal_is_rejected() {
        let role = steward(at());
        let records = records_with_job(JOB_A);
        let mut proposal = review_item("review:a", &[JOB_A, SECOND_JOB], REVIEW_REQUEST);
        proposal.kind = StewardKindOutput::Proposal;
        let valid = validate_items_for(vec![proposal], &role, &records, true);
        assert!(valid.changes.is_empty());
        assert!(
            valid.rejected[0].contains("repeated-failure"),
            "{:?}",
            valid.rejected
        );
        // A request above the limit would only be recorded, and the review means to queue it.
        let mut high = review_item("review:b", &[JOB_A, SECOND_JOB], REVIEW_REQUEST);
        high.rung = RungOutput::DesignDecisions;
        let valid = validate_items_for(vec![high], &role, &records, true);
        assert!(valid.changes.is_empty());
        assert!(
            valid.rejected[0].contains("you may change"),
            "{:?}",
            valid.rejected
        );
    }

    #[test]
    fn a_review_request_that_follows_up_or_depends_on_a_job_is_rejected() {
        let role = steward(at());
        let records = records_with_job(JOB_A);
        let follow = format!("{REVIEW_REQUEST}\n\nFollow up on job {JOB_A}");
        let depends = format!("{REVIEW_REQUEST}\n\nDepends on {JOB_A}");
        let cites = format!("{REVIEW_REQUEST}\n\nSeen in {JOB_A} and {SECOND_JOB}");
        let items = vec![
            review_item("review:a", &[JOB_A, SECOND_JOB], &follow),
            review_item("review:b", &[JOB_A, SECOND_JOB], &depends),
            review_item("review:c", &[JOB_A, SECOND_JOB], &cites),
        ];
        let valid = validate_items_for(items, &role, &records, true);
        let keys: Vec<&str> = valid.changes.iter().map(|c| c.key.as_str()).collect();
        assert_eq!(keys, ["review:c"], "{:?}", valid.rejected);
        assert_eq!(valid.rejected.len(), 2);
        assert!(
            valid
                .rejected
                .iter()
                .all(|r| r.contains("follow up on or depend on")),
            "{:?}",
            valid.rejected
        );
    }

    #[test]
    fn a_review_request_is_checked_for_length_after_the_evidence_line() {
        let role = steward(at());
        let records = records_with_job(JOB_A);
        let padded = |chars: usize| {
            let mut text = String::from("Make one design change\n\n");
            while text.chars().count() < chars {
                text.push_str("word ");
            }
            text.truncate(chars);
            text
        };
        let long = padded(3995);
        assert!(long.chars().count() <= MAX_REQUEST);
        let ok = padded(3500);
        let valid = validate_items_for(
            vec![
                review_item("review:long", &[JOB_A, SECOND_JOB], &long),
                review_item("review:ok", &[JOB_A, SECOND_JOB], &ok),
            ],
            &role,
            &records,
            true,
        );
        assert_eq!(valid.changes.len(), 1, "{:?}", valid.rejected);
        assert_eq!(valid.changes[0].key, "review:ok");
        let text = &valid.changes[0].request;
        assert!(text.chars().count() <= MAX_REQUEST);
        assert!(text.lines().last().unwrap().starts_with("Evidence: job "));
        assert!(valid.rejected[0].contains("4000"), "{:?}", valid.rejected);
    }

    #[test]
    fn a_known_review_key_takes_no_cap_slot() {
        let role = steward(at());
        let mut records = records_with_job(JOB_A);
        records
            .work_items
            .push(work_item("review:a", WorkItemKind::RepeatedFailure));
        let valid = validate_items_for(four_review_items(), &role, &records, true);
        let keys: Vec<&str> = valid.changes.iter().map(|c| c.key.as_str()).collect();
        assert_eq!(
            keys,
            ["review:b", "review:c", "review:d"],
            "{:?}",
            valid.rejected
        );
        assert_eq!(valid.rejected.len(), 1);
        assert!(
            valid.rejected[0].contains("already recorded"),
            "{:?}",
            valid.rejected
        );
        // A key repeated in one report takes one slot.
        let mut twice = four_review_items();
        twice[1].key = "review:a".into();
        let valid = validate_items_for(twice, &role, &records_with_job(JOB_A), true);
        assert_eq!(valid.changes.len(), 3, "{:?}", valid.rejected);
        assert!(
            valid.rejected[0].contains("already recorded"),
            "{:?}",
            valid.rejected
        );
    }

    fn outcome_item(key: &str, rung: RungOutput) -> StewardItemOutput {
        let mut outcome = review_item(key, &[JOB_A, SECOND_JOB], "");
        outcome.kind = StewardKindOutput::Proposal;
        outcome.rung = rung;
        outcome.request = None;
        outcome
    }

    #[test]
    fn an_outcome_report_is_recorded_above_the_limit_and_queues_nothing() {
        let role = steward(at());
        let records = records_with_job(JOB_A);
        let key = "review-outcome:restart:2026-12-24:2026-12-31";
        let valid = validate_items_for(
            vec![
                outcome_item(key, RungOutput::DesignDecisions),
                outcome_item(
                    "review-outcome:b:2026-12-24:2026-12-31",
                    RungOutput::Implementation,
                ),
            ],
            &role,
            &records,
            true,
        );
        assert_eq!(valid.changes.len(), 1, "{:?}", valid.rejected);
        assert_eq!(valid.changes[0].key, key);
        assert!(valid.changes[0].brief.is_none());
        assert!(
            valid.rejected[0].contains("queues nothing"),
            "{:?}",
            valid.rejected
        );
        let (decision, work) = decide(
            &role,
            &valid.changes[0],
            &RequestQueue,
            &BTreeSet::new(),
            at(),
        )
        .unwrap();
        assert_eq!(decision, Decision::Proposed);
        assert!(
            crate::work_decisions::open_proposals(&Records {
                work_items: vec![work],
                ..Records::default()
            })
            .is_empty()
        );
    }

    // -- the review run

    struct ReviewView {
        records: Records,
        history: Option<Vec<HistoryCommit>>,
    }

    impl View for ReviewView {
        fn records(&self) -> Result<Records> {
            Ok(self.records.clone())
        }

        fn workspace(&self, dir: &Path) -> Result<Vec<&'static str>> {
            std::fs::create_dir_all(dir)?;
            Ok(Vec::new())
        }

        fn history(&self) -> Option<Vec<HistoryCommit>> {
            self.history.clone()
        }
    }

    fn review_json(key: &str, jobs: &[&str], request: &str) -> serde_json::Value {
        serde_json::to_value(review_item(key, jobs, request)).unwrap()
    }

    /// Runs the steward over `records` against a fake model that reports `items` and keeps the prompts it
    /// was given. `last_review_days` is how old the stamp is.
    fn run_review(
        items: Vec<serde_json::Value>,
        records: Records,
        last_review_days: i64,
    ) -> (
        Report,
        Athena,
        Vec<String>,
        tempfile::TempDir,
        tempfile::TempDir,
    ) {
        use athena_agent::fake::{FakeAgentDriver, FakeTurn};
        let (dir, state, mut athena) = crate::code_health::tests::set_up();
        let prompts = Arc::new(Mutex::new(Vec::<String>::new()));
        let seen = Arc::clone(&prompts);
        let output = serde_json::json!({ "items": items });
        athena.driver = Arc::new(FakeAgentDriver::new(Box::new(move |spec| {
            seen.lock().unwrap().push(spec.user_prompt.clone());
            FakeTurn::output(output.clone())
        })));
        let now = crate::now();
        set_last_review(&athena.state, days_before(now, last_review_days)).unwrap();
        let view = ReviewView {
            records,
            history: Some(Vec::new()),
        };
        let report = run(&athena, &view, &RequestQueue, &steward(now), now).unwrap();
        let prompts = prompts.lock().unwrap().clone();
        (report, athena, prompts, dir, state)
    }

    fn steward_requests(athena: &Athena) -> Vec<String> {
        let records = Records::load(&athena.git, &athena.head().unwrap()).unwrap();
        let mut texts: Vec<String> = records
            .jobs
            .values()
            .filter_map(|j| j.request.as_ref())
            .filter(|r| r.channel == REQUEST_CHANNEL)
            .map(|r| r.text.clone())
            .collect();
        texts.sort();
        texts
    }

    #[test]
    fn a_review_run_queues_three_of_four_requests_and_rejects_the_fourth() {
        let items: Vec<serde_json::Value> = ["review:a", "review:b", "review:c", "review:d"]
            .iter()
            .map(|k| review_json(k, &[JOB_A, SECOND_JOB], REVIEW_REQUEST))
            .collect();
        let (report, athena, prompts, _dir, _state) = run_review(items, records_with_job(JOB_A), 8);
        assert_eq!(report.applied.len(), 3, "{report:?}");
        assert_eq!(report.queued, ["review:a", "review:b", "review:c"]);
        assert_eq!(report.rejected.len(), 1, "{:?}", report.rejected);
        assert!(
            report.rejected[0].contains("review:d") && report.rejected[0].contains("at most 3")
        );

        let records = Records::load(&athena.git, &athena.head().unwrap()).unwrap();
        let requests = steward_requests(&athena);
        assert_eq!(requests.len(), 3, "three jobs on the steward channel");
        for text in &requests {
            assert!(
                text.contains(&format!("Evidence: job {JOB_A}, job {SECOND_JOB}")),
                "{text}"
            );
        }
        let kinds: Vec<WorkItemKind> = records.work_items.iter().map(|w| w.kind).collect();
        assert_eq!(kinds, [WorkItemKind::RepeatedFailure; 3]);
        assert!(
            records
                .roles
                .iter()
                .any(|r| r.name == "steward" && r.version == 4)
        );
        assert_eq!(prompts.len(), 1);
        assert!(prompts[0].contains("## Weekly review"), "{}", prompts[0]);
        assert!(crate::work_decisions::open_proposals(&records).is_empty());
        let stamp = last_review(&athena.state).unwrap();
        assert!(
            stamp > days_before(crate::now(), 1),
            "the claim was written: {stamp}"
        );
    }

    #[test]
    fn a_review_run_over_a_weekly_stamp_that_is_not_due_has_no_review_section() {
        let items = vec![review_json(
            "review:a",
            &[JOB_A, SECOND_JOB],
            REVIEW_REQUEST,
        )];
        let (report, athena, prompts, _dir, _state) = run_review(items, records_with_job(JOB_A), 1);
        assert!(
            report.applied.is_empty() && report.queued.is_empty(),
            "{report:?}"
        );
        assert!(
            report.rejected[0].contains("weekly review"),
            "{:?}",
            report.rejected
        );
        assert!(!prompts[0].contains("Weekly review"));
        assert!(steward_requests(&athena).is_empty());
    }

    #[test]
    fn a_review_item_of_kind_proposal_records_no_proposal_and_queues_nothing() {
        let mut item = review_json("review:a", &[JOB_A, SECOND_JOB], REVIEW_REQUEST);
        item["kind"] = "proposal".into();
        let (report, athena, _prompts, _dir, _state) =
            run_review(vec![item], records_with_job(JOB_A), 8);
        assert!(
            report.queued.is_empty() && report.applied.is_empty(),
            "{report:?}"
        );
        assert!(
            report.rejected[0].contains("repeated-failure"),
            "{:?}",
            report.rejected
        );
        let records = Records::load(&athena.git, &athena.head().unwrap()).unwrap();
        assert!(records.work_items.is_empty());
        assert!(steward_requests(&athena).is_empty());
    }

    #[test]
    fn a_later_outcome_report_for_the_same_request_is_recorded() {
        let mut records = records_with_job(JOB_A);
        records.work_items.push(work_item(
            "review-outcome:restart:2026-12-24:2026-12-31",
            WorkItemKind::Proposal,
        ));
        let items: Vec<serde_json::Value> = [
            "review-outcome:restart:2026-12-24:2026-12-31",
            "review-outcome:restart:2026-12-24:2027-01-07",
        ]
        .iter()
        .map(|k| {
            let mut v = review_json(k, &[JOB_A, SECOND_JOB], "");
            v["kind"] = "proposal".into();
            v["rung"] = "design-decisions".into();
            v["request"] = serde_json::Value::Null;
            v
        })
        .collect();
        let (report, athena, _prompts, _dir, _state) = run_review(items, records, 8);
        assert_eq!(
            report.queued,
            ["review-outcome:restart:2026-12-24:2027-01-07"]
        );
        assert!(
            report.applied.is_empty(),
            "an outcome report queues nothing"
        );
        assert!(steward_requests(&athena).is_empty());
        assert!(report.rejected.is_empty(), "{:?}", report.rejected);
    }

    // -- the review's brief

    fn review_brief_for_test() -> ReviewBrief {
        let causes = [crate::hestia::RepeatedCause {
            key: "k".into(),
            class: None,
            cause: "the restart path loses the job lock".into(),
            introspections: vec!["i1".into(), "i2".into()],
            jobs: vec![JOB_A.into(), SECOND_JOB.into()],
            request: Some(crate::hestia::AddressingRequest {
                job: "20261220-100000-abcd".into(),
                state: "queued".into(),
                landed: false,
            }),
            fixed_by: None,
            after_fix: Vec::new(),
        }];
        ReviewBrief {
            why: ReviewWhy::Week,
            since: days_before(review_now(), 7),
            date: "2026-12-31".into(),
            rises: vec![AreaRise {
                area: "crates/x/src/m/".into(),
                in_window: 9,
                window_commits: 30,
                earlier: 3,
                earlier_commits: 150,
            }],
            earlier_requests: vec![(
                "review:restart-recovery:2026-12-24".into(),
                "One restart path".into(),
                "2026-12-24".into(),
            )],
            earlier_outcomes: vec![(
                "review-outcome:restart-recovery:2026-12-24:2026-12-31".into(),
                "Patches fell from 7 to 2".into(),
            )],
            causes: cause_lines(&causes),
        }
    }

    fn review_brief_text(review: Option<&ReviewBrief>) -> String {
        let names: Vec<&str> = SOURCES.iter().map(|s| s.name).collect();
        brief(
            &steward(at()),
            &names,
            &[],
            &BTreeMap::new(),
            &BTreeSet::new(),
            None,
            review,
        )
    }

    #[test]
    fn the_review_brief_lists_sources_says_the_owner_is_not_asked_and_names_hestias_requests() {
        let text = review_brief_text(Some(&review_brief_for_test()));
        let section = text
            .split("## Weekly review")
            .nth(1)
            .expect("a review section");
        for needle in [
            "GIT-LOG.txt",
            "commit time",
            "files it changed",
            "records/jobs",
            "records/interventions",
            "records/restarts",
            "docs/design",
            "The owner is not asked",
            "built like any other",
            "at most 3",
            "`crates/x/src/m/`: 9 of 30",
            "the restart path loses the job lock",
            "request 20261220-100000-abcd (queued)",
            "Do not queue a review request that restates one",
        ] {
            assert!(section.contains(needle), "{needle}\n{section}");
        }
        assert!(!review_brief_text(None).contains("Weekly review"));
        assert!(!review_brief_text(None).contains("The owner is not asked"));
    }

    #[test]
    fn the_review_brief_asks_for_the_patch_count_since_each_earlier_request() {
        let text = review_brief_text(Some(&review_brief_for_test()));
        for needle in [
            "count the patches to that area since that request",
            "report whether the count fell",
            "review-outcome:<area>:<request-date>:<review-date>",
            "not built yet",
            "- review:restart-recovery:2026-12-24 (2026-12-24): One restart path",
            "- review-outcome:restart-recovery:2026-12-24:2026-12-31: Patches fell from 7 to 2",
            "`review:<area>:2026-12-31`",
        ] {
            assert!(text.contains(needle), "{needle}\n{text}");
        }
        let mut none = review_brief_for_test();
        none.earlier_requests.clear();
        none.earlier_outcomes.clear();
        assert!(review_brief_text(Some(&none)).contains("No earlier review request exists yet"));
    }
}
