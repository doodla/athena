//! A job that `athena ask --yes`, `retry --yes` or `go` runs is run by a detached worker that outlives the
//! command and whatever started it, is registered as the job's worker while it lives, and leaves an
//! interrupted job for the drain to resume when it dies. These tests run the real binary under the nested
//! marker (a scratch repository, the fake agents), with a test hold (`ATHENA_FAKE_HOLD_DIR`) that keeps a job
//! open, with its worker alive, until a test releases it, so none of them depends on how long anything takes.

mod common;

use athena_agent::fake::FakeAgentDriver;
use athena_cli::drain::{self, Lander, Landing, Limits, RealSteps, Steps};
use athena_core::audience::Page;
use athena_core::state::StateDir;
use athena_core::store::{JobState, Records};
use athena_core::{Athena, Quiet, steward};
use athena_data::JobId;
use athena_data::records::{AcceptedBy, Build, OutcomeState, Role};
use athena_git::Git;
use common::*;
use serde_json::Value;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const NESTED: &str = "20261010-153012-k7q2";

fn athena() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_athena"));
    cmd.env_remove("ATHENA_NESTED")
        .env_remove("ATHENA_SCRATCH_DIR")
        .env_remove("ATHENA_FAKE_HOLD_DIR")
        .env_remove("ATHENA_FREE_BYTES");
    cmd
}

/// The real binary as a nested run: it works in the scratch directory, with fake agents, and holds before
/// the verifier when `hold` is given.
fn nested(fx: &Fixture, scratch: &Path, hold: Option<&Path>) -> Command {
    let mut cmd = athena();
    set_nested(&mut cmd, fx, scratch, hold);
    cmd
}

fn set_nested(cmd: &mut Command, fx: &Fixture, scratch: &Path, hold: Option<&Path>) {
    cmd.current_dir(fx.root())
        .env("ATHENA_NESTED", NESTED)
        .env("ATHENA_SCRATCH_DIR", scratch)
        .stdin(Stdio::null());
    if let Some(dir) = hold {
        cmd.env("ATHENA_FAKE_HOLD_DIR", dir);
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// Runs `cmd` to its end (30 s at most) and returns its exit code, standard output and standard error.
fn run(mut cmd: Command) -> (Option<i32>, String, String) {
    let mut child = cmd
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        if child.try_wait().unwrap().is_some() {
            let out = child.wait_with_output().unwrap();
            return (out.status.code(), text(&out.stdout), text(&out.stderr));
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            panic!("the command did not return within 30 s");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn job_id_of(stdout: &str) -> String {
    stdout
        .lines()
        .find_map(|l| l.strip_prefix("athena · job "))
        .and_then(|l| l.split(' ').next())
        .expect("a job id")
        .to_string()
}

/// A nested `ask` with no `--yes`: the job is proposed and nothing runs.
fn ask(fx: &Fixture, scratch: &Path) -> String {
    let (code, out, err) = run({
        let mut cmd = nested(fx, scratch, None);
        cmd.args(["ask", "write down a note"]);
        cmd
    });
    assert_eq!(code, Some(0), "{err}\n{out}");
    job_id_of(&out)
}

fn json(out: &str) -> Value {
    serde_json::from_str(out).unwrap_or_else(|e| panic!("not JSON ({e}): {out}"))
}

/// The state letter and process group of `pid` from `/proc/<pid>/stat`, or `None` when it is gone.
fn stat_of(pid: u32) -> Option<(char, i32)> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let rest = &stat[stat.rfind(')')? + 1..];
    let mut fields = rest.split_whitespace();
    let state = fields.next()?.chars().next()?;
    fields.next()?;
    Some((state, fields.next()?.parse().ok()?))
}

fn alive(pid: u32) -> bool {
    matches!(stat_of(pid), Some((state, _)) if state != 'Z')
}

/// Kills every process of group `pgid`, as a reclaimed container or a time limit does.
fn kill_group(pgid: u32) {
    const SIGKILL: i32 = 9;
    assert!(
        athena_agent::procs::signal_group(pgid as i32, SIGKILL),
        "no process group {pgid} to kill"
    );
}

fn wait_for(what: &str, secs: u64, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < deadline {
        if done() {
            return;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    panic!("gave up waiting {secs} s for {what}");
}

/// Waits until the job is closed in the scratch repository and returns how it ended.
fn wait_closed(scratch: &Path, job: &str, secs: u64) -> OutcomeState {
    let git = Git::at(scratch.join("repo"));
    let mut ended = None;
    wait_for(&format!("job {job} to close"), secs, || {
        // A read while the worker commits can fail; the next one will not.
        let Ok(Some(head)) = git.head() else {
            return false;
        };
        let Ok(records) = Records::load(&git, &head) else {
            return false;
        };
        if let Some(JobState::Closed(state)) = records.jobs.get(job).map(|j| j.state()) {
            ended = Some(state);
        }
        ended.is_some()
    });
    ended.unwrap()
}

fn state_of_job(scratch: &Path, job: &str) -> JobState {
    let git = Git::at(scratch.join("repo"));
    let records = Records::load(&git, &git.head().unwrap().unwrap()).unwrap();
    records.jobs[job].state()
}

/// A detached `go` of a proposed job, held at its verifier. Returns the started JSON (its `worker_pid`).
fn go_held(fx: &Fixture, scratch: &Path, hold: &Path, job: &str) -> Value {
    let (code, out, err) = run({
        let mut cmd = nested(fx, scratch, Some(hold));
        cmd.args(["go", job, "--json"]);
        cmd
    });
    assert_eq!(code, Some(0), "{err}\n{out}");
    let started = json(&out);
    assert_eq!(started["state"], "started", "{out}");
    wait_for("the worker to reach its verifier", 30, || {
        hold.join("at-verifier").exists()
    });
    started
}

/// Kills the worker group and waits until nothing of it is alive.
fn kill_worker(started: &Value) {
    let pid = started["worker_pid"].as_u64().unwrap() as u32;
    kill_group(pid);
    wait_for("the killed worker to be gone", 10, || {
        !athena_agent::procs::group_alive(pid as i32)
    });
}

/// A job that a worker was running when it was killed: asked, started by `go`, held at its verifier (so it is
/// dispatched, with a kept candidate and a resume mark), and the worker's group killed.
fn interrupted_in_scratch(fx: &Fixture, scratch: &Path) -> String {
    let hold = tempfile::tempdir().unwrap();
    let job = ask(fx, scratch);
    let started = go_held(fx, scratch, hold.path(), &job);
    kill_worker(&started);
    assert_eq!(state_of_job(scratch, &job), JobState::Dispatched);
    job
}

/// The same `Athena` the binary builds for the scratch directories, but in this process, with the fake driver
/// and no hold.
fn in_process_athena(scratch: &Path) -> Athena {
    let state = StateDir::new(scratch.join("state"))
        .with_free_space(athena_core::test_support::plenty_of_space);
    let driver = FakeAgentDriver::deterministic().with_registry(state.registry());
    Athena {
        git: Git::at(scratch.join("repo")),
        state,
        driver: Arc::new(driver),
        capabilities: athena_cli::wiring::capabilities(),
        build: Build {
            version: "0.1.0".into(),
            source_commit: "0".repeat(40),
            dirty: false,
        },
        athena_bin: PathBuf::from("/bin/false"),
        nested: None,
        pinner: Box::new(athena_core::fake::CountingPinner::new(&"a".repeat(40))),
        jev: None,
    }
}

struct StubPage;

impl Page for StubPage {
    fn fetch(&self, _: &str) -> anyhow::Result<String> {
        Ok("<h1>Start here</h1><p>firstmate hands work to agents.</p>".into())
    }
}

#[derive(Default)]
struct RecordingLander(Mutex<Vec<String>>);

impl Lander for RecordingLander {
    fn land(&self, _: &Athena, job: &str, _: &dyn athena_core::Ui) -> Landing {
        self.0.lock().unwrap().push(job.to_string());
        Landing::Landed {
            changed: Vec::new(),
        }
    }
}

fn limits(budget: f64) -> Limits {
    Limits {
        budget_usd: budget,
        target_rating: 4,
        max_jobs: 10,
    }
}

// ---------------------------------------------------------------------------------------------------------

#[test]
fn retry_yes_returns_at_once_with_a_live_worker_in_another_process_group() {
    let fx = Fixture::new();
    let scratch = tempfile::tempdir().unwrap();
    let first = interrupted_in_scratch(&fx, scratch.path());

    // The retry's own run is held at its verifier, so the job is open and its worker alive for as long as
    // this test wants. The caller is a process group of its own, as a time-limited command is.
    let hold = tempfile::tempdir().unwrap();
    let mut caller = nested(&fx, scratch.path(), Some(hold.path()));
    caller
        .args(["retry", &first, "--yes", "--json"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0);
    let mut caller = caller.spawn().unwrap();
    let caller_pid = caller.id();
    wait_for("`retry --yes` to return", 30, || {
        caller.try_wait().unwrap().is_some()
    });
    assert!(
        !hold.path().join("release").exists(),
        "the command returned while the job it started is still held: it did not wait for it"
    );
    let out = caller.wait_with_output().unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}\n{}",
        text(&out.stderr),
        text(&out.stdout)
    );
    let started = json(&text(&out.stdout));
    assert_eq!(started["state"], "started");
    assert_eq!(started["confirmed"], true);
    let job = started["job"].as_str().unwrap().to_string();
    assert_ne!(job, first, "a retry is a new job");
    let worker = started["worker_pid"].as_u64().unwrap() as u32;
    assert_ne!(worker, caller_pid);

    // The worker is alive, in a process group of its own, not the caller's and not this test's.
    let (state, group) = stat_of(worker).expect("the worker is running");
    assert_ne!(state, 'Z', "the worker is alive");
    assert_eq!(group as u32, worker, "it leads a process group of its own");
    assert_ne!(group as u32, caller_pid);
    assert_ne!(
        Some(group),
        stat_of(std::process::id()).map(|(_, g)| g),
        "and not this test's"
    );
    let log = PathBuf::from(started["log"].as_str().unwrap());
    assert!(
        std::fs::read_to_string(&log)
            .unwrap()
            .contains("worker     started job"),
        "the log says the worker began"
    );
    wait_for("the worker to reach its verifier", 30, || {
        hold.path().join("at-verifier").exists()
    });
    assert!(
        !matches!(state_of_job(scratch.path(), &job), JobState::Closed(_)),
        "the job is open while its worker is held"
    );
    // The registry names the worker for the job, so a drain or a retry sees the job as running.
    let registry = in_process_athena(scratch.path()).state.registry();
    assert!(
        registry
            .entries()
            .iter()
            .any(|e| e.job == job && e.pgid as u32 == worker && e.what == "worker"),
        "{:?}",
        registry.entries()
    );

    std::fs::write(hold.path().join("release"), "").unwrap();
    assert_eq!(
        wait_closed(scratch.path(), &job, 60),
        OutcomeState::Landed,
        "after release the worker finishes the job"
    );
    wait_for("the worker to remove its registration", 30, || {
        registry.entries().is_empty()
    });
}

#[test]
fn a_killed_worker_leaves_an_interrupted_job_that_a_drain_pass_resumes_from_the_kept_candidate() {
    let fx = Fixture::new();
    let scratch = tempfile::tempdir().unwrap();
    let job = interrupted_in_scratch(&fx, scratch.path());

    let athena = in_process_athena(scratch.path());
    athena.state.registry().reap();
    assert!(!athena.running(&job), "the killed worker's entry is gone");
    let records = Records::load(&athena.git, &athena.head().unwrap()).unwrap();
    let listed = steward::interrupted_work(&records, &|j| athena.running(j));
    assert_eq!(
        listed.iter().map(|w| w.job.as_str()).collect::<Vec<_>>(),
        [job.as_str()],
        "the job is listed as interrupted"
    );
    let id = JobId::parse(&job).unwrap();
    let mark = athena
        .state
        .read_resume(&id)
        .expect("the worker left a resume mark");
    assert!(
        mark.candidate.candidate_commit.is_some(),
        "and a kept candidate"
    );

    // A drain pass: no one runs `athena retry`.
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
            .map(|i| (i.job.as_str(), i.interrupted))
            .collect::<Vec<_>>(),
        [(job.as_str(), true)]
    );
    let report = drain::drain(&steps, limits(100.0), &Quiet).unwrap();
    assert_eq!(
        report.jobs.len(),
        1,
        "{}",
        athena_cli::display::drain(&report)
    );
    let line = &report.jobs[0];
    assert_eq!(line.item, job);
    assert_ne!(line.job, job, "the retry is a new job");
    assert_eq!(
        line.outcome,
        "passed",
        "{}",
        athena_cli::display::drain(&report)
    );
    let records = Records::load(&athena.git, &athena.head().unwrap()).unwrap();
    let retried = &records.jobs[line.job.as_str()];
    assert_eq!(
        retried.request.as_ref().unwrap().text,
        format!("try again on {job}")
    );
    assert!(
        matches!(retried.state(), JobState::Closed(OutcomeState::Landed)),
        "{:?}",
        retried.state()
    );
    let roles: Vec<Role> = retried.invocations.iter().map(|i| i.role).collect();
    assert!(
        !roles.contains(&Role::Producer) && !roles.contains(&Role::Planner),
        "it resumed from the kept candidate, with no producer or planner run: {roles:?}"
    );
    assert!(roles.contains(&Role::Verifier), "{roles:?}");
    let queue = steps.queue().unwrap();
    assert!(
        queue.items.is_empty(),
        "the interrupted job is not listed again"
    );
}

#[test]
fn ending_the_caller_does_not_stop_the_detached_job() {
    let fx = Fixture::new();
    let scratch = tempfile::tempdir().unwrap();
    let hold = tempfile::tempdir().unwrap();
    let out_file = scratch.path().join("caller-out.json");
    // A time-limited launcher: `sh` runs `athena ask --yes` and then lingers, in a process group of its own.
    let mut caller = Command::new("sh");
    set_nested(&mut caller, &fx, scratch.path(), Some(hold.path()));
    caller
        .env("ATHENA_BIN", env!("CARGO_BIN_EXE_athena"))
        .env("OUT", &out_file)
        .args([
            "-c",
            "\"$ATHENA_BIN\" ask 'write down a note' --yes --json > \"$OUT\"; sleep 60",
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0);
    let mut caller = caller.spawn().unwrap();
    let caller_group = caller.id();
    let mut started = Value::Null;
    wait_for(
        "the command to print its worker",
        60,
        || match std::fs::read_to_string(&out_file)
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        {
            Some(value) => {
                started = value;
                true
            }
            None => false,
        },
    );
    let job = started["job"].as_str().unwrap().to_string();
    let worker = started["worker_pid"].as_u64().unwrap() as u32;
    wait_for("the worker to reach its verifier", 30, || {
        hold.path().join("at-verifier").exists()
    });
    assert!(alive(caller_group), "the caller is still lingering");

    // The caller's whole group is killed, with the job open.
    kill_group(caller_group);
    caller.wait().unwrap();
    assert!(!alive(caller_group), "the caller is gone");
    assert!(alive(worker), "the worker is not");
    let (_, worker_group) = stat_of(worker).unwrap();
    assert_ne!(worker_group as u32, caller_group);
    assert!(!matches!(
        state_of_job(scratch.path(), &job),
        JobState::Closed(_)
    ));

    std::fs::write(hold.path().join("release"), "").unwrap();
    assert_eq!(
        wait_closed(scratch.path(), &job, 60),
        OutcomeState::Landed,
        "the job went on and landed with no caller"
    );
}

#[test]
fn wait_keeps_the_job_in_the_calling_process() {
    let fx = Fixture::new();
    let scratch = tempfile::tempdir().unwrap();
    let (code, out, err) = run({
        let mut cmd = nested(&fx, scratch.path(), None);
        cmd.args(["ask", "write down a note", "--yes", "--wait", "--json"]);
        cmd
    });
    assert_eq!(code, Some(0), "{err}\n{out}");
    let finished = json(&out);
    assert_eq!(finished["state"], "landed", "{out}");
    assert!(finished.get("worker_pid").is_none(), "{out}");
    assert!(
        !scratch.path().join("state/workers").exists(),
        "no worker was started"
    );
    assert_eq!(
        wait_closed(scratch.path(), finished["job"].as_str().unwrap(), 1),
        OutcomeState::Landed,
        "it is already closed when the command returns"
    );
}

#[test]
fn go_refuses_at_once_when_the_kill_switch_is_on() {
    let fx = Fixture::new();
    let scratch = tempfile::tempdir().unwrap();
    let job = ask(&fx, scratch.path());
    std::fs::write(scratch.path().join("state/STOP"), "").unwrap();
    let (code, out, err) = run({
        let mut cmd = nested(&fx, scratch.path(), None);
        cmd.args(["go", &job]);
        cmd
    });
    assert_eq!(code, Some(1), "{err}\n{out}");
    assert!(err.contains("kill switch"), "{err}");
    assert!(
        !scratch.path().join("state/workers").exists(),
        "no worker was started"
    );
    assert!(
        in_process_athena(scratch.path())
            .state
            .registry()
            .entries()
            .is_empty()
    );
    assert_eq!(state_of_job(scratch.path(), &job), JobState::Proposed);
}

#[test]
fn a_start_that_go_refuses_before_dispatch_exits_nonzero_with_the_reason() {
    let fx = Fixture::with_config(&with_min_free_gb(&test_config(), 10));
    let scratch = tempfile::tempdir().unwrap();
    let low_disk = |args: &[&str]| {
        let mut cmd = nested(&fx, scratch.path(), None);
        cmd.env("ATHENA_FREE_BYTES", "9000000000").args(args);
        run(cmd)
    };
    let (code, out, err) = low_disk(&["ask", "write down a note"]);
    assert_eq!(code, Some(0), "{err}\n{out}");
    let job = job_id_of(&out);
    let (code, out, err) = low_disk(&["go", &job]);
    let said = format!("{err}\n{out}");
    assert_eq!(code, Some(1), "{said}");
    assert!(
        said.contains("environment: low disk: 9.0 GB free, 10.0 GB required"),
        "the worker's reason reaches the caller: {said}"
    );
    assert_eq!(
        state_of_job(scratch.path(), &job),
        JobState::Proposed,
        "nothing was dispatched"
    );
    assert!(
        in_process_athena(scratch.path())
            .state
            .registry()
            .entries()
            .is_empty(),
        "and the worker left no entry"
    );
}

#[test]
fn hold_is_refused_while_the_worker_lives_and_accepted_after_it_died() {
    let fx = Fixture::new();
    let scratch = tempfile::tempdir().unwrap();
    let hold = tempfile::tempdir().unwrap();
    let job = ask(&fx, scratch.path());
    let started = go_held(&fx, scratch.path(), hold.path(), &job);

    let hold_job = || {
        let mut cmd = nested(&fx, scratch.path(), None);
        cmd.args(["hold", &job]);
        run(cmd)
    };
    let (code, out, err) = hold_job();
    assert_ne!(code, Some(0), "{out}");
    assert!(err.contains("is running now"), "{err}");

    // The worker is killed and nothing removes its entry. `hold` reaps it itself.
    kill_worker(&started);
    let (code, out, err) = hold_job();
    assert_eq!(code, Some(0), "{err}\n{out}");
    assert!(out.contains("is now on hold"), "{out}");
}

#[test]
fn a_queued_job_with_a_registered_worker_is_not_listed_by_the_drain() {
    let fx = Fixture::new();
    let athena = fx.athena(Scenario::default().script());
    let (job, _) = athena.queue("write down a note").unwrap();
    let lander = RecordingLander::default();
    let steps = RealSteps {
        athena: &athena,
        ui: &Quiet,
        page: &StubPage,
        lander: &lander,
    };
    let listed = |steps: &RealSteps| -> Vec<String> {
        steps
            .queue()
            .unwrap()
            .items
            .iter()
            .map(|i| i.job.clone())
            .collect()
    };
    assert_eq!(listed(&steps), [job.as_str()], "queued, so it is listed");

    let mut worker = Command::new("sleep")
        .arg("30")
        .process_group(0)
        .spawn()
        .unwrap();
    athena
        .state
        .registry()
        .register(worker.id() as i32, job.as_str(), "worker")
        .unwrap();
    assert!(
        listed(&steps).is_empty(),
        "a worker that has begun but not dispatched yet holds the job"
    );
    let _ = worker.kill();
    let _ = worker.wait();
    assert_eq!(
        listed(&steps),
        [job.as_str()],
        "listed again once the worker is dead"
    );
}

/// Counts what a `StartedView` reports and when, among the progress lines.
fn view_events(athena: &Athena, job: &str) -> (Vec<String>, anyhow::Result<()>) {
    let events = Arc::new(Mutex::new(Vec::<String>::new()));
    struct Said(Arc<Mutex<Vec<String>>>);
    impl athena_core::Ui for Said {
        fn line(&self, text: &str) {
            self.0.lock().unwrap().push(format!("line {text}"));
        }
    }
    let seen = events.clone();
    let view = athena_cli::wiring::StartedView::new(Said(events.clone()), move |id: &str| {
        seen.lock().unwrap().push(format!("started {id}"));
    });
    let result = athena
        .go_with_stages(job, AcceptedBy::Flag, &view, &view)
        .map(|_| ());
    let events = events.lock().unwrap().clone();
    (events, result)
}

#[test]
fn the_worker_view_signals_once_after_dispatch_and_not_on_a_refusal() {
    // A run that dispatches: the signal comes once, straight after Athena's own `dispatched` progress line
    // (which the parent's wait depends on, so a change of that line fails here).
    let fx = Fixture::new();
    let athena = fx.athena(Scenario::default().script());
    let job = athena
        .ask("write down a note", &Lines::default())
        .unwrap()
        .job
        .to_string();
    let (events, result) = view_events(&athena, &job);
    result.unwrap();
    let started: Vec<usize> = events
        .iter()
        .enumerate()
        .filter(|(_, e)| e.starts_with("started "))
        .map(|(i, _)| i)
        .collect();
    assert_eq!(started.len(), 1, "once: {events:?}");
    assert_eq!(events[started[0]], format!("started {job}"));
    assert!(
        events[started[0] - 1].starts_with(&format!("line dispatched {job} · prediction commit")),
        "right after the dispatched line: {events:?}"
    );

    // A refusal before dispatch gives no signal.
    let fx = Fixture::new();
    let athena = fx.athena(Scenario::default().script());
    let job = athena
        .ask("write down a note", &Lines::default())
        .unwrap()
        .job
        .to_string();
    std::fs::write(fx.state.path().join("repo/STOP"), "").unwrap();
    let (events, result) = view_events(&athena, &job);
    assert!(result.unwrap_err().to_string().contains("kill switch"));
    assert!(
        !events.iter().any(|e| e.starts_with("started ")),
        "{events:?}"
    );

    // So does a low-disk refusal, which comes after the reading is read but before the dispatch.
    let fx = Fixture::with_config(&with_min_free_gb(&test_config(), 10));
    let mut athena = fx.athena(Scenario::default().script());
    athena.state = athena.state.with_free_space(|_| Ok(9_000_000_000));
    let job = athena
        .ask("write down a note", &Lines::default())
        .unwrap()
        .job
        .to_string();
    let (events, result) = view_events(&athena, &job);
    assert!(result.unwrap_err().to_string().contains("low disk"));
    assert!(
        !events.iter().any(|e| e.starts_with("started ")),
        "{events:?}"
    );
}

#[test]
fn only_the_shared_start_path_spawns_a_worker() {
    // Every command that runs a job reaches `go_and_report`, which starts the worker through the one function
    // `wiring::start_worker`. No command carries a copy of the spawn code.
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let code = |file: &str| -> String {
        std::fs::read_to_string(src.join(file))
            .unwrap()
            .lines()
            .filter(|l| !l.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let mut spawning: Vec<String> = std::fs::read_dir(&src)
        .unwrap()
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".rs"))
        .filter(|name| code(name).contains("spawn_detached("))
        .collect();
    spawning.sort();
    assert_eq!(
        spawning,
        ["drain.rs", "wiring.rs"],
        "the files that start a detached process"
    );
    for file in ["main.rs", "commands.rs"] {
        assert!(
            !code(file).contains("spawn_detached"),
            "{file} holds no spawn code"
        );
    }
    assert_eq!(
        code("main.rs").matches("wiring::start_worker(").count(),
        1,
        "main.rs starts a worker in one place"
    );
    assert!(!code("commands.rs").contains("start_worker"));
    // The five commands that run a job all go through the one start function.
    let main = code("main.rs");
    assert_eq!(
        main.matches("go_and_report(").count(),
        3,
        "the definition and two callers"
    );
    for command in ["commands::ask", "commands::retry", "commands::go("] {
        assert!(main.contains(command), "{command}");
    }
    assert_eq!(
        main.matches("show_proposal(&athena, proposal, yes, json, wait)")
            .count(),
        2,
        "accept-proposal and approve-work"
    );
    let commands = code("commands.rs");
    assert_eq!(
        commands
            .matches("show_proposal(&athena, proposal, yes, json, wait)")
            .count(),
        2,
        "ask and retry"
    );
}
