//! A job run is detached from the command that starts it. `go`, and `ask`, `retry` and `approve-work` with
//! `--yes`, hand a proposed job to a worker in its own session and return at once, so the job's lifetime is
//! not the caller's: a caller with a time limit, a hangup or a killed process group does not stop it. The
//! built binary runs under the nested marker with a scratch directory, so the agents are the deterministic
//! fakes while the detach, the job run and the records are real. `athena drain`, the longest run, is detached
//! the same way: it hands the drain to a worker in its own session, which outlives a launcher that is killed.

mod common;

use athena_agent::fake::FakeAgentDriver;
use athena_cli::drain::{self, DrainState, PidRecord, Procs, RealProcs, Stop};
use athena_core::run::GoResult;
use athena_core::state::{StateDir, WORKER_END, WORKER_START};
use athena_core::store::{JobState, Records};
use athena_core::{Athena, Quiet};
use athena_data::records::{
    AcceptedBy, AnyRecord, Build, OutcomeState, OwnerBrief, Reference, Request, WorkItem,
    WorkItemKind,
};
use athena_data::roles::Ladder;
use athena_data::{JobId, RecordId};
use athena_git::Git;
use common::*;
use rustix::process::{Pid, Signal};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

const ITEM: &str = "20261015-003903-khz6";
const CITED_JOB: &str = "20261010-153012-k7q2";

fn at() -> jiff::Timestamp {
    "2026-10-15T00:39:03Z".parse().unwrap()
}

fn commit(fx: &Fixture, records: &[AnyRecord], message: &str) {
    for record in records {
        write(fx.root(), &[(&record.canonical_path(), &record.to_json())]);
    }
    fx.git.run(["add", "-A"]).unwrap();
    fx.git.run(["commit", "-q", "-m", message]).unwrap();
}

/// A repository holding a steward proposal that `approve-work` turns into a job.
fn seeded() -> Fixture {
    let fx = Fixture::new();
    let item = AnyRecord::WorkItem(Box::new(WorkItem {
        id: RecordId::parse(ITEM).unwrap(),
        at: at(),
        role: "steward".into(),
        kind: WorkItemKind::Proposal,
        key: format!("proposal:{ITEM}"),
        title: "Make readers see the cited records".into(),
        rung: Ladder::DesignDecisions,
        source: Reference::path("src/lib.rs"),
        evidence: vec![
            Reference::job(&JobId::parse(CITED_JOB).unwrap()),
            Reference::path("records/jobs"),
        ],
        brief: Some(OwnerBrief {
            question: "Should readers see the cited records?".into(),
            if_yes: "A request copies the cited content.".into(),
            if_no: "Readers stay blind to records.".into(),
            cost: "One more job.".into(),
            recommendation: "Yes: readers cannot see records otherwise.".into(),
        }),
    }));
    let cited = AnyRecord::Request(Request {
        job: JobId::parse(CITED_JOB).unwrap(),
        text: "Add the frobnicate option to the exporter.".into(),
        received_at: at(),
        channel: "cli".into(),
    });
    commit(&fx, &[item, cited], "Seed a steward proposal");
    fx
}

/// A repository holding one job that failed (its producer changed nothing).
fn a_failed_job() -> (Fixture, String) {
    let fx = Fixture::new();
    let idle = Scenario {
        edits: vec![],
        ..Scenario::default()
    };
    let athena = fx.athena(idle.script());
    let job = athena
        .ask("add a greeting", &Lines::default())
        .unwrap()
        .job
        .to_string();
    match athena
        .go(&job, AcceptedBy::User, &Lines::default())
        .unwrap()
    {
        GoResult::Finished(f) => assert_eq!(f.state, OutcomeState::Failed),
        other => panic!("expected a finished job, got {other:?}"),
    }
    drop(athena);
    fx.git.run(["add", "-A"]).unwrap();
    let _ = fx.git.run(["commit", "-q", "-m", "keep the records"]);
    (fx, job)
}

/// The built binary under the nested marker, working in the persistent scratch directory `scratch`.
fn nested_command(root: &Path, scratch: &Path, args: &[&str]) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_athena"));
    cmd.current_dir(root)
        .env("ATHENA_NESTED", CITED_JOB)
        .env("ATHENA_SCRATCH_DIR", scratch)
        .env_remove("CI")
        .env_remove("ATHENA_JOB_WORKER")
        .env_remove("ATHENA_DRAIN_WORKER")
        .args(args)
        .stdin(Stdio::null());
    cmd
}

fn nested(root: &Path, scratch: &Path, args: &[&str]) -> Output {
    nested_command(root, scratch, args).output().unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn job_id_of(stdout: &str) -> String {
    stdout
        .lines()
        .find_map(|l| l.strip_prefix("athena · job "))
        .and_then(|l| l.split(' ').next())
        .expect("a job id")
        .to_string()
}

/// `ask` without `--yes`: the job, proposed, in the scratch repository.
fn proposed_job(root: &Path, scratch: &Path) -> String {
    let ask = nested(root, scratch, &["ask", "write down a note"]);
    assert_eq!(ask.status.code(), Some(0), "{}", text(&ask.stderr));
    job_id_of(&text(&ask.stdout))
}

fn log_of(scratch: &Path, job: &str) -> PathBuf {
    StateDir::new(scratch.join("state")).worker_log(&JobId::parse(job).unwrap())
}

fn scratch_records(scratch: &Path) -> Records {
    let git = Git::at(scratch.join("repo"));
    let head = git.head().unwrap().unwrap();
    Records::load(&git, &head).unwrap()
}

fn job_state(scratch: &Path, job: &str) -> JobState {
    let records = scratch_records(scratch);
    let id = records.resolve(job).unwrap();
    records.jobs.get(id.as_str()).unwrap().state()
}

fn accepted_by(scratch: &Path, job: &str) -> Option<AcceptedBy> {
    let records = scratch_records(scratch);
    let id = records.resolve(job).unwrap();
    records
        .jobs
        .get(id.as_str())
        .unwrap()
        .job
        .as_ref()
        .and_then(|j| j.accepted_by)
}

/// The `N` of the `worker pid N · job J · log L` line a detached start prints, with the job and the log.
fn worker_line(stdout: &str) -> (u32, String, String) {
    let line = stdout
        .lines()
        .find(|l| l.starts_with("worker pid "))
        .unwrap_or_else(|| panic!("no `worker pid` line in:\n{stdout}"));
    let parts: Vec<&str> = line.split(" · ").collect();
    assert_eq!(parts.len(), 3, "{line}");
    let pid = parts[0]
        .strip_prefix("worker pid ")
        .unwrap()
        .parse()
        .unwrap();
    let job = parts[1].strip_prefix("job ").unwrap().to_string();
    let log = parts[2].strip_prefix("log ").unwrap().to_string();
    (pid, job, log)
}

/// The pid and the session in the worker's first log line, `athena worker: pid P, session S`.
fn start_line(log_text: &str) -> Option<(u32, u32)> {
    let rest = log_text
        .lines()
        .find_map(|l| l.strip_prefix(WORKER_START))?;
    let (pid, session) = rest.split_once(", session ")?;
    Some((pid.parse().ok()?, session.trim().parse().ok()?))
}

fn read_log(log: &Path) -> String {
    std::fs::read_to_string(log).unwrap_or_default()
}

/// Waits (at most 120 s) until the worker's log has its end line; returns the log. Panics with the log.
fn wait_for_worker_end(log: &Path) -> String {
    let deadline = Instant::now() + Duration::from_secs(120);
    loop {
        let text = read_log(log);
        if text.contains(WORKER_END) {
            return text;
        }
        assert!(
            Instant::now() < deadline,
            "the worker did not end within 120 s; log {}:\n{text}",
            log.display()
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Waits (at most 120 s) until the worker's log has its start line; returns the pid and the session.
fn wait_for_worker_start(log: &Path) -> (u32, u32) {
    let deadline = Instant::now() + Duration::from_secs(120);
    loop {
        let text = read_log(log);
        if let Some(found) = start_line(&text) {
            return found;
        }
        assert!(
            Instant::now() < deadline,
            "the worker wrote no start line within 120 s; log:\n{text}"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn exit_code_of(log_text: &str) -> String {
    log_text
        .lines()
        .rev()
        .find_map(|l| l.strip_prefix(WORKER_END))
        .unwrap_or_else(|| panic!("no end line in:\n{log_text}"))
        .trim()
        .to_string()
}

/// Kills every recorded worker that has not written its end line, when the test ends (also when it fails),
/// so a failing test leaves no worker running in a session of its own. Declare it after the temporary
/// directories so it drops first.
#[derive(Default)]
struct Workers {
    recorded: Vec<(u32, PathBuf)>,
    launcher: Option<u32>,
}

impl Workers {
    fn note(&mut self, pid: u32, log: &Path) {
        self.recorded.push((pid, log.to_path_buf()));
    }
}

impl Drop for Workers {
    fn drop(&mut self) {
        let kill = |pid: u32| {
            if let Some(pid) = i32::try_from(pid).ok().and_then(Pid::from_raw) {
                let _ = rustix::process::kill_process_group(pid, Signal::KILL);
                for _ in 0..250 {
                    if rustix::process::test_kill_process(pid).is_err() {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(20));
                }
            }
        };
        if let Some(pid) = self.launcher {
            kill(pid);
        }
        for (pid, log) in &self.recorded {
            if !read_log(log).contains(WORKER_END) {
                kill(*pid);
            }
        }
    }
}

/// Runs `args` (a command that runs a job) and checks the detached start: it exits 0, prints the worker
/// pid, the job and the log, says on stderr once what it did, and the worker is a session leader in a
/// session other than this process's. Waits for the worker's end line. Returns the job id and the log text.
fn assert_detached_start(root: &Path, scratch: &Path, args: &[&str]) -> (String, String) {
    let mut workers = Workers::default();
    let out = nested(root, scratch, args);
    let (stdout, stderr) = (text(&out.stdout), text(&out.stderr));
    assert_eq!(out.status.code(), Some(0), "{args:?}\n{stderr}\n{stdout}");
    let (pid, job, log) = worker_line(&stdout);
    let log = PathBuf::from(log);
    workers.note(pid, &log);
    assert_eq!(log, log_of(scratch, &job), "{stdout}");

    assert_eq!(
        stderr.matches("in a detached worker").count(),
        1,
        "{args:?}\n{stderr}"
    );
    for needle in [
        format!("pid {pid}"),
        format!("kill -0 {pid}"),
        log.display().to_string(),
        "athena status".to_string(),
        format!("athena retry {job}"),
    ] {
        assert!(
            stderr.contains(&needle),
            "{needle:?} missing from:\n{stderr}"
        );
    }
    for banned in ["in the foreground", "nohup", "in this process"] {
        assert!(!stderr.contains(banned), "{banned:?} in:\n{stderr}");
    }

    let log_text = wait_for_worker_end(&log);
    let (started_pid, session) = start_line(&log_text).expect("a start line");
    assert_eq!(
        started_pid, pid,
        "the pid the command printed is the worker's"
    );
    assert_eq!(session, pid, "the worker leads its own session");
    let ours = rustix::process::getsid(None)
        .unwrap()
        .as_raw_nonzero()
        .get() as u32;
    assert_ne!(
        session, ours,
        "the worker is in another session than the caller"
    );
    let first = log_text.lines().next().unwrap();
    assert!(first.starts_with(WORKER_START), "{log_text}");
    (job, log_text)
}

#[test]
fn every_run_command_starts_a_detached_session_leader_worker_and_returns() {
    // go
    let fx = Fixture::new();
    let scratch = tempfile::tempdir().unwrap();
    let job = proposed_job(fx.root(), scratch.path());
    let (_, log) = assert_detached_start(fx.root(), scratch.path(), &["go", &job]);
    assert_eq!(exit_code_of(&log), "0", "{log}");
    assert!(scratch.path().join("repo/FAKE-CHANGE.md").exists());

    // ask --yes
    let fx = Fixture::new();
    let scratch = tempfile::tempdir().unwrap();
    let (job, log) = assert_detached_start(
        fx.root(),
        scratch.path(),
        &["ask", "write down a note", "--yes"],
    );
    assert_eq!(exit_code_of(&log), "0", "{log}");
    assert_eq!(
        job_state(scratch.path(), &job),
        JobState::Closed(OutcomeState::Landed)
    );

    // retry --yes
    let (fx, failed) = a_failed_job();
    let scratch = tempfile::tempdir().unwrap();
    assert_detached_start(fx.root(), scratch.path(), &["retry", &failed, "--yes"]);

    // approve-work --yes
    let fx = seeded();
    let scratch = tempfile::tempdir().unwrap();
    assert_detached_start(fx.root(), scratch.path(), &["approve-work", ITEM, "--yes"]);
}

#[test]
fn a_job_survives_the_death_of_its_launcher() {
    let fx = Fixture::new();
    let scratch = tempfile::tempdir().unwrap();
    let outdir = tempfile::tempdir().unwrap();
    let job = proposed_job(fx.root(), scratch.path());
    let outfile = outdir.path().join("launcher.out");
    let mut workers = Workers::default();

    // A launcher in its own process group: it runs `athena go`, then stays alive, as a caller with a time
    // limit does until the limit comes.
    let mut launcher = Command::new("sh");
    launcher
        .arg("-c")
        .arg(r#""$0" go "$1" > "$2" 2>&1; exec sleep 600"#)
        .arg(env!("CARGO_BIN_EXE_athena"))
        .arg(&job)
        .arg(&outfile)
        .current_dir(fx.root())
        .env("ATHENA_NESTED", CITED_JOB)
        .env("ATHENA_SCRATCH_DIR", scratch.path())
        .env_remove("CI")
        .env_remove("ATHENA_JOB_WORKER")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0);
    let mut launcher = launcher.spawn().unwrap();
    let launcher_pid = launcher.id();
    workers.launcher = Some(launcher_pid);

    // The command has returned once its output names the worker.
    let deadline = Instant::now() + Duration::from_secs(120);
    let said = loop {
        let said = std::fs::read_to_string(&outfile).unwrap_or_default();
        if said.contains("worker pid ") {
            break said;
        }
        assert!(Instant::now() < deadline, "no worker pid line in:\n{said}");
        std::thread::sleep(Duration::from_millis(50));
    };
    let (pid, _, log) = worker_line(&said);
    let log = PathBuf::from(log);
    workers.note(pid, &log);
    let (_, session) = wait_for_worker_start(&log);
    assert_eq!(session, pid);
    let group_of = |pid: u32| {
        rustix::process::getpgid(Pid::from_raw(pid as i32))
            .unwrap()
            .as_raw_nonzero()
            .get() as u32
    };
    assert_eq!(group_of(launcher_pid), launcher_pid);
    assert_ne!(
        group_of(pid),
        group_of(launcher_pid),
        "the worker is not in the launcher's group"
    );

    // The launcher dies with its whole group, as a time limit or a reclaim would end it.
    rustix::process::kill_process_group(Pid::from_raw(launcher_pid as i32).unwrap(), Signal::KILL)
        .unwrap();
    let _ = launcher.wait();

    let log_text = wait_for_worker_end(&log);
    assert_eq!(exit_code_of(&log_text), "0", "{log_text}");
    assert!(scratch.path().join("repo/FAKE-CHANGE.md").exists());
    let landed = Git::at(scratch.path().join("repo"))
        .run(["log", "-3", "--format=%B"])
        .unwrap();
    assert!(landed.contains("Athena-Verified-Content"), "{landed}");
    assert_eq!(
        job_state(scratch.path(), &job),
        JobState::Closed(OutcomeState::Landed),
        "the job reached a closing record, it is not left dispatched"
    );
}

/// An `Athena` over a scratch directory's repository and state, as the command opens it, for reading status.
fn scratch_athena(scratch: &Path) -> Athena {
    let state = StateDir::new(scratch.join("state"));
    Athena {
        git: Git::at(scratch.join("repo")),
        driver: std::sync::Arc::new(
            FakeAgentDriver::deterministic().with_registry(state.registry()),
        ),
        state,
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

#[test]
fn a_worker_that_ends_before_dispatch_shows_as_ended_in_status() {
    // A disk minimum with simulated free space below it: the worker is refused before it dispatches.
    let fx = Fixture::with_config(&with_min_free_gb(&test_config(), 10));
    let scratch = tempfile::tempdir().unwrap();
    let job = {
        let ask = nested_command(fx.root(), scratch.path(), &["ask", "write down a note"])
            .env("ATHENA_FREE_BYTES", "9000000000")
            .output()
            .unwrap();
        job_id_of(&text(&ask.stdout))
    };
    let mut workers = Workers::default();
    let out = nested_command(fx.root(), scratch.path(), &["go", &job])
        .env("ATHENA_FREE_BYTES", "9000000000")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    let (pid, _, log) = worker_line(&text(&out.stdout));
    let log = PathBuf::from(log);
    workers.note(pid, &log);
    let log_text = wait_for_worker_end(&log);
    assert_eq!(exit_code_of(&log_text), "1", "{log_text}");

    let athena = scratch_athena(scratch.path());
    let status = athena.status().unwrap();
    let line = status
        .open
        .iter()
        .find(|l| l.id == job)
        .unwrap_or_else(|| panic!("the job is open: {:?}", status.open));
    assert_eq!(
        line.state, "proposed",
        "refused before dispatch, not running"
    );
    let note = line.worker.clone().expect("a worker note");
    for needle in [
        "worker ended, exit code 1",
        "low disk",
        &log.display().to_string(),
    ] {
        assert!(note.contains(needle), "{needle:?} missing from {note:?}");
    }
    let trace = athena.trace(&job).unwrap();
    assert_eq!(trace.state, "proposed");
    assert_eq!(trace.worker.as_deref(), Some(note.as_str()));
    // The same note is in the printed status line and the trace.
    let shown = athena_cli::display::trace(&trace);
    assert!(shown.contains(&note), "{shown}");
}

#[test]
fn status_shows_an_ended_worker_only_for_a_proposed_job_nothing_holds() {
    let fx = Fixture::new();
    let athena = fx.athena(Scenario::default().script());
    let job = athena.ask("add a greeting", &Lines::default()).unwrap().job;
    let log = athena.state.worker_log(&job);
    std::fs::create_dir_all(log.parent().unwrap()).unwrap();
    std::fs::write(
        &log,
        format!("{WORKER_START}7, session 7\nerror: the paused line is not run\n{WORKER_END}1\n"),
    )
    .unwrap();
    let worker_of = |athena: &Athena| {
        athena
            .status()
            .unwrap()
            .open
            .into_iter()
            .find(|l| l.id == job.as_str())
            .and_then(|l| l.worker)
    };
    let note = worker_of(&athena).expect("the note of the ended worker");
    assert!(
        note.contains("exit code 1: error: the paused line is not run"),
        "{note}"
    );
    assert!(note.contains(&log.display().to_string()), "{note}");

    // A process holds the job: a worker is at work, the note stays away.
    {
        let _lock = athena.state.try_lock_job(&job).unwrap().unwrap();
        assert_eq!(worker_of(&athena), None);
    }
    assert!(worker_of(&athena).is_some());

    // A newer start line: a worker started again and has not ended.
    let mut more = read_log(&log);
    more.push_str(&format!("{WORKER_START}9, session 9\n"));
    std::fs::write(&log, more).unwrap();
    assert_eq!(worker_of(&athena), None);

    // A closed job has no note, whatever its log says.
    let (fx, failed) = a_failed_job();
    let athena = fx.athena(Scenario::default().script());
    let failed = JobId::parse(&failed).unwrap();
    let log = athena.state.worker_log(&failed);
    std::fs::create_dir_all(log.parent().unwrap()).unwrap();
    std::fs::write(&log, format!("{WORKER_START}7, session 7\n{WORKER_END}1\n")).unwrap();
    let status = athena.status().unwrap();
    let line = status
        .recent
        .iter()
        .find(|l| l.id == failed.as_str())
        .expect("the failed job is listed");
    assert_ne!(line.state, "proposed");
    assert_eq!(line.worker, None);
}

#[test]
fn status_shows_an_ended_worker_for_a_queued_job() {
    // A worker that ends in its reading step leaves the job queued; the note says why and where the log is.
    let fx = Fixture::new();
    let athena = fx.athena(Scenario::default().script());
    let (job, _) = athena.queue("add a greeting").unwrap();
    let log = athena.state.worker_log(&job);
    std::fs::create_dir_all(log.parent().unwrap()).unwrap();
    std::fs::write(
        &log,
        format!("{WORKER_START}7, session 7\nerror: the reader refused\n{WORKER_END}1\n"),
    )
    .unwrap();
    let line = |athena: &Athena| {
        athena
            .status()
            .unwrap()
            .open
            .into_iter()
            .find(|l| l.id == job.as_str())
            .expect("the queued job is open")
    };
    let open = line(&athena);
    assert_eq!(open.state, "queued");
    let note = open.worker.expect("the note of the ended worker");
    assert!(
        note.contains("exit code 1: error: the reader refused"),
        "{note}"
    );
    assert!(note.contains(&log.display().to_string()), "{note}");
    let trace = athena.trace(job.as_str()).unwrap();
    assert_eq!(trace.state, "queued");
    assert_eq!(trace.worker.as_deref(), Some(note.as_str()));

    // A process holds the job (a worker reads it now): no note.
    {
        let _lock = athena.state.try_lock_job(&job).unwrap().unwrap();
        assert_eq!(line(&athena).worker, None);
    }
}

/// The subjects of the commits in the scratch repository, newest first.
fn commit_subjects(scratch: &Path) -> Vec<String> {
    Git::at(scratch.join("repo"))
        .run(["log", "--format=%s"])
        .unwrap()
        .lines()
        .map(str::to_string)
        .collect()
}

/// Where in `log_text` the reading of `job` was printed (`athena · job J`), if it was.
fn reading_text_in(log_text: &str, job: &str) -> Option<usize> {
    log_text.find(&format!("athena · job {job}"))
}

#[test]
fn retry_yes_records_the_request_first_and_reads_in_a_detached_worker() {
    // The stage before the run, the reading, is not tied to the launcher either: the command records the
    // request as a queued job, starts the worker and returns, with nothing read in its own process.
    let (fx, failed) = a_failed_job();
    let scratch = tempfile::tempdir().unwrap();
    let mut workers = Workers::default();
    let out = nested(fx.root(), scratch.path(), &["retry", &failed, "--yes"]);
    let (stdout, stderr) = (text(&out.stdout), text(&out.stderr));
    assert_eq!(out.status.code(), Some(0), "{stderr}\n{stdout}");
    let (pid, job, log) = worker_line(&stdout);
    let log = PathBuf::from(log);
    workers.note(pid, &log);
    assert_ne!(job, failed);
    assert_eq!(log, log_of(scratch.path(), &job), "{stdout}");
    // The reading is not on this command's output: the worker reads it.
    assert!(
        !stdout.lines().any(|l| l.starts_with("athena · job ")),
        "the command read in its own process:\n{stdout}"
    );
    assert_eq!(
        stderr.matches("in a detached worker").count(),
        1,
        "{stderr}"
    );
    for needle in [
        format!("pid {pid}"),
        format!("kill -0 {pid}"),
        log.display().to_string(),
        "athena status".to_string(),
        format!("athena retry {job}"),
        format!("athena go {job}"),
        "athena drain".to_string(),
    ] {
        assert!(
            stderr.contains(&needle),
            "{needle:?} missing from:\n{stderr}"
        );
    }
    for banned in ["in the foreground", "nohup", "in this process"] {
        assert!(!stderr.contains(banned), "{banned:?} in:\n{stderr}");
    }
    // The request is on record by the time the command has returned.
    let request = scratch_records(scratch.path())
        .jobs
        .get(&job)
        .and_then(|j| j.request.clone())
        .expect("the request is recorded");
    assert_eq!(request.text, format!("try again on {failed}"));

    // The worker, alone in its session, reads and then runs: start line, reading, end line, in that order.
    let log_text = wait_for_worker_end(&log);
    let (started_pid, session) = start_line(&log_text).expect("a start line");
    assert_eq!((started_pid, session), (pid, pid), "{log_text}");
    assert_ne!(session, our_session());
    let start = log_text.find(WORKER_START).unwrap();
    let read =
        reading_text_in(&log_text, &job).unwrap_or_else(|| panic!("no reading in:\n{log_text}"));
    let end = log_text.rfind(WORKER_END).unwrap();
    assert!(start < read && read < end, "{log_text}");
    assert_eq!(exit_code_of(&log_text), "0", "{log_text}");
    assert_eq!(
        job_state(scratch.path(), &job),
        JobState::Closed(OutcomeState::Landed)
    );
    assert_eq!(accepted_by(scratch.path(), &job), Some(AcceptedBy::Flag));

    // The request was committed before the reading: the queue commit is older than the read commit.
    let subjects = commit_subjects(scratch.path());
    let position = |prefix: &str| {
        subjects
            .iter()
            .position(|s| s.starts_with(prefix))
            .unwrap_or_else(|| panic!("no {prefix:?} in {subjects:#?}"))
    };
    let queued = position(&format!("Queue a request: try again on {failed}"));
    let read = position("Read a request");
    assert!(read < queued, "newest first: {subjects:#?}");
}

#[test]
fn a_flag_worker_reads_a_queued_job_and_runs_it_but_a_user_worker_only_reads_it() {
    let queue_job = |root: &Path, scratch: &Path| {
        let out = nested(
            root,
            scratch,
            &["ask", "--later", "--json", "write down a note"],
        );
        assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
        let value: serde_json::Value = serde_json::from_str(&text(&out.stdout)).unwrap();
        value["job"].as_str().unwrap().to_string()
    };

    // The flag kind (what `ask --yes` and `retry --yes` start): the reading is printed and the job runs.
    let fx = Fixture::new();
    let scratch = tempfile::tempdir().unwrap();
    let job = queue_job(fx.root(), scratch.path());
    assert_eq!(job_state(scratch.path(), &job), JobState::Queued);
    let out = nested_command(fx.root(), scratch.path(), &["go", &job])
        .env("ATHENA_JOB_WORKER", "flag")
        .output()
        .unwrap();
    let (stdout, stderr) = (text(&out.stdout), text(&out.stderr));
    assert_eq!(out.status.code(), Some(0), "{stderr}\n{stdout}");
    let read = reading_text_in(&stdout, &job).unwrap_or_else(|| panic!("no reading in:\n{stdout}"));
    assert!(stderr.contains(&format!("{WORKER_END}0")), "{stderr}");
    assert!(read < stdout.len());
    assert_eq!(
        job_state(scratch.path(), &job),
        JobState::Closed(OutcomeState::Landed)
    );
    assert_eq!(accepted_by(scratch.path(), &job), Some(AcceptedBy::Flag));
    assert!(scratch.path().join("repo/FAKE-CHANGE.md").exists());

    // The user kind (`athena go`): the queued job is only read; running it takes a second, accepted `go`.
    let fx = Fixture::new();
    let scratch = tempfile::tempdir().unwrap();
    let job = queue_job(fx.root(), scratch.path());
    let out = nested_command(fx.root(), scratch.path(), &["go", &job])
        .env("ATHENA_JOB_WORKER", "user")
        .output()
        .unwrap();
    let (stdout, stderr) = (text(&out.stdout), text(&out.stderr));
    assert_eq!(out.status.code(), Some(2), "{stderr}\n{stdout}");
    assert!(reading_text_in(&stdout, &job).is_some(), "{stdout}");
    assert_eq!(job_state(scratch.path(), &job), JobState::Proposed);
    assert!(!scratch.path().join("repo/FAKE-CHANGE.md").exists());
}

#[test]
fn a_refusal_before_the_reading_exits_1_at_once_and_starts_no_worker() {
    let refused = |fx: &Fixture, scratch: &Path, args: &[&str], needle: &str| {
        let out = nested(fx.root(), scratch, args);
        let (stdout, stderr) = (text(&out.stdout), text(&out.stderr));
        assert_eq!(out.status.code(), Some(1), "{args:?}\n{stderr}\n{stdout}");
        assert!(
            stderr.contains(needle),
            "{needle:?} missing from:\n{stderr}"
        );
        assert!(!stdout.contains("worker pid"), "{stdout}");
        assert!(!stderr.contains("in a detached worker"), "{stderr}");
        assert!(!scratch.join("state/workers").exists());
    };

    // The kill switch: `ask --yes` and `retry --yes` are refused with nothing recorded.
    let (fx, failed) = a_failed_job();
    let scratch = tempfile::tempdir().unwrap();
    queue(fx.root(), scratch.path(), "write down a first note");
    let jobs = scratch_records(scratch.path()).request_jobs().len();
    std::fs::write(scratch.path().join("state/STOP"), "").unwrap();
    refused(
        &fx,
        scratch.path(),
        &["ask", "write down a note", "--yes"],
        "the kill switch is on",
    );
    refused(
        &fx,
        scratch.path(),
        &["retry", &failed, "--yes"],
        "the kill switch is on",
    );
    assert_eq!(scratch_records(scratch.path()).request_jobs().len(), jobs);

    // A job that cannot be tried again is refused at once too.
    let scratch = tempfile::tempdir().unwrap();
    refused(
        &fx,
        scratch.path(),
        &["retry", "20200101-000000-zzzz", "--yes"],
        "20200101-000000-zzzz",
    );

    // A budget that cannot pay for the reading and the run: refused before the reading, no worker started.
    let fx = Fixture::with_config(&with_job_usd(&test_config(), "0.01"));
    let scratch = tempfile::tempdir().unwrap();
    refused(
        &fx,
        scratch.path(),
        &["ask", "write down a note", "--yes"],
        "job_usd",
    );
}

#[test]
fn foreground_runs_the_job_in_this_process() {
    let fx = Fixture::new();
    let scratch = tempfile::tempdir().unwrap();
    let job = proposed_job(fx.root(), scratch.path());
    let out = nested(fx.root(), scratch.path(), &["go", &job, "--foreground"]);
    let (stdout, stderr) = (text(&out.stdout), text(&out.stderr));
    assert_eq!(out.status.code(), Some(0), "{stderr}");
    assert!(scratch.path().join("repo/FAKE-CHANGE.md").exists());
    assert!(!stdout.contains("worker pid"), "{stdout}");
    assert!(
        stderr.contains("in this process, in the foreground"),
        "{stderr}"
    );
    assert!(!scratch.path().join("state/workers").exists());
}

#[test]
fn worker_mode_runs_in_process_and_keeps_the_accepted_by() {
    // The marker the parent sets: `go` runs the job here, does not start another worker, and says nothing
    // of a worker pid.
    let fx = Fixture::new();
    let scratch = tempfile::tempdir().unwrap();
    let job = proposed_job(fx.root(), scratch.path());
    let out = nested_command(fx.root(), scratch.path(), &["go", &job])
        .env("ATHENA_JOB_WORKER", "user")
        .output()
        .unwrap();
    let (stdout, stderr) = (text(&out.stdout), text(&out.stderr));
    assert_eq!(out.status.code(), Some(0), "{stderr}");
    assert!(!stdout.contains("worker pid"), "{stdout}");
    assert!(!stderr.contains("in a detached worker"), "{stderr}");
    assert!(
        !stderr.contains("runs the whole job"),
        "no notice in a worker: {stderr}"
    );
    assert!(stderr.contains(WORKER_START), "{stderr}");
    assert!(stderr.contains(&format!("{WORKER_END}0")), "{stderr}");
    assert!(scratch.path().join("repo/FAKE-CHANGE.md").exists());
    assert!(!scratch.path().join("state/workers").exists());
    assert_eq!(accepted_by(scratch.path(), &job), Some(AcceptedBy::User));

    // The flag kind rides in the marker.
    let fx = Fixture::new();
    let scratch = tempfile::tempdir().unwrap();
    let job = proposed_job(fx.root(), scratch.path());
    let out = nested_command(fx.root(), scratch.path(), &["go", &job])
        .env("ATHENA_JOB_WORKER", "flag")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    assert_eq!(accepted_by(scratch.path(), &job), Some(AcceptedBy::Flag));

    // A worker that `ask --yes` started keeps the flag kind too.
    let fx = Fixture::new();
    let scratch = tempfile::tempdir().unwrap();
    let (job, log) = assert_detached_start(
        fx.root(),
        scratch.path(),
        &["ask", "write down a note", "--yes"],
    );
    assert_eq!(exit_code_of(&log), "0", "{log}");
    assert_eq!(accepted_by(scratch.path(), &job), Some(AcceptedBy::Flag));
}

#[test]
fn json_closed_and_unknown_jobs_keep_their_outputs() {
    let fx = Fixture::new();
    let scratch = tempfile::tempdir().unwrap();
    let job = proposed_job(fx.root(), scratch.path());
    let out = nested(fx.root(), scratch.path(), &["go", &job, "--json"]);
    let (stdout, stderr) = (text(&out.stdout), text(&out.stderr));
    assert_eq!(out.status.code(), Some(0), "{stderr}");
    let value: serde_json::Value = serde_json::from_str(&stdout)
        .unwrap_or_else(|e| panic!("stdout is not one JSON value ({e}):\n{stdout}"));
    assert!(value.get("job").is_some() && value.get("state").is_some());
    assert!(!stdout.contains("worker pid"), "{stdout}");
    assert!(
        stderr.contains("in this process, in the foreground"),
        "{stderr}"
    );
    assert!(!scratch.path().join("state/workers").exists());

    // The job is closed now: the same error as before, and no worker.
    let again = nested(fx.root(), scratch.path(), &["go", &job]);
    let stderr = text(&again.stderr);
    assert_ne!(again.status.code(), Some(0));
    assert!(stderr.contains("already closed"), "{stderr}");
    assert!(!stderr.contains("detached worker"), "{stderr}");

    let unknown = nested(fx.root(), scratch.path(), &["go", "20200101-000000-zzzz"]);
    assert_ne!(unknown.status.code(), Some(0));
    assert!(!text(&unknown.stderr).contains("detached worker"));
    assert!(!scratch.path().join("state/workers").exists());
}

#[test]
fn nested_without_a_scratch_directory_stays_in_process() {
    // Without a persistent scratch directory every process gets its own throwaway copy of the state, so a
    // second process could not see the job: the run stays in this process.
    let fx = Fixture::new();
    let out = Command::new(env!("CARGO_BIN_EXE_athena"))
        .current_dir(fx.root())
        .env("ATHENA_NESTED", CITED_JOB)
        .env_remove("ATHENA_SCRATCH_DIR")
        .env_remove("ATHENA_JOB_WORKER")
        .env_remove("CI")
        .args(["ask", "write down a note", "--yes"])
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let (stdout, stderr) = (text(&out.stdout), text(&out.stderr));
    assert_eq!(out.status.code(), Some(0), "{stderr}");
    assert!(!stdout.contains("worker pid"), "{stdout}");
    assert!(
        stderr.contains("in this process, in the foreground"),
        "{stderr}"
    );
}

#[test]
fn the_kill_switch_refuses_before_a_worker_starts() {
    let fx = Fixture::new();
    let scratch = tempfile::tempdir().unwrap();
    let job = proposed_job(fx.root(), scratch.path());
    std::fs::write(scratch.path().join("state/STOP"), "").unwrap();
    let out = nested(fx.root(), scratch.path(), &["go", &job]);
    assert_eq!(out.status.code(), Some(1), "{}", text(&out.stderr));
    assert!(text(&out.stderr).contains("the kill switch is on"));
    assert!(!text(&out.stdout).contains("worker pid"));
    assert!(!log_of(scratch.path(), &job).exists());
}

#[test]
fn the_worker_marker_is_ignored_outside_go() {
    // A copy of the marker that a child inherited must not turn `ask --yes` into a worker: it still detaches.
    let fx = Fixture::new();
    let scratch = tempfile::tempdir().unwrap();
    let mut workers = Workers::default();
    let out = nested_command(
        fx.root(),
        scratch.path(),
        &["ask", "write down a note", "--yes"],
    )
    .env("ATHENA_JOB_WORKER", "user")
    .output()
    .unwrap();
    let (stdout, stderr) = (text(&out.stdout), text(&out.stderr));
    assert_eq!(out.status.code(), Some(0), "{stderr}");
    let (pid, job, log) = worker_line(&stdout);
    let log = PathBuf::from(log);
    workers.note(pid, &log);
    assert!(
        !stderr.contains(WORKER_START),
        "the command is no worker: {stderr}"
    );
    let log_text = wait_for_worker_end(&log);
    assert!(log_text.starts_with(WORKER_START), "{log_text}");
    assert_eq!(exit_code_of(&log_text), "0", "{log_text}");
    // The marker was not carried to the worker as `user`: `ask --yes` records the flag kind.
    assert_eq!(accepted_by(scratch.path(), &job), Some(AcceptedBy::Flag));
}

// ---- `athena drain` is detached the same way ----

/// The state directory of a scratch directory, where `drain.pid`, `drain.log` and `drain.stop` live.
fn state_of(scratch: &Path) -> PathBuf {
    scratch.join("state")
}

/// The pid and the log of the `worker pid N · drain · log L` line a detached drain start prints.
fn drain_worker_line(stdout: &str) -> (u32, String) {
    let line = stdout
        .lines()
        .find(|l| l.starts_with("worker pid "))
        .unwrap_or_else(|| panic!("no `worker pid` line in:\n{stdout}"));
    let parts: Vec<&str> = line.split(" · ").collect();
    assert_eq!(parts.len(), 3, "{line}");
    assert_eq!(parts[1], "drain", "{line}");
    let pid = parts[0]
        .strip_prefix("worker pid ")
        .unwrap()
        .parse()
        .unwrap();
    (pid, parts[2].strip_prefix("log ").unwrap().to_string())
}

/// Records a request without calling a model: it waits in the queue for `athena drain`.
fn queue(root: &Path, scratch: &Path, words: &str) {
    let out = nested(root, scratch, &["ask", "--later", words]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
}

/// Waits (at most 120 s) until the drain worker `pid` has written its end line in `log`, which every drain
/// appends to; returns its exit code.
fn wait_for_drain_end(log: &Path, pid: u32) -> u8 {
    let deadline = Instant::now() + Duration::from_secs(120);
    loop {
        let text = read_log(log);
        if let Some(code) = drain::worker_end_code(&text, pid) {
            return code;
        }
        assert!(
            Instant::now() < deadline,
            "the drain worker {pid} did not end within 120 s; log {}:\n{text}",
            log.display()
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn our_session() -> u32 {
    rustix::process::getsid(None)
        .unwrap()
        .as_raw_nonzero()
        .get() as u32
}

#[test]
fn drain_starts_a_detached_session_leader_worker_and_returns() {
    let fx = Fixture::new();
    let scratch = tempfile::tempdir().unwrap();
    let mut workers = Workers::default();
    let out = nested(fx.root(), scratch.path(), &["drain", "--budget", "1000"]);
    let (stdout, stderr) = (text(&out.stdout), text(&out.stderr));
    // The command returns 0 once the worker has started, whatever the drain ends with.
    assert_eq!(out.status.code(), Some(0), "{stderr}\n{stdout}");
    let (pid, log) = drain_worker_line(&stdout);
    let log = PathBuf::from(log);
    workers.note(pid, &log);
    let state = state_of(scratch.path());
    assert_eq!(log, drain::log_file(&state), "{stdout}");

    // The notice, once: what runs, the pid, the log and the ways to check, stop and run it here.
    assert_eq!(
        stderr.matches("in a detached worker").count(),
        1,
        "{stderr}"
    );
    for needle in [
        format!("pid {pid}"),
        log.display().to_string(),
        "athena drain-status".to_string(),
        "athena drain-stop --wait".to_string(),
        "--foreground".to_string(),
    ] {
        assert!(
            stderr.contains(&needle),
            "{needle:?} missing from:\n{stderr}"
        );
    }
    assert!(!stderr.contains("in this process"), "{stderr}");

    let log_text = wait_for_worker_end(&log);
    let (started_pid, session) = start_line(&log_text).expect("a start line");
    assert_eq!(
        started_pid, pid,
        "the pid the command printed is the drain's"
    );
    assert_eq!(session, pid, "the drain worker leads its own session");
    assert_ne!(session, our_session());
    assert!(log_text.starts_with(WORKER_START), "{log_text}");
    // Nothing was queued: the drain ends with its report, which is in the log, not on the caller's output.
    assert_eq!(exit_code_of(&log_text), "2", "{log_text}");
    assert!(log_text.contains(Stop::QueueEmpty.label()), "{log_text}");
    assert!(!stdout.contains(Stop::QueueEmpty.label()), "{stdout}");
    assert!(
        !drain::pid_file(&state).exists(),
        "the pid file is removed when the drain ends"
    );
}

#[test]
fn a_drain_survives_the_death_of_its_launcher() {
    let fx = Fixture::new();
    let scratch = tempfile::tempdir().unwrap();
    let outdir = tempfile::tempdir().unwrap();
    // Enough queued work that the drain cannot finish before the launcher is killed.
    for n in 1..=8 {
        queue(fx.root(), scratch.path(), &format!("write down note {n}"));
    }
    let outfile = outdir.path().join("launcher.out");
    let state = state_of(scratch.path());
    let mut workers = Workers::default();

    // A launcher in its own process group: it runs `athena drain`, then stays alive, as a caller with a time
    // limit does until the limit comes.
    let mut launcher = Command::new("sh");
    launcher
        .arg("-c")
        .arg(r#""$0" drain --budget 1000 > "$1" 2>&1; exec sleep 600"#)
        .arg(env!("CARGO_BIN_EXE_athena"))
        .arg(&outfile)
        .current_dir(fx.root())
        .env("ATHENA_NESTED", CITED_JOB)
        .env("ATHENA_SCRATCH_DIR", scratch.path())
        .env_remove("CI")
        .env_remove("ATHENA_JOB_WORKER")
        .env_remove("ATHENA_DRAIN_WORKER")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0);
    let mut launcher = launcher.spawn().unwrap();
    let launcher_pid = launcher.id();
    workers.launcher = Some(launcher_pid);

    // The command has returned once its output names the worker.
    let deadline = Instant::now() + Duration::from_secs(120);
    let said = loop {
        let said = std::fs::read_to_string(&outfile).unwrap_or_default();
        if said.contains("worker pid ") {
            break said;
        }
        assert!(Instant::now() < deadline, "no worker pid line in:\n{said}");
        std::thread::sleep(Duration::from_millis(50));
    };
    let (pid, log) = drain_worker_line(&said);
    let log = PathBuf::from(log);
    workers.note(pid, &log);
    let (_, session) = wait_for_worker_start(&log);
    assert_eq!(session, pid);
    let group_of = |pid: u32| {
        rustix::process::getpgid(Pid::from_raw(pid as i32))
            .unwrap()
            .as_raw_nonzero()
            .get() as u32
    };
    assert_eq!(group_of(launcher_pid), launcher_pid);
    assert_ne!(
        group_of(pid),
        group_of(launcher_pid),
        "the worker is not in the launcher's group"
    );
    // The command returns only once the worker holds the pid file.
    let running = |state: &Path| match drain_state_of(state) {
        DrainState::Running(record) => Some(record.pid),
        DrainState::NotRunning(_) => None,
    };
    assert_eq!(
        running(&state),
        Some(pid),
        "the drain is running before the kill"
    );

    // The launcher dies with its whole group, as a time limit or a reclaim would end it.
    rustix::process::kill_process_group(Pid::from_raw(launcher_pid as i32).unwrap(), Signal::KILL)
        .unwrap();
    let _ = launcher.wait();

    // The drain is still at work: no end line, the process is alive, and the pid file still names it.
    let more = "the drain ended before the check; queue more items so it outlasts the kill";
    let after = read_log(&log);
    assert!(!after.contains(WORKER_END), "{more}:\n{after}");
    assert!(RealProcs.start_marker(pid).is_some(), "{more}");
    assert_eq!(running(&state), Some(pid), "{more}");

    // End it on demand, at its next job boundary.
    std::fs::write(drain::stop_file(&state), "stop\n").unwrap();
    let log_text = wait_for_worker_end(&log);
    let code = exit_code_of(&log_text);
    assert!(code == "0" || code == "2", "{log_text}");
    assert!(
        Stop::ALL.iter().any(|s| log_text.contains(s.label())),
        "the drain's report is in its log:\n{log_text}"
    );
    assert!(!drain::pid_file(&state).exists());
}

fn drain_state_of(state: &Path) -> DrainState {
    drain::drain_state(state, &RealProcs)
}

#[test]
fn pid_record_keeps_the_drain_limits_after_the_worker_is_killed() {
    let fx = Fixture::new();
    let scratch = tempfile::tempdir().unwrap();
    // More items than the job limit, so the drain is still at work when it is looked at and killed.
    for n in 1..=8 {
        queue(fx.root(), scratch.path(), &format!("write down note {n}"));
    }
    let state = state_of(scratch.path());
    let mut workers = Workers::default();
    let out = nested(
        fx.root(),
        scratch.path(),
        &[
            "drain",
            "--budget",
            "1000",
            "--rating-threshold",
            "5",
            "--job-limit",
            "9",
        ],
    );
    let (stdout, stderr) = (text(&out.stdout), text(&out.stderr));
    assert_eq!(out.status.code(), Some(0), "{stderr}\n{stdout}");
    let (pid, log) = drain_worker_line(&stdout);
    workers.note(pid, Path::new(&log));

    // The pid file the real worker wrote holds the limits it was started with.
    let DrainState::Running(record) = drain_state_of(&state) else {
        panic!("the drain ended before the check; queue more items so it outlasts it");
    };
    assert_eq!(record.pid, pid);
    assert_eq!(record.budget_usd, Some(1000.0));
    assert_eq!(record.target_rating, Some(5));
    assert_eq!(record.max_jobs, Some(9));

    // A reclaimed container kills the worker: nothing removes the file, and it still holds the limits.
    rustix::process::kill_process_group(Pid::from_raw(pid as i32).unwrap(), Signal::KILL).unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while matches!(drain_state_of(&state), DrainState::Running(_)) {
        assert!(
            Instant::now() < deadline,
            "the killed worker still shows as running"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(
        drain_state_of(&state),
        DrainState::NotRunning(drain::NotRunning::Dead(pid))
    );
    let left: PidRecord =
        serde_json::from_str(&std::fs::read_to_string(drain::pid_file(&state)).unwrap()).unwrap();
    assert_eq!(left.pid, pid);
    assert_eq!(
        left.limits(),
        Some(drain::Limits {
            budget_usd: 1000.0,
            target_rating: 5,
            max_jobs: 9
        })
    );
}

/// An `Athena` over a nested run's scratch repository and state whose producer is killed, so a job it runs
/// is left dispatched with no outcome.
fn killing_scratch_athena(scratch: &Path) -> Athena {
    use athena_data::records::{InvocationOutcome, Role};
    let state = StateDir::new(scratch.join("state"))
        .with_free_space(athena_core::test_support::plenty_of_space);
    let script: athena_agent::fake::Script = Box::new(|spec| {
        let mut turn = athena_agent::fake::deterministic_turn(spec);
        if spec.role == Role::Producer {
            turn.outcome = InvocationOutcome::Killed;
            turn.structured = None;
        }
        turn
    });
    let driver = FakeAgentDriver::new(script).with_registry(state.registry());
    Athena {
        git: Git::at(scratch.join("repo")),
        driver: std::sync::Arc::new(driver),
        state,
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

/// A nested run's scratch directory with one queued request left interrupted (dispatched, no closing record,
/// no process), as a killed drain leaves a job. Returns the job id.
fn scratch_with_an_interrupted_job(fx: &Fixture, scratch: &Path) -> String {
    queue(fx.root(), scratch, "write down a note");
    let git = Git::at(scratch.join("repo"));
    let records = scratch_records(scratch);
    let job = records
        .request_jobs()
        .first()
        .expect("the queued request")
        .id()
        .as_str()
        .to_string();
    let athena = killing_scratch_athena(scratch);
    athena.go(&job, AcceptedBy::Flag, &Quiet).unwrap();
    athena.go(&job, AcceptedBy::Flag, &Quiet).unwrap();
    for _ in 0..6 {
        let records = Records::load(&git, &git.head().unwrap().unwrap()).unwrap();
        if records.jobs[&job].state() == JobState::Dispatched {
            return job;
        }
        git.run(["reset", "-q", "--hard", "HEAD~1"]).unwrap();
    }
    panic!("the job never was dispatched without an outcome");
}

/// The pid file of a drain that is gone (its pid is not a process), started with the limits `12.5`, `5`, `9`.
fn write_dead_drain(scratch: &Path) {
    drain::write_record(
        &state_of(scratch),
        &PidRecord {
            pid: 4_000_000_000,
            started: "gone".into(),
            build: "athena 0.0.0 (commit abcdef123456)".into(),
            at: "2026-12-18T00:00:00Z".into(),
            budget_usd: Some(12.5),
            target_rating: Some(5),
            max_jobs: Some(9),
        },
    )
    .unwrap();
}

/// The jobs whose request is `try again on <job>`, in the scratch repository.
fn retries_in(scratch: &Path, job: &str) -> usize {
    let again = format!("try again on {job}");
    scratch_records(scratch)
        .request_jobs()
        .into_iter()
        .filter(|j| j.request.as_ref().is_some_and(|r| r.text == again))
        .count()
}

/// The line number of the first stderr line that starts with `prefix`.
fn first_line_starting(stderr: &str, prefix: &str) -> Option<usize> {
    stderr.lines().position(|l| l.starts_with(prefix))
}

#[test]
fn drain_over_a_dead_drain_prints_the_notice_before_it_resumes_the_jobs() {
    let fx = Fixture::new();
    let scratch = tempfile::tempdir().unwrap();
    let job = scratch_with_an_interrupted_job(&fx, scratch.path());
    write_dead_drain(scratch.path());
    assert_eq!(retries_in(scratch.path(), &job), 0);

    let out = nested(
        fx.root(),
        scratch.path(),
        &[
            "drain",
            "--budget",
            "1000",
            "--rating-threshold",
            "4",
            "--job-limit",
            "3",
            "--foreground",
        ],
    );
    let (stdout, stderr) = (text(&out.stdout), text(&out.stderr));
    assert!(
        matches!(out.status.code(), Some(0 | 2)),
        "{stderr}\n{stdout}"
    );
    for needle in [
        "the drain is not running",
        job.as_str(),
        "this drain retries them now",
        "--budget 12.5 --rating-threshold 5 --job-limit 9",
        "--budget 1000 --rating-threshold 4 --job-limit 3",
    ] {
        assert!(
            stderr.contains(needle),
            "{needle:?} missing from:\n{stderr}"
        );
    }
    // The notice comes before the drain's first line about a job, and the notice is not on stdout.
    let notice = first_line_starting(&stderr, "the drain is not running").expect("the notice");
    let first_job = first_line_starting(&stderr, "drain      ")
        .unwrap_or_else(|| panic!("the drain printed no job line:\n{stderr}"));
    assert!(notice < first_job, "{notice} !< {first_job}:\n{stderr}");
    assert!(
        stderr.contains(&format!("drain      {job} →")),
        "the interrupted job is the drain's item:\n{stderr}"
    );
    assert!(!stdout.contains("the drain is not running"), "{stdout}");
    // And the jobs are then resumed: a retry of the interrupted job is recorded.
    assert_eq!(retries_in(scratch.path(), &job), 1, "{stderr}");
    assert!(!drain::pid_file(&state_of(scratch.path())).exists());
}

#[test]
fn a_detached_start_over_a_dead_drain_prints_the_notice_in_the_launcher_not_the_worker() {
    let fx = Fixture::new();
    let scratch = tempfile::tempdir().unwrap();
    let job = scratch_with_an_interrupted_job(&fx, scratch.path());
    write_dead_drain(scratch.path());
    let mut workers = Workers::default();

    let out = nested(fx.root(), scratch.path(), &["drain", "--budget", "1000"]);
    let (stdout, stderr) = (text(&out.stdout), text(&out.stderr));
    assert_eq!(out.status.code(), Some(0), "{stderr}\n{stdout}");
    let (pid, log) = drain_worker_line(&stdout);
    let log = PathBuf::from(log);
    workers.note(pid, &log);
    assert_eq!(
        stderr.matches("the drain is not running").count(),
        1,
        "{stderr}"
    );
    assert!(stderr.contains(&job), "{stderr}");
    assert!(
        stderr.contains("--budget 12.5 --rating-threshold 5 --job-limit 9"),
        "{stderr}"
    );

    wait_for_drain_end(&log, pid);
    let log_text = read_log(&log);
    assert!(
        !log_text.contains("the drain is not running"),
        "the worker says nothing: the launcher has said it:\n{log_text}"
    );
    assert!(
        log_text.contains(&format!("drain      {job} →")),
        "the worker retries the job:\n{log_text}"
    );
    assert_eq!(retries_in(scratch.path(), &job), 1, "{log_text}");
}

#[test]
fn announce_dead_drain_prints_nothing_for_a_dead_pid_file_with_nothing_interrupted() {
    let fx = Fixture::new();
    let scratch = tempfile::tempdir().unwrap();
    queue(fx.root(), scratch.path(), "write down a note");
    write_dead_drain(scratch.path());
    let out = nested(
        fx.root(),
        scratch.path(),
        &["drain", "--budget", "1000", "--foreground"],
    );
    let (stdout, stderr) = (text(&out.stdout), text(&out.stderr));
    assert!(
        matches!(out.status.code(), Some(0 | 2)),
        "{stderr}\n{stdout}"
    );
    assert!(!stderr.contains("the drain is not running"), "{stderr}");
}

#[test]
fn foreground_json_and_the_worker_marker_run_the_drain_in_process() {
    let fx = Fixture::new();
    let scratch = tempfile::tempdir().unwrap();
    queue(fx.root(), scratch.path(), "write down a note");
    let state = state_of(scratch.path());
    let log = drain::log_file(&state);
    let mut workers = Workers::default();
    let ends_normally = |out: &Output| matches!(out.status.code(), Some(0 | 2));

    // `--foreground`: in this process, with the caution, and no worker or log.
    let out = nested(
        fx.root(),
        scratch.path(),
        &["drain", "--budget", "1000", "--foreground"],
    );
    let (stdout, stderr) = (text(&out.stdout), text(&out.stderr));
    assert!(ends_normally(&out), "{stderr}\n{stdout}");
    assert!(!stdout.contains("worker pid"), "{stdout}");
    assert!(!stderr.contains("in a detached worker"), "{stderr}");
    assert!(
        stderr.contains("runs the drain here, in this process"),
        "{stderr}"
    );
    assert!(!log.exists());

    // `--json`: one JSON value, in this process.
    let out = nested(
        fx.root(),
        scratch.path(),
        &["drain", "--budget", "1000", "--json"],
    );
    let (stdout, stderr) = (text(&out.stdout), text(&out.stderr));
    assert!(ends_normally(&out), "{stderr}\n{stdout}");
    serde_json::from_str::<serde_json::Value>(&stdout)
        .unwrap_or_else(|e| panic!("stdout is not one JSON value ({e}):\n{stdout}"));
    assert!(!stdout.contains("worker pid"), "{stdout}");
    assert!(stderr.contains("in this process"), "{stderr}");
    assert!(!log.exists());

    // The drain worker marker: the drain runs here and says it started and ended, as a worker does.
    let out = nested_command(fx.root(), scratch.path(), &["drain", "--budget", "1000"])
        .env("ATHENA_DRAIN_WORKER", "1")
        .output()
        .unwrap();
    let (stdout, stderr) = (text(&out.stdout), text(&out.stderr));
    assert!(ends_normally(&out), "{stderr}\n{stdout}");
    assert!(!stdout.contains("worker pid"), "{stdout}");
    assert!(!stderr.contains("in a detached worker"), "{stderr}");
    assert!(
        !stderr.contains("runs the drain here"),
        "no notice in a worker: {stderr}"
    );
    assert!(stderr.contains(WORKER_START), "{stderr}");
    assert!(stderr.contains(WORKER_END), "{stderr}");
    assert!(!log.exists());

    // Only the value `1` marks a drain worker; the job worker marker is not one.
    for stray in ["user", "0", ""] {
        let out = nested_command(fx.root(), scratch.path(), &["drain", "--budget", "1000"])
            .env("ATHENA_DRAIN_WORKER", stray)
            .env("ATHENA_JOB_WORKER", "user")
            .output()
            .unwrap();
        let (stdout, stderr) = (text(&out.stdout), text(&out.stderr));
        assert_eq!(out.status.code(), Some(0), "{stray:?}: {stderr}");
        let (pid, log) = drain_worker_line(&stdout);
        workers.note(pid, Path::new(&log));
        assert!(!stderr.contains(WORKER_START), "{stray:?}: {stderr}");
        wait_for_drain_end(Path::new(&log), pid);
    }

    // The drain marker is read only by `drain`: `ask --yes` still hands its job to a worker.
    let out = nested_command(
        fx.root(),
        scratch.path(),
        &["ask", "write down a second note", "--yes"],
    )
    .env("ATHENA_DRAIN_WORKER", "1")
    .output()
    .unwrap();
    let (stdout, stderr) = (text(&out.stdout), text(&out.stderr));
    assert_eq!(out.status.code(), Some(0), "{stderr}");
    let (pid, _, job_log) = worker_line(&stdout);
    workers.note(pid, Path::new(&job_log));
    assert!(!stderr.contains(WORKER_START), "{stderr}");
    wait_for_worker_end(Path::new(&job_log));
}

#[test]
fn a_second_drain_is_refused_while_one_is_live() {
    let fx = Fixture::new();
    let scratch = tempfile::tempdir().unwrap();
    queue(fx.root(), scratch.path(), "write down a note");
    let state = state_of(scratch.path());
    // This process stands for the live drain.
    let own = std::process::id();
    let record = PidRecord {
        pid: own,
        started: RealProcs.start_marker(own).expect("this process is alive"),
        build: "athena 0.0.0 (commit abcdef123456)".into(),
        at: "2026-12-17T00:00:00Z".into(),
        ..PidRecord::default()
    };
    drain::write_record(&state, &record).unwrap();
    let before = std::fs::read_to_string(drain::pid_file(&state)).unwrap();

    for args in [
        &["drain", "--budget", "1"][..],
        &["drain", "--budget", "1", "--foreground"][..],
    ] {
        let out = nested(fx.root(), scratch.path(), args);
        let (stdout, stderr) = (text(&out.stdout), text(&out.stderr));
        assert_eq!(out.status.code(), Some(1), "{args:?}\n{stderr}\n{stdout}");
        assert!(
            stderr.contains(&format!("a drain is already running (pid {own}")),
            "{args:?}\n{stderr}"
        );
        assert!(!stdout.contains("worker pid"), "{stdout}");
        assert!(!drain::log_file(&state).exists(), "nothing was spawned");
        assert_eq!(
            std::fs::read_to_string(drain::pid_file(&state)).unwrap(),
            before,
            "the live drain's file is untouched"
        );
    }
}
