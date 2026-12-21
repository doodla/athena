//! `athena drain`: the loop against a stubbed queue and a stubbed land step (every stop reason, and that a
//! rating is only taken after a landing), and once against the fake agent end to end. No test reaches the
//! network.

// Scenarios are set up field by field, so each test shows only what differs from the default.
#![allow(clippy::field_reassign_with_default)]

mod common;

use athena_agent::fake::Script;
use athena_cli::display;
use athena_cli::drain::{
    self, Approval, Caps, Check, InFlight, InFlightRow, Item, Lander, Landing, Limits, QueueView,
    Rate, Read, ReadOf, RealSteps, Rebuild, Run, Steps, Stop, Waiting,
};
use athena_core::audience::Page;
use athena_core::commits::{Committer, message};
use athena_core::plan::{Ending, Improvement, JobEnd, PlanEntry, Priority};
use athena_core::run::GoResult;
use athena_core::state::Stage;
use athena_core::steward::{ProposedChange, RequestQueue};
use athena_core::store::{JobRecords, JobState, Records};
use athena_core::{Athena, Quiet};
use athena_data::RecordId;
use athena_data::records::{
    AcceptedBy, AnyRecord, OutcomeState, Reference, Role, WorkDecisionState, WorkItem, WorkItemKind,
};
use athena_data::roles::Ladder;
use common::*;
use serde_json::json;
use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

/// A stub world: a scripted queue, outcomes, landings and ratings, and a log of every call in order.
/// Each read costs 0.1, each run 0.5 and each rating 0.2; their caps are 0.2, 1.0 and 0.3.
#[derive(Default)]
struct Stub {
    items: Vec<&'static str>,
    /// Approved jobs already read, in state proposed.
    read_items: Vec<&'static str>,
    /// Jobs a restart interrupted: dispatched, no process, no closing record.
    interrupted: Vec<&'static str>,
    waiting: Vec<Waiting>,
    /// Open proposals within their role's limit.
    approvable: Vec<Waiting>,
    previous: Option<u8>,
    /// Outcomes of runs, in order; a run after these are used up is rejected.
    outcomes: RefCell<Vec<OutcomeState>>,
    /// Jobs whose landing fails.
    unlandable: Vec<&'static str>,
    /// Ratings, in order.
    ratings: RefCell<Vec<u8>>,
    /// What a run costs; 0.5 when not set.
    run_cost: Option<f64>,
    /// When set, the check of the page against the pinned source fails with this finding.
    failing_check: Option<&'static str>,
    /// What the source check costs, and the cap the loop must reserve for it; zero when not set.
    check_cost: f64,
    check_cap: f64,
    /// Jobs whose landing changes only paths outside the explainer's sources; any other landing also changes a
    /// study file.
    unrelated: Vec<&'static str>,
    /// Plan entries of the open requests, oldest first; empty means no planning data.
    plan: Vec<PlanEntry>,
    /// Plan entries as they stand once the item has been read (what a reading adds to the request's words).
    after_read: Vec<PlanEntry>,
    /// When set, a stop is asked for as soon as this job is run (the user types `athena drain-stop` mid-run).
    stop_when_running: Option<&'static str>,
    /// When set, the first run ends with no outcome (the job is still proposed afterwards).
    no_outcome_first: bool,
    stop: Cell<bool>,
    log: RefCell<Vec<String>>,
    /// When set, a landing that touches Athena's own code rebuilds: `Ok` installs the build named "new", `Err`
    /// fails with this build output. Not set means the repository is not Athena's source (nothing is rebuilt).
    rebuild: Option<Result<(), &'static str>>,
    /// The build commit of the binary running now; "old" until a rebuild installs "new".
    build: RefCell<String>,
    /// Each job run and the build commit it ran under, in order.
    ran_under: RefCell<Vec<(String, String)>>,
    /// When set, the queue leaves out the requests that have landed.
    drop_landed: bool,
    /// How earlier jobs ended, for the plan's dependency rule.
    history: Vec<JobEnd>,
    /// Jobs whose run ends needing a person to accept a changed reading.
    needs_accepting: Vec<&'static str>,
    /// Jobs on a line the scope guard has paused, each with the reason `pause_refusal` would give.
    paused: Vec<(&'static str, &'static str)>,
    /// Jobs on a line the scope guard has only flagged, each with the reason `flag_note` would give.
    flagged: Vec<(&'static str, &'static str)>,
    /// When set, the line of this job is paused with this reason as soon as the job has been run once, as the
    /// scope guard's watcher does after a rejection.
    pause_on_run: Option<(&'static str, &'static str)>,
    /// When set, the line of this item is paused with this reason as soon as its retry job (`<item>-retry`)
    /// has been run, that is, by the item's second failed attempt.
    pause_on_retry: Option<(&'static str, &'static str)>,
    /// Pauses that began during the drain.
    paused_now: RefCell<Vec<(String, String)>>,
    /// When set, the configuration cannot be read once a landing has happened, with this read error: the
    /// landing added something only a newer build understands.
    config_unreadable_after_landing: Option<&'static str>,
    /// When set, every run's closing reason is this text instead of `ended <outcome>`, as a job closed for an
    /// environment cause carries one (`environment: producer login expired: ...`).
    run_reason: Option<&'static str>,
    /// Which queued items are Athena's own improvement requests (the Steward's and Hestia's), and how many
    /// distinct jobs record the cause each addresses; none when not set.
    improvement: Improvement,
    /// Runs that end on another job, as a job the plan critic stopped as a misread does: running the first
    /// job reads the request again as the second, and that job is the one that lands or fails.
    reread_as: Vec<(&'static str, &'static str)>,
    /// Whether the installed build is behind the checkout. A landing that changes Athena's own code (a job in
    /// `unrelated` or `hidden_code`) sets it when a rebuild is modelled; a rebuild that installs clears it.
    behind: Cell<bool>,
    /// How many rebuilds still leave the installed build behind: each takes one off and installs nothing new.
    stale_rebuilds: Cell<u32>,
    /// Jobs whose landing changes Athena's own code but reports no build path, as a landing does when its
    /// changed paths could not be read.
    hidden_code: Vec<&'static str>,
    /// Verified jobs whose pull request is unmerged: the sweep lands them.
    unmerged: Vec<&'static str>,
    /// Verified jobs whose pull request turns green while the run works, each with whether it is blocked
    /// (its landing is retried through a run first): listed only once a job has run and until the job has
    /// been landed, so the start sweep finds nothing and the end sweep does.
    late_unmerged: Vec<(&'static str, bool)>,
    /// When set, a stop is asked for as soon as this job is landed.
    stop_when_landing: Option<&'static str>,
    /// When set, the next rating finds the checkout moved on by a landing of another process: the installed
    /// build is behind again, and this many rebuilds leave it so.
    moves_head_on_rate: Cell<Option<u32>>,
    /// The answers of the update step, taken from the front the first time a job is asked; a job with none
    /// scripted is current. A job that has one logs `update <job>` when asked.
    updates: RefCell<Vec<(&'static str, drain::Updated)>>,
    /// When set, a stop is asked for as soon as this job's branch is asked to update.
    stop_when_updating: Option<&'static str>,
}

impl Stub {
    /// A stub whose running binary is the build "old".
    fn old_build() -> Stub {
        Stub {
            build: RefCell::new("old".into()),
            ..Stub::default()
        }
    }

    fn log(&self) -> Vec<String> {
        self.log.borrow().clone()
    }
}

impl Steps for Stub {
    fn caps(&self) -> anyhow::Result<Caps> {
        Ok(Caps {
            read: 0.2,
            run: 1.0,
            rate: 0.3,
        })
    }
    fn queue(&self) -> anyhow::Result<QueueView> {
        let item = |j: &&str, read: bool| Item {
            read,
            ..Item::queued(j, &format!("title of {j}"))
        };
        // A new process reads the queue again, and a request that landed is no longer in it.
        let landed =
            |j: &&str| self.drop_landed && self.log.borrow().contains(&format!("land {j}"));
        Ok(QueueView {
            items: self
                .read_items
                .iter()
                .map(|j| item(j, true))
                .chain(
                    self.items
                        .iter()
                        .filter(|j| !landed(j))
                        .map(|j| item(j, false)),
                )
                .chain(self.interrupted.iter().map(|j| Item {
                    interrupted: true,
                    ..item(j, false)
                }))
                .collect(),
            waiting: self.waiting.clone(),
            approvable: self.approvable.clone(),
            plan: self.plan.clone(),
        })
    }
    fn stop_requested(&self) -> bool {
        self.stop.get()
    }
    fn paused(&self, jobs: &[String]) -> Vec<(String, String)> {
        let configured = self
            .paused
            .iter()
            .map(|(job, why)| (job.to_string(), why.to_string()));
        configured
            .chain(self.paused_now.borrow().iter().cloned())
            .filter(|(job, _)| jobs.contains(job))
            .collect()
    }
    fn flagged(&self, jobs: &[String]) -> Vec<(String, String)> {
        self.flagged
            .iter()
            .map(|(job, why)| (job.to_string(), why.to_string()))
            .filter(|(job, _)| jobs.contains(job))
            .collect()
    }
    fn plan_entry(&self, job: &str) -> Option<PlanEntry> {
        self.after_read.iter().find(|e| e.id == job).cloned()
    }
    fn job_history(&self) -> Vec<JobEnd> {
        self.history.clone()
    }
    fn improvement(&self) -> Improvement {
        self.improvement.clone()
    }
    fn approve(&self, proposal: &str) -> Approval {
        self.log.borrow_mut().push(format!("approve {proposal}"));
        Approval {
            job: Some(format!("job-of-{proposal}")),
            cost: 0.1,
            error: None,
        }
    }
    fn previous_rating(&self) -> Option<u8> {
        self.previous
    }
    fn read(&self, what: ReadOf<'_>) -> Read {
        let (entry, job) = match what {
            ReadOf::Queued(j) => (format!("read {j}"), j.to_string()),
            ReadOf::Retry(j) => (format!("reread {j}"), format!("{j}-retry")),
        };
        self.log.borrow_mut().push(entry);
        Read {
            job: Some(job),
            cost: 0.1,
            runnable: true,
            error: None,
            held: false,
        }
    }
    fn run(&self, job: &str) -> Run {
        let first_run = !self.log.borrow().iter().any(|l| l.starts_with("run "));
        self.log.borrow_mut().push(format!("run {job}"));
        self.ran_under
            .borrow_mut()
            .push((job.to_string(), self.build.borrow().clone()));
        if self.stop_when_running == Some(job) {
            self.stop.set(true);
        }
        if let Some((paused, why)) = self.pause_on_run
            && paused == job
        {
            self.paused_now
                .borrow_mut()
                .push((job.to_string(), why.to_string()));
        }
        if let Some((item, why)) = self.pause_on_retry
            && job == format!("{item}-retry")
        {
            self.paused_now
                .borrow_mut()
                .push((item.to_string(), why.to_string()));
        }
        if self.needs_accepting.contains(&job) {
            return Run {
                outcome: None,
                reason: "the reading changed scope".into(),
                cost: 0.0,
                needs_accepting: true,
                ..Run::default()
            };
        }
        if self.no_outcome_first && first_run {
            return Run {
                outcome: None,
                reason: "the job did not reach an outcome".into(),
                cost: 0.5,
                ..Run::default()
            };
        }
        let mut outcomes = self.outcomes.borrow_mut();
        let outcome = if outcomes.is_empty() {
            OutcomeState::Rejected
        } else {
            outcomes.remove(0)
        };
        Run {
            outcome: Some(outcome),
            reason: self
                .run_reason
                .map_or_else(|| format!("ended {}", outcome.as_str()), String::from),
            cost: self.run_cost.unwrap_or(0.5),
            job: self
                .reread_as
                .iter()
                .find(|(from, _)| *from == job)
                .map(|(_, to)| to.to_string()),
            ..Run::default()
        }
    }
    fn land(&self, job: &str) -> Landing {
        self.log.borrow_mut().push(format!("land {job}"));
        if self.stop_when_landing == Some(job) {
            self.stop.set(true);
        }
        if self.unlandable.contains(&job) {
            Landing::NotLanded("checks failed".into())
        } else {
            let hidden = self.hidden_code.contains(&job);
            if (hidden || self.unrelated.contains(&job)) && self.rebuild.is_some() {
                self.behind.set(true);
            }
            let paths = if hidden {
                vec!["README.md"]
            } else if self.unrelated.contains(&job) {
                vec!["README.md", "crates/athena-cli/src/drain.rs"]
            } else {
                vec!["README.md", "studies/demo/claims.json"]
            };
            Landing::Landed {
                changed: paths.into_iter().map(String::from).collect(),
            }
        }
    }
    fn update_branch(&self, job: &str) -> drain::Updated {
        let at = self.updates.borrow().iter().position(|(j, _)| *j == job);
        let Some(at) = at else {
            return drain::Updated::Current;
        };
        self.log.borrow_mut().push(format!("update {job}"));
        if self.stop_when_updating == Some(job) {
            self.stop.set(true);
        }
        self.updates.borrow_mut().remove(at).1
    }
    fn config_after_landing(&self) -> Option<String> {
        // Asked only after a landing, so the stub need not check that it was.
        self.config_unreadable_after_landing.map(String::from)
    }
    fn check_page(&self) -> Check {
        self.log.borrow_mut().push("check".into());
        match &self.failing_check {
            Some(why) => Check::fail(*why),
            None => Check::pass("stub"),
        }
        .costing(self.check_cost)
    }
    fn check_cap(&self) -> f64 {
        self.check_cap
    }
    fn rebuild(&self) -> Result<Rebuild, String> {
        match self.rebuild {
            None => Ok(Rebuild::NotApplicable),
            Some(Ok(())) => {
                self.log.borrow_mut().push("rebuild".into());
                if self.stale_rebuilds.get() > 0 {
                    // The script ran and installed a build, but not one that matches the checkout.
                    self.stale_rebuilds.set(self.stale_rebuilds.get() - 1);
                } else {
                    self.behind.set(false);
                    *self.build.borrow_mut() = "new".into();
                }
                Ok(Rebuild::Installed)
            }
            Some(Err(output)) => {
                self.log.borrow_mut().push("rebuild".into());
                Err(output.to_string())
            }
        }
    }
    fn build_stale(&self) -> Option<String> {
        self.behind
            .get()
            .then(|| "stale build: the installed binary is behind the checkout".to_string())
    }
    fn unmerged(&self) -> Vec<drain::Unmerged> {
        let started = !self.ran_under.borrow().is_empty();
        let log = self.log.borrow();
        self.unmerged
            .iter()
            .map(|job| (*job, false))
            .chain(
                self.late_unmerged
                    .iter()
                    .copied()
                    .filter(|(job, _)| started && !log.contains(&format!("land {job}"))),
            )
            .map(|(job, blocked)| drain::Unmerged {
                job: job.to_string(),
                title: format!("title of {job}"),
                blocked,
                also: Vec::new(),
            })
            .collect()
    }
    fn rate(&self) -> Rate {
        self.log.borrow_mut().push("rate".into());
        if let Some(count) = self.moves_head_on_rate.take() {
            self.behind.set(true);
            self.stale_rebuilds.set(count);
        }
        let mut ratings = self.ratings.borrow_mut();
        Rate {
            rating: (!ratings.is_empty()).then(|| ratings.remove(0)),
            cost: 0.2,
            error: None,
        }
    }
}

fn passing() -> RefCell<Vec<OutcomeState>> {
    RefCell::new(vec![OutcomeState::Landed; 8])
}

fn limits(budget: f64) -> Limits {
    Limits {
        budget_usd: budget,
        target_rating: 4,
        max_jobs: 10,
    }
}

fn waiting_proposal() -> Waiting {
    Waiting {
        id: "20261015-120000-wait".into(),
        title: "The brief should say the README is never deleted".into(),
        rung: "brief-requirements".into(),
    }
}

fn planned(id: &str, rung: Ladder, touches: &[&str], deps: &[&str]) -> PlanEntry {
    PlanEntry {
        goal: format!("goal of {id}"),
        rung: Some(rung),
        acceptance: vec![format!("{id} works")],
        depends_on: deps.iter().map(|d| d.to_string()).collect(),
        touches: touches.iter().map(|t| t.to_string()).collect(),
        ..PlanEntry::bare(id, &format!("title of {id}"))
    }
}

#[test]
fn items_are_worked_in_plan_order_not_oldest_first() {
    // a is oldest, c is newest; c serves a higher rung, and b needs a.
    let stub = Stub {
        items: vec!["a", "b", "c"],
        outcomes: passing(),
        ratings: RefCell::new(vec![1, 1, 1]),
        plan: vec![
            planned("a", Ladder::Implementation, &["src/a.rs"], &[]),
            planned("b", Ladder::Implementation, &["src/b.rs"], &["a"]),
            planned("c", Ladder::DesignDecisions, &["docs/c.md"], &[]),
        ],
        ..Stub::default()
    };
    let report = drain::drain(&stub, limits(9.0), &Quiet).unwrap();
    let reads: Vec<String> = stub
        .log()
        .into_iter()
        .filter(|e| e.starts_with("read "))
        .collect();
    assert_eq!(reads, ["read c", "read a", "read b"]);
    assert_eq!(report.stop, Stop::QueueEmpty);
    // c and a share no dependency and touch different paths, so they form one group; b waits for a.
    assert_eq!(
        report.plan_groups,
        [
            vec!["c".to_string(), "a".to_string()],
            vec!["b".to_string()]
        ]
    );
    let text = display::drain(&report);
    assert!(text.contains("could run in parallel"), "{text}");
}

/// Six urgent requests of a person (`u1`..`u6`), then a Steward request `s1` and a Hestia request `h1`, both
/// normal; `h1` addresses a cause recorded in `cause_jobs` distinct jobs.
fn six_urgent_with_two_of_athenas_own(cause_jobs: usize) -> Stub {
    let mut plan: Vec<PlanEntry> = (1..=6)
        .map(|n| {
            let id = format!("u{n}");
            PlanEntry {
                priority: Priority::Urgent,
                ..planned(&id, Ladder::Implementation, &[&format!("src/{id}.rs")], &[])
            }
        })
        .collect();
    for id in ["s1", "h1"] {
        plan.push(planned(
            id,
            Ladder::Implementation,
            &[&format!("src/{id}.rs")],
            &[],
        ));
    }
    let mut improvement = Improvement {
        items: vec!["s1".into(), "h1".into()],
        ..Improvement::default()
    };
    improvement.cause_jobs.insert("h1".into(), cause_jobs);
    Stub {
        items: vec!["u1", "u2", "u3", "u4", "u5", "u6", "s1", "h1"],
        outcomes: passing(),
        ratings: RefCell::new(vec![1; 8]),
        plan,
        improvement,
        ..Stub::default()
    }
}

fn run_order(stub: &Stub) -> Vec<String> {
    stub.log()
        .iter()
        .filter_map(|e| e.strip_prefix("run ").map(String::from))
        .collect()
}

#[test]
fn the_plan_text_names_each_item_that_takes_the_improvement_turn_and_each_promotion() {
    let stub = six_urgent_with_two_of_athenas_own(3);
    let report = drain::plan(&stub, 5.0, &Quiet).unwrap();
    // h1's cause is recorded in three jobs, so it is urgent and queued after the six; both of Athena's own
    // requests are moved up to the third and the sixth place.
    assert_eq!(
        report.plan.order,
        ["u1", "u2", "h1", "u3", "u4", "s1", "u5", "u6"]
    );
    let text = display::plan(&report);
    let line = |start: &str| {
        text.lines()
            .filter(|l| l.starts_with(start))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let turns = line("turn ");
    assert!(
        turns.contains("h1 · title of h1 takes the improvement turn at dispatch 3"),
        "{text}"
    );
    assert!(
        turns.contains("s1 · title of s1 takes the improvement turn at dispatch 6"),
        "{text}"
    );
    assert_eq!(turns.lines().count(), 2, "only the two turns: {text}");
    let promoted = line("promoted ");
    assert!(
        promoted
            .contains("h1 · title of h1: cause recorded in 3 jobs, raised from normal to urgent"),
        "{text}"
    );
    assert_eq!(promoted.lines().count(), 1, "{text}");
    // A cause in two jobs is not raised: the line is not printed, and the turn is still taken.
    let two = drain::plan(&six_urgent_with_two_of_athenas_own(2), 5.0, &Quiet).unwrap();
    let text = display::plan(&two);
    assert!(!text.contains("promoted"), "{text}");
    assert_eq!(text.lines().filter(|l| l.starts_with("turn ")).count(), 2);
}

#[test]
fn the_drain_dispatches_in_the_order_the_plan_showed_and_reports_the_turns_it_took() {
    let shown = drain::plan(&six_urgent_with_two_of_athenas_own(3), 5.0, &Quiet).unwrap();
    let stub = six_urgent_with_two_of_athenas_own(3);
    let report = drain::drain(&stub, limits(20.0), &Quiet).unwrap();
    assert_eq!(report.stop, Stop::QueueEmpty);
    // The run follows the printed plan, replanned after every dispatch.
    assert_eq!(run_order(&stub), shown.plan.order);
    assert!(run_order(&stub)[..3].contains(&"h1".to_string()));
    // The report names the two turns, with the dispatch each took.
    let taken: Vec<(&str, u32, bool)> = report
        .improvement_turns
        .iter()
        .map(|t| (t.job.as_str(), t.dispatch, t.moved))
        .collect();
    assert_eq!(taken, [("h1", 3, true), ("s1", 6, true)]);
    let text = display::drain(&report);
    assert!(
        text.contains("improvement h1 · title of h1 took the improvement turn at dispatch 3"),
        "{text}"
    );
    assert!(
        text.contains("improvement s1 · title of s1 took the improvement turn at dispatch 6"),
        "{text}"
    );
}

#[test]
fn with_no_improvement_request_queued_the_order_and_the_report_are_unchanged() {
    let mut stub = six_urgent_with_two_of_athenas_own(3);
    stub.improvement = Improvement::default();
    let shown = drain::plan(&stub, 5.0, &Quiet).unwrap();
    assert_eq!(
        shown.plan.order,
        ["u1", "u2", "u3", "u4", "u5", "u6", "s1", "h1"],
        "the plain order: urgent first, then by age"
    );
    let text = display::plan(&shown);
    assert!(
        !text.contains("turn ") && !text.contains("promoted"),
        "{text}"
    );
    let report = drain::drain(&stub, limits(20.0), &Quiet).unwrap();
    assert_eq!(run_order(&stub), shown.plan.order);
    assert!(report.improvement_turns.is_empty());
    assert!(!display::drain(&report).contains("improvement"));
}

#[test]
fn an_improvement_request_that_ranks_early_on_its_own_is_not_reported_as_a_turn() {
    // The Steward request is urgent and oldest: it stands first without any help, so it is no turn.
    let mut stub = six_urgent_with_two_of_athenas_own(2);
    stub.items = vec!["s1", "u1"];
    stub.plan = vec![
        PlanEntry {
            priority: Priority::Urgent,
            ..planned("s1", Ladder::Implementation, &["src/s1.rs"], &[])
        },
        PlanEntry {
            priority: Priority::Urgent,
            ..planned("u1", Ladder::Implementation, &["src/u1.rs"], &[])
        },
    ];
    stub.improvement.items = vec!["s1".into()];
    stub.ratings = RefCell::new(vec![1; 2]);
    let report = drain::drain(&stub, limits(20.0), &Quiet).unwrap();
    assert_eq!(run_order(&stub), ["s1", "u1"]);
    assert!(report.improvement_turns.is_empty());
}

#[test]
fn an_item_whose_plan_lacks_goal_rung_or_acceptance_is_not_worked_and_is_reported() {
    let mut no_goal = planned("a", Ladder::Implementation, &["a"], &[]);
    no_goal.goal.clear();
    let mut no_rung = planned("b", Ladder::Implementation, &["b"], &[]);
    no_rung.rung = None;
    let mut no_acceptance = planned("c", Ladder::Implementation, &["c"], &[]);
    no_acceptance.acceptance.clear();
    let stub = Stub {
        items: vec!["a", "b", "c", "d"],
        outcomes: passing(),
        ratings: RefCell::new(vec![1]),
        plan: vec![
            no_goal,
            no_rung,
            no_acceptance,
            planned("d", Ladder::Implementation, &["d"], &[]),
        ],
        ..Stub::default()
    };
    let report = drain::drain(&stub, limits(9.0), &Quiet).unwrap();
    // The pass reads the three underspecified items (the stub's readings add nothing), then d is worked.
    assert_eq!(
        stub.log(),
        [
            "read a", "read b", "read c", "read d", "run d", "land d", "rate"
        ]
    );
    let refused: Vec<(String, Vec<String>)> = report
        .refused
        .iter()
        .map(|r| (r.id.clone(), r.missing.clone()))
        .collect();
    assert_eq!(
        refused,
        [
            ("a".to_string(), vec!["goal".to_string()]),
            ("b".to_string(), vec!["ladder rung".to_string()]),
            ("c".to_string(), vec!["acceptance".to_string()]),
        ]
    );
    let queued: Vec<&str> = report.queued.iter().map(|i| i.job.as_str()).collect();
    assert_eq!(queued, ["a", "b", "c"], "they stay queued");
    let text = display::drain(&report);
    assert!(text.contains("the plan lacks acceptance"), "{text}");
}

/// What planning finds in an unread "make it better": a goal and nothing else.
fn vague(id: &str) -> PlanEntry {
    PlanEntry {
        goal: "make it better".into(),
        ..PlanEntry::bare(id, "make it better")
    }
}

#[test]
fn an_unread_vague_request_is_read_by_the_pass_then_refused_with_a_reason_and_the_specified_one_runs()
 {
    let stub = Stub {
        items: vec!["vague", "spec"],
        outcomes: passing(),
        ratings: RefCell::new(vec![1]),
        plan: vec![
            vague("vague"),
            planned("spec", Ladder::Implementation, &["src/a.rs"], &[]),
        ],
        // The reading adds nothing to the vague request.
        after_read: vec![vague("vague")],
        ..Stub::default()
    };
    let report = drain::drain(&stub, limits(9.0), &Quiet).unwrap();
    // The vague item was read (not refused merely for being unread) and never run; the specified one ran.
    assert_eq!(
        stub.log(),
        ["read vague", "read spec", "run spec", "land spec", "rate"]
    );
    assert_eq!(report.refused.len(), 1);
    assert_eq!(report.refused[0].id, "vague");
    assert_eq!(report.refused[0].missing, ["ladder rung", "acceptance"]);
    assert!(report.refused[0].reason.contains("acceptance"));
    assert_eq!(report.jobs.len(), 1);
    assert_eq!(report.jobs[0].item, "spec");
    assert_eq!(report.landed, 1);
    let text = display::drain(&report);
    assert!(text.contains("refused     vague"), "{text}");
    assert!(text.contains("is not worked"), "{text}");
}

#[test]
fn an_unread_but_specifiable_request_is_read_once_and_then_runs() {
    let stub = Stub {
        items: vec!["x"],
        outcomes: passing(),
        ratings: RefCell::new(vec![1]),
        plan: vec![vague("x")],
        // Its reading supplies the goal, the rung and the acceptance.
        after_read: vec![planned("x", Ladder::Implementation, &["src/x.rs"], &[])],
        ..Stub::default()
    };
    let report = drain::drain(&stub, limits(9.0), &Quiet).unwrap();
    assert_eq!(
        stub.log(),
        ["read x", "run x", "land x", "rate"],
        "read by the pass, run without a second reading"
    );
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert_eq!(report.landed, 1);
    // The pass's reading is charged to the job: 0.1 read + 0.5 run.
    assert!((report.jobs[0].cost_usd - 0.6).abs() < 1e-9);
}

#[test]
fn the_pass_reads_only_within_the_budget() {
    let stub = Stub {
        items: vec!["vague"],
        plan: vec![vague("vague")],
        ..Stub::default()
    };
    // A budget of 0 is spent before the first call: nothing is read.
    let report = drain::drain(&stub, limits(0.0), &Quiet).unwrap();
    assert!(stub.log().is_empty(), "{:?}", stub.log());
    assert_eq!(report.refused.len(), 1);
    assert!(report.notes.iter().any(|n| n.contains("no room")));
    // With money left the read (cap 0.2) is made, though a read plus a run (cap 1.0) is more than 1.0.
    let stub = Stub {
        items: vec!["vague"],
        plan: vec![vague("vague")],
        ..Stub::default()
    };
    drain::drain(&stub, limits(1.0), &Quiet).unwrap();
    assert_eq!(stub.log().first().map(String::as_str), Some("read vague"));
}

#[test]
fn plan_prints_order_groups_details_and_flagged_items_and_says_so_when_nothing_is_open() {
    let mut a = planned("a", Ladder::Implementation, &["src/a.rs"], &[]);
    a.open_questions = vec!["the touched path src/a.rs does not exist at the base commit".into()];
    let mut urgent = planned("urgent", Ladder::Implementation, &["src/u.rs"], &[]);
    urgent.priority = athena_core::plan::Priority::High;
    let stub = Stub {
        items: vec!["a", "b", "vague", "urgent"],
        plan: vec![
            a,
            planned("b", Ladder::DesignDecisions, &["docs/b.md"], &["a"]),
            vague("vague"),
            urgent,
        ],
        ..Stub::default()
    };
    let report = drain::plan(&stub, 5.0, &Quiet).unwrap();
    assert_eq!(report.plan.order, ["urgent", "a", "b"]);
    assert_eq!(
        stub.log(),
        ["read vague"],
        "only the underspecified one is read"
    );
    let text = display::plan(&report);
    for needle in [
        "order       urgent → a → b",
        "group 1     urgent, a",
        "group 2     b",
        "priority    high",
        "priority    normal",
        "goal        goal of a",
        "rung        implementation",
        "acceptance  a works",
        "questions   the touched path src/a.rs does not exist",
        "depends on  a",
        "touches     docs/b.md",
        "flagged     vague · make it better lacks ladder rung, acceptance",
    ] {
        assert!(text.contains(needle), "{needle}\n{text}");
    }
    let none = drain::plan(&Stub::default(), 5.0, &Quiet).unwrap();
    assert!(display::plan(&none).contains("nothing is open"));
    // With no budget nothing is read; the unread item is flagged all the same.
    let unread = Stub {
        items: vec!["vague"],
        plan: vec![vague("vague")],
        ..Stub::default()
    };
    let report = drain::plan(&unread, 0.0, &Quiet).unwrap();
    assert!(unread.log().is_empty());
    assert_eq!(report.plan.refused.len(), 1);
}

/// What `pause_refusal` says for a paused line: the line, the signal, how to lift it and the pause file.
fn pause_text(line: &str) -> &'static str {
    let text = format!(
        "line {line} is paused (T4): two rejections of one criterion. To lift it: narrow the request. \
         The pause is the file /state/scope/{line}.pause.json"
    );
    Box::leak(text.into_boxed_str())
}

/// What `flag_note` says for a flagged line: the line, the signals and the reason.
fn flag_text(line: &str) -> &'static str {
    let text = format!(
        "line {line} is flagged (T1, T3, T5): attempt 3 of the line, spend over the forecast, 61 minutes \
         of agent time with no accepted candidate"
    );
    Box::leak(text.into_boxed_str())
}

/// A Ui that keeps each line with the number of runs the stub had started when it was printed.
struct Stamped<'a> {
    stub: &'a Stub,
    lines: RefCell<Vec<(usize, String)>>,
}

impl<'a> Stamped<'a> {
    fn new(stub: &'a Stub) -> Stamped<'a> {
        Stamped {
            stub,
            lines: RefCell::new(Vec::new()),
        }
    }

    /// The lines that name `line` and say how to lift its pause, with the runs started before each.
    fn lift_lines(&self, line: &str) -> Vec<(usize, String)> {
        self.lines
            .borrow()
            .iter()
            .filter(|(_, l)| l.contains(&format!("line {line} is paused")) && l.contains("lift"))
            .cloned()
            .collect()
    }
}

impl athena_core::Ui for Stamped<'_> {
    fn line(&self, text: &str) {
        let runs = self
            .stub
            .log()
            .iter()
            .filter(|l| l.starts_with("run "))
            .count();
        self.lines.borrow_mut().push((runs, text.to_string()));
    }
}

/// How many lines of `text` name the paused `line` and say how to lift the pause.
fn lift_mentions(text: &str, line: &str) -> usize {
    text.lines()
        .filter(|l| l.contains(&format!("line {line} is paused")) && l.contains("lift"))
        .count()
}

#[test]
fn drain_passes_over_an_item_on_a_paused_line_unread_with_one_line_and_runs_the_next_item() {
    let stub = Stub {
        items: vec!["a", "b"],
        outcomes: passing(),
        ratings: RefCell::new(vec![1]),
        plan: vec![
            planned("a", Ladder::Implementation, &["src/a.rs"], &[]),
            planned("b", Ladder::Implementation, &["src/b.rs"], &[]),
        ],
        paused: vec![("a", pause_text("a"))],
        ..Stub::default()
    };
    let ui = Stamped::new(&stub);
    let report = drain::drain(&stub, limits(9.0), &ui).unwrap();
    // The paused item was neither read nor run; the ordinary one ran and landed.
    assert_eq!(stub.log(), ["read b", "run b", "land b", "rate"]);
    assert_eq!(report.stop, Stop::QueueEmpty);
    assert_eq!(report.landed, 1);
    assert!(
        report.jobs.iter().all(|j| j.item == "b"),
        "{:?}",
        report.jobs
    );
    // The reason is printed once: as a line of the run, before anything else ran, and nowhere else.
    let text = display::drain(&report);
    let printed = ui.lift_lines("a");
    assert_eq!(printed.len(), 1, "{printed:?}");
    assert_eq!(lift_mentions(&text, "a"), 0, "{text}");
    let (runs_before, line) = &printed[0];
    assert_eq!(*runs_before, 0, "printed before the next item ran");
    assert!(
        line.starts_with("plan       a passed over: line a is paused"),
        "{line}"
    );
    assert!(line.contains("To lift it: narrow the request"), "{line}");
    assert!(line.contains("a.pause.json"), "{line}");
    assert!(
        report.notes.iter().all(|n| !n.contains("item a ")),
        "{:?}",
        report.notes
    );
    assert!(report.refused.iter().all(|r| r.id != "a"));
    let queued: Vec<&str> = report.queued.iter().map(|i| i.job.as_str()).collect();
    assert_eq!(queued, ["a"], "it stays queued");
}

#[test]
fn drain_does_not_stop_for_items_of_a_paused_line_and_works_the_next_item() {
    // Three queued items of one paused line, the second waiting on the first, then an ordinary item.
    let stub = Stub {
        items: vec!["a1", "a2", "a3", "c"],
        outcomes: passing(),
        ratings: RefCell::new(vec![1]),
        plan: vec![
            planned("a1", Ladder::Implementation, &["src/a1.rs"], &[]),
            planned("a2", Ladder::Implementation, &["src/a2.rs"], &["a1"]),
            planned("a3", Ladder::Implementation, &["src/a3.rs"], &[]),
            planned("c", Ladder::Implementation, &["src/c.rs"], &[]),
        ],
        paused: vec![
            ("a1", pause_text("a1")),
            ("a2", pause_text("a1")),
            ("a3", pause_text("a1")),
        ],
        ..Stub::default()
    };
    let ui = Stamped::new(&stub);
    let report = drain::drain(&stub, limits(9.0), &ui).unwrap();
    assert_eq!(stub.log(), ["read c", "run c", "land c", "rate"]);
    assert_eq!(report.stop, Stop::QueueEmpty);
    assert_eq!(report.landed, 1);
    for item in ["a1", "a2", "a3"] {
        let lines = ui.lines.borrow();
        let own: Vec<_> = lines
            .iter()
            .filter(|(_, l)| l.starts_with(&format!("plan       {item} passed over:")))
            .collect();
        assert_eq!(own.len(), 1, "{item}: {lines:?}");
        assert_eq!(own[0].0, 0, "{item} is passed over before anything runs");
    }
}

#[test]
fn drain_passes_over_an_item_whose_line_is_paused_by_its_own_failed_attempt_without_a_second_attempt()
 {
    // x is rejected once and the scope guard then pauses its line: the retry is not made and not counted.
    let stub = Stub {
        items: vec!["x", "c"],
        outcomes: RefCell::new(vec![
            OutcomeState::Rejected,
            OutcomeState::Landed,
            OutcomeState::Landed,
        ]),
        ratings: RefCell::new(vec![1]),
        pause_on_run: Some(("x", pause_text("x"))),
        ..Stub::default()
    };
    let ui = Stamped::new(&stub);
    let report = drain::drain(&stub, limits(9.0), &ui).unwrap();
    assert_eq!(
        stub.log(),
        ["read x", "run x", "read c", "run c", "land c", "rate"],
        "x is not read again or run again"
    );
    assert_eq!(report.stop, Stop::QueueEmpty);
    assert_eq!(report.landed, 1);
    let printed = ui.lift_lines("x");
    assert_eq!(printed.len(), 1, "{printed:?}");
    assert!(
        printed[0].1.starts_with("plan       x passed over:"),
        "{printed:?}"
    );
}

#[test]
fn drain_passes_over_an_item_whose_second_failure_pauses_its_line_and_runs_the_next_item() {
    // a is rejected twice; the second failure is what pauses its line. That is the scope guard's pause, not a double failure.
    let stub = Stub {
        items: vec!["a", "b"],
        outcomes: RefCell::new(vec![
            OutcomeState::Rejected,
            OutcomeState::Rejected,
            OutcomeState::Landed,
        ]),
        ratings: RefCell::new(vec![1]),
        plan: vec![
            planned("a", Ladder::Implementation, &["src/a.rs"], &[]),
            planned("b", Ladder::Implementation, &["src/b.rs"], &[]),
        ],
        pause_on_retry: Some(("a", pause_text("a"))),
        ..Stub::default()
    };
    let ui = Stamped::new(&stub);
    let report = drain::drain(&stub, limits(9.0), &ui).unwrap();
    assert_eq!(
        stub.log(),
        [
            "read a",
            "run a",
            "reread a",
            "run a-retry",
            "read b",
            "run b",
            "land b",
            "rate"
        ]
    );
    assert_eq!(report.stop, Stop::QueueEmpty);
    assert_eq!(report.landed, 1);
    assert_eq!(report.jobs.iter().filter(|j| j.item == "a").count(), 2);
    // The item is recorded, once, with the pause reason: after its two runs and before b ran.
    let text = display::drain(&report);
    let printed = ui.lift_lines("a");
    assert_eq!(printed.len(), 1, "{printed:?}");
    assert_eq!(lift_mentions(&text, "a"), 0, "{text}");
    let (runs_before, line) = &printed[0];
    assert_eq!(*runs_before, 2, "printed after a's two runs, before b ran");
    assert!(
        line.starts_with("plan       a passed over: line a is paused"),
        "{line}"
    );
    assert!(line.contains("To lift it: narrow the request"), "{line}");
}

#[test]
fn drain_passes_over_an_item_whose_second_failure_pauses_its_line_and_holds_back_what_depends_on_it()
 {
    let stub = Stub {
        items: vec!["a", "b", "c"],
        outcomes: RefCell::new(vec![
            OutcomeState::Rejected,
            OutcomeState::Rejected,
            OutcomeState::Landed,
        ]),
        ratings: RefCell::new(vec![1]),
        plan: vec![
            planned("a", Ladder::Implementation, &["src/a.rs"], &[]),
            planned("b", Ladder::Implementation, &["src/b.rs"], &[]),
            planned("c", Ladder::Implementation, &["src/c.rs"], &["a"]),
        ],
        pause_on_retry: Some(("a", pause_text("a"))),
        ..Stub::default()
    };
    let ui = Stamped::new(&stub);
    let report = drain::drain(&stub, limits(9.0), &ui).unwrap();
    // c waits on a, which is passed over: c is neither read nor run.
    assert_eq!(
        stub.log(),
        [
            "read a",
            "run a",
            "reread a",
            "run a-retry",
            "read b",
            "run b",
            "land b",
            "rate"
        ]
    );
    assert_eq!(report.landed, 1);
    let lines = ui.lines.borrow();
    let c: Vec<_> = lines
        .iter()
        .filter(|(_, l)| l.starts_with("plan       c passed over:"))
        .collect();
    assert_eq!(c.len(), 1, "{lines:?}");
    assert!(
        c[0].1
            .contains("depends on a, which is held back: its line is paused"),
        "{c:?}"
    );
}

#[test]
fn drain_passes_over_an_item_that_fails_twice_on_a_flagged_line_and_runs_the_next_item() {
    // a is rejected twice on a line that is flagged (T1, T3, T5) and not paused: the incident of
    // item 20261103-193428-df2m. The flag still dispatches, so a gets both attempts; then the batch goes on.
    let stub = Stub {
        items: vec!["a", "b"],
        outcomes: RefCell::new(vec![
            OutcomeState::Rejected,
            OutcomeState::Rejected,
            OutcomeState::Landed,
        ]),
        ratings: RefCell::new(vec![1]),
        plan: vec![
            planned("a", Ladder::Implementation, &["src/a.rs"], &[]),
            planned("b", Ladder::Implementation, &["src/b.rs"], &[]),
        ],
        flagged: vec![("a", flag_text("a"))],
        ..Stub::default()
    };
    let ui = Stamped::new(&stub);
    let report = drain::drain(&stub, limits(9.0), &ui).unwrap();
    assert_eq!(
        stub.log(),
        [
            "read a",
            "run a",
            "reread a",
            "run a-retry",
            "read b",
            "run b",
            "land b",
            "rate"
        ],
        "a is tried twice, then b runs"
    );
    assert_eq!(report.stop, Stop::QueueEmpty);
    assert_eq!(report.landed, 1);
    let b: Vec<_> = report.jobs.iter().filter(|j| j.item == "b").collect();
    assert_eq!(b.len(), 1, "{:?}", report.jobs);
    assert_eq!(b[0].outcome, "passed");
    assert_eq!(b[0].landing, "landed");
    assert_eq!(report.jobs.iter().filter(|j| j.item == "a").count(), 2);

    // The item is named once, with the flag reason, after its two runs and before b ran.
    let printed: Vec<(usize, String)> = ui
        .lines
        .borrow()
        .iter()
        .filter(|(_, l)| l.starts_with("plan       a passed over:"))
        .cloned()
        .collect();
    assert_eq!(printed.len(), 1, "{printed:?}");
    let (runs_before, line) = &printed[0];
    assert_eq!(*runs_before, 2, "printed after a's two runs, before b ran");
    assert!(
        line.starts_with("plan       a passed over: line a is flagged (T1, T3, T5)"),
        "{line}"
    );
    assert!(line.contains("no accepted candidate"), "{line}");

    // The summary does not count a as the failed item that stopped the run.
    let text = display::drain(&report);
    assert!(!text.contains("repeated failure"), "{text}");
    assert!(!text.contains("failed twice"), "{text}");
    let queued: Vec<&str> = report.queued.iter().map(|i| i.job.as_str()).collect();
    assert_eq!(queued, ["a"], "it stays queued");
}

#[test]
fn an_item_that_fails_twice_on_an_unflagged_unpaused_line_is_passed_over_and_the_next_item_runs() {
    // a fails twice on a line with no flag and no pause. The scope guard and Hestia judge a; the batch does
    // not stop. b runs and lands. (On 4 Nov a batch with $43 and 3 job slots left stopped at such an item.)
    let stub = Stub {
        items: vec!["a", "b"],
        outcomes: RefCell::new(vec![
            OutcomeState::Rejected,
            OutcomeState::Rejected,
            OutcomeState::Landed,
        ]),
        ratings: RefCell::new(vec![1]),
        plan: vec![
            planned("a", Ladder::Implementation, &["src/a.rs"], &[]),
            planned("b", Ladder::Implementation, &["src/b.rs"], &[]),
        ],
        ..Stub::default()
    };
    let ui = Stamped::new(&stub);
    let report = drain::drain(&stub, limits(9.0), &ui).unwrap();
    assert_eq!(
        stub.log(),
        [
            "read a",
            "run a",
            "reread a",
            "run a-retry",
            "read b",
            "run b",
            "land b",
            "rate"
        ],
        "a is tried twice, then b runs"
    );
    // No stop names a; the run ends because the queue is empty.
    assert_eq!(report.stop, Stop::QueueEmpty);
    assert_eq!(report.landed, 1);
    assert_eq!(report.jobs.iter().filter(|j| j.item == "a").count(), 2);
    let b: Vec<_> = report.jobs.iter().filter(|j| j.item == "b").collect();
    assert_eq!(b.len(), 1, "{:?}", report.jobs);
    assert_eq!(b[0].outcome, "passed");
    assert_eq!(b[0].landing, "landed");

    // a is recorded once as passed over, with a reason, after its two runs and before b ran.
    let printed: Vec<(usize, String)> = ui
        .lines
        .borrow()
        .iter()
        .filter(|(_, l)| l.starts_with("plan       a passed over:"))
        .cloned()
        .collect();
    assert_eq!(printed.len(), 1, "{printed:?}");
    let (runs_before, line) = &printed[0];
    assert_eq!(*runs_before, 2, "printed after a's two runs, before b ran");
    assert_eq!(
        line,
        "plan       a passed over: failed twice; left for the scope guard and Hestia: ended rejected"
    );

    // The summary names no item-level stop.
    let text = display::drain(&report);
    assert!(!text.contains("repeated failure"), "{text}");
    assert!(text.contains("stopped     queue empty"), "{text}");
}

#[test]
fn an_unflagged_item_that_fails_twice_is_passed_over_when_another_item_is_flagged() {
    // a fails twice on a line with no flag and no pause; only b's line is flagged. a is passed over with the
    // double-failure reason, and b, tried twice as well, is passed over with its flag reason.
    let stub = Stub {
        items: vec!["a", "b"],
        ratings: RefCell::new(vec![5]),
        flagged: vec![("b", flag_text("b"))],
        ..Stub::default()
    };
    let ui = Stamped::new(&stub);
    let report = drain::drain(&stub, limits(5.0), &ui).unwrap();
    assert_eq!(
        stub.log(),
        [
            "read a",
            "run a",
            "reread a",
            "run a-retry",
            "read b",
            "run b",
            "reread b",
            "run b-retry"
        ],
        "b runs after a's second failure"
    );
    assert_eq!(report.stop, Stop::QueueEmpty);
    let lines: Vec<String> = ui
        .lines
        .borrow()
        .iter()
        .map(|(_, l)| l.clone())
        .filter(|l| l.contains(" passed over: "))
        .collect();
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(
        lines[0].starts_with(
            "plan       a passed over: failed twice; left for the scope guard and Hestia"
        ),
        "{lines:?}"
    );
    assert!(
        lines[1].starts_with("plan       b passed over: line b is flagged"),
        "{lines:?}"
    );
}

#[test]
fn an_item_whose_producer_login_expired_twice_stops_the_batch_and_the_next_item_does_not_run() {
    // The expired login is not about item a: b would fail the same way, so the run ends. a is still
    // recorded as passed over, with the reason on its job line.
    let stub = Stub {
        items: vec!["a", "b"],
        outcomes: RefCell::new(vec![OutcomeState::Failed, OutcomeState::Failed]),
        run_reason: Some("environment: producer login expired: API Error: 401"),
        ratings: RefCell::new(vec![5]),
        ..Stub::default()
    };
    let ui = Stamped::new(&stub);
    let report = drain::drain(&stub, limits(5.0), &ui).unwrap();
    assert_eq!(
        stub.log(),
        ["read a", "run a", "reread a", "run a-retry"],
        "b is not started"
    );
    assert_eq!(report.stop, Stop::Environment);
    let lines: Vec<String> = ui
        .lines
        .borrow()
        .iter()
        .map(|(_, l)| l.clone())
        .filter(|l| l.starts_with("plan       a passed over:"))
        .collect();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("producer login expired"), "{lines:?}");
    let text = display::drain(&report);
    assert!(text.contains("stopped     environment: "), "{text}");
    assert!(!text.contains("repeated failure"), "{text}");
}

#[test]
fn low_disk_failing_an_item_twice_also_stops_the_batch() {
    let stub = Stub {
        items: vec!["a", "b"],
        outcomes: RefCell::new(vec![OutcomeState::Failed, OutcomeState::Failed]),
        run_reason: Some("environment: low disk"),
        ..Stub::default()
    };
    let report = drain::drain(&stub, limits(5.0), &Stamped::new(&stub)).unwrap();
    assert_eq!(report.stop, Stop::Environment);
    assert!(!stub.log().iter().any(|l| l == "read b"));
}

/// A run whose item `a` fails twice for `reason` (so the run ends with [`Stop::Environment`]) while the
/// given verified jobs' pull requests turn green. `outcomes` follow the two failed runs, for the retry of a
/// blocked job.
fn environment_stopped(
    reason: &'static str,
    late_unmerged: Vec<(&'static str, bool)>,
    after: Vec<OutcomeState>,
) -> Stub {
    let mut outcomes = vec![OutcomeState::Failed, OutcomeState::Failed];
    outcomes.extend(after);
    Stub {
        items: vec!["a", "b"],
        outcomes: RefCell::new(outcomes),
        run_reason: Some(reason),
        late_unmerged,
        ratings: RefCell::new(vec![5]),
        ..Stub::default()
    }
}

#[test]
fn env_stop_sweep_lands_a_green_pull_request_after_a_low_disk_stop() {
    // Root cause: the end sweep returned at its first line because the run's stop reason was environment,
    // so a verified job's green pull request stayed unmerged exactly when a run ended early.
    let stub = environment_stopped("environment: low disk", vec![("j-green", false)], vec![]);
    let ui = Stamped::new(&stub);
    let report = drain::drain(&stub, limits(5.0), &ui).unwrap();
    assert_eq!(
        stub.log(),
        ["read a", "run a", "reread a", "run a-retry", "land j-green"],
        "b is not started, and the landing is not rated"
    );
    assert_eq!(report.stop, Stop::Environment);
    assert_eq!(report.landed, 1);
    let line = report.jobs.iter().find(|l| l.job == "j-green").unwrap();
    assert_eq!(line.landing, "landed");
    assert!(
        report.notes.iter().any(|n| n.contains("j-green")),
        "{:?}",
        report.notes
    );
    assert!(display::drain(&report).contains("j-green"));
}

#[test]
fn env_stop_sweep_lands_a_green_pull_request_after_an_expired_login_stop() {
    // Another environment cause and another job: the gate is the stop reason class, not one job or cause.
    let stub = Stub {
        items: vec!["c"],
        ..environment_stopped(
            "environment: producer login expired: API Error: 401",
            vec![("j-other", false)],
            vec![],
        )
    };
    let report = drain::drain(&stub, limits(5.0), &Stamped::new(&stub)).unwrap();
    let log = stub.log();
    assert!(log.contains(&"land j-other".to_string()), "{log:?}");
    assert!(!log.contains(&"rate".to_string()), "{log:?}");
    assert_eq!(report.stop, Stop::Environment);
    assert_eq!(report.landed, 1);
    let line = report.jobs.iter().find(|l| l.job == "j-other").unwrap();
    assert_eq!(line.landing, "landed");
}

#[test]
fn env_stop_sweep_after_a_requested_stop_lands_nothing() {
    let stub = Stub {
        items: vec!["a", "b", "c"],
        outcomes: passing(),
        ratings: RefCell::new(vec![1, 1, 1]),
        stop_when_running: Some("a"),
        late_unmerged: vec![("j-late", false)],
        ..Stub::default()
    };
    let report = drain::drain(&stub, limits(5.0), &Quiet).unwrap();
    assert_eq!(stub.log(), ["read a", "run a", "land a", "rate"]);
    assert_eq!(report.stop, Stop::Requested);
    assert_eq!(report.landed, 1);
}

#[test]
fn env_stop_sweep_retries_a_blocked_job_under_an_environment_stop() {
    // A blocked job's retry makes no model call, so it runs after an environment stop as after any other:
    // one whose retry lands is landed, one whose retry does not is a note with its job id.
    let stub = environment_stopped(
        "environment: low disk",
        vec![
            ("j-blocked-ok", true),
            ("j-blocked-bad", true),
            ("j-green", false),
        ],
        vec![OutcomeState::Landed, OutcomeState::Rejected],
    );
    let report = drain::drain(&stub, limits(5.0), &Stamped::new(&stub)).unwrap();
    assert_eq!(
        stub.log(),
        [
            "read a",
            "run a",
            "reread a",
            "run a-retry",
            "run j-blocked-ok",
            "land j-blocked-ok",
            "run j-blocked-bad",
            "land j-green"
        ]
    );
    assert_eq!(report.landed, 2);
    assert_eq!(report.stop, Stop::Environment);
    assert!(
        report
            .notes
            .iter()
            .any(|n| n.contains("j-blocked-bad") && n.contains("blocked")),
        "{:?}",
        report.notes
    );
}

#[test]
fn env_stop_sweep_a_stop_asked_for_during_the_sweep_ends_it_after_an_environment_stop() {
    // `set_stop` keeps the first reason, so the request cannot be recorded behind the environment stop: the
    // sweep itself must end at it.
    let stub = Stub {
        stop_when_landing: Some("j-first"),
        ..environment_stopped(
            "environment: low disk",
            vec![("j-first", false), ("j-second", false)],
            vec![],
        )
    };
    let report = drain::drain(&stub, limits(5.0), &Quiet).unwrap();
    let log = stub.log();
    assert!(log.contains(&"land j-first".to_string()), "{log:?}");
    assert!(!log.contains(&"land j-second".to_string()), "{log:?}");
    assert_eq!(report.landed, 1);
    assert_eq!(report.stop, Stop::Environment);
}

/// A moved branch for the stub's update step: the candidate changed `src/a.rs` and main gained `src/other.rs`.
fn moved() -> drain::Updated {
    drain::Updated::Moved {
        candidate: vec!["src/a.rs".into()],
        touched: vec!["src/other.rs".into()],
    }
}

#[test]
fn env_stop_sweep_an_update_runs_after_an_environment_stop_and_the_job_then_lands() {
    // A green pull request that is behind main is updated and then landed by the sweep that follows an
    // environment stop, and the update is counted as a rebase (disjoint from the candidate: no re-check).
    let stub = Stub {
        updates: RefCell::new(vec![("j-green", moved())]),
        ..environment_stopped("environment: low disk", vec![("j-green", false)], vec![])
    };
    let report = drain::drain(&stub, limits(5.0), &Quiet).unwrap();
    assert_eq!(
        stub.log(),
        [
            "read a",
            "run a",
            "reread a",
            "run a-retry",
            "update j-green",
            "land j-green"
        ]
    );
    assert_eq!(report.stop, Stop::Environment);
    assert_eq!(report.landed, 1);
    assert_eq!(
        report.rebases,
        drain::RebaseTally {
            total: 1,
            rechecked: 0
        }
    );
}

#[test]
fn env_stop_sweep_an_update_is_not_asked_after_a_requested_stop() {
    let stub = Stub {
        items: vec!["a", "b", "c"],
        outcomes: passing(),
        ratings: RefCell::new(vec![1, 1, 1]),
        stop_when_running: Some("a"),
        late_unmerged: vec![("j-late", false)],
        updates: RefCell::new(vec![("j-late", moved())]),
        ..Stub::default()
    };
    let report = drain::drain(&stub, limits(5.0), &Quiet).unwrap();
    assert_eq!(stub.log(), ["read a", "run a", "land a", "rate"]);
    assert_eq!(report.stop, Stop::Requested);
}

#[test]
fn env_stop_sweep_a_stop_asked_for_during_an_update_lands_that_job_and_updates_no_later_one() {
    let stub = Stub {
        stop_when_updating: Some("j-first"),
        updates: RefCell::new(vec![("j-first", moved()), ("j-second", moved())]),
        ..environment_stopped(
            "environment: low disk",
            vec![("j-first", false), ("j-second", false)],
            vec![],
        )
    };
    let report = drain::drain(&stub, limits(5.0), &Quiet).unwrap();
    let log = stub.log();
    assert!(log.contains(&"update j-first".to_string()), "{log:?}");
    assert!(log.contains(&"land j-first".to_string()), "{log:?}");
    assert!(!log.contains(&"update j-second".to_string()), "{log:?}");
    assert!(!log.contains(&"land j-second".to_string()), "{log:?}");
    assert_eq!(report.landed, 1);
    assert_eq!(report.stop, Stop::Environment);
}

#[test]
fn env_stop_sweep_an_update_the_host_refuses_leaves_the_job_unlanded_with_a_note_and_no_failure() {
    let stub = Stub {
        updates: RefCell::new(vec![(
            "j-late",
            drain::Updated::Refused("403 Resource not accessible".into()),
        )]),
        ..environment_stopped("environment: low disk", vec![("j-late", false)], vec![])
    };
    let report = drain::drain(&stub, limits(5.0), &Quiet).unwrap();
    let log = stub.log();
    assert!(log.contains(&"update j-late".to_string()), "{log:?}");
    assert!(!log.contains(&"land j-late".to_string()), "{log:?}");
    assert_eq!(report.landed, 0);
    assert_eq!(report.stop, Stop::Environment);
    assert!(
        report
            .notes
            .iter()
            .any(|n| n.contains("j-late") && n.contains("403 Resource not accessible")),
        "{:?}",
        report.notes
    );
    let line = report.jobs.iter().find(|l| l.job == "j-late").unwrap();
    assert!(
        line.landing
            .starts_with("not landed: the pull request's branch could not be updated"),
        "{}",
        line.landing
    );
}

#[test]
fn env_stop_sweep_ends_at_an_unreadable_landed_config() {
    let stub = Stub {
        config_unreadable_after_landing: Some("unknown field"),
        ..environment_stopped(
            "environment: low disk",
            vec![("j-first", false), ("j-second", false)],
            vec![],
        )
    };
    let report = drain::drain(&stub, limits(5.0), &Quiet).unwrap();
    let log = stub.log();
    assert!(log.contains(&"land j-first".to_string()), "{log:?}");
    assert!(!log.contains(&"land j-second".to_string()), "{log:?}");
    assert_eq!(report.landed, 1);
    assert_eq!(report.stop, Stop::NeedsReinstall);
}

#[test]
fn env_stop_sweep_a_landing_is_not_rated_but_is_rebuilt_when_due() {
    let stub = |rebuild| Stub {
        unrelated: vec!["j-core"],
        rebuild: Some(rebuild),
        ..Stub {
            build: RefCell::new("old".into()),
            ..environment_stopped("environment: low disk", vec![("j-core", false)], vec![])
        }
    };
    let ok = stub(Ok(()));
    let report = drain::drain(&ok, limits(5.0), &Quiet).unwrap();
    assert_eq!(rebuilds(&ok), 1, "{:?}", ok.log());
    assert!(!ok.log().contains(&"rate".to_string()), "{:?}", ok.log());
    assert_eq!(report.landed, 1);
    assert_eq!(report.stop, Stop::Environment);

    // A rebuild that fails replaces the environment stop with its own, and carries the build output.
    let failing = stub(Err("no space left on device"));
    let report = drain::drain(&failing, limits(5.0), &Quiet).unwrap();
    assert_eq!(rebuilds(&failing), 1);
    assert_eq!(report.stop, Stop::RebuildFailed);
    assert!(
        report
            .rebuild_output
            .as_deref()
            .is_some_and(|o| o.contains("no space left on device")),
        "{:?}",
        report.rebuild_output
    );
}

#[test]
fn a_usage_limit_reply_stops_the_drain_at_once_with_its_reset_time() {
    // The reason is what the core writes for the driver's reply, so the drain reads the real text.
    let cases = [
        (
            "success: You've hit your weekly limit · resets Nov 12, 3pm",
            "usage limit reached; it resets Nov 12, 3pm",
        ),
        (
            "success: You've hit your session limit · resets 9pm (UTC)",
            "usage limit reached; it resets 9pm (UTC)",
        ),
        (
            "success: You've hit your weekly limit",
            "usage limit reached; the reply gave no reset time",
        ),
        (
            "success: API Error: 429 slow down",
            "usage limit reached; the reply gave no reset time",
        ),
    ];
    for (detail, note) in cases {
        let reason: &'static str =
            Box::leak(athena_core::disk::producer_stop_reason(detail).into_boxed_str());
        let stub = Stub {
            items: vec!["a", "b"],
            outcomes: RefCell::new(vec![OutcomeState::Failed, OutcomeState::Failed]),
            run_reason: Some(reason),
            ..Stub::default()
        };
        let report = drain::drain(&stub, limits(5.0), &Stamped::new(&stub)).unwrap();
        assert_eq!(report.stop, Stop::UsageLimit, "{detail}");
        // The first job ends the run: no second attempt of a, and b is never read.
        assert_eq!(stub.log(), ["read a", "run a"], "{detail}");
        let text = display::drain(&report);
        assert!(text.contains("stopped     usage limit: "), "{text}");
        assert!(text.contains(note), "{text}");
    }
}

#[test]
fn a_failed_job_that_is_not_a_usage_limit_does_not_stop_the_drain_as_one() {
    // A model's own prose about the limit, under another subtype, is a failure of the work.
    let reason: &'static str = Box::leak(
        athena_core::disk::producer_stop_reason(
            "error_max_turns: You've hit your weekly limit · resets Nov 12, 3pm",
        )
        .into_boxed_str(),
    );
    let stub = Stub {
        items: vec!["a", "b"],
        outcomes: RefCell::new(vec![OutcomeState::Failed; 4]),
        run_reason: Some(reason),
        ..Stub::default()
    };
    let report = drain::drain(&stub, limits(9.0), &Stamped::new(&stub)).unwrap();
    assert_eq!(report.stop, Stop::QueueEmpty);
    assert!(stub.log().iter().any(|l| l == "run b-retry"));
}

#[test]
fn a_check_timeout_or_a_work_failure_failing_an_item_twice_does_not_stop_the_batch() {
    // Only a cause that every later item would share (login, usage limit, disk) ends the run.
    for reason in [
        "environment: check timed out",
        "the verifier rejected the candidate",
    ] {
        let stub = Stub {
            items: vec!["a", "b"],
            outcomes: RefCell::new(vec![OutcomeState::Failed; 4]),
            run_reason: Some(reason),
            ..Stub::default()
        };
        let report = drain::drain(&stub, limits(9.0), &Stamped::new(&stub)).unwrap();
        assert_eq!(report.stop, Stop::QueueEmpty, "{reason}");
        assert!(stub.log().iter().any(|l| l == "run b-retry"), "{reason}");
    }
}

#[test]
fn drain_holds_the_items_that_depend_on_an_item_of_a_paused_line() {
    let stub = Stub {
        items: vec!["a", "b", "c"],
        outcomes: passing(),
        ratings: RefCell::new(vec![1]),
        plan: vec![
            planned("a", Ladder::Implementation, &["src/a.rs"], &[]),
            planned("b", Ladder::Implementation, &["src/b.rs"], &["a"]),
            planned("c", Ladder::Implementation, &["src/c.rs"], &[]),
        ],
        paused: vec![("a", pause_text("a"))],
        ..Stub::default()
    };
    let ui = Stamped::new(&stub);
    let report = drain::drain(&stub, limits(9.0), &ui).unwrap();
    // b waits on a, which is not worked: b does not run on its own.
    assert_eq!(stub.log(), ["read c", "run c", "land c", "rate"]);
    assert_eq!(report.stop, Stop::QueueEmpty);
    let lines = ui.lines.borrow();
    let b: Vec<_> = lines
        .iter()
        .filter(|(_, l)| l.starts_with("plan       b passed over:"))
        .collect();
    assert_eq!(b.len(), 1, "{lines:?}");
    assert!(
        b[0].1
            .contains("depends on a, which is held back: its line is paused"),
        "{b:?}"
    );
}

#[test]
fn plan_lists_an_item_on_a_paused_line_as_held_with_the_pause_reason_and_not_read() {
    let reason = pause_text("a");
    let stub = Stub {
        items: vec!["a", "b", "c"],
        plan: vec![
            // Underspecified: without the hold the planning pass would read it.
            vague("a"),
            planned("b", Ladder::Implementation, &["src/b.rs"], &[]),
            planned("c", Ladder::Implementation, &["src/c.rs"], &["a"]),
        ],
        paused: vec![("a", reason)],
        ..Stub::default()
    };
    let report = drain::plan(&stub, 5.0, &Quiet).unwrap();
    assert!(stub.log().is_empty(), "nothing is read: {:?}", stub.log());
    let held = |id: &str| report.plan.refused.iter().find(|r| r.id == id);
    let a = held("a").expect("a is held");
    assert!(a.missing.is_empty(), "held, not flagged as incomplete");
    assert_eq!(a.reason, reason);
    let c = held("c").expect("c waits on a");
    assert!(c.missing.is_empty());
    assert!(
        c.reason.contains("depends on a, which is held back"),
        "{}",
        c.reason
    );
    assert!(
        held("b").is_none(),
        "the item on an unpaused line is not held"
    );
    assert_eq!(report.plan.order, ["b"]);
    let text = display::plan(&report);
    assert!(
        text.contains(&format!("held        a · make it better: {reason}")),
        "{text}"
    );
    assert!(text.contains("held        c · "), "{text}");
    assert!(!text.contains("held        b"), "{text}");
    assert!(!text.contains("flagged     a"), "{text}");
    // `plan` works nothing, so it prints no "passed over" line either.
    assert_eq!(lift_mentions(&text, "a"), 1, "{text}");
}

#[test]
fn a_stop_asked_for_mid_run_finishes_the_current_job_and_starts_no_other() {
    let stub = Stub {
        items: vec!["a", "b", "c"],
        outcomes: passing(),
        ratings: RefCell::new(vec![1, 1, 1]),
        stop_when_running: Some("a"),
        ..Stub::default()
    };
    let report = drain::drain(&stub, limits(9.0), &Quiet).unwrap();
    // a was already running when the stop came: it is landed and rated. Neither b nor c is read.
    assert_eq!(stub.log(), ["read a", "run a", "land a", "rate"]);
    assert_eq!(report.stop, Stop::Requested);
    assert_eq!(report.jobs.len(), 1);
    assert_eq!(report.jobs[0].landing, "landed", "the job was not killed");
    assert_eq!(report.landed, 1);
    let queued: Vec<&str> = report.queued.iter().map(|i| i.job.as_str()).collect();
    assert_eq!(queued, ["b", "c"]);
    assert!(!report.target_met());
    let text = display::drain(&report);
    assert!(text.contains("stop requested"), "{text}");
}

#[test]
fn a_stop_asked_for_before_any_job_starts_runs_nothing() {
    let stub = Stub {
        items: vec!["a"],
        stop: Cell::new(true),
        ..Stub::default()
    };
    let report = drain::drain(&stub, limits(9.0), &Quiet).unwrap();
    assert!(stub.log().is_empty(), "{:?}", stub.log());
    assert_eq!(report.stop, Stop::Requested);
}

/// The shipped `athena.toml` lets at least two jobs run at once. The build-folder slot, not a job count of 1,
/// keeps two build folders off the disk (`docs/design/agent-and-build-slots.md` section 11), so the stopgap of
/// one job at a time is lifted. The exact live count (3, with 2 build slots) is pinned in
/// `athena-data` by `the_live_config_raises_agent_and_build_slots` (D211), so this test no longer pins 2.
#[test]
fn the_live_config_allows_two_jobs_at_once() {
    let config = athena_data::config::Config::parse(include_str!("../../../athena.toml")).unwrap();
    assert!(config.parallel.max_concurrency >= 2);
}

#[test]
fn the_stop_file_is_in_the_state_directory() {
    let dir = Path::new("/state/repo");
    assert_eq!(drain::stop_file(dir), dir.join("drain.stop"));
}

#[test]
fn two_items_are_landed_and_then_a_rating_of_four_meets_the_target() {
    let stub = Stub {
        items: vec!["a", "b"],
        outcomes: passing(),
        ratings: RefCell::new(vec![3, 4]),
        ..Stub::default()
    };
    let report = drain::drain(&stub, limits(5.0), &Quiet).unwrap();

    // Each item is read, run and landed, and the page is rated after that landing and not before.
    assert_eq!(
        stub.log(),
        [
            "read a", "run a", "land a", "rate", "read b", "run b", "land b", "rate", "check"
        ]
    );
    assert_eq!(report.stop, Stop::TargetMet);
    assert!(report.target_met());
    assert_eq!(report.landed, 2);
    assert!(!report.page_unchanged);
    let rating = report.rating.unwrap();
    assert_eq!((rating.value, rating.after_landing), (4, true));
    assert!(report.queued.is_empty());
    assert_eq!(report.jobs.len(), 2);
    assert!(report.jobs.iter().all(|j| j.landing == "landed"));
    // 2 x (0.1 read + 0.5 run + 0.2 rating)
    assert!(
        (report.spent_usd - 1.6).abs() < 1e-9,
        "{}",
        report.spent_usd
    );
    let text = display::drain(&report);
    assert!(text.contains("target met"), "{text}");
    assert!(text.contains("taken after a landing"), "{text}");
}

#[test]
fn a_rating_at_the_target_stops_drain_only_with_a_passing_source_check() {
    let run = |failing_check| {
        let stub = Stub {
            items: vec!["a", "b"],
            outcomes: passing(),
            ratings: RefCell::new(vec![4, 4]),
            failing_check,
            ..Stub::default()
        };
        let report = drain::drain(&stub, limits(5.0), &Quiet).unwrap();
        (stub, report)
    };

    // A 4 with a passing check meets the target after the first landing.
    let (stub, report) = run(None);
    assert_eq!(report.stop, Stop::TargetMet);
    assert!(report.target_met());
    assert_eq!(report.held_back, None);
    assert_eq!(stub.log(), ["read a", "run a", "land a", "rate", "check"]);

    // A 4 with a failing check does not: drain goes on to the next item and ends for another reason.
    let (stub, report) = run(Some("counter places-held omits t4"));
    assert_eq!(report.stop, Stop::QueueEmpty);
    assert!(!report.target_met());
    assert_eq!(report.landed, 2, "drain kept working after the 4");
    assert_eq!(
        report.held_back.as_deref(),
        Some("counter places-held omits t4")
    );
    assert!(!report.rating.unwrap().met_target);
    assert_eq!(stub.log().iter().filter(|e| *e == "check").count(), 2);
    let text = display::drain(&report);
    assert!(text.contains("held back"), "{text}");
    assert!(text.contains("places-held omits t4"), "{text}");
    assert!(!text.contains("target met"), "{text}");
}

#[test]
fn a_rating_below_the_target_does_not_ask_for_the_source_check() {
    let stub = Stub {
        items: vec!["a"],
        outcomes: passing(),
        ratings: RefCell::new(vec![3]),
        ..Stub::default()
    };
    let report = drain::drain(&stub, limits(5.0), &Quiet).unwrap();
    assert_eq!(report.held_back, None);
    assert!(!stub.log().contains(&"check".to_string()));
}

#[test]
fn a_rating_is_never_taken_before_a_landing() {
    let stub = Stub {
        items: vec!["a", "b", "c"],
        outcomes: passing(),
        ratings: RefCell::new(vec![1, 2, 3]),
        unlandable: vec!["b"],
        ..Stub::default()
    };
    let report = drain::drain(&stub, limits(9.0), &Quiet).unwrap();
    let log = stub.log();
    for (n, entry) in log.iter().enumerate() {
        if entry == "rate" {
            assert!(
                log[..n].iter().any(|e| e.starts_with("land ")),
                "a rating at {n} came before any landing: {log:?}"
            );
        }
    }
    // The first rating follows the landing of a, and b's failed landing is followed by no rating.
    assert_eq!(&log[..4], ["read a", "run a", "land a", "rate"]);
    // b is passed over after its second failed landing, and c is worked after it.
    assert_eq!(report.stop, Stop::QueueEmpty);
    assert_eq!(report.landed, 2);
    assert!(log.contains(&"land c".to_string()), "{log:?}");
}

#[test]
fn a_pass_that_landed_nothing_cannot_report_target_met_from_a_stale_rating() {
    // A rating of 5 was recorded before this run. Item a fails twice, so nothing lands.
    let stub = Stub {
        items: vec!["a"],
        previous: Some(5),
        ratings: RefCell::new(vec![5]),
        ..Stub::default()
    };
    let report = drain::drain(&stub, limits(5.0), &Quiet).unwrap();
    assert!(
        !stub.log().contains(&"rate".to_string()),
        "{:?}",
        stub.log()
    );
    assert_ne!(report.stop, Stop::TargetMet);
    assert!(!report.target_met());
    assert_eq!(report.landed, 0);
    assert!(report.page_unchanged);
    let rating = report.rating.unwrap();
    assert_eq!(rating.value, 5, "the stale rating is shown");
    assert!(!rating.after_landing && !rating.met_target);
    let text = display::drain(&report);
    assert!(text.contains("unchanged"), "{text}");
    assert!(text.contains("not taken after a landing"), "{text}");
    assert!(!text.contains("target met"), "{text}");
    let value = serde_json::to_value(&report).unwrap();
    assert_eq!(value["page_unchanged"], true);
    assert_eq!(value["rating"]["after_landing"], false);
}

#[test]
fn a_budget_spent_stops_with_the_rest_still_queued() {
    // Item a costs 0.8 with its rating. With a budget of 0.8 that is the whole budget, so b is not started
    // although it was never judged by its cap.
    let stub = Stub {
        items: vec!["a", "b", "c"],
        outcomes: passing(),
        ratings: RefCell::new(vec![3, 3, 3]),
        ..Stub::default()
    };
    let report = drain::drain(&stub, limits(0.8), &Quiet).unwrap();
    assert_eq!(report.stop, Stop::BudgetSpent);
    assert_eq!(stub.log(), ["read a", "run a", "land a", "rate"]);
    let queued: Vec<&str> = report.queued.iter().map(|i| i.job.as_str()).collect();
    assert_eq!(queued, ["b", "c"], "the rest stays queued");
    assert!(!report.target_met());
    assert!(display::drain(&report).contains("budget spent"));
}

#[test]
fn a_call_may_start_below_the_budget_and_drain_stops_as_budget_spent_once_it_is_reached() {
    // Item a costs 0.8 with its rating. Item b needs room for a reading and a run (0.2 + 1.0) of caps on top
    // of that, which 1.0 does not give: but 0.8 is below the budget and nothing is in flight, so b starts. It
    // costs 0.6, spend is 1.4, and the rating of b is not taken, so c stays queued.
    let stub = Stub {
        items: vec!["a", "b", "c"],
        outcomes: passing(),
        ratings: RefCell::new(vec![3, 3, 3]),
        ..Stub::default()
    };
    let report = drain::drain(&stub, limits(1.0), &Quiet).unwrap();
    assert_eq!(
        stub.log(),
        [
            "read a", "run a", "land a", "rate", "read b", "run b", "land b"
        ]
    );
    assert_eq!(report.stop, Stop::BudgetSpent);
    assert_eq!(report.landed, 2);
    assert!(
        (report.spent_usd - 1.4).abs() < 1e-9,
        "{}",
        report.spent_usd
    );
    let queued: Vec<&str> = report.queued.iter().map(|i| i.job.as_str()).collect();
    assert_eq!(queued, ["c"]);
    assert!(display::drain(&report).contains("budget spent"));
}

#[test]
fn a_rating_that_does_not_fit_the_budget_is_not_taken() {
    // With a budget of 1.1 the job starts (0.2 + 1.0 of caps with nothing spent). The run then costs 1.0, not
    // the 0.5 the other tests use, so 0.1 + 1.0 = 1.1 is spent, the whole budget, and no rating is taken.
    let stub = Stub {
        items: vec!["a"],
        outcomes: passing(),
        ratings: RefCell::new(vec![5]),
        run_cost: Some(1.0),
        ..Stub::default()
    };
    let report = drain::drain(&stub, limits(1.1), &Quiet).unwrap();
    assert_eq!(stub.log(), ["read a", "run a", "land a"], "no rating call");
    assert_eq!(report.stop, Stop::BudgetSpent);
    assert_eq!(report.landed, 1);
    assert!(!report.target_met());
    let rating = report.rating;
    assert!(
        rating.is_none(),
        "no rating, so none can be called a result"
    );
    // With money left after the rating (1.1 + 0.2 = 1.3 of 1.4), the same run meets the target.
    let stub = Stub {
        items: vec!["a"],
        outcomes: passing(),
        ratings: RefCell::new(vec![5]),
        run_cost: Some(1.0),
        ..Stub::default()
    };
    let report = drain::drain(&stub, limits(1.4), &Quiet).unwrap();
    assert_eq!(report.stop, Stop::TargetMet);
}

#[test]
fn an_empty_queue_stops_at_once_with_no_spend_and_is_not_success() {
    let stub = Stub {
        waiting: vec![waiting_proposal()],
        ..Stub::default()
    };
    let report = drain::drain(&stub, limits(5.0), &Quiet).unwrap();
    assert!(
        stub.log().is_empty(),
        "no call of any kind: {:?}",
        stub.log()
    );
    assert_eq!(report.stop, Stop::QueueEmpty);
    assert_eq!(report.spent_usd, 0.0);
    assert!(!report.target_met());
    assert!(report.jobs.is_empty());
    let text = display::drain(&report);
    assert!(text.contains("queue empty"), "{text}");
    assert!(text.contains("not success"), "{text}");
}

#[test]
fn every_item_failing_twice_is_passed_over_and_none_stops_the_batch() {
    let stub = Stub {
        items: vec!["a", "b"],
        ratings: RefCell::new(vec![5]),
        ..Stub::default()
    };
    let ui = Stamped::new(&stub);
    let report = drain::drain(&stub, limits(5.0), &ui).unwrap();
    // The second attempt re-reads the failed job (a retry) and runs the new job; then b is worked the same way.
    assert_eq!(
        stub.log(),
        [
            "read a",
            "run a",
            "reread a",
            "run a-retry",
            "read b",
            "run b",
            "reread b",
            "run b-retry"
        ],
        "b is started after a's second failure"
    );
    assert_eq!(report.stop, Stop::QueueEmpty);
    assert_eq!(report.jobs.len(), 4);
    assert_eq!(report.landed, 0);
    // Neither item landed, so both stay queued.
    assert_eq!(report.queued.len(), 2);
    let passed_over: Vec<String> = ui
        .lines
        .borrow()
        .iter()
        .map(|(_, l)| l.clone())
        .filter(|l| l.contains(" passed over: failed twice; left for the scope guard and Hestia"))
        .collect();
    assert_eq!(passed_over.len(), 2, "{passed_over:?}");
    let text = display::drain(&report);
    assert!(!text.contains("repeated failure"), "{text}");
    assert!(text.contains("rejected"), "{text}");
}

#[test]
fn a_job_that_does_not_land_twice_is_passed_over_with_its_landing_text_and_the_next_item_runs() {
    let stub = Stub {
        items: vec!["a", "b"],
        outcomes: passing(),
        ratings: RefCell::new(vec![5]),
        unlandable: vec!["a"],
        config_unreadable_after_landing: None,
        ..Stub::default()
    };
    let ui = Stamped::new(&stub);
    let report = drain::drain(&stub, limits(5.0), &ui).unwrap();
    assert!(
        stub.log().contains(&"land b".to_string()),
        "{:?}",
        stub.log()
    );
    assert_eq!(report.landed, 1);
    let passed_over: Vec<String> = ui
        .lines
        .borrow()
        .iter()
        .map(|(_, l)| l.clone())
        .filter(|l| l.starts_with("plan       a passed over:"))
        .collect();
    assert_eq!(passed_over.len(), 1, "{passed_over:?}");
    assert!(
        passed_over[0].ends_with("left for the scope guard and Hestia: not landed: checks failed"),
        "{passed_over:?}"
    );
    let text = display::drain(&report);
    assert!(!text.contains("repeated failure"), "{text}");
    assert!(!text.contains("reinstall"), "{text}");
}

/// What the stub's read error says when the landed config holds something this build does not know.
const NEWER_CONFIG: &str = "athena.toml: unknown field `brand_new_key`";

#[test]
fn a_landing_whose_config_the_running_build_cannot_read_ends_the_run_with_a_reinstall_note_not_a_failure()
 {
    let stub = Stub {
        items: vec!["a", "b"],
        outcomes: passing(),
        ratings: RefCell::new(vec![1, 1]),
        config_unreadable_after_landing: Some(NEWER_CONFIG),
        ..Stub::default()
    };
    let report = drain::drain(&stub, limits(9.0), &Quiet).unwrap();
    let text = display::drain(&report);
    assert_eq!(report.stop, Stop::NeedsReinstall, "{text}");
    assert_eq!(report.landed, 1, "{text}");
    // The job is recorded as landed, and no job line is a failure.
    assert_eq!(report.jobs.len(), 1, "{text}");
    assert_eq!(report.jobs[0].outcome, "passed", "{text}");
    assert_eq!(report.jobs[0].landing, "landed", "{text}");
    // Nothing more started and the page was not rated (rating reads the unreadable config).
    assert_eq!(stub.log(), ["read a", "run a", "land a"]);
    // What the user sees says to reinstall, and carries the read error.
    assert!(text.contains("stopped     reinstall needed"), "{text}");
    assert!(
        report.notes.iter().any(|n| n.contains(NEWER_CONFIG)
            && n.contains("Reinstall Athena")
            && n.contains("athena drain")),
        "{:?}",
        report.notes
    );
    assert!(!text.contains("repeated failure"), "{text}");
    assert!(!text.contains("failed twice"), "{text}");
}

#[test]
fn a_landing_with_an_unreadable_config_that_also_rebuilt_athena_ends_as_rebuilt_not_reinstall() {
    let stub = Stub {
        config_unreadable_after_landing: Some(NEWER_CONFIG),
        ..rebuilding(Ok(()))
    };
    let report = drain::drain(&stub, limits(9.0), &Quiet).unwrap();
    let text = display::drain(&report);
    // The installed binary is the newer build now, so the reinstall advice would be wrong.
    assert_eq!(report.stop, Stop::Rebuilt, "{text}");
    assert_eq!(rebuilds(&stub), 1);
    assert!(report.restart.is_some(), "{text}");
    assert!(!text.contains("Reinstall Athena"), "{text}");
    assert_eq!(report.jobs[0].landing, "landed", "{text}");
    assert!(
        !stub.log().contains(&"rate".to_string()),
        "{:?}",
        stub.log()
    );
}

#[test]
fn a_timed_out_run_is_retried_to_resume_from_its_kept_work() {
    let stub = Stub {
        items: vec!["a"],
        outcomes: RefCell::new(vec![OutcomeState::TimedOut, OutcomeState::Landed]),
        ratings: RefCell::new(vec![5]),
        ..Stub::default()
    };
    let report = drain::drain(&stub, limits(5.0), &Quiet).unwrap();
    assert_eq!(
        &stub.log()[..4],
        ["read a", "run a", "reread a", "run a-retry"],
        "a timed out job is read again, as a rejected or failed one is"
    );
    assert_eq!(report.jobs[0].outcome, "timed_out");
    assert_eq!(report.landed, 1);
}

#[test]
fn a_job_that_was_read_again_after_a_misread_is_the_job_that_lands() {
    // Running `a` reads its request again as `a2` (the plan critic judged `a` a misread); `a` is closed
    // failed and cannot land, so the drain lands the job the run ended on.
    let stub = Stub {
        items: vec!["a"],
        reread_as: vec![("a", "a2")],
        outcomes: passing(),
        ratings: RefCell::new(vec![5]),
        ..Stub::default()
    };
    let report = drain::drain(&stub, limits(5.0), &Quiet).unwrap();
    let log = stub.log();
    assert_eq!(log[..3], ["read a", "run a", "land a2"], "{log:?}");
    assert!(!log.contains(&"land a".to_string()), "{log:?}");
    assert_eq!(report.jobs[0].outcome, "passed");
    assert_eq!(report.jobs[0].job, "a2");
    assert_eq!(report.landed, 1);
}

#[test]
fn a_job_read_again_after_a_misread_that_fails_is_the_base_of_the_next_retry() {
    let stub = Stub {
        items: vec!["a"],
        reread_as: vec![("a", "a2")],
        outcomes: RefCell::new(vec![OutcomeState::Failed, OutcomeState::Landed]),
        ratings: RefCell::new(vec![5]),
        ..Stub::default()
    };
    let report = drain::drain(&stub, limits(5.0), &Quiet).unwrap();
    let log = stub.log();
    assert_eq!(
        log[..4],
        ["read a", "run a", "reread a2", "run a2-retry"],
        "the retry is of the job that failed, not of the stopped one: {log:?}"
    );
    assert_eq!(report.jobs[0].job, "a2");
    assert_eq!(report.landed, 1);
}

#[test]
fn a_run_with_no_outcome_is_run_again_and_never_retried() {
    // `athena retry` takes only a rejected or failed job; a job with no outcome is still proposed.
    let stub = Stub {
        items: vec!["a"],
        no_outcome_first: true,
        outcomes: passing(),
        ratings: RefCell::new(vec![5]),
        ..Stub::default()
    };
    let report = drain::drain(&stub, limits(5.0), &Quiet).unwrap();
    let log = stub.log();
    assert_eq!(log[..4], ["read a", "run a", "run a", "land a"], "{log:?}");
    assert!(!log.iter().any(|l| l.starts_with("reread")), "{log:?}");
    assert_eq!(report.jobs[0].outcome, "no outcome");
    assert_eq!(report.jobs[1].outcome, "passed");
    assert_eq!(report.landed, 1);
}

#[test]
fn a_run_that_needs_accepting_leaves_the_item_queued_without_a_failure() {
    struct Unaccepted(RefCell<Vec<String>>);
    impl Steps for Unaccepted {
        fn caps(&self) -> anyhow::Result<Caps> {
            Stub::default().caps()
        }
        fn queue(&self) -> anyhow::Result<QueueView> {
            Ok(QueueView {
                items: vec![
                    Item {
                        read: true,
                        ..Item::queued("a", "title of a")
                    },
                    Item {
                        read: true,
                        ..Item::queued("b", "title of b")
                    },
                ],
                ..QueueView::default()
            })
        }
        fn previous_rating(&self) -> Option<u8> {
            None
        }
        fn read(&self, _: ReadOf<'_>) -> Read {
            panic!("a read job is not read again")
        }
        fn approve(&self, _: &str) -> Approval {
            Approval::default()
        }
        fn run(&self, job: &str) -> Run {
            self.0.borrow_mut().push(format!("run {job}"));
            Run {
                outcome: (job == "b").then_some(OutcomeState::Landed),
                reason: "the reading needs accepting".into(),
                cost: 0.1,
                needs_accepting: job == "a",
                held: false,
                job: None,
            }
        }
        fn land(&self, job: &str) -> Landing {
            self.0.borrow_mut().push(format!("land {job}"));
            Landing::Landed {
                changed: vec!["README.md".into()],
            }
        }
        fn rate(&self) -> Rate {
            Rate::default()
        }
        fn check_page(&self) -> Check {
            Check::pass("stub")
        }
        fn check_cap(&self) -> f64 {
            0.0
        }
    }
    let steps = Unaccepted(RefCell::new(Vec::new()));
    let report = drain::drain(&steps, limits(5.0), &Quiet).unwrap();
    // `a` is run once, not retried; the drain goes on to `b`.
    assert_eq!(*steps.0.borrow(), ["run a", "run b", "land b"]);
    assert_eq!(report.jobs[0].outcome, "needs accepting");
    assert!(report.notes.iter().any(|n| n.contains("needs accepting")));
    assert_eq!(report.landed, 1);
    assert_eq!(report.queued.len(), 1);
    assert_eq!(report.queued[0].job, "a");
}

#[test]
fn a_landing_failure_is_a_failure_and_no_rating_is_taken_as_success() {
    let stub = Stub {
        items: vec!["a"],
        outcomes: passing(),
        unlandable: vec!["a"],
        ratings: RefCell::new(vec![5]),
        ..Stub::default()
    };
    let report = drain::drain(&stub, limits(5.0), &Quiet).unwrap();
    // The job passed, so the second attempt lands again; it does not run the job again.
    assert_eq!(stub.log(), ["read a", "run a", "land a", "land a"]);
    assert_eq!(report.stop, Stop::QueueEmpty);
    assert_eq!(report.landed, 0);
    assert!(report.rating.is_none());
    assert!(!report.target_met());
    assert!(report.page_unchanged);
    assert_eq!(report.jobs[0].landing, "not landed: checks failed");
    let text = display::drain(&report);
    assert!(text.contains("not landed: checks failed"), "{text}");
    assert!(text.contains("unchanged"), "{text}");
}

#[test]
fn a_proposal_that_needs_a_person_is_listed_waiting_and_left_alone() {
    let stub = Stub {
        items: vec!["a"],
        waiting: vec![waiting_proposal()],
        outcomes: passing(),
        ratings: RefCell::new(vec![4]),
        ..Stub::default()
    };
    let report = drain::drain(&stub, limits(5.0), &Quiet).unwrap();
    // Nothing the loop did names the proposal: a proposal that needs a person is never approved or worked.
    assert!(
        stub.log().iter().all(|e| !e.contains("wait")),
        "{:?}",
        stub.log()
    );
    assert_eq!(report.waiting, vec![waiting_proposal()]);
    let text = display::drain(&report);
    assert!(text.contains("waiting     20261015-120000-wait"), "{text}");
    assert!(text.contains("needs a person"), "{text}");
    let value = serde_json::to_value(&report).unwrap();
    assert_eq!(value["waiting"][0]["rung"], "brief-requirements");
}

#[test]
fn the_job_limit_stops_the_loop() {
    let stub = Stub {
        items: vec!["a", "b"],
        outcomes: passing(),
        ratings: RefCell::new(vec![3, 3]),
        ..Stub::default()
    };
    let report = drain::drain(
        &stub,
        Limits {
            max_jobs: 1,
            ..limits(9.0)
        },
        &Quiet,
    )
    .unwrap();
    assert_eq!(report.stop, Stop::JobLimit);
    assert_eq!(report.jobs.len(), 1);
    assert_eq!(report.queued.len(), 1);
}

#[test]
fn the_json_report_names_the_stop_the_money_the_rating_and_what_is_left() {
    let stub = Stub {
        items: vec!["a", "b"],
        waiting: vec![waiting_proposal()],
        outcomes: passing(),
        ratings: RefCell::new(vec![5]),
        ..Stub::default()
    };
    let report = drain::drain(&stub, limits(5.0), &Quiet).unwrap();
    let value = serde_json::to_value(&report).unwrap();
    assert_eq!(value["stop"], "target-met");
    assert!(value.get("failed_item").is_none(), "{value}");
    assert_eq!(value["jobs"][0]["outcome"], "passed");
    assert_eq!(value["jobs"][0]["landing"], "landed");
    assert!(value["jobs"][0]["cost_usd"].as_f64().unwrap() > 0.0);
    assert!(value["spent_usd"].as_f64().unwrap() > 0.0);
    assert_eq!(value["budget_usd"], 5.0);
    assert_eq!(value["target_rating"], 4);
    assert_eq!(value["rating"]["value"], 5);
    assert_eq!(value["rating"]["after_landing"], true);
    assert_eq!(value["queued"][0]["job"], "b");
    assert_eq!(value["waiting"][0]["id"], "20261015-120000-wait");
    let text = display::drain(&report);
    for needle in ["stopped", "job ", "spent", "rating", "queued", "waiting"] {
        assert!(text.contains(needle), "{needle}: {text}");
    }
}

/// A stub whose first item lands a change to Athena's own code, with a rebuild that does `rebuild`.
fn rebuilding(rebuild: Result<(), &'static str>) -> Stub {
    Stub {
        items: vec!["a", "b"],
        outcomes: passing(),
        ratings: RefCell::new(vec![1, 1]),
        unrelated: vec!["a"],
        rebuild: Some(rebuild),
        drop_landed: true,
        ..Stub::old_build()
    }
}

fn rebuilds(stub: &Stub) -> usize {
    stub.log().iter().filter(|e| *e == "rebuild").count()
}

#[test]
fn a_landing_that_changes_athenas_code_rebuilds_once_and_the_next_item_runs_under_the_new_build() {
    let stub = rebuilding(Ok(()));
    let first = drain::drain(&stub, limits(9.0), &Quiet).unwrap();
    // The pass ends at the landing, with the rebuild done and the second item not started.
    assert_eq!(first.stop, Stop::Rebuilt);
    assert_eq!(rebuilds(&stub), 1);
    assert_eq!(
        *stub.ran_under.borrow(),
        [("a".to_string(), "old".to_string())]
    );
    // What is left is the budget less the read (0.1), run (0.5) and rating (0.2) of a, and one job fewer.
    let left = first.restart.expect("a rebuilt run carries on");
    assert_eq!(left.max_jobs, 9);
    assert!((left.budget_usd - 8.2).abs() < 1e-9, "{left:?}");
    assert_eq!(left.target_rating, 4);

    // The new binary is started with those limits; here it is the same stub, now running the new build.
    let seen = RefCell::new(None);
    let report = drain::follow_restart(first, &Quiet, &|limits| {
        *seen.borrow_mut() = Some(limits);
        drain::drain(&stub, limits, &Quiet)
    })
    .unwrap();
    assert_eq!(seen.into_inner(), Some(left.limits()));
    assert_eq!(rebuilds(&stub), 1, "one rebuild in all: {:?}", stub.log());
    assert_eq!(
        *stub.ran_under.borrow(),
        [
            ("a".to_string(), "old".to_string()),
            ("b".to_string(), "new".to_string())
        ]
    );
    assert_eq!(report.stop, Stop::QueueEmpty);
    assert_eq!(report.landed, 1);
    assert_eq!(report.jobs.len(), 1);
    assert_eq!(report.jobs[0].item, "b");
    assert!(report.restart.is_none() && report.rebuild_output.is_none());
}

#[test]
fn a_landing_that_changes_only_docs_or_records_rebuilds_nothing_and_the_run_goes_on() {
    // Both landings change README.md and a study file, which no build reads.
    let stub = Stub {
        unrelated: Vec::new(),
        ..rebuilding(Ok(()))
    };
    let report = drain::drain(&stub, limits(9.0), &Quiet).unwrap();
    assert_eq!(report.stop, Stop::QueueEmpty);
    assert_eq!(report.landed, 2);
    assert_eq!(rebuilds(&stub), 0);
    assert!(report.restart.is_none());
    assert_eq!(
        *stub.ran_under.borrow(),
        [
            ("a".to_string(), "old".to_string()),
            ("b".to_string(), "old".to_string())
        ]
    );
}

#[test]
fn a_failed_rebuild_stops_the_drain_as_rebuild_failed_with_the_build_output() {
    let output = "error[E0432]: unresolved import `athena_core::nothing`\nerror: could not compile `athena-cli`";
    let stub = rebuilding(Err(output));
    let report = drain::drain(&stub, limits(9.0), &Quiet).unwrap();
    assert_eq!(report.stop, Stop::RebuildFailed);
    assert_eq!(report.stop.label(), "rebuild failed");
    assert_eq!(report.rebuild_output.as_deref(), Some(output));
    assert!(
        report.restart.is_none(),
        "nothing carries on after a failed build"
    );
    // The landing stands, but nothing more starts: no second item, no rating of the page.
    assert_eq!(report.landed, 1);
    assert_eq!(rebuilds(&stub), 1);
    assert_eq!(stub.ran_under.borrow().len(), 1);
    assert!(!stub.log().iter().any(|e| e == "rate"), "{:?}", stub.log());
    // The user sees the reason and the build output.
    let text = display::drain(&report);
    assert!(text.contains("stopped     rebuild failed"), "{text}");
    assert!(text.contains("could not compile `athena-cli`"), "{text}");
    // follow_restart has nothing to carry on with and returns the report as it is.
    let same = drain::follow_restart(report.clone(), &Quiet, &|_| panic!("no restart")).unwrap();
    assert_eq!(same, report);
}

#[test]
fn a_rebuilt_run_with_no_job_limit_left_or_a_stop_asked_for_does_not_restart() {
    // One job allowed: the rebuild is done, and the run ends as the job limit.
    let stub = rebuilding(Ok(()));
    let one = Limits {
        max_jobs: 1,
        ..limits(9.0)
    };
    let report = drain::drain(&stub, one, &Quiet).unwrap();
    assert_eq!(report.stop, Stop::JobLimit);
    assert_eq!(rebuilds(&stub), 1);
    assert!(report.restart.is_none());

    // A stop asked for while the job ran wins over carrying on.
    let stub = Stub {
        stop_when_running: Some("a"),
        ..rebuilding(Ok(()))
    };
    let report = drain::drain(&stub, limits(9.0), &Quiet).unwrap();
    assert_eq!(report.stop, Stop::Requested);
    assert_eq!(rebuilds(&stub), 1);
    assert!(report.restart.is_none());
}

#[test]
fn a_rebuild_that_leaves_the_installed_build_behind_is_rebuilt_before_the_restart() {
    let root = tempfile::tempdir().unwrap();
    // The first rebuild ran but installed a build that does not match the checkout.
    let stub = Stub {
        stale_rebuilds: Cell::new(1),
        ..rebuilding(Ok(()))
    };
    let seen = RefCell::new(Vec::new());
    // `whole_run` plays the start check before each restart, and panics on a stale build.
    let report = whole_run(&stub, root.path(), limits(9.0), &seen).unwrap();
    assert_eq!(rebuilds(&stub), 2, "{:?}", stub.log());
    assert_eq!(seen.borrow().len(), 1, "one restart");
    assert_eq!(report.stop, Stop::QueueEmpty);
    assert_eq!(report.landed, 2);
    assert_eq!(
        *stub.ran_under.borrow(),
        [
            ("a".to_string(), "old".to_string()),
            ("b".to_string(), "new".to_string())
        ]
    );
}

#[test]
fn a_landing_that_hides_its_code_change_still_gets_a_rebuild() {
    // The landing reports only README.md (its changed paths could not be read), yet the installed build is
    // behind the checkout: the path list alone would not trigger a rebuild.
    let stub = Stub {
        unrelated: Vec::new(),
        hidden_code: vec!["a"],
        ..rebuilding(Ok(()))
    };
    let first = drain::drain(&stub, limits(9.0), &Quiet).unwrap();
    assert_eq!(first.stop, Stop::Rebuilt, "{:?}", stub.log());
    assert_eq!(rebuilds(&stub), 1);
    assert!(first.restart.is_some());
    let report = drain::follow_restart(first, &Quiet, &|limits| {
        assert_eq!(stub.build_stale(), None, "the restart meets no refusal");
        drain::drain(&stub, limits, &Quiet)
    })
    .unwrap();
    assert_eq!(report.stop, Stop::QueueEmpty);
    assert_eq!(
        *stub.ran_under.borrow(),
        [
            ("a".to_string(), "old".to_string()),
            ("b".to_string(), "new".to_string())
        ]
    );
}

#[test]
fn a_swept_landing_that_changes_build_paths_is_rebuilt_before_the_restart() {
    // Case 1: the landing reports its crates path. Case 2: it reports no build path.
    for hidden in [false, true] {
        let stub = Stub {
            unmerged: vec!["u"],
            rebuild: Some(Ok(())),
            unrelated: if hidden { vec![] } else { vec!["u"] },
            hidden_code: if hidden { vec!["u"] } else { vec![] },
            ratings: RefCell::new(vec![1]),
            ..Stub::old_build()
        };
        let report = drain::drain(&stub, limits(9.0), &Quiet).unwrap();
        let log = stub.log();
        let at = |entry: &str| log.iter().position(|e| e == entry);
        assert!(
            at("land u") < at("rebuild") && at("rebuild").is_some(),
            "{log:?}"
        );
        assert_eq!(report.stop, Stop::Rebuilt, "hidden {hidden}: {log:?}");
        assert!(report.restart.is_some(), "hidden {hidden}");
        assert_eq!(stub.build_stale(), None, "hidden {hidden}");
        assert!(stub.ran_under.borrow().is_empty(), "no job ran");
    }
}

#[test]
fn a_rebuild_that_stays_behind_ends_the_run_as_rebuild_failed_after_two_rebuilds() {
    // Both builds leave the installed build behind the checkout.
    let stub = Stub {
        stale_rebuilds: Cell::new(2),
        ..rebuilding(Ok(()))
    };
    let report = drain::drain(&stub, limits(9.0), &Quiet).unwrap();
    assert_eq!(report.stop, Stop::RebuildFailed, "{:?}", stub.log());
    assert_eq!(rebuilds(&stub), 2, "at most two builds: {:?}", stub.log());
    assert!(report.restart.is_none());
    let output = report.rebuild_output.clone().expect("the output is kept");
    assert!(output.contains("after 2 rebuilds"), "{output}");
    assert!(
        output.contains("stale build: the installed binary is behind the checkout"),
        "{output}"
    );
    // The landing stands, but nothing more starts: no second item, no rating.
    assert_eq!(report.landed, 1);
    assert_eq!(stub.ran_under.borrow().len(), 1);
    assert!(!stub.log().iter().any(|e| e == "rate"), "{:?}", stub.log());
    let text = display::drain(&report);
    assert!(text.contains("stopped     rebuild failed"), "{text}");
    assert!(text.contains("after 2 rebuilds"), "{text}");
    // No re-exec: follow_restart returns the report as it is.
    let same = drain::follow_restart(report.clone(), &Quiet, &|_| panic!("no restart")).unwrap();
    assert_eq!(same, report);
}

#[test]
fn the_last_look_before_a_restart_rebuilds_when_the_head_moved() {
    // A landing by another process moves the checkout after the per-landing rebuild, while the pass is
    // rating: the installed build is behind again when the pass is about to restart.
    let stub = Stub {
        moves_head_on_rate: Cell::new(Some(0)),
        ..rebuilding(Ok(()))
    };
    let report = drain::drain(&stub, limits(9.0), &Quiet).unwrap();
    assert_eq!(report.stop, Stop::Rebuilt, "{:?}", stub.log());
    assert_eq!(rebuilds(&stub), 2, "{:?}", stub.log());
    assert!(report.restart.is_some());
    assert_eq!(stub.build_stale(), None);

    // The same, but the builds in the last look leave it behind: the run ends and does not restart.
    let stub = Stub {
        moves_head_on_rate: Cell::new(Some(2)),
        ..rebuilding(Ok(()))
    };
    let report = drain::drain(&stub, limits(9.0), &Quiet).unwrap();
    assert_eq!(report.stop, Stop::RebuildFailed, "{:?}", stub.log());
    assert_eq!(rebuilds(&stub), 3, "one per landing, two in the last look");
    assert!(report.restart.is_none());
    let output = report.rebuild_output.expect("the output is kept");
    assert!(output.contains("after 2 rebuilds"), "{output}");
}

#[test]
fn the_new_binary_is_started_with_the_remaining_budget_and_job_limit() {
    let left = Limits {
        budget_usd: 8.25,
        target_rating: 3,
        max_jobs: 9,
    };
    assert_eq!(
        drain::reexec_args(&left, false),
        [
            "drain",
            "--budget",
            "8.25",
            "--rating-threshold",
            "3",
            "--job-limit",
            "9"
        ]
    );
    assert_eq!(drain::reexec_args(&left, true).last().unwrap(), "--json");
}

/// A whole run as the command runs it: `run_pass` around one pass, and for the restart a closure that stands in
/// for the exec by running the next pass in the same way. The carry crosses through the real file in `root`,
/// which must be there whenever the restart is called. Every `Limits` handed on is pushed to `seen`.
fn whole_run(
    stub: &Stub,
    root: &Path,
    left: Limits,
    seen: &RefCell<Vec<Limits>>,
) -> anyhow::Result<drain::Report> {
    drain::run_pass(root, &Quiet, || drain::drain(stub, left, &Quiet), &|next| {
        assert!(
            drain::carry_file(root).exists(),
            "the carry is written before the exec"
        );
        // The start check of the continuing process: it refuses a build behind the checkout.
        assert_eq!(
            stub.build_stale(),
            None,
            "the restart must not meet the stale-build refusal"
        );
        seen.borrow_mut().push(next);
        whole_run(stub, root, next, seen)
    })
}

#[test]
fn a_rebuild_between_two_landings_reports_the_whole_run() {
    let root = tempfile::tempdir().unwrap();
    let stub = rebuilding(Ok(()));
    let seen = RefCell::new(Vec::new());
    let report = whole_run(&stub, root.path(), limits(9.0), &seen).unwrap();

    assert_eq!(rebuilds(&stub), 1);
    assert_eq!(report.stop, Stop::QueueEmpty);
    assert_eq!(report.landed, 2);
    let items: Vec<_> = report.jobs.iter().map(|j| j.item.as_str()).collect();
    assert_eq!(items, ["a", "b"]);
    // Each pass spent a read (0.1), a run (0.5) and a rating (0.2).
    assert!(
        (report.spent_usd - 1.6).abs() < 1e-9,
        "{}",
        report.spent_usd
    );
    assert!(
        (report.budget_usd - 9.0).abs() < 1e-9,
        "{}",
        report.budget_usd
    );
    assert!(
        !drain::carry_file(root.path()).exists(),
        "the carry is taken by the continuing pass"
    );

    // The printed summary covers both landings and the whole run's spend, not only the last pass.
    let text = display::drain(&report);
    assert!(text.contains("landed      2\n"), "{text}");
    assert!(!text.contains("landed      1\n"), "{text}");
    assert!(
        text.contains("(item a)") && text.contains("(item b)"),
        "{text}"
    );
    assert!(text.contains("spent       $1.60 of $9.00\n"), "{text}");
    assert!(text.contains("taken after a landing"), "{text}");
    let value = serde_json::to_value(&report).unwrap();
    assert_eq!(value["landed"], 2);
    assert_eq!(value["jobs"].as_array().unwrap().len(), 2);
}

#[test]
fn the_restart_limits_are_unchanged_and_spend_is_carried_once_across_two_rebuilds() {
    let root = tempfile::tempdir().unwrap();
    // a and b change Athena's own code, so each is followed by a rebuild; c changes a study.
    let stub = Stub {
        items: vec!["a", "b", "c"],
        unrelated: vec!["a", "b"],
        ratings: RefCell::new(vec![1, 1, 1]),
        ..rebuilding(Ok(()))
    };
    let seen = RefCell::new(Vec::new());
    let report = whole_run(&stub, root.path(), limits(9.0), &seen).unwrap();

    // What is handed on is what is left of the budget and job limit, as a single pass computes it.
    let seen = seen.into_inner();
    assert_eq!(seen.len(), 2);
    assert!((seen[0].budget_usd - 8.2).abs() < 1e-9, "{:?}", seen[0]);
    assert_eq!((seen[0].max_jobs, seen[0].target_rating), (9, 4));
    assert!((seen[1].budget_usd - 7.4).abs() < 1e-9, "{:?}", seen[1]);
    assert_eq!((seen[1].max_jobs, seen[1].target_rating), (8, 4));

    // The tallies are the run's, with each pass's spend counted once.
    assert_eq!(rebuilds(&stub), 2);
    assert_eq!(report.landed, 3);
    let items: Vec<_> = report.jobs.iter().map(|j| j.item.as_str()).collect();
    assert_eq!(items, ["a", "b", "c"]);
    assert!(
        (report.spent_usd - 2.4).abs() < 1e-9,
        "{}",
        report.spent_usd
    );
    assert!(
        (report.budget_usd - 9.0).abs() < 1e-9,
        "{}",
        report.budget_usd
    );
    let line_costs: f64 = report.jobs.iter().map(|j| j.cost_usd).sum();
    assert!(line_costs <= report.spent_usd + 1e-9);
    assert!(report.outcome_changed, "c changed a study");
    assert!(!report.page_unchanged);
}

fn carried_line(item: &str) -> drain::JobLine {
    drain::JobLine {
        item: item.into(),
        job: format!("job-{item}"),
        outcome: "passed".into(),
        reason: None,
        cost_usd: 2.0,
        landing: "landed".into(),
    }
}

/// Three landings and $7 of an earlier pass, as a carry file holds them.
fn earlier_pass() -> drain::Carried {
    drain::Carried {
        spent_usd: 7.0,
        landed: 3,
        outcome_changed: true,
        jobs: vec![carried_line("x"), carried_line("y"), carried_line("z")],
        ..drain::Carried::default()
    }
}

/// One drain of one item under `guarded`, as `athena drain` starts: the report it gives.
fn guarded_drain(root: &Path) -> drain::Report {
    let stub = Stub {
        items: vec!["a"],
        outcomes: passing(),
        ratings: RefCell::new(vec![1]),
        ..Stub::default()
    };
    drain::guarded(root, &drain::RealProcs, "athena test", &|| None, || {
        drain::run_pass(
            root,
            &Quiet,
            || drain::drain(&stub, limits(9.0), &Quiet),
            &|_| panic!("no restart"),
        )
    })
    .unwrap()
}

#[test]
fn a_fresh_drain_and_a_stale_carry_start_at_zero() {
    use drain::Procs;
    // (a) No carry: only this pass's own work.
    let root = tempfile::tempdir().unwrap();
    let report = guarded_drain(root.path());
    assert_eq!(report.landed, 1);
    assert_eq!(report.jobs.len(), 1);
    assert!(report.spent_usd < 1.0, "{}", report.spent_usd);

    // (b) A stale carry (left by a run that died) and a fresh start: it is dropped, not applied.
    drain::store_carry(root.path(), &earlier_pass()).unwrap();
    let report = guarded_drain(root.path());
    assert_eq!(report.landed, 1);
    assert_eq!(report.jobs.len(), 1);
    assert!(report.spent_usd < 1.0, "{}", report.spent_usd);
    assert!((report.budget_usd - 9.0).abs() < 1e-9);
    assert!(!drain::carry_file(root.path()).exists());

    // (c) The drain that replaced its own image (its pid file names this process) applies it.
    let me = std::process::id();
    let record = drain::PidRecord {
        pid: me,
        started: drain::RealProcs.start_marker(me).unwrap(),
        build: "athena test".into(),
        at: "2026-10-27T00:00:00Z".into(),
    };
    drain::write_record(root.path(), &record).unwrap();
    drain::store_carry(root.path(), &earlier_pass()).unwrap();
    let report = guarded_drain(root.path());
    assert_eq!(report.landed, 4);
    let items: Vec<_> = report.jobs.iter().map(|j| j.item.as_str()).collect();
    assert_eq!(items, ["x", "y", "z", "a"]);
    assert!(
        (report.spent_usd - 7.8).abs() < 1e-9,
        "{}",
        report.spent_usd
    );
    assert!(
        (report.budget_usd - 16.0).abs() < 1e-9,
        "{}",
        report.budget_usd
    );
    assert!(!drain::carry_file(root.path()).exists());

    // (d) A carry that cannot be read is no carry, and is removed.
    drain::write_record(root.path(), &record).unwrap();
    std::fs::write(drain::carry_file(root.path()), "not json").unwrap();
    let report = guarded_drain(root.path());
    assert_eq!(report.landed, 1);
    assert_eq!(report.jobs.len(), 1);
    assert!(!drain::carry_file(root.path()).exists());
}

#[test]
fn a_failed_exec_leaves_no_carry_behind() {
    let root = tempfile::tempdir().unwrap();
    let stub = rebuilding(Ok(()));
    let failed = drain::run_pass(
        root.path(),
        &Quiet,
        || drain::drain(&stub, limits(9.0), &Quiet),
        &|_| anyhow::bail!("exec failed"),
    );
    assert!(failed.is_err());
    assert!(!drain::carry_file(root.path()).exists());
}

#[test]
fn only_changes_to_code_and_the_files_that_build_it_touch_the_build() {
    let paths = |p: &[&str]| p.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    for yes in [
        "crates/athena-cli/src/drain.rs",
        "crates/athena-core/Cargo.toml",
        "xtask/src/main.rs",
        "Cargo.toml",
        "Cargo.lock",
        "setup.sh",
        "rust-toolchain.toml",
        "athena.toml",
        "defaults.toml",
        "docs/system-facts.md",
    ] {
        assert!(drain::touches_build(&paths(&["README.md", yes])), "{yes}");
    }
    for no in [
        "README.md",
        "docs/decisions.md",
        "records/jobs/x.json",
        "CHANGELOG.md",
        "crates-notes.md",
        "Cargo.toml.bak",
        "studies/s/claims.json",
    ] {
        assert!(!drain::touches_build(&paths(&[no])), "{no}");
    }
    assert!(!drain::touches_build(&[]));
}

#[test]
fn the_real_rebuild_runs_the_checkouts_setup_script_and_reports_its_output_when_it_fails() {
    let fx = Fixture::new();
    let athena = fx.athena(Scenario::default().script());
    let lander = RecordingLander::default();
    let steps = RealSteps {
        athena: &athena,
        ui: &Quiet,
        page: &StubPage,
        lander: &lander,
    };
    // A repository that is not Athena's source has no setup.sh: nothing is built.
    assert_eq!(steps.rebuild(), Ok(Rebuild::NotApplicable));

    write(
        fx.root(),
        &[("setup.sh", "echo built > built-here.txt\necho installing\n")],
    );
    assert_eq!(steps.rebuild(), Ok(Rebuild::Installed));
    assert_eq!(fx.file("built-here.txt").as_deref(), Some("built\n"));

    write(
        fx.root(),
        &[(
            "setup.sh",
            "echo compiling athena-cli\necho 'error: could not compile' >&2\nexit 3\n",
        )],
    );
    let failure = steps.rebuild().unwrap_err();
    for needle in [
        "exit status: 3",
        "compiling athena-cli",
        "error: could not compile",
    ] {
        assert!(failure.contains(needle), "{needle}: {failure}");
    }
}

/// Commits `files` to the demo repository.
fn commit_files(fx: &Fixture, files: &[(&str, &str)], message: &str) {
    write(fx.root(), files);
    fx.git.run(["add", "-A"]).unwrap();
    fx.git.run(["commit", "-q", "-m", message]).unwrap();
}

fn stale_lines(text: &str) -> usize {
    text.lines()
        .filter(|l| l.starts_with("stale build"))
        .count()
}

/// A script that stands in for the installed `athena`: it prints the version line naming `commit`.
fn version_script(commit: &str) -> String {
    format!("#!/bin/sh\necho 'athena 0.1.0 (commit {commit})'\n")
}

#[test]
fn installed_build_stale_is_some_only_for_a_binary_naming_a_commit_behind_head() {
    let fx = Fixture::new();
    let athena = fx.athena(Scenario::default().script());
    let old = fx.head();
    commit_files(
        &fx,
        &[("crates/demo/src/lib.rs", "pub fn two() {}\n")],
        "Change the code",
    );
    let head = fx.head();
    let bin = tempfile::tempdir().unwrap();
    let script = |name: &str, body: &str| {
        let path = bin.path().join(name);
        athena_testkit::write_executable(&path, body);
        path
    };

    // Behind: exactly the line the start check prints for those two commits.
    let expected = athena_core::status::stale_build_line(&fx.git, &old, &head).unwrap();
    assert_eq!(
        drain::installed_build_stale(&athena, &script("behind", &version_script(&old))),
        Some(expected)
    );
    // Not behind, or nothing to compare: no line.
    for (name, body) in [
        ("current", version_script(&head)),
        ("unnamed", version_script("unknown")),
        ("fails", "#!/bin/sh\nexit 1\n".to_string()),
        ("silent", "#!/bin/sh\n".to_string()),
    ] {
        assert_eq!(
            drain::installed_build_stale(&athena, &script(name, &body)),
            None,
            "{name}"
        );
    }
    assert_eq!(
        drain::installed_build_stale(&athena, &bin.path().join("missing")),
        None
    );
}

/// The real check, through a binary that names the commit `setup.sh` built it from. The installed binary is
/// found through `ATHENA_HOME`, which a test cannot set in its own process (`unsafe_code` is denied), so the
/// test runs itself again with that variable set and the child does the work.
#[test]
fn real_steps_and_the_restart_command_see_a_stale_installed_binary() {
    const CHILD: &str = "ATHENA_TEST_REAL_BUILD_CHILD";
    if std::env::var_os(CHILD).is_none() {
        let home = tempfile::tempdir().unwrap();
        let out = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "real_steps_and_the_restart_command_see_a_stale_installed_binary",
                "--test-threads=1",
            ])
            .env("ATHENA_HOME", home.path())
            .env(CHILD, "1")
            .output()
            .unwrap();
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(out.status.success(), "{text}");
        assert!(text.contains("1 passed"), "the child ran the test: {text}");
        return;
    }

    let home = std::path::PathBuf::from(std::env::var_os("ATHENA_HOME").unwrap());
    let fx = Fixture::new();
    let athena = fx.athena(Scenario::default().script());
    let lander = RecordingLander::default();
    let steps = RealSteps {
        athena: &athena,
        ui: &Quiet,
        page: &StubPage,
        lander: &lander,
    };
    let restart = drain::RealLifecycle {
        athena: &athena,
        limits: limits(9.0),
        json: false,
    };
    // The build script records the commit it builds from; the installed binary reports it.
    commit_files(
        &fx,
        &[(
            "setup.sh",
            "git rev-parse HEAD > \"$ATHENA_HOME/built-from\"\n",
        )],
        "Add the build script",
    );
    std::fs::create_dir_all(home.join("bin")).unwrap();
    athena_testkit::write_executable(
        home.join("bin/athena"),
        "#!/bin/sh\necho \"athena 0.1.0 (commit $(cat \"$ATHENA_HOME/built-from\"))\"\n",
    );
    let first = fx.head();
    assert_eq!(steps.rebuild(), Ok(Rebuild::Installed));
    assert_eq!(steps.build_stale(), None);

    // A landing changes the code: the installed build is behind, and both ask the same question.
    commit_files(
        &fx,
        &[("crates/demo/src/lib.rs", "pub fn two() {}\n")],
        "Change the code",
    );
    let second = fx.head();
    let line = athena_core::status::stale_build_line(&fx.git, &first, &second).unwrap();
    assert_eq!(steps.build_stale().as_deref(), Some(line.as_str()));
    assert!(
        line.contains(&first[..12]) && line.contains(&second[..12]),
        "{line}"
    );
    assert_eq!(drain::Lifecycle::installed_stale(&restart), Some(line));

    // The rebuild installs the checkout's head, and then nothing is behind.
    assert_eq!(steps.rebuild(), Ok(Rebuild::Installed));
    assert_eq!(steps.build_stale(), None);
    assert_eq!(drain::Lifecycle::installed_stale(&restart), None);

    // A change to docs alone leaves the build current.
    commit_files(&fx, &[("docs/notes.md", "notes\n")], "Change the docs");
    assert_eq!(steps.build_stale(), None);

    // With no `setup.sh` nothing can be built, so the loop is not told the build is behind.
    commit_files(
        &fx,
        &[("crates/demo/src/lib.rs", "pub fn three() {}\n")],
        "Change the code again",
    );
    assert!(drain::Lifecycle::installed_stale(&restart).is_some());
    std::fs::remove_file(fx.root().join("setup.sh")).unwrap();
    assert_eq!(steps.build_stale(), None);
}

#[test]
fn status_prints_the_stale_build_line_after_a_crates_change_and_none_after_docs_or_records_changes()
{
    let fx = Fixture::new();
    let mut athena = fx.athena(Scenario::default().script());
    athena.build.source_commit = fx.head();
    let built_from = fx.head();
    let show = |athena: &Athena| display::status(&athena.status().unwrap());

    // Built from HEAD: nothing is stale.
    assert!(athena.status().unwrap().stale_build.is_none());
    assert_eq!(stale_lines(&show(&athena)), 0);

    // Docs and records change after the build: the binary is not older for the paths it is built from.
    commit_files(
        &fx,
        &[
            ("docs/notes.md", "a note\n"),
            ("records/notes.md", "a note\n"),
        ],
        "Change docs and records",
    );
    assert_ne!(fx.head(), built_from);
    assert!(athena.status().unwrap().stale_build.is_none());
    assert_eq!(stale_lines(&show(&athena)), 0);
    assert!(athena.stale_build().is_none());

    // A crates/ file changes after the build: one line, naming both commits.
    commit_files(
        &fx,
        &[("crates/demo/src/lib.rs", "pub fn two() {}\n")],
        "Change a crate",
    );
    let text = show(&athena);
    assert_eq!(stale_lines(&text), 1, "{text}");
    let line = athena.status().unwrap().stale_build.unwrap();
    assert!(
        line.contains(&built_from[..12]) && line.contains(&fx.head()[..12]),
        "{line}"
    );
    assert!(text.contains(&line), "{text}");
    assert_eq!(athena.stale_build(), Some(line));

    // Each other watched path counts too.
    for path in [
        "xtask/src/main.rs",
        "Cargo.toml",
        "Cargo.lock",
        "setup.sh",
        "rust-toolchain.toml",
        "docs/system-facts.md",
        "defaults.toml",
        "athena.toml",
    ] {
        let mut athena = fx.athena(Scenario::default().script());
        athena.build.source_commit = fx.head();
        assert!(athena.stale_build().is_none(), "{path}: built from HEAD");
        commit_files(&fx, &[(path, "changed\n")], "Change a build file");
        assert!(athena.stale_build().is_some(), "{path}");
    }

    // Once the binary is built from HEAD, or names no commit, there is no line.
    athena.build.source_commit = fx.head();
    assert!(athena.status().unwrap().stale_build.is_none());
    athena.build.source_commit = "unknown".into();
    assert!(athena.stale_build().is_none());
}

#[test]
fn drain_help_documents_the_flags_and_lists_every_stop_reason() {
    let out = Command::new(env!("CARGO_BIN_EXE_athena"))
        .args(["drain", "--help"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let help = String::from_utf8_lossy(&out.stdout);
    for flag in ["--budget", "--rating-threshold", "--job-limit", "--json"] {
        assert!(help.contains(flag), "{flag}: {help}");
    }
    for stop in Stop::ALL {
        assert!(help.contains(stop.label()), "{}: {help}", stop.label());
    }
    // Both rules for "target met" are in the help text.
    for needle in [
        "did not change the outcome",
        "studies/",
        "pinned source",
        "contradicted or omitted",
    ] {
        assert!(help.contains(needle), "{needle}: {help}");
    }
    // The budget is required.
    let out = Command::new(env!("CARGO_BIN_EXE_athena"))
        .arg("drain")
        .output()
        .unwrap();
    assert!(!out.status.success());
}

#[test]
fn priority_help_and_the_drain_help_mention_urgent_and_the_command() {
    let help_of = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_athena"))
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success());
        String::from_utf8_lossy(&out.stdout).into_owned()
    };
    let help = help_of(&["priority", "--help"]);
    for needle in ["urgent", "high", "normal", "low", "queued"] {
        assert!(help.contains(needle), "{needle}: {help}");
    }
    assert!(help_of(&["--help"]).contains("priority"));
    let drain = help_of(&["drain", "--help"]);
    assert!(
        drain.contains("urgent") && drain.contains("athena priority"),
        "{drain}"
    );
}

// ---------------------------------------------------------------------------------------------------------
// Against the fake agent

struct StubPage;

impl Page for StubPage {
    fn fetch(&self, _: &str) -> anyhow::Result<String> {
        Ok("<h1>Start here</h1><p>firstmate hands work to agents.</p>".into())
    }
}

/// A land step that records the job and how many ratings existed when it was asked.
#[derive(Default)]
struct RecordingLander(std::sync::Mutex<Vec<(String, usize)>>);

impl Lander for RecordingLander {
    fn land(&self, athena: &Athena, job: &str, _: &dyn athena_core::Ui) -> Landing {
        let ratings = Records::load(&athena.git, &athena.head().unwrap())
            .unwrap()
            .audience_ratings
            .len();
        self.0.lock().unwrap().push((job.to_string(), ratings));
        // `RealSteps` replaces this with the paths the job's candidate changed.
        Landing::Landed {
            changed: Vec::new(),
        }
    }
}

/// Commits a request on the steward's channel, as the steward's queue does, and returns its job id.
fn queue_steward_request(athena: &Athena, text: &str) -> String {
    let change = ProposedChange {
        kind: WorkItemKind::RepeatedFailure,
        key: "repeated-failure:docs".into(),
        title: "A repeated failure".into(),
        rung: Ladder::Implementation,
        source: Reference::path("records/jobs"),
        evidence: Vec::new(),
        request: text.into(),
        brief: None,
    };
    let queued =
        athena_core::steward::Applier::apply(&RequestQueue, &change, &BTreeSet::new()).unwrap();
    let committer = Committer {
        git: &athena.git,
        state: &athena.state,
    };
    committer
        .commit_records(
            std::slice::from_ref(&queued.file),
            &message(
                "Queue a request",
                "A request on the steward's channel.",
                &[("Athena-Job", queued.job.as_str().to_string())],
            ),
        )
        .unwrap();
    queued.job.as_str().to_string()
}

#[test]
fn the_real_steps_work_a_queued_request_land_it_and_only_then_rate_the_page() {
    let fx = Fixture::new();
    let scenario = rated_scenario();
    let invocations = scenario.invocations.clone();
    let athena = fx.athena(scenario.script());
    let job = queue_steward_request(&athena, "Add a greeting to the README.");

    let lander = RecordingLander::default();
    let steps = RealSteps {
        athena: &athena,
        ui: &Quiet,
        page: &StubPage,
        lander: &lander,
    };
    let queue = steps.queue().unwrap();
    assert_eq!(
        queue
            .items
            .iter()
            .map(|i| i.job.as_str())
            .collect::<Vec<_>>(),
        [job.as_str()]
    );
    assert!(queue.waiting.is_empty());
    assert!(steps.caps().unwrap().run > 0.0);

    let report = drain::drain(&steps, limits(100.0), &Quiet).unwrap();
    assert_eq!(report.stop, Stop::TargetMet, "{}", display::drain(&report));
    assert_eq!(report.landed, 1);
    // The land step was asked once, for the job, before any rating existed.
    assert_eq!(*lander.0.lock().unwrap(), [(job.clone(), 0)]);
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    assert_eq!(
        records.audience_ratings.len(),
        1,
        "rated once, after landing"
    );
    assert!(report.rating.unwrap().after_landing);
    assert!(report.spent_usd > 0.0);
    assert_eq!(report.jobs[0].outcome, "passed");
    assert!(
        invocations
            .lock()
            .unwrap()
            .contains(&athena_data::records::Role::Audience)
    );
}

/// A queued request that has been worked on `main`, and the tip `main` had before it ran.
fn worked_request(fx: &Fixture, athena: &Athena, lander: &RecordingLander) -> (String, String) {
    let job = queue_steward_request(athena, "Add a greeting to the README.");
    let before = fx.head();
    let steps = RealSteps {
        athena,
        ui: &Quiet,
        page: &StubPage,
        lander,
    };
    // One drain works the request and asks the lander once, with HEAD on `main`.
    let report = drain::drain(&steps, limits(100.0), &Quiet).unwrap();
    assert_eq!(report.landed, 1, "{}", display::drain(&report));
    assert_eq!(lander.0.lock().unwrap().len(), 1);
    (job, before)
}

#[test]
fn the_drain_step_refuses_to_land_from_a_detached_head() {
    // A hand command left HEAD detached in the drain's working copy. The landing step used to reach the
    // lander and fail as a missing verification; it must stop first, naming the HEAD and the branch.
    let fx = Fixture::new();
    let athena = fx.athena(rated_scenario().script());
    let lander = RecordingLander::default();
    let (job, before) = worked_request(&fx, &athena, &lander);
    let steps = RealSteps {
        athena: &athena,
        ui: &Quiet,
        page: &StubPage,
        lander: &lander,
    };
    let tip = fx.head();

    // Detached at the tip: the job's records are here, so the dispatch branch is read from them.
    fx.git.run(["checkout", "-q", "--detach"]).unwrap();
    let Landing::NotLanded(why) = steps.land(&job) else {
        panic!("a detached HEAD must not land");
    };
    assert!(why.contains("detached") && why.contains("`main`"), "{why}");
    assert!(why.contains(&tip[..12]), "{why}");
    assert!(!why.contains("verification"), "{why}");

    // Detached on the commit before the job: its records are absent, and `main` still names the branch.
    fx.git.run(["checkout", "-q", "--detach", &before]).unwrap();
    let Landing::NotLanded(why) = steps.land(&job) else {
        panic!("a detached HEAD must not land");
    };
    assert!(why.contains("detached") && why.contains("`main`"), "{why}");
    assert!(why.contains(&before[..12]), "{why}");

    assert_eq!(lander.0.lock().unwrap().len(), 1, "the lander was reached");
    assert_eq!(fx.git.run(["rev-parse", "main"]).unwrap().trim(), tip);
}

#[test]
fn the_drain_step_refuses_to_land_from_another_branch() {
    let fx = Fixture::new();
    let athena = fx.athena(rated_scenario().script());
    let lander = RecordingLander::default();
    let (job, _) = worked_request(&fx, &athena, &lander);
    let steps = RealSteps {
        athena: &athena,
        ui: &Quiet,
        page: &StubPage,
        lander: &lander,
    };
    fx.git.run(["checkout", "-q", "-b", "other"]).unwrap();
    let Landing::NotLanded(why) = steps.land(&job) else {
        panic!("another branch must not land");
    };
    assert!(why.contains("`other`") && why.contains("`main`"), "{why}");
    assert_eq!(lander.0.lock().unwrap().len(), 1, "the lander was reached");
}

#[test]
fn the_drain_step_lands_from_the_dispatch_branch() {
    let fx = Fixture::new();
    let athena = fx.athena(rated_scenario().script());
    let lander = RecordingLander::default();
    let (job, _) = worked_request(&fx, &athena, &lander);
    let steps = RealSteps {
        athena: &athena,
        ui: &Quiet,
        page: &StubPage,
        lander: &lander,
    };
    assert_eq!(fx.git.current_branch().unwrap().as_deref(), Some("main"));
    assert!(matches!(steps.land(&job), Landing::Landed { .. }));
    assert_eq!(lander.0.lock().unwrap().len(), 2);
}

/// An idle job whose build directory the tests plant.
const IDLE_JOB: &str = "20260101-000000-abcd";

/// Free space as the test sets it: the bytes in `<state>/simulated_free`, or plenty when the file is absent.
/// While the planted idle job still has a `target/`, only 3 GB are free, so removing it frees the space.
fn simulated_free(state: &Path) -> std::io::Result<u64> {
    if state.join("jobs").join(IDLE_JOB).join("target").exists() {
        return Ok(3_000_000_000);
    }
    match std::fs::read_to_string(state.join("simulated_free")) {
        Ok(text) => text.trim().parse().map_err(std::io::Error::other),
        Err(_) => Ok(500_000_000_000),
    }
}

/// A fixture whose configuration asks for 10 GB free, as the guard's own tests need. The shared test
/// configuration sets no minimum; these tests read their free space from `simulated_free`, never from the disk.
fn disk_fixture() -> Fixture {
    Fixture::with_config(&with_min_free_gb(&test_config(), 10))
}

/// Plants an idle job with a build directory and a source file, under the state directory `state`.
fn plant_idle_job(state: &Path) {
    let dir = state.join("jobs").join(IDLE_JOB);
    std::fs::create_dir_all(dir.join("target/debug")).unwrap();
    std::fs::write(dir.join("target/debug/big"), vec![7u8; 100_000]).unwrap();
    std::fs::create_dir_all(dir.join("work")).unwrap();
    std::fs::write(dir.join("work/main.rs"), b"fn main() {}").unwrap();
}

fn position(lines: &[String], prefix: &str) -> usize {
    lines
        .iter()
        .position(|l| l.starts_with(prefix))
        .unwrap_or_else(|| panic!("no line starts with {prefix:?}: {lines:#?}"))
}

/// Reads and then runs one job under `simulated_free`, wrapping the script with `at_producer`, which runs when
/// the producer is called (after dispatch, before the checks). Returns the athena, the job and the lines.
fn go_with_disk(
    fx: &Fixture,
    at_producer: impl Fn() + Send + Sync + 'static,
) -> (Athena, athena_data::JobId, Lines) {
    let inner = Scenario::default().script();
    let script: Script = Box::new(move |spec| {
        if spec.role == Role::Producer {
            at_producer();
        }
        inner(spec)
    });
    let mut athena = fx.athena(script);
    athena.state = athena.state.clone().with_free_space(simulated_free);
    let lines = Lines::default();
    let proposal = athena.ask("add a greeting to the readme", &lines).unwrap();
    (athena, proposal.job, lines)
}

fn lines_of(lines: &Lines) -> Vec<String> {
    lines.0.lock().unwrap().clone()
}

#[test]
fn low_disk_at_dispatch_removes_idle_build_directories_first_and_then_dispatches() {
    let fx = disk_fixture();
    let (athena, job, lines) = go_with_disk(&fx, || {});
    plant_idle_job(athena.state.root());
    athena.go(job.as_str(), AcceptedBy::User, &lines).unwrap();

    let said = lines_of(&lines);
    let swept = position(
        &said,
        &format!("disk       removed build directory of job {IDLE_JOB}"),
    );
    let dispatched = position(&said, "dispatched ");
    let checks = position(&said, "checks     ");
    assert!(
        swept < dispatched,
        "cleanup comes before dispatch: {said:#?}"
    );
    assert!(dispatched < checks, "{said:#?}");
    let idle = athena
        .state
        .job_dir(&athena_data::JobId::parse(IDLE_JOB).unwrap());
    assert!(!idle.join("target").exists());
    assert!(idle.join("work/main.rs").exists(), "source is kept");
}

#[test]
fn low_disk_after_the_producer_removes_idle_build_directories_before_the_checks_run() {
    let fx = disk_fixture();
    let root = fx.state.path().join("repo");
    let (athena, job, lines) = go_with_disk(&fx, move || plant_idle_job(&root));
    athena.go(job.as_str(), AcceptedBy::User, &lines).unwrap();

    let said = lines_of(&lines);
    let dispatched = position(&said, "dispatched ");
    let swept = position(
        &said,
        &format!("disk       removed build directory of job {IDLE_JOB}"),
    );
    let checks = position(&said, "checks     ");
    assert!(dispatched < swept && swept < checks, "{said:#?}");
    assert!(
        !athena
            .state
            .job_dir(&athena_data::JobId::parse(IDLE_JOB).unwrap())
            .join("target")
            .exists()
    );
}

#[test]
fn low_disk_at_dispatch_that_cleanup_does_not_cure_holds_the_job_queued_and_not_rejected() {
    let fx = disk_fixture();
    let (athena, job, lines) = go_with_disk(&fx, || {});
    set_free(&athena, 3_000_000_000);
    plant_idle_job(athena.state.root());

    let error = athena
        .go(job.as_str(), AcceptedBy::User, &lines)
        .expect_err("held");
    let low = error
        .downcast_ref::<athena_core::disk::LowDisk>()
        .expect("a low-disk hold, not another error");
    assert_eq!((low.free, low.required), (3_000_000_000, 10_000_000_000));
    assert!(
        format!("{error}").contains("environment: low disk: 3.0 GB free, 10.0 GB required"),
        "{error}"
    );
    let said = lines_of(&lines);
    // The idle build directory was removed first; nothing was dispatched.
    position(
        &said,
        &format!("disk       removed build directory of job {IDLE_JOB}"),
    );
    assert!(
        !said.iter().any(|l| l.starts_with("dispatched ")),
        "{said:#?}"
    );
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    let held = &records.jobs[job.as_str()];
    assert_eq!(held.state(), JobState::Proposed, "queued, not rejected");
    assert!(held.job.is_none() && held.outcome.is_none());
    let status = athena.status().unwrap();
    let line = status.open.iter().find(|j| j.id == job.as_str()).unwrap();
    assert_eq!(
        line.hold.as_deref(),
        Some("environment: low disk: 3.0 GB free, 10.0 GB required")
    );
    let shown = display::status(&status);
    assert!(
        shown.contains("environment: low disk: 3.0 GB free, 10.0 GB required"),
        "{shown}"
    );
}

#[test]
fn low_disk_before_the_checks_holds_the_job_and_a_retry_with_space_runs_the_checks() {
    let fx = disk_fixture();
    let root = fx.state.path().join("repo");
    let flag = root.join("low_at_producer");
    let (low_flag, free_file) = (flag.clone(), root.join("simulated_free"));
    let (athena, job, lines) = go_with_disk(&fx, move || {
        if low_flag.exists() {
            std::fs::write(&free_file, "3000000000").unwrap();
        }
    });
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(&flag, "").unwrap();

    let error = athena
        .go(job.as_str(), AcceptedBy::User, &lines)
        .expect_err("low space before the checks holds the job");
    let low = error
        .downcast_ref::<athena_core::disk::LowDisk>()
        .expect("a low-disk hold, not another error");
    assert_eq!((low.free, low.required), (3_000_000_000, 10_000_000_000));
    let said = lines_of(&lines);
    assert!(
        !said.iter().any(|l| l.starts_with("checks     ")),
        "no check ran: {said:#?}"
    );
    assert!(
        !said.iter().any(|l| l.contains("athena retry")),
        "no one is told to retry: {said:#?}"
    );
    assert_eq!(
        athena_core::disk::read_hold(&athena.state, &job),
        Some(*low),
        "the hold marker names the amounts"
    );
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    let held = &records.jobs[job.as_str()];
    assert_eq!(held.state(), JobState::Dispatched, "held, not failed");
    assert!(held.outcome.is_none() && held.latest_score().is_none());

    // Space is freed: `athena retry` reads the job again and its run goes on to the checks.
    std::fs::remove_file(&flag).unwrap();
    std::fs::remove_file(root.join("simulated_free")).unwrap();
    let retry_lines = Lines::default();
    let (proposal, _) = athena.retry(job.as_str(), &retry_lines).unwrap();
    assert_ne!(proposal.job, job);
    let result = athena
        .go(proposal.job.as_str(), AcceptedBy::User, &retry_lines)
        .unwrap();
    let GoResult::Finished(finished) = result else {
        panic!("expected the retried job to finish");
    };
    assert_eq!(finished.state, OutcomeState::Landed, "{}", finished.reason);
    assert!(
        lines_of(&retry_lines)
            .iter()
            .any(|l| l.starts_with("checks     ")),
        "the checks ran"
    );
}

/// Free space that drops once the checks have passed: plenty until a job's resume mark is at the verifier
/// stage (`athena_core::test_support::verifier_stage_reached`), which is written after the checks. This is what
/// a build filling the disk during the checks looks like to the gate before the verifier.
fn low_once_verifying(state: &Path) -> std::io::Result<u64> {
    Ok(
        if athena_core::test_support::verifier_stage_reached(state) {
            3_000_000_000
        } else {
            500_000_000_000
        },
    )
}

#[test]
fn low_disk_after_the_checks_holds_the_job_before_the_verifier_runs() {
    let fx = disk_fixture();
    let verifier_calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counted = verifier_calls.clone();
    let inner = Scenario::default().script();
    let script: Script = Box::new(move |spec| {
        if spec.role == Role::Verifier {
            counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
        inner(spec)
    });
    let mut athena = fx.athena(script);
    athena.state = athena.state.clone().with_free_space(low_once_verifying);
    let lines = Lines::default();
    let job = athena
        .ask("add a greeting to the readme", &lines)
        .unwrap()
        .job;

    // The environment is short, not the work: the job is held, with the amounts, and nobody is told to retry.
    let error = athena
        .go(job.as_str(), AcceptedBy::User, &lines)
        .expect_err("low space before the verifier holds the job");
    let low = error
        .downcast_ref::<athena_core::disk::LowDisk>()
        .expect("a low-disk hold, not another error");
    assert_eq!((low.free, low.required), (3_000_000_000, 10_000_000_000));
    // The checks ran first; the verifier agent never did.
    let said = lines_of(&lines);
    position(&said, "checks     ");
    assert!(
        !said.iter().any(|l| l.contains("athena retry")),
        "{said:#?}"
    );
    assert!(
        !said.iter().any(|l| l.starts_with("verifier   ")),
        "{said:#?}"
    );
    assert_eq!(
        verifier_calls.load(std::sync::atomic::Ordering::SeqCst),
        0,
        "the verifier agent was not invoked"
    );
    // No verdict was recorded.
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    let held = &records.jobs[job.as_str()];
    assert_eq!(held.state(), JobState::Dispatched, "held, not failed");
    assert!(held.outcome.is_none() && held.latest_score().is_none());
    assert!(held.verification.is_none(), "no verification verdict");
    assert!(
        !held.invocations.iter().any(|i| i.role == Role::Verifier),
        "no verifier invocation is recorded"
    );
    assert_eq!(
        athena_core::disk::read_hold(&athena.state, &job),
        Some(*low)
    );
}

// --- the free-disk check of the checks stage: after the job's own build is removed, and only before a
// check runs here ---

/// A free-space reader for the checks-gate tests. Only 3 GB are free while some job still has its producer's
/// build directory (`target/produce`), or has made its verifier snapshot (`verify`) and its checks have not
/// passed yet (`verifier_stage_reached`); plenty otherwise, and always plenty once `<state>/freed` exists.
/// So space is low through the writer build and the checks stage, then recovers.
fn low_while_built_or_checking(state: &Path) -> std::io::Result<u64> {
    const LOW: u64 = 3_000_000_000;
    const PLENTY: u64 = 500_000_000_000;
    if state.join("freed").exists() {
        return Ok(PLENTY);
    }
    let any_job_has = |inside: &str| {
        std::fs::read_dir(state.join("jobs"))
            .map(|dirs| dirs.flatten().any(|e| e.path().join(inside).exists()))
            .unwrap_or(false)
    };
    let checking =
        any_job_has("verify") && !athena_core::test_support::verifier_stage_reached(state);
    Ok(if any_job_has("target/produce") || checking {
        LOW
    } else {
        PLENTY
    })
}

/// A script whose producer leaves a build directory (`jobs/<job>/target/produce/debug/big`) behind, as a real
/// writer build does, under the state directory `state`.
fn script_leaving_a_build(state: std::path::PathBuf) -> Script {
    let inner = Scenario::default().script();
    Box::new(move |spec| {
        if spec.role == Role::Producer {
            let build = state
                .join("jobs")
                .join(&spec.job)
                .join("target/produce/debug");
            std::fs::create_dir_all(&build).unwrap();
            std::fs::write(build.join("big"), vec![7u8; 100_000]).unwrap();
        }
        inner(spec)
    })
}

#[test]
fn low_disk_from_the_writer_build_is_cleared_before_the_checks_gate_so_the_job_is_not_held() {
    let fx = disk_fixture();
    let mut athena = fx.athena(script_leaving_a_build(fx.state.path().join("repo")));
    athena.state = athena
        .state
        .clone()
        .with_free_space(athena_core::test_support::low_once_built);
    let lines = Lines::default();
    let job = athena
        .ask("add a greeting to the readme", &lines)
        .unwrap()
        .job;

    // The writer build alone takes the free space under the 10 GB minimum. With the build removed first the
    // gate finds enough, so the job is not held and the checks run to a verdict.
    let result = athena
        .go(job.as_str(), AcceptedBy::User, &lines)
        .expect("the job is not held for the disk");
    let GoResult::Finished(finished) = result else {
        panic!("expected the job to finish");
    };
    assert_eq!(finished.state, OutcomeState::Landed, "{}", finished.reason);
    assert!(
        !athena.state.produce_dir(&job).exists(),
        "the build is gone"
    );
    let said = lines_of(&lines);
    let removed = position(&said, "disk       removed the producer's build directory");
    let checks = position(&said, "checks     ");
    assert!(removed < checks, "{said:#?}");
    assert!(
        !said.iter().any(|l| l.starts_with("held       ")),
        "{said:#?}"
    );
}

const GITHUB: &str = "https://github.com/owner/repo";

/// One `go` of a job whose repository checks with the three names of the CI workflow (so the route reads the
/// CI result first), under [`low_while_built_or_checking`], with the writer build left behind. `origin` is the
/// repository's `origin` remote (none when `None`). With one, the fake remote and host and a fake `gh`
/// answering `answer` are installed for the whole run, so nothing reaches a network.
struct GateRun {
    fx: Fixture,
    athena: Athena,
    job: athena_data::JobId,
    lines: Lines,
    result: anyhow::Result<GoResult>,
    early: Rc<athena_core::test_support::EarlyFake>,
    replies: Rc<athena_core::test_support::CiReplies>,
}

fn gate_run(origin: Option<&str>, answer: athena_core::test_support::CiAnswer) -> GateRun {
    let ok = "echo 'test result: ok. 1 passed; 0 failed; 0 ignored'";
    let config = with_min_free_gb(
        &config_with_change_checks(&[
            ("fmt", &["sh", "-c", "true"]),
            ("clippy", &["sh", "-c", "true"]),
            ("test", &["sh", "-c", ok]),
        ]),
        10,
    );
    let fx = Fixture::with_config(&config);
    if let Some(url) = origin {
        fx.git.run(["remote", "add", "origin", url]).unwrap();
    }
    let mut athena = fx.athena(script_leaving_a_build(fx.state.path().join("repo")));
    athena.state = athena
        .state
        .clone()
        .with_free_space(low_while_built_or_checking);
    let lines = Lines::default();
    let job = athena
        .ask("add a greeting to the readme", &lines)
        .unwrap()
        .job;
    let early = athena_core::test_support::EarlyFake::new(|| 0);
    let replies = athena_core::test_support::CiReplies::new(answer);
    let _fakes = athena_core::test_support::install_github_fakes(early.clone(), replies.clone());
    let result = athena.go(job.as_str(), AcceptedBy::User, &lines);
    GateRun {
        fx,
        athena,
        job,
        lines,
        result,
        early,
        replies,
    }
}

impl GateRun {
    /// The error of a job held for the disk, with the same state checks for each hold: the job is dispatched
    /// with no outcome, the hold is recorded, no check ran, and the verifier's snapshot is gone.
    fn assert_held_before_the_local_run(&self) {
        let error = self.result.as_ref().expect_err("held for the disk");
        let low = error
            .downcast_ref::<athena_core::disk::LowDisk>()
            .expect("a low-disk hold, not another error");
        assert_eq!((low.free, low.required), (3_000_000_000, 10_000_000_000));
        let said = lines_of(&self.lines);
        assert!(
            !said.iter().any(|l| l.starts_with("checks     ")),
            "no check ran: {said:#?}"
        );
        // The writer build went first, then the gate looked and held.
        let removed = position(&said, "disk       removed the producer's build directory");
        let held = position(&said, "held       ");
        assert!(removed < held, "{said:#?}");
        assert!(!self.athena.state.produce_dir(&self.job).exists());
        assert!(!self.athena.state.job_dir(&self.job).join("verify").exists());
        assert_eq!(
            athena_core::disk::read_hold(&self.athena.state, &self.job),
            Some(*low)
        );
        let records = Records::load(&self.fx.git, &self.fx.head()).unwrap();
        let held = &records.jobs[self.job.as_str()];
        assert_eq!(held.state(), JobState::Dispatched, "held, not failed");
        assert!(held.outcome.is_none() && held.latest_score().is_none());
    }

    /// Space comes back: `athena retry` reads the job again and its run goes on to the checks and lands.
    fn assert_a_retry_with_space_runs_the_checks(&self) {
        std::fs::write(self.athena.state.root().join("freed"), "").unwrap();
        let lines = Lines::default();
        let (proposal, _) = self.athena.retry(self.job.as_str(), &lines).unwrap();
        assert_ne!(proposal.job, self.job);
        let _fakes = athena_core::test_support::install_github_fakes(
            self.early.clone(),
            self.replies.clone(),
        );
        let result = self
            .athena
            .go(proposal.job.as_str(), AcceptedBy::User, &lines)
            .unwrap();
        let GoResult::Finished(finished) = result else {
            panic!("expected the retried job to finish");
        };
        assert_eq!(finished.state, OutcomeState::Landed, "{}", finished.reason);
        assert!(
            lines_of(&lines)
                .iter()
                .any(|l| l.starts_with("checks     ")),
            "the checks ran"
        );
    }
}

#[test]
fn low_disk_with_a_green_ci_run_does_not_hold_the_checks_stage() {
    let run = gate_run(Some(GITHUB), athena_core::test_support::CiAnswer::Green);
    let GoResult::Finished(finished) = run.result.as_ref().expect("not held for the disk") else {
        panic!("expected the job to finish");
    };
    assert_eq!(finished.state, OutcomeState::Landed, "{}", finished.reason);
    let said = lines_of(&run.lines);
    // The CI result stands in for the checks: no check ran here, so the free-disk check never applied.
    position(&said, "ci         checks reused from");
    position(&said, "checks     ");
    assert!(
        !said.iter().any(|l| l.starts_with("held       ")),
        "{said:#?}"
    );
    assert!(
        !run.replies.asked.borrow().is_empty(),
        "the CI source read the fake gh"
    );
    assert_eq!(run.early.ci_of("push").len(), 1, "{:?}", run.early);
    assert!(!run.athena.state.produce_dir(&run.job).exists());
}

#[test]
fn low_disk_with_no_ci_result_holds_before_the_local_run_and_a_retry_with_space_runs_the_checks() {
    let run = gate_run(None, athena_core::test_support::CiAnswer::NoRun);
    run.assert_held_before_the_local_run();
    assert!(
        run.replies.asked.borrow().is_empty(),
        "no origin, no CI read"
    );
    run.assert_a_retry_with_space_runs_the_checks();
}

#[test]
fn low_disk_with_a_github_origin_and_no_ci_run_holds_before_the_local_run() {
    let run = gate_run(Some(GITHUB), athena_core::test_support::CiAnswer::NoRun);
    run.assert_held_before_the_local_run();
    assert!(
        !run.replies.asked.borrow().is_empty(),
        "the CI source was read and found no run"
    );
    run.assert_a_retry_with_space_runs_the_checks();
}

/// Sets the simulated free space to `bytes`.
fn set_free(athena: &Athena, bytes: u64) {
    std::fs::create_dir_all(athena.state.root()).unwrap();
    std::fs::write(
        athena.state.root().join("simulated_free"),
        bytes.to_string(),
    )
    .unwrap();
}

#[test]
fn the_real_steps_hold_a_job_on_low_disk_without_a_failure_and_a_later_drain_runs_the_same_job() {
    let fx = disk_fixture();
    let scenario = rated_scenario();
    let mut athena = fx.athena(scenario.script());
    athena.state = athena.state.clone().with_free_space(simulated_free);
    let job = queue_steward_request(&athena, "Add a greeting to the README.");
    set_free(&athena, 3_000_000_000);

    let lander = RecordingLander::default();
    let steps = real_steps(&athena, &lander);
    let lines = Lines::default();
    let steps = RealSteps {
        ui: &lines,
        ..steps
    };

    // First drain: the disk is low, so the job is held. It is not a failure, not rejected, not dispatched.
    let first = drain::drain(&steps, work_everything(), &Quiet).unwrap();
    let text = display::drain(&first);
    assert_eq!(first.landed, 0);
    assert_eq!(first.jobs.len(), 1, "{text}");
    assert_eq!(first.jobs[0].outcome, "environment: low disk");
    assert_eq!(first.jobs[0].job, job, "attempted once, not retried");
    for needle in ["environment: low disk", "3.0 GB", "10.0 GB"] {
        assert!(text.contains(needle), "{needle}: {text}");
    }
    assert!(lander.0.lock().unwrap().is_empty());
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    assert_eq!(
        records.jobs[&job].state(),
        JobState::Proposed,
        "still queued"
    );
    assert!(records.jobs[&job].outcome.is_none());
    assert!(records.jobs[&job].job.is_none(), "never dispatched");
    // Status shows the hold and both amounts.
    let status = display::status(&athena.status().unwrap());
    for needle in ["environment: low disk", "3.0 GB free", "10.0 GB required"] {
        assert!(status.contains(needle), "{needle}: {status}");
    }

    // Space is free again: a later drain runs the same job to a verdict.
    set_free(&athena, 500_000_000_000);
    let second = drain::drain(&steps, work_everything(), &Quiet).unwrap();
    assert_eq!(second.jobs.len(), 1, "{}", display::drain(&second));
    assert_eq!(second.jobs[0].job, job, "the same job, not a new one");
    assert_eq!(second.jobs[0].outcome, "passed");
    assert_eq!(second.landed, 1);
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    assert!(
        records.jobs[&job].outcome.is_some(),
        "the job has a verdict"
    );
    assert!(
        !athena
            .state
            .hold_file(&records.jobs[&job].id().clone())
            .exists(),
        "the hold marker is gone"
    );
}

/// How many times each role the hold tests count ran.
#[derive(Default)]
struct RoleCalls {
    reader: std::sync::atomic::AtomicUsize,
    planner: std::sync::atomic::AtomicUsize,
    producer: std::sync::atomic::AtomicUsize,
    verifier: std::sync::atomic::AtomicUsize,
}

impl RoleCalls {
    /// The (reader, planner, producer, verifier) counts so far.
    fn all(&self) -> (usize, usize, usize, usize) {
        let get = |c: &std::sync::atomic::AtomicUsize| c.load(std::sync::atomic::Ordering::SeqCst);
        (
            get(&self.reader),
            get(&self.planner),
            get(&self.producer),
            get(&self.verifier),
        )
    }
}

/// A job built and then held for low disk space by a real drain: free space is high at dispatch and drops to
/// 3 GB when the producer runs, so the gate before the checks holds the job. The script only counts roles
/// and delegates to the scenario.
struct HeldByDisk {
    fx: Fixture,
    athena: Athena,
    calls: Arc<RoleCalls>,
    job: String,
}

fn built_then_low_disk() -> HeldByDisk {
    let fx = disk_fixture();
    let calls = Arc::new(RoleCalls::default());
    let counted = calls.clone();
    let free_file = fx.state.path().join("repo/simulated_free");
    let inner = rated_scenario().script();
    let script: Script = Box::new(move |spec| {
        let counter = match spec.role {
            Role::Reader => Some(&counted.reader),
            Role::Planner => Some(&counted.planner),
            Role::Producer => Some(&counted.producer),
            Role::Verifier => Some(&counted.verifier),
            _ => None,
        };
        if let Some(counter) = counter {
            counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
        if spec.role == Role::Producer {
            // The build fills the disk: from here on only 3 GB are free.
            std::fs::create_dir_all(free_file.parent().unwrap()).unwrap();
            std::fs::write(&free_file, "3000000000").unwrap();
        }
        inner(spec)
    });
    let mut athena = fx.athena(script);
    athena.state = athena.state.clone().with_free_space(simulated_free);
    let job = queue_steward_request(&athena, "Add a greeting to the README.");
    HeldByDisk {
        fx,
        athena,
        calls,
        job,
    }
}

#[test]
fn low_disk_after_the_build_holds_the_job_and_does_not_fail_it() {
    let held = built_then_low_disk();
    let lander = RecordingLander::default();
    let lines = Lines::default();
    let steps = RealSteps {
        ui: &lines,
        ..real_steps(&held.athena, &lander)
    };

    let first = drain::drain(&steps, work_everything(), &Quiet).unwrap();
    let text = display::drain(&first);
    assert_eq!(first.landed, 0);
    assert_eq!(first.jobs.len(), 1, "attempted once, not retried: {text}");
    assert_eq!(first.jobs[0].job, held.job);
    assert_eq!(first.jobs[0].outcome, "environment: low disk");
    for needle in ["environment: low disk", "3.0 GB", "10.0 GB"] {
        assert!(text.contains(needle), "{needle}: {text}");
    }
    let said = lines_of(&lines);
    assert!(
        !text.contains("athena retry") && !said.iter().any(|l| l.contains("athena retry")),
        "no one is told to retry: {text}\n{said:#?}"
    );
    assert!(lander.0.lock().unwrap().is_empty());

    // Held, not closed: dispatched, no verdict, no score, no outcome, and no verifier ran.
    let records = Records::load(&held.fx.git, &held.fx.head()).unwrap();
    let job = &records.jobs[&held.job];
    assert_eq!(job.state(), JobState::Dispatched);
    assert!(job.outcome.is_none() && job.latest_score().is_none());
    assert!(job.verification.is_none());
    assert!(!job.invocations.iter().any(|i| i.role == Role::Verifier));
    assert_eq!(held.calls.all().3, 0, "the verifier never ran");
    assert!(records.introspections.is_empty(), "not a work failure");
    let id = athena_data::JobId::parse(&held.job).unwrap();
    let hold = athena_core::disk::read_hold(&held.athena.state, &id).expect("a hold marker");
    assert_eq!((hold.free, hold.required), (3_000_000_000, 10_000_000_000));
}

#[test]
fn a_later_pass_resumes_the_held_job_from_its_kept_candidate() {
    let held = built_then_low_disk();
    let lander = RecordingLander::default();
    let lines = Lines::default();
    let steps = RealSteps {
        ui: &lines,
        ..real_steps(&held.athena, &lander)
    };
    let first = drain::drain(&steps, work_everything(), &Quiet).unwrap();
    assert_eq!(first.jobs[0].outcome, "environment: low disk");
    let (readers, planners, producers, _) = held.calls.all();
    assert_eq!((planners, producers), (0, 1));
    let jobs_before = Records::load(&held.fx.git, &held.fx.head())
        .unwrap()
        .jobs
        .len();

    // Space is back. Nobody runs `athena retry`: the next pass resumes the held job by itself.
    set_free(&held.athena, 500_000_000_000);
    let second = drain::drain(&steps, work_everything(), &Quiet).unwrap();
    let text = display::drain(&second);
    assert_eq!(second.landed, 1, "{text}");
    assert_eq!(second.jobs.len(), 1, "{text}");
    assert_eq!(second.jobs[0].item, held.job);
    assert_eq!(second.jobs[0].outcome, "passed", "{text}");
    let resumed = second.jobs[0].job.clone();
    assert_ne!(resumed, held.job, "the resume is one new job");
    assert_eq!(
        *lander.0.lock().unwrap().first().map(|l| &l.0).unwrap(),
        resumed
    );

    // The kept candidate was used: one more reading, and no planner or producer run.
    let (readers_after, planners_after, producers_after, verifier) = held.calls.all();
    assert_eq!(readers_after, readers + 1, "the retry's reading");
    assert_eq!((planners_after, producers_after), (planners, producers));
    assert_eq!(verifier, 1);
    let said = lines_of(&lines);
    position(
        &said,
        &format!("resume     job {} kept its candidate", held.job),
    );
    let records = Records::load(&held.fx.git, &held.fx.head()).unwrap();
    assert_eq!(records.jobs.len(), jobs_before + 1);
    let request = records.jobs[&resumed].request.as_ref().unwrap();
    assert_eq!(request.text, format!("try again on {}", held.job));
    let id = athena_data::JobId::parse(&held.job).unwrap();
    assert_eq!(athena_core::disk::read_hold(&held.athena.state, &id), None);
}

#[test]
fn a_build_slot_wait_holds_the_item_and_is_not_labelled_low_disk() {
    // One build slot and a one-second wait; the real local checks (`sh`) are what ask for the slot.
    let config = format!("{}\n[drain.pipeline]\nbuild_wait_s = 1\n", test_config());
    let fx = Fixture::with_config(&config);
    let athena = fx.athena(rated_scenario().script());
    let job = queue_steward_request(&athena, "Add a greeting to the README.");
    let id = athena_data::JobId::parse(&job).unwrap();
    // Another command holds the only build slot through the whole first pass.
    let queue = athena_core::slots::SlotQueue::new(
        athena.state.slots_dir(),
        1,
        std::time::Duration::from_secs(30),
        std::time::Duration::from_secs(600),
    );
    let holder = queue.try_acquire().unwrap().expect("the slot is free");

    let lander = RecordingLander::default();
    let lines = Lines::default();
    let steps = RealSteps {
        ui: &lines,
        ..real_steps(&athena, &lander)
    };
    let first = drain::drain(&steps, work_everything(), &Quiet).unwrap();
    let text = display::drain(&first);
    assert_eq!(first.landed, 0, "{text}");
    assert_eq!(first.jobs.len(), 1, "attempted once, not retried: {text}");
    assert_eq!(first.jobs[0].job, job);
    assert_eq!(
        first.jobs[0].outcome, "environment: build slot wait",
        "{text}"
    );
    assert_ne!(first.jobs[0].outcome, "environment: low disk");
    assert!(text.contains("environment: build slot wait"), "{text}");
    assert!(!text.contains("low disk"), "{text}");
    assert_ne!(
        first.stop,
        Stop::Environment,
        "a held item stops nothing: {text}"
    );
    let said = lines_of(&lines);
    assert!(
        !text.contains("athena retry") && !said.iter().any(|l| l.contains("athena retry")),
        "no one is told to retry: {text}\n{said:#?}"
    );
    assert!(lander.0.lock().unwrap().is_empty());

    // Held, not closed: dispatched with its candidate, no verdict, no outcome, and no work failure.
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    let held = &records.jobs[&job];
    assert_eq!(held.state(), JobState::Dispatched);
    assert!(held.outcome.is_none() && held.latest_score().is_none());
    assert!(held.verification.is_none());
    assert!(records.introspections.is_empty(), "not a work failure");
    assert!(athena_core::disk::read_slot_hold(&athena.state, &id).is_some());
    assert_eq!(athena_core::disk::read_hold(&athena.state, &id), None);
    let status = display::status(&athena.status().unwrap());
    assert!(status.contains("environment: build slot wait"), "{status}");

    // The slot is free: a later pass resumes the same job, which runs its checks and lands.
    drop(holder);
    let second = drain::drain(&steps, work_everything(), &Quiet).unwrap();
    let text = display::drain(&second);
    assert_eq!(second.landed, 1, "{text}");
    assert_eq!(second.jobs[0].item, job, "{text}");
    assert_eq!(second.jobs[0].outcome, "passed", "{text}");
    assert_eq!(athena_core::disk::read_any_hold(&athena.state, &id), None);
}

#[test]
fn space_that_stays_short_leaves_the_job_held_and_uses_no_attempt() {
    let held = built_then_low_disk();
    let lander = RecordingLander::default();
    let steps = real_steps(&held.athena, &lander);
    let job_ids = |held: &HeldByDisk| -> Vec<String> {
        let mut ids: Vec<String> = Records::load(&held.fx.git, &held.fx.head())
            .unwrap()
            .jobs
            .keys()
            .cloned()
            .collect();
        ids.sort();
        ids
    };

    let first = drain::drain(&steps, work_everything(), &Quiet).unwrap();
    assert_eq!(first.jobs.len(), 1);
    assert_eq!(first.jobs[0].outcome, "environment: low disk");
    assert_eq!(job_ids(&held), std::slice::from_ref(&held.job));

    // Space stays at 3 GB. The next pass resumes the held job as one new job, which the dispatch gate holds.
    let second = drain::drain(&steps, work_everything(), &Quiet).unwrap();
    let text = display::drain(&second);
    assert_eq!(second.landed, 0);
    // The new job is queued work like any held job, so the pass may meet it again: every line is a hold.
    assert!(!second.jobs.is_empty(), "{text}");
    for line in &second.jobs {
        assert_eq!(line.outcome, "environment: low disk", "{text}");
    }
    let ids = job_ids(&held);
    assert_eq!(ids.len(), 2, "one new job: {ids:?}");
    let retry = second.jobs[0].job.clone();
    assert_ne!(retry, held.job);
    let retry_id = athena_data::JobId::parse(&retry).unwrap();
    let hold = athena_core::disk::read_hold(&held.athena.state, &retry_id).expect("held again");
    assert_eq!((hold.free, hold.required), (3_000_000_000, 10_000_000_000));
    let (_, planners, producers, verifier) = held.calls.all();
    assert_eq!((planners, producers, verifier), (0, 1, 0));

    // A third pass makes no new job: the same one is held again.
    let third = drain::drain(&steps, work_everything(), &Quiet).unwrap();
    let text = display::drain(&third);
    assert_eq!(third.landed, 0);
    assert_eq!(job_ids(&held), ids, "no new job: {text}");
    assert!(lander.0.lock().unwrap().is_empty());
    let (_, planners, producers, verifier) = held.calls.all();
    assert_eq!((planners, producers, verifier), (0, 1, 0));
    assert!(
        athena_core::disk::read_hold(&held.athena.state, &retry_id).is_some(),
        "still held"
    );
}

/// Commits `config` as the repository's `athena.toml`.
fn commit_config(fx: &Fixture, config: &str) {
    write(fx.root(), &[("athena.toml", config)]);
    fx.git.run(["add", "-A"]).unwrap();
    fx.git
        .run(["commit", "-q", "-m", "Change athena.toml"])
        .unwrap();
}

/// A land step that lands by committing `config` as the repository's `athena.toml`, as a job whose diff
/// changes the configuration does.
struct ConfigLander(String);

impl Lander for ConfigLander {
    fn land(&self, athena: &Athena, _: &str, _: &dyn athena_core::Ui) -> Landing {
        write(athena.git.dir(), &[("athena.toml", self.0.as_str())]);
        athena.git.run(["add", "-A"]).unwrap();
        athena
            .git
            .run(["commit", "-q", "-m", "Land a change to athena.toml"])
            .unwrap();
        Landing::Landed {
            changed: vec!["athena.toml".into()],
        }
    }
}

#[test]
fn a_landing_whose_config_the_running_build_cannot_read_is_recorded_landed_and_ends_with_reinstall()
{
    let fx = Fixture::new();
    let scenario = rated_scenario();
    let athena = fx.athena(scenario.script());
    let first = queue_steward_request(&athena, "Add a greeting to the README.");
    let second = queue_steward_request(&athena, "Add a farewell to the README.");
    // The landed job adds a section this build's strict schema does not know.
    let landed = format!("{}\n[brand_new_section]\nnew_key = 1\n", test_config());
    let lander = ConfigLander(landed);
    let steps = RealSteps {
        athena: &athena,
        ui: &Quiet,
        page: &StubPage,
        lander: &lander,
    };
    let report = drain::drain(&steps, work_everything(), &Quiet).unwrap();
    let text = display::drain(&report);

    assert_eq!(report.stop, Stop::NeedsReinstall, "{text}");
    assert_eq!(report.landed, 1, "{text}");
    assert_eq!(report.jobs.len(), 1, "only one item was started: {text}");
    assert_eq!(report.jobs[0].outcome, "passed", "{text}");
    assert_eq!(report.jobs[0].landing, "landed", "{text}");
    assert!(text.contains("stopped     reinstall needed"), "{text}");
    assert!(text.to_lowercase().contains("reinstall"), "{text}");
    assert!(
        report
            .notes
            .iter()
            .any(|n| n.contains("Reinstall Athena") && n.contains("athena drain")),
        "{:?}",
        report.notes
    );
    for line in &report.jobs {
        assert!(
            !["failed", "rejected", "no outcome"].contains(&line.outcome.as_str()),
            "{text}"
        );
    }

    // The landed config really is one this build rejects: the drain did not stop for nothing.
    let head = fx.head();
    assert!(
        athena_core::capability::JobConfig::at(&fx.git, &head).is_err(),
        "the landed config must be one the running build rejects"
    );
    // The job's own record says landed.
    let ran = report.jobs[0].item.clone();
    assert!(ran == first || ran == second, "{ran}");
    let records = Records::load(&fx.git, &head).unwrap();
    let record = records.jobs.get(&report.jobs[0].job).expect("job record");
    assert_eq!(
        record.state(),
        JobState::Closed(OutcomeState::Landed),
        "{text}"
    );
}

/// A script that answers the first reading with `first` and every later one with `later`; every other role
/// is answered by `first`.
fn readings_then(first: Scenario, later: Scenario) -> Script {
    let first = first.script();
    let later = later.script();
    let readers = std::sync::atomic::AtomicUsize::new(0);
    Box::new(move |spec| {
        if spec.role == Role::Reader
            && readers.fetch_add(1, std::sync::atomic::Ordering::SeqCst) >= 1
        {
            later(spec)
        } else {
            first(spec)
        }
    })
}

/// A drain against a job that was read under `before` and is worked under `after`. Returns the job, the
/// report, the progress lines and the number of reader calls.
fn drain_after_config_change(
    fx: &Fixture,
    script: Script,
    invocations: &Arc<std::sync::Mutex<Vec<Role>>>,
    after: &str,
) -> (String, drain::Report, Vec<String>, usize) {
    let athena = fx.athena(script);
    let (job, _) = athena.queue("add a greeting to the readme").unwrap();
    // The request is read and waits, proposed, as after `athena plan`.
    let first = athena.go(job.as_str(), AcceptedBy::User, &Quiet).unwrap();
    assert!(matches!(first, athena_core::run::GoResult::Reread(_)));
    commit_config(fx, after);
    let lander = RecordingLander::default();
    let lines = Lines::default();
    let steps = RealSteps {
        athena: &athena,
        ui: &lines,
        page: &StubPage,
        lander: &lander,
    };
    let report = drain::drain(&steps, work_everything(), &Quiet).unwrap();
    let said = lines.0.lock().unwrap().clone();
    (job.as_str().to_string(), report, said, readers(invocations))
}

#[test]
fn a_change_to_max_concurrency_alone_does_not_invalidate_a_reading() {
    // The 01:48 sequence: items were read, then `[parallel] max_concurrency` was raised. The values are built
    // from the one `athena.toml` carries (1), so the two configurations differ whatever that value is changed
    // to: if the text being replaced were absent, `before` and `after` would be equal and this would fail.
    let current = "max_concurrency = 1";
    assert!(
        test_config().contains(current),
        "athena.toml no longer sets {current}; update this test"
    );
    let before = test_config().replace(current, "max_concurrency = 2");
    let after = test_config().replace(current, "max_concurrency = 3");
    assert_ne!(before, after);
    let fx = Fixture::with_config(&before);
    let scenario = Scenario::default();
    let invocations = scenario.invocations.clone();
    let (job, report, said, reads) =
        drain_after_config_change(&fx, scenario.script(), &invocations, &after);
    let text = display::drain(&report);
    assert_eq!(report.landed, 1, "{text}");
    assert_eq!(report.jobs.len(), 1, "{text}");
    assert_eq!(report.jobs[0].outcome, "passed", "{text}");
    assert_eq!(reads, 1, "no reading was made again");
    assert!(
        !said.iter().any(|l| l.contains("reading again")),
        "{said:?}"
    );
    assert!(!text.contains("needs accepting"), "{text}");
    assert!(!text.contains("no outcome"), "{text}");
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    assert_eq!(records.jobs[&job].readings.len(), 1);
}

#[test]
fn a_relevant_config_change_rereads_and_drain_accepts_a_reading_of_the_same_scope() {
    let fx = Fixture::new();
    let after = with_job_usd(&test_config(), "51.0");
    let scenario = Scenario::default();
    let invocations = scenario.invocations.clone();
    let (job, report, said, reads) =
        drain_after_config_change(&fx, scenario.script(), &invocations, &after);
    let text = display::drain(&report);
    assert_eq!(reads, 2, "the request was read again");
    assert!(said.iter().any(|l| l.contains("reading again")), "{said:?}");
    assert_eq!(report.landed, 1, "{text}");
    assert_eq!(report.jobs.len(), 1, "{text}");
    assert_eq!(report.jobs[0].outcome, "passed", "{text}");
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    assert_eq!(records.jobs[&job].readings.len(), 2);
    assert_eq!(
        records.jobs[&job].job.as_ref().unwrap().accepted_reading,
        Some(2)
    );
}

#[test]
fn a_reread_whose_scope_changed_is_left_for_a_person_and_is_not_a_failure() {
    let fx = Fixture::new();
    let after = with_job_usd(&test_config(), "51.0");
    let first = Scenario::default();
    let invocations = first.invocations.clone();
    let mut later = Scenario::default();
    later.reading = reading(
        &[("src/lib.rs", "modify")],
        &[
            ("content", "README.md ends with a greeting line"),
            ("behavior", "the tests still pass"),
        ],
    );
    let later_calls = later.invocations.clone();
    let (job, report, _, reads) =
        drain_after_config_change(&fx, readings_then(first, later), &invocations, &after);
    let text = display::drain(&report);
    // One reading in each scenario: the first, and the one made after the change.
    assert_eq!(reads + readers(&later_calls), 2);
    assert_eq!(report.landed, 0, "{text}");
    assert_eq!(report.jobs.len(), 1, "no second attempt: {text}");
    assert_eq!(report.jobs[0].outcome, "needs accepting", "{text}");
    assert!(
        report.jobs[0]
            .reason
            .as_deref()
            .is_some_and(|r| r.contains("needs accepting") && r.contains("scope differs")),
        "{text}"
    );
    // The job line and the note name `athena go`; the request is no longer in the queue the next batch
    // works (see `a_reread_whose_scope_changed_still_waits_for_a_person_in_every_batch`).
    assert!(
        report
            .notes
            .iter()
            .any(|n| n.contains("is left queued") && n.contains("athena go")),
        "{:?}",
        report.notes
    );
    assert!(report.queued.is_empty(), "{text}");
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    assert_eq!(records.jobs[&job].state(), JobState::Proposed);
}

#[test]
fn a_reread_whose_scope_changed_still_waits_for_a_person_in_every_batch() {
    let fx = Fixture::new();
    let after = with_job_usd(&test_config(), "51.0");
    let first = Scenario::default();
    let invocations = first.invocations.clone();
    let mut later = Scenario::default();
    later.reading = reading(
        &[("src/lib.rs", "modify")],
        &[
            ("content", "README.md ends with a greeting line"),
            ("behavior", "the tests still pass"),
        ],
    );
    let later_calls = later.invocations.clone();
    let athena = fx.athena(readings_then(first, later));
    let (job, _) = athena.queue("add a greeting to the readme").unwrap();
    let job = job.as_str().to_string();
    // Read under the first settings, then the settings change.
    athena.go(&job, AcceptedBy::User, &Quiet).unwrap();
    commit_config(&fx, &after);
    let lander = RecordingLander::default();
    let steps = real_steps(&athena, &lander);

    // Batch 1 reads the request again; the new reading's scope differs, so it is left for a person.
    let one = drain::drain(&steps, work_everything(), &Quiet).unwrap();
    let text = display::drain(&one);
    assert_eq!(one.landed, 0, "{text}");
    assert_eq!(one.jobs.len(), 1, "{text}");
    assert_eq!(one.jobs[0].outcome, "needs accepting", "{text}");
    let reads = readers(&invocations) + readers(&later_calls);
    assert_eq!(reads, 2, "the first reading and the one after the change");
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    assert_eq!(records.jobs[&job].state(), JobState::Proposed);
    assert_eq!(records.jobs[&job].readings.len(), 2);

    // Batch 2 finds the new reading stored under the current settings. It must not run it: the scope still
    // changed, and nobody has accepted it.
    assert!(
        queued_ids(&fx).is_empty(),
        "the request is held for a person"
    );
    let two = drain::drain(&steps, work_everything(), &Quiet).unwrap();
    let text = display::drain(&two);
    assert!(two.jobs.is_empty(), "{text}");
    assert_eq!(two.landed, 0, "{text}");
    assert!(lander.0.lock().unwrap().is_empty());
    assert_eq!(
        readers(&invocations) + readers(&later_calls),
        reads,
        "nothing was read again: {text}"
    );
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    assert_eq!(records.jobs[&job].state(), JobState::Proposed);
    assert!(records.jobs[&job].job.is_none(), "not dispatched");

    // A person's `athena go` still runs it.
    let _ = athena.go(&job, AcceptedBy::User, &Quiet);
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    assert!(
        records.jobs[&job].job.is_some(),
        "a person's go dispatches the held request"
    );
}

#[test]
fn a_request_deferred_with_ask_later_is_listed_and_worked_like_a_steward_item() {
    let fx = Fixture::new();
    let scenario = rated_scenario();
    let athena = fx.athena(scenario.script());
    // `ask --later` records the request on the "cli" channel.
    let (deferred, _) = athena.queue("Add a greeting to the README.").unwrap();

    let lander = RecordingLander::default();
    let steps = RealSteps {
        athena: &athena,
        ui: &Quiet,
        page: &StubPage,
        lander: &lander,
    };
    let queue = steps.queue().unwrap();
    assert_eq!(
        queue
            .items
            .iter()
            .map(|i| i.job.as_str())
            .collect::<Vec<_>>(),
        [deferred.as_str()]
    );

    let report = drain::drain(&steps, limits(100.0), &Quiet).unwrap();
    assert_eq!(report.stop, Stop::TargetMet, "{}", display::drain(&report));
    assert_eq!(report.landed, 1);
    assert_eq!(
        *lander.0.lock().unwrap(),
        [(deferred.as_str().to_string(), 0)]
    );
    assert_eq!(report.jobs[0].outcome, "passed");
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    assert_ne!(
        records.jobs[deferred.as_str()].state().name(),
        "queued",
        "the deferred request was read and run"
    );
}

/// The rated scenario, except that the reader declines any request that says "make it better".
fn declining_vague(scenario: Scenario) -> Script {
    let inner = scenario.script();
    Box::new(move |spec| {
        if spec.role == Role::Reader && spec.user_prompt.contains("make it better") {
            let mut declined = reading(&[], &[]);
            declined["capability"] = json!(null);
            declined["decline_reason"] = json!("it does not say what to improve");
            declined["title"] = json!("Make it better");
            declined["summary"] = json!("Make something better.");
            declined["defaults_applied"] = json!([]);
            return athena_agent::fake::FakeTurn::output(declined);
        }
        inner(spec)
    })
}

#[test]
fn real_steps_read_an_unread_vague_request_and_refuse_it_while_the_specified_one_runs() {
    let fx = Fixture::new();
    let scenario = rated_scenario();
    let invocations = scenario.invocations.clone();
    let athena = fx.athena(declining_vague(scenario));
    let (vague_job, _) = athena.queue("make it better").unwrap();
    let (spec_job, _) = athena
        .queue(
            "Add the demo study to studies/demo/\n- the demo study has a pin, claims and an intro",
        )
        .unwrap();

    let lander = RecordingLander::default();
    let steps = RealSteps {
        athena: &athena,
        ui: &Quiet,
        page: &StubPage,
        lander: &lander,
    };
    // Before the pass: the vague request has a goal and nothing else.
    let queue = steps.queue().unwrap();
    let vague_entry = queue
        .plan
        .iter()
        .find(|e| e.id == vague_job.as_str())
        .unwrap();
    assert_eq!(vague_entry.missing(), ["ladder rung", "acceptance"]);

    let report = drain::drain(&steps, limits(100.0), &Quiet).unwrap();
    let text = display::drain(&report);
    // The vague request was read by the pass, not refused for being unread...
    let readers = invocations
        .lock()
        .unwrap()
        .iter()
        .filter(|r| **r == Role::Reader)
        .count();
    // (The declining reader of the vague request answers outside the scenario, so only the other is counted.)
    assert_eq!(readers, 1, "the specified request was read once: {text}");
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    assert_eq!(records.jobs[vague_job.as_str()].readings.len(), 1);
    // ...then refused with a reason, and never run as a job.
    assert_eq!(report.refused.len(), 1, "{text}");
    assert_eq!(report.refused[0].id, vague_job.as_str());
    assert!(report.refused[0].reason.contains("acceptance"), "{text}");
    assert!(report.jobs.iter().all(|j| j.item != vague_job.as_str()));
    assert!(
        records.jobs[vague_job.as_str()].job.is_none(),
        "not dispatched"
    );
    // The specified request ran and landed.
    assert_eq!(report.landed, 1, "{text}");
    assert_eq!(report.jobs.len(), 1);
    assert_eq!(report.jobs[0].item, spec_job.as_str());
}

#[test]
fn real_steps_read_an_unread_but_specifiable_request_once_and_then_run_it() {
    let fx = Fixture::new();
    let scenario = rated_scenario();
    let invocations = scenario.invocations.clone();
    let athena = fx.athena(scenario.script());
    // No bullets: its own words give no acceptance, so the pass reads it; the reading gives some.
    let (job, _) = athena
        .queue("Add the demo study to the studies directory.")
        .unwrap();
    let steps = RealSteps {
        athena: &athena,
        ui: &Quiet,
        page: &StubPage,
        lander: &RecordingLander::default(),
    };
    let report = drain::drain(&steps, limits(100.0), &Quiet).unwrap();
    let text = display::drain(&report);
    assert!(report.refused.is_empty(), "{text}");
    assert_eq!(report.landed, 1, "{text}");
    assert_eq!(report.jobs[0].item, job.as_str());
    let readers = invocations
        .lock()
        .unwrap()
        .iter()
        .filter(|r| **r == Role::Reader)
        .count();
    assert_eq!(readers, 1, "read by the pass, not again to run");
}

/// The default scenario's agents, with the reader costing `first` for the request that names the first demo
/// study and `others` for every other request, and every invocation recorded as its role and job.
fn reader_costing(
    first: f64,
    others: f64,
    calls: Arc<std::sync::Mutex<Vec<(Role, String)>>>,
) -> Script {
    let inner = Scenario::default().script();
    Box::new(move |spec| {
        calls
            .lock()
            .unwrap()
            .push((spec.role, spec.job.to_string()));
        let mut turn = inner(spec);
        if spec.role == Role::Reader {
            turn.cost_usd = if spec.user_prompt.contains("first demo study") {
                first
            } else {
                others
            };
        }
        turn
    })
}

/// Two queued requests, each with an acceptance bullet so the plan is complete before it is read.
fn queue_two_demo_studies(athena: &Athena) -> (String, String) {
    let (first, _) = athena
        .queue("Add the first demo study to studies/demo/\n- the demo study has a pin")
        .unwrap();
    let (second, _) = athena
        .queue("Add the second demo study to studies/demo/\n- the demo study has a pin")
        .unwrap();
    (first.as_str().to_string(), second.as_str().to_string())
}

#[test]
fn budget_short_dispatch_leaves_the_item_queued_and_the_next_runs() {
    // No `[job_plan]`: a job needs the reader 2.00, the producer 10.00 and the verifier 5.00, so admission is
    // 17.00 and dispatch (after the read) is 15.00. The budget is 17.00. The first item's reader costs 2.01,
    // so 14.99 is left at dispatch: one cent short. Admission at spend 0 passed (exactly 17.00).
    let fx = Fixture::with_config(&with_job_usd(&test_config(), "17.00"));
    let calls = Arc::new(std::sync::Mutex::new(Vec::new()));
    let athena = fx.athena(reader_costing(2.01, 0.01, calls.clone()));
    let (first, second) = queue_two_demo_studies(&athena);
    let lander = RecordingLander::default();
    let report = drain::drain(&real_steps(&athena, &lander), work_everything(), &Quiet).unwrap();
    let text = display::drain(&report);

    // The first item is held once: one note, outcome `budget short`, with the shortfall and the config line.
    let prefix = format!("item {first} is left queued:");
    let notes: Vec<&String> = report
        .notes
        .iter()
        .filter(|n| n.starts_with(&prefix))
        .collect();
    assert_eq!(notes.len(), 1, "{:?}", report.notes);
    assert!(notes[0].contains("$0.01 short"), "{}", notes[0]);
    assert!(notes[0].contains("[budget] job_usd"), "{}", notes[0]);
    assert!(!notes[0].contains('\n'));
    let held: Vec<_> = report.jobs.iter().filter(|j| j.item == first).collect();
    assert_eq!(held.len(), 1, "{text}");
    assert_eq!(held[0].outcome, "budget short", "{text}");
    // It was read, and nothing after the reader ran for it; it is still queued, not failed or closed.
    let calls = calls.lock().unwrap().clone();
    let roles_of_first: Vec<Role> = calls
        .iter()
        .filter(|(_, job)| *job == first)
        .map(|(role, _)| *role)
        .collect();
    assert_eq!(roles_of_first, [Role::Reader], "{text}");
    assert!(queued_ids(&fx).contains(&first), "{text}");
    // The next item has the budget: it is read, run and landed.
    let landed: Vec<String> = lander
        .0
        .lock()
        .unwrap()
        .iter()
        .map(|(job, _)| job.clone())
        .collect();
    assert_eq!(landed, [second], "{text}");
    assert_eq!(report.landed, 1, "{text}");
}

#[test]
fn budget_short_exactly_at_the_reserve_runs() {
    // The same budget, with the reader costing 2.00: exactly the 15.00 dispatch reserve is left, so nothing is
    // held and the item lands. (One item only: the scenario's producer has nothing left to change for a second.)
    let fx = Fixture::with_config(&with_job_usd(&test_config(), "17.00"));
    let calls = Arc::new(std::sync::Mutex::new(Vec::new()));
    let athena = fx.athena(reader_costing(2.00, 0.01, calls.clone()));
    let (first, _) = athena
        .queue("Add the first demo study to studies/demo/\n- the demo study has a pin")
        .unwrap();
    let lander = RecordingLander::default();
    let report = drain::drain(&real_steps(&athena, &lander), work_everything(), &Quiet).unwrap();
    let text = display::drain(&report);
    assert!(
        !report.notes.iter().any(|n| n.contains("is left queued")),
        "{:?}",
        report.notes
    );
    assert!(
        report.jobs.iter().all(|j| j.outcome != "budget short"),
        "{text}"
    );
    let landed: Vec<String> = lander
        .0
        .lock()
        .unwrap()
        .iter()
        .map(|(job, _)| job.clone())
        .collect();
    assert_eq!(landed, [first.as_str()], "{text}");
    assert_eq!(report.landed, 1, "{text}");
}

const UNREAD_FIRST: &str =
    "Add the first demo study to studies/demo/\n- the demo study has a pin, claims and an intro";
const UNREAD_SECOND: &str =
    "Add the second demo study to studies/demo/\n- the demo study has a pin, claims and an intro";
/// What the reader's failure says when it returns no structured reading.
const NO_STRUCTURED_READING: &str = "the reader returned no structured reading";

/// The rated scenario, except that the first `bad` reader calls for the request that says "first demo study"
/// return no structured reading. Returns the script and the count of reader calls made for that request.
fn reader_fails_for_first_request(bad: usize) -> (Script, Arc<std::sync::atomic::AtomicUsize>) {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let inner = rated_scenario().script();
    let calls = Arc::new(AtomicUsize::new(0));
    let counted = calls.clone();
    let script: Script = Box::new(move |spec| {
        let mut turn = inner(spec);
        if spec.role == Role::Reader && spec.user_prompt.contains("first demo study") {
            let call = counted.fetch_add(1, Ordering::SeqCst);
            if call < bad {
                turn.structured = None;
            }
        }
        turn
    });
    (script, calls)
}

#[test]
fn a_reader_that_gives_no_reading_is_read_once_more_then_skipped_with_its_error() {
    use std::sync::atomic::Ordering;
    let fx = Fixture::new();
    let (script, reads) = reader_fails_for_first_request(usize::MAX);
    let athena = fx.athena(script);
    let (first, _) = athena.queue(UNREAD_FIRST).unwrap();
    let (second, _) = athena.queue(UNREAD_SECOND).unwrap();
    let lander = RecordingLander::default();
    let lines = Lines::default();
    let steps = real_steps_with(&athena, &lander, &lines);

    let report = drain::drain(&steps, limits(100.0), &lines).unwrap();
    let text = display::drain(&report);

    // The reader ran twice for the item: the read, and one read again.
    assert_eq!(reads.load(Ordering::SeqCst), 2, "{text}");
    // The error is on the drain's line for the item, each time it was read...
    let log = lines.0.lock().unwrap().clone();
    let shown: Vec<&String> = log
        .iter()
        .filter(|l| l.starts_with("drain") && l.contains(first.as_str()))
        .collect();
    assert_eq!(shown.len(), 2, "{log:?}");
    assert!(
        shown
            .iter()
            .all(|l| l.contains("(not read)") && l.contains(NO_STRUCTURED_READING)),
        "{shown:?}"
    );
    // ...and in the committed failed-reading records, one for each read.
    let committed = fx
        .git
        .run(["log", "--format=%B", "--grep", "the reader failed"])
        .unwrap();
    assert_eq!(
        committed.matches(NO_STRUCTURED_READING).count(),
        2,
        "{committed}"
    );
    assert!(committed.contains("Read a request (the reader failed)"));
    assert!(committed.contains("Read a request again (the reader failed)"));

    // The item is skipped with its reason, and the next item runs.
    // The second item landed and met the target, which is what ended the run.
    assert_eq!(report.stop, Stop::TargetMet, "{text}");
    assert_eq!(report.jobs[0].item, first.as_str());
    assert_eq!(report.jobs[0].outcome, "not read");
    assert!(
        report.jobs[0]
            .reason
            .as_deref()
            .is_some_and(|r| r.contains(NO_STRUCTURED_READING)),
        "{:?}",
        report.jobs[0]
    );
    assert!(
        report
            .notes
            .iter()
            .any(|n| n.contains("skipped") && n.contains(NO_STRUCTURED_READING)),
        "{:?}",
        report.notes
    );
    assert!(text.contains(NO_STRUCTURED_READING), "{text}");

    // The drain went on to the next item, which was read and run.
    let landed: Vec<String> = lander
        .0
        .lock()
        .unwrap()
        .iter()
        .map(|(job, _)| job.clone())
        .collect();
    assert_eq!(landed, [second.as_str().to_string()], "{text}");
    assert_eq!(report.landed, 1, "{text}");
}

#[test]
fn a_re_read_that_succeeds_runs_the_item() {
    use std::sync::atomic::Ordering;
    let fx = Fixture::new();
    let (script, reads) = reader_fails_for_first_request(1);
    let athena = fx.athena(script);
    let (first, _) = athena.queue(UNREAD_FIRST).unwrap();
    let lander = RecordingLander::default();
    let lines = Lines::default();
    let steps = real_steps_with(&athena, &lander, &lines);

    let report = drain::drain(&steps, limits(100.0), &lines).unwrap();
    let text = display::drain(&report);

    assert_eq!(reads.load(Ordering::SeqCst), 2, "{text}");
    assert_eq!(report.landed, 1, "{text}");
    assert_eq!(report.jobs.len(), 2, "{text}");
    assert_eq!(report.jobs[0].outcome, "not read");
    assert_eq!(report.jobs[1].outcome, "passed");
    assert_eq!(report.jobs[1].job, first.as_str());
    assert_eq!(
        lander
            .0
            .lock()
            .unwrap()
            .iter()
            .map(|(j, _)| j.as_str())
            .collect::<Vec<_>>(),
        [first.as_str()]
    );
    assert!(report.notes.iter().all(|n| !n.contains("skipped")));
}

// ---------------------------------------------------------------------------------------------------------
// A request whose last two reads were refused by the same reading rule is set aside as needing rewording

/// The words of the refusal `check_reading_references` gives for a reading that relies on a missing path.
const MISSING_PATH_REFUSAL: &str = "relies on repo paths that are not in the snapshot";

/// What the scripted reader does with one reader call for the request that says "first demo study".
#[derive(Clone, Copy, PartialEq, Eq)]
enum ReadMode {
    /// The reading relies on a path that is not in the snapshot, so reading rule `check_reading_references`
    /// refuses it.
    Refuse,
    /// The reader returns no structured reading.
    Fail,
    /// The reading is the rated scenario's own.
    Accept,
}

/// The rated scenario, except that the reader calls for the request that says "first demo study" go as
/// `decide` says, given the index of the call. Returns the script and the count of those calls.
fn reader_by_call(
    decide: impl Fn(usize) -> ReadMode + Send + Sync + 'static,
) -> (Script, Arc<std::sync::atomic::AtomicUsize>) {
    let (script, calls, _) = reader_by_call_recording(decide);
    (script, calls)
}

/// As [`reader_by_call`], and the prompt of every reader call for that request, in order of the calls.
fn reader_by_call_recording(
    decide: impl Fn(usize) -> ReadMode + Send + Sync + 'static,
) -> (
    Script,
    Arc<std::sync::atomic::AtomicUsize>,
    Arc<Mutex<Vec<String>>>,
) {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let inner = rated_scenario().script();
    let calls = Arc::new(AtomicUsize::new(0));
    let counted = calls.clone();
    let prompts: Arc<Mutex<Vec<String>>> = Arc::default();
    let recorded = prompts.clone();
    let script: Script = Box::new(move |spec| {
        let mut turn = inner(spec);
        if spec.role == Role::Reader && spec.user_prompt.contains("first demo study") {
            recorded.lock().unwrap().push(spec.user_prompt.clone());
            match decide(counted.fetch_add(1, Ordering::SeqCst)) {
                ReadMode::Accept => {}
                ReadMode::Fail => turn.structured = None,
                ReadMode::Refuse => {
                    if let Some(structured) = turn.structured.as_mut() {
                        let summary = structured["summary"].as_str().unwrap_or("").to_string();
                        structured["summary"] =
                            json!(format!("{summary} It builds on crates/gone/old.rs."));
                    }
                }
            }
        }
        turn
    });
    (script, calls, prompts)
}

/// A reader that refuses every reading of the request that says "first demo study".
fn reader_refused_for_first_request() -> (Script, Arc<std::sync::atomic::AtomicUsize>) {
    reader_by_call(|_| ReadMode::Refuse)
}

/// The reader invocations of `job` as (attempt, refusing rule), in order of sequence.
fn reader_runs(records: &Records, job: &str) -> Vec<(u32, Option<String>)> {
    let mut runs: Vec<_> = records.jobs[job]
        .invocations
        .iter()
        .filter(|i| i.role == Role::Reader)
        .map(|i| {
            let attempt = i.reading_attempt.as_ref().expect("a reading attempt");
            (
                i.seq,
                attempt.attempt,
                attempt.refusal.as_ref().map(|r| r.rule.clone()),
            )
        })
        .collect();
    runs.sort();
    runs.into_iter().map(|(_, n, rule)| (n, rule)).collect()
}

fn refused_by_references() -> Option<String> {
    Some("check_reading_references".to_string())
}

#[test]
fn a_request_refused_by_one_rule_gets_one_seeded_read_then_a_recorded_close() {
    use std::sync::atomic::Ordering;
    let fx = Fixture::new();
    let (script, reads, prompts) = reader_by_call_recording(|_| ReadMode::Refuse);
    let athena = fx.athena(script);
    let (stale, _) = athena.queue(UNREAD_FIRST).unwrap();
    let (valid, _) = athena.queue(UNREAD_SECOND).unwrap();
    let lander = RecordingLander::default();
    let lines = Lines::default();
    let steps = real_steps_with(&athena, &lander, &lines);

    let report = drain::drain(&steps, limits(100.0), &lines).unwrap();
    let text = display::drain(&report);

    // The stale request was read three times (each read is the reading and one read again): two refused
    // reads, then one diagnosed read, then it is closed.
    assert_eq!(reads.load(Ordering::SeqCst), 6, "{text}");
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    assert_eq!(
        reader_runs(&records, stale.as_str()),
        [
            (1, refused_by_references()),
            (2, refused_by_references()),
            (1, refused_by_references()),
            (2, refused_by_references()),
            (1, refused_by_references()),
            (2, refused_by_references()),
        ],
        "{text}"
    );
    // The first invocation of reads 1 and 2 carries no refusal; the first of read 3 carries the diagnosis:
    // the rule and the stored refusal text. Each second invocation of a read carries that read's refusal.
    let heading = athena_context::briefs::REFUSAL_HEADING;
    let prompts = prompts.lock().unwrap().clone();
    assert_eq!(prompts.len(), 6);
    assert!(!prompts[0].contains(heading) && !prompts[2].contains(heading));
    assert!(prompts[1].contains(heading) && prompts[3].contains(heading));
    assert!(prompts[4].contains(heading), "the seeded first run");
    assert!(
        prompts[4].contains("check_reading_references"),
        "{}",
        prompts[4]
    );
    assert!(prompts[4].contains(MISSING_PATH_REFUSAL), "{}", prompts[4]);
    // The recorded close names the refusing rule and is terminal: no longer queued, nothing left open.
    let job = &records.jobs[stale.as_str()];
    assert_eq!(
        job.state(),
        JobState::Closed(OutcomeState::Dropped),
        "{text}"
    );
    let closing = &job.outcome.as_ref().unwrap().reason;
    assert!(
        closing.starts_with("closed: deemed impossible")
            && closing.contains("check_reading_references")
            && closing.contains(MISSING_PATH_REFUSAL),
        "{closing}"
    );
    assert!(
        athena_core::steward::queued_work(&records).is_empty(),
        "{text}"
    );
    assert!(athena_core::steward::set_aside_work(&records).is_empty());
    let refusal = records.jobs[stale.as_str()]
        .invocations
        .iter()
        .filter_map(|i| i.reading_attempt.as_ref()?.refusal.as_ref())
        .next_back()
        .unwrap();
    assert!(refusal.text.contains(MISSING_PATH_REFUSAL), "{refusal:?}");
    assert!(records.jobs[stale.as_str()].readings.is_empty());
    // The valid request was read, run and landed in the same drain.
    assert_eq!(landed_jobs(&lander), [valid.as_str()], "{text}");
    assert_eq!(report.landed, 1, "{text}");
    assert_eq!(report.stop, Stop::TargetMet, "{text}");
    let stale_lines: Vec<_> = report
        .jobs
        .iter()
        .filter(|j| j.item == stale.as_str())
        .collect();
    assert_eq!(stale_lines.len(), 3, "{text}");
    assert!(
        stale_lines.iter().all(|j| j.outcome == "not read"),
        "{text}"
    );
    // The stale request is passed over with 'deemed impossible' and the refusal's words, once.
    let log = lines.0.lock().unwrap().clone();
    let passed: Vec<&String> = log
        .iter()
        .filter(|l| {
            l.starts_with("plan") && l.contains(stale.as_str()) && l.contains("passed over")
        })
        .collect();
    assert_eq!(passed.len(), 1, "{log:?}");
    assert!(
        passed[0].contains("deemed impossible") && passed[0].contains(MISSING_PATH_REFUSAL),
        "{passed:?}"
    );
    assert!(
        report.notes.iter().any(|n| n.contains(stale.as_str())
            && n.contains("closed")
            && n.contains("deemed impossible")
            && n.contains(MISSING_PATH_REFUSAL)),
        "{:?}",
        report.notes
    );

    // A later drain reads the stale request no more: it is closed.
    let again = Lines::default();
    let steps = real_steps_with(&athena, &lander, &again);
    let report = drain::drain(&steps, limits(100.0), &again).unwrap();
    let text = display::drain(&report);
    assert_eq!(reads.load(Ordering::SeqCst), 6, "{text}");
    assert_eq!(landed_jobs(&lander), [valid.as_str()], "{text}");
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    assert_eq!(reader_runs(&records, stale.as_str()).len(), 6, "{text}");
}

#[test]
fn a_request_refused_twice_is_read_once_more_and_runs_when_that_read_is_accepted() {
    use std::sync::atomic::Ordering;
    let fx = Fixture::new();
    // Calls 0 to 3 are two refused reads; call 4 is the diagnosed read, and it is accepted.
    let (script, reads, prompts) = reader_by_call_recording(|n| {
        if n >= 4 {
            ReadMode::Accept
        } else {
            ReadMode::Refuse
        }
    });
    let athena = fx.athena(script);
    let (job, _) = athena.queue(UNREAD_FIRST).unwrap();
    let lander = RecordingLander::default();
    let steps = real_steps_with(&athena, &lander, &Quiet);

    let report = drain::drain(&steps, limits(100.0), &Quiet).unwrap();
    let text = display::drain(&report);

    assert_eq!(reads.load(Ordering::SeqCst), 5, "{text}");
    assert_eq!(landed_jobs(&lander), [job.as_str()], "{text}");
    let prompts = prompts.lock().unwrap().clone();
    assert!(!prompts[0].contains(athena_context::briefs::REFUSAL_HEADING));
    assert!(prompts[4].contains(athena_context::briefs::REFUSAL_HEADING));
    assert!(
        prompts[4].contains("check_reading_references"),
        "{}",
        prompts[4]
    );
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    assert!(!records.jobs[job.as_str()].readings.is_empty());
}

#[test]
fn a_request_refused_twice_for_the_same_reason_by_one_ask_plus_one_drain_read() {
    use std::sync::atomic::Ordering;
    let fx = Fixture::new();
    let (script, reads) = reader_refused_for_first_request();
    let athena = fx.athena(script);
    // One refused read by `athena ask`: the job is on the user's queue channel with no stored reading.
    let _ = athena.ask(UNREAD_FIRST, &Quiet);
    assert_eq!(reads.load(Ordering::SeqCst), 2);
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    let stale = records.jobs.keys().next().unwrap().clone();
    assert_eq!(athena_core::steward::set_aside_work(&records), []);
    let (valid, _) = athena.queue(UNREAD_SECOND).unwrap();
    let lander = RecordingLander::default();
    let lines = Lines::default();
    let steps = real_steps_with(&athena, &lander, &lines);

    let report = drain::drain(&steps, limits(100.0), &lines).unwrap();
    let text = display::drain(&report);

    // The drain's one read was the second refused one, so the request is owed one diagnosed read (the third),
    // which is refused too: 6 runs, then the request is closed.
    assert_eq!(reads.load(Ordering::SeqCst), 6, "{text}");
    assert_eq!(landed_jobs(&lander), [valid.as_str()], "{text}");
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    assert_eq!(reader_runs(&records, &stale).len(), 6, "{text}");
    assert_eq!(
        records.jobs[&stale].state(),
        JobState::Closed(OutcomeState::Dropped),
        "{text}"
    );
    assert!(
        report
            .notes
            .iter()
            .any(|n| n.contains(&stale) && n.contains("deemed impossible")),
        "{:?}",
        report.notes
    );
}

#[test]
fn a_request_refused_twice_for_the_same_reason_when_read_for_its_plan() {
    use std::sync::atomic::Ordering;
    let fx = Fixture::new();
    let (script, reads) = reader_refused_for_first_request();
    let athena = fx.athena(script);
    // No acceptance bullet: the planning pass has to read it before it can be planned.
    let (stale, _) = athena.queue(UNREAD_FIRST_NO_BULLET).unwrap();
    let lander = RecordingLander::default();
    let lines = Lines::default();
    let steps = real_steps_with(&athena, &lander, &lines);

    // One read for the plan in each of the first three drains; the third is the diagnosed one and the
    // request is then closed, so the fourth reads nothing.
    for expected in [2, 4, 6, 6] {
        let report = drain::drain(&steps, limits(100.0), &lines).unwrap();
        let text = display::drain(&report);
        assert_eq!(reads.load(Ordering::SeqCst), expected, "{text}");
    }
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    assert_eq!(reader_runs(&records, stale.as_str()).len(), 6);
    assert_eq!(
        records.jobs[stale.as_str()].state(),
        JobState::Closed(OutcomeState::Dropped)
    );
    // `athena plan` reads nothing and no longer lists the closed request.
    let plan = drain::plan(&steps, 10.0, &Quiet).unwrap();
    assert!(plan.plan.refused.iter().all(|r| r.id != stale.as_str()));
    assert_eq!(reads.load(Ordering::SeqCst), 6);
}

#[test]
fn a_request_refused_twice_for_the_same_reason_with_two_workers() {
    use std::sync::atomic::Ordering;
    let fx = Fixture::new();
    let (script, reads) = reader_refused_for_first_request();
    let athena = fx.athena(script);
    let (stale, _) = athena.queue(UNREAD_FIRST).unwrap();
    let (valid, _) = athena.queue(UNREAD_SECOND).unwrap();
    let lander = RecordingLander::default();
    let steps = real_steps_with(&athena, &lander, &Quiet);

    // What holds in every interleaving: the valid request lands once, and the stale one is read at most three
    // times (the third is the diagnosed one).
    drain::drain_concurrent(&steps, limits(100.0), &Quiet, 2).unwrap();
    assert_eq!(landed_jobs(&lander), [valid.as_str()]);
    assert!(reads.load(Ordering::SeqCst) <= 6);
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    assert!(reader_runs(&records, stale.as_str()).len() <= 6);

    // Only the stale item is left, so this run is serial and its end state is the same in every interleaving.
    drain::drain_concurrent(&steps, limits(100.0), &Quiet, 1).unwrap();
    assert_eq!(reads.load(Ordering::SeqCst), 6);
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    assert_eq!(reader_runs(&records, stale.as_str()).len(), 6);
    assert_eq!(
        records.jobs[stale.as_str()].state(),
        JobState::Closed(OutcomeState::Dropped)
    );
}

/// The scripted reader refuses "first demo study" until `accept` is switched on; a request set aside after two
/// drains' worth of refusal. Returns the fixture pieces the tests below need.
fn set_aside_world(
    accept: Arc<std::sync::atomic::AtomicBool>,
) -> (Fixture, Athena, Arc<std::sync::atomic::AtomicUsize>) {
    use std::sync::atomic::Ordering;
    let fx = Fixture::new();
    let (script, reads) = reader_by_call(move |_| {
        if accept.load(Ordering::SeqCst) {
            ReadMode::Accept
        } else {
            ReadMode::Refuse
        }
    });
    let athena = fx.athena(script);
    (fx, athena, reads)
}

#[test]
fn a_request_deemed_impossible_to_read_is_closed_and_what_depends_on_it_is_held() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let (fx, athena, reads) = set_aside_world(Arc::new(AtomicBool::new(false)));
    let (stale, _) = athena.queue(UNREAD_FIRST).unwrap();
    athena.queue(UNREAD_SECOND).unwrap();
    let lander = RecordingLander::default();
    let lines = Lines::default();
    let steps = real_steps_with(&athena, &lander, &lines);
    drain::drain(&steps, limits(100.0), &lines).unwrap();
    assert_eq!(reads.load(Ordering::SeqCst), 6);
    // A request that says it depends on the set-aside one.
    let (dependent, _) = athena
        .queue(&format!(
            "Add the fourth demo study to studies/demo/\nDepends on {stale}\n- the demo study has a pin, claims and an intro"
        ))
        .unwrap();

    // The drain closed it as deemed impossible, so the queue no longer lists it.
    let queue = steps.queue().unwrap();
    assert!(
        queue.items.iter().all(|i| i.job != stale.as_str()),
        "{:?}",
        queue.items.iter().map(|i| &i.job).collect::<Vec<_>>()
    );
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    assert!(
        athena_core::steward::queued_work(&records)
            .iter()
            .all(|w| w.job.as_str() != stale.as_str())
    );
    assert_eq!(
        athena_core::scope_guard::deemed_impossible_jobs(&records),
        [stale.as_str().to_string()]
    );

    // `athena plan` holds what depends on it: its work will never land.
    let report = drain::plan(&steps, 10.0, &Quiet).unwrap();
    let on = report
        .plan
        .refused
        .iter()
        .find(|r| r.id == dependent.as_str())
        .unwrap_or_else(|| panic!("{:?}", report.plan));
    assert!(on.reason.contains(stale.as_str()), "{on:?}");

    // `athena status` lists no open work for it, and no way back that needs the closed request.
    let view = athena.status().unwrap();
    assert!(
        view.open.iter().all(|j| j.id != stale.as_str()),
        "{:?}",
        view.open
    );
    assert!(
        !view
            .next
            .iter()
            .any(|n| n.starts_with(&format!("athena correct {stale}"))),
        "{:?}",
        view.next
    );

    // Nothing so far, and no later drain, read it again.
    assert_eq!(reads.load(Ordering::SeqCst), 6);
    drain::drain(&steps, limits(100.0), &lines).unwrap();
    assert_eq!(reads.load(Ordering::SeqCst), 6);
}

#[test]
fn a_set_aside_request_survives_a_new_athena_and_is_derived_from_the_records() {
    use std::sync::atomic::Ordering;
    let fx = Fixture::new();
    let (script, reads) = reader_refused_for_first_request();
    let athena = fx.athena(script);
    let (stale, _) = athena.queue(UNREAD_FIRST).unwrap();
    athena.queue(UNREAD_SECOND).unwrap();
    let lander = RecordingLander::default();
    let steps = real_steps_with(&athena, &lander, &Quiet);
    drain::drain(&steps, limits(100.0), &Quiet).unwrap();
    assert_eq!(reads.load(Ordering::SeqCst), 6);
    drop(athena);

    // A new process: nothing is remembered but the records. The close is one of them.
    let (script, reads) = reader_refused_for_first_request();
    let athena = fx.athena(script);
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    let job = &records.jobs[stale.as_str()];
    assert_eq!(job.state(), JobState::Closed(OutcomeState::Dropped));
    let reason = &job.outcome.as_ref().unwrap().reason;
    assert!(reason.starts_with("closed: deemed impossible"), "{reason}");
    assert!(reason.contains(MISSING_PATH_REFUSAL), "{reason}");
    let stored = job
        .invocations
        .iter()
        .filter_map(|i| i.reading_attempt.as_ref()?.refusal.as_ref())
        .any(|r| reason.contains(&r.text));
    assert!(stored, "the reason carries the stored refusal text");
    let lander = RecordingLander::default();
    let steps = real_steps_with(&athena, &lander, &Quiet);
    drain::drain(&steps, limits(100.0), &Quiet).unwrap();
    assert_eq!(
        reads.load(Ordering::SeqCst),
        0,
        "the new process read nothing"
    );

    // Setting aside wrote no record of its own and edited none: only records were added.
    let edited = fx
        .git
        .run([
            "log",
            "--diff-filter=MD",
            "--name-only",
            "--format=",
            "--",
            "records",
        ])
        .unwrap();
    assert!(edited.trim().is_empty(), "{edited}");
    let added = fx
        .git
        .run([
            "log",
            "--diff-filter=A",
            "--name-only",
            "--format=",
            "--",
            "records",
        ])
        .unwrap();
    let kinds: BTreeSet<String> = added
        .lines()
        .filter(|p| p.contains(stale.as_str()))
        .map(|p| {
            // The directory of the record, without the month the job's folder sits under.
            let dir = p.rsplit_once('/').map_or(p, |(dir, _)| dir);
            let parts: Vec<&str> = dir
                .split('/')
                .filter(|part| !(part.len() == 7 && part.as_bytes()[4] == b'-'))
                .collect();
            parts.join("/").replace(stale.as_str(), "<job>")
        })
        .collect();
    assert!(
        kinds.contains("records/jobs/<job>") && kinds.contains("records/jobs/<job>/invocations"),
        "the stale request has its request, its reader invocations and its closing records: {added}"
    );
}

#[test]
fn a_single_refusal_is_not_set_aside() {
    use std::sync::atomic::Ordering;
    let (fx, athena, reads) = set_aside_world(Arc::new(std::sync::atomic::AtomicBool::new(false)));
    let (stale, _) = athena.queue(UNREAD_FIRST).unwrap();
    let _ = athena.go(stale.as_str(), AcceptedBy::User, &Quiet);
    assert_eq!(reads.load(Ordering::SeqCst), 2);
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    assert_eq!(reader_runs(&records, stale.as_str()).len(), 2);
    assert_eq!(athena_core::steward::set_aside_work(&records), []);
    assert_eq!(
        athena_core::reading::set_aside_reason(&records.jobs[stale.as_str()]),
        None
    );
    // The drain still reads it: one refusal is not enough.
    let lander = RecordingLander::default();
    let steps = real_steps_with(&athena, &lander, &Quiet);
    assert_eq!(steps.set_aside(&[stale.as_str().to_string()]), []);
}

#[test]
fn a_non_consecutive_repeat_is_not_set_aside() {
    use std::sync::atomic::Ordering;
    // Calls 0 and 1 are one refused read; call 2 is a reader that fails; calls 3 and 4 are a refused read;
    // calls 5 and 6 are another.
    let fx = Fixture::new();
    let (script, reads) = reader_by_call(|n| {
        if n == 2 {
            ReadMode::Fail
        } else {
            ReadMode::Refuse
        }
    });
    let athena = fx.athena(script);
    let (stale, _) = athena.queue(UNREAD_FIRST).unwrap();
    let set_aside = || {
        let records = Records::load(&fx.git, &fx.head()).unwrap();
        athena_core::steward::set_aside_work(&records)
    };
    for (go, expected_reads) in [(1, 2), (2, 3), (3, 5)] {
        let _ = athena.go(stale.as_str(), AcceptedBy::User, &Quiet);
        assert_eq!(reads.load(Ordering::SeqCst), expected_reads, "go {go}");
        assert_eq!(set_aside(), [], "go {go}: refused, failed, refused");
    }
    // The next read is the second consecutive refusal: a diagnosed read is owed, not yet a close.
    let _ = athena.go(stale.as_str(), AcceptedBy::User, &Quiet);
    assert_eq!(reads.load(Ordering::SeqCst), 7);
    assert_eq!(
        set_aside(),
        [],
        "two refused reads are owed one diagnosed read"
    );
    // The diagnosed read is the third consecutive refusal.
    let _ = athena.go(stale.as_str(), AcceptedBy::User, &Quiet);
    assert_eq!(reads.load(Ordering::SeqCst), 9);
    assert_eq!(set_aside().len(), 1);
}

#[test]
fn a_reader_failure_is_never_set_aside_and_is_read_again_by_the_next_drain() {
    use std::sync::atomic::Ordering;
    let fx = Fixture::new();
    let (script, reads) = reader_fails_for_first_request(2);
    let athena = fx.athena(script);
    let (first, _) = athena.queue(UNREAD_FIRST).unwrap();
    let lander = RecordingLander::default();
    let lines = Lines::default();
    let steps = real_steps_with(&athena, &lander, &lines);

    let report = drain::drain(&steps, limits(100.0), &lines).unwrap();
    let text = display::drain(&report);
    assert_eq!(reads.load(Ordering::SeqCst), 2, "{text}");
    assert!(
        report.notes.iter().any(|n| n.contains("skipped")),
        "{:?}",
        report.notes
    );
    assert!(report.notes.iter().all(|n| !n.contains("needs rewording")));
    assert_eq!(report.landed, 0, "{text}");
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    assert_eq!(athena_core::steward::set_aside_work(&records), []);

    // The next drain reads it again, and runs it now the reader works.
    let report = drain::drain(&steps, limits(100.0), &lines).unwrap();
    let text = display::drain(&report);
    assert_eq!(reads.load(Ordering::SeqCst), 3, "{text}");
    assert_eq!(landed_jobs(&lander), [first.as_str()], "{text}");
}

#[test]
fn a_request_deemed_impossible_to_read_is_closed_so_a_correction_is_refused() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let accept = Arc::new(AtomicBool::new(false));
    let (fx, athena, reads) = set_aside_world(accept.clone());
    let (stale, _) = athena.queue(UNREAD_FIRST).unwrap();
    let lander = RecordingLander::default();
    let steps = real_steps_with(&athena, &lander, &Quiet);
    drain::drain(&steps, limits(100.0), &Quiet).unwrap();
    assert_eq!(reads.load(Ordering::SeqCst), 6);
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    assert_eq!(athena_core::steward::set_aside_work(&records), []);
    assert_eq!(
        records.jobs[stale.as_str()].state(),
        JobState::Closed(OutcomeState::Dropped)
    );

    // The request is closed: a correction makes no read, even once the reader would accept the words.
    accept.store(true, Ordering::SeqCst);
    assert!(
        athena
            .correct(stale.as_str(), "name no file that is gone", &Quiet)
            .is_err()
    );
    assert_eq!(reads.load(Ordering::SeqCst), 6);
}

#[test]
fn a_set_aside_request_comes_back_when_closed_and_asked_again_reworded() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let accept = Arc::new(AtomicBool::new(false));
    let (fx, athena, reads) = set_aside_world(accept);
    let (stale, _) = athena.queue(UNREAD_FIRST).unwrap();
    let lander = RecordingLander::default();
    let steps = real_steps_with(&athena, &lander, &Quiet);
    drain::drain(&steps, limits(100.0), &Quiet).unwrap();
    assert_eq!(reads.load(Ordering::SeqCst), 6);

    // The drain closed it already; closing it again says so.
    assert!(
        athena
            .close(stale.as_str(), "needs rewording", &Quiet)
            .is_err()
    );
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    assert_eq!(athena_core::steward::set_aside_work(&records), []);
    assert!(
        athena_core::steward::queued_work(&records)
            .iter()
            .all(|w| w.job.as_str() != stale.as_str())
    );
    // The reworded request is read normally.
    let reworded = athena.ask(UNREAD_SECOND, &Quiet).expect("asked again");
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    assert!(!records.jobs[reworded.job.as_str()].readings.is_empty());
    assert_eq!(athena_core::steward::set_aside_work(&records), []);
}

// ---------------------------------------------------------------------------------------------------------
// A deferred request in state proposed: the batch runs it when its latest reading passes the reading checks

/// The request in the words of `UNREAD_FIRST` with no acceptance bullet: its own words give no acceptance, so
/// the pass has to read it before it can be planned.
const UNREAD_FIRST_NO_BULLET: &str = "Add the first demo study to the studies directory.";

/// Queues `text` as `ask --later` does and lets a person's `athena go` try to read it. The script makes that
/// first read fail, so the request is left in state proposed with a recorded reader call and no stored
/// reading. Returns the job id.
fn deferred_with_a_failed_first_read(fx: &Fixture, athena: &Athena, text: &str) -> String {
    let (job, _) = athena.queue(text).unwrap();
    let _ = athena.go(job.as_str(), AcceptedBy::User, &Quiet);
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    let record = &records.jobs[job.as_str()];
    assert_eq!(record.state(), JobState::Proposed);
    assert!(record.readings.is_empty(), "no reading was stored");
    assert!(!record.invocations.is_empty(), "the reader was run");
    job.as_str().to_string()
}

/// The jobs the lander was asked to land, in order.
fn landed_jobs(lander: &RecordingLander) -> Vec<String> {
    lander
        .0
        .lock()
        .unwrap()
        .iter()
        .map(|(job, _)| job.clone())
        .collect()
}

/// The items of a report in the order they were first started.
fn items_in_start_order(report: &drain::Report) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    for line in &report.jobs {
        if !seen.contains(&line.item) {
            seen.push(line.item.clone());
        }
    }
    seen
}

/// A deferred request whose first read failed is proposed with no stored reading. The batch reads it like a
/// queued request and runs it: it lands, and the reader ran twice in all (the failed read, the batch's read).
fn assert_the_batch_runs_a_deferred_request_whose_first_read_failed(request: &str) {
    use std::sync::atomic::Ordering;
    let fx = Fixture::new();
    let (script, reads) = reader_fails_for_first_request(1);
    let athena = fx.athena(script);
    let job = deferred_with_a_failed_first_read(&fx, &athena, request);
    assert_eq!(reads.load(Ordering::SeqCst), 1);
    let lander = RecordingLander::default();
    let lines = Lines::default();
    let steps = real_steps_with(&athena, &lander, &lines);

    let report = drain::drain(&steps, work_everything(), &lines).unwrap();
    let text = display::drain(&report);

    assert_eq!(report.landed, 1, "{text}");
    assert_eq!(landed_jobs(&lander), std::slice::from_ref(&job), "{text}");
    let last = report
        .jobs
        .iter()
        .rev()
        .find(|j| j.item == job)
        .unwrap_or_else(|| panic!("the batch did not start the request: {text}"));
    assert_eq!(last.outcome, "passed", "{text}");
    assert!(!text.contains("needs accepting"), "{text}");
    assert!(report.refused.is_empty(), "{text}");
    assert_eq!(
        reads.load(Ordering::SeqCst),
        2,
        "the failed read, then the batch's read: {text}"
    );
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    assert_eq!(records.jobs[&job].readings.len(), 1);
    assert!(records.jobs[&job].job.is_some(), "dispatched");
}

#[test]
fn a_proposed_deferred_request_with_no_stored_reading_is_read_and_run_by_the_batch() {
    assert_the_batch_runs_a_deferred_request_whose_first_read_failed(UNREAD_FIRST);
}

#[test]
fn a_proposed_deferred_request_without_acceptance_words_is_read_and_run_by_the_batch() {
    assert_the_batch_runs_a_deferred_request_whose_first_read_failed(UNREAD_FIRST_NO_BULLET);
}

#[test]
fn a_proposed_deferred_request_with_a_passing_stored_reading_runs_without_a_second_reading() {
    // This case already ran in a batch before the selection was changed: it guards that the stored reading
    // is run as it is and not read again.
    use std::sync::atomic::Ordering;
    let fx = Fixture::new();
    let (script, reads) = reader_fails_for_first_request(0);
    let athena = fx.athena(script);
    let (job, _) = athena.queue(UNREAD_FIRST).unwrap();
    // A person's `athena go` reads it; it waits, proposed, with its reading stored.
    let first = athena.go(job.as_str(), AcceptedBy::User, &Quiet).unwrap();
    assert!(matches!(first, GoResult::Reread(_)));
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    assert_eq!(records.jobs[job.as_str()].state(), JobState::Proposed);
    assert_eq!(records.jobs[job.as_str()].readings.len(), 1);
    assert_eq!(reads.load(Ordering::SeqCst), 1);
    let lander = RecordingLander::default();
    let steps = real_steps(&athena, &lander);

    let report = drain::drain(&steps, work_everything(), &Quiet).unwrap();
    let text = display::drain(&report);

    assert_eq!(report.landed, 1, "{text}");
    assert_eq!(landed_jobs(&lander), [job.as_str().to_string()], "{text}");
    assert_eq!(report.jobs[0].outcome, "passed", "{text}");
    assert_eq!(reads.load(Ordering::SeqCst), 1, "not read again: {text}");
}

#[test]
fn a_proposed_request_whose_reading_was_refused_once_is_read_again_then_set_aside_and_not_run() {
    let fx = Fixture::new();
    // The reading modifies a file the repository does not have, so the reading rules refuse it each time.
    let absent = "docs/absent-note.md";
    let tree = fx
        .git
        .run(["ls-tree", "-r", "--name-only", "HEAD"])
        .unwrap();
    assert!(!tree.lines().any(|l| l == absent), "{tree}");
    let mut scenario = Scenario::default();
    scenario.reading = reading(
        &[(absent, "modify")],
        &[
            ("content", "the absent note gains a line"),
            ("behavior", "the tests still pass"),
        ],
    );
    let invocations = scenario.invocations.clone();
    let athena = fx.athena(scenario.script());
    let (job, _) = athena.queue(UNREAD_FIRST).unwrap();
    let job = job.as_str().to_string();
    let _ = athena.go(&job, AcceptedBy::User, &Quiet);
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    assert_eq!(records.jobs[&job].state(), JobState::Proposed);
    assert!(records.jobs[&job].readings.is_empty(), "no reading stored");
    // A refused reading is read once more at once, so the person's `go` made two reader calls.
    let setup_reads = readers(&invocations);
    assert_eq!(setup_reads, 2);
    let lander = RecordingLander::default();
    let lines = Lines::default();
    let steps = real_steps_with(&athena, &lander, &lines);

    let report = drain::drain(&steps, work_everything(), &lines).unwrap();
    let text = display::drain(&report);

    // The batch reads it like a queued request: one read of two reader calls. That read is refused by the
    // same rule as the person's, so it reads once more, told why (two more calls), is refused again, and the
    // request is closed as deemed impossible, not read a fourth time.
    assert_eq!(readers(&invocations) - setup_reads, 4, "{text}");
    assert_eq!(report.landed, 0, "{text}");
    assert!(landed_jobs(&lander).is_empty(), "{text}");
    let line = report
        .jobs
        .iter()
        .find(|j| j.item == job)
        .unwrap_or_else(|| panic!("the batch did not try the request: {text}"));
    assert_eq!(line.outcome, "not read", "{text}");
    assert!(
        line.reason
            .as_deref()
            .is_some_and(|r| r.contains("base commit")),
        "{line:?}"
    );
    assert!(
        report
            .notes
            .iter()
            .any(|n| n.contains("deemed impossible") && n.contains(&job)),
        "{:?}",
        report.notes
    );
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    assert_eq!(
        records.jobs[&job].state(),
        JobState::Closed(OutcomeState::Dropped)
    );
    assert!(records.jobs[&job].job.is_none(), "not dispatched");
}

/// The stored reading `job` has, copied as reading number 2 with `criteria`, committed as a record.
fn seed_second_reading(
    fx: &Fixture,
    job: &str,
    criteria: Vec<athena_data::records::Criterion>,
) -> athena_data::records::Reading {
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    let mut copy = records.jobs[job].readings[0].clone();
    copy.n = 2;
    copy.acceptance_criteria = criteria;
    commit_records_to(
        fx,
        &[AnyRecord::Reading(Box::new(copy.clone()))],
        "Store a second reading",
    );
    copy
}

#[test]
fn a_proposed_request_whose_latest_reading_fails_a_reading_check_is_not_run_by_the_batch() {
    use athena_core::reading::{ReadingCheck, check_reading_text};
    use athena_data::records::{Criterion, CriterionKind};
    let fx = Fixture::new();
    let scenario = rated_scenario();
    let invocations = scenario.invocations.clone();
    let athena = fx.athena(scenario.script());
    let (held, _) = athena.queue(UNREAD_FIRST).unwrap();
    let (control, _) = athena.queue(UNREAD_SECOND).unwrap();
    for job in [&held, &control] {
        athena.go(job.as_str(), AcceptedBy::User, &Quiet).unwrap();
    }
    // The latest reading of `held` has a behavior criterion that names no command to run. The reader's own
    // read would have been refused for it, so it is stored by hand. `control` gets a second reading that
    // passes.
    let bad = seed_second_reading(
        &fx,
        held.as_str(),
        vec![Criterion {
            text: "the producer's report lists the caller-check Grep".into(),
            kind: CriterionKind::Behavior,
        }],
    );
    assert!(
        matches!(
            check_reading_text(&bad, UNREAD_FIRST),
            ReadingCheck::Refuse(_)
        ),
        "the seeded reading must fail a reading check"
    );
    let good = seed_second_reading(
        &fx,
        control.as_str(),
        vec![
            Criterion {
                text: "the demo study has a pin, claims and an intro".into(),
                kind: CriterionKind::Content,
            },
            Criterion {
                text: "the tests still pass".into(),
                kind: CriterionKind::Behavior,
            },
        ],
    );
    assert_eq!(
        check_reading_text(&good, UNREAD_SECOND),
        ReadingCheck::Accept
    );
    let reads = readers(&invocations);
    let lander = RecordingLander::default();
    let steps = real_steps(&athena, &lander);

    let report = drain::drain(&steps, work_everything(), &Quiet).unwrap();
    let text = display::drain(&report);

    assert_eq!(
        landed_jobs(&lander),
        [control.as_str().to_string()],
        "{text}"
    );
    assert!(
        report.jobs.iter().all(|j| j.item != held.as_str()),
        "the request with the failing reading was not started: {text}"
    );
    assert_eq!(readers(&invocations), reads, "nothing was read again");
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    assert_eq!(records.jobs[held.as_str()].state(), JobState::Proposed);
    assert!(records.jobs[held.as_str()].job.is_none(), "not dispatched");
    assert!(
        records.jobs[control.as_str()].job.is_some(),
        "the control ran"
    );
}

#[test]
fn proposed_and_queued_requests_are_run_in_priority_order() {
    let fx = Fixture::new();
    let (script, reads) = reader_fails_for_first_request(1);
    let athena = fx.athena(script);
    // Oldest first: a normal request that a person has read (proposed, reading stored), a low one nobody has
    // read (queued), and last an urgent one whose first read failed (proposed, no reading). Age order alone
    // would put the urgent one last.
    let (normal, _) = athena.queue(UNREAD_SECOND).unwrap();
    athena
        .go(normal.as_str(), AcceptedBy::User, &Quiet)
        .unwrap();
    let low_text = "Add the third demo study to studies/demo/\n- the demo study has a pin, claims and an intro\nPriority: low";
    let (low, _) = athena.queue(low_text).unwrap();
    let urgent_text = format!("{UNREAD_FIRST}\nPriority: urgent");
    let urgent = deferred_with_a_failed_first_read(&fx, &athena, &urgent_text);
    assert_eq!(reads.load(std::sync::atomic::Ordering::SeqCst), 1);
    let ids = queued_ids(&fx);
    assert_eq!(ids, [normal.as_str(), low.as_str(), urgent.as_str()]);
    let lander = RecordingLander::default();
    let steps = real_steps(&athena, &lander);

    let report = drain::drain(&steps, work_everything(), &Quiet).unwrap();
    let text = display::drain(&report);

    assert_eq!(
        items_in_start_order(&report),
        [
            urgent.clone(),
            normal.as_str().to_string(),
            low.as_str().to_string()
        ],
        "{text}"
    );
    assert_eq!(landed_jobs(&lander).first(), Some(&urgent), "{text}");
}

/// Commits two recorded introspections of one cause, in two jobs, so the error review backfill has a repeated
/// cause that nothing has queued a request for.
fn seed_repeated_cause(fx: &Fixture, athena: &Athena) {
    use athena_core::commits::NewFile;
    use athena_data::JobId;
    use athena_data::records::{
        ClassStatus, FailureClass, IntrospectionRecord, IntrospectionStatus, IntrospectionTrigger,
        PreventionKind,
    };
    let at = |n: u32| -> jiff::Timestamp { format!("2026-10-27T09:00:{n:02}Z").parse().unwrap() };
    let rid = |n: u32| RecordId::parse(&format!("20261027-0900{n:02}-1abc")).unwrap();
    let class = FailureClass {
        id: rid(1),
        at: at(1),
        name: "Footer is cut".into(),
        description: "a class".into(),
        status: ClassStatus::Proposed,
        proposed_by: rid(2),
    };
    let mut records = vec![AnyRecord::FailureClass(class.clone())];
    for (n, letter) in [(10u32, 'a'), (11, 'b')] {
        records.push(AnyRecord::Introspection(Box::new(IntrospectionRecord {
            id: rid(n),
            at: at(n),
            trigger: IntrospectionTrigger::Rejection,
            job: Some(JobId::parse(&format!("20261027-0800{n:02}-{letter}bcd")).unwrap()),
            intervention: None,
            class_of_work: "code".into(),
            category: "rejected".into(),
            what_happened: Some("the job was rejected".into()),
            failure_class: Some(class.id.clone()),
            new_class: false,
            earlier_cases: Vec::new(),
            decisions_matched: Vec::new(),
            cause: Some("The footer is cut.".into()),
            prevention_kind: Some(PreventionKind::CodeCheck),
            prevention: Some("Add a code check.".into()),
            proposed_request: Some("Add the check".into()),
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
        })));
    }
    for record in &records {
        let file = NewFile::record(record);
        write_bytes(fx.root(), &file.path, &file.bytes);
    }
    athena.git.run(["add", "-A"]).unwrap();
    athena
        .git
        .run(["commit", "-q", "-m", "Record for the test"])
        .unwrap();
}

fn write_bytes(root: &Path, path: &str, bytes: &[u8]) {
    let full = root.join(path);
    std::fs::create_dir_all(full.parent().unwrap()).unwrap();
    std::fs::write(full, bytes).unwrap();
}

#[test]
fn a_drain_runs_the_backfill_and_the_derivation_at_its_start_and_a_second_drain_writes_nothing() {
    let fx = Fixture::new();
    let athena = fx.athena(Scenario::default().script());
    seed_repeated_cause(&fx, &athena);
    let before = Records::load(&fx.git, &fx.head()).unwrap();
    assert!(athena_core::steward::queued_work(&before).is_empty());

    let lander = RecordingLander::default();
    let steps = real_steps_with(&athena, &lander, &Quiet);
    let ui = Lines::default();
    let no_work = Limits {
        budget_usd: 0.0,
        target_rating: 5,
        max_jobs: 0,
    };
    drain::drain(&steps, no_work, &ui).unwrap();
    let first = ui.0.lock().unwrap().clone();
    assert!(
        first[0].contains("backfill: 1 repeated cause(s) · queued 1"),
        "{first:?}"
    );
    assert!(first[1].contains("evidence labels:"), "{first:?}");
    let after = Records::load(&fx.git, &fx.head()).unwrap();
    assert_eq!(
        athena_core::steward::queued_work(&after).len(),
        1,
        "the backfill queued the root-cause request"
    );

    // A second drain with no new records: both passes run, and neither writes anything.
    let head = fx.head();
    let ui = Lines::default();
    drain::drain(&steps, no_work, &ui).unwrap();
    let second = ui.0.lock().unwrap().clone();
    assert!(
        second[0].contains("queued 0 · re-queued 0 · priority set 0"),
        "{second:?}"
    );
    assert!(second[1].contains("0 derived"), "{second:?}");
    // Both are drain-start duties, so the drain ran them again. Neither changed anything, and the only record
    // written is the report of the pass: one sweep that names the two duties and the drain start.
    let sweeps = assert_only_a_duty_pass_since(&fx, &head);
    assert_eq!(sweeps.len(), 1);
    let pass = sweeps[0].duty_pass.expect("the report is a duty pass");
    assert_eq!(
        pass.occasion,
        athena_data::records::DutyOccasion::DrainStart
    );
    let ran: Vec<&str> = sweeps[0].checks.iter().map(|c| c.check.as_str()).collect();
    assert_eq!(ran, ["error-review", "evidence-labels"]);
    assert!(sweeps[0].checks.iter().all(|c| !c.errored));
}

/// Asserts that the one commit made since `head` holds only a Hestia sweep record, and returns the sweeps in it.
fn assert_only_a_duty_pass_since(
    fx: &Fixture,
    head: &str,
) -> Vec<athena_data::records::HestiaSweep> {
    let count = fx
        .git
        .run(["rev-list", "--count", &format!("{head}..HEAD")])
        .unwrap();
    assert_eq!(count.trim(), "1", "the drain start made one commit");
    let files = fx
        .git
        .run(["show", "--name-only", "--format=", "HEAD"])
        .unwrap();
    let files: Vec<&str> = files.lines().filter(|l| !l.trim().is_empty()).collect();
    assert_eq!(files.len(), 1, "{files:?}");
    assert!(files[0].starts_with("records/hestia-sweeps/"), "{files:?}");
    let before = Records::load(&fx.git, head).unwrap().hestia_sweeps.len();
    let after = Records::load(&fx.git, &fx.head()).unwrap().hestia_sweeps;
    assert_eq!(after.len(), before + 1);
    after
        .into_iter()
        .filter(|s| s.duty_pass.is_some())
        .max_by_key(|s| (s.at, s.id.clone()))
        .into_iter()
        .collect()
}

fn real_steps_with<'a>(
    athena: &'a Athena,
    lander: &'a RecordingLander,
    ui: &'a (dyn athena_core::Ui + Sync),
) -> RealSteps<'a> {
    RealSteps {
        athena,
        ui,
        page: &StubPage,
        lander,
    }
}

const GONE_REQUEST: &str =
    "Edit crates/gone/lib.rs and README.md\nDepends on 20261012-075824-1x28\n- it is edited";

fn gone_questions() -> [&'static str; 2] {
    [
        "the touched path crates/gone/lib.rs does not exist at the base commit",
        "the referenced job 20261012-075824-1x28 is not among the records",
    ]
}

#[test]
fn the_plan_of_an_unread_request_names_a_missing_path_and_an_unresolved_referenced_job() {
    let fx = Fixture::new();
    let athena = fx.athena(Scenario::default().script());
    let (job, _) = athena.queue(GONE_REQUEST).unwrap();
    let steps = RealSteps {
        athena: &athena,
        ui: &Quiet,
        page: &StubPage,
        lander: &RecordingLander::default(),
    };
    let queue = steps.queue().unwrap();
    let entry = queue.plan.iter().find(|e| e.id == job.as_str()).unwrap();
    assert_eq!(entry.rung, Some(Ladder::Implementation));
    assert_eq!(entry.open_questions, gone_questions());
}

#[test]
fn the_plan_of_a_read_job_names_a_missing_path_and_an_unresolved_referenced_job_after_the_reading()
{
    let fx = Fixture::new();
    let mut scenario = Scenario::default();
    // The reading names the same deliverables the request does.
    scenario.reading = reading(
        &[("crates/gone/lib.rs", "modify"), ("README.md", "modify")],
        &[("content", "it is edited")],
    );
    let athena = fx.athena(scenario.script());
    // A reading may only modify a file that exists at its base commit, so the file is there when the job is
    // read and is removed afterwards: the plan, made at the later commit, finds it missing.
    commit_files(
        &fx,
        &[("crates/gone/lib.rs", "pub fn gone() {}\n")],
        "Add the file the request edits",
    );
    let (job, _) = athena.queue(GONE_REQUEST).unwrap();
    // Read it for real first: it is in state proposed afterwards.
    athena.go(job.as_str(), AcceptedBy::Flag, &Quiet).unwrap();
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    assert_eq!(records.jobs[job.as_str()].state(), JobState::Proposed);
    assert_eq!(records.jobs[job.as_str()].readings.len(), 1);
    std::fs::remove_file(fx.root().join("crates/gone/lib.rs")).unwrap();
    fx.git.run(["add", "-A"]).unwrap();
    fx.git
        .run(["commit", "-q", "-m", "Remove the file the request edits"])
        .unwrap();
    let steps = RealSteps {
        athena: &athena,
        ui: &Quiet,
        page: &StubPage,
        lander: &RecordingLander::default(),
    };
    let queue = steps.queue().unwrap();
    assert_eq!(
        queue.items,
        [Item {
            read: true,
            ..Item::queued(job.as_str(), &queue.items[0].title)
        }]
    );
    let entry = queue.plan.iter().find(|e| e.id == job.as_str()).unwrap();
    assert_eq!(entry.rung, Some(Ladder::Implementation));
    // The reading's deliverables are planned too, so there may be more questions than the request's own.
    for question in gone_questions() {
        assert!(
            entry.open_questions.iter().any(|q| q == question),
            "{question}: {:?}",
            entry.open_questions
        );
    }
}

// ---------------------------------------------------------------------------------------------------------
// A request that has been read stays in the plan and in the queue

fn real_steps<'a>(athena: &'a Athena, lander: &'a RecordingLander) -> RealSteps<'a> {
    RealSteps {
        athena,
        ui: &Quiet,
        page: &StubPage,
        lander,
    }
}

fn readers(invocations: &std::sync::Mutex<Vec<Role>>) -> usize {
    invocations
        .lock()
        .unwrap()
        .iter()
        .filter(|r| **r == Role::Reader)
        .count()
}

fn queued_ids(fx: &Fixture) -> Vec<String> {
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    athena_core::steward::queued_work(&records)
        .into_iter()
        .map(|w| w.job.as_str().to_string())
        .collect()
}

/// Limits that do not stop at the first rating, so every queued item is worked.
fn work_everything() -> Limits {
    Limits {
        budget_usd: 100.0,
        target_rating: 5,
        max_jobs: 10,
    }
}

// ---------------------------------------------------------------------------------------------------------
// The in-flight table, through the drain over the real steps and the real `Athena::go_with_stages`

/// One look at the in-flight table, taken when an agent starts or a progress line appears. The agent starts
/// are seen from the fake agent's script; the progress lines only trigger a look (production never reads
/// them, and the assertions are on the table the look found).
#[derive(Debug, Clone)]
struct TableLook {
    at: &'static str,
    /// The working directory the agent was started in, for an agent start.
    workdir: Option<std::path::PathBuf>,
    workdir_exists: bool,
    rows: Vec<InFlightRow>,
}

type Looks = Arc<std::sync::Mutex<Vec<TableLook>>>;

fn look(root: &Path, looks: &Looks, at: &'static str, workdir: Option<&Path>) {
    let found = TableLook {
        at,
        workdir: workdir.map(Path::to_path_buf),
        workdir_exists: workdir.is_some_and(Path::is_dir),
        rows: InFlight::at(root).read().rows,
    };
    looks.lock().unwrap().push(found);
}

/// The script, looking at the table at every reader, producer and verifier start.
fn watching(inner: Script, root: std::path::PathBuf, looks: Looks) -> Script {
    Box::new(move |spec| {
        let at = match spec.role {
            Role::Reader => Some("reader"),
            Role::Producer => Some("producer"),
            Role::Verifier => Some("verifier"),
            _ => None,
        };
        if let Some(at) = at {
            look(&root, &looks, at, Some(&spec.workdir));
        }
        inner(spec)
    })
}

/// The progress lines that trigger a look: the checks line, and the line that dispatches a job.
struct TableUi {
    root: std::path::PathBuf,
    looks: Looks,
}

impl athena_core::Ui for TableUi {
    fn line(&self, text: &str) {
        let at = if text.starts_with("checks     ") {
            "checks"
        } else if text.starts_with("dispatched ") {
            "dispatched"
        } else {
            return;
        };
        look(&self.root, &self.looks, at, None);
    }
}

/// What a watched drain did.
struct Watched {
    report: drain::Report,
    job: String,
    root: std::path::PathBuf,
    looks: Vec<TableLook>,
    landed: Vec<String>,
}

impl Watched {
    fn stages_at(&self, at: &str) -> Vec<Vec<(String, Stage)>> {
        self.looks
            .iter()
            .filter(|l| l.at == at)
            .map(|l| l.rows.iter().map(|r| (r.job.clone(), r.stage)).collect())
            .collect()
    }

    fn rows_left(&self) -> Vec<InFlightRow> {
        InFlight::at(&self.root).read().rows
    }
}

/// Drains one queued request over the real steps, with the table watched. `prepare` runs once the state
/// directory exists and before the drain starts.
fn drain_watched(fx: &Fixture, inner: Script, prepare: impl FnOnce(&Path)) -> Watched {
    let root = fx.state.path().join("repo");
    let looks: Looks = Looks::default();
    let athena = fx.athena(watching(inner, root.clone(), looks.clone()));
    let job = queue_steward_request(&athena, "Add a greeting to the README.");
    std::fs::create_dir_all(&root).unwrap();
    prepare(&root);
    let ui = TableUi {
        root: root.clone(),
        looks: looks.clone(),
    };
    let lander = RecordingLander::default();
    let steps = RealSteps {
        athena: &athena,
        ui: &ui,
        page: &StubPage,
        lander: &lander,
    };
    let report = drain::drain(&steps, work_everything(), &Quiet).unwrap();
    let landed = lander
        .0
        .lock()
        .unwrap()
        .iter()
        .map(|(job, _)| job.clone())
        .collect();
    let looks = looks.lock().unwrap().clone();
    Watched {
        report,
        job,
        root,
        looks,
        landed,
    }
}

/// A producer report whose second criterion is unmet, so the producer is sent back once.
fn unmet_report() -> serde_json::Value {
    let texts = criteria_texts(&default_reading());
    let mut report = producer_report("Added a greeting line.", &["cargo test --locked"]);
    report["criteria_check"] = json!([
        criterion_check(&texts[0], "met"),
        criterion_check(&texts[1], "unmet"),
    ]);
    report
}

/// A verdict that rejects the work: the first criterion is unmet.
fn rejecting_verdict() -> serde_json::Value {
    json!({
        "verdict": "fail",
        "criteria": [
            { "criterion": "criterion 1", "met": false, "evidence": "missing", "commands": [] },
            { "criterion": "criterion 2", "met": true, "evidence": "ran", "commands": ["cargo test"] }
        ],
        "findings": [{
            "severity": "major",
            "summary": "the description lists no callers",
            "evidence": "the change description is missing",
            "location": "README.md"
        }],
        "request_misread": false,
        "request_misread_reason": null,
        "summary": "Rejected."
    })
}

/// A script that plays `first` until the second reader call (the retry's reading) and `second` after it.
fn phased(first: Scenario, second: Scenario) -> Script {
    let readers = Arc::new(std::sync::Mutex::new(0usize));
    let (first, second) = (first.script(), second.script());
    Box::new(move |spec| {
        if spec.role == Role::Reader {
            *readers.lock().unwrap() += 1;
        }
        if *readers.lock().unwrap() > 1 {
            second(spec)
        } else {
            first(spec)
        }
    })
}

#[test]
fn in_flight_row_names_the_producers_live_work_tree() {
    let fx = Fixture::new();
    let watched = drain_watched(&fx, Scenario::default().script(), |_| {});
    assert_eq!(
        watched.report.landed,
        1,
        "{}",
        display::drain(&watched.report)
    );

    let producer: Vec<&TableLook> = watched
        .looks
        .iter()
        .filter(|l| l.at == "producer")
        .collect();
    assert_eq!(producer.len(), 1);
    let at_producer = producer[0];
    // One row, for the job under run, at the producer stage.
    assert_eq!(at_producer.rows.len(), 1, "{:?}", at_producer.rows);
    let row = &at_producer.rows[0];
    assert_eq!(row.job, watched.job);
    assert_eq!(row.stage, Stage::Producer);
    // The worktree is the producer's live work tree: where its invocation runs, under the job's own
    // directory, and never the place the work of a timed out job is kept.
    let live = watched.root.join("jobs").join(&watched.job).join("work");
    assert_eq!(row.worktree, live);
    assert_eq!(at_producer.workdir.as_deref(), Some(live.as_path()));
    assert!(
        at_producer.workdir_exists,
        "the row names a directory that exists while the producer runs"
    );
    assert!(
        !row.worktree.starts_with(watched.root.join("kept")),
        "{}",
        row.worktree.display()
    );
    assert_ne!(
        row.worktree,
        watched.root.join("kept").join(&watched.job).join("work")
    );
    // Nothing is left behind, and a missing file at the start made no note.
    assert!(watched.rows_left().is_empty());
    assert!(!watched.root.join("in-flight.json").exists());
    assert!(
        watched
            .report
            .notes
            .iter()
            .all(|n| !n.contains("in-flight")),
        "{:?}",
        watched.report.notes
    );
}

#[test]
fn in_flight_row_goes_producer_checks_verifier_and_is_producer_again_after_a_self_check_send_back()
{
    let fx = Fixture::new();
    let mut scenario = Scenario::default();
    scenario.report = unmet_report();
    scenario.report_when_sent_back = Some(producer_report(
        "Added a greeting line.",
        &["cargo test --locked"],
    ));
    let watched = drain_watched(&fx, scenario.script(), |_| {});
    assert_eq!(
        watched.report.landed,
        1,
        "{}",
        display::drain(&watched.report)
    );

    let seen: Vec<(&str, Vec<(String, Stage)>)> = watched
        .looks
        .iter()
        .filter(|l| l.at != "reader" && l.at != "dispatched")
        .map(|l| {
            (
                l.at,
                l.rows.iter().map(|r| (r.job.clone(), r.stage)).collect(),
            )
        })
        .collect();
    let job = watched.job.clone();
    // The producer ran twice (the second time after the send-back) and both times the row said producer,
    // with the same live work tree; then checks and verifier.
    assert_eq!(
        seen,
        [
            ("producer", vec![(job.clone(), Stage::Producer)]),
            ("producer", vec![(job.clone(), Stage::Producer)]),
            ("checks", vec![(job.clone(), Stage::Checks)]),
            ("verifier", vec![(job, Stage::Verifier)]),
        ]
    );
    let work: Vec<_> = watched
        .looks
        .iter()
        .filter(|l| l.at == "producer")
        .map(|l| (l.rows[0].worktree.clone(), l.workdir.clone().unwrap()))
        .collect();
    assert_eq!(work[0], work[1]);
    assert_eq!(work[0].0, work[0].1);
    assert!(watched.rows_left().is_empty());
}

#[test]
fn in_flight_row_moves_from_verifier_back_to_producer_when_the_rejected_job_is_retried() {
    let fx = Fixture::new();
    let mut first = Scenario::default();
    first.verdict = rejecting_verdict();
    let watched = drain_watched(&fx, phased(first, Scenario::default()), |_| {});
    assert_eq!(
        watched.report.landed,
        1,
        "{}",
        display::drain(&watched.report)
    );
    let first_job = watched.job.clone();
    let retry_job = watched.report.jobs[1].job.clone();
    assert_ne!(retry_job, first_job, "the retry is a new job");

    // First attempt: producer, then checks, then verifier, one row throughout.
    let producers = watched.stages_at("producer");
    assert_eq!(producers.len(), 2);
    assert_eq!(producers[0], [(first_job.clone(), Stage::Producer)]);
    assert_eq!(
        watched.stages_at("checks")[0],
        [(first_job.clone(), Stage::Checks)]
    );
    let verifiers = watched.stages_at("verifier");
    assert_eq!(verifiers[0], [(first_job.clone(), Stage::Verifier)]);
    // The rejected job's row waits while the retry is read (the reader also runs for the introspection of
    // the rejection, which sees the same table); there is still one row, still at the verifier.
    let readers = watched.stages_at("reader");
    assert_eq!(readers.len(), 3, "{:#?}", watched.looks);
    assert_eq!(readers[0], []);
    assert_eq!(readers[1], [(first_job.clone(), Stage::Verifier)]);
    assert_eq!(readers[2], [(first_job.clone(), Stage::Verifier)]);
    // When the retry job is dispatched the row belongs to it, with the stage the rejected job reached.
    let dispatched = watched.stages_at("dispatched");
    assert_eq!(dispatched.len(), 2);
    assert_eq!(dispatched[0], []);
    assert_eq!(dispatched[1], [(retry_job.clone(), Stage::Verifier)]);
    // The retry's producer sets it to producer again: one row, the retry's, with the retry's work tree.
    assert_eq!(producers[1], [(retry_job.clone(), Stage::Producer)]);
    let second_producer = watched
        .looks
        .iter()
        .filter(|l| l.at == "producer")
        .nth(1)
        .unwrap();
    let live = watched.root.join("jobs").join(&retry_job).join("work");
    assert_eq!(second_producer.rows[0].worktree, live);
    assert_eq!(second_producer.workdir.as_deref(), Some(live.as_path()));
    assert!(watched.rows_left().is_empty());
}

#[test]
fn in_flight_row_goes_when_an_item_fails_twice() {
    let fx = Fixture::new();
    let mut first = Scenario::default();
    first.verdict = rejecting_verdict();
    // A different criterion each time: two rejections of one criterion would pause the line. The line is
    // flagged, and a flagged or paused line is passed over after the second failure, not counted as failed.
    let mut second = Scenario::default();
    second.verdict = rejecting_second_criterion();
    let watched = drain_watched(&fx, phased(first, second), |_| {});
    assert_eq!(watched.report.landed, 0);
    assert_eq!(
        watched
            .report
            .jobs
            .iter()
            .filter(|j| j.item == watched.job)
            .count(),
        2,
        "both attempts were made"
    );
    assert!(watched.landed.is_empty());
    assert!(watched.rows_left().is_empty());
    assert!(!watched.root.join("in-flight.json").exists());
}

fn leftover_row() -> InFlightRow {
    InFlightRow {
        job: "20260101-000000-zzzz".into(),
        stage: Stage::Verifier,
        worktree: "/gone/jobs/20260101-000000-zzzz/work".into(),
    }
}

#[test]
fn a_row_of_a_job_with_no_record_is_reported_as_left_alone_and_stays_in_the_table() {
    let fx = Fixture::new();
    let watched = drain_watched(&fx, Scenario::default().script(), |root| {
        InFlight::at(root).set(leftover_row()).unwrap();
    });
    let note = watched
        .report
        .notes
        .iter()
        .find(|n| n.contains("20260101-000000-zzzz"))
        .unwrap_or_else(|| panic!("{:?}", watched.report.notes));
    assert!(
        note.contains("verifier")
            && note.contains("left alone")
            && note.contains("the job has no record"),
        "{note}"
    );
    assert!(!note.contains("not acted on"), "{note}");
    // Only the queued request ran and landed; the leftover row is untouched.
    assert_eq!(watched.landed, std::slice::from_ref(&watched.job));
    assert!(
        watched
            .looks
            .iter()
            .all(|l| l.at != "reader" || l.rows == [leftover_row()])
    );
    assert_eq!(watched.rows_left(), [leftover_row()]);
}

#[test]
fn a_table_that_cannot_be_read_is_noted_moved_aside_and_the_drain_goes_on() {
    let fx = Fixture::new();
    let watched = drain_watched(&fx, Scenario::default().script(), |root| {
        std::fs::write(root.join("in-flight.json"), "{ not a table").unwrap();
    });
    assert_eq!(
        watched.report.landed,
        1,
        "{}",
        display::drain(&watched.report)
    );
    assert!(
        watched
            .report
            .notes
            .iter()
            .any(|n| n.contains("in-flight") && n.contains("in-flight.json.corrupt")),
        "{:?}",
        watched.report.notes
    );
    assert_eq!(
        std::fs::read_to_string(watched.root.join("in-flight.json.corrupt")).unwrap(),
        "{ not a table"
    );
    // The drain's own rows were written fresh and are gone again.
    assert!(watched.rows_left().is_empty());
}

const FIRST: &str = "Add the demo study to the studies directory.";
const SECOND: &str = "Add the demo study to the studies folder.";

#[test]
fn a_plan_that_reads_requests_leaves_them_in_the_plan_and_in_the_queue() {
    let fx = Fixture::new();
    let scenario = rated_scenario();
    let invocations = scenario.invocations.clone();
    let athena = fx.athena(scenario.script());
    let (first, _) = athena.queue(FIRST).unwrap();
    let (second, _) = athena.queue(SECOND).unwrap();
    let lander = RecordingLander::default();
    let steps = real_steps(&athena, &lander);
    assert!(steps.queue().unwrap().items.iter().all(|i| !i.read));

    let report = drain::plan(&steps, 4.0, &Quiet).unwrap();
    assert_eq!(readers(&invocations), 2, "both were read by the plan");
    assert!(report.spent_usd > 0.0);
    let in_plan: Vec<&str> = report.entries.iter().map(|e| e.id.as_str()).collect();
    assert_eq!(in_plan, [first.as_str(), second.as_str()]);
    assert_eq!(report.plan.order.len(), 2, "{:?}", report.plan);
    assert!(report.plan.refused.is_empty(), "{:?}", report.plan.refused);

    // The records now say they were read, and the queue still holds them, marked read.
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    for job in [&first, &second] {
        assert_eq!(records.jobs[job.as_str()].state(), JobState::Proposed);
    }
    let queue = steps.queue().unwrap();
    let held: Vec<(&str, bool)> = queue
        .items
        .iter()
        .map(|i| (i.job.as_str(), i.read))
        .collect();
    assert_eq!(held, [(first.as_str(), true), (second.as_str(), true)]);
    assert_eq!(queue.plan.len(), 2);
}

#[test]
fn a_second_plan_lists_the_same_open_requests_and_reads_nothing_again() {
    let fx = Fixture::new();
    let scenario = rated_scenario();
    let invocations = scenario.invocations.clone();
    let athena = fx.athena(scenario.script());
    athena.queue(FIRST).unwrap();
    athena.queue(SECOND).unwrap();
    let lander = RecordingLander::default();
    let steps = real_steps(&athena, &lander);

    let one = drain::plan(&steps, 4.0, &Quiet).unwrap();
    let two = drain::plan(&steps, 4.0, &Quiet).unwrap();
    let ids =
        |r: &drain::PlanReport| -> Vec<String> { r.entries.iter().map(|e| e.id.clone()).collect() };
    assert_eq!(ids(&one).len(), 2);
    assert_eq!(ids(&two), ids(&one));
    assert_eq!(two.plan.order, one.plan.order);
    assert!(!display::plan(&two).contains("nothing is open"));
    assert_eq!(readers(&invocations), 2, "the second plan read nothing");
    assert_eq!(two.spent_usd, 0.0);
}

#[test]
fn drain_works_the_requests_a_plan_read_in_plan_order_without_reading_them_again() {
    let fx = Fixture::new();
    let scenario = rated_scenario();
    let invocations = scenario.invocations.clone();
    let athena = fx.athena(scenario.script());
    athena.queue(FIRST).unwrap();
    athena.queue(SECOND).unwrap();
    let lander = RecordingLander::default();
    let steps = real_steps(&athena, &lander);

    let planned = drain::plan(&steps, 4.0, &Quiet).unwrap();
    assert_eq!(readers(&invocations), 2);
    // Two jobs may start, so a failed second attempt (a re-reading) is not made.
    let limits = Limits {
        max_jobs: 2,
        ..work_everything()
    };
    let report = drain::drain(&steps, limits, &Quiet).unwrap();
    let text = display::drain(&report);
    // (A failed job is introspected by a reader-role call, so count readings, not reader calls.)
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    for job in &planned.plan.order {
        assert_eq!(records.jobs[job].readings.len(), 1, "read once: {text}");
    }
    assert_eq!(report.jobs.len(), 2, "{text}");
    let worked: Vec<&str> = report.jobs.iter().map(|j| j.item.as_str()).collect();
    assert_eq!(worked, planned.plan.order, "{text}");
    assert_eq!(report.landed, 1, "the first landed: {text}");
    assert_eq!(lander.0.lock().unwrap()[0].0, report.jobs[0].job);
}

#[test]
fn the_default_plan_budget_affords_a_read_and_a_drain_budget_of_zero_reads_nothing() {
    let fx = Fixture::new();
    let scenario = rated_scenario();
    let invocations = scenario.invocations.clone();
    let athena = fx.athena(scenario.script());
    let (job, _) = athena.queue(FIRST).unwrap();
    let lander = RecordingLander::default();
    let steps = real_steps(&athena, &lander);
    // With the repository's own caps (athena.toml) a read plus a run is more than the default budget of 2,
    // and a read alone fits it.
    let caps = steps.caps().unwrap();
    assert_eq!((caps.read, caps.run), (2.0, 50.0));
    assert!(caps.read + caps.run > 2.0 && caps.read <= 2.0);

    // Drain with no budget reads nothing: the budget is spent before the first call.
    let refused = drain::drain(
        &steps,
        Limits {
            budget_usd: 0.0,
            ..work_everything()
        },
        &Quiet,
    )
    .unwrap();
    assert_eq!(readers(&invocations), 0, "{}", display::drain(&refused));

    // Plan at the same budget reads, and the request stays queued.
    let report = drain::plan(&steps, 2.0, &Quiet).unwrap();
    assert_eq!(readers(&invocations), 1, "{:?}", report.notes);
    assert_eq!(queued_ids(&fx), [job.as_str()]);
    let queue = steps.queue().unwrap();
    assert_eq!(queue.items.len(), 1);
    assert!(queue.items[0].read);
}

#[test]
fn plan_reserves_only_the_read_cap_with_the_stub_caps() {
    // Stub caps: read 0.2, run 1.0. A budget of 0.3 fits a read, not a read and a run.
    let stub = Stub {
        items: vec!["vague"],
        plan: vec![vague("vague")],
        ..Stub::default()
    };
    drain::plan(&stub, 0.3, &Quiet).unwrap();
    assert_eq!(stub.log(), ["read vague"]);
    // Drain reads at 0.3 too, since a call starts while spend is below the budget; at 0 it reads nothing.
    let stub = Stub {
        items: vec!["vague"],
        plan: vec![vague("vague")],
        ..Stub::default()
    };
    drain::drain(&stub, limits(0.3), &Quiet).unwrap();
    assert_eq!(stub.log().first().map(String::as_str), Some("read vague"));
    let stub = Stub {
        items: vec!["vague"],
        plan: vec![vague("vague")],
        ..Stub::default()
    };
    drain::drain(&stub, limits(0.0), &Quiet).unwrap();
    assert!(stub.log().is_empty(), "{:?}", stub.log());
}

// What stays out of the queue, over real records.

/// Commits a request on `channel` and returns its job id.
fn request_on(athena: &Athena, channel: &str, text: &str) -> String {
    let id = RecordId::generate(athena_core::now());
    let job = athena_data::JobId::Id(id);
    let request = athena_data::records::Request {
        job: job.clone(),
        text: text.into(),
        received_at: athena_core::now(),
        channel: channel.into(),
    };
    let file = athena_core::commits::NewFile::record(&AnyRecord::Request(request));
    Committer {
        git: &athena.git,
        state: &athena.state,
    }
    .commit_records(
        std::slice::from_ref(&file),
        &message(
            "Queue a request",
            "A request.",
            &[("Athena-Job", job.as_str().to_string())],
        ),
    )
    .unwrap();
    job.as_str().to_string()
}

#[test]
fn a_read_request_on_a_channel_drain_does_not_work_stays_out_of_the_queue() {
    let fx = Fixture::new();
    let athena = fx.athena(rated_scenario().script());
    let web = request_on(&athena, "web", FIRST);
    athena.go(&web, AcceptedBy::Flag, &Quiet).unwrap();
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    assert_eq!(records.jobs[&web].state(), JobState::Proposed);
    assert!(queued_ids(&fx).is_empty());
    // A read request of a drained channel is listed beside it.
    let (cli, _) = athena.queue(SECOND).unwrap();
    athena.go(cli.as_str(), AcceptedBy::Flag, &Quiet).unwrap();
    assert_eq!(queued_ids(&fx), [cli.as_str()]);
}

#[test]
fn a_closed_job_stays_out_of_the_queue() {
    let fx = Fixture::new();
    let athena = fx.athena(rated_scenario().script());
    let (job, _) = athena.queue(FIRST).unwrap();
    athena.go(job.as_str(), AcceptedBy::Flag, &Quiet).unwrap();
    assert_eq!(queued_ids(&fx), [job.as_str()], "read, so far");
    athena
        .close(job.as_str(), "no longer wanted", &Quiet)
        .unwrap();
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    assert!(matches!(
        records.jobs[job.as_str()].state(),
        JobState::Closed(_)
    ));
    assert!(queued_ids(&fx).is_empty());
}

#[test]
fn a_declined_job_stays_out_of_the_queue() {
    let fx = Fixture::new();
    let athena = fx.athena(declining_vague(rated_scenario()));
    let (job, _) = athena.queue("make it better").unwrap();
    assert_eq!(queued_ids(&fx), [job.as_str()], "unread, so far");
    athena.go(job.as_str(), AcceptedBy::Flag, &Quiet).unwrap();
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    assert_eq!(records.jobs[job.as_str()].state(), JobState::Declined);
    assert!(queued_ids(&fx).is_empty());
}

#[test]
fn a_running_job_stays_out_of_the_queue() {
    let fx = Fixture::new();
    let mut scenario = rated_scenario();
    // The hook runs inside the verifier's turn: the job is dispatched (its prediction commit is made) and has
    // no outcome yet, as a running job does.
    let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
    let during = seen.clone();
    let root = fx.root().to_path_buf();
    scenario.during_verification = Some(Arc::new(move || {
        let git = athena_git::Git::at(&root);
        let records = Records::load(&git, &git.head().unwrap().unwrap()).unwrap();
        let states: Vec<JobState> = records.jobs.values().map(|j| j.state()).collect();
        let queued: Vec<String> = athena_core::steward::queued_work(&records)
            .into_iter()
            .map(|w| w.job.as_str().to_string())
            .collect();
        during.lock().unwrap().push((states, queued));
    }));
    let athena = fx.athena(scenario.script());
    let (job, _) = athena.queue(FIRST).unwrap();
    athena.go(job.as_str(), AcceptedBy::Flag, &Quiet).unwrap();
    assert_eq!(queued_ids(&fx), [job.as_str()], "read and waiting");
    athena.go(job.as_str(), AcceptedBy::Flag, &Quiet).unwrap();

    let seen = seen.lock().unwrap();
    assert!(!seen.is_empty(), "the verifier ran");
    let (states, queued) = &seen[0];
    assert_eq!(states, &[JobState::Dispatched], "dispatched, not finished");
    assert!(queued.is_empty(), "{queued:?}");
}

// Jobs a restart interrupted.

#[test]
fn an_interrupted_job_is_retried_first_and_then_run() {
    let stub = Stub {
        interrupted: vec!["a"],
        outcomes: passing(),
        ratings: RefCell::new(vec![1]),
        ..Stub::default()
    };
    let report = drain::drain(&stub, limits(9.0), &Quiet).unwrap();
    // It is read again as a retry (a new job), and that job is run, with no reading of the request itself.
    assert_eq!(
        stub.log(),
        ["reread a", "run a-retry", "land a-retry", "rate"]
    );
    assert_eq!(report.jobs.len(), 1);
    assert_eq!(report.jobs[0].item, "a");
    assert_eq!(report.jobs[0].job, "a-retry");
    assert_eq!(report.landed, 1);
}

/// A script that kills the producer while `kill` is set, so a job's run is cut short.
fn killing_producer(kill: Arc<std::sync::atomic::AtomicBool>) -> Script {
    let base = rated_scenario().script();
    Box::new(move |spec| {
        let mut turn = base(spec);
        if spec.role == Role::Producer && kill.load(std::sync::atomic::Ordering::SeqCst) {
            turn.outcome = athena_data::records::InvocationOutcome::Killed;
            turn.structured = None;
        }
        turn
    })
}

/// Reads and runs `job` under a script that kills its producer, then cuts the history back to just before the
/// closing commit: the job is dispatched with no process and no closing record, as after a machine restart.
fn interrupt(fx: &Fixture, athena: &Athena, job: &str) {
    athena.go(job, AcceptedBy::Flag, &Quiet).unwrap();
    athena.go(job, AcceptedBy::Flag, &Quiet).unwrap();
    for _ in 0..6 {
        let records = Records::load(&fx.git, &fx.head()).unwrap();
        if records.jobs[job].state() == JobState::Dispatched {
            return;
        }
        fx.git.run(["reset", "-q", "--hard", "HEAD~1"]).unwrap();
    }
    panic!("the job never was dispatched without an outcome");
}

#[test]
fn drain_lists_and_retries_an_interrupted_job_and_leaves_one_on_another_channel_alone() {
    let fx = Fixture::new();
    let kill = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let athena = fx.athena(killing_producer(kill.clone()));
    let (cli, _) = athena.queue(FIRST).unwrap();
    let cli = cli.as_str().to_string();
    let web = request_on(&athena, "web", SECOND);
    interrupt(&fx, &athena, &cli);
    interrupt(&fx, &athena, &web);
    kill.store(false, std::sync::atomic::Ordering::SeqCst);

    let lander = RecordingLander::default();
    let steps = real_steps(&athena, &lander);
    let queue = steps.queue().unwrap();
    let listed: Vec<(&str, bool)> = queue
        .items
        .iter()
        .map(|i| (i.job.as_str(), i.interrupted))
        .collect();
    assert_eq!(listed, [(cli.as_str(), true)], "only the drained channel");

    let report = drain::drain(&steps, limits(100.0), &Quiet).unwrap();
    assert_eq!(report.stop, Stop::TargetMet, "{}", display::drain(&report));
    assert_eq!(report.jobs.len(), 1, "{}", display::drain(&report));
    let line = &report.jobs[0];
    assert_eq!(line.item, cli);
    assert_ne!(line.job, cli, "the retry is a new job");
    assert_eq!(line.outcome, "passed");
    assert_eq!(report.landed, 1);
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    let request = records.jobs[line.job.as_str()].request.as_ref().unwrap();
    assert_eq!(request.text, format!("try again on {cli}"));
    assert_eq!(
        records.jobs[&web].state(),
        JobState::Dispatched,
        "left alone"
    );

    // The retry is recorded, so the interrupted job is not listed (and retried) again.
    assert!(steps.queue().unwrap().items.is_empty());
}

/// A process id that is not running: a child that has exited, in its own process group.
fn exited_pid() -> i32 {
    use std::os::unix::process::CommandExt;
    let mut child = std::process::Command::new("true")
        .process_group(0)
        .spawn()
        .unwrap();
    child.wait().unwrap();
    child.id() as i32
}

#[test]
fn a_job_with_a_dead_registered_process_is_listed_and_retried_by_the_drain() {
    let fx = Fixture::new();
    let kill = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let athena = fx.athena(killing_producer(kill.clone()));
    let (cli, _) = athena.queue(FIRST).unwrap();
    let cli = cli.as_str().to_string();
    interrupt(&fx, &athena, &cli);
    kill.store(false, std::sync::atomic::Ordering::SeqCst);
    // What a container restart leaves: a registry entry whose process is gone.
    athena
        .state
        .registry()
        .register(exited_pid(), &cli, "producer")
        .unwrap();
    assert!(athena.running(&cli), "the dead entry is present");

    let lander = RecordingLander::default();
    let steps = real_steps(&athena, &lander);
    let queue = steps.queue().unwrap();
    let listed: Vec<(&str, bool)> = queue
        .items
        .iter()
        .map(|i| (i.job.as_str(), i.interrupted))
        .collect();
    assert_eq!(listed, [(cli.as_str(), true)], "listed as interrupted");
    assert!(!athena.running(&cli), "the dead entry was dropped");

    let report = drain::drain(&steps, limits(100.0), &Quiet).unwrap();
    assert_eq!(report.stop, Stop::TargetMet, "{}", display::drain(&report));
    assert_eq!(report.jobs.len(), 1, "{}", display::drain(&report));
    let line = &report.jobs[0];
    assert_eq!(line.item, cli);
    assert_ne!(line.job, cli, "the retry is a new job");
    assert_eq!(line.outcome, "passed");
    assert_eq!(report.landed, 1);
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    let request = records.jobs[line.job.as_str()].request.as_ref().unwrap();
    assert_eq!(request.text, format!("try again on {cli}"));
}

/// The jobs whose request is `try again on <job>`.
fn retries_of(records: &Records, job: &str) -> Vec<String> {
    let again = format!("try again on {job}");
    records
        .request_jobs()
        .into_iter()
        .filter(|j| j.request.as_ref().is_some_and(|r| r.text == again))
        .map(|j| j.id().as_str().to_string())
        .collect()
}

/// A row for `job` at `stage`, as a drain that was killed in that stage leaves it.
fn leave_row(athena: &Athena, job: &str, stage: Stage) {
    let id = athena_data::JobId::parse(job).unwrap();
    InFlight::at(athena.state.root())
        .set(InFlightRow {
            job: job.to_string(),
            stage,
            worktree: athena.state.work_dir(&id),
        })
        .unwrap();
}

/// A script that kills the producer while `kill` is set. Once it is not, the first retry's reader reads the
/// study `demo` and the second retry's reader reads the study `other`, so each retry lands its own files
/// (the first landing would otherwise make the second retry's `create` of the same files refused).
fn killing_then_two_studies(kill: Arc<std::sync::atomic::AtomicBool>) -> Script {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let first = killing_producer(kill.clone());
    let second = rated_scenario_in("other").script();
    let readers = AtomicUsize::new(0);
    Box::new(move |spec| {
        if kill.load(Ordering::SeqCst) {
            return first(spec);
        }
        if spec.role == Role::Reader {
            readers.fetch_add(1, Ordering::SeqCst);
        }
        if readers.load(Ordering::SeqCst) >= 2 {
            second(spec)
        } else {
            first(spec)
        }
    })
}

#[test]
fn a_killed_drains_in_flight_rows_are_recovered_and_each_recovery_is_stated() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let fx = Fixture::new();
    let kill = Arc::new(AtomicBool::new(true));
    let athena = fx.athena(killing_then_two_studies(kill.clone()));
    // The two channels production writes: the user's deferred request (`cli`) and the steward's.
    let (cli, _) = athena.queue(FIRST).unwrap();
    let cli = cli.as_str().to_string();
    let steward = queue_steward_request(&athena, SECOND);
    interrupt(&fx, &athena, &cli);
    interrupt(&fx, &athena, &steward);
    kill.store(false, Ordering::SeqCst);
    // The killed drain left a row for each job and no process: no registry entry and no job lock.
    leave_row(&athena, &cli, Stage::Verifier);
    leave_row(&athena, &steward, Stage::Checks);
    let before = Records::load(&fx.git, &fx.head()).unwrap();
    assert_eq!(before.jobs[&cli].request.as_ref().unwrap().channel, "cli");
    assert_eq!(
        before.jobs[&steward].request.as_ref().unwrap().channel,
        "steward"
    );

    let lander = RecordingLander::default();
    let steps = real_steps(&athena, &lander);
    let report = drain::drain(&steps, work_everything(), &Quiet).unwrap();
    let text = display::drain(&report);
    assert_eq!(report.landed, 2, "{text}");

    let records = Records::load(&fx.git, &fx.head()).unwrap();
    for (job, stage) in [(&cli, "verifier"), (&steward, "checks")] {
        let retries = retries_of(&records, job);
        assert_eq!(retries.len(), 1, "one retry of {job}: {retries:?}\n{text}");
        let started = report
            .notes
            .iter()
            .any(|n| n.contains(job.as_str()) && n.contains(stage) && n.contains("retries it"));
        assert!(started, "no start note for {job}: {:?}", report.notes);
        let recovered = format!(
            "job {job} was at stage {stage}; retried as job {}",
            retries[0]
        );
        assert!(
            report.notes.iter().any(|n| n.contains(&recovered)),
            "no note {recovered:?} in {:?}",
            report.notes
        );
    }
    assert!(
        report.notes.iter().all(|n| !n.contains("not acted on")),
        "{:?}",
        report.notes
    );
    assert!(
        InFlight::at(athena.state.root()).read().rows.is_empty(),
        "every row was removed when its item ended"
    );
    // A second drain finds both interrupted jobs retried and nothing to do.
    assert!(steps.queue().unwrap().items.is_empty());
}

#[test]
fn a_dispatched_job_whose_lock_a_live_process_holds_is_not_listed_or_retried() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let fx = Fixture::new();
    let kill = Arc::new(AtomicBool::new(true));
    let athena = fx.athena(killing_producer(kill.clone()));
    let (cli, _) = athena.queue(FIRST).unwrap();
    let cli = cli.as_str().to_string();
    interrupt(&fx, &athena, &cli);
    kill.store(false, Ordering::SeqCst);
    leave_row(&athena, &cli, Stage::Checks);
    // Another process runs the job: it holds the job lock, but is between two agent calls, so the registry
    // has no entry for it.
    let id = athena_data::JobId::parse(&cli).unwrap();
    let held = athena
        .state
        .try_lock_job(&id)
        .unwrap()
        .expect("the lock is free");
    assert!(!athena.running(&cli), "no registry entry");

    let lander = RecordingLander::default();
    let steps = real_steps(&athena, &lander);
    assert!(steps.queue().unwrap().items.is_empty(), "not listed");
    let said = steps.in_flight();
    let line = said
        .iter()
        .find(|l| l.contains(&cli))
        .unwrap_or_else(|| panic!("{said:?}"));
    assert!(
        line.contains("left alone") && line.contains("still works on it"),
        "{line}"
    );
    let report = drain::drain(&steps, work_everything(), &Quiet).unwrap();
    assert!(report.jobs.is_empty(), "{}", display::drain(&report));
    assert!(
        report
            .notes
            .iter()
            .any(|n| n.contains(&cli) && n.contains("still works on it")),
        "{:?}",
        report.notes
    );
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    assert!(retries_of(&records, &cli).is_empty(), "not retried");
    assert_eq!(records.jobs[&cli].state(), JobState::Dispatched);

    // Once the holder is gone the job is interrupted: listed, and the note says the drain retries it.
    drop(held);
    let listed: Vec<(String, bool)> = steps
        .queue()
        .unwrap()
        .items
        .iter()
        .map(|i| (i.job.clone(), i.interrupted))
        .collect();
    assert_eq!(listed, [(cli.clone(), true)]);
    assert!(
        steps
            .in_flight()
            .iter()
            .any(|l| l.contains(&cli) && l.contains("retries it")),
        "{:?}",
        steps.in_flight()
    );
}

fn write_pid(athena: &Athena, pid: u32, started: &str) {
    drain::write_record(
        athena.state.root(),
        &drain::PidRecord {
            pid,
            started: started.into(),
            build: "test build".into(),
            at: "2026-01-01T00:00:00Z".into(),
        },
    )
    .unwrap();
}

#[test]
fn a_dead_drain_with_an_interrupted_job_says_so_and_names_athena_drain_to_resume() {
    use std::sync::atomic::AtomicBool;
    let fx = Fixture::new();
    let athena = fx.athena(killing_producer(Arc::new(AtomicBool::new(true))));
    let (cli, _) = athena.queue(FIRST).unwrap();
    let cli = cli.as_str().to_string();
    interrupt(&fx, &athena, &cli);
    write_pid(&athena, 4_000_000_000, "gone");
    let notice = drain::dead_drain_notice(&athena, &drain::RealProcs)
        .unwrap()
        .expect("a notice for a dead drain with an interrupted job");
    assert!(notice.contains("the drain is not running"), "{notice}");
    assert!(notice.contains(&cli), "{notice}");
    assert!(notice.contains("`athena drain`"), "{notice}");
}

#[test]
fn no_dead_drain_notice_with_a_live_drain_or_with_no_interrupted_job() {
    use std::sync::atomic::AtomicBool;
    let fx = Fixture::new();
    let athena = fx.athena(killing_producer(Arc::new(AtomicBool::new(true))));
    // No interrupted job, dead pid file: no notice.
    write_pid(&athena, 4_000_000_000, "gone");
    assert_eq!(
        drain::dead_drain_notice(&athena, &drain::RealProcs).unwrap(),
        None
    );
    // An interrupted job, but a live drain (this process): no notice.
    let (cli, _) = athena.queue(FIRST).unwrap();
    interrupt(&fx, &athena, cli.as_str());
    let me = std::process::id();
    let marker = drain::Procs::start_marker(&drain::RealProcs, me).expect("own marker");
    write_pid(&athena, me, &marker);
    assert_eq!(
        drain::dead_drain_notice(&athena, &drain::RealProcs).unwrap(),
        None
    );
}

#[test]
fn an_interrupted_job_whose_retry_gave_no_reading_is_read_again_not_retried_twice() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let fx = Fixture::new();
    let kill = Arc::new(AtomicBool::new(true));
    // Once armed, the next reader call returns no structured reading, as a reader that fails does.
    let fail_once = Arc::new(AtomicBool::new(false));
    let inner = killing_producer(kill.clone());
    let armed = fail_once.clone();
    let script: Script = Box::new(move |spec| {
        let mut turn = inner(spec);
        if spec.role == Role::Reader && armed.swap(false, Ordering::SeqCst) {
            turn.structured = None;
        }
        turn
    });
    let athena = fx.athena(script);
    let (cli, _) = athena.queue(FIRST).unwrap();
    let cli = cli.as_str().to_string();
    interrupt(&fx, &athena, &cli);
    kill.store(false, Ordering::SeqCst);
    fail_once.store(true, Ordering::SeqCst);

    let lander = RecordingLander::default();
    let steps = real_steps(&athena, &lander);
    let report = drain::drain(&steps, limits(100.0), &Quiet).unwrap();
    let text = display::drain(&report);

    // The retry job exists once; it was read again, run and landed.
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    let again = format!("try again on {cli}");
    let retries: Vec<&str> = records
        .request_jobs()
        .into_iter()
        .filter(|j| j.request.as_ref().is_some_and(|r| r.text == again))
        .map(|j| j.id().as_str())
        .collect();
    assert_eq!(retries.len(), 1, "{retries:?}\n{text}");
    // The interrupted item itself ends in that job, and no attempt was refused as a second retry.
    assert!(
        report
            .jobs
            .iter()
            .any(|l| l.item == cli && l.job == retries[0] && l.outcome == "passed"),
        "{text}"
    );
    assert!(!text.contains("already retried"), "{text}");
    assert_eq!(report.landed, 1, "{text}");
    assert_eq!(report.stop, Stop::TargetMet, "{text}");
}

#[test]
fn drain_start_reclaims_the_build_directory_of_an_interrupted_job_and_keeps_its_work_and_candidate()
{
    let fx = Fixture::new();
    let kill = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let athena = fx.athena(killing_producer(kill.clone()));
    let (cli, _) = athena.queue(FIRST).unwrap();
    let cli = cli.as_str().to_string();
    interrupt(&fx, &athena, &cli);
    let id = athena_data::JobId::parse(&cli).unwrap();

    // What the dead process left: a build directory, a producer work tree and a kept candidate (its resume
    // mark; a stand-in file here, since the drain must not read it).
    let dir = athena.state.job_dir(&id);
    std::fs::create_dir_all(dir.join("target/produce/debug")).unwrap();
    std::fs::write(dir.join("target/produce/debug/big"), vec![7u8; 100_000]).unwrap();
    std::fs::create_dir_all(dir.join("work")).unwrap();
    std::fs::write(dir.join("work/main.rs"), b"fn main() {}").unwrap();
    let mark = athena.state.resume_file(&id);
    std::fs::create_dir_all(mark.parent().unwrap()).unwrap();
    std::fs::write(&mark, b"candidate stand-in").unwrap();
    // A job that is still running keeps its build directory: a process of the registry works on it.
    let running = "20260101-000100-abcd";
    let running_dir = athena
        .state
        .job_dir(&athena_data::JobId::parse(running).unwrap());
    std::fs::create_dir_all(running_dir.join("target/produce")).unwrap();
    std::fs::write(running_dir.join("target/produce/big"), b"x").unwrap();
    athena
        .state
        .registry()
        .register(std::process::id() as i32, running, "producer")
        .unwrap();

    // The budget leaves no room for a run, so the drain ends after its start.
    let lander = RecordingLander::default();
    let steps = real_steps(&athena, &lander);
    let ui = Lines::default();
    drain::drain(&steps, limits(0.0), &ui).unwrap();

    assert!(!dir.join("target").exists(), "the build directory is gone");
    assert_eq!(
        std::fs::read(dir.join("work/main.rs")).unwrap(),
        b"fn main() {}",
        "the work tree is kept"
    );
    assert_eq!(
        std::fs::read(&mark).unwrap(),
        b"candidate stand-in",
        "the candidate's mark is kept"
    );
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    assert_eq!(records.jobs[&cli].state(), JobState::Dispatched);
    assert!(running_dir.join("target/produce/big").exists());
}

#[test]
fn a_job_a_work_decision_approved_is_listed_once() {
    let fx = Fixture::new();
    seeded_proposals(&fx);
    let athena = fx.athena(rated_scenario().script());
    let reading = athena.approve_work(LOW, &Quiet).unwrap();
    let job = reading.job.as_str().to_string();
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    assert_eq!(records.jobs[&job].state(), JobState::Proposed);
    let request = records.jobs[&job].request.as_ref().unwrap();
    assert!(
        athena_core::steward::DRAINED_CHANNELS.contains(&request.channel.as_str()),
        "its request is on {}",
        request.channel
    );
    assert_eq!(queued_ids(&fx), [job.as_str()]);
    let lander = RecordingLander::default();
    let steps = real_steps(&athena, &lander);
    let queue = steps.queue().unwrap();
    let held: Vec<(&str, bool)> = queue
        .items
        .iter()
        .map(|i| (i.job.as_str(), i.read))
        .collect();
    assert_eq!(held, [(job.as_str(), true)], "once, and read");
}

// ---------------------------------------------------------------------------------------------------------
// Proposals and approved jobs

fn in_limit_proposal() -> Waiting {
    Waiting {
        id: "20261015-130000-lowr".into(),
        title: "Fix the typo in the README".into(),
        rung: "implementation".into(),
    }
}

#[test]
fn an_in_limit_proposal_is_approved_then_its_job_is_run_and_landed_without_a_second_reading() {
    let stub = Stub {
        approvable: vec![in_limit_proposal()],
        outcomes: passing(),
        ratings: RefCell::new(vec![3]),
        ..Stub::default()
    };
    let report = drain::drain(&stub, limits(5.0), &Quiet).unwrap();
    assert_eq!(
        stub.log(),
        [
            "approve 20261015-130000-lowr",
            "run job-of-20261015-130000-lowr",
            "land job-of-20261015-130000-lowr",
            "rate"
        ],
        "approved, run and landed; the approval was the reading"
    );
    assert_eq!(report.landed, 1);
    assert!(report.waiting.is_empty(), "{:?}", report.waiting);
    assert_eq!(report.jobs[0].landing, "landed");
    // 0.1 approval + 0.5 run + 0.2 rating
    assert!(
        (report.spent_usd - 0.8).abs() < 1e-9,
        "{}",
        report.spent_usd
    );
}

#[test]
fn an_approved_job_still_in_state_proposed_is_run_once_and_not_read_again() {
    let stub = Stub {
        read_items: vec!["approved-job"],
        outcomes: passing(),
        ratings: RefCell::new(vec![3]),
        ..Stub::default()
    };
    let report = drain::drain(&stub, limits(5.0), &Quiet).unwrap();
    assert_eq!(
        stub.log(),
        ["run approved-job", "land approved-job", "rate"],
        "no reading, one run"
    );
    assert_eq!(report.landed, 1);
    assert!(report.queued.is_empty());

    // If that run fails, the second attempt reads it again as a retry does.
    let stub = Stub {
        read_items: vec!["approved-job"],
        ..Stub::default()
    };
    let report = drain::drain(&stub, limits(5.0), &Quiet).unwrap();
    assert_eq!(
        stub.log(),
        [
            "run approved-job",
            "reread approved-job",
            "run approved-job-retry"
        ]
    );
    // The item is passed over after its second failure; nothing else is queued.
    assert_eq!(report.stop, Stop::QueueEmpty);
    assert_eq!(report.landed, 0);
}

#[test]
fn an_approval_that_does_not_fit_the_budget_is_not_made_and_the_proposal_stays_open() {
    let stub = Stub {
        approvable: vec![in_limit_proposal()],
        ..Stub::default()
    };
    // A spent budget (0) leaves no room.
    let report = drain::drain(&stub, limits(0.0), &Quiet).unwrap();
    assert!(stub.log().is_empty(), "{:?}", stub.log());
    assert_eq!(report.waiting, vec![in_limit_proposal()]);
    assert!(report.notes.iter().any(|n| n.contains("not approved")));
    // The reading and the run need 1.2 together, which 1.1 is short of; but with nothing spent and nothing in
    // flight the approval is made.
    let stub = Stub {
        approvable: vec![in_limit_proposal()],
        ..Stub::default()
    };
    let report = drain::drain(&stub, limits(1.1), &Quiet).unwrap();
    assert!(
        stub.log().iter().any(|l| l.starts_with("approve ")),
        "{:?}",
        stub.log()
    );
    assert!(report.waiting.is_empty(), "{:?}", report.waiting);
}

const LOW: &str = "20261015-130001-a1b2";
const HIGH: &str = "20261015-130002-c3d4";
const GHOST: &str = "20261015-130003-e5f6";

fn proposal(id: &str, role: &str, rung: Ladder) -> AnyRecord {
    AnyRecord::WorkItem(Box::new(WorkItem {
        id: RecordId::parse(id).unwrap(),
        at: "2026-10-15T01:00:00Z".parse().unwrap(),
        role: role.into(),
        kind: WorkItemKind::Proposal,
        key: format!("proposal:{id}"),
        title: format!("Proposal {id}"),
        rung,
        source: Reference::path("src/lib.rs"),
        evidence: vec![Reference::path("README.md")],
        brief: None,
    }))
}

/// `proposal` with an owner's brief: it needs the owner (an environment change or a token), so it waits for
/// a person whatever its rung.
fn briefed_proposal(id: &str, role: &str, rung: Ladder) -> AnyRecord {
    let AnyRecord::WorkItem(mut item) = proposal(id, role, rung) else {
        unreachable!("a proposal is a work item")
    };
    item.brief = Some(athena_data::records::OwnerBrief {
        question: "Can you set GH_TOKEN where Athena runs?".into(),
        if_yes: "You set GH_TOKEN, then approve the work.".into(),
        if_no: "The steward stays blind to GitHub.".into(),
        cost: "A few minutes of your time.".into(),
        recommendation: "Yes: without it GitHub cannot be read.".into(),
    });
    AnyRecord::WorkItem(item)
}

/// A repository with the steward's role recorded and three open proposals: one on the implementation rung
/// from the steward with no brief (the drain approves it), one on a design rung from the steward and one on
/// the implementation rung from a role that has no recorded definition, both with a brief (they wait for the
/// owner).
fn seeded_proposals(fx: &Fixture) {
    let role = AnyRecord::Role(Box::new(athena_data::roles::steward(
        "2026-10-15T00:00:00Z".parse().unwrap(),
    )));
    for record in [
        role,
        proposal(LOW, "steward", Ladder::Implementation),
        briefed_proposal(HIGH, "steward", Ladder::DesignDecisions),
        briefed_proposal(GHOST, "ghost", Ladder::Implementation),
    ] {
        write(fx.root(), &[(&record.canonical_path(), &record.to_json())]);
    }
    fx.git.run(["add", "-A"]).unwrap();
    fx.git
        .run(["commit", "-q", "-m", "Seed proposals"])
        .unwrap();
}

/// A verdict that rejects the work for the second criterion, not the first.
fn rejecting_second_criterion() -> serde_json::Value {
    let mut verdict = rejecting_verdict();
    verdict["criteria"][0]["met"] = json!(true);
    verdict["criteria"][1]["met"] = json!(false);
    verdict
}

/// A drain over the real steps in which the one queued request is rejected twice, with the given verdicts, so
/// its two attempts are on one line for the scope guard. The report is returned: the item is passed over
/// whether or not the second rejection paused the line, and the run ends with an empty queue.
fn rejected_twice(
    first_verdict: serde_json::Value,
    second_verdict: serde_json::Value,
) -> (Fixture, Athena, String, drain::Report) {
    let fx = Fixture::new();
    let mut first = Scenario::default();
    first.verdict = first_verdict;
    let mut second = Scenario::default();
    second.verdict = second_verdict;
    let athena = fx.athena(phased(first, second));
    let job = queue_steward_request(&athena, "Add a greeting to the README.");
    let lander = RecordingLander::default();
    let steps = real_steps_with(&athena, &lander, &Quiet);
    // Two jobs only: the ladder queues the retry a line with two failed attempts is owed (a third attempt,
    // which these tests are not about) and the job limit ends the run before it starts.
    let limits = Limits {
        max_jobs: 2,
        ..work_everything()
    };
    let report = drain::drain(&steps, limits, &Quiet).unwrap();
    assert_eq!(report.landed, 0);
    (fx, athena, job, report)
}

#[test]
fn drain_real_steps_pass_over_the_item_of_a_line_that_is_still_paused_without_reading_it() {
    use athena_core::scope_guard::{LineMark, pause_path};
    // Two rejections of one criterion: the scope guard pauses the line.
    let (fx, athena, job, first) = rejected_twice(rejecting_verdict(), rejecting_verdict());
    // The second rejection paused the line, so the item is passed over and the batch does not stop on it.
    assert_eq!(first.stop, Stop::QueueEmpty);
    let file = pause_path(&athena.state, &job);
    assert!(file.exists(), "the line is paused");
    let mark: LineMark = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    let lander = RecordingLander::default();
    let steps = real_steps_with(&athena, &lander, &Quiet);
    assert_eq!(
        steps.paused(&[job.clone(), "20260101-000000-zzzz".into()]),
        [(job.clone(), athena.pause_refusal(&mark))],
        "the item of the paused line is reported, an unknown job is not"
    );

    // A request to try again joins the paused line. A drain passes it over: nothing is read or run for it,
    // so no record is written.
    let again = queue_steward_request(&athena, &format!("try again on {job}"));
    let head = fx.head();
    let ui = Lines::default();
    let report = drain::drain(&steps, work_everything(), &ui).unwrap();
    assert_eq!(report.stop, Stop::QueueEmpty);
    // Nothing was read or run for the item. The drain start ran its duties, and the only record it wrote is the
    // report of that pass.
    let sweeps = assert_only_a_duty_pass_since(&fx, &head);
    assert_eq!(sweeps[0].checks.len(), 2);
    let lines = ui.0.lock().unwrap().clone();
    let passed: Vec<&String> = lines
        .iter()
        .filter(|l| {
            l.starts_with(&format!(
                "plan       {again} passed over: line {job} is paused"
            ))
        })
        .collect();
    assert_eq!(passed.len(), 1, "{lines:?}");
    assert!(passed[0].contains("To lift it:"), "{}", passed[0]);
}

#[test]
fn drain_real_steps_pass_over_the_item_of_a_line_that_is_flagged_after_two_failures() {
    use athena_core::scope_guard::{LineMark, flag_path, pause_path};
    // Two rejections of different criteria: the scope guard flags the line and writes no pause.
    let fx = Fixture::new();
    let mut first = Scenario::default();
    first.verdict = rejecting_verdict();
    let mut second = Scenario::default();
    second.verdict = rejecting_second_criterion();
    let athena = fx.athena(phased(first, second));
    let job = queue_steward_request(&athena, "Add a greeting to the README.");
    let lander = RecordingLander::default();
    let ui = Lines::default();
    let steps = real_steps_with(&athena, &lander, &ui);
    // Two jobs only: the third attempt the ladder queues is not what this test is about.
    let limits = Limits {
        max_jobs: 2,
        ..work_everything()
    };
    let report = drain::drain(&steps, limits, &ui).unwrap();

    assert!(!pause_path(&athena.state, &job).exists(), "not paused");
    let mark: LineMark =
        serde_json::from_slice(&std::fs::read(flag_path(&athena.state, &job)).unwrap()).unwrap();
    assert_eq!(mark.level, "flag");
    // Both attempts were made; the item is then passed over and is not the failed item of the run.
    assert_eq!(report.jobs.iter().filter(|j| j.item == job).count(), 2);
    assert!(!display::drain(&report).contains("failed twice"));
    let note = athena.flag_note(&mark);
    assert_eq!(
        steps.flagged(&[job.clone(), "20260101-000000-zzzz".into()]),
        [(job.clone(), note.clone())],
        "the item of the flagged line is reported, an unknown job is not"
    );
    assert!(
        note.starts_with(&format!("line {job} is flagged (T1)")),
        "{note}"
    );
    let lines = ui.0.lock().unwrap().clone();
    let passed: Vec<&String> = lines
        .iter()
        .filter(|l| {
            l.starts_with(&format!(
                "plan       {job} passed over: line {job} is flagged"
            ))
        })
        .collect();
    assert_eq!(passed.len(), 1, "{lines:?}");
    assert!(passed[0].contains(&mark.reason), "{}", passed[0]);
    // The flag is not a pause: the plan does not hold the item before a read.
    assert_eq!(steps.paused(std::slice::from_ref(&job)), []);
}

#[test]
fn drain_real_steps_do_not_hold_an_item_for_a_stored_pause_that_no_longer_holds() {
    use athena_core::scope_guard::{LineMark, flag_path, pause_path};
    // Two rejections of different criteria: the line is flagged, and the scope guard writes no pause.
    let (_fx, athena, job, first) =
        rejected_twice(rejecting_verdict(), rejecting_second_criterion());
    // The flagged line is passed over after its second failure, so the batch does not stop on the item; the
    // job limit leaves no room to read the retry the line is owed, which is queued.
    assert_eq!(first.stop, Stop::QueueEmpty);
    assert!(!pause_path(&athena.state, &job).exists());
    let flag: LineMark =
        serde_json::from_slice(&std::fs::read(flag_path(&athena.state, &job)).unwrap()).unwrap();
    // A pause an earlier rule wrote for the line: the file is there, but the records no longer reach a pause.
    let stale = LineMark {
        level: "pause".into(),
        ..flag
    };
    let file = pause_path(&athena.state, &job);
    std::fs::write(&file, serde_json::to_vec_pretty(&stale).unwrap()).unwrap();
    assert!(file.exists());
    let lander = RecordingLander::default();
    let steps = real_steps_with(&athena, &lander, &Quiet);
    assert_eq!(
        steps.paused(std::slice::from_ref(&job)),
        [],
        "the file exists, but `line_pause` does not report it"
    );
    let report = drain::plan(&steps, 5.0, &Quiet).unwrap();
    assert!(
        report
            .plan
            .refused
            .iter()
            .all(|r| !r.reason.contains("paused")),
        "{:?}",
        report.plan.refused
    );
}

/// A scenario whose job adds a study (a pin, claims and an intro), so its landing changes what the explainer
/// is built from, and whose audience rates the page 4. Its source checker finds nothing wrong.
fn rated_scenario() -> Scenario {
    rated_scenario_in("demo")
}

/// [`rated_scenario`] for the study `studies/<study>/`, so two jobs of one test can each land their own study.
fn rated_scenario_in(study: &str) -> Scenario {
    let mut scenario = Scenario::default();
    scenario.audience = json!({
        "rating": 4,
        "findings": [{ "text": "Clear.", "source": "heading: Start here" }]
    });
    let paths =
        ["pin.json", "claims.json", "intro.json"].map(|file| format!("studies/{study}/{file}"));
    scenario.reading = reading(
        &[
            (paths[0].as_str(), "create"),
            (paths[1].as_str(), "create"),
            (paths[2].as_str(), "create"),
        ],
        &[
            ("content", "the demo study has a pin, claims and an intro"),
            ("behavior", "the tests still pass"),
        ],
    );
    scenario.edits = Texts::correct()
        .files()
        .into_iter()
        .filter(|(path, _)| ["pin.json", "claims.json", "intro.json"].contains(path))
        .map(|(path, body)| (format!("studies/{study}/{path}"), Some(body)))
        .collect();
    scenario.report["files"] = json!(paths);
    scenario
}

fn ids(list: &[Waiting]) -> Vec<&str> {
    list.iter().map(|w| w.id.as_str()).collect()
}

#[test]
fn the_real_steps_approve_only_the_in_limit_proposal_and_leave_the_others_waiting() {
    let fx = Fixture::new();
    seeded_proposals(&fx);
    let athena = fx.athena(rated_scenario().script());
    let lander = RecordingLander::default();
    let steps = RealSteps {
        athena: &athena,
        ui: &Quiet,
        page: &StubPage,
        lander: &lander,
    };
    let queue = steps.queue().unwrap();
    assert_eq!(ids(&queue.approvable), [LOW]);
    assert_eq!(ids(&queue.waiting), [HIGH, GHOST]);
    // The steps refuse to approve what is not in limit, whoever asks.
    for id in [HIGH, GHOST] {
        let refused = steps.approve(id);
        assert!(
            refused.job.is_none() && refused.error.is_some(),
            "{refused:?}"
        );
    }
    let before = Records::load(&fx.git, &fx.head()).unwrap();
    assert!(before.work_decisions.is_empty());

    let report = drain::drain(&steps, limits(100.0), &Quiet).unwrap();
    assert_eq!(report.stop, Stop::TargetMet, "{}", display::drain(&report));
    assert_eq!(report.landed, 1);
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    let [decision] = records.work_decisions.as_slice() else {
        panic!("one decision: {:?}", records.work_decisions)
    };
    assert_eq!(decision.work_item.as_str(), LOW);
    let WorkDecisionState::Approved { job } = &decision.decision else {
        panic!("approved, not rejected")
    };
    // The approved job was run and landed; the land step was asked once.
    assert_eq!(*lander.0.lock().unwrap(), [(job.as_str().to_string(), 0)]);
    assert_eq!(report.jobs[0].job, job.as_str());
    assert_eq!(report.jobs[0].outcome, "passed");
    assert_eq!(
        records.jobs[job.as_str()].state(),
        JobState::Closed(OutcomeState::Landed)
    );
    assert_eq!(records.jobs[job.as_str()].readings.len(), 1);
    // The two others are untouched and still waiting, with the text that says a person decides.
    assert_eq!(ids(&report.waiting), [HIGH, GHOST]);
    let text = display::drain(&report);
    assert!(text.contains("needs a person"), "{text}");
    assert!(!text.contains(LOW), "{text}");
}

const APPROVED_JOB: &str = "job-of-20261015-130000-lowr";

/// A stub with one in-limit proposal (whose approved job is old and normal) and one urgent queued request.
fn proposal_and_urgent_request() -> Stub {
    let mut urgent = planned("urgent", Ladder::Implementation, &["src/urgent.rs"], &[]);
    urgent.priority = Priority::Urgent;
    Stub {
        items: vec!["urgent"],
        approvable: vec![in_limit_proposal()],
        outcomes: passing(),
        ratings: RefCell::new(vec![1, 1]),
        plan: vec![urgent],
        // What the records say of the job once it is approved: a normal item on the lowest rung.
        after_read: vec![planned(
            APPROVED_JOB,
            Ladder::Implementation,
            &["README.md"],
            &[],
        )],
        ..Stub::default()
    }
}

#[test]
fn an_urgent_queued_request_is_worked_before_an_approved_in_limit_proposal() {
    // One job slot: the old proposal must not take it from the urgent request at the head of the plan.
    let stub = proposal_and_urgent_request();
    let one_slot = Limits {
        max_jobs: 1,
        ..limits(9.0)
    };
    let report = drain::drain(&stub, one_slot, &Quiet).unwrap();
    let worked: Vec<String> = stub
        .log()
        .into_iter()
        .filter(|l| l.starts_with("run "))
        .collect();
    assert_eq!(worked, ["run urgent"], "{:?}", stub.log());
    assert_eq!(report.stop, Stop::JobLimit);
    assert_eq!(report.jobs.len(), 1);
    assert_eq!(report.jobs[0].item, "urgent");
    // The proposal's job is approved and kept in the plan, left queued for a later drain.
    let queued: Vec<&str> = report.queued.iter().map(|i| i.job.as_str()).collect();
    assert_eq!(queued, [APPROVED_JOB]);
    assert_eq!(report.plan_groups.concat(), ["urgent", APPROVED_JOB]);

    // With room for both, both are worked and the urgent request is first.
    let stub = proposal_and_urgent_request();
    let report = drain::drain(&stub, limits(9.0), &Quiet).unwrap();
    let worked: Vec<String> = stub
        .log()
        .into_iter()
        .filter(|l| l.starts_with("run "))
        .collect();
    assert_eq!(worked, ["run urgent", &format!("run {APPROVED_JOB}")]);
    assert_eq!(report.landed, 2);
}

#[test]
fn an_approved_proposal_whose_job_is_urgent_is_worked_before_normal_requests_and_the_job_limit_holds()
 {
    // A proposal whose job is ranked urgent (a priority record, say) goes first; the job limit still applies.
    let mut stub = proposal_and_urgent_request();
    stub.after_read[0].priority = Priority::Urgent;
    stub.plan[0].priority = Priority::Normal;
    let one_slot = Limits {
        max_jobs: 1,
        ..limits(9.0)
    };
    let report = drain::drain(&stub, one_slot, &Quiet).unwrap();
    assert_eq!(report.jobs.len(), 1);
    assert_eq!(report.jobs[0].item, APPROVED_JOB);
    assert_eq!(report.stop, Stop::JobLimit);
}

#[test]
fn a_proposal_that_fits_neither_the_job_limit_nor_the_budget_is_not_approved_even_with_a_plan() {
    let stub = proposal_and_urgent_request();
    let none = Limits {
        max_jobs: 0,
        ..limits(9.0)
    };
    let report = drain::drain(&stub, none, &Quiet).unwrap();
    assert!(
        !stub.log().iter().any(|l| l.starts_with("approve ")),
        "{:?}",
        stub.log()
    );
    assert_eq!(report.waiting, vec![in_limit_proposal()]);
}

// ---------------------------------------------------------------------------------------------------------
// The drain works the order `athena plan` prints, and says what it passes over

/// The real queue and plan (so priority records and dependencies count), with every read, run and landing
/// faked: a job is logged in `started` and lands at once, and the records do not change. `on_run` is called
/// once, when the first job runs, so a test can change the records while an item runs.
struct Replay<'a> {
    real: RealSteps<'a>,
    started: RefCell<Vec<String>>,
    on_run: RefCell<Option<Box<dyn FnOnce() + 'a>>>,
}

impl<'a> Replay<'a> {
    fn new(real: RealSteps<'a>, on_run: Option<Box<dyn FnOnce() + 'a>>) -> Replay<'a> {
        Replay {
            real,
            started: RefCell::new(Vec::new()),
            on_run: RefCell::new(on_run),
        }
    }
}

impl Steps for Replay<'_> {
    fn caps(&self) -> anyhow::Result<Caps> {
        self.real.caps()
    }
    fn queue(&self) -> anyhow::Result<QueueView> {
        self.real.queue()
    }
    fn previous_rating(&self) -> Option<u8> {
        None
    }
    fn read(&self, what: ReadOf<'_>) -> Read {
        let (ReadOf::Queued(job) | ReadOf::Retry(job)) = what;
        Read {
            job: Some(job.to_string()),
            cost: 0.0,
            runnable: true,
            error: None,
            held: false,
        }
    }
    fn approve(&self, _: &str) -> Approval {
        unreachable!("these queues have no proposal to approve")
    }
    fn run(&self, job: &str) -> Run {
        self.started.borrow_mut().push(job.to_string());
        let hook = self.on_run.borrow_mut().take();
        if let Some(hook) = hook {
            hook();
        }
        Run {
            outcome: Some(OutcomeState::Landed),
            cost: 0.0,
            ..Run::default()
        }
    }
    fn land(&self, _: &str) -> Landing {
        Landing::Landed {
            changed: Vec::new(),
        }
    }
    fn rate(&self) -> Rate {
        Rate {
            rating: Some(1),
            cost: 0.0,
            error: None,
        }
    }
    fn check_page(&self) -> Check {
        Check::pass("replay")
    }
    fn check_cap(&self) -> f64 {
        0.0
    }
    fn plan_entry(&self, job: &str) -> Option<PlanEntry> {
        self.real.plan_entry(job)
    }
    fn job_history(&self) -> Vec<JobEnd> {
        self.real.job_history()
    }
}

/// A request that is complete as written (path, acceptance bullet), so planning reads nothing.
fn complete_request(path: &str, extra: &str) -> String {
    format!("Edit {path} and README.md\n- {path} is edited{extra}")
}

fn priority_record(job: &athena_data::JobId, level: &str) -> AnyRecord {
    AnyRecord::Priority(athena_data::records::PriorityRecord {
        job: job.clone(),
        n: 1,
        at: "2026-10-30T00:00:00Z".parse().unwrap(),
        priority: level.into(),
    })
}

/// Queues two urgent requests and a normal one, lowers the second urgent one with a priority record, and
/// returns the ids (urgent 1, urgent 2, normal) and the order the drain started them in. With `mid_run` the
/// record is committed while the first item runs; otherwise before the drain starts.
fn lowered_urgent_order(mid_run: bool) -> ([String; 3], Vec<String>) {
    let fx = Fixture::new();
    let athena = fx.athena(Scenario::default().script());
    let urgent = "\nPriority: urgent";
    let (u1, _) = athena
        .queue(&complete_request("crates/u1/lib.rs", urgent))
        .unwrap();
    let (u2, _) = athena
        .queue(&complete_request("crates/u2/lib.rs", urgent))
        .unwrap();
    let (n, _) = athena
        .queue(&complete_request("crates/n/lib.rs", ""))
        .unwrap();
    let lower = priority_record(&u2, "low");
    let lander = RecordingLander::default();
    let hook: Option<Box<dyn FnOnce() + '_>> = if mid_run {
        Some(Box::new(|| {
            commit_records_to(
                &fx,
                std::slice::from_ref(&lower),
                "Lower the second request",
            )
        }))
    } else {
        commit_records_to(
            &fx,
            std::slice::from_ref(&lower),
            "Lower the second request",
        );
        None
    };
    let steps = Replay::new(real_steps(&athena, &lander), hook);
    let report = drain::drain(&steps, limits(100.0), &Quiet).unwrap();
    assert_eq!(report.stop, Stop::QueueEmpty);
    let started = steps.started.borrow().clone();
    (
        [
            u1.as_str().to_string(),
            u2.as_str().to_string(),
            n.as_str().to_string(),
        ],
        started,
    )
}

#[test]
fn a_priority_record_that_lowers_an_urgent_request_puts_it_after_a_higher_priority_item() {
    let ([u1, u2, n], started) = lowered_urgent_order(false);
    assert_eq!(started, [u1, n, u2]);
}

#[test]
fn a_priority_record_that_lowers_an_urgent_request_while_an_earlier_item_runs_still_puts_it_after()
{
    let ([u1, u2, n], started) = lowered_urgent_order(true);
    assert_eq!(started, [u1, n, u2]);
}

#[test]
fn drain_order_equals_plan_order() {
    let fx = Fixture::new();
    let athena = fx.athena(Scenario::default().script());
    // Older: a request with no acceptance (refused), and an ordinary one.
    let (refused, _) = athena.queue("Edit crates/r/lib.rs and README.md").unwrap();
    athena
        .queue(&complete_request("crates/p/lib.rs", ""))
        .unwrap();
    // The newest request only cites the refused job's id, outside a 'Depends on' line: it is in group 1.
    let (cites, _) = athena
        .queue(&complete_request(
            "crates/e/lib.rs",
            &format!("\nThis follows up {}.", refused.as_str()),
        ))
        .unwrap();
    athena
        .queue(&complete_request(
            "crates/d/lib.rs",
            &format!("\nDepends on {}\nPriority: high", cites.as_str()),
        ))
        .unwrap();
    let lander = RecordingLander::default();
    let steps = Replay::new(real_steps(&athena, &lander), None);
    let planned = drain::plan(&steps, 5.0, &Quiet).unwrap();
    assert_eq!(
        planned.plan.groups[0][0],
        cites.as_str(),
        "{:?}",
        planned.plan
    );
    assert_eq!(planned.plan.order.len(), 3, "{:?}", planned.plan);

    let ui = Lines::default();
    drain::drain(&steps, limits(100.0), &ui).unwrap();
    assert_eq!(*steps.started.borrow(), planned.plan.order);
    let lines = ui.0.lock().unwrap().clone();
    let about: Vec<&String> = lines
        .iter()
        .filter(|l| l.contains(refused.as_str()) && l.contains("passed over"))
        .collect();
    assert_eq!(about.len(), 1, "{lines:?}");
    assert!(about[0].starts_with("plan       "), "{about:?}");
    assert!(about[0].contains("the plan lacks acceptance"), "{about:?}");
}

#[test]
fn drain_order_follows_the_plan_as_the_queue_changes() {
    let fx = Fixture::new();
    let athena = fx.athena(Scenario::default().script());
    let (a, _) = athena
        .queue(&complete_request("crates/a/lib.rs", ""))
        .unwrap();
    athena
        .queue(&complete_request("crates/b/lib.rs", ""))
        .unwrap();
    let lander = RecordingLander::default();
    let printed: RefCell<Vec<String>> = RefCell::new(Vec::new());
    // While the first item runs, an urgent request is queued and `athena plan` is asked what comes next.
    let hook: Box<dyn FnOnce() + '_> = Box::new(|| {
        athena
            .queue(&complete_request("crates/z/lib.rs", "\nPriority: urgent"))
            .unwrap();
        let plan = drain::plan(&real_steps(&athena, &lander), 5.0, &Quiet).unwrap();
        *printed.borrow_mut() = plan.plan.order;
    });
    let steps = Replay::new(real_steps(&athena, &lander), Some(hook));
    drain::drain(&steps, limits(100.0), &Quiet).unwrap();
    let printed = printed.borrow().clone();
    assert_eq!(printed.len(), 3, "{printed:?}");
    let started = steps.started.borrow().clone();
    assert_eq!(started[0], a.as_str());
    let rest: Vec<String> = printed.into_iter().filter(|id| id != a.as_str()).collect();
    assert_eq!(
        started[1..],
        rest,
        "the drain follows the plan printed meanwhile"
    );
}

fn lines_about(ui: &Lines, id: &str) -> Vec<String> {
    ui.0.lock()
        .unwrap()
        .iter()
        .filter(|l| l.starts_with(&format!("plan       {id} passed over: ")))
        .cloned()
        .collect()
}

/// Drains `stub` and checks that `id` has exactly one "passed over" line, starting `plan       `, holding
/// every one of `reasons`.
fn assert_passed_over(stub: &Stub, limits: Limits, id: &str, reasons: &[&str]) {
    let ui = Lines::default();
    drain::drain(stub, limits, &ui).unwrap();
    let about = lines_about(&ui, id);
    assert_eq!(about.len(), 1, "{about:?} in {:?}", ui.0.lock().unwrap());
    assert!(about[0].starts_with("plan       "), "{about:?}");
    for reason in reasons {
        assert!(about[0].contains(reason), "{reason} not in {about:?}");
    }
}

fn three(ids: [&'static str; 3], touches: [&str; 3]) -> Stub {
    Stub {
        items: ids.to_vec(),
        outcomes: passing(),
        ratings: RefCell::new(vec![1; 3]),
        plan: (0..3)
            .map(|i| planned(ids[i], Ladder::Implementation, &[touches[i]], &[]))
            .collect(),
        ..Stub::default()
    }
}

#[test]
fn passed_over_item_is_logged_once_with_its_reason() {
    let apart = ["src/a.rs", "src/b.rs", "src/c.rs"];
    // Refused: no acceptance.
    let mut stub = three(["a", "b", "c"], apart);
    stub.plan[1].acceptance.clear();
    assert_passed_over(&stub, limits(9.0), "b", &["the plan lacks acceptance"]);
    // Held: it depends on a job that was rejected and has no landed retry.
    let mut stub = three(["a", "b", "c"], apart);
    stub.plan[1].depends_on = vec!["dead".into()];
    stub.history = vec![JobEnd {
        id: "dead".into(),
        ending: Ending::Failed("rejected".into()),
        retry_of: None,
    }];
    assert_passed_over(&stub, limits(9.0), "b", &["depends on dead", "held"]);
    // Cyclic: two items wait on each other.
    let mut stub = three(["a", "b", "c"], apart);
    stub.plan[0].depends_on = vec!["b".into()];
    stub.plan[1].depends_on = vec!["a".into()];
    assert_passed_over(&stub, limits(9.0), "a", &["loop"]);
    // Not ready: the reading changed scope and needs accepting.
    let mut stub = three(["a", "b", "c"], apart);
    stub.needs_accepting = vec!["b"];
    assert_passed_over(&stub, limits(9.0), "b", &["not ready", "changed scope"]);
    // Job limit: the item that finds no place is named, and so is the one never reached.
    let big = Limits {
        max_jobs: 1,
        ..limits(9.0)
    };
    assert_passed_over(&three(["a", "b", "c"], apart), big, "b", &["job limit"]);
    assert_passed_over(
        &three(["a", "b", "c"], apart),
        big,
        "c",
        &["run ended first", "job limit"],
    );
    // Budget: the first item (read, run and rating, 0.8) spends it all.
    assert_passed_over(
        &three(["a", "b", "c"], apart),
        limits(0.8),
        "b",
        &["budget"],
    );
    assert_passed_over(
        &three(["a", "b", "c"], apart),
        limits(0.8),
        "c",
        &["run ended first", "budget spent"],
    );
    // A stop is asked for while the first runs.
    let mut stub = three(["a", "b", "c"], apart);
    stub.stop_when_running = Some("a");
    assert_passed_over(
        &stub,
        limits(9.0),
        "c",
        &["run ended first", "stop requested"],
    );
    // A clash: the item never reached shares a path with the last item worked.
    let mut stub = three(["a", "b", "c"], ["src/x.rs", "src/x.rs", "src/x.rs"]);
    stub.stop_when_running = Some("a");
    assert_passed_over(&stub, limits(9.0), "c", &["shares src/x.rs with b"]);
    // An item that was worked is not passed over.
    let ui = Lines::default();
    let stub = three(["a", "b", "c"], apart);
    drain::drain(&stub, limits(9.0), &ui).unwrap();
    assert!(
        ui.0.lock()
            .unwrap()
            .iter()
            .all(|l| !l.contains("passed over")),
        "{:?}",
        ui.0.lock().unwrap()
    );
}

#[test]
fn a_replan_does_not_read_an_underspecified_item_twice() {
    let mut vague = planned("a", Ladder::Implementation, &["src/a.rs"], &[]);
    vague.acceptance.clear();
    let stub = Stub {
        items: vec!["b", "c", "a"],
        outcomes: passing(),
        ratings: RefCell::new(vec![1; 3]),
        plan: vec![
            planned("b", Ladder::Implementation, &["src/b.rs"], &[]),
            planned("c", Ladder::Implementation, &["src/c.rs"], &[]),
            vague,
        ],
        after_read: vec![planned("a", Ladder::Implementation, &["src/a.rs"], &[])],
        ..Stub::default()
    };
    let ui = Lines::default();
    let report = drain::drain(&stub, limits(9.0), &ui).unwrap();
    assert_eq!(report.landed, 3);
    let reads = stub.log().iter().filter(|l| *l == "read a").count();
    assert_eq!(reads, 1, "{:?}", stub.log());
    let said =
        ui.0.lock()
            .unwrap()
            .iter()
            .filter(|l| l.contains("a is underspecified"))
            .count();
    assert_eq!(said, 1);
}

/// Commits `records` to the fixture's repository.
fn commit_records_to(fx: &Fixture, records: &[AnyRecord], message: &str) {
    for record in records {
        write(fx.root(), &[(&record.canonical_path(), &record.to_json())]);
    }
    fx.git.run(["add", "-A"]).unwrap();
    fx.git.run(["commit", "-q", "-m", message]).unwrap();
}

#[test]
fn the_plan_lists_an_approved_proposal_in_its_ordered_place_with_priority_from_the_record_or_its_role()
 {
    let fx = Fixture::new();
    seeded_proposals(&fx);
    let athena = fx.athena(rated_scenario().script());
    // A person approved the proposal earlier: it is the oldest item. An urgent request is queued after it.
    let approved = athena.approve_work(LOW, &Quiet).unwrap().job;
    let approved_id = approved.as_str().to_string();
    let (urgent, _) = athena.queue(&format!("{FIRST}\nPriority: urgent")).unwrap();
    let (normal, _) = athena.queue(SECOND).unwrap();
    let lander = RecordingLander::default();
    let steps = real_steps(&athena, &lander);

    let entry_of = |steps: &RealSteps| -> PlanEntry {
        let queue = steps.queue().unwrap();
        queue
            .plan
            .iter()
            .find(|e| e.id == approved_id)
            .cloned()
            .expect("the approved job has a plan entry")
    };
    // Nothing says otherwise: normal, on the proposal's rung.
    let entry = entry_of(&steps);
    assert_eq!(entry.priority, Priority::Normal);
    assert_eq!(entry.rung, Some(Ladder::Implementation));

    // The plan puts the urgent request first although the proposal's job is older; the normal request, equal
    // in priority and rung, stays behind it by age.
    let report = drain::plan(&steps, 5.0, &Quiet).unwrap();
    let order = &report.plan.order;
    let at = |id: &str| order.iter().position(|o| o == id).unwrap();
    assert_eq!(order.len(), 3, "{order:?} {:?}", report.plan.refused);
    assert_eq!(at(urgent.as_str()), 0, "{order:?}");
    assert!(at(&approved_id) < at(normal.as_str()), "age: {order:?}");

    // The standing instruction of the role that raised it can state a default priority.
    let mut steward = athena_data::roles::steward("2026-10-16T00:00:00Z".parse().unwrap());
    steward.version = 3;
    steward.prompt = format!("{}\nPriority: high", steward.prompt);
    commit_records_to(&fx, &[AnyRecord::Role(Box::new(steward))], "Role priority");
    assert_eq!(entry_of(&steps).priority, Priority::High);

    // A priority record is the user's word and wins over the role.
    commit_records_to(
        &fx,
        &[AnyRecord::Priority(athena_data::records::PriorityRecord {
            job: approved.clone(),
            n: 1,
            at: "2026-10-17T00:00:00Z".parse().unwrap(),
            priority: "low".into(),
        })],
        "Priority record",
    );
    assert_eq!(entry_of(&steps).priority, Priority::Low);
    let report = drain::plan(&steps, 5.0, &Quiet).unwrap();
    assert_eq!(
        report.plan.order.last().map(String::as_str),
        Some(approved_id.as_str()),
        "low priority is last: {:?}",
        report.plan.order
    );
}

#[test]
fn an_approved_job_is_picked_up_once_and_a_closed_one_is_not_picked_up_again() {
    let fx = Fixture::new();
    seeded_proposals(&fx);
    let scenario = rated_scenario();
    let invocations = scenario.invocations.clone();
    let athena = fx.athena(scenario.script());
    // A person approved the proposal earlier; its job was read and waits in state proposed.
    let reading = athena.approve_work(LOW, &Quiet).unwrap();
    let job = reading.job.as_str().to_string();
    let lander = RecordingLander::default();
    let steps = RealSteps {
        athena: &athena,
        ui: &Quiet,
        page: &StubPage,
        lander: &lander,
    };
    let queue = steps.queue().unwrap();
    assert!(queue.approvable.is_empty(), "it is decided already");
    assert_eq!(queue.items.len(), 1);
    assert_eq!(
        (queue.items[0].job.as_str(), queue.items[0].read),
        (job.as_str(), true)
    );

    let readers = || {
        invocations
            .lock()
            .unwrap()
            .iter()
            .filter(|r| **r == Role::Reader)
            .count()
    };
    assert_eq!(readers(), 1, "the approval's reading");
    let report = drain::drain(&steps, limits(100.0), &Quiet).unwrap();
    assert_eq!(report.landed, 1, "{}", display::drain(&report));
    assert_eq!(readers(), 1, "drain did not read it again");
    assert_eq!(lander.0.lock().unwrap().len(), 1);

    // Now the job is closed: a second drain finds nothing to work.
    let again = steps.queue().unwrap();
    assert!(again.items.is_empty(), "{:?}", again.items);
    let report = drain::drain(&steps, limits(100.0), &Quiet).unwrap();
    assert_eq!(report.stop, Stop::QueueEmpty);
    assert_eq!(lander.0.lock().unwrap().len(), 1, "landed once, not twice");
}

// ---------------------------------------------------------------------------------------------------------
// "Target met" needs an outcome-changing landing

#[test]
fn a_landing_outside_the_explainers_sources_cannot_meet_the_target_even_at_the_rating() {
    let stub = Stub {
        items: vec!["a"],
        outcomes: passing(),
        ratings: RefCell::new(vec![5]),
        unrelated: vec!["a"],
        ..Stub::default()
    };
    let report = drain::drain(&stub, limits(5.0), &Quiet).unwrap();
    assert_eq!(report.landed, 1);
    assert_ne!(report.stop, Stop::TargetMet);
    assert!(!report.target_met());
    assert!(!report.outcome_changed);
    // The rating was taken, but the source check, a model call, was not asked: nothing could use it.
    assert_eq!(stub.log(), ["read a", "run a", "land a", "rate"]);
    let text = display::drain(&report);
    assert!(text.contains("no landing changed the outcome"), "{text}");
    assert!(!text.contains("target met"), "{text}");
    assert_eq!(
        serde_json::to_value(&report).unwrap()["outcome_changed"],
        false
    );
}

#[test]
fn a_later_landing_that_changes_a_study_meets_the_target_after_an_unrelated_one() {
    let stub = Stub {
        items: vec!["a", "b"],
        outcomes: passing(),
        ratings: RefCell::new(vec![4, 4]),
        unrelated: vec!["a"],
        ..Stub::default()
    };
    let report = drain::drain(&stub, limits(5.0), &Quiet).unwrap();
    assert_eq!(report.stop, Stop::TargetMet);
    assert!(report.target_met() && report.outcome_changed);
    assert_eq!(
        stub.log(),
        [
            "read a", "run a", "land a", "rate", "read b", "run b", "land b", "rate", "check"
        ]
    );
}

#[test]
fn the_site_generator_is_an_outcome_changing_path() {
    use drain::{OUTCOME_PATHS, changes_outcome};
    assert!(changes_outcome(&["xtask/src/site.rs".to_string()]));
    assert!(changes_outcome(&["studies/demo/intro.json".to_string()]));
    assert!(!changes_outcome(&["docs/decisions.md".to_string()]));
    assert!(OUTCOME_PATHS.contains(&"studies/") && OUTCOME_PATHS.contains(&"xtask/"));
}

// ---------------------------------------------------------------------------------------------------------
// The source check is guarded by the budget and counted in the spend

#[test]
fn the_source_check_runs_while_the_budget_is_not_spent_and_otherwise_drain_stops_as_budget_spent() {
    // One item costs 0.8 (read 0.1, run 0.5, rating 0.2), the whole of a budget of 0.8: the check is not made.
    let stub = Stub {
        items: vec!["a"],
        outcomes: passing(),
        ratings: RefCell::new(vec![5]),
        check_cap: 1.0,
        ..Stub::default()
    };
    let report = drain::drain(&stub, limits(0.8), &Quiet).unwrap();
    assert_eq!(report.stop, Stop::BudgetSpent);
    assert!(!report.target_met());
    assert!(
        !stub.log().contains(&"check".to_string()),
        "{:?}",
        stub.log()
    );
    assert!(report.notes.iter().any(|n| n.contains("source check")));
    // The same run with money left, even less than the check's cap, meets the target.
    for budget in [1.5, 1.9] {
        let stub = Stub {
            items: vec!["a"],
            outcomes: passing(),
            ratings: RefCell::new(vec![5]),
            check_cap: 1.0,
            ..Stub::default()
        };
        let report = drain::drain(&stub, limits(budget), &Quiet).unwrap();
        assert_eq!(report.stop, Stop::TargetMet, "budget {budget}");
    }
}

#[test]
fn what_the_source_check_costs_is_added_to_the_spend_even_when_it_fails() {
    for failing_check in [None, Some("a statement is contradicted")] {
        let stub = Stub {
            items: vec!["a"],
            outcomes: passing(),
            ratings: RefCell::new(vec![5]),
            check_cap: 1.0,
            check_cost: 0.7,
            failing_check,
            ..Stub::default()
        };
        let report = drain::drain(&stub, limits(5.0), &Quiet).unwrap();
        // 0.1 read + 0.5 run + 0.2 rating + 0.7 check
        assert!(
            (report.spent_usd - 1.5).abs() < 1e-9,
            "{failing_check:?}: {}",
            report.spent_usd
        );
    }
}

// ---------------------------------------------------------------------------------------------------------
// The real source check, against a fake agent and a stub pinner

const SHA: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

/// The text of a demo study, one string per input: a claim, the intro, the transition, a glossary entry, and
/// the fact the intro must state.
#[derive(Clone)]
struct Texts {
    claim: &'static str,
    intro: &'static str,
    transition: &'static str,
    glossary: &'static str,
    fact: &'static str,
}

/// What the source says, as the fake checker knows it: a worker holds a place until its pull request is ready
/// or it is cleaned up; with yolo off a person merges; teardown can be reopened; a full spawn exits at once.
const FACT: &str = "holds a place until its pull request is ready or it is cleaned up";
const WRONG_CLAIM: &str = "Teardown closes a task for good.";
const WRONG_INTRO: &str = "With yolo on, a worker may merge its own pull request.";
const WRONG_TRANSITION: &str = "A spawn at capacity waits and retries by itself.";
const WRONG_GLOSSARY: &str = "A slot of capacity that is freed when the worker passes its task on.";

impl Texts {
    fn correct() -> Texts {
        Texts {
            claim: "Teardown closes a task, and a closed task can reopen.",
            intro: "With yolo off, a person merges every pull request.",
            transition: "A spawn at capacity exits at once and the task stays queued.",
            glossary: "A slot of capacity that a worker holds until its pull request is ready or it is cleaned up.",
            fact: FACT,
        }
    }

    /// Every file of the study directory.
    fn files(&self) -> Vec<(&'static str, String)> {
        vec![
            (
                "pin.json",
                json!({"schema": "study.pin/1", "study_id": "demo", "repository_url": "https://example.com/demo.git", "sha": SHA}).to_string(),
            ),
            (
                "claims.json",
                json!([{ "id": "c1", "text": self.claim }]).to_string(),
            ),
            (
                "intro.json",
                json!({
                    "intro": format!("A worker {}. {}", self.fact, self.intro),
                    "transition": self.transition,
                    "glossary": [{ "term": "place", "definition": self.glossary }]
                })
                .to_string(),
            ),
            (
                "model.json",
                json!({ "counters": [], "transitions": [] }).to_string(),
            ),
            ("validation.json", json!({ "results": [] }).to_string()),
        ]
    }
}

/// The fake checker: reports every wrong statement it finds in the page text, names the file, and reports a
/// fact the source requires when no file states it. It reads exactly what the real checker is given.
fn judge(workspace: &Path) -> serde_json::Value {
    let files = page_text_files(workspace);
    let mut problems = Vec::new();
    let mut all = String::new();
    for file in &files {
        let text = std::fs::read_to_string(workspace.join("page-text").join(file)).unwrap();
        for wrong in [WRONG_CLAIM, WRONG_INTRO, WRONG_TRANSITION, WRONG_GLOSSARY] {
            if text.contains(wrong) {
                problems.push(json!({
                    "file": file, "kind": "contradicted", "statement": wrong,
                    "evidence": "pinned-source/bin/fm-spawn.sh lines 10-20"
                }));
            }
        }
        all.push_str(&text);
    }
    if !all.contains(FACT) {
        problems.push(json!({
            "file": "intro.json", "kind": "omitted", "statement": FACT,
            "evidence": "pinned-source/bin/fm-backlog-transition-lib.sh lines 11-13"
        }));
    }
    json!({ "files_checked": files, "problems": problems })
}

/// Commits `files` under `studies/<name>/`.
fn commit_study(fx: &Fixture, name: &str, files: &[(&str, String)]) {
    for (file, body) in files {
        write(fx.root(), &[(&format!("studies/{name}/{file}"), body)]);
    }
    fx.git.run(["add", "-A"]).unwrap();
    fx.git
        .run(["commit", "-q", "-m", &format!("Add study {name}")])
        .unwrap();
}

fn judged_scenario(judge: SourceJudge) -> Scenario {
    let mut scenario = Scenario::default();
    scenario.source_check = Some(judge);
    scenario
}

/// Runs the real page check over a repository whose `demo` study has `texts`, with the fake checker.
fn real_check(texts: &Texts) -> (Check, Vec<Role>) {
    let fx = Fixture::new();
    commit_study(&fx, "demo", &texts.files());
    let scenario = judged_scenario(Arc::new(judge));
    let invocations = scenario.invocations.clone();
    let athena = fx.athena(scenario.script());
    let steps = RealSteps {
        athena: &athena,
        ui: &Quiet,
        page: &StubPage,
        lander: &RecordingLander::default(),
    };
    let check = steps.check_page();
    let roles = invocations.lock().unwrap().clone();
    (check, roles)
}

#[test]
fn a_page_with_correct_text_in_every_file_passes_the_source_check_with_one_verifier_call() {
    let (check, roles) = real_check(&Texts::correct());
    assert!(check.passed, "{}", check.detail);
    // claims.json, intro.json and model.json; the pin and the rule results are not page text.
    assert!(
        check.detail.contains("3 page text file"),
        "{}",
        check.detail
    );
    // One call, as the verifier (its model and cap), not as the audience.
    assert_eq!(roles, [Role::Verifier]);
    assert!((check.cost - 0.01).abs() < 1e-9, "{}", check.cost);
}

#[test]
fn a_wrong_statement_in_any_page_text_input_fails_the_check_and_is_named() {
    let ok = Texts::correct();
    let cases = [
        (
            "claims.json",
            WRONG_CLAIM,
            Texts {
                claim: WRONG_CLAIM,
                ..ok.clone()
            },
        ),
        (
            "intro.json",
            WRONG_INTRO,
            Texts {
                intro: WRONG_INTRO,
                ..ok.clone()
            },
        ),
        (
            "intro.json",
            WRONG_TRANSITION,
            Texts {
                transition: WRONG_TRANSITION,
                ..ok.clone()
            },
        ),
        (
            "intro.json",
            WRONG_GLOSSARY,
            Texts {
                glossary: WRONG_GLOSSARY,
                ..ok.clone()
            },
        ),
        (
            "intro.json",
            FACT,
            Texts {
                fact: "runs for a while",
                ..ok.clone()
            },
        ),
    ];
    for (file, statement, texts) in cases {
        let (check, _) = real_check(&texts);
        assert!(!check.passed, "{statement}: {}", check.detail);
        assert!(check.detail.contains(statement), "{}", check.detail);
        assert!(
            check.detail.contains(&format!("demo/{file}")),
            "{}",
            check.detail
        );
        assert!(check.cost > 0.0, "a failed check still cost money");

        // Drain, with the real check under a stubbed queue and a rating at the target, does not stop as met.
        let fx = Fixture::new();
        commit_study(&fx, "demo", &texts.files());
        let athena = fx.athena(judged_scenario(Arc::new(judge)).script());
        let real = RealSteps {
            athena: &athena,
            ui: &Quiet,
            page: &StubPage,
            lander: &RecordingLander::default(),
        };
        let steps = WithRealCheck {
            stub: Stub {
                items: vec!["a"],
                outcomes: passing(),
                ratings: RefCell::new(vec![5]),
                ..Stub::default()
            },
            real,
        };
        let report = drain::drain(&steps, limits(100.0), &Quiet).unwrap();
        assert_ne!(report.stop, Stop::TargetMet, "{statement}");
        assert!(!report.target_met());
        let held = report.held_back.as_deref().unwrap();
        assert!(held.contains(statement), "{held}");
        let text = display::drain(&report);
        assert!(
            text.contains(statement) && !text.contains("target met"),
            "{text}"
        );
        assert!(report.spent_usd > 0.8, "the check's cost is in the spend");
    }
}

const WRONG_MODEL: &str = "reopened -> Done";

/// A study whose model.json shows a reopened item as finished; the source returns it to Queued.
fn behavior_files() -> Vec<(&'static str, String)> {
    let mut files = Texts::correct().files();
    for (name, body) in files.iter_mut() {
        if *name == "model.json" {
            *body = json!({ "counters": [], "transitions": [WRONG_MODEL] }).to_string();
        }
    }
    files
}

/// A checker that reads every file, finds every quote true, and reports only a behavior error in the model.
fn behavior_judge(workspace: &Path) -> serde_json::Value {
    let files = page_text_files(workspace);
    let model = std::fs::read_to_string(workspace.join("page-text/model.json")).unwrap();
    let problems = if model.contains(WRONG_MODEL) {
        vec![json!({
            "file": "model.json", "kind": "behavior", "statement": WRONG_MODEL,
            "evidence": "pinned-source/bin/fm-backlog-transition-lib.sh returns a reopened item to Queued"
        })]
    } else {
        vec![]
    };
    json!({ "files_checked": files, "problems": problems })
}

#[test]
fn a_model_whose_behavior_differs_from_the_code_fails_the_check_and_holds_drain_back() {
    // The same checker passes the correct model, so the behavior kind is what fails the wrong one.
    let fx = Fixture::new();
    commit_study(&fx, "demo", &Texts::correct().files());
    let athena = fx.athena(judged_scenario(Arc::new(behavior_judge)).script());
    let steps = RealSteps {
        athena: &athena,
        ui: &Quiet,
        page: &StubPage,
        lander: &RecordingLander::default(),
    };
    let check = steps.check_page();
    assert!(check.passed, "{}", check.detail);

    let fx = Fixture::new();
    commit_study(&fx, "demo", &behavior_files());
    let athena = fx.athena(judged_scenario(Arc::new(behavior_judge)).script());
    let real = RealSteps {
        athena: &athena,
        ui: &Quiet,
        page: &StubPage,
        lander: &RecordingLander::default(),
    };
    let check = real.check_page();
    assert!(!check.passed, "{}", check.detail);
    assert!(check.detail.contains("behavior"), "{}", check.detail);
    assert!(check.detail.contains(WRONG_MODEL), "{}", check.detail);
    assert!(check.detail.contains("demo/model.json"), "{}", check.detail);

    let steps = WithRealCheck {
        stub: Stub {
            items: vec!["a"],
            outcomes: passing(),
            ratings: RefCell::new(vec![5]),
            ..Stub::default()
        },
        real,
    };
    let report = drain::drain(&steps, limits(100.0), &Quiet).unwrap();
    assert_ne!(report.stop, Stop::TargetMet);
    assert!(!report.target_met());
    let held = report.held_back.as_deref().unwrap();
    assert!(held.contains(WRONG_MODEL), "{held}");
}

#[test]
fn a_checker_that_skips_model_json_is_rejected_even_with_no_problems() {
    let fx = Fixture::new();
    commit_study(&fx, "demo", &Texts::correct().files());
    let skipping: SourceJudge =
        Arc::new(|_| json!({ "files_checked": ["claims.json", "intro.json"], "problems": [] }));
    let athena = fx.athena(judged_scenario(skipping).script());
    let steps = RealSteps {
        athena: &athena,
        ui: &Quiet,
        page: &StubPage,
        lander: &RecordingLander::default(),
    };
    let check = steps.check_page();
    assert!(!check.passed);
    assert!(check.detail.contains("demo/model.json"), "{}", check.detail);
    assert!(
        check.detail.contains("did not report reading"),
        "{}",
        check.detail
    );
}

/// Real source check and everything else stubbed.
struct WithRealCheck<'a> {
    stub: Stub,
    real: RealSteps<'a>,
}

impl Steps for WithRealCheck<'_> {
    fn caps(&self) -> anyhow::Result<Caps> {
        self.stub.caps()
    }
    fn queue(&self) -> anyhow::Result<QueueView> {
        self.stub.queue()
    }
    fn previous_rating(&self) -> Option<u8> {
        None
    }
    fn read(&self, what: ReadOf<'_>) -> Read {
        self.stub.read(what)
    }
    fn approve(&self, proposal: &str) -> Approval {
        self.stub.approve(proposal)
    }
    fn run(&self, job: &str) -> Run {
        self.stub.run(job)
    }
    fn land(&self, job: &str) -> Landing {
        self.stub.land(job)
    }
    fn rate(&self) -> Rate {
        self.stub.rate()
    }
    fn check_page(&self) -> Check {
        self.real.check_page()
    }
    fn check_cap(&self) -> f64 {
        self.real.check_cap()
    }
}

#[test]
fn a_file_the_checker_did_not_read_fails_the_check() {
    let fx = Fixture::new();
    commit_study(&fx, "demo", &Texts::correct().files());
    // A checker that finds nothing wrong but reports reading only claims.json.
    let skipping: SourceJudge =
        Arc::new(|_| json!({ "files_checked": ["claims.json"], "problems": [] }));
    let athena = fx.athena(judged_scenario(skipping).script());
    let steps = RealSteps {
        athena: &athena,
        ui: &Quiet,
        page: &StubPage,
        lander: &RecordingLander::default(),
    };
    let check = steps.check_page();
    assert!(!check.passed);
    assert!(check.detail.contains("demo/intro.json"), "{}", check.detail);
    assert!(
        check.detail.contains("did not report reading"),
        "{}",
        check.detail
    );
}

#[test]
fn a_text_file_added_to_a_study_is_checked_without_anyone_listing_it() {
    // A new file with a wrong statement fails the check; with correct text it passes.
    let mut files = Texts::correct().files();
    files.push(("notes.md", format!("# Notes\n\n{WRONG_CLAIM}\n")));
    let fx = Fixture::new();
    commit_study(&fx, "demo", &files);
    let athena = fx.athena(judged_scenario(Arc::new(judge)).script());
    let steps = RealSteps {
        athena: &athena,
        ui: &Quiet,
        page: &StubPage,
        lander: &RecordingLander::default(),
    };
    let check = steps.check_page();
    assert!(!check.passed);
    assert!(check.detail.contains("demo/notes.md"), "{}", check.detail);

    let mut files = Texts::correct().files();
    files.push(("notes.md", "# Notes\n\nNothing wrong here.\n".to_string()));
    let fx = Fixture::new();
    commit_study(&fx, "demo", &files);
    let athena = fx.athena(judged_scenario(Arc::new(judge)).script());
    let steps = RealSteps {
        athena: &athena,
        ui: &Quiet,
        page: &StubPage,
        lander: &RecordingLander::default(),
    };
    let check = steps.check_page();
    assert!(check.passed, "{}", check.detail);
    assert!(
        check.detail.contains("4 page text file"),
        "{}",
        check.detail
    );
}

#[test]
fn every_file_of_the_shipped_study_is_page_text_except_the_two_structural_ones() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../studies/firstmate-work-handling");
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        files.push((
            path.file_name().unwrap().to_string_lossy().into_owned(),
            std::fs::read(&path).unwrap(),
        ));
    }
    let study = drain::study_text("firstmate-work-handling", &files).unwrap();
    let mut covered: Vec<&str> = study.files.iter().map(|f| f.name.as_str()).collect();
    covered.sort_unstable();
    let mut expected: Vec<&str> = files
        .iter()
        .map(|(n, _)| n.as_str())
        .filter(|n| !athena_core::pin::STRUCTURAL_FILES.contains(n))
        .collect();
    expected.sort_unstable();
    assert_eq!(covered, expected, "every other file is read by the check");
    for text in ["claims.json", "intro.json"] {
        assert!(covered.contains(&text), "{text} is page text");
    }
    assert_eq!(study.sha.len(), 40);
}

#[test]
fn the_reserve_for_the_source_check_grows_with_the_number_of_studies() {
    let fx = Fixture::new();
    let athena = fx.athena(Scenario::default().script());
    let steps = RealSteps {
        athena: &athena,
        ui: &Quiet,
        page: &StubPage,
        lander: &RecordingLander::default(),
    };
    let one_call = steps.caps().unwrap().rate;
    assert!(one_call > 0.0);
    commit_study(&fx, "one", &Texts::correct().files());
    assert!((steps.check_cap() - one_call).abs() < 1e-9);
    commit_study(&fx, "two", &Texts::correct().files());
    commit_study(&fx, "three", &Texts::correct().files());
    assert!((steps.check_cap() - 3.0 * one_call).abs() < 1e-9);
}

/// The fake agents answer every role from the request alone.
fn deterministic() -> Script {
    Box::new(athena_agent::fake::deterministic_turn)
}

#[test]
fn a_priority_record_overrides_the_priority_in_the_request_text() {
    let fx = Fixture::new();
    let athena = fx.athena(deterministic());
    let (slow, _) = athena
        .queue("Tidy the notes in docs.\nPriority: low")
        .unwrap();
    let (other, _) = athena.queue("Tidy the other notes in docs.").unwrap();
    let lander = RecordingLander::default();
    let steps = real_steps(&athena, &lander);

    // By its words the low request comes after the unmarked one.
    let before = drain::plan(&steps, 4.0, &Quiet).unwrap();
    assert_eq!(before.plan.order, [other.as_str(), slow.as_str()]);
    // Read, so no longer queued: a priority cannot be set now.
    let late = athena.set_priority(slow.as_str(), "urgent").unwrap_err();
    assert!(late.to_string().contains("only a queued request"), "{late}");

    // A second pair, left queued: the record changes plan order and status, not the request.
    let fx = Fixture::new();
    let athena = fx.athena(deterministic());
    let (slow, _) = athena
        .queue("Tidy the notes in docs.\nPriority: low")
        .unwrap();
    let (other, _) = athena.queue("Tidy the other notes in docs.").unwrap();
    let request_before = Records::load(&fx.git, &fx.head()).unwrap().jobs[slow.as_str()]
        .request
        .clone();
    let priority_of = |athena: &Athena, job: &str| {
        athena
            .status()
            .unwrap()
            .open
            .into_iter()
            .find(|l| l.id == job)
            .unwrap()
            .priority
    };
    assert_eq!(priority_of(&athena, slow.as_str()), Priority::Low);

    let (id, level) = athena.set_priority(slow.as_str(), "URGENT").unwrap();
    assert_eq!((id.as_str(), level), (slow.as_str(), Priority::Urgent));

    assert_eq!(priority_of(&athena, slow.as_str()), Priority::Urgent);
    assert_eq!(priority_of(&athena, other.as_str()), Priority::Normal);
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    assert_eq!(records.jobs[slow.as_str()].request, request_before);
    assert_eq!(records.request_jobs().len(), 2, "no new request record");
    assert_eq!(records.jobs[slow.as_str()].priorities.len(), 1);
    assert_eq!(records.jobs[slow.as_str()].priorities[0].n, 1);
    let lander = RecordingLander::default();
    let steps = real_steps(&athena, &lander);
    let after = drain::plan(&steps, 4.0, &Quiet).unwrap();
    assert_eq!(after.plan.order, [slow.as_str(), other.as_str()]);

    // A later record wins over an earlier one.
    let fx2 = Fixture::new();
    let athena2 = fx2.athena(deterministic());
    let (job, _) = athena2.queue("Tidy the notes in docs.").unwrap();
    athena2.set_priority(job.as_str(), "urgent").unwrap();
    athena2.set_priority(job.as_str(), "low").unwrap();
    assert_eq!(priority_of(&athena2, job.as_str()), Priority::Low);
}

#[test]
fn setting_a_priority_rejects_an_unknown_level_an_unknown_job_and_a_job_that_is_not_queued() {
    let fx = Fixture::new();
    let athena = fx.athena(deterministic());
    let (job, _) = athena.queue("Tidy the notes in docs.").unwrap();
    let head = fx.head();

    let error = athena.set_priority(job.as_str(), "bogus").unwrap_err();
    assert!(error.to_string().contains("unknown priority"), "{error}");
    assert!(error.to_string().contains("urgent, high, normal, low"));
    let error = athena
        .set_priority("no-such-job-at-all", "urgent")
        .unwrap_err();
    assert!(!error.to_string().is_empty());
    assert_eq!(fx.head(), head, "a refused priority commits nothing");

    // Once read the request is proposed, not queued.
    athena.ask("Tidy the other notes in docs.", &Quiet).unwrap();
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    let read = records
        .request_jobs()
        .into_iter()
        .find(|j| j.state() != JobState::Queued)
        .unwrap()
        .id()
        .as_str()
        .to_string();
    let head = fx.head();
    let error = athena.set_priority(&read, "urgent").unwrap_err();
    assert!(
        error.to_string().contains("only a queued request"),
        "{error}"
    );
    assert_eq!(fx.head(), head);
}

// ---------------------------------------------------------------------------------------------------------
// `athena hold` and `athena release`

const ALL_LEVELS: [Priority; 4] = [
    Priority::Urgent,
    Priority::High,
    Priority::Normal,
    Priority::Low,
];

/// True when the stub's log shows any call for `item` (a read, a run or a landing).
fn touched(stub: &Stub, item: &str) -> bool {
    let suffix = format!(" {item}");
    stub.log().iter().any(|l| l.ends_with(&suffix))
}

#[test]
fn a_low_priority_item_alone_is_still_dispatched() {
    let stub = Stub {
        items: vec!["l"],
        outcomes: passing(),
        ratings: RefCell::new(vec![1, 1, 1]),
        plan: vec![PlanEntry {
            priority: Priority::Low,
            ..planned("l", Ladder::Implementation, &["src/l.rs"], &[])
        }],
        ..Stub::default()
    };
    let report = drain::drain(&stub, limits(9.0), &Quiet).unwrap();
    assert!(
        stub.log().contains(&"run l".to_string()),
        "{:?}",
        stub.log()
    );
    assert_eq!(report.landed, 1, "{}", display::drain(&report));
    assert!(report.refused.is_empty(), "{:?}", report.refused);
}

#[test]
fn a_stub_drain_never_dispatches_an_on_hold_item_at_any_priority_and_dispatches_it_once_released() {
    for level in ALL_LEVELS {
        let queue = |on_hold: bool| Stub {
            items: vec!["held-one", "other"],
            outcomes: passing(),
            ratings: RefCell::new(vec![1, 1, 1]),
            plan: vec![
                PlanEntry {
                    priority: level,
                    on_hold,
                    ..planned("held-one", Ladder::Implementation, &["src/a.rs"], &[])
                },
                planned("other", Ladder::Implementation, &["src/b.rs"], &[]),
            ],
            ..Stub::default()
        };
        let held = queue(true);
        let report = drain::drain(&held, limits(9.0), &Quiet).unwrap();
        assert!(!touched(&held, "held-one"), "{level:?}: {:?}", held.log());
        assert!(
            held.log().contains(&"run other".to_string()),
            "{level:?}: the other item is worked: {:?}",
            held.log()
        );
        assert_eq!(report.landed, 1, "{level:?}");

        let released = queue(false);
        drain::drain(&released, limits(9.0), &Quiet).unwrap();
        assert!(
            released.log().contains(&"run held-one".to_string()),
            "{level:?}: {:?}",
            released.log()
        );
    }
}

#[test]
fn an_item_depending_on_an_on_hold_item_is_not_dispatched() {
    let queue = |on_hold: bool| Stub {
        items: vec!["h", "d", "x"],
        outcomes: passing(),
        ratings: RefCell::new(vec![1, 1, 1]),
        plan: vec![
            PlanEntry {
                priority: Priority::Urgent,
                on_hold,
                ..planned("h", Ladder::Implementation, &["src/h.rs"], &[])
            },
            planned("d", Ladder::Implementation, &["src/d.rs"], &["h"]),
            planned("x", Ladder::Implementation, &["src/x.rs"], &[]),
        ],
        ..Stub::default()
    };
    let held = queue(true);
    drain::drain(&held, limits(9.0), &Quiet).unwrap();
    assert!(
        !touched(&held, "h") && !touched(&held, "d"),
        "{:?}",
        held.log()
    );
    assert!(
        held.log().contains(&"run x".to_string()),
        "{:?}",
        held.log()
    );

    // Released, the dependency runs first and the dependent after it.
    let released = queue(false);
    drain::drain(&released, limits(9.0), &Quiet).unwrap();
    let log = released.log();
    let at = |entry: &str| log.iter().position(|l| l == entry);
    assert!(at("run h").is_some() && at("run d").is_some(), "{log:?}");
    assert!(at("run h") < at("run d"), "{log:?}");
}

#[test]
fn an_on_hold_item_is_never_dispatched_at_any_priority_and_runs_once_released() {
    for level in ["urgent", "high", "normal", "low"] {
        let fx = Fixture::new();
        let scenario = rated_scenario();
        let invocations = scenario.invocations.clone();
        let athena = fx.athena(scenario.script());
        let (job, _) = athena.queue(FIRST).unwrap();
        athena.set_priority(job.as_str(), level).unwrap();
        athena.set_hold(job.as_str()).unwrap();
        let lander = RecordingLander::default();
        let steps = real_steps(&athena, &lander);

        // Nothing is read, run or landed while the item is on hold.
        let report = drain::drain(&steps, work_everything(), &Quiet).unwrap();
        assert!(lander.0.lock().unwrap().is_empty(), "{level}");
        assert_eq!((report.landed, report.jobs.len()), (0, 0), "{level}");
        assert_eq!(
            readers(&invocations),
            0,
            "{level}: an on-hold item is not read"
        );
        let records = Records::load(&fx.git, &fx.head()).unwrap();
        assert_eq!(
            records.jobs[job.as_str()].state(),
            JobState::Queued,
            "{level}"
        );

        // Released, the same item is worked and landed.
        athena.release_hold(job.as_str()).unwrap();
        let report = drain::drain(&steps, work_everything(), &Quiet).unwrap();
        let landed: Vec<String> = lander
            .0
            .lock()
            .unwrap()
            .iter()
            .map(|(j, _)| j.clone())
            .collect();
        assert_eq!(landed, [job.as_str()], "{level}");
        assert_eq!(report.landed, 1, "{level}");
    }
}

#[test]
fn a_read_proposed_item_on_hold_is_not_dispatched_and_runs_once_released() {
    let fx = Fixture::new();
    let athena = fx.athena(rated_scenario().script());
    let (job, _) = athena.queue(FIRST).unwrap();
    // `go` reads a queued request, which leaves it proposed and still in drain's queue.
    athena.go(job.as_str(), AcceptedBy::Flag, &Quiet).unwrap();
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    assert_eq!(records.jobs[job.as_str()].state(), JobState::Proposed);
    assert_eq!(queued_ids(&fx), [job.as_str()]);

    athena.set_hold(job.as_str()).unwrap();
    assert_eq!(queued_ids(&fx), [job.as_str()], "still listed, but on hold");
    let lander = RecordingLander::default();
    let steps = real_steps(&athena, &lander);
    let report = drain::drain(&steps, work_everything(), &Quiet).unwrap();
    assert!(lander.0.lock().unwrap().is_empty());
    assert_eq!((report.landed, report.jobs.len()), (0, 0));

    athena.release_hold(job.as_str()).unwrap();
    let report = drain::drain(&steps, work_everything(), &Quiet).unwrap();
    assert_eq!(report.landed, 1, "{}", display::drain(&report));
    assert_eq!(lander.0.lock().unwrap()[0].0, job.as_str());
}

#[test]
fn the_plan_lists_an_on_hold_item_until_it_is_released() {
    let fx = Fixture::new();
    let athena = fx.athena(rated_scenario().script());
    let (job, _) = athena.queue(FIRST).unwrap();
    let job = job.as_str().to_string();
    athena.set_hold(&job).unwrap();
    let lander = RecordingLander::default();
    let steps = real_steps(&athena, &lander);

    let report = drain::plan(&steps, 5.0, &Quiet).unwrap();
    assert!(report.plan.order.is_empty(), "{:?}", report.plan);
    let held = &report.plan.refused[0];
    assert_eq!(held.id, job);
    assert!(held.missing.is_empty());
    assert!(held.reason.contains("on hold"), "{}", held.reason);
    assert_eq!(report.spent_usd, 0.0, "an on-hold item is not read");
    let text = display::plan(&report);
    assert!(text.contains("1 held back"), "{text}");
    let line = text
        .lines()
        .find(|l| l.starts_with("held") && l.contains(&job))
        .unwrap_or_else(|| panic!("a held line for {job}: {text}"));
    assert!(line.contains("on hold"), "{line}");

    athena.release_hold(&job).unwrap();
    let report = drain::plan(&steps, 5.0, &Quiet).unwrap();
    assert_eq!(report.plan.order, [job.as_str()], "{:?}", report.plan);
    assert!(report.plan.refused.is_empty(), "{:?}", report.plan.refused);
    let text = display::plan(&report);
    assert!(
        !text.lines().any(|l| l.starts_with("held")) && text.contains("0 held back"),
        "{text}"
    );
}

#[test]
fn a_request_depending_on_an_on_hold_request_waits_with_it_in_the_real_plan() {
    let fx = Fixture::new();
    let athena = fx.athena(rated_scenario().script());
    let (first, _) = athena.queue(FIRST).unwrap();
    let first = first.as_str().to_string();
    let (second, _) = athena
        .queue(&format!("{SECOND}\nDepends on {first}"))
        .unwrap();
    let second = second.as_str().to_string();
    athena.set_hold(&first).unwrap();
    let lander = RecordingLander::default();
    let steps = real_steps(&athena, &lander);

    let report = drain::plan(&steps, 5.0, &Quiet).unwrap();
    assert!(report.plan.order.is_empty(), "{:?}", report.plan);
    let mut refused: Vec<&str> = report.plan.refused.iter().map(|r| r.id.as_str()).collect();
    refused.sort();
    let mut want = [first.as_str(), second.as_str()];
    want.sort();
    assert_eq!(refused, want);
    let report = drain::drain(&steps, work_everything(), &Quiet).unwrap();
    assert_eq!(report.landed, 0);
    assert!(lander.0.lock().unwrap().is_empty());

    athena.release_hold(&first).unwrap();
    let report = drain::plan(&steps, 5.0, &Quiet).unwrap();
    assert_eq!(report.plan.order, [first.as_str(), second.as_str()]);
}

#[test]
fn status_marks_an_on_hold_request_until_it_is_released() {
    let fx = Fixture::new();
    let athena = fx.athena(deterministic());
    let (job, _) = athena.queue("Tidy the notes in docs.").unwrap();
    let on_hold = |athena: &Athena| {
        athena
            .status()
            .unwrap()
            .open
            .into_iter()
            .find(|l| l.id == job.as_str())
            .unwrap()
            .on_hold
    };
    assert!(!on_hold(&athena));
    athena.set_hold(job.as_str()).unwrap();
    assert!(on_hold(&athena));
    let line = athena
        .status()
        .unwrap()
        .open
        .into_iter()
        .find(|l| l.id == job.as_str())
        .unwrap();
    assert!(display::status(&athena.status().unwrap()).contains(&format!("{} ", line.id)));
    assert!(
        display::status(&athena.status().unwrap()).contains("on hold"),
        "the status text says the job is on hold"
    );
    athena.release_hold(job.as_str()).unwrap();
    assert!(!on_hold(&athena));
    assert!(!display::status(&athena.status().unwrap()).contains("on hold"));
}

fn athena_cli_run(fx: &Fixture, args: &[&str]) -> (bool, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_athena"))
        .env_remove("ATHENA_NESTED")
        .env_remove("ATHENA_SCRATCH_DIR")
        .current_dir(fx.root())
        .env("ATHENA_STATE_DIR", fx.state.path())
        .args(args)
        .output()
        .unwrap();
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn hold_and_release_commands_append_records_and_refuse_what_they_must() {
    use athena_data::records::{AnyRecord, HoldState, check_record_file};
    let fx = Fixture::new();
    let athena = fx.athena(rated_scenario().script());
    let (job, _) = athena.queue(FIRST).unwrap();
    let id = job.as_str().to_string();
    let request_path = format!("{}/request.json", job.dir());
    let hold_path = |n: u32| format!("{}/hold-{n}.json", job.dir());
    let at_head = |path: &str| fx.git.show_file(&fx.head(), path).unwrap();
    let request_before = at_head(&request_path).expect("the request is committed");
    let state_of = |n: u32| match check_record_file(&hold_path(n), &at_head(&hold_path(n)).unwrap())
    {
        Ok(Some(AnyRecord::Hold(record))) => (record.n, record.state),
        other => panic!("hold-{n}.json is not a hold record: {other:?}"),
    };
    assert!(at_head(&hold_path(1)).is_none());

    // Hold appends a record.
    let head = fx.head();
    let (ok, stdout, stderr) = athena_cli_run(&fx, &["hold", &id]);
    assert!(ok, "{stderr}");
    assert!(stdout.contains("on hold"), "{stdout}");
    assert_ne!(fx.head(), head);
    assert_eq!(state_of(1), (1, HoldState::OnHold));

    // Holding it again is refused and commits nothing.
    let head = fx.head();
    let (ok, _, stderr) = athena_cli_run(&fx, &["hold", &id]);
    assert!(!ok);
    assert!(stderr.contains("already on hold"), "{stderr}");
    assert_eq!(fx.head(), head);
    assert!(at_head(&hold_path(2)).is_none());

    // Release appends a later record.
    let (ok, stdout, stderr) = athena_cli_run(&fx, &["release", &id]);
    assert!(ok, "{stderr}");
    assert!(stdout.contains("released"), "{stdout}");
    assert_ne!(fx.head(), head);
    assert_eq!(state_of(2), (2, HoldState::Released));
    assert_eq!(
        state_of(1),
        (1, HoldState::OnHold),
        "the first record is kept"
    );

    // Releasing a job that is not on hold is refused and commits nothing.
    let head = fx.head();
    let (ok, _, stderr) = athena_cli_run(&fx, &["release", &id]);
    assert!(!ok);
    assert!(stderr.contains("is not on hold"), "{stderr}");
    assert_eq!(fx.head(), head);
    // A job that was never on hold is refused the same way.
    let (other, _) = athena.queue(SECOND).unwrap();
    let head = fx.head();
    let (ok, _, stderr) = athena_cli_run(&fx, &["release", other.as_str()]);
    assert!(!ok);
    assert!(stderr.contains("is not on hold"), "{stderr}");
    assert_eq!(fx.head(), head);

    // A job that is closed, or unknown, cannot be held.
    athena
        .close(other.as_str(), "no longer wanted", &Quiet)
        .unwrap();
    let head = fx.head();
    let (ok, _, stderr) = athena_cli_run(&fx, &["hold", other.as_str()]);
    assert!(!ok);
    assert!(stderr.contains("only an open request"), "{stderr}");
    assert!(!athena_cli_run(&fx, &["hold", "no-such-job-at-all"]).0);
    assert_eq!(fx.head(), head);

    // A request that has been read (proposed) can be held.
    let (read, _) = athena
        .queue("Add the demo study to the studies area.")
        .unwrap();
    athena.go(read.as_str(), AcceptedBy::Flag, &Quiet).unwrap();
    let (ok, _, stderr) = athena_cli_run(&fx, &["hold", read.as_str()]);
    assert!(ok, "{stderr}");

    // --json reports the state, and the request record is byte-identical throughout.
    let (ok, stdout, stderr) = athena_cli_run(&fx, &["hold", &id, "--json"]);
    assert!(ok, "{stderr}");
    let json: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(
        (json["job"].as_str(), json["on_hold"].as_bool()),
        (Some(id.as_str()), Some(true))
    );
    assert_eq!(state_of(3), (3, HoldState::OnHold));
    let (ok, stdout, stderr) = athena_cli_run(&fx, &["release", &id, "--json"]);
    assert!(ok, "{stderr}");
    let json: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(json["on_hold"].as_bool(), Some(false));
    assert_eq!(at_head(&request_path).unwrap(), request_before);
}

#[test]
fn hold_and_release_help_say_what_they_do() {
    let help_of = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_athena"))
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "{args:?}");
        String::from_utf8_lossy(&out.stdout).into_owned()
    };
    let hold = help_of(&["hold", "--help"]);
    for needle in ["open", "drain", "priority", "athena release"] {
        assert!(hold.contains(needle), "{needle}: {hold}");
    }
    let release = help_of(&["release", "--help"]);
    for needle in ["hold", "priority order"] {
        assert!(release.contains(needle), "{needle}: {release}");
    }
    let top = help_of(&["--help"]);
    assert!(top.contains("hold") && top.contains("release"), "{top}");
    let drain = help_of(&["drain", "--help"]);
    assert!(
        drain.contains("athena hold") && drain.contains("on hold"),
        "{drain}"
    );
}

#[test]
fn a_speed_improving_request_is_read_as_urgent_with_a_reason_and_an_ordinary_one_is_not() {
    let fx = Fixture::new();
    let athena = fx.athena(deterministic());
    let fast = athena
        .ask("Speed up planning so it times out less.", &Quiet)
        .unwrap();
    let plain = athena.ask("Fix a typo in the README.", &Quiet).unwrap();
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    let urgent = &records.jobs[fast.job.as_str()];
    let ordinary = &records.jobs[plain.job.as_str()];
    assert!(
        urgent.latest_reading().unwrap().urgent_reason.is_some(),
        "{:?}",
        urgent.latest_reading()
    );
    assert_eq!(urgent.priority(), Priority::Urgent);
    assert_eq!(ordinary.latest_reading().unwrap().urgent_reason, None);
    assert_eq!(ordinary.priority(), Priority::Normal);
}

#[test]
fn a_scripted_reading_with_an_urgent_reason_reaches_the_recorded_reading_and_null_does_not() {
    for (given, recorded) in [
        (
            json!("cuts redo-work retries"),
            Some("cuts redo-work retries"),
        ),
        (json!("  "), None),
        (json!(null), None),
    ] {
        let fx = Fixture::new();
        let mut scenario = Scenario::default();
        scenario.reading["urgent_reason"] = given;
        let athena = fx.athena(scenario.script());
        let proposal = athena.ask("Add a greeting to the README.", &Quiet).unwrap();
        let reading = proposal.reading.expect("the reading was recorded");
        assert_eq!(reading.urgent_reason.as_deref(), recorded);
        let records = Records::load(&fx.git, &fx.head()).unwrap();
        let job = &records.jobs[proposal.job.as_str()];
        assert_eq!(
            job.latest_reading().unwrap().urgent_reason.as_deref(),
            recorded
        );
        let expected = if recorded.is_some() {
            Priority::Urgent
        } else {
            Priority::Normal
        };
        assert_eq!(job.priority(), expected);
    }
}

/// Asks for a reading with `hard_reason` as the scripted reader gives it, runs the job, and returns the
/// recorded reading and the job's records.
fn read_and_run_with_hard_reason(
    hard_reason: serde_json::Value,
) -> (athena_data::records::Reading, JobRecords) {
    let fx = Fixture::new();
    let mut scenario = Scenario::default();
    scenario.reading["hard_reason"] = hard_reason;
    let athena = fx.athena(scenario.script());
    let proposal = athena.ask("Add a greeting to the README.", &Quiet).unwrap();
    let reading = proposal.reading.clone().expect("the reading was recorded");
    athena
        .go(proposal.job.as_str(), AcceptedBy::User, &Quiet)
        .unwrap();
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    (reading, records.jobs[proposal.job.as_str()].clone())
}

fn effort_of(job: &JobRecords, role: athena_data::records::Role) -> Option<String> {
    job.invocations
        .iter()
        .find(|i| i.role == role)
        .unwrap_or_else(|| panic!("no {role:?} invocation"))
        .effort
        .clone()
}

#[test]
fn a_hard_reading_gets_the_stronger_producer_setting_with_its_reason_and_an_ordinary_one_keeps_the_default()
 {
    let config = athena_data::Config::parse(&common::test_config()).unwrap();
    let (hard, hard_job) = read_and_run_with_hard_reason(json!(
        "changes how a job lands and what the history check accepts"
    ));
    // The scripted reader asked for the cheaper allowed model; the hard setting replaces it and its effort.
    assert_eq!(
        Some(&hard.producer_model),
        config.models.hard_producer_model.as_ref()
    );
    assert_eq!(
        hard.producer_effort, config.models.hard_producer_effort,
        "the reading carries the escalated effort"
    );
    assert_eq!(
        hard.hard_reason.as_deref(),
        Some("changes how a job lands and what the history check accepts")
    );
    // The escalated model and effort reach the producer's invocation record; the other roles keep theirs.
    let producer = hard_job
        .invocations
        .iter()
        .find(|i| i.role == athena_data::records::Role::Producer)
        .unwrap();
    assert_eq!(
        Some(&producer.model),
        config.models.hard_producer_model.as_ref()
    );
    assert_eq!(producer.effort, config.models.hard_producer_effort);
    assert_ne!(
        producer.effort.as_deref(),
        Some(config.models.producer_effort.as_str())
    );

    for ordinary in [json!(null), json!("   ")] {
        let (reading, job) = read_and_run_with_hard_reason(ordinary);
        assert_eq!(reading.producer_model, "claude-haiku-5-5");
        assert_eq!((reading.hard_reason, reading.producer_effort), (None, None));
        let producer = job
            .invocations
            .iter()
            .find(|i| i.role == athena_data::records::Role::Producer)
            .unwrap();
        assert_eq!(producer.model, "claude-haiku-5-5");
        assert_eq!(
            producer.effort.as_deref(),
            Some(config.models.producer_effort.as_str())
        );
    }
}

/// The repository's own `athena.toml` sets the planner revision keys, so a planned job's revision calls run
/// stronger than round 1: a hard reading differs in effort only, and an unmarked reading planned for a
/// fails-without criterion that picked the cheaper allowed model also moves up a model.
#[test]
fn planner_revision_takes_effect_in_the_repository_config() {
    let config = athena_data::Config::parse(&common::test_config()).unwrap();
    let planner_effort = config.effort_for(athena_data::records::Role::Planner);
    let hard_model = config
        .models
        .hard_producer_model
        .clone()
        .expect("athena.toml names a hard producer model");
    // A hard reading: the planner runs on the hard producer model, at the planner's own effort in round 1.
    let (model, effort) = config
        .models
        .planner_revision_setting(&hard_model, planner_effort);
    assert_eq!(model, "claude-sonnet-5-5");
    assert_eq!(effort, "xhigh");
    assert_eq!(model, hard_model, "a hard reading's planner model is kept");
    assert_ne!(effort, planner_effort, "the revision effort is stronger");
    // An unmarked reading planned for a fails-without criterion, on the cheaper allowed model.
    let (model, effort) = config
        .models
        .planner_revision_setting("claude-haiku-5-5", planner_effort);
    assert_eq!(
        (model.as_str(), effort.as_str()),
        ("claude-sonnet-5-5", "xhigh")
    );
}

#[test]
fn every_role_runs_at_its_configured_model_and_effort_and_the_record_names_both() {
    let config = athena_data::Config::parse(&common::test_config()).unwrap();
    let (_, job) = read_and_run_with_hard_reason(json!(null));
    use athena_data::records::Role;
    for (role, model, effort) in [
        (
            Role::Reader,
            &config.models.reader,
            &config.models.reader_effort,
        ),
        (
            Role::Verifier,
            &config.models.verifier,
            &config.models.verifier_effort,
        ),
    ] {
        let record = job.invocations.iter().find(|i| i.role == role).unwrap();
        assert_eq!(&record.model, model, "{role:?}");
        assert_eq!(record.effort.as_deref(), Some(effort.as_str()), "{role:?}");
    }
    assert_eq!(
        effort_of(&job, Role::Producer).as_deref(),
        Some(config.models.producer_effort.as_str())
    );
}

#[test]
fn a_repository_with_no_study_cannot_pass_the_source_check() {
    let fx = Fixture::new();
    let athena = fx.athena(Scenario::default().script());
    let steps = RealSteps {
        athena: &athena,
        ui: &Quiet,
        page: &StubPage,
        lander: &RecordingLander::default(),
    };
    let check = steps.check_page();
    assert!(!check.passed);
    assert_eq!(check.cost, 0.0);
}

#[test]
fn a_study_whose_model_contradicts_itself_fails_the_floor_without_a_model_call() {
    let fx = Fixture::new();
    let mut files = Texts::correct().files();
    files.retain(|(n, _)| *n != "model.json");
    files.push((
        "model.json",
        json!({
            "counters": [{ "id": "places-held", "changed_by": ["t1"] }],
            "transitions": [{ "id": "t2", "retry": { "changes": ["places-held falls when a PR is ready or it is cleaned up"] } }]
        })
        .to_string(),
    ));
    commit_study(&fx, "demo", &files);
    let scenario = judged_scenario(Arc::new(judge));
    let invocations = scenario.invocations.clone();
    let athena = fx.athena(scenario.script());
    let steps = RealSteps {
        athena: &athena,
        ui: &Quiet,
        page: &StubPage,
        lander: &RecordingLander::default(),
    };
    let check = steps.check_page();
    assert!(!check.passed);
    assert!(check.detail.contains("places-held"), "{}", check.detail);
    assert!(
        invocations.lock().unwrap().is_empty(),
        "the floor came first"
    );
    assert_eq!(check.cost, 0.0);
}

#[test]
fn the_plan_holds_an_item_whose_dependency_was_rejected_until_a_retry_landed() {
    let fx = Fixture::new();
    // The dependency is rejected: the verifier finds a criterion unmet.
    let mut failing = rated_scenario();
    failing.verdict = rejecting_verdict();
    let rejecting = fx.athena(failing.script());
    let (dependency, _) = rejecting.queue(FIRST).unwrap();
    let dependency = dependency.as_str().to_string();
    rejecting.go(&dependency, AcceptedBy::Flag, &Quiet).unwrap();
    rejecting.go(&dependency, AcceptedBy::Flag, &Quiet).unwrap();
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    assert_eq!(
        records.jobs[&dependency].state(),
        JobState::Closed(OutcomeState::Rejected)
    );

    // An item that says it depends on the rejected job.
    let athena = fx.athena(rated_scenario().script());
    let (dependent, _) = athena
        .queue(&format!("{SECOND}\nDepends on {dependency}"))
        .unwrap();
    let dependent = dependent.as_str().to_string();
    let lander = RecordingLander::default();
    let steps = real_steps(&athena, &lander);

    // No retry has landed: the item is held back with the reason, not ordered.
    let report = drain::plan(&steps, 5.0, &Quiet).unwrap();
    assert!(
        !report.plan.order.contains(&dependent),
        "{:?}",
        report.plan.order
    );
    let held = report
        .plan
        .refused
        .iter()
        .find(|r| r.id == dependent)
        .unwrap_or_else(|| panic!("{dependent} is held: {:?}", report.plan));
    assert!(held.missing.is_empty());
    assert!(
        held.reason.contains(&dependency) && held.reason.contains("rejected"),
        "{}",
        held.reason
    );
    let text = display::plan(&report);
    assert!(text.contains("1 held back"), "{text}");
    let line = text
        .lines()
        .find(|l| l.starts_with("held") && l.contains(&dependent))
        .unwrap_or_else(|| panic!("a held line for {dependent}: {text}"));
    assert!(line.contains(&held.reason), "{line}");

    // The retry names the rejected job, so it is not held by it; the item still waits for the retry to land.
    let (retry, _) = athena.queue(&format!("try again on {dependency}")).unwrap();
    let retry = retry.as_str().to_string();
    let report = drain::plan(&steps, 5.0, &Quiet).unwrap();
    assert_eq!(report.plan.order, [retry.as_str()], "{:?}", report.plan);
    let refused: Vec<&str> = report.plan.refused.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(refused, [dependent.as_str()]);

    // The retry (already read by the plan) is run and lands: the item is no longer held.
    athena.go(&retry, AcceptedBy::Flag, &Quiet).unwrap();
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    assert_eq!(
        records.jobs[&retry].state(),
        JobState::Closed(OutcomeState::Landed)
    );
    let report = drain::plan(&steps, 5.0, &Quiet).unwrap();
    assert_eq!(report.plan.order, [dependent.as_str()], "{:?}", report.plan);
    assert!(report.plan.refused.is_empty(), "{:?}", report.plan.refused);
    let text = display::plan(&report);
    assert!(
        !text.lines().any(|l| l.starts_with("held")) && text.contains("0 held back"),
        "{text}"
    );
}

#[test]
fn an_item_that_only_cites_a_rejected_job_is_planned_not_held() {
    let fx = Fixture::new();
    let mut failing = rated_scenario();
    failing.verdict = rejecting_verdict();
    let rejecting = fx.athena(failing.script());
    let (dependency, _) = rejecting.queue(FIRST).unwrap();
    let dependency = dependency.as_str().to_string();
    rejecting.go(&dependency, AcceptedBy::Flag, &Quiet).unwrap();
    rejecting.go(&dependency, AcceptedBy::Flag, &Quiet).unwrap();
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    assert_eq!(
        records.jobs[&dependency].state(),
        JobState::Closed(OutcomeState::Rejected)
    );

    // An item that cites the rejected job as evidence, with no 'Depends on' line.
    let athena = fx.athena(rated_scenario().script());
    let (citing, _) = athena
        .queue(&format!(
            "{SECOND}\nIt cites {dependency} as evidence, and after {dependency} it was rejected."
        ))
        .unwrap();
    let citing = citing.as_str().to_string();
    let lander = RecordingLander::default();
    let steps = real_steps(&athena, &lander);

    let report = drain::plan(&steps, 5.0, &Quiet).unwrap();
    assert_eq!(report.plan.order, [citing.as_str()], "{:?}", report.plan);
    assert!(report.plan.refused.is_empty(), "{:?}", report.plan.refused);
    let text = display::plan(&report);
    assert!(
        !text.lines().any(|l| l.starts_with("held")) && text.contains("0 held back"),
        "{text}"
    );
}

// ---------------------------------------------------------------------------------------------------------
// Parallel drain: `drain_concurrent` with `[parallel] max_concurrency`

mod parallel {
    use super::*;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::time::{Duration, Instant};

    /// A stub world that can be shared between threads. Each read costs 0.1, each run 0.5 and each rating
    /// 0.2; their caps are 0.2, 1.0 and 0.3. Every run is logged as `start <job>` and `end <job>`.
    #[derive(Default)]
    struct Shared {
        items: Vec<&'static str>,
        plan: Vec<PlanEntry>,
        /// Jobs whose run is rejected (a retry is `<job>-retry`).
        failing: Vec<&'static str>,
        /// The closing reason of a failing run; empty when not set.
        failing_reason: &'static str,
        /// Runs of these jobs wait, for up to five seconds, until two runs are in flight at once.
        meet: Vec<&'static str>,
        /// How long a run takes, in milliseconds.
        run_ms: u64,
        /// Asks for a stop as soon as this job is running, after it has met its sibling.
        stop_at: Option<&'static str>,
        /// Jobs whose landing makes the configuration unreadable for the running build, once they have landed.
        unreadable_for: Vec<&'static str>,
        /// The read error given for it; `NEWER_CONFIG` when empty.
        unreadable_error: &'static str,
        /// Jobs whose landing changes a path that needs Athena rebuilt.
        build_jobs: Vec<&'static str>,
        /// Jobs whose landing changes Athena's own code but reports no build path.
        hidden_code: Vec<&'static str>,
        /// Whether a rebuild installs a new build (logged as `rebuild`); otherwise nothing is rebuilt.
        rebuild: bool,
        /// How many landings changed Athena's own code, and how many of them the installed build holds.
        head: AtomicUsize,
        built: AtomicUsize,
        /// A run of the job waits, for up to five seconds, until the log holds the entry, then a little
        /// longer, so the worker that wrote it has stored its stop before this job lands.
        wait_for: Vec<(&'static str, &'static str)>,
        /// How many ratings were taken while the landed config was unreadable (kept out of `log`, which other
        /// tests compare whole). A rating reads the config, so it must be none.
        rated_unreadable: AtomicUsize,
        stop: AtomicBool,
        active: AtomicUsize,
        peak: AtomicUsize,
        log: Mutex<Vec<String>>,
        /// Which queued items are Athena's own improvement requests; none when not set.
        improvement: Improvement,
    }

    impl Shared {
        fn log(&self) -> Vec<String> {
            self.log.lock().unwrap().clone()
        }
        fn position(&self, entry: &str) -> usize {
            self.log()
                .iter()
                .position(|e| e == entry)
                .unwrap_or_else(|| panic!("{entry} is not in {:?}", self.log()))
        }
    }

    impl Steps for Shared {
        fn caps(&self) -> anyhow::Result<Caps> {
            Ok(Caps {
                read: 0.2,
                run: 1.0,
                rate: 0.3,
            })
        }
        fn queue(&self) -> anyhow::Result<QueueView> {
            Ok(QueueView {
                items: self
                    .items
                    .iter()
                    .map(|j| Item::queued(j, &format!("title of {j}")))
                    .collect(),
                plan: self.plan.clone(),
                ..QueueView::default()
            })
        }
        fn previous_rating(&self) -> Option<u8> {
            None
        }
        fn improvement(&self) -> Improvement {
            self.improvement.clone()
        }
        fn approve(&self, _: &str) -> Approval {
            Approval::default()
        }
        fn stop_requested(&self) -> bool {
            self.stop.load(Ordering::SeqCst)
        }
        fn read(&self, what: ReadOf<'_>) -> Read {
            let job = match what {
                ReadOf::Queued(j) => j.to_string(),
                ReadOf::Retry(j) => format!("{j}-retry"),
            };
            Read {
                job: Some(job),
                cost: 0.1,
                runnable: true,
                error: None,
                held: false,
            }
        }
        fn run(&self, job: &str) -> Run {
            let now = self.active.fetch_add(1, Ordering::SeqCst) + 1;
            self.peak.fetch_max(now, Ordering::SeqCst);
            self.log.lock().unwrap().push(format!("start {job}"));
            if self.meet.contains(&job) {
                // A barrier that gives up: a serial drain never gets a second run in flight, so it falls
                // through after the deadline with a peak of one instead of hanging.
                let deadline = Instant::now() + Duration::from_secs(5);
                while self.active.load(Ordering::SeqCst) < 2 && Instant::now() < deadline {
                    std::thread::sleep(Duration::from_millis(2));
                }
            }
            if self.stop_at == Some(job) {
                self.stop.store(true, Ordering::SeqCst);
            }
            if let Some((_, entry)) = self.wait_for.iter().find(|(j, _)| *j == job) {
                let deadline = Instant::now() + Duration::from_secs(5);
                while !self.log().iter().any(|e| e == entry) && Instant::now() < deadline {
                    std::thread::sleep(Duration::from_millis(2));
                }
                std::thread::sleep(Duration::from_millis(150));
            }
            std::thread::sleep(Duration::from_millis(self.run_ms));
            self.log.lock().unwrap().push(format!("end {job}"));
            self.active.fetch_sub(1, Ordering::SeqCst);
            let failing = self.failing.iter().any(|f| job.starts_with(f));
            let outcome = if failing {
                OutcomeState::Rejected
            } else {
                OutcomeState::Landed
            };
            Run {
                outcome: Some(outcome),
                reason: if failing {
                    self.failing_reason.to_string()
                } else {
                    String::new()
                },
                cost: 0.5,
                ..Run::default()
            }
        }
        fn land(&self, job: &str) -> Landing {
            // Landings go one at a time: none starts while another is in progress.
            let mut log = self.log.lock().unwrap();
            log.push(format!("land {job}"));
            let mut changed = vec!["README.md".to_string()];
            if self.build_jobs.contains(&job) {
                changed.push("Cargo.toml".into());
                self.head.fetch_add(1, Ordering::SeqCst);
            }
            if self.hidden_code.contains(&job) {
                self.head.fetch_add(1, Ordering::SeqCst);
            }
            Landing::Landed { changed }
        }
        fn config_after_landing(&self) -> Option<String> {
            // Asked under the landing lock, right after a landing: unreadable once any such job has landed.
            let landed = self.log();
            self.unreadable_for
                .iter()
                .any(|j| landed.contains(&format!("land {j}")))
                .then(|| match self.unreadable_error {
                    "" => NEWER_CONFIG.to_string(),
                    error => error.to_string(),
                })
        }
        fn rebuild(&self) -> Result<Rebuild, String> {
            if !self.rebuild {
                return Ok(Rebuild::NotApplicable);
            }
            self.log.lock().unwrap().push("rebuild".into());
            self.built
                .store(self.head.load(Ordering::SeqCst), Ordering::SeqCst);
            Ok(Rebuild::Installed)
        }
        fn build_stale(&self) -> Option<String> {
            (self.rebuild && self.head.load(Ordering::SeqCst) > self.built.load(Ordering::SeqCst))
                .then(|| "stale build: the installed binary is behind the checkout".to_string())
        }
        fn check_page(&self) -> Check {
            Check::pass("stub")
        }
        fn check_cap(&self) -> f64 {
            0.0
        }
        fn rate(&self) -> Rate {
            if self.config_after_landing().is_some() {
                self.rated_unreadable.fetch_add(1, Ordering::SeqCst);
            }
            Rate {
                rating: Some(2),
                cost: 0.2,
                error: None,
            }
        }
    }

    fn independent(ids: &[&str]) -> Vec<PlanEntry> {
        ids.iter()
            .map(|id| planned(id, Ladder::Implementation, &[&format!("src/{id}.rs")], &[]))
            .collect()
    }

    fn run_with(shared: &Shared, bound: u32, budget: f64) -> drain::Report {
        drain::drain_concurrent(shared, limits(budget), &Quiet, bound).unwrap()
    }

    fn landed_jobs(report: &drain::Report) -> Vec<&str> {
        let mut jobs: Vec<&str> = report
            .jobs
            .iter()
            .filter(|j| j.landing == "landed")
            .map(|j| j.item.as_str())
            .collect();
        jobs.sort();
        jobs
    }

    /// Six items in three waves: a, b, c are free; d needs a; e and f need d. Group sizes 3, 1, 2.
    fn sized_three_one_two() -> Shared {
        let mut plan = independent(&["a", "b", "c"]);
        plan.push(planned("d", Ladder::Implementation, &["src/d.rs"], &["a"]));
        plan.push(planned("e", Ladder::Implementation, &["src/e.rs"], &["d"]));
        plan.push(planned("f", Ladder::Implementation, &["src/f.rs"], &["d"]));
        Shared {
            items: vec!["a", "b", "c", "d", "e", "f"],
            plan,
            ..Shared::default()
        }
    }

    #[test]
    fn group_sizes_are_recorded_with_a_bound_of_one() {
        let report = run_with(&sized_three_one_two(), 1, 20.0);
        assert_eq!(
            report.plan_group_sizes,
            [3, 1, 2],
            "{:?}",
            report.plan_groups
        );
        assert_eq!(report.unplanned, 0);
    }

    #[test]
    fn group_sizes_are_recorded_with_a_bound_of_two() {
        let shared = sized_three_one_two();
        let report = run_with(&shared, 2, 20.0);
        assert_eq!(
            report.plan_group_sizes,
            [3, 1, 2],
            "{:?}",
            report.plan_groups
        );
        assert_eq!(report.unplanned, 0);
        assert_eq!(landed_jobs(&report).len(), 6);
    }

    #[test]
    fn an_item_without_a_plan_entry_is_unplanned_and_not_a_group_of_one() {
        let shared = Shared {
            items: vec!["a", "b", "x"],
            plan: independent(&["a", "b"]),
            ..Shared::default()
        };
        let report = run_with(&shared, 1, 20.0);
        assert_eq!(report.unplanned, 1);
        assert_eq!(report.plan_group_sizes, [2], "{:?}", report.plan_groups);
    }

    #[test]
    fn the_summary_prints_the_group_sizes_and_the_unplanned_count() {
        let mut shared = sized_three_one_two();
        shared.items.push("x");
        let report = run_with(&shared, 2, 20.0);
        let text = display::drain(&report);
        assert!(text.contains("group sizes 3, 1, 2; unplanned 1"), "{text}");
    }

    #[test]
    fn with_a_bound_of_one_items_run_strictly_in_plan_order_and_alone() {
        // c serves the higher rung, so the plan order is c, a, b; a and c share a group.
        let shared = Shared {
            items: vec!["a", "b", "c"],
            plan: vec![
                planned("a", Ladder::Implementation, &["src/a.rs"], &[]),
                planned("b", Ladder::Implementation, &["src/b.rs"], &["a"]),
                planned("c", Ladder::DesignDecisions, &["docs/c.md"], &[]),
            ],
            run_ms: 5,
            ..Shared::default()
        };
        let report = run_with(&shared, 1, 9.0);
        assert_eq!(
            shared.log(),
            [
                "start c", "end c", "land c", "start a", "end a", "land a", "start b", "end b",
                "land b"
            ]
        );
        assert_eq!(shared.peak.load(Ordering::SeqCst), 1);
        assert_eq!(report.stop, Stop::QueueEmpty);
        assert_eq!(landed_jobs(&report), ["a", "b", "c"]);
    }

    /// Six urgent requests of a person, all independent (one group), and two Steward requests.
    fn six_urgent_and_two_steward() -> Shared {
        let mut plan: Vec<PlanEntry> = independent(&["u1", "u2", "u3", "u4", "u5", "u6"]);
        for entry in &mut plan {
            entry.priority = Priority::Urgent;
        }
        plan.extend(independent(&["s1", "s2"]));
        Shared {
            items: vec!["u1", "u2", "u3", "u4", "u5", "u6", "s1", "s2"],
            plan,
            ..Shared::default()
        }
    }

    fn starts(shared: &Shared) -> Vec<String> {
        shared
            .log()
            .iter()
            .filter_map(|e| e.strip_prefix("start ").map(String::from))
            .collect()
    }

    #[test]
    fn a_group_of_urgent_items_does_not_start_ahead_of_the_improvement_turn() {
        // Without the improvement requests named, the six urgent items are one group and start together,
        // ahead of both Steward requests.
        let plain = six_urgent_and_two_steward();
        let report = run_with(&plain, 3, 20.0);
        // The order the drain itself hands items out in does not depend on thread timing.
        assert_eq!(
            report.plan_groups.concat(),
            ["u1", "u2", "u3", "u4", "u5", "u6", "s1", "s2"]
        );
        // A worker logs an item's start before it takes the next one, so with three workers at least
        // four of the six urgent items have logged a start before s1 is even taken: s1 can start at
        // index 4 or 5 of the log, never earlier. Which of the six logs fifth or sixth is thread timing.
        let started = starts(&plain);
        let s1_at = started.iter().position(|id| id == "s1").unwrap();
        assert!(
            s1_at >= 4,
            "s1 started ahead of the urgent items: {started:?}"
        );
        assert!(report.improvement_turns.is_empty());

        // With them named, a Steward request starts among the first three, whatever the bound.
        for bound in [1, 3] {
            let mut shared = six_urgent_and_two_steward();
            shared.improvement.items = vec!["s1".into(), "s2".into()];
            let report = run_with(&shared, bound, 20.0);
            let started = starts(&shared);
            assert!(
                started[..3].contains(&"s1".to_string()),
                "bound {bound}: {started:?}"
            );
            // No more than two other items start in a row while a Steward request waits.
            let mut run = 0;
            for id in &started {
                run = if id.starts_with('s') { 0 } else { run + 1 };
                assert!(run <= 2, "bound {bound}: {started:?}");
            }
            assert_eq!(started.len(), 8);
            let taken: Vec<&str> = report
                .improvement_turns
                .iter()
                .map(|t| t.job.as_str())
                .collect();
            assert_eq!(taken, ["s1", "s2"], "bound {bound}");
        }
    }

    #[test]
    fn with_a_bound_of_two_two_independent_items_are_in_flight_at_once() {
        let shared = Shared {
            items: vec!["a", "b"],
            plan: independent(&["a", "b"]),
            meet: vec!["a", "b"],
            run_ms: 5,
            ..Shared::default()
        };
        let report = run_with(&shared, 2, 9.0);
        assert_eq!(
            shared.peak.load(Ordering::SeqCst),
            2,
            "both runs were in flight together: {:?}",
            shared.log()
        );
        assert_eq!(landed_jobs(&report), ["a", "b"]);
        assert_eq!(report.stop, Stop::QueueEmpty);
        // The same two items with a bound of one are never together (the barrier gives up after its deadline
        // only in a serial drain, so keep that check short by not using it here).
        let serial = Shared {
            items: vec!["a", "b"],
            plan: independent(&["a", "b"]),
            run_ms: 5,
            ..Shared::default()
        };
        run_with(&serial, 1, 9.0);
        assert_eq!(serial.peak.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn an_item_that_depends_on_another_starts_only_after_it_has_finished() {
        let shared = Shared {
            items: vec!["a", "b", "c"],
            plan: vec![
                planned("a", Ladder::Implementation, &["src/a.rs"], &[]),
                planned("b", Ladder::Implementation, &["src/b.rs"], &[]),
                planned("c", Ladder::Implementation, &["src/c.rs"], &["a"]),
            ],
            run_ms: 30,
            ..Shared::default()
        };
        let report = run_with(&shared, 3, 9.0);
        assert!(shared.position("end a") < shared.position("start c"));
        assert!(shared.position("end b") < shared.position("start c"));
        assert_eq!(landed_jobs(&report), ["a", "b", "c"]);
    }

    #[test]
    fn one_items_failure_or_refusal_does_not_stop_its_siblings() {
        let mut vague = planned("v", Ladder::Implementation, &["src/v.rs"], &[]);
        vague.acceptance.clear();
        let mut plan = independent(&["a", "b"]);
        plan.push(vague);
        let shared = Shared {
            items: vec!["a", "b", "v"],
            plan,
            failing: vec!["a"],
            meet: vec!["a", "b"],
            run_ms: 5,
            ..Shared::default()
        };
        let report = run_with(&shared, 2, 9.0);
        // a is rejected twice (its retry runs alone) and passed over, b lands beside it, and v is refused with
        // its reason. Nothing stops the run: the queue just runs out.
        assert_eq!(report.stop, Stop::QueueEmpty);
        assert_eq!(landed_jobs(&report), ["b"]);
        assert_eq!(report.refused.len(), 1);
        assert_eq!(report.refused[0].id, "v");
        assert_eq!(shared.peak.load(Ordering::SeqCst), 2);
        assert!(shared.log().contains(&"end a-retry".to_string()));
    }

    #[test]
    fn the_worker_bound_is_never_exceeded() {
        let ids = ["a", "b", "c", "d", "e", "f"];
        let shared = Shared {
            items: ids.to_vec(),
            plan: independent(&ids),
            run_ms: 20,
            ..Shared::default()
        };
        let report = run_with(&shared, 2, 20.0);
        assert_eq!(shared.peak.load(Ordering::SeqCst), 2, "{:?}", shared.log());
        assert_eq!(landed_jobs(&report), ids);
        assert_eq!(report.stop, Stop::QueueEmpty);
    }

    #[test]
    fn a_stop_starts_no_further_item_and_finishes_those_in_flight() {
        let shared = Shared {
            items: vec!["a", "b", "c", "d"],
            plan: independent(&["a", "b", "c", "d"]),
            meet: vec!["a", "b"],
            stop_at: Some("a"),
            run_ms: 10,
            ..Shared::default()
        };
        let report = run_with(&shared, 2, 20.0);
        assert_eq!(report.stop, Stop::Requested);
        let started: Vec<String> = shared
            .log()
            .into_iter()
            .filter(|e| e.starts_with("start "))
            .collect();
        assert_eq!(started.len(), 2, "{started:?}");
        assert_eq!(landed_jobs(&report), ["a", "b"], "both in flight finished");
        let queued: Vec<&str> = report.queued.iter().map(|i| i.job.as_str()).collect();
        assert_eq!(queued, ["c", "d"]);
    }

    #[test]
    fn jobs_side_by_side_hold_their_caps_so_they_cannot_overspend_the_budget() {
        // One job holds 0.2 + 1.0 while it works, over the budget of 0.5, but it starts alone because nothing
        // is spent. A second never starts beside it. Once the first has run, spent is 0.6 (read 0.1, run 0.5),
        // which is over the budget: the second is not started and the run stops for the budget with one job
        // landed, having spent more than the budget by less than the one call's overshoot.
        let shared = Shared {
            items: vec!["a", "b"],
            plan: independent(&["a", "b"]),
            run_ms: 300,
            ..Shared::default()
        };
        let report = run_with(&shared, 2, 0.5);
        assert_eq!(shared.peak.load(Ordering::SeqCst), 1, "{:?}", shared.log());
        assert_eq!(report.stop, Stop::BudgetSpent);
        assert!(
            (report.spent_usd - 0.6).abs() < 1e-9,
            "{}",
            report.spent_usd
        );
        assert_eq!(landed_jobs(&report).len(), 1);
    }

    #[test]
    fn a_cap_that_would_pass_the_total_beside_held_caps_waits_and_starts_after_they_end() {
        // Budget 1.7: the first job holds 1.2 of caps, so the second (1.2 more, 2.4 in all) waits although spend
        // is below the budget. It starts once nothing is in flight; the order of the second's start and the
        // first's rating does not change what is spent (0.8 + 0.8 = 1.6) or what lands.
        let shared = Shared {
            items: vec!["a", "b"],
            plan: independent(&["a", "b"]),
            run_ms: 300,
            ..Shared::default()
        };
        let report = run_with(&shared, 2, 1.7);
        assert_eq!(shared.peak.load(Ordering::SeqCst), 1, "{:?}", shared.log());
        let runs: Vec<String> = shared
            .log()
            .into_iter()
            .filter(|e| e.starts_with("start ") || e.starts_with("end "))
            .collect();
        assert_eq!(runs.len(), 4, "{runs:?}");
        assert!(runs[0].starts_with("start ") && runs[1].starts_with("end "));
        assert!(runs[2].starts_with("start ") && runs[3].starts_with("end "));
        assert_eq!(landed_jobs(&report), ["a", "b"]);
        assert!(
            (report.spent_usd - 1.6).abs() < 1e-9,
            "{}",
            report.spent_usd
        );
        assert_eq!(report.stop, Stop::QueueEmpty, "{:?}", report.notes);
    }

    #[test]
    fn jobs_side_by_side_wait_for_each_others_caps_and_both_run_within_the_budget() {
        // The same two jobs with 2.0: side by side they would hold 2.4, but one at a time each fits (1.2 each
        // beside what the first spent, 0.8). The second waits for the first instead of ending the run.
        let shared = Shared {
            items: vec!["a", "b"],
            plan: independent(&["a", "b"]),
            run_ms: 300,
            ..Shared::default()
        };
        let report = run_with(&shared, 2, 2.0);
        assert_eq!(shared.peak.load(Ordering::SeqCst), 1, "{:?}", shared.log());
        assert_eq!(report.stop, Stop::QueueEmpty, "{:?}", report.notes);
        assert_eq!(landed_jobs(&report), ["a", "b"]);
        assert!(report.spent_usd <= 2.0, "{}", report.spent_usd);
    }

    /// A stub world whose caps and costs are data, as the live ones are: the budget logic is the drain's.
    /// Items listed in `refused` have every reading refused the way `RealSteps::read` gives it (a job is made,
    /// with an error, and it is not runnable). Every call is logged.
    #[derive(Default)]
    struct Priced {
        items: Vec<&'static str>,
        plan: Vec<PlanEntry>,
        caps: (f64, f64, f64),
        read_cost: f64,
        run_cost: f64,
        rate_cost: f64,
        read_ms: u64,
        /// Runs of these jobs take this many milliseconds.
        slow: Vec<(&'static str, u64)>,
        refused: Vec<&'static str>,
        /// Every run panics.
        panicking: bool,
        log: Mutex<Vec<String>>,
    }

    impl Priced {
        fn log(&self) -> Vec<String> {
            self.log.lock().unwrap().clone()
        }
        fn count(&self, entry: &str) -> usize {
            self.log().iter().filter(|e| *e == entry).count()
        }
        fn at(&self, entry: &str) -> usize {
            self.log()
                .iter()
                .position(|e| e == entry)
                .unwrap_or_else(|| panic!("{entry} is not in {:?}", self.log()))
        }
    }

    impl Steps for Priced {
        fn caps(&self) -> anyhow::Result<Caps> {
            Ok(Caps {
                read: self.caps.0,
                run: self.caps.1,
                rate: self.caps.2,
            })
        }
        fn queue(&self) -> anyhow::Result<QueueView> {
            Ok(QueueView {
                items: self
                    .items
                    .iter()
                    .map(|j| Item::queued(j, &format!("title of {j}")))
                    .collect(),
                plan: self.plan.clone(),
                ..QueueView::default()
            })
        }
        fn previous_rating(&self) -> Option<u8> {
            None
        }
        fn approve(&self, _: &str) -> Approval {
            Approval::default()
        }
        fn read(&self, what: ReadOf<'_>) -> Read {
            let item = match what {
                ReadOf::Queued(j) | ReadOf::Retry(j) => j.to_string(),
            };
            self.log.lock().unwrap().push(format!("read {item}"));
            std::thread::sleep(Duration::from_millis(self.read_ms));
            let refused = self.refused.contains(&item.as_str());
            Read {
                job: Some(item),
                cost: self.read_cost,
                runnable: !refused,
                error: refused.then(|| "the reading broke a rule".to_string()),
                held: false,
            }
        }
        fn run(&self, job: &str) -> Run {
            self.log.lock().unwrap().push(format!("start {job}"));
            if self.panicking {
                panic!("a run panics while it holds its cap");
            }
            if let Some((_, ms)) = self.slow.iter().find(|(j, _)| *j == job) {
                std::thread::sleep(Duration::from_millis(*ms));
            }
            self.log.lock().unwrap().push(format!("end {job}"));
            Run {
                outcome: Some(OutcomeState::Landed),
                cost: self.run_cost,
                ..Run::default()
            }
        }
        fn land(&self, job: &str) -> Landing {
            self.log.lock().unwrap().push(format!("land {job}"));
            Landing::Landed {
                changed: vec!["README.md".into()],
            }
        }
        fn check_page(&self) -> Check {
            Check::pass("stub")
        }
        fn check_cap(&self) -> f64 {
            0.0
        }
        fn rate(&self) -> Rate {
            self.log.lock().unwrap().push("rate".into());
            Rate {
                rating: Some(2),
                cost: self.rate_cost,
                error: None,
            }
        }
    }

    #[test]
    fn a_refused_reading_beside_a_running_job_does_not_end_the_run_as_budget_spent() {
        // The live caps (athena.toml: read 2.00, run 50.00; rating 5.00) against a $100 budget with two
        // workers. `stale`'s reading is refused each time; `ok` is a good item. While one worker reads
        // `stale` it holds 52, so the other cannot start `ok` beside it (104 > 100) yet, though $1 is spent.
        // It must wait, not end the run; `stale` is passed over and `ok` is read and run.
        let steps = Priced {
            items: vec!["stale", "ok"],
            plan: independent(&["stale", "ok"]),
            caps: (2.0, 50.0, 5.0),
            read_cost: 0.1,
            run_cost: 0.5,
            rate_cost: 0.2,
            read_ms: 100,
            refused: vec!["stale"],
            ..Priced::default()
        };
        let lines = Lines::default();
        let report = drain::drain_concurrent(&steps, limits(100.0), &lines, 2).unwrap();
        let log = steps.log();
        assert_eq!(report.stop, Stop::QueueEmpty, "{:?} {log:?}", report.notes);
        assert!(report.spent_usd < 5.0, "{}", report.spent_usd);
        assert_eq!(steps.count("read stale"), 2, "{log:?}");
        assert_eq!(steps.count("read ok"), 1, "{log:?}");
        assert_eq!(steps.count("start ok"), 1, "{log:?}");
        assert_eq!(steps.count("start stale"), 0, "{log:?}");
        assert_eq!(landed_jobs(&report), ["ok"]);
        let unread = report
            .jobs
            .iter()
            .filter(|j| j.item == "stale" && j.outcome == "not read")
            .count();
        assert_eq!(unread, 2, "{:?}", report.jobs);
        let said = lines_of(&lines);
        assert!(
            said.iter()
                .any(|l| l.starts_with("plan       stale passed over:") && l.contains("skipped")),
            "{said:#?}"
        );
    }

    #[test]
    fn a_rating_waits_for_the_run_beside_it_when_only_that_cap_stands_in_the_way() {
        // Two jobs side by side hold 11 each (22). b's run is slow. When a lands, 8.0 is spent and b still
        // holds 10, so the rating's 5 does not fit beside it (23 > 22) but fits alone (13). It waits for b.
        let steps = Priced {
            items: vec!["a", "b"],
            plan: independent(&["a", "b"]),
            caps: (1.0, 10.0, 5.0),
            read_cost: 0.5,
            run_cost: 7.0,
            rate_cost: 0.1,
            read_ms: 50,
            slow: vec![("b", 300)],
            ..Priced::default()
        };
        let report = run_priced(&steps, 22.0);
        let log = steps.log();
        assert_eq!(report.stop, Stop::QueueEmpty, "{:?} {log:?}", report.notes);
        assert_eq!(landed_jobs(&report), ["a", "b"]);
        assert!(steps.at("end b") < steps.at("rate"), "{log:?}");
        assert_eq!(steps.count("rate"), 2, "{log:?}");
        assert!(
            (report.spent_usd - 15.2).abs() < 1e-9,
            "{}",
            report.spent_usd
        );
    }

    #[test]
    fn a_worker_that_panics_does_not_leave_a_waiting_sibling_hanging() {
        // With 12 for two jobs of 11, the second waits for the first. The first's run panics while it holds
        // its cap, which is never released: the waiting worker must be told, not wait for ever.
        let steps = std::sync::Arc::new(Priced {
            items: vec!["a", "b"],
            plan: independent(&["a", "b"]),
            caps: (1.0, 10.0, 5.0),
            read_cost: 0.5,
            run_cost: 7.0,
            read_ms: 50,
            panicking: true,
            ..Priced::default()
        });
        let (tx, rx) = std::sync::mpsc::channel();
        let world = steps.clone();
        std::thread::spawn(move || {
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                drain::drain_concurrent(&*world, limits(12.0), &Quiet, 2).map(|r| r.stop)
            }));
            tx.send(outcome.is_err()).ok();
        });
        let panicked = rx
            .recv_timeout(Duration::from_secs(10))
            .unwrap_or_else(|_| panic!("the drain hung: {:?}", steps.log()));
        assert!(panicked, "the panic ends the drain");
    }

    fn run_priced(steps: &Priced, budget: f64) -> drain::Report {
        drain::drain_concurrent(steps, limits(budget), &Quiet, 2).unwrap()
    }

    // -----------------------------------------------------------------------------------------------------
    // A landed config the running build cannot read. Root cause: a landing never checked that the running
    // build can read the config it lands, and the first fix stored the fact only as the stop reason, which
    // keeps the first reason found. These tests hold the fact, not one job or one ordering.

    #[test]
    fn a_landing_with_an_unreadable_config_after_another_workers_stop_is_landed_and_ends_with_reinstall()
     {
        // Worker one's item `bad` is rejected twice because the producer's login expired, which stores the
        // environment stop. Worker two's item `new` waits for that, then lands a config this build cannot read.
        let shared = Shared {
            items: vec!["bad", "new"],
            plan: independent(&["bad", "new"]),
            failing: vec!["bad"],
            failing_reason: LOGIN_EXPIRED,
            unreadable_for: vec!["new"],
            unreadable_error: NEWER_CONFIG,
            wait_for: vec![("new", "end bad-retry")],
            run_ms: 5,
            ..Shared::default()
        };
        let report = run_with(&shared, 2, 9.0);
        let text = display::drain(&report);
        let log = shared.log();
        assert!(log.contains(&"end bad-retry".to_string()), "{log:?}");
        assert!(
            log.iter().position(|e| e == "end bad-retry")
                < log.iter().position(|e| e == "land new"),
            "the other worker's failure came first: {log:?}"
        );

        assert_eq!(report.stop, Stop::NeedsReinstall, "{text}");
        let new = report.jobs.iter().find(|j| j.item == "new").expect("new");
        assert_eq!(
            (new.outcome.as_str(), new.landing.as_str()),
            ("passed", "landed"),
            "{text}"
        );
        assert_eq!(landed_jobs(&report), ["new"]);
        assert_eq!(shared.rated_unreadable.load(Ordering::SeqCst), 0, "{text}");
        assert!(
            report.notes.iter().any(|n| n.contains(NEWER_CONFIG)
                && n.contains("Reinstall Athena")
                && n.contains("athena drain")),
            "{:?}",
            report.notes
        );
        // The failure is still visible in the job lines.
        assert!(
            report
                .jobs
                .iter()
                .any(|j| j.item == "bad" && j.outcome == "rejected"),
            "{text}"
        );
        assert!(!text.contains("repeated failure"), "{text}");
    }

    /// The closing reason of a job whose producer's login expired.
    const LOGIN_EXPIRED: &str = "environment: producer login expired: API Error: 401";

    /// What was stored before the unreadable landing.
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Before {
        Nothing,
        Environment,
        Requested,
        Rebuilt,
    }

    /// The ways a landing reaches the drain, each ending in `Drain::land`.
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Path {
        /// The serial stub, through `drain::drain`.
        Stub,
        /// The thread-safe stub, through `drain_concurrent` with this bound.
        Shared(u32),
        /// `RealSteps` with a lander that commits a real `athena.toml`, through `drain::drain`.
        Real,
    }

    /// Why a row cannot be set up, or None when it can. A skipped row is named, not left out.
    fn cannot_seed(path: Path, before: Before) -> Option<&'static str> {
        match (path, before) {
            (_, Before::Nothing) | (Path::Shared(2), _) => None,
            (Path::Stub | Path::Shared(_), _) => {
                Some("a serial drain ends the run at its first stop, so no landing follows one")
            }
            (Path::Real, _) => {
                Some("the real steps run one job at a time here, so no landing follows a stop")
            }
        }
    }

    /// The read errors a build that does not know the landed config gives, by cause.
    const BAD_CONFIGS: [(&str, &str); 3] = [
        (
            "an unknown key",
            "athena.toml: unknown field `brand_new_key`",
        ),
        (
            "an unknown section",
            "athena.toml: unknown field `brand_new_section`",
        ),
        (
            "a value of the wrong type",
            "athena.toml: invalid type: string \"many\", expected usize",
        ),
    ];

    /// A shared stub whose item `new` lands an unreadable config (or a readable one when `error` is None)
    /// after the stop named by `before` was stored by another worker.
    fn seeded(before: Before, error: Option<&'static str>) -> Shared {
        let unreadable_for = if error.is_some() { vec!["new"] } else { vec![] };
        let unreadable_error = error.unwrap_or("");
        let shared = Shared {
            unreadable_for,
            unreadable_error,
            run_ms: 5,
            ..Shared::default()
        };
        match before {
            Before::Nothing => Shared {
                items: vec!["new"],
                plan: independent(&["new"]),
                ..shared
            },
            Before::Environment => Shared {
                items: vec!["bad", "new"],
                plan: independent(&["bad", "new"]),
                failing: vec!["bad"],
                failing_reason: LOGIN_EXPIRED,
                wait_for: vec![("new", "end bad-retry")],
                ..shared
            },
            Before::Requested => Shared {
                items: vec!["first", "new", "third"],
                plan: independent(&["first", "new", "third"]),
                meet: vec!["first", "new"],
                stop_at: Some("first"),
                wait_for: vec![("new", "end first")],
                ..shared
            },
            Before::Rebuilt => Shared {
                items: vec!["built", "new"],
                plan: independent(&["built", "new"]),
                build_jobs: vec!["built"],
                rebuild: true,
                wait_for: vec![("new", "rebuild")],
                ..shared
            },
        }
    }

    /// The one outcome every path must give for an unreadable landed config.
    fn assert_reinstall(
        what: &str,
        report: &drain::Report,
        landed_item: &str,
        error_part: &str,
        rated_unreadable: usize,
    ) {
        let text = display::drain(report);
        assert_eq!(report.stop, Stop::NeedsReinstall, "{what}: {text}");
        assert!(report.restart.is_none(), "{what}: no restart: {text}");
        let line = report
            .jobs
            .iter()
            .find(|j| j.item == landed_item)
            .unwrap_or_else(|| panic!("{what}: no job line for {landed_item}: {text}"));
        assert_eq!(
            (line.outcome.as_str(), line.landing.as_str()),
            ("passed", "landed"),
            "{what}: {text}"
        );
        assert_eq!(rated_unreadable, 0, "{what}: rated an unreadable config");
        assert!(
            report.notes.iter().any(|n| n.contains(error_part)
                && n.contains("Reinstall Athena")
                && n.contains("athena drain")),
            "{what}: {:?}",
            report.notes
        );
        assert!(
            text.contains("stopped     reinstall needed"),
            "{what}: {text}"
        );
        assert!(!text.contains("repeated failure"), "{what}: {text}");
    }

    /// What a readable landed config must still do: carry on, with a rating taken.
    fn assert_continues(what: &str, report: &drain::Report) {
        let text = display::drain(report);
        assert_ne!(report.stop, Stop::NeedsReinstall, "{what}: {text}");
        assert!(report.rating.is_some(), "{what}: rated: {text}");
        assert!(
            !report.notes.iter().any(|n| n.contains("Reinstall Athena")),
            "{what}: {:?}",
            report.notes
        );
        assert!(report.landed >= 1, "{what}: {text}");
    }

    /// Drains one path and checks the outcome. `error` is the read error the stubs report (the real steps
    /// read their own); None is a readable landed config.
    fn check_row(path: Path, before: Before, cause: &str, error: Option<&'static str>) {
        let what = format!("{path:?} after {before:?}, {cause}");
        match path {
            Path::Stub => {
                let stub = Stub {
                    items: vec!["a", "b"],
                    outcomes: passing(),
                    ratings: RefCell::new(vec![1, 1]),
                    config_unreadable_after_landing: error,
                    ..Stub::default()
                };
                let report = drain::drain(&stub, limits(9.0), &Quiet).unwrap();
                match error {
                    Some(error) => {
                        let rated = stub.log().iter().filter(|e| *e == "rate").count();
                        assert_reinstall(&what, &report, "a", error, rated);
                        assert_eq!(stub.log(), ["read a", "run a", "land a"], "{what}");
                    }
                    None => {
                        assert_eq!(report.landed, 2, "{what}");
                        assert!(report.rating.is_some(), "{what}");
                        assert_ne!(report.stop, Stop::NeedsReinstall, "{what}");
                    }
                }
            }
            Path::Shared(bound) => {
                let shared = seeded(before, error);
                let report = run_with(&shared, bound, 9.0);
                match error {
                    Some(error) => assert_reinstall(
                        &what,
                        &report,
                        "new",
                        error,
                        shared.rated_unreadable.load(Ordering::SeqCst),
                    ),
                    None => assert_continues(&what, &report),
                }
            }
            Path::Real => {
                let fx = Fixture::new();
                let scenario = rated_scenario();
                let athena = fx.athena(scenario.script());
                queue_steward_request(&athena, "Add a greeting to the README.");
                queue_steward_request(&athena, "Add a farewell to the README.");
                let current = test_config();
                let landed = match (error, cause) {
                    (None, _) => format!("{current}\n# a comment, which every build reads\n"),
                    (_, "an unknown key") => format!("brand_new_key = 1\n{current}"),
                    (_, "an unknown section") => {
                        format!("{current}\n[brand_new_section]\nnew_key = 1\n")
                    }
                    _ => current.replace("max_concurrency = 1", "max_concurrency = \"many\""),
                };
                assert_ne!(landed, current, "{what}: the landed config must differ");
                let lander = ConfigLander(landed);
                let steps = RealSteps {
                    athena: &athena,
                    ui: &Quiet,
                    page: &StubPage,
                    lander: &lander,
                };
                let report = drain::drain(&steps, work_everything(), &Quiet).unwrap();
                match error {
                    Some(_) => {
                        let item = report.jobs[0].item.clone();
                        // The error text is the running build's own; its field name is what to look for.
                        let field = match cause {
                            "an unknown key" => "brand_new_key",
                            "an unknown section" => "brand_new_section",
                            _ => "max_concurrency",
                        };
                        assert_reinstall(&what, &report, &item, field, 0);
                        assert_eq!(report.jobs.len(), 1, "{what}");
                        // The landed config really is one this build rejects.
                        assert!(
                            athena_core::capability::JobConfig::at(&fx.git, &fx.head()).is_err(),
                            "{what}"
                        );
                    }
                    None => assert_continues(&what, &report),
                }
            }
        }
    }

    #[test]
    fn every_landing_path_ends_in_reinstall_for_any_unreadable_config() {
        let paths = [Path::Stub, Path::Shared(1), Path::Shared(2), Path::Real];
        let befores = [
            Before::Nothing,
            Before::Environment,
            Before::Requested,
            Before::Rebuilt,
        ];
        let mut ran = 0;
        let mut skipped = Vec::new();
        for path in paths {
            for before in befores {
                if let Some(why) = cannot_seed(path, before) {
                    skipped.push((path, before, why));
                    continue;
                }
                for (cause, error) in BAD_CONFIGS {
                    check_row(path, before, cause, Some(error));
                    ran += 1;
                }
                // A readable landed config still carries on.
                check_row(path, before, "a readable config", None);
                ran += 1;
            }
        }
        // 4 paths with no earlier stop and the two-worker path with all four, 4 rows each; the rest are named.
        assert_eq!(ran, 7 * 4);
        assert_eq!(skipped.len(), 9, "{skipped:?}");
        assert!(
            skipped
                .iter()
                .all(|(p, b, _)| *b != Before::Nothing && *p != Path::Shared(2)),
            "{skipped:?}"
        );
    }

    #[test]
    fn two_code_landings_in_one_pass_end_with_the_installed_build_at_the_last_head() {
        // `a` lands a code change and the pass rebuilds. `b` lands another code change after that rebuild,
        // and its landing reports no build path, so only the installed build shows it is behind.
        let shared = Shared {
            items: vec!["a", "b"],
            plan: independent(&["a", "b"]),
            build_jobs: vec!["a"],
            hidden_code: vec!["b"],
            rebuild: true,
            wait_for: vec![("b", "rebuild")],
            run_ms: 5,
            ..Shared::default()
        };
        let report = run_with(&shared, 2, 9.0);
        let log = shared.log();
        assert_eq!(report.stop, Stop::Rebuilt, "{log:?}");
        assert!(report.restart.is_some(), "{log:?}");
        assert!(
            shared.position("land a") < shared.position("rebuild")
                && shared.position("rebuild") < shared.position("land b"),
            "{log:?}"
        );
        assert_eq!(log.iter().filter(|e| *e == "rebuild").count(), 2, "{log:?}");
        assert_eq!(shared.head.load(Ordering::SeqCst), 2);
        assert_eq!(
            shared.built.load(Ordering::SeqCst),
            2,
            "the build installed at the restart is the last landed head: {log:?}"
        );
        assert_eq!(shared.build_stale(), None);
    }

    #[test]
    fn a_rebuild_after_the_unreadable_landing_restarts_and_leaves_another_workers_stop_alone() {
        for bound in [1, 2] {
            // The landing that made the config unreadable also changed Athena's code, and the rebuild that
            // follows installs a build that reads it: no reinstall advice, the pass restarts.
            let shared = Shared {
                items: vec!["new"],
                plan: independent(&["new"]),
                unreadable_for: vec!["new"],
                build_jobs: vec!["new"],
                rebuild: true,
                run_ms: 5,
                ..Shared::default()
            };
            let report = run_with(&shared, bound, 9.0);
            let text = display::drain(&report);
            assert_eq!(report.stop, Stop::Rebuilt, "bound {bound}: {text}");
            assert!(report.restart.is_some(), "bound {bound}: {text}");
            assert!(!text.contains("Reinstall Athena"), "bound {bound}: {text}");
            assert_eq!(shared.rated_unreadable.load(Ordering::SeqCst), 0);
        }
        // Another worker's earlier reason stands: the item `bad` failed twice on an expired login, and
        // nothing restarts.
        let shared = Shared {
            items: vec!["bad", "new"],
            plan: independent(&["bad", "new"]),
            failing: vec!["bad"],
            failing_reason: LOGIN_EXPIRED,
            unreadable_for: vec!["new"],
            build_jobs: vec!["new"],
            rebuild: true,
            wait_for: vec![("new", "end bad-retry")],
            run_ms: 5,
            ..Shared::default()
        };
        let report = run_with(&shared, 2, 9.0);
        let text = display::drain(&report);
        assert_eq!(report.stop, Stop::Environment, "{text}");
        assert!(report.restart.is_none(), "{text}");
        assert!(!text.contains("Reinstall Athena"), "{text}");
    }
}

#[test]
fn unreadable_at_reports_what_the_running_schema_rejects() {
    let fx = Fixture::new();
    let current = test_config();
    let readable = |fx: &Fixture| {
        assert_eq!(
            athena_core::capability::JobConfig::unreadable_at(&fx.git, &fx.head()),
            None
        );
    };
    readable(&fx);
    let bad = [
        ("brand_new_key", format!("brand_new_key = 1\n{current}")),
        (
            "brand_new_section",
            format!("{current}\n[brand_new_section]\nnew_key = 1\n"),
        ),
        (
            "max_concurrency",
            current.replace("max_concurrency = 1", "max_concurrency = \"many\""),
        ),
    ];
    for (field, config) in bad {
        commit_config(&fx, &config);
        let why = athena_core::capability::JobConfig::unreadable_at(&fx.git, &fx.head())
            .unwrap_or_else(|| panic!("{field} must be unreadable"));
        assert!(why.contains(field), "{why}");
        commit_config(&fx, &current);
        readable(&fx);
    }
}

// ---------------------------------------------------------------------------------------------------------
// Checks run again after a rebase only when it touched what the candidate changed (async-drain.md section 6,
// decision D145, build job 7)

mod rebase_recheck {
    use super::*;
    use std::collections::{HashMap, VecDeque};
    use std::sync::Mutex;
    use std::time::Duration;

    /// The rule line the summary prints after the share.
    const RULE: &str = "measured by candidate paths and any Cargo.toml or Cargo.lock";

    /// A stub world that answers `Steps::rebase` and `Steps::rerun_checks` from scripts, per job; a job with
    /// nothing scripted is not rebased (`Unchanged`) and its checks pass. Each read costs 0.1, each run 0.5
    /// and each rating 0.2; their caps are 0.2, 1.0 and 0.3. Every call is logged.
    #[derive(Default)]
    struct Rebasing {
        items: Vec<&'static str>,
        plan: Vec<PlanEntry>,
        rebases: Mutex<HashMap<String, VecDeque<drain::Rebased>>>,
        checks: Mutex<HashMap<String, VecDeque<Check>>>,
        /// The answers of the update step per job; a job with none is not asked about in the log and is
        /// current.
        updates: Mutex<HashMap<String, VecDeque<drain::Updated>>>,
        /// What `rerun_cap` answers.
        cap: f64,
        /// Runs of these jobs take longer, so they pass after the others.
        slow: Vec<&'static str>,
        /// How long a read takes, in milliseconds, so that jobs started together hold their caps together.
        read_ms: u64,
        log: Mutex<Vec<String>>,
    }

    impl Rebasing {
        fn with(items: &[&'static str]) -> Rebasing {
            Rebasing {
                items: items.to_vec(),
                plan: items
                    .iter()
                    .map(|id| planned(id, Ladder::Implementation, &[&format!("src/{id}.rs")], &[]))
                    .collect(),
                ..Rebasing::default()
            }
        }

        /// The next `rebase` of `job` moved the branch: the candidate changed `candidate`, the rebase `touched`.
        fn moves(self, job: &str, candidate: &[&str], touched: &[&str]) -> Rebasing {
            self.rebases
                .lock()
                .unwrap()
                .entry(job.to_string())
                .or_default()
                .push_back(drain::Rebased::Moved {
                    candidate: candidate.iter().map(|p| p.to_string()).collect(),
                    touched: touched.iter().map(|p| p.to_string()).collect(),
                });
            self
        }

        /// The next `update_branch` of `job` gives this answer.
        fn updated(self, job: &str, answer: drain::Updated) -> Rebasing {
            self.updates
                .lock()
                .unwrap()
                .entry(job.to_string())
                .or_default()
                .push_back(answer);
            self
        }

        /// The next `rerun_checks` of `job` gives this result.
        fn checks(self, job: &str, check: Check) -> Rebasing {
            self.checks
                .lock()
                .unwrap()
                .entry(job.to_string())
                .or_default()
                .push_back(check);
            self
        }

        fn log(&self) -> Vec<String> {
            self.log.lock().unwrap().clone()
        }

        fn position(&self, entry: &str) -> usize {
            self.log()
                .iter()
                .position(|e| e == entry)
                .unwrap_or_else(|| panic!("{entry} is not in {:?}", self.log()))
        }

        fn count(&self, entry: &str) -> usize {
            self.log().iter().filter(|e| *e == entry).count()
        }

        fn reruns(&self) -> Vec<String> {
            self.log()
                .into_iter()
                .filter(|e| e.starts_with("rerun "))
                .collect()
        }
    }

    impl Steps for Rebasing {
        fn caps(&self) -> anyhow::Result<Caps> {
            Ok(Caps {
                read: 0.2,
                run: 1.0,
                rate: 0.3,
            })
        }
        fn queue(&self) -> anyhow::Result<QueueView> {
            Ok(QueueView {
                items: self
                    .items
                    .iter()
                    .map(|j| Item::queued(j, &format!("title of {j}")))
                    .collect(),
                plan: self.plan.clone(),
                ..QueueView::default()
            })
        }
        fn previous_rating(&self) -> Option<u8> {
            None
        }
        fn approve(&self, _: &str) -> Approval {
            Approval::default()
        }
        fn read(&self, what: ReadOf<'_>) -> Read {
            let job = match what {
                ReadOf::Queued(j) => j.to_string(),
                ReadOf::Retry(j) => format!("{j}-retry"),
            };
            std::thread::sleep(Duration::from_millis(self.read_ms));
            Read {
                job: Some(job),
                cost: 0.1,
                runnable: true,
                error: None,
                held: false,
            }
        }
        fn run(&self, job: &str) -> Run {
            if self.slow.contains(&job) {
                std::thread::sleep(Duration::from_millis(100));
            }
            self.log.lock().unwrap().push(format!("run {job}"));
            Run {
                outcome: Some(OutcomeState::Landed),
                reason: String::new(),
                cost: 0.5,
                ..Run::default()
            }
        }
        fn update_branch(&self, job: &str) -> drain::Updated {
            let answer = self
                .updates
                .lock()
                .unwrap()
                .get_mut(job)
                .and_then(VecDeque::pop_front);
            let Some(answer) = answer else {
                return drain::Updated::Current;
            };
            self.log.lock().unwrap().push(format!("update {job}"));
            answer
        }
        fn rebase(&self, job: &str) -> drain::Rebased {
            self.log.lock().unwrap().push(format!("rebase {job}"));
            self.rebases
                .lock()
                .unwrap()
                .get_mut(job)
                .and_then(VecDeque::pop_front)
                .unwrap_or(drain::Rebased::Unchanged)
        }
        fn rerun_checks(&self, job: &str) -> Check {
            self.log.lock().unwrap().push(format!("rerun {job}"));
            self.checks
                .lock()
                .unwrap()
                .get_mut(job)
                .and_then(VecDeque::pop_front)
                .unwrap_or_else(|| Check::pass("checks pass again"))
        }
        fn rerun_cap(&self) -> f64 {
            self.cap
        }
        fn land(&self, job: &str) -> Landing {
            self.log.lock().unwrap().push(format!("land {job}"));
            Landing::Landed {
                changed: vec!["README.md".into()],
            }
        }
        fn check_page(&self) -> Check {
            Check::pass("stub")
        }
        fn check_cap(&self) -> f64 {
            0.0
        }
        fn rate(&self) -> Rate {
            Rate {
                rating: Some(2),
                cost: 0.2,
                error: None,
            }
        }
    }

    fn share_line(report: &drain::Report) -> Vec<&String> {
        report
            .notes
            .iter()
            .filter(|n| n.starts_with("rebases:"))
            .collect()
    }

    fn landing_of<'a>(report: &'a drain::Report, item: &str) -> &'a str {
        report
            .jobs
            .iter()
            .find(|j| j.item == item)
            .map(|j| j.landing.as_str())
            .unwrap_or_else(|| panic!("no job line for {item}: {:?}", report.jobs))
    }

    fn moved(candidate: &[&str], touched: &[&str]) -> drain::Updated {
        drain::Updated::Moved {
            candidate: candidate.iter().map(|p| p.to_string()).collect(),
            touched: touched.iter().map(|p| p.to_string()).collect(),
        }
    }

    #[test]
    fn an_update_that_touched_a_candidate_path_runs_the_checks_again_after_it_and_before_landing() {
        let steps = Rebasing::with(&["a"]).updated("a", moved(&["src/a.rs"], &["src/a.rs"]));
        let report = drain::drain(&steps, limits(9.0), &Quiet).unwrap();
        assert_eq!(
            steps.log(),
            ["run a", "update a", "rebase a", "rerun a", "land a"],
            "the update, then the re-check, then the landing"
        );
        assert_eq!(report.landed, 1);
        assert_eq!(
            report.rebases,
            drain::RebaseTally {
                total: 1,
                rechecked: 1
            }
        );
    }

    #[test]
    fn an_update_that_touched_no_candidate_path_lands_with_no_checks_run_again() {
        let steps = Rebasing::with(&["a"]).updated("a", moved(&["src/a.rs"], &["docs/other.md"]));
        let report = drain::drain(&steps, limits(9.0), &Quiet).unwrap();
        assert_eq!(steps.log(), ["run a", "update a", "rebase a", "land a"]);
        assert_eq!(report.landed, 1);
        assert_eq!(
            report.rebases,
            drain::RebaseTally {
                total: 1,
                rechecked: 0
            }
        );
    }

    #[test]
    fn an_update_re_checks_a_job_already_owing_from_a_rebase() {
        // The rebase owed a re-check that failed; the landing retry updates the branch again and the job is
        // checked again after it, before any landing.
        let steps = Rebasing::with(&["a"])
            .moves("a", &["src/a.rs"], &["src/a.rs"])
            .checks("a", Check::fail("a test broke"))
            .updated("a", drain::Updated::Current)
            .updated("a", moved(&["src/a.rs"], &["docs/other.md"]));
        let report = drain::drain(&steps, limits(9.0), &Quiet).unwrap();
        let log = steps.log();
        assert_eq!(report.landed, 1, "{log:?}");
        // The second attempt's update came before its re-check, and the landing came last.
        let second_update = log.iter().rposition(|e| e == "update a").unwrap();
        let last_rerun = log.iter().rposition(|e| e == "rerun a").unwrap();
        assert!(second_update < last_rerun, "{log:?}");
        assert_eq!(log.last().unwrap(), "land a");
        assert_eq!(steps.count("land a"), 1, "{log:?}");
    }

    #[test]
    fn an_update_whose_re_check_fails_is_not_landed() {
        let steps = Rebasing::with(&["a"])
            .updated("a", moved(&["src/a.rs"], &["src/a.rs"]))
            .checks("a", Check::fail("tests red"))
            .checks("a", Check::fail("tests red"));
        let report = drain::drain(&steps, limits(9.0), &Quiet).unwrap();
        assert_eq!(steps.count("land a"), 0, "{:?}", steps.log());
        assert!(steps.count("rerun a") >= 1, "{:?}", steps.log());
        assert_eq!(report.landed, 0);
        assert!(
            landing_of(&report, "a").starts_with("not landed: checks failed after rebase"),
            "{:?}",
            report.jobs
        );
    }

    #[test]
    fn an_update_the_host_refuses_ends_the_attempt_before_any_re_check_or_landing() {
        let steps = Rebasing::with(&["a"])
            .updated("a", drain::Updated::Refused("403 no access".into()))
            .updated("a", drain::Updated::Refused("403 no access".into()));
        let report = drain::drain(&steps, limits(9.0), &Quiet).unwrap();
        assert_eq!(steps.count("land a"), 0, "{:?}", steps.log());
        assert_eq!(steps.count("rerun a"), 0, "{:?}", steps.log());
        assert_eq!(steps.count("rebase a"), 0, "{:?}", steps.log());
        assert_eq!(report.landed, 0);
        assert_eq!(report.stop, Stop::QueueEmpty);
        assert!(
            landing_of(&report, "a")
                .starts_with("not landed: the pull request's branch could not be updated: 403"),
            "{:?}",
            report.jobs
        );
    }

    #[test]
    fn a_rebase_that_touched_a_candidate_path_runs_the_checks_again_before_landing() {
        let steps = Rebasing::with(&["a"]).moves("a", &["src/a.rs"], &["src/a.rs"]);
        let report = drain::drain_concurrent(&steps, limits(9.0), &Quiet, 1).unwrap();
        assert_eq!(
            steps.log(),
            ["run a", "rebase a", "rerun a", "land a"],
            "the checks run again after the rebase and before the landing"
        );
        assert_eq!(report.landed, 1);
        assert_eq!(report.stop, Stop::QueueEmpty);
        assert_eq!(
            report.rebases,
            drain::RebaseTally {
                total: 1,
                rechecked: 1
            }
        );
    }

    #[test]
    fn the_same_rule_holds_through_the_one_job_at_a_time_entry_point() {
        // A manifest of another crate is not a candidate path, but it can break the candidate.
        let steps = Rebasing::with(&["a"]).moves("a", &["src/a.rs"], &["crates/x/Cargo.toml"]);
        let report = drain::drain(&steps, limits(9.0), &Quiet).unwrap();
        assert_eq!(steps.log(), ["run a", "rebase a", "rerun a", "land a"]);
        assert_eq!(report.landed, 1);
        assert_eq!(report.rebases.rechecked, 1);
    }

    #[test]
    fn a_rebase_that_touched_no_candidate_path_lands_with_no_checks_run_again() {
        let steps = Rebasing::with(&["a"]).moves("a", &["src/a.rs"], &["docs/other.md"]);
        let report = drain::drain_concurrent(&steps, limits(9.0), &Quiet, 1).unwrap();
        assert_eq!(steps.log(), ["run a", "rebase a", "land a"]);
        assert_eq!(report.landed, 1);
        assert_eq!(
            report.rebases,
            drain::RebaseTally {
                total: 1,
                rechecked: 0
            }
        );
    }

    #[test]
    fn the_summary_reports_the_share_of_rebases_that_needed_a_re_check() {
        // a: the rebase touched only another file. b: the rebase touched b's own file.
        let steps = Rebasing::with(&["a", "b"])
            .moves("a", &["src/a.rs"], &["docs/other.md"])
            .moves("b", &["src/b.rs"], &["src/b.rs"]);
        let report = drain::drain_concurrent(&steps, limits(9.0), &Quiet, 1).unwrap();
        assert_eq!(report.landed, 2);
        assert_eq!(steps.reruns(), ["rerun b"], "{:?}", steps.log());
        assert!(steps.position("rerun b") < steps.position("land b"));
        assert_eq!(
            report.rebases,
            drain::RebaseTally {
                total: 2,
                rechecked: 1
            }
        );
        let expected = format!("rebases: 1 of 2 needed a re-check ({RULE})");
        assert_eq!(share_line(&report), [&expected], "{:?}", report.notes);
        let text = display::drain(&report);
        assert!(
            text.lines().any(|l| l.ends_with(&expected)),
            "the summary shows the share: {text}"
        );
    }

    #[test]
    fn a_drain_with_no_rebase_reports_no_share() {
        let steps = Rebasing::with(&["a", "b"]);
        let report = drain::drain_concurrent(&steps, limits(9.0), &Quiet, 1).unwrap();
        assert_eq!(report.landed, 2);
        assert_eq!(report.rebases, drain::RebaseTally::default());
        assert!(share_line(&report).is_empty(), "{:?}", report.notes);
        assert_eq!(steps.count("rerun a") + steps.count("rerun b"), 0);
    }

    #[test]
    fn a_failed_re_check_is_still_owed_when_the_landing_is_tried_again() {
        // The first rebase moved the branch; the retry finds it current, so `rebase` answers Unchanged. The
        // job still must not land on checks that failed.
        let steps = Rebasing::with(&["a"])
            .moves("a", &["src/a.rs"], &["src/a.rs"])
            .checks("a", Check::fail("a test broke"))
            .checks("a", Check::fail("a test broke again"));
        let report = drain::drain_concurrent(&steps, limits(9.0), &Quiet, 1).unwrap();
        assert_eq!(steps.count("land a"), 0, "{:?}", steps.log());
        assert_eq!(steps.count("rerun a"), 2, "{:?}", steps.log());
        assert_eq!(report.landed, 0);
        // The item is passed over after its second failed landing; nothing else is queued.
        assert_eq!(report.stop, Stop::QueueEmpty);
        assert!(
            landing_of(&report, "a").starts_with("not landed: checks failed after rebase"),
            "{:?}",
            report.jobs
        );
        assert!(landing_of(&report, "a").contains("a test broke again"));
        // One rebase moved the branch, however many times the landing was tried.
        assert_eq!(
            report.rebases,
            drain::RebaseTally {
                total: 1,
                rechecked: 1
            }
        );
    }

    #[test]
    fn a_re_check_that_fails_and_then_passes_lands_after_it_passes() {
        let steps = Rebasing::with(&["a"])
            .moves("a", &["src/a.rs"], &["src/a.rs"])
            .checks("a", Check::fail("a test broke"))
            .checks("a", Check::pass("fixed by the retry"));
        let report = drain::drain_concurrent(&steps, limits(9.0), &Quiet, 1).unwrap();
        assert_eq!(
            steps.log(),
            [
                "run a", "rebase a", "rerun a", "rebase a", "rerun a", "land a"
            ]
        );
        assert_eq!(report.landed, 1);
        assert_eq!(report.stop, Stop::QueueEmpty);
        assert_eq!(landing_of(&report, "a"), "landed");
        assert_eq!(report.rebases.total, 1);
    }

    #[test]
    fn a_re_check_that_does_not_fit_the_budget_is_not_run_and_ends_the_run_for_the_budget() {
        let steps = Rebasing {
            cap: 5.0,
            ..Rebasing::with(&["a"])
        }
        .moves("a", &["src/a.rs"], &["src/a.rs"]);
        let lines = Lines::default();
        // The read (0.1) and the run (0.5) spend 0.6, the whole budget, before the re-check is due.
        let report = drain::drain_concurrent(&steps, limits(0.6), &lines, 1).unwrap();
        assert_eq!(
            steps.log(),
            ["run a", "rebase a"],
            "no re-check and no landing"
        );
        assert_eq!(report.landed, 0);
        assert_eq!(report.stop, Stop::BudgetSpent);
        let why = "the re-check after the rebase does not fit the budget";
        assert!(landing_of(&report, "a").contains(why), "{:?}", report.jobs);
        let said = lines_of(&lines);
        assert!(
            said.iter()
                .any(|l| l.starts_with("plan       a passed over:") && l.contains(why)),
            "{said:#?}"
        );
        assert!(report.spent_usd <= 0.6 + 1e-9, "{}", report.spent_usd);
    }

    #[test]
    fn a_re_check_waits_for_the_run_beside_it_and_then_runs() {
        // a and b run side by side; b's run is slow and holds 1.0. When a is landing, 0.7 is spent, so the
        // re-check's 1.5 does not fit beside b's hold (3.2 > 3.0) but fits alone (2.2). It waits for b.
        let steps = Rebasing {
            cap: 1.5,
            slow: vec!["b"],
            read_ms: 50,
            ..Rebasing::with(&["a", "b"])
        }
        .moves("a", &["src/a.rs"], &["src/a.rs"]);
        let report = drain::drain_concurrent(&steps, limits(3.0), &Quiet, 2).unwrap();
        assert_eq!(report.stop, Stop::QueueEmpty, "{:?}", steps.log());
        assert_eq!(report.landed, 2, "{:?}", steps.log());
        assert_eq!(steps.reruns(), ["rerun a"], "{:?}", steps.log());
        assert!(
            steps.position("run b") < steps.position("rerun a"),
            "{:?}",
            steps.log()
        );
    }

    #[test]
    fn a_re_check_costs_money_that_is_added_to_the_spend() {
        let steps = Rebasing {
            cap: 0.5,
            ..Rebasing::with(&["a"])
        }
        .moves("a", &["src/a.rs"], &["src/a.rs"])
        .checks("a", Check::pass("ok").costing(0.4));
        let report = drain::drain_concurrent(&steps, limits(9.0), &Quiet, 1).unwrap();
        assert_eq!(report.landed, 1);
        // read 0.1 + run 0.5 + re-check 0.4 + rating 0.2
        assert!(
            (report.spent_usd - 1.2).abs() < 1e-9,
            "{}",
            report.spent_usd
        );
    }

    #[test]
    fn with_two_workers_the_second_job_of_a_group_still_lands_after_the_first() {
        // a and b are one group (disjoint paths) and run side by side. b is rebased onto a's landing, but
        // that touched nothing b changed, so b lands as before, with no checks run again.
        let steps = Rebasing {
            slow: vec!["b"],
            ..Rebasing::with(&["a", "b"])
        }
        .moves("b", &["src/b.rs"], &["src/a.rs"]);
        let report = drain::drain_concurrent(&steps, limits(9.0), &Quiet, 2).unwrap();
        assert_eq!(report.plan_groups, [["a", "b"]]);
        assert_eq!(report.landed, 2);
        assert_eq!(report.stop, Stop::QueueEmpty);
        assert!(steps.position("land a") < steps.position("land b"));
        assert_eq!(steps.reruns().len(), 0, "{:?}", steps.log());
        assert_eq!(
            report.rebases,
            drain::RebaseTally {
                total: 1,
                rechecked: 0
            }
        );
    }
}

// ---------------------------------------------------------------------------------------------------------
// Per-job worktree and build directory, and the disk bound on how many jobs start (async-drain.md section 5)

/// What a producer saw of its own worktree and build directory the moment it started.
#[derive(Debug, Clone)]
struct Start {
    workdir: std::path::PathBuf,
    target: Option<std::path::PathBuf>,
    has_git: bool,
    /// Entries in the build directory; `None` when it does not exist yet.
    target_entries: Option<usize>,
    stale_in_work: bool,
    stale_in_target: bool,
}

/// One job run through `Athena::go` with a producer that reports where it started.
struct OwnRun {
    athena: Athena,
    job: athena_data::JobId,
    result: anyhow::Result<GoResult>,
    starts: Arc<std::sync::Mutex<Vec<Start>>>,
}

/// Reads and runs one job. `stale` plants a leftover worktree and build directory first, as a killed run
/// leaves them. `break_repo` makes the producer delete its own `.git`, so a later step of the run fails with
/// an error instead of closing the job.
fn run_watched(fx: &Fixture, scenario: Scenario, stale: bool, break_repo: bool) -> OwnRun {
    let inner = scenario.script();
    let starts: Arc<std::sync::Mutex<Vec<Start>>> = Arc::default();
    let seen = starts.clone();
    let script: Script = Box::new(move |spec| {
        if spec.role == Role::Producer {
            let target = spec
                .env
                .get("CARGO_TARGET_DIR")
                .map(std::path::PathBuf::from);
            seen.lock().unwrap().push(Start {
                workdir: spec.workdir.clone(),
                has_git: spec.workdir.join(".git").exists(),
                target_entries: target
                    .as_ref()
                    .and_then(|t| std::fs::read_dir(t).ok())
                    .map(|entries| entries.count()),
                stale_in_work: spec.workdir.join("stale").exists(),
                stale_in_target: target.as_ref().is_some_and(|t| t.join("stale").exists()),
                target,
            });
            if break_repo {
                std::fs::remove_dir_all(spec.workdir.join(".git")).unwrap();
            }
        }
        inner(spec)
    });
    let athena = fx.athena(script);
    let proposal = athena.ask("add a greeting to the readme", &Quiet).unwrap();
    let job = proposal.job;
    if stale {
        for dir in [athena.state.work_dir(&job), athena.state.produce_dir(&job)] {
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("stale"), b"left by an earlier run").unwrap();
        }
    }
    let result = athena.go(job.as_str(), AcceptedBy::User, &Quiet);
    OwnRun {
        athena,
        job,
        result,
        starts,
    }
}

impl OwnRun {
    fn finished(&self) -> &athena_core::run::Finished {
        match self.result.as_ref().expect("the job ran to an end") {
            GoResult::Finished(finished) => finished.as_ref(),
            GoResult::Reread(_) => panic!("expected the job to finish"),
        }
    }

    /// Every producer started in its own repository, with its own empty build directory, both under this
    /// job's directory, and saw nothing a past run left.
    fn assert_isolated_start(&self) {
        let state = &self.athena.state;
        let starts = self.starts.lock().unwrap();
        assert!(!starts.is_empty(), "the producer ran");
        for start in starts.iter() {
            assert_eq!(start.workdir, state.work_dir(&self.job));
            assert!(start.has_git, "the worktree is a repository: {start:?}");
            assert_eq!(
                start.target.as_deref(),
                Some(state.produce_dir(&self.job).as_path())
            );
            assert_ne!(start.target.as_deref(), Some(start.workdir.as_path()));
            assert!(start.workdir.starts_with(state.job_dir(&self.job)));
            assert!(
                start
                    .target
                    .as_ref()
                    .unwrap()
                    .starts_with(state.job_dir(&self.job))
            );
            assert!(matches!(start.target_entries, None | Some(0)), "{start:?}");
            assert!(!start.stale_in_work && !start.stale_in_target, "{start:?}");
        }
    }

    /// After the run neither the worktree nor the build directory is left.
    fn assert_both_gone(&self) {
        let state = &self.athena.state;
        assert!(!state.work_dir(&self.job).exists(), "worktree left behind");
        assert!(
            !state.produce_dir(&self.job).exists(),
            "build directory left behind"
        );
    }
}

#[test]
fn per_job_worktree_a_landed_job_runs_in_its_own_worktree_and_build_directory_and_leaves_neither() {
    let fx = Fixture::new();
    let run = run_watched(&fx, Scenario::default(), false, false);
    assert_eq!(
        run.finished().state,
        OutcomeState::Landed,
        "{}",
        run.finished().reason
    );
    run.assert_isolated_start();
    run.assert_both_gone();
}

#[test]
fn per_job_worktree_a_rejected_job_leaves_neither_directory() {
    // A check that passes on the base and fails on the candidate: the job is rejected, and the producer's
    // build directory is kept for a send-back while the checks run.
    let config =
        config_with_change_checks(&[("no-greeting", &["sh", "-c", "! grep -q Hello README.md"])]);
    let fx = Fixture::with_config(&config);
    let run = run_watched(&fx, Scenario::default(), false, false);
    assert_eq!(
        run.finished().state,
        OutcomeState::Rejected,
        "{}",
        run.finished().reason
    );
    run.assert_isolated_start();
    run.assert_both_gone();
}

// ---------------------------------------------------------------------------------------------------------
// A line with two attempts that did not land is held, through the real drain on real records. Only the lander
// and the fake agent are doubled: the hold reads the jobs' records and their pull-request link files.

mod line_hold {
    use super::*;
    use athena_core::pr::{LinkState, PrLink, store_link};
    use std::collections::VecDeque;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};

    pub(super) const WORDS: &str = "Add a greeting to the README.";

    /// A land step that answers from a script (not landed when the script runs out) and leaves the pull-request
    /// link a real landing leaves: open when the host did not take the job, landed when it did. It counts
    /// nothing about lines; the hold is computed by the production code from the files it writes.
    struct ScriptedLander {
        answers: Mutex<VecDeque<bool>>,
        asked: Mutex<Vec<String>>,
    }

    impl ScriptedLander {
        fn new(answers: &[bool]) -> ScriptedLander {
            ScriptedLander {
                answers: Mutex::new(answers.iter().copied().collect()),
                asked: Mutex::new(Vec::new()),
            }
        }

        fn calls(&self) -> usize {
            self.asked.lock().unwrap().len()
        }
    }

    impl Lander for ScriptedLander {
        fn land(&self, athena: &Athena, job: &str, _: &dyn athena_core::Ui) -> Landing {
            let landed = self.answers.lock().unwrap().pop_front().unwrap_or(false);
            let number = {
                let mut asked = self.asked.lock().unwrap();
                asked.push(job.to_string());
                100 + asked.len() as u64
            };
            let id = athena_data::JobId::parse(job).unwrap();
            let link = PrLink {
                pr_number: number,
                host: "github.com".into(),
                repository: "example/project".into(),
                head: "a".repeat(40),
                job: job.to_string(),
                state: if landed {
                    LinkState::Landed
                } else {
                    LinkState::Open
                },
                merged_commit: None,
                base_jobs: Vec::new(),
            };
            store_link(&athena.state, &id, &link).unwrap();
            if landed {
                Landing::Landed {
                    changed: Vec::new(),
                }
            } else {
                Landing::NotLanded("another landing changed the same lines".into())
            }
        }
    }

    /// The script with each producer run writing its own README text and changelog line, so every job has a
    /// diff of its own and passes verification instead of ending as a no-op.
    pub(super) fn numbered(inner: Script) -> Script {
        let runs = AtomicUsize::new(0);
        Box::new(move |spec| {
            let mut turn = inner(spec);
            if spec.role == Role::Producer {
                let n = runs.fetch_add(1, Ordering::SeqCst);
                for (path, text) in turn.edits.iter_mut() {
                    if path == "README.md" {
                        *text = Some(format!("# Demo\n\nHello, reader {n}.\n"));
                    } else if path == "CHANGELOG.md" {
                        let mut base = std::fs::read_to_string(spec.workdir.join("CHANGELOG.md"))
                            .unwrap_or_default();
                        if !base.is_empty() && !base.ends_with('\n') {
                            base.push('\n');
                        }
                        *text = Some(format!("{base}- Entry {n}.\n"));
                    }
                }
            }
            turn
        })
    }

    /// A UI that keeps every line.
    #[derive(Default)]
    pub(super) struct Lines(Mutex<Vec<String>>);

    impl Lines {
        pub(super) fn all(&self) -> Vec<String> {
            self.0.lock().unwrap().clone()
        }

        /// The "passed over" line of `item`, if one was printed.
        pub(super) fn passed_over(&self, item: &str) -> Option<String> {
            let start = format!("plan       {item} passed over: ");
            self.all().into_iter().find(|l| l.starts_with(&start))
        }
    }

    impl athena_core::Ui for Lines {
        fn line(&self, text: &str) {
            self.0.lock().unwrap().push(text.to_string());
        }
    }

    fn producer_runs(invocations: &Arc<Mutex<Vec<Role>>>) -> usize {
        invocations
            .lock()
            .unwrap()
            .iter()
            .filter(|r| **r == Role::Producer)
            .count()
    }

    #[test]
    fn a_line_with_two_attempts_that_did_not_land_is_held_and_not_retried() {
        let fx = Fixture::new();
        let scenario = Scenario::default();
        let invocations = scenario.invocations.clone();
        let athena = fx.athena(numbered(scenario.script()));
        // Three requests with the same words: one line. A and C are worked; D is queued behind them.
        let ids: Vec<String> = (0..3)
            .map(|_| queue_steward_request(&athena, WORDS))
            .collect();
        let lander = ScriptedLander::new(&[]);
        let ui = Lines::default();
        let steps = RealSteps {
            athena: &athena,
            ui: &ui,
            page: &StubPage,
            lander: &lander,
        };
        assert_eq!(
            steps.queue().unwrap().items.len(),
            3,
            "the queue holds the three requests as three items"
        );

        let report = drain::drain(&steps, work_everything(), &ui).unwrap();
        let shown = || format!("{}\n{}", display::drain(&report), ui.all().join("\n"));

        // A: its job passed, the lander said no twice (the free landing retry), and the line has one attempt
        // that did not land, so it is failed twice. C joins A's line: its landing fails twice and now the
        // line has two, so C is stopped: nothing is retried or closed while the host may take the pull
        // requests. D is never started.
        assert_eq!(report.stop, Stop::QueueEmpty, "{}", shown());
        assert_eq!(report.landed, 0);
        assert_eq!(lander.calls(), 4, "A and C asked twice each: {}", shown());
        assert_eq!(producer_runs(&invocations), 2, "no producer for D");
        let a = ui.passed_over(&ids[0]).expect("A is passed over");
        assert!(a.contains("failed twice"), "{a}");
        for held in [&ids[1], &ids[2]] {
            let line = ui.passed_over(held).expect("the item is passed over");
            assert!(
                line.contains("nothing is retried or closed") && !line.contains("failed twice"),
                "{line}"
            );
        }
        assert!(
            report.jobs.iter().all(|j| j.item != ids[2]),
            "D was never started: {:?}",
            report.jobs
        );
        let records = Records::load(&fx.git, &fx.head()).unwrap();
        assert!(
            records.jobs[&ids[2]].job.is_none(),
            "D was never dispatched"
        );

        // The plan lists D as held, with the reason, and orders nothing.
        let planned = drain::plan(&steps, 10.0, &Quiet).unwrap();
        let refusal = planned
            .plan
            .refused
            .iter()
            .find(|r| r.id == ids[2])
            .unwrap_or_else(|| panic!("D is held: {:?}", planned.plan.refused));
        assert!(
            refusal.reason.contains("nothing is retried or closed"),
            "{}",
            refusal.reason
        );
        assert!(!planned.plan.order.contains(&ids[2]), "{:?}", planned.plan);
    }

    #[test]
    fn a_line_that_was_rejected_once_and_not_landed_once_is_held() {
        let fx = Fixture::new();
        let mut first = Scenario::default();
        first.verdict = rejecting_verdict();
        let athena = fx.athena(numbered(phased(first, Scenario::default())));
        let item = queue_steward_request(&athena, WORDS);
        let lander = ScriptedLander::new(&[]);
        let ui = Lines::default();
        let steps = RealSteps {
            athena: &athena,
            ui: &ui,
            page: &StubPage,
            lander: &lander,
        };
        let report = drain::drain(&steps, work_everything(), &ui).unwrap();
        // The first job was rejected; the retry passed but the host did not take it: two attempts.
        assert_eq!(report.landed, 0);
        assert_eq!(lander.calls(), 1, "no landing retry for a held line");
        let line = ui.passed_over(&item).expect("the item is passed over");
        assert!(
            line.contains("nothing is retried or closed") && line.contains("#101"),
            "{line}"
        );
        assert_eq!(report.stop, Stop::QueueEmpty);
    }

    #[test]
    fn a_line_with_one_failed_attempt_is_still_retried() {
        let fx = Fixture::new();
        let mut first = Scenario::default();
        first.verdict = rejecting_verdict();
        let athena = fx.athena(phased(first, Scenario::default()));
        let item = queue_steward_request(&athena, WORDS);
        let lander = RecordingLander::default();
        let ui = Lines::default();
        let steps = RealSteps {
            athena: &athena,
            ui: &ui,
            page: &StubPage,
            lander: &lander,
        };
        let report = drain::drain(&steps, work_everything(), &ui).unwrap();
        assert_eq!(report.landed, 1, "{}", display::drain(&report));
        let jobs: Vec<&drain::JobLine> = report.jobs.iter().filter(|j| j.item == item).collect();
        assert_eq!(jobs.len(), 2, "the rejected job and its retry: {jobs:?}");
        assert_eq!(jobs[0].outcome, "rejected");
        assert_eq!(jobs[1].outcome, "passed");
        assert!(
            ui.all()
                .iter()
                .all(|l| !l.contains("nothing is retried or closed")),
            "{:?}",
            ui.all()
        );
    }

    #[test]
    fn an_items_own_blocked_landing_still_gets_its_free_retry_when_the_line_is_at_the_hold() {
        let fx = Fixture::new();
        let athena = fx.athena(numbered(Scenario::default().script()));
        let ids: Vec<String> = (0..2)
            .map(|_| queue_steward_request(&athena, WORDS))
            .collect();
        // A: not landed, not landed. B: not landed (the line now has two attempts that did not land), then the
        // free landing retry lands it.
        let lander = ScriptedLander::new(&[false, false, false, true]);
        let ui = Lines::default();
        let steps = RealSteps {
            athena: &athena,
            ui: &ui,
            page: &StubPage,
            lander: &lander,
        };
        let report = drain::drain(&steps, work_everything(), &ui).unwrap();
        let shown = || format!("{}\n{}", display::drain(&report), ui.all().join("\n"));
        assert_eq!(lander.calls(), 4, "{}", shown());
        assert_eq!(report.landed, 1, "{}", shown());
        assert!(
            ui.all()
                .iter()
                .all(|l| !l.contains("nothing is retried or closed")),
            "{}",
            shown()
        );
        assert!(
            ui.passed_over(&ids[0])
                .is_some_and(|l| l.contains("failed twice")),
            "{}",
            shown()
        );
        assert!(ui.passed_over(&ids[1]).is_none(), "{}", shown());
    }

    #[test]
    fn a_hold_lifts_when_the_host_takes_the_pull_request() {
        let fx = Fixture::new();
        let athena = fx.athena(numbered(Scenario::default().script()));
        let ids: Vec<String> = (0..2)
            .map(|_| queue_steward_request(&athena, WORDS))
            .collect();
        let lander = ScriptedLander::new(&[]);
        let steps = RealSteps {
            athena: &athena,
            ui: &Quiet,
            page: &StubPage,
            lander: &lander,
        };
        drain::drain(&steps, work_everything(), &Quiet).unwrap();
        assert_eq!(steps.held(&ids[1..]).len(), 1, "the line is held");
        // The host merges the first pull request after all: the link says so, and the hold lifts with it.
        let first = athena_data::JobId::parse(&ids[0]).unwrap();
        let mut link = athena_core::pr::load_link(&athena.state, &first)
            .unwrap()
            .unwrap();
        link.state = LinkState::Landed;
        store_link(&athena.state, &first, &link).unwrap();
        assert!(steps.held(&ids[1..]).is_empty(), "the hold lifted itself");
    }

    #[test]
    fn drain_help_states_the_retry_ladder_its_limits_and_the_documented_gaps() {
        let out = Command::new(env!("CARGO_BIN_EXE_athena"))
            .args(["drain", "--help"])
            .output()
            .unwrap();
        assert!(out.status.success());
        let help = String::from_utf8_lossy(&out.stdout);
        let help = help.split_whitespace().collect::<Vec<_>>().join(" ");
        for phrase in [
            "Keep at it",
            "owed a retry",
            "At 4 attempts",
            "closed as deemed impossible",
            "W - 1",
            "last two reads were refused",
            "a third refusal closes it",
            "athena release",
            "pull request closed unmerged",
            "Hestia may queue a deemed-impossible cause again",
            "the kill switch",
            "the drain dies or a worker panics",
            "athena retry <job>",
        ] {
            assert!(help.contains(phrase), "{phrase}: {help}");
        }
    }
}

// ---------------------------------------------------------------------------------------------------------
// Jobs a restart cut short are resumed in the order of their requests, not after every newer request. The two
// shapes are those of jobs 20261219-085152-gm3f (the merge-sweep retry) and 20261219-220436-8t5d (the retry of
// the later-similar-task line), rebuilt from their records: both are retries ("try again on <job>") on the cli
// channel, dispatched with no outcome, named by no request, on a line that holds nothing back, with requests
// received after them queued behind. Real drains over real records; only the fake agent and the lander are
// doubled.

mod resume_order {
    use super::line_hold::{Lines, numbered};
    use super::*;
    use athena_core::scope_guard::{HoldKind, Verdict, request_records};
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    const WORDS: &str = "Add a greeting to the README.";
    /// Requests received after the interrupted job's request, each on a line of its own.
    const NEWER: [&str; 2] = [
        "Add a farewell to the README.",
        "Add a contact line to the README.",
    ];

    /// `inner` with the producer killed while `kill` is set, and the first verifier turns replaced by
    /// `verdicts` (one for each turn, in order; later turns are `inner`'s).
    fn script(inner: Script, kill: Arc<AtomicBool>, verdicts: Vec<serde_json::Value>) -> Script {
        let turns = AtomicUsize::new(0);
        Box::new(move |spec| {
            let mut turn = inner(spec);
            if spec.role == Role::Producer && kill.load(Ordering::SeqCst) {
                turn.outcome = athena_data::records::InvocationOutcome::Killed;
                turn.structured = None;
            }
            if spec.role == Role::Verifier
                && let Some(verdict) = verdicts.get(turns.fetch_add(1, Ordering::SeqCst))
            {
                turn.structured = Some(verdict.clone());
            }
            turn
        })
    }

    /// A UI that dies, as a process does, when the checks start: the candidate is built and its resume mark kept.
    struct DiesAtChecks;

    impl athena_core::Ui for DiesAtChecks {
        fn line(&self, text: &str) {
            if text.starts_with("checks     ") {
                panic!("the process died");
            }
        }
    }

    /// Reads `job` (queued), then runs it under a UI that dies when the checks start: the job is left
    /// dispatched with no process, its candidate built and its resume mark written, as after a restart then.
    fn interrupt_after_code(athena: &Athena, job: &str) {
        athena.go(job, AcceptedBy::Flag, &Quiet).unwrap();
        let died = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            athena.go(job, AcceptedBy::Flag, &DiesAtChecks)
        }));
        assert!(died.is_err(), "the run was cut short at the checks");
    }

    fn records(fx: &Fixture) -> Records {
        Records::load(&fx.git, &fx.head()).unwrap()
    }

    /// The jobs `steps.queue()` lists, in order, each with whether it is listed as interrupted.
    fn listed(steps: &RealSteps) -> Vec<(String, bool)> {
        steps
            .queue()
            .unwrap()
            .items
            .iter()
            .map(|i| (i.job.clone(), i.interrupted))
            .collect()
    }

    fn rejected(athena: &Athena, words: &str) -> String {
        let job = athena.ask(words, &Quiet).unwrap().job;
        match athena.go(job.as_str(), AcceptedBy::User, &Quiet).unwrap() {
            GoResult::Finished(f) => assert_eq!(f.state, OutcomeState::Rejected),
            GoResult::Reread(_) => panic!("the job was read again"),
        }
        job.as_str().to_string()
    }

    /// A line cut short by a restart, with requests queued behind it.
    struct Cut {
        fx: Fixture,
        athena: Athena,
        /// The job a restart cut short: a retry of `retried`.
        interrupted: String,
        retried: String,
        /// A fresh request with the words of the line, when the shape has one.
        reasked: Option<String>,
        /// The requests received after the interrupted job's, in the order they were queued.
        newer: Vec<String>,
        invocations: Arc<Mutex<Vec<Role>>>,
    }

    fn queue_newer(athena: &Athena) -> Vec<String> {
        NEWER
            .iter()
            .map(|words| athena.queue(words).unwrap().0.as_str().to_string())
            .collect()
    }

    /// The shape of job 20261219-085152-gm3f: a retry of a job that failed (one attempt that did not land, so
    /// the line holds nothing), cut short by a restart while its producer ran. Requests queued after it.
    fn merge_sweep_retry_cut_by_a_restart() -> Cut {
        let fx = Fixture::new();
        let kill = Arc::new(AtomicBool::new(true));
        let scenario = Scenario::default();
        let invocations = scenario.invocations.clone();
        let athena = fx.athena(script(numbered(scenario.script()), kill.clone(), vec![]));
        // The first attempt: its producer died, so the job closed failed.
        let retried = athena.ask(WORDS, &Quiet).unwrap().job;
        match athena
            .go(retried.as_str(), AcceptedBy::User, &Quiet)
            .unwrap()
        {
            GoResult::Finished(f) => assert_eq!(f.state, OutcomeState::Failed),
            GoResult::Reread(_) => panic!("the job was read again"),
        }
        let retried = retried.as_str().to_string();
        // Its retry, cut short by the restart (the producer is killed and nothing closes the job).
        let (interrupted, _, _) = athena.queue_retry(&retried, &Quiet).unwrap();
        let interrupted = interrupted.as_str().to_string();
        interrupt(&fx, &athena, &interrupted);
        // The restart is over: nothing is killed any more, and newer requests are queued.
        kill.store(false, Ordering::SeqCst);
        let newer = queue_newer(&athena);
        Cut {
            fx,
            athena,
            interrupted,
            retried,
            reasked: None,
            newer,
            invocations,
        }
    }

    /// The shape of job 20261219-220436-8t5d: the third attempt on a line with two rejected attempts, a fresh
    /// request with the same words also queued on it, and the retry cut short after its code was written.
    /// Requests queued after it.
    fn later_similar_task_retry_cut_by_a_restart() -> Cut {
        let fx = Fixture::new();
        let kill = Arc::new(AtomicBool::new(false));
        let scenario = Scenario::default();
        let invocations = scenario.invocations.clone();
        // The first two verifier turns reject, for a different criterion each, so no pause stops the line.
        let athena = fx.athena(script(
            numbered(scenario.script()),
            kill.clone(),
            vec![rejecting_verdict(), rejecting_second_criterion()],
        ));
        let first = rejected(&athena, WORDS);
        let retried = rejected(&athena, &format!("try again on {first}"));
        // A fresh request with the words of the line.
        let reasked = athena.queue(WORDS).unwrap().0.as_str().to_string();
        // The retry of the second attempt, cut short once its code was written.
        let (interrupted, _, _) = athena.queue_retry(&retried, &Quiet).unwrap();
        let interrupted = interrupted.as_str().to_string();
        interrupt_after_code(&athena, &interrupted);
        let newer = queue_newer(&athena);
        Cut {
            fx,
            athena,
            interrupted,
            retried,
            reasked: Some(reasked),
            newer,
            invocations,
        }
    }

    /// The recorded state of the job the restart cut short, and what the drain's own steps say of it before
    /// the drain runs: nothing holds it back, so only its place in the queue is in question.
    fn assert_recorded_state(cut: &Cut, steps: &RealSteps) {
        let records = records(&cut.fx);
        let job = &records.jobs[&cut.interrupted];
        // Dispatched, no outcome, on the cli channel, no process working on it.
        assert_eq!(job.state(), JobState::Dispatched);
        assert!(job.outcome.is_none());
        let request = job.request.as_ref().unwrap();
        assert_eq!(request.channel, "cli");
        assert_eq!(request.text, format!("try again on {}", cut.retried));
        assert!(!cut.athena.worked_on(&cut.interrupted));
        // No request names it, so it has no retry that stands for it.
        assert_eq!(retries_of(&records, &cut.interrupted), Vec::<String>::new());
        // Every newer request was received after it.
        for newer in &cut.newer {
            let at = records.jobs[newer].request.as_ref().unwrap().received_at;
            assert!(at > request.received_at, "{newer} is newer");
            assert_eq!(records.jobs[newer].state(), JobState::Queued);
        }
        // The line: the attempts that did not land, and what the keep-at-it ladder holds on it.
        let attempts: Vec<Verdict> = request_records(&records)
            .iter()
            .flat_map(|r| r.attempts.iter().map(|a| a.verdict))
            .collect();
        let interrupted = std::slice::from_ref(&cut.interrupted);
        let held = cut.athena.line_holds(&records, interrupted);
        assert!(
            held.is_empty(),
            "no hold on the interrupted retry: {held:?}"
        );
        match &cut.reasked {
            None => assert_eq!(attempts, [Verdict::Failed]),
            Some(reasked) => {
                assert_eq!(attempts, [Verdict::Rejected, Verdict::Rejected]);
                // The line has two attempts that did not land: a fresh request on it waits for the retry, but
                // a retry and an interrupted job are not held.
                let hold = cut
                    .athena
                    .line_holds(&records, std::slice::from_ref(reasked));
                assert_eq!(hold.len(), 1, "{hold:?}");
                assert_eq!(hold[0].1.kind, HoldKind::RetryOwed);
                assert_eq!(hold[0].1.attempts, 2);
                assert_eq!(steps.held(std::slice::from_ref(reasked)).len(), 1);
                // The line is flagged (a flag still dispatches).
                assert!(!steps.flagged(interrupted).is_empty());
            }
        }
        // No pause, no hold, no set-aside; the plan has everything it needs and the user holds nothing.
        assert!(steps.paused(interrupted).is_empty());
        assert!(steps.held(interrupted).is_empty());
        assert!(steps.set_aside(interrupted).is_empty());
        let entry = steps.plan_entry(&cut.interrupted).unwrap();
        assert_eq!(entry.missing(), Vec::<&str>::new());
        assert!(!entry.on_hold);
    }

    /// The drain after the restart has room for one job. It lists the interrupted job first (its request is the
    /// oldest) and runs it, once; the newer requests wait. A drain after that does not run it again.
    fn assert_resumed_once_before_newer_requests(cut: Cut) {
        let lander = RecordingLander::default();
        let ui = Lines::default();
        let steps = real_steps_with(&cut.athena, &lander, &ui);
        assert_recorded_state(&cut, &steps);

        // The listing: the interrupted job stands where its request does, ahead of the newer ones.
        let mut expected: Vec<(String, bool)> = Vec::new();
        expected.extend(cut.reasked.iter().map(|r| (r.clone(), false)));
        expected.push((cut.interrupted.clone(), true));
        expected.extend(cut.newer.iter().map(|n| (n.clone(), false)));
        assert_eq!(listed(&steps), expected);

        let kept = |role: Role| {
            cut.invocations
                .lock()
                .unwrap()
                .iter()
                .filter(|r| **r == role)
                .count()
        };
        let (planners, producers) = (kept(Role::Planner), kept(Role::Producer));
        let one_job = Limits {
            max_jobs: 1,
            ..work_everything()
        };
        let report = drain::drain(&steps, one_job, &ui).unwrap();
        let text = format!("{}\n{}", display::drain(&report), ui.all().join("\n"));
        // It was run: the item is the interrupted job, read again as a new job that passed and landed.
        assert_eq!(report.stop, Stop::JobLimit, "{text}");
        assert_eq!(report.jobs.len(), 1, "{text}");
        let line = &report.jobs[0];
        assert_eq!(line.item, cut.interrupted, "{text}");
        assert_ne!(line.job, cut.interrupted, "{text}");
        assert_eq!(line.outcome, "passed", "{text}");
        assert_eq!(report.landed, 1, "{text}");
        assert_eq!(lander.0.lock().unwrap().len(), 1, "{text}");
        let after = records(&cut.fx);
        assert_eq!(
            retries_of(&after, &cut.interrupted),
            std::slice::from_ref(&line.job),
            "{text}"
        );
        assert_eq!(
            after.jobs[&line.job].request.as_ref().unwrap().text,
            format!("try again on {}", cut.interrupted)
        );
        // Not left interrupted-and-passed-over: no "passed over" line names it.
        assert_eq!(ui.passed_over(&cut.interrupted), None, "{text}");
        // The newer requests were not started: they were over the job limit.
        for newer in &cut.newer {
            assert!(after.jobs[newer].job.is_none(), "{newer} was not started");
            let said = ui.passed_over(newer).unwrap_or_default();
            assert!(said.contains("job limit"), "{newer}: {said}\n{text}");
        }
        // A candidate kept when the restart came is resumed: no new planner or producer run.
        if cut.reasked.is_some() {
            assert_eq!(kept(Role::Planner), planners, "{text}");
            assert_eq!(kept(Role::Producer), producers, "{text}");
        } else {
            assert_eq!(kept(Role::Producer), producers + 1, "{text}");
        }

        // Another restart: the job already retried is not listed and is not resumed a second time.
        assert!(
            listed(&steps)
                .iter()
                .all(|(job, _)| *job != cut.interrupted),
            "{:?}",
            listed(&steps)
        );
        let again = drain::drain(&steps, work_everything(), &ui).unwrap();
        let text = display::drain(&again);
        assert!(
            again.jobs.iter().all(|l| l.item != cut.interrupted),
            "{text}"
        );
        assert_eq!(
            retries_of(&records(&cut.fx), &cut.interrupted).len(),
            1,
            "{text}"
        );
        assert_eq!(
            records(&cut.fx).jobs[&cut.interrupted].state(),
            JobState::Dispatched
        );
        // The newer requests ran in their turn.
        let ran: Vec<&str> = again.jobs.iter().map(|l| l.item.as_str()).collect();
        assert_eq!(
            ran,
            cut.newer.iter().map(String::as_str).collect::<Vec<_>>(),
            "{text}"
        );
    }

    #[test]
    fn a_merge_sweep_retry_a_restart_cut_short_is_resumed_once_before_newer_requests() {
        assert_resumed_once_before_newer_requests(merge_sweep_retry_cut_by_a_restart());
    }

    #[test]
    fn a_later_similar_task_retry_a_restart_cut_short_is_resumed_once_before_newer_requests() {
        assert_resumed_once_before_newer_requests(later_similar_task_retry_cut_by_a_restart());
    }

    #[test]
    fn a_job_a_live_process_works_on_is_never_listed_or_resumed_whatever_its_age() {
        let cut = merge_sweep_retry_cut_by_a_restart();
        let lander = RecordingLander::default();
        let ui = Lines::default();
        let steps = real_steps_with(&cut.athena, &lander, &ui);
        let id = athena_data::JobId::parse(&cut.interrupted).unwrap();
        let only_newer =
            || -> Vec<(String, bool)> { cut.newer.iter().map(|n| (n.clone(), false)).collect() };

        // A process holds the job lock: the job is not listed, and a drain with room for one job runs the
        // oldest newer request and makes no retry of it.
        let held = cut
            .athena
            .state
            .try_lock_job(&id)
            .unwrap()
            .expect("the lock is free");
        assert!(cut.athena.worked_on(&cut.interrupted));
        assert_eq!(listed(&steps), only_newer());
        let one_job = Limits {
            max_jobs: 1,
            ..work_everything()
        };
        let report = drain::drain(&steps, one_job, &ui).unwrap();
        let text = display::drain(&report);
        assert_eq!(report.jobs.len(), 1, "{text}");
        assert_eq!(report.jobs[0].item, cut.newer[0], "{text}");
        assert_eq!(
            retries_of(&records(&cut.fx), &cut.interrupted),
            Vec::<String>::new()
        );
        drop(held);

        // A registry entry whose process group is alive (a child that sleeps): not listed either.
        use std::os::unix::process::CommandExt;
        let mut child = Command::new("sleep")
            .arg("60")
            .process_group(0)
            .spawn()
            .unwrap();
        cut.athena
            .state
            .registry()
            .register(child.id() as i32, &cut.interrupted, "producer")
            .unwrap();
        let seen = listed(&steps);
        assert!(cut.athena.running(&cut.interrupted), "the entry stands");
        child.kill().unwrap();
        child.wait().unwrap();
        assert!(
            seen.iter().all(|(job, _)| *job != cut.interrupted),
            "{seen:?}"
        );

        // Once the process is gone the job is listed first again.
        cut.athena.state.registry().reap();
        assert_eq!(listed(&steps)[0], (cut.interrupted.clone(), true));
    }
}

// ---------------------------------------------------------------------------------------------------------
// The keep-at-it ladder (D212, which amends D127): a line that keeps failing is retried, then closed as deemed
// impossible. Real drains over real records; only the fake agent and the lander are doubled. The verifier
// rejects a different criterion on each turn, so the scope guard's T4 does not pause the line.

mod keep_at_it {
    use super::*;
    use athena_core::steward::{interrupted_work, queued_work};
    use std::sync::atomic::{AtomicUsize, Ordering};

    const WORDS: &str = "Add a greeting to the README.";

    /// The script with the verifier rejecting a different criterion on each turn (the first, then the second,
    /// and so on in turn), so no two attempts in a row are rejected for the same criterion.
    fn rejecting_in_turn(inner: Script) -> Script {
        let turns = AtomicUsize::new(0);
        Box::new(move |spec| {
            let mut turn = inner(spec);
            if spec.role == Role::Verifier {
                let verdict = if turns.fetch_add(1, Ordering::SeqCst).is_multiple_of(2) {
                    rejecting_verdict()
                } else {
                    rejecting_second_criterion()
                };
                turn.structured = Some(verdict);
            }
            turn
        })
    }

    fn records(fx: &Fixture) -> Records {
        Records::load(&fx.git, &fx.head()).unwrap()
    }

    /// The requests whose words are `text`, in any state.
    fn asked<'a>(records: &'a Records, text: &str) -> Vec<&'a JobRecords> {
        records
            .jobs
            .values()
            .filter(|j| j.request.as_ref().is_some_and(|r| r.text == text))
            .collect()
    }

    /// The jobs that made an attempt (were dispatched).
    fn attempts(records: &Records) -> usize {
        records.jobs.values().filter(|j| j.job.is_some()).count()
    }

    fn closing_reason(job: &JobRecords) -> String {
        job.outcome
            .as_ref()
            .map(|o| o.reason.clone())
            .unwrap_or_default()
    }

    /// `n` rejected attempts on one line, made by `ask` and `go` outside any drain: the first, then each a
    /// retry of the one before. Returns the jobs, oldest first.
    fn rejected_line(athena: &Athena, words: &str, n: usize) -> Vec<String> {
        let mut jobs: Vec<String> = Vec::new();
        for _ in 0..n {
            let text = jobs
                .last()
                .map_or(words.to_string(), |last| format!("try again on {last}"));
            let job = athena.ask(&text, &Quiet).unwrap().job;
            match athena.go(job.as_str(), AcceptedBy::User, &Quiet).unwrap() {
                GoResult::Finished(f) => assert_eq!(f.state, OutcomeState::Rejected),
                GoResult::Reread(_) => panic!("the job was read again"),
            }
            jobs.push(job.as_str().to_string());
        }
        jobs
    }

    #[test]
    fn a_line_with_two_unlanded_attempts_gets_a_retry_naming_the_newest_failed_job() {
        let fx = Fixture::new();
        let athena = fx.athena(rejecting_in_turn(Scenario::default().script()));
        let item = queue_steward_request(&athena, WORDS);
        let lander = RecordingLander::default();
        let ui = Lines::default();
        let steps = real_steps_with(&athena, &lander, &ui);
        // Two jobs only: the item fails, its own retry fails, and the run ends.
        let limits = Limits {
            max_jobs: 2,
            ..work_everything()
        };
        let report = drain::drain(&steps, limits, &ui).unwrap();
        let shown = format!(
            "{}\n{}",
            display::drain(&report),
            ui.0.lock().unwrap().join("\n")
        );
        let newest = report
            .jobs
            .iter()
            .rev()
            .find(|j| j.item == item)
            .unwrap()
            .job
            .clone();
        assert_eq!(attempts(&records(&fx)), 2, "{shown}");
        // The drain queued the retry it owes, naming the newest failed job and the attempt number.
        let records = records(&fx);
        let retries = asked(&records, &format!("try again on {newest}"));
        assert_eq!(retries.len(), 1, "{shown}");
        assert_eq!(retries[0].state(), JobState::Queued);
        assert!(
            report.notes.iter().any(|n| n.starts_with("queued retry")
                && n.contains(&newest)
                && n.contains("attempt 3 of at most 4")),
            "{:?}",
            report.notes
        );
        assert!(
            !shown.contains(&["will", "not", "retry", "it"].join(" ")),
            "{shown}"
        );
        // Settling again queues no second retry: the one standing is the line's.
        let notes = steps.settle(&[item.clone(), newest.clone()]);
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(
            asked(
                &super::keep_at_it::records(&fx),
                &format!("try again on {newest}")
            )
            .len(),
            1
        );
        // Status shows a next step for the open retry.
        let view = athena.status().unwrap();
        assert!(
            view.next
                .iter()
                .any(|n| n.contains("retry runs next (attempt 3 of at most 4)")),
            "{:?}",
            view.next
        );
    }

    #[test]
    fn a_request_that_keeps_failing_ends_in_a_recorded_deemed_impossible_after_four_attempts() {
        let fx = Fixture::new();
        let scenario = Scenario::default();
        let invocations = scenario.invocations.clone();
        let athena = fx.athena(rejecting_in_turn(scenario.script()));
        let item = queue_steward_request(&athena, WORDS);
        // A later request with the same words waits on the line's retry and is closed at the limit.
        let later = queue_steward_request(&athena, WORDS);
        let lander = RecordingLander::default();
        let steps = real_steps_with(&athena, &lander, &Quiet);
        let head = fx.head();
        let report = drain::drain(&steps, work_everything(), &Quiet).unwrap();
        assert_eq!(report.stop, Stop::QueueEmpty, "{}", display::drain(&report));
        let records = records(&fx);
        assert_eq!(
            attempts(&records),
            4,
            "exactly the stated limit: {}",
            display::drain(&report)
        );
        let later = &records.jobs[&later];
        assert_eq!(later.state(), JobState::Closed(OutcomeState::Dropped));
        assert!(
            closing_reason(later).starts_with("closed: deemed impossible after 4 attempts"),
            "{}",
            closing_reason(later)
        );
        assert!(later.job.is_none(), "no producer ran for it");
        assert!(queued_work(&records).is_empty());
        assert_eq!(
            records.jobs[&item].state(),
            JobState::Closed(OutcomeState::Rejected)
        );
        // Another drain does nothing more: the cause is closed and nothing loops.
        let producers = || {
            invocations
                .lock()
                .unwrap()
                .iter()
                .filter(|r| **r == Role::Producer)
                .count()
        };
        let before = producers();
        let again = drain::drain(&steps, work_everything(), &Quiet).unwrap();
        assert_eq!(again.stop, Stop::QueueEmpty);
        assert_eq!(producers(), before);
        assert_eq!(attempts(&super::keep_at_it::records(&fx)), 4);
        let _ = head;
    }

    #[test]
    fn a_line_with_no_open_request_gets_its_verdict_in_one_commit_nothing_can_pick_up() {
        let fx = Fixture::new();
        let athena = fx.athena(rejecting_in_turn(Scenario::default().script()));
        queue_steward_request(&athena, WORDS);
        let lander = RecordingLander::default();
        let steps = real_steps_with(&athena, &lander, &Quiet);
        let head = fx.head();
        drain::drain(&steps, work_everything(), &Quiet).unwrap();
        // The line has four attempts and no open request: the verdict is a closed request, recorded at once.
        let end = records(&fx);
        let verdict: Vec<&JobRecords> = end
            .jobs
            .values()
            .filter(|j| closing_reason(j).starts_with("closed: deemed impossible"))
            .collect();
        assert_eq!(verdict.len(), 1);
        let id = verdict[0].id().as_str().to_string();
        assert!(verdict[0].job.is_none(), "a verdict is no attempt");
        let commits = fx
            .git
            .run(["rev-list", "--reverse", &format!("{head}..HEAD")])
            .unwrap();
        let mut seen = false;
        for commit in commits.lines() {
            let at = Records::load(&fx.git, commit).unwrap();
            match at.jobs.get(&id) {
                None => assert!(!seen, "the verdict vanished"),
                Some(job) => {
                    seen = true;
                    assert!(
                        matches!(job.state(), JobState::Closed(_)),
                        "the request is never open in {commit}"
                    );
                }
            }
        }
        assert!(seen);
        assert!(queued_work(&end).is_empty());
        assert!(interrupted_work(&end, &|_| false).is_empty());
    }

    #[test]
    fn identical_rejections_pause_the_line_and_the_ladder_leaves_it_alone() {
        let (fx, athena, job, report) = rejected_twice(rejecting_verdict(), rejecting_verdict());
        let lander = RecordingLander::default();
        let steps = real_steps_with(&athena, &lander, &Quiet);
        assert!(
            !steps.paused(std::slice::from_ref(&job)).is_empty(),
            "paused"
        );
        let records = records(&fx);
        assert!(
            queued_work(&records).is_empty(),
            "no retry is queued for a paused line"
        );
        assert!(
            report.notes.iter().all(|n| !n.starts_with("queued retry")),
            "{:?}",
            report.notes
        );
        assert_eq!(attempts(&records), 2);
    }

    #[test]
    fn historical_lines_with_no_open_request_are_left_alone() {
        let fx = Fixture::new();
        let athena = fx.athena(rejecting_in_turn(Scenario::default().script()));
        // Built outside any drain: two lines that stopped at 2 and 4 attempts and were abandoned, and a line
        // at 2 attempts whose fresh request the user put on hold.
        let l2 = rejected_line(&athena, "Describe the first demo in the README.", 2);
        let l4 = rejected_line(&athena, "Describe the second demo in the README.", 4);
        let lh = rejected_line(&athena, "Describe the third demo in the README.", 2);
        let held = athena
            .queue("Describe the third demo in the README.")
            .unwrap()
            .0;
        athena.set_hold(held.as_str()).unwrap();
        // The control line: a request the drain works and fails twice.
        let control = queue_steward_request(&athena, "Describe the fourth demo in the README.");
        let before = records(&fx);
        let open: BTreeSet<String> = queued_work(&before)
            .into_iter()
            .map(|w| w.job.as_str().to_string())
            .collect();
        assert_eq!(
            open,
            BTreeSet::from([held.as_str().to_string(), control.clone()])
        );
        assert!(before.jobs[held.as_str()].on_hold());
        let lander = RecordingLander::default();
        let steps = real_steps_with(&athena, &lander, &Quiet);
        let limits = Limits {
            max_jobs: 2,
            ..work_everything()
        };
        let report = drain::drain(&steps, limits, &Quiet).unwrap();
        let after = records(&fx);
        let shown = display::drain(&report);
        for (name, line) in [("L2", &l2), ("L4", &l4), ("LH", &lh)] {
            let newest = line.last().unwrap();
            assert!(
                asked(&after, &format!("try again on {newest}")).is_empty(),
                "{name} was settled"
            );
        }
        assert_eq!(after.jobs[held.as_str()].state(), JobState::Queued);
        assert!(after.jobs[held.as_str()].on_hold());
        assert!(athena_core::scope_guard::deemed_impossible_jobs(&after).is_empty());
        // The control line got its retry: the drain does work what it works.
        let control_newest = after
            .jobs
            .values()
            .filter(|j| j.job.is_some())
            .filter(|j| {
                !l2.contains(&j.id().as_str().to_string())
                    && !l4.contains(&j.id().as_str().to_string())
                    && !lh.contains(&j.id().as_str().to_string())
            })
            .map(|j| j.id().as_str().to_string())
            .collect::<Vec<_>>();
        assert_eq!(control_newest.len(), 2, "{control_newest:?}\n{shown}");
        let queued_retries: Vec<&JobRecords> = after
            .jobs
            .values()
            .filter(|j| {
                j.state() == JobState::Queued
                    && j.request.as_ref().is_some_and(|r| {
                        control_newest
                            .iter()
                            .any(|c| r.text == format!("try again on {c}"))
                    })
            })
            .collect();
        assert_eq!(queued_retries.len(), 1, "{control}");
    }

    #[test]
    fn a_three_worker_drain_overshoots_the_limit_by_at_most_two() {
        let fx = Fixture::new();
        let athena = fx.athena(rejecting_in_turn(Scenario::default().script()));
        // Three attempts that did not land, then three retries of them queued: each worker passes the check
        // at the top of its loop at three attempts.
        let line = rejected_line(&athena, WORDS, 3);
        for job in &line {
            athena.queue_retry(job, &Quiet).unwrap();
        }
        assert_eq!(attempts(&records(&fx)), 3);
        let lander = RecordingLander::default();
        let steps = real_steps_with(&athena, &lander, &Quiet);
        let report = drain::drain_concurrent(&steps, work_everything(), &Quiet, 3).unwrap();
        assert_eq!(report.stop, Stop::QueueEmpty, "{}", display::drain(&report));
        let after = records(&fx);
        let total = attempts(&after);
        assert!(
            (4..=6).contains(&total),
            "3 + at most W - 1 = 2 more, and at least the fourth: {total}"
        );
        assert!(
            !athena_core::scope_guard::deemed_impossible_jobs(&after).is_empty(),
            "the line ends deemed impossible"
        );
    }

    #[test]
    fn no_stale_wording_remains_in_the_files_that_state_the_hold() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let old = [
            ["awaiting", "diagnosis"].join(" "),
            ["not", "built", "yet"].join(" "),
            ["will", "not", "retry", "it"].join(" "),
        ];
        for file in [
            "crates/athena-core/src/status.rs",
            "crates/athena-core/src/scope_guard.rs",
            "crates/athena-cli/src/drain.rs",
            "crates/athena-cli/src/main.rs",
            "crates/athena-cli/tests/drain.rs",
        ] {
            let text = std::fs::read_to_string(root.join(file)).unwrap();
            for phrase in &old {
                assert!(
                    !text.contains(phrase.as_str()),
                    "{file} still says {phrase}"
                );
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------------------
// A verified job whose pull request is unmerged is landed by the next run, through the real drain on real
// records. Root cause under test: a merge was tied to the run that opened the pull request, because the work
// list built at a run's start never held a verified job that waited on its pull request. Only the lander and
// the fake agent are doubled; which jobs are listed, their order and the one-landing-per-line rule are the
// production code reading the records and the pull-request link files the lander leaves.

mod unmerged {
    use super::line_hold::{Lines, WORDS, numbered};
    use super::*;
    use athena_core::pr::{LinkState, PrLink, load_link, store_link};
    use std::collections::{HashMap, HashSet, VecDeque};
    use std::sync::Mutex;

    #[derive(Clone, Copy)]
    enum Answer {
        Landed,
        NotLanded,
        Waiting,
    }
    use Answer::{Landed, NotLanded, Waiting};

    /// One call of the lander: how it was asked (`land` or `land_once`), the job, and how many producer runs
    /// the fake agent had made when it was asked.
    type Call = (String, String, usize);

    /// The paths a branch update moved: what the candidate changed and what main gained.
    type MovedPaths = (Vec<String>, Vec<String>);

    /// A land step that answers from a script kept per job, and leaves the pull-request link a real landing
    /// leaves: open when the host did not take the job, landed (with the earlier jobs it carried) when it did.
    struct SweepLander {
        scripted: Mutex<HashMap<String, VecDeque<Answer>>>,
        carried: Mutex<HashMap<String, Vec<String>>>,
        calls: Mutex<Vec<Call>>,
        invocations: Arc<Mutex<Vec<Role>>>,
        /// The fake host's state. A job in `behind` has a pull request behind main: the host refuses to merge
        /// it (without consuming its script) until `update` brings it up to date.
        behind: Mutex<HashSet<String>>,
        /// Jobs that fall behind main after their first scripted answer (main moves on).
        moves_main: Mutex<HashSet<String>>,
        /// Jobs whose first scripted answer is followed by the free disk dropping to this many bytes.
        fills_disk: Mutex<HashMap<String, u64>>,
        /// Why the host refuses to update a behind job.
        refusals: Mutex<HashMap<String, String>>,
        /// What the update moved, for a behind job the host will update: candidate and touched paths.
        allowed: Mutex<HashMap<String, MovedPaths>>,
        /// Jobs just updated: the checks of their new head have only started, so a look finds them pending
        /// and only a full wait reads the script.
        fresh: Mutex<HashSet<String>>,
    }

    impl SweepLander {
        fn new(invocations: &Arc<Mutex<Vec<Role>>>) -> SweepLander {
            SweepLander {
                scripted: Mutex::default(),
                carried: Mutex::default(),
                calls: Mutex::default(),
                invocations: invocations.clone(),
                behind: Mutex::default(),
                moves_main: Mutex::default(),
                fills_disk: Mutex::default(),
                refusals: Mutex::default(),
                allowed: Mutex::default(),
                fresh: Mutex::default(),
            }
        }

        /// `job`'s pull request is behind main now.
        fn behind(&self, job: &str) {
            self.behind.lock().unwrap().insert(job.into());
        }

        /// Main moves on after the first answer for `job`: its pull request is behind from then on.
        fn moves_main_after(&self, job: &str) {
            self.moves_main.lock().unwrap().insert(job.into());
        }

        /// The free disk drops to `bytes` after the first answer for `job`.
        fn fills_disk_after(&self, job: &str, bytes: u64) {
            self.fills_disk.lock().unwrap().insert(job.into(), bytes);
        }

        /// The host refuses to update `job`'s branch, for `why`.
        fn refuse_update(&self, job: &str, why: &str) {
            self.refusals.lock().unwrap().insert(job.into(), why.into());
        }

        /// The host accepts the update of `job`'s branch; it moves `candidate` and main gained `touched`.
        fn allow_update(&self, job: &str, candidate: &[&str], touched: &[&str]) {
            self.refusals.lock().unwrap().remove(job);
            self.allowed.lock().unwrap().insert(
                job.into(),
                (
                    candidate.iter().map(|p| p.to_string()).collect(),
                    touched.iter().map(|p| p.to_string()).collect(),
                ),
            );
        }

        fn log_call(&self, how: &str, job: &str) -> u64 {
            let runs = producer_runs(&self.invocations);
            let mut calls = self.calls.lock().unwrap();
            calls.push((how.into(), job.into(), runs));
            200 + calls.len() as u64
        }

        /// What the host says to `job`, one answer per call; not landed once they run out.
        fn script(&self, job: &str, answers: &[Answer]) {
            self.scripted
                .lock()
                .unwrap()
                .insert(job.into(), answers.iter().copied().collect());
        }

        /// `job`'s pull request, when it merges, carries the pull requests of `earlier`.
        fn carry(&self, job: &str, earlier: &[&str]) {
            self.carried
                .lock()
                .unwrap()
                .insert(job.into(), earlier.iter().map(|j| j.to_string()).collect());
        }

        /// The calls made since the last time, with their producer-run count.
        fn take(&self) -> Vec<Call> {
            std::mem::take(&mut *self.calls.lock().unwrap())
        }

        fn how_and_job(calls: &[Call]) -> Vec<(String, String)> {
            calls.iter().map(|c| (c.0.clone(), c.1.clone())).collect()
        }

        fn answer(&self, athena: &Athena, how: &str, job: &str) -> Landing {
            let number = self.log_call(how, job);
            // A behind pull request is refused by the host's own rule; a freshly updated one is still
            // running its checks, so one look finds them pending. Neither reads the script.
            let refused_as_behind = self.behind.lock().unwrap().contains(job);
            let pending_after_update =
                how == "land_once" && self.fresh.lock().unwrap().contains(job);
            let answer = if refused_as_behind {
                NotLanded
            } else if pending_after_update {
                Waiting
            } else {
                if how == "land" {
                    self.fresh.lock().unwrap().remove(job);
                }
                let answer = self
                    .scripted
                    .lock()
                    .unwrap()
                    .get_mut(job)
                    .and_then(VecDeque::pop_front)
                    .unwrap_or(NotLanded);
                if self.moves_main.lock().unwrap().remove(job) {
                    self.behind.lock().unwrap().insert(job.into());
                }
                if let Some(bytes) = self.fills_disk.lock().unwrap().remove(job) {
                    set_free(athena, bytes);
                }
                answer
            };
            let id = athena_data::JobId::parse(job).unwrap();
            let mut link = load_link(&athena.state, &id)
                .unwrap()
                .unwrap_or_else(|| PrLink {
                    pr_number: number,
                    host: "github.com".into(),
                    repository: "example/project".into(),
                    head: "a".repeat(40),
                    job: job.to_string(),
                    state: LinkState::Open,
                    merged_commit: None,
                    base_jobs: Vec::new(),
                });
            if matches!(answer, Landed) {
                link.state = LinkState::Landed;
                link.base_jobs = self
                    .carried
                    .lock()
                    .unwrap()
                    .get(job)
                    .cloned()
                    .unwrap_or_default();
            }
            store_link(&athena.state, &id, &link).unwrap();
            match answer {
                Landed => Landing::Landed {
                    changed: Vec::new(),
                },
                NotLanded if refused_as_behind => Landing::NotLanded(
                    "the head branch is not up to date with the base branch".into(),
                ),
                NotLanded => Landing::NotLanded("another landing changed the same lines".into()),
                Waiting => Landing::Waiting("its checks have not finished".into()),
            }
        }
    }

    impl Lander for SweepLander {
        /// A behind job is refused or updated; any other job is current and the call is not logged.
        fn update(&self, _: &Athena, job: &str, ui: &dyn athena_core::Ui) -> drain::Updated {
            if !self.behind.lock().unwrap().contains(job) {
                return drain::Updated::Current;
            }
            self.log_call("update", job);
            ui.line(&format!("fake host: update {job}"));
            if let Some(why) = self.refusals.lock().unwrap().get(job) {
                return drain::Updated::Refused(why.clone());
            }
            let Some((candidate, touched)) = self.allowed.lock().unwrap().get(job).cloned() else {
                return drain::Updated::Refused("the host would not update the branch".into());
            };
            self.behind.lock().unwrap().remove(job);
            self.fresh.lock().unwrap().insert(job.into());
            drain::Updated::Moved { candidate, touched }
        }

        fn land(&self, athena: &Athena, job: &str, _: &dyn athena_core::Ui) -> Landing {
            self.answer(athena, "land", job)
        }

        fn land_once(&self, athena: &Athena, job: &str, _: &dyn athena_core::Ui) -> Landing {
            self.answer(athena, "land_once", job)
        }
    }

    fn producer_runs(invocations: &Arc<Mutex<Vec<Role>>>) -> usize {
        invocations
            .lock()
            .unwrap()
            .iter()
            .filter(|r| **r == Role::Producer)
            .count()
    }

    fn steps<'a>(athena: &'a Athena, ui: &'a Lines, lander: &'a SweepLander) -> RealSteps<'a> {
        RealSteps {
            athena,
            ui,
            page: &StubPage,
            lander,
        }
    }

    fn landable(fx: &Fixture, athena: &Athena) -> Vec<athena_core::steward::LandableWork> {
        athena.landable_work(&Records::load(&fx.git, &fx.head()).unwrap())
    }

    fn pair(how: &str, job: &str) -> (String, String) {
        (how.to_string(), job.to_string())
    }

    #[test]
    fn a_verified_job_with_an_unmerged_pull_request_is_listed_and_landed_before_queued_work() {
        let fx = Fixture::new();
        let scenario = Scenario::default();
        let invocations = scenario.invocations.clone();
        let athena = fx.athena(numbered(scenario.script()));
        let (lander, ui) = (SweepLander::new(&invocations), Lines::default());
        let steps = steps(&athena, &ui, &lander);
        let a = queue_steward_request(&athena, WORDS);
        lander.script(&a, &[Waiting, Waiting, Landed]);

        // The failure: the first run starts the pull request of A and its checks are pending when the poll
        // ends (the end-of-run look is pending too). A is verified, recorded landed locally, unmerged.
        let first = drain::drain(&steps, work_everything(), &ui).unwrap();
        assert_eq!(first.landed, 0);
        assert_eq!(
            SweepLander::how_and_job(&lander.take()),
            [pair("land", &a), pair("land_once", &a)]
        );
        let runs_before_b = producer_runs(&invocations);
        let listed = landable(&fx, &athena);
        assert_eq!(listed.len(), 1, "{listed:?}");
        assert_eq!(listed[0].job.as_str(), a);
        assert!(!listed[0].blocked && listed[0].also.is_empty());

        // New work arrives. The next run lands A first, from its state, and only then works B.
        let b = queue_steward_request(&athena, "Add a farewell to the README.");
        lander.script(&b, &[Landed]);
        let report = drain::drain(&steps, work_everything(), &ui).unwrap();
        let calls = lander.take();
        assert_eq!(
            SweepLander::how_and_job(&calls),
            [pair("land_once", &a), pair("land", &b)],
            "{}",
            display::drain(&report)
        );
        assert_eq!(
            calls[0].2, runs_before_b,
            "A landed before any producer of the new work ran"
        );
        assert!(calls[1].2 > runs_before_b, "B was worked after A landed");
        assert_eq!(report.jobs[0].job, a, "{}", display::drain(&report));
        assert_eq!(report.landed, 2, "{}", display::drain(&report));
        assert!(landable(&fx, &athena).is_empty());
    }

    // A verified job's green pull request that fell behind main is updated and merged by the sweeps, whichever
    // run it was verified in. Root cause under test: nothing ever updated such a branch (the real drain does
    // not rebase a published branch), so the host kept refusing its merge and no sweep could land it. The
    // real drain, records and link files run; only the host is faked, and it models three facts: it refuses
    // to merge a pull request that is behind, it accepts the update, and the checks of a new head have only
    // just started.

    /// An athena whose free space follows `simulated_free`, with the producer calls counted.
    fn low_disk_athena(fx: &Fixture) -> (Athena, Arc<Mutex<Vec<Role>>>) {
        let scenario = Scenario::default();
        let invocations = scenario.invocations.clone();
        let mut athena = fx.athena(numbered(scenario.script()));
        athena.state = athena.state.clone().with_free_space(simulated_free);
        (athena, invocations)
    }

    /// The job line of `item` in `report`.
    fn line_of<'a>(report: &'a drain::Report, item: &str) -> &'a drain::JobLine {
        report
            .jobs
            .iter()
            .find(|l| l.item == item || l.job == item)
            .unwrap_or_else(|| panic!("no job line for {item}: {:?}", report.jobs))
    }

    /// The assertions both recorded-shape tests share: A landed, the later items held for low disk with no
    /// environment stop, nothing left to land, and no producer ran after A's own landing.
    fn assert_recorded_shape(
        fx: &Fixture,
        athena: &Athena,
        report: &drain::Report,
        calls: &[Call],
        a: &str,
        held: &[&str],
    ) {
        let shown = display::drain(report);
        assert_eq!(report.landed, 1, "{shown}");
        assert_eq!(line_of(report, a).landing, "landed", "{shown}");
        assert_eq!(report.stop, Stop::QueueEmpty, "{shown}");
        for item in held {
            let line = line_of(report, item);
            assert_eq!(line.outcome, "environment: low disk", "{shown}");
        }
        for needle in ["environment: low disk", "3.0 GB", "10.0 GB"] {
            assert!(shown.contains(needle), "{needle}: {shown}");
        }
        assert!(
            calls.iter().all(|c| c.2 == calls[0].2),
            "no producer ran after A: {calls:?}"
        );
        assert!(landable(fx, athena).is_empty());
    }

    #[test]
    fn a_behind_green_pull_request_is_updated_in_the_between_sweep_and_landed_by_the_end_sweep_while_later_items_stay_held()
     {
        let fx = disk_fixture();
        let (athena, invocations) = low_disk_athena(&fx);
        let (lander, ui) = (SweepLander::new(&invocations), Lines::default());
        let steps = steps(&athena, &ui, &lander);
        let a = queue_steward_request(&athena, WORDS);
        let b = queue_steward_request(&athena, "Add a farewell to the README.");
        let c = queue_steward_request(&athena, "Add a thank-you note to the README.");
        // A's own landing waits; then main moves on (A is behind) and the disk fills, so B and C are held.
        lander.script(&a, &[Waiting, Landed]);
        lander.moves_main_after(&a);
        lander.fills_disk_after(&a, 3_000_000_000);
        lander.allow_update(&a, &["src/a.rs"], &["src/other.rs"]);

        let report = drain::drain(&steps, work_everything(), &ui).unwrap();
        let calls = lander.take();
        let shown = format!("{}\n{}", display::drain(&report), ui.all().join("\n"));
        // The between sweep before the third item is the first to reach A: it updates the branch and looks
        // once (the new head's checks are pending). The end sweep waits for them and lands it.
        assert_eq!(
            SweepLander::how_and_job(&calls),
            [
                pair("land", &a),
                pair("update", &a),
                pair("land_once", &a),
                pair("land", &a)
            ],
            "{shown}"
        );
        let lines = ui.all();
        let between = position(&lines, "drain      sweep (between)");
        let updated = position(&lines, &format!("fake host: update {a}"));
        let counted = position(
            &lines,
            &format!("drain      {a} its pull request's branch was updated onto main"),
        );
        let end = position(&lines, "drain      sweep (end)");
        assert!(
            between < updated && updated < counted && counted < end,
            "{shown}"
        );
        assert_eq!(
            lines
                .iter()
                .filter(|l| l.starts_with("fake host: update"))
                .count(),
            1
        );
        assert_recorded_shape(&fx, &athena, &report, &calls, &a, &[&b, &c]);
        assert_eq!(
            report.rebases,
            drain::RebaseTally {
                total: 1,
                rechecked: 0
            }
        );
    }

    #[test]
    fn a_behind_green_pull_request_is_updated_and_landed_by_the_end_sweep_while_the_later_item_stays_held()
     {
        let fx = disk_fixture();
        let (athena, invocations) = low_disk_athena(&fx);
        let (lander, ui) = (SweepLander::new(&invocations), Lines::default());
        let steps = steps(&athena, &ui, &lander);
        let a = queue_steward_request(&athena, WORDS);
        let b = queue_steward_request(&athena, "Add a farewell to the README.");
        lander.script(&a, &[Waiting, Landed]);
        lander.moves_main_after(&a);
        lander.fills_disk_after(&a, 3_000_000_000);
        lander.allow_update(&a, &["src/a.rs"], &["src/other.rs"]);

        let report = drain::drain(&steps, work_everything(), &ui).unwrap();
        let calls = lander.take();
        let shown = format!("{}\n{}", display::drain(&report), ui.all().join("\n"));
        // No sweep reaches A before the end: the update, the wait for the new head's checks and the landing
        // are all the end sweep's, and no look follows the update.
        assert_eq!(
            SweepLander::how_and_job(&calls),
            [pair("land", &a), pair("update", &a), pair("land", &a)],
            "{shown}"
        );
        let lines = ui.all();
        assert!(
            !lines
                .iter()
                .any(|l| l.starts_with("drain      sweep (between)")),
            "{shown}"
        );
        let end = position(&lines, "drain      sweep (end)");
        let updated = position(&lines, &format!("fake host: update {a}"));
        let counted = position(
            &lines,
            &format!("drain      {a} its pull request's branch was updated onto main"),
        );
        assert!(end < updated && updated < counted, "{shown}");
        assert_recorded_shape(&fx, &athena, &report, &calls, &a, &[&b]);
        assert_eq!(
            report.rebases,
            drain::RebaseTally {
                total: 1,
                rechecked: 0
            }
        );
    }

    #[test]
    fn a_behind_green_pull_request_updated_at_the_start_is_waited_for_by_the_end_sweep() {
        let fx = Fixture::new();
        let scenario = Scenario::default();
        let invocations = scenario.invocations.clone();
        let athena = fx.athena(numbered(scenario.script()));
        let (lander, ui) = (SweepLander::new(&invocations), Lines::default());
        let steps = steps(&athena, &ui, &lander);
        let a = queue_steward_request(&athena, WORDS);
        lander.script(&a, &[Waiting, Waiting]);
        drain::drain(&steps, work_everything(), &ui).unwrap();
        assert_eq!(
            SweepLander::how_and_job(&lander.take()),
            [pair("land", &a), pair("land_once", &a)]
        );

        // Main moved on while the pull request waited. The start sweep updates it and looks once (the new
        // head's checks are pending); the end sweep, which waits, merges it.
        lander.behind(&a);
        lander.allow_update(&a, &["src/a.rs"], &["src/other.rs"]);
        lander.script(&a, &[Landed]);
        let report = drain::drain(&steps, work_everything(), &ui).unwrap();
        assert_eq!(
            SweepLander::how_and_job(&lander.take()),
            [pair("update", &a), pair("land_once", &a), pair("land", &a)],
            "{}",
            ui.all().join("\n")
        );
        assert_eq!(report.landed, 1, "{}", display::drain(&report));
        assert!(landable(&fx, &athena).is_empty());
    }

    #[test]
    fn a_behind_green_pull_request_after_a_full_wait_that_ended_pending_gets_one_look_for_the_next()
    {
        let fx = Fixture::new();
        let scenario = Scenario::default();
        let invocations = scenario.invocations.clone();
        let athena = fx.athena(numbered(scenario.script()));
        let (lander, ui) = (SweepLander::new(&invocations), Lines::default());
        let steps = steps(&athena, &ui, &lander);
        for words in [WORDS, "Add a farewell to the README."] {
            let id = queue_steward_request(&athena, words);
            lander.script(&id, &[Waiting, Waiting]);
        }
        drain::drain(&steps, work_everything(), &ui).unwrap();
        lander.take();
        let ids: Vec<String> = landable(&fx, &athena)
            .iter()
            .map(|w| w.job.as_str().to_string())
            .collect();
        assert_eq!(ids.len(), 2, "{ids:?}");
        let (x, y) = (&ids[0], &ids[1]);

        for id in [x, y] {
            lander.behind(id);
            lander.allow_update(id, &["src/a.rs"], &["src/other.rs"]);
            lander.script(id, &[Waiting]);
        }
        let report = drain::drain(&steps, work_everything(), &ui).unwrap();
        let calls = SweepLander::how_and_job(&lander.take());
        // The start sweep updates and looks once at both; the end sweep waits for x (still pending), so y
        // gets one look.
        assert_eq!(
            calls,
            [
                pair("update", x),
                pair("land_once", x),
                pair("update", y),
                pair("land_once", y),
                pair("land", x),
                pair("land_once", y)
            ],
            "{}",
            ui.all().join("\n")
        );
        assert_eq!(calls.iter().filter(|c| c.0 == "land").count(), 1);
        assert_eq!(report.landed, 0);
        assert_eq!(landable(&fx, &athena).len(), 2);
    }

    /// An update the host refuses, for each of three reasons: the job is not landed, a note names the job id
    /// and the reason, the drain does not fail, and the next run lists the job and asks again.
    #[test]
    fn an_update_the_host_refuses_or_that_conflicts_leaves_the_job_listed_for_the_next_run() {
        let reasons = [
            "403 Resource not accessible by integration",
            "main gained changes that conflict with the job (commit abc conflicts with main); re-verify it \
             on the new tip with athena retry JOB",
            "the host's update is not the replay Athena checked",
        ];
        for reason in reasons {
            let fx = Fixture::new();
            let scenario = Scenario::default();
            let invocations = scenario.invocations.clone();
            let athena = fx.athena(numbered(scenario.script()));
            let (lander, ui) = (SweepLander::new(&invocations), Lines::default());
            let steps = steps(&athena, &ui, &lander);
            let a = queue_steward_request(&athena, WORDS);
            lander.script(&a, &[Waiting, Waiting]);
            drain::drain(&steps, work_everything(), &ui).unwrap();
            lander.take();

            lander.behind(&a);
            lander.refuse_update(&a, &reason.replace("JOB", &a));
            for _ in 0..2 {
                let report = drain::drain(&steps, work_everything(), &ui).unwrap();
                let shown = format!("{}\n{}", display::drain(&report), ui.all().join("\n"));
                assert_eq!(
                    SweepLander::how_and_job(&lander.take()),
                    [pair("update", &a)],
                    "no landing is asked of a job whose update was refused: {shown}"
                );
                assert_eq!(report.stop, Stop::QueueEmpty, "{shown}");
                assert_eq!(report.landed, 0, "{shown}");
                let line = line_of(&report, &a);
                assert!(
                    line.landing
                        .starts_with("not landed: the pull request's branch could not be updated"),
                    "{shown}"
                );
                let first_words = reason.split(';').next().unwrap();
                let notes: Vec<&String> = report
                    .notes
                    .iter()
                    .filter(|n| n.contains(&a) && n.contains(first_words))
                    .collect();
                assert_eq!(notes.len(), 1, "{:?}", report.notes);
                if reason.contains("athena retry") {
                    assert!(notes[0].contains("athena retry"), "{}", notes[0]);
                }
                // Still listed: the pull request is open, so the next run asks again.
                assert_eq!(landable(&fx, &athena).len(), 1);
            }

            // The host accepts at last: the start sweep updates and looks once, the end sweep waits and lands.
            lander.allow_update(&a, &["src/a.rs"], &["src/other.rs"]);
            lander.script(&a, &[Landed]);
            let report = drain::drain(&steps, work_everything(), &ui).unwrap();
            assert_eq!(
                SweepLander::how_and_job(&lander.take()),
                [pair("update", &a), pair("land_once", &a), pair("land", &a)],
                "{}",
                ui.all().join("\n")
            );
            assert_eq!(report.landed, 1);
            assert!(landable(&fx, &athena).is_empty());
        }
    }

    #[test]
    fn a_waiting_job_is_not_failed_and_is_listed_again_and_a_landed_one_is_merged_once() {
        let fx = Fixture::new();
        let scenario = Scenario::default();
        let invocations = scenario.invocations.clone();
        let athena = fx.athena(numbered(scenario.script()));
        let (lander, ui) = (SweepLander::new(&invocations), Lines::default());
        let steps = steps(&athena, &ui, &lander);
        let a = queue_steward_request(&athena, WORDS);
        lander.script(&a, &[Waiting, Waiting, Waiting, Waiting, Landed]);

        // Run 1: A passes and waits (the item's own landing), then the end sweep looks once more. A
        // waiting job is not a failure: one job line, passed, one note with its id, no second job.
        let report = drain::drain(&steps, work_everything(), &ui).unwrap();
        let shown = || format!("{}\n{}", display::drain(&report), ui.all().join("\n"));
        assert_eq!(report.stop, Stop::QueueEmpty, "{}", shown());
        assert_eq!(report.landed, 0);
        assert_eq!(report.jobs.len(), 1, "{}", shown());
        assert_eq!(report.jobs[0].outcome, "passed");
        assert!(
            report.jobs[0].landing.starts_with("waiting to merge"),
            "{}",
            shown()
        );
        let notes: Vec<&String> = report
            .notes
            .iter()
            .filter(|n| n.contains(&a) && n.contains("unmerged"))
            .collect();
        assert_eq!(notes.len(), 1, "{:?}", report.notes);
        assert_eq!(
            SweepLander::how_and_job(&lander.take()),
            [pair("land", &a), pair("land_once", &a)],
            "a full wait for the item, then one look at the end of the run"
        );
        assert_eq!(landable(&fx, &athena).len(), 1);

        // Run 2: listed again, one look at the start (still pending) and one at the end; still no failure.
        let report = drain::drain(&steps, work_everything(), &ui).unwrap();
        assert_eq!(report.landed, 0);
        assert!(report.jobs.iter().all(|j| j.outcome == "passed"));
        assert_eq!(
            SweepLander::how_and_job(&lander.take()),
            [pair("land_once", &a), pair("land_once", &a)]
        );
        assert_eq!(landable(&fx, &athena).len(), 1);

        // Run 3: the host merges it. It is landed once, at the start, and the end sweep finds nothing.
        let report = drain::drain(&steps, work_everything(), &ui).unwrap();
        assert_eq!(report.landed, 1, "{}", display::drain(&report));
        assert_eq!(
            SweepLander::how_and_job(&lander.take()),
            [pair("land_once", &a)]
        );
        assert!(landable(&fx, &athena).is_empty());

        // Run 4: nothing is left to merge, and nothing is asked of the host.
        let report = drain::drain(&steps, work_everything(), &ui).unwrap();
        assert_eq!(report.landed, 0);
        assert!(lander.take().is_empty());
        assert!(report.jobs.is_empty());
    }

    #[test]
    fn a_job_the_host_took_a_closed_job_a_merged_unverified_one_and_a_queued_request_are_not_swept()
    {
        let fx = Fixture::new();
        let scenario = Scenario::default();
        let invocations = scenario.invocations.clone();
        let athena = fx.athena(numbered(scenario.script()));
        let (lander, ui) = (SweepLander::new(&invocations), Lines::default());
        let steps = steps(&athena, &ui, &lander);
        let words = |n: u32| format!("Add a greeting number {n} to the README.");

        // One job the host took.
        let taken = queue_steward_request(&athena, &words(1));
        lander.script(&taken, &[Landed]);
        drain::drain(&steps, work_everything(), &ui).unwrap();
        // One closed by a person (an intervention commit), never run.
        let closed = queue_steward_request(&athena, &words(2));
        athena.close(&closed, "not wanted", &ui).unwrap();
        // One whose pull request merged other content: the link says so, and only a new job moves it out.
        let other = queue_steward_request(&athena, &words(3));
        lander.script(&other, &[NotLanded, NotLanded]);
        drain::drain(&steps, work_everything(), &ui).unwrap();
        let id = athena_data::JobId::parse(&other).unwrap();
        let mut link = load_link(&athena.state, &id).unwrap().unwrap();
        link.state = LinkState::MergedUnverified;
        store_link(&athena.state, &id, &link).unwrap();
        // One that waits on its pull request.
        let waiting = queue_steward_request(&athena, &words(4));
        lander.script(&waiting, &[Waiting, Waiting, Landed]);
        drain::drain(&steps, work_everything(), &ui).unwrap();
        lander.take();

        // Of these, only the job that waits is listed, and a run asks the host about it alone.
        let listed: Vec<String> = landable(&fx, &athena)
            .iter()
            .map(|w| w.job.as_str().to_string())
            .collect();
        assert_eq!(listed, std::slice::from_ref(&waiting));
        // A request queued and not run is a records-only commit: it is not listed either.
        let queued = queue_steward_request(&athena, &words(5));
        assert_eq!(landable(&fx, &athena).len(), 1);
        lander.script(&queued, &[Landed]);
        let report = drain::drain(&steps, work_everything(), &ui).unwrap();
        let calls = SweepLander::how_and_job(&lander.take());
        assert_eq!(
            calls,
            [pair("land_once", &waiting), pair("land", &queued)],
            "{}",
            display::drain(&report)
        );
        for left_alone in [&taken, &closed, &other] {
            assert!(
                calls.iter().all(|c| &c.1 != left_alone),
                "{left_alone} was asked about"
            );
        }
        assert!(landable(&fx, &athena).is_empty());
    }

    #[test]
    fn a_line_taken_by_a_later_landing_is_not_listed_in_the_next_drain() {
        let fx = Fixture::new();
        let scenario = Scenario::default();
        let invocations = scenario.invocations.clone();
        let athena = fx.athena(numbered(scenario.script()));
        let (lander, ui) = (SweepLander::new(&invocations), Lines::default());
        let steps = steps(&athena, &ui, &lander);
        // A and C ask the same words. A is not landed twice (it fails twice); C joins its line and lands.
        let ids: Vec<String> = (0..2)
            .map(|_| queue_steward_request(&athena, WORDS))
            .collect();
        lander.script(&ids[0], &[NotLanded, NotLanded]);
        lander.script(&ids[1], &[Landed]);
        let report = drain::drain(&steps, work_everything(), &ui).unwrap();
        assert_eq!(report.landed, 1, "{}", display::drain(&report));
        lander.take();
        // A's pull request is still open, but its line is done: a second copy must not merge.
        assert!(landable(&fx, &athena).is_empty());
        drain::drain(&steps, work_everything(), &ui).unwrap();
        assert!(lander.take().is_empty());
    }

    #[test]
    fn a_held_line_gets_one_landing_and_a_note_for_each_other_job() {
        let fx = Fixture::new();
        let scenario = Scenario::default();
        let invocations = scenario.invocations.clone();
        let athena = fx.athena(numbered(scenario.script()));
        let (lander, ui) = (SweepLander::new(&invocations), Lines::default());
        let steps = steps(&athena, &ui, &lander);
        let ids: Vec<String> = (0..2)
            .map(|_| queue_steward_request(&athena, WORDS))
            .collect();
        // Both jobs pass and neither is landed: the line has two attempts that did not land, so it is held.
        let report = drain::drain(&steps, work_everything(), &ui).unwrap();
        assert_eq!(report.landed, 0, "{}", display::drain(&report));
        lander.take();
        assert_eq!(steps.held(&ids[1..]).len(), 1, "the line is held");

        // The held line still has verified work: exactly one landing, for the newest job, and a note for the
        // other, which would be a second copy of the same work.
        lander.script(&ids[1], &[Landed]);
        let report = drain::drain(&steps, work_everything(), &ui).unwrap();
        assert_eq!(
            SweepLander::how_and_job(&lander.take()),
            [pair("land_once", &ids[1])]
        );
        assert_eq!(report.landed, 1);
        assert!(
            report
                .notes
                .iter()
                .any(|n| n.contains(&ids[0]) && n.contains(&ids[1])),
            "{:?}",
            report.notes
        );
        assert!(steps.held(&ids[1..]).is_empty(), "the hold lifted itself");
        drain::drain(&steps, work_everything(), &ui).unwrap();
        assert!(lander.take().is_empty(), "the older job is not landed");
    }

    #[test]
    fn a_held_line_whose_retry_ended_waiting_is_landed_by_the_next_drain() {
        let fx = Fixture::new();
        let mut first = Scenario::default();
        first.verdict = rejecting_verdict();
        let invocations = first.invocations.clone();
        let athena = fx.athena(numbered(phased(first, Scenario::default())));
        let (lander, ui) = (SweepLander::new(&invocations), Lines::default());
        let steps = steps(&athena, &ui, &lander);
        let item = queue_steward_request(&athena, WORDS);
        // The first job is rejected; its retry passes and its pull request is pending. Two attempts did not
        // land, so the line is held, and the retry's pull request is green and verified.
        let report = drain::drain(&steps, work_everything(), &ui).unwrap();
        let retry = report.jobs.last().unwrap().job.clone();
        assert_ne!(retry, item, "{}", display::drain(&report));
        assert_eq!(report.landed, 0);
        lander.take();
        assert_eq!(steps.held(std::slice::from_ref(&retry)).len(), 1);

        // The next run lands the retry job from its state, held line or not: one call, and nothing else.
        lander.script(&retry, &[Landed]);
        let report = drain::drain(&steps, work_everything(), &ui).unwrap();
        assert_eq!(report.landed, 1, "{}", display::drain(&report));
        assert_eq!(
            SweepLander::how_and_job(&lander.take()),
            [pair("land_once", &retry)]
        );
        assert!(steps.held(std::slice::from_ref(&retry)).is_empty());
    }

    #[test]
    fn a_job_a_landed_pull_request_carries_is_not_swept_again() {
        let fx = Fixture::new();
        let scenario = Scenario::default();
        let invocations = scenario.invocations.clone();
        let athena = fx.athena(numbered(scenario.script()));
        let (lander, ui) = (SweepLander::new(&invocations), Lines::default());
        let steps = steps(&athena, &ui, &lander);
        let a = queue_steward_request(&athena, "Add the first greeting to the README.");
        let c = queue_steward_request(&athena, "Add the second greeting to the README.");
        // A waits on its checks. C was built on A's branch, and its merge carries A's pull request.
        lander.script(&a, &[Waiting]);
        lander.script(&c, &[Landed]);
        lander.carry(&c, &[&a]);
        let report = drain::drain(&steps, work_everything(), &ui).unwrap();
        assert_eq!(report.landed, 1, "{}", display::drain(&report));
        // The end sweep did not ask about A: C's landed link carries it.
        assert_eq!(
            SweepLander::how_and_job(&lander.take()),
            [pair("land", &a), pair("land", &c)]
        );
        assert!(landable(&fx, &athena).is_empty());
    }

    /// Drains B (the pull request that waits) alone, with `answers` for it, so it is left unmerged and verified;
    /// then queues A and C, two requests that each take one wave. Returns the ids as (b, a, c).
    fn leave_b_waiting_then_queue_a_and_c(
        athena: &Athena,
        steps: &RealSteps<'_>,
        ui: &Lines,
        lander: &SweepLander,
        b_answers: &[Answer],
    ) -> (String, String, String) {
        let b = queue_steward_request(athena, WORDS);
        lander.script(&b, b_answers);
        // Run 1 is one wave: the item's own landing waits (`land`), the end sweep looks once.
        let first = drain::drain(steps, work_everything(), ui).unwrap();
        assert_eq!(first.landed, 0, "{}", display::drain(&first));
        assert_eq!(
            SweepLander::how_and_job(&lander.take()),
            [pair("land", &b), pair("land_once", &b)]
        );
        let a = queue_steward_request(athena, "Add the first greeting to the README.");
        let c = queue_steward_request(athena, "Add the second greeting to the README.");
        (b, a, c)
    }

    #[test]
    fn a_pull_request_that_turns_green_while_a_job_runs_is_merged_before_the_next_job() {
        let fx = Fixture::new();
        let scenario = Scenario::default();
        let invocations = scenario.invocations.clone();
        let athena = fx.athena(numbered(scenario.script()));
        let (lander, ui) = (SweepLander::new(&invocations), Lines::default());
        let steps = steps(&athena, &ui, &lander);
        // B waited on its checks (two looks in run 1), is pending at the start of run 2 and green by the time
        // job A has run.
        let (b, a, c) = leave_b_waiting_then_queue_a_and_c(
            &athena,
            &steps,
            &ui,
            &lander,
            &[Waiting, Waiting, Waiting, Landed],
        );
        lander.script(&a, &[Landed]);
        lander.script(&c, &[Landed]);

        let report = drain::drain(&steps, work_everything(), &ui).unwrap();
        let shown = || format!("{}\n{}", display::drain(&report), ui.all().join("\n"));
        let calls = lander.take();
        // B is merged between A and C: the look before C's wave, not the end of the run.
        assert_eq!(
            SweepLander::how_and_job(&calls),
            [
                pair("land_once", &b),
                pair("land", &a),
                pair("land_once", &b),
                pair("land", &c)
            ],
            "{}",
            shown()
        );
        assert!(calls[1].2 > calls[0].2, "A's producer ran before A landed");
        assert_eq!(calls[2].2, calls[1].2, "B merged right after A's job ended");
        assert!(
            calls[3].2 > calls[2].2,
            "B was merged before C's producer ran"
        );
        assert!(
            ui.all().iter().any(
                |l| l.starts_with("drain      sweep (between): 1 verified job(s)")
                    && l.contains(&b)
            ),
            "{}",
            shown()
        );
        assert_eq!(report.landed, 3, "{}", shown());
        assert!(landable(&fx, &athena).is_empty());
    }

    #[test]
    fn a_pending_pull_request_gets_one_look_between_jobs_and_is_not_a_failure() {
        let fx = Fixture::new();
        let scenario = Scenario::default();
        let invocations = scenario.invocations.clone();
        let athena = fx.athena(numbered(scenario.script()));
        let (lander, ui) = (SweepLander::new(&invocations), Lines::default());
        let steps = steps(&athena, &ui, &lander);
        // B stays pending for every look.
        let (b, a, c) = leave_b_waiting_then_queue_a_and_c(
            &athena,
            &steps,
            &ui,
            &lander,
            &[Waiting, Waiting, Waiting, Waiting, Waiting],
        );
        lander.script(&a, &[Landed]);
        lander.script(&c, &[Landed]);

        let report = drain::drain(&steps, work_everything(), &ui).unwrap();
        let shown = || format!("{}\n{}", display::drain(&report), ui.all().join("\n"));
        let calls = lander.take();
        // One look at the start, one between A and C, one at the end; none after C's wave but the end sweep's.
        assert_eq!(
            SweepLander::how_and_job(&calls),
            [
                pair("land_once", &b),
                pair("land", &a),
                pair("land_once", &b),
                pair("land", &c),
                pair("land_once", &b)
            ],
            "{}",
            shown()
        );
        // The look between the jobs did not wait: C's producer ran after it, with no other call between.
        assert_eq!(calls[2].2, calls[1].2, "{}", shown());
        assert!(calls[3].2 > calls[2].2, "{}", shown());
        // A pending pull request is not a failure and does not end the run.
        assert!(
            report.jobs.iter().all(|j| j.outcome == "passed"),
            "{}",
            shown()
        );
        assert_eq!(report.landed, 2, "{}", shown());
        assert_eq!(report.stop, Stop::QueueEmpty, "{}", shown());
        let line = report.jobs.iter().find(|j| j.job == b).unwrap();
        assert!(line.landing.starts_with("waiting to merge"), "{}", shown());
        let notes = report
            .notes
            .iter()
            .filter(|n| n.contains(&b) && n.contains("still unmerged"))
            .count();
        assert_eq!(notes, 1, "{:?}", report.notes);
        let between = ui
            .all()
            .iter()
            .filter(|l| l.starts_with("drain      sweep (between)"))
            .count();
        assert_eq!(between, 1, "{}", shown());
        // B is still listed for a later run.
        assert_eq!(landable(&fx, &athena).len(), 1);
    }

    #[test]
    fn a_job_not_landed_in_this_run_is_not_swept_again_at_its_end() {
        let fx = Fixture::new();
        let scenario = Scenario::default();
        let invocations = scenario.invocations.clone();
        let athena = fx.athena(numbered(scenario.script()));
        let (lander, ui) = (SweepLander::new(&invocations), Lines::default());
        let steps = steps(&athena, &ui, &lander);
        let a = queue_steward_request(&athena, WORDS);
        // Not landed twice (the item's two tries); then the end sweep must not repeat a failure of this run.
        lander.script(&a, &[NotLanded, NotLanded, Landed]);
        let report = drain::drain(&steps, work_everything(), &ui).unwrap();
        assert_eq!(report.landed, 0);
        assert_eq!(
            SweepLander::how_and_job(&lander.take()),
            [pair("land", &a), pair("land", &a)]
        );
        // The next run lists it, and the host takes it.
        let report = drain::drain(&steps, work_everything(), &ui).unwrap();
        assert_eq!(report.landed, 1, "{}", display::drain(&report));
        assert_eq!(
            SweepLander::how_and_job(&lander.take()),
            [pair("land_once", &a)]
        );
    }

    #[test]
    fn a_concurrent_drain_sweeps_at_both_ends() {
        let fx = Fixture::new();
        let scenario = Scenario::default();
        let invocations = scenario.invocations.clone();
        let athena = fx.athena(numbered(scenario.script()));
        let (lander, ui) = (SweepLander::new(&invocations), Lines::default());
        let steps = steps(&athena, &ui, &lander);
        let a = queue_steward_request(&athena, WORDS);
        lander.script(&a, &[Waiting, Waiting, Waiting, Waiting]);
        drain::drain(&steps, work_everything(), &ui).unwrap();
        lander.take();
        // The same unmerged job through the concurrent path: one look at the start, one at the end, a note.
        let report = drain::drain_concurrent(&steps, work_everything(), &ui, 2).unwrap();
        assert_eq!(
            SweepLander::how_and_job(&lander.take()),
            [pair("land_once", &a), pair("land_once", &a)]
        );
        assert_eq!(report.landed, 0);
        assert!(
            report.notes.iter().any(|n| n.contains(&a)),
            "{:?}",
            report.notes
        );
    }
}

#[test]
fn per_job_worktree_a_failed_job_leaves_neither_directory() {
    let fx = Fixture::new();
    let scenario = Scenario {
        edits: vec![],
        ..Scenario::default()
    };
    let run = run_watched(&fx, scenario, false, false);
    assert_eq!(
        run.finished().state,
        OutcomeState::Failed,
        "{}",
        run.finished().reason
    );
    run.assert_isolated_start();
    run.assert_both_gone();
}

#[test]
fn per_job_worktree_a_start_clears_what_a_killed_run_left() {
    let fx = Fixture::new();
    let run = run_watched(&fx, Scenario::default(), true, false);
    assert_eq!(
        run.finished().state,
        OutcomeState::Landed,
        "{}",
        run.finished().reason
    );
    run.assert_isolated_start();
    run.assert_both_gone();
}

#[test]
fn per_job_worktree_a_run_that_ends_in_an_error_still_removes_both_directories() {
    let fx = Fixture::new();
    let run = run_watched(&fx, Scenario::default(), false, true);
    assert!(
        run.result.is_err(),
        "the run ends in an error, not a closed job"
    );
    assert_eq!(run.starts.lock().unwrap().len(), 1, "the producer ran once");
    run.assert_both_gone();
    // The job was not closed: it is dispatched and waits for a retry.
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    assert!(records.jobs[run.job.as_str()].outcome.is_none());
}

/// A job another process is running: a worktree on disk and the job lock held. Keep the returned lock
/// for as long as that job runs.
const OTHER_JOB: &str = "20260102-000000-abce";

fn running_elsewhere(athena: &Athena) -> athena_core::state::Lock {
    let other = athena_data::JobId::parse(OTHER_JOB).unwrap();
    let work = athena.state.work_dir(&other);
    std::fs::create_dir_all(&work).unwrap();
    std::fs::write(work.join("x"), vec![1u8; 1000]).unwrap();
    athena
        .state
        .try_lock_job(&other)
        .unwrap()
        .expect("the lock of the other job is free")
}

/// The test configuration allowing `max_in_flight` jobs at once (reserve 10 GB, 1 check slot, no
/// measurement, so T 6 GB and S 0.2 GB).
fn pipelined(max_in_flight: u32) -> String {
    format!(
        "{}\n[drain.pipeline]\nmax_in_flight = {max_in_flight}\n",
        test_config()
    )
}

fn assert_landed(result: anyhow::Result<GoResult>) {
    match result.expect("the job ran") {
        GoResult::Finished(finished) => {
            assert_eq!(finished.state, OutcomeState::Landed, "{}", finished.reason)
        }
        GoResult::Reread(_) => panic!("expected the job to finish"),
    }
}

#[test]
fn in_flight_bound_makes_the_extra_start_wait_and_a_later_start_runs_the_same_job() {
    let fx = Fixture::with_config(&pipelined(2));
    let (athena, job, lines) = go_with_disk(&fx, || {});
    // 25 GB free: floor((25 - 10 - 6) / 6.2) = 1 job fits, and one is running.
    set_free(&athena, 25_000_000_000);
    let running = running_elsewhere(&athena);

    let error = athena
        .go(job.as_str(), AcceptedBy::User, &lines)
        .expect_err("the start waits");
    let low = error
        .downcast_ref::<athena_core::disk::LowDisk>()
        .expect("a hold, not another error");
    assert_eq!(low.free, 25_000_000_000);
    assert!(low.required > low.free, "{low:?}");
    let said = lines_of(&lines);
    let line = said
        .iter()
        .find(|l| l.contains("start held"))
        .unwrap_or_else(|| panic!("no hold line: {said:#?}"));
    assert!(line.contains("design estimate"), "{line}");
    assert!(
        !said.iter().any(|l| l.starts_with("dispatched ")),
        "{said:#?}"
    );
    // Queued, not rejected or failed, and the hold is recorded.
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    let held = &records.jobs[job.as_str()];
    assert_eq!(held.state(), JobState::Proposed);
    assert!(held.job.is_none() && held.outcome.is_none());
    assert_eq!(
        athena_core::disk::read_hold(&athena.state, &job),
        Some(*low)
    );

    // The other job ends: the same job starts and lands.
    drop(running);
    assert_landed(athena.go(job.as_str(), AcceptedBy::User, &lines));
    assert_eq!(athena_core::disk::read_hold(&athena.state, &job), None);
}

#[test]
fn in_flight_bound_lets_a_start_through_when_the_disk_fits_the_jobs_allowed() {
    let fx = Fixture::with_config(&pipelined(2));
    let (athena, job, lines) = go_with_disk(&fx, || {});
    // 40 GB free: floor((40 - 10 - 6) / 6.2) = 3 fit, two are allowed and one is running.
    set_free(&athena, 40_000_000_000);
    let _running = running_elsewhere(&athena);
    assert_landed(athena.go(job.as_str(), AcceptedBy::User, &lines));
}

#[test]
fn in_flight_bound_never_holds_a_job_when_no_other_is_in_flight() {
    let fx = Fixture::with_config(&pipelined(2));
    let (athena, job, lines) = go_with_disk(&fx, || {});
    // 12 GB free: the bound is 0 jobs, but waiting would free nothing.
    set_free(&athena, 12_000_000_000);
    // A leftover of a dead process (no lock held) is not a job in flight.
    let other = athena_data::JobId::parse(OTHER_JOB).unwrap();
    std::fs::create_dir_all(athena.state.work_dir(&other)).unwrap();
    assert_landed(athena.go(job.as_str(), AcceptedBy::User, &lines));
}

#[test]
fn in_flight_bound_does_not_apply_with_max_in_flight_one() {
    let fx = Fixture::new();
    let (athena, job, lines) = go_with_disk(&fx, || {});
    set_free(&athena, 25_000_000_000);
    let _running = running_elsewhere(&athena);
    assert_landed(athena.go(job.as_str(), AcceptedBy::User, &lines));
}

#[test]
fn in_flight_bound_holds_a_start_in_a_drain_without_a_failure_and_a_later_drain_runs_it() {
    let fx = Fixture::with_config(&pipelined(2));
    let scenario = rated_scenario();
    let mut athena = fx.athena(scenario.script());
    athena.state = athena.state.clone().with_free_space(simulated_free);
    let job = queue_steward_request(&athena, "Add a greeting to the README.");
    set_free(&athena, 25_000_000_000);
    let running = running_elsewhere(&athena);

    let lander = RecordingLander::default();
    let steps = real_steps(&athena, &lander);

    let first = drain::drain(&steps, work_everything(), &Quiet).unwrap();
    let text = display::drain(&first);
    assert_eq!(first.jobs.len(), 1, "{text}");
    assert_eq!(first.jobs[0].outcome, "environment: low disk");
    assert_eq!(first.landed, 0);
    let records = Records::load(&fx.git, &fx.head()).unwrap();
    assert_eq!(
        records.jobs[&job].state(),
        JobState::Proposed,
        "still queued"
    );
    assert!(records.jobs[&job].job.is_none(), "never dispatched");

    drop(running);
    let second = drain::drain(&steps, work_everything(), &Quiet).unwrap();
    assert_eq!(second.jobs.len(), 1, "{}", display::drain(&second));
    assert_eq!(second.jobs[0].job, job, "the same job, not a new one");
    assert_eq!(second.landed, 1);
}
