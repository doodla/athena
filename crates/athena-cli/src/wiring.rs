//! Wiring: the capabilities this build knows, the driver, and the repository Athena works in.

use anyhow::{Context, Result, bail};
use athena_agent::claude::ClaudeCodeDriver;
use athena_agent::fake::FakeAgentDriver;
use athena_agent::procs::Registry;
use athena_agent::{
    AgentDriver, AgentInvocation, AgentOutput, DriverError, UsageSink, nested_marker,
};
use athena_core::capability::Capability;
use athena_core::pin::GitPinner;
use athena_core::state::{Stage, StageSink, StateDir};
use athena_core::{Athena, Ui};
use athena_data::JobId;
use athena_data::records::{AcceptedBy, Build, DriverInfo, Role};
use athena_git::Git;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Every capability this build registers. Adding a kind of work means adding it here.
pub fn capabilities() -> Vec<Box<dyn Capability>> {
    vec![
        Box::new(athena_cap_change::Change),
        Box::new(athena_cap_study::Study),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registered_capabilities_include_change_and_study_without_duplicates() {
        let ids: Vec<&str> = capabilities().iter().map(|c| c.id()).collect();
        assert!(ids.contains(&"change"), "{ids:?}");
        assert!(ids.contains(&"study"), "{ids:?}");
        let unique: std::collections::BTreeSet<&&str> = ids.iter().collect();
        assert_eq!(unique.len(), ids.len(), "duplicate ids: {ids:?}");
    }

    #[test]
    fn a_worker_runs_go_for_the_job_as_the_user_or_the_flag_accepted_it() {
        assert_eq!(
            worker_args("20261215-011137-q9sa", AcceptedBy::Flag),
            ["go", "20261215-011137-q9sa", "--worker", "flag"]
        );
        assert_eq!(
            worker_args("j", AcceptedBy::User),
            ["go", "j", "--worker", "user"]
        );
        assert_eq!(
            worker_log(Path::new("/state"), "j"),
            Path::new("/state/workers/j.log")
        );
    }

    #[test]
    fn the_started_line_is_found_only_for_the_worker_that_wrote_it() {
        let line = started_line("20261215-011137-q9sa", 4242);
        assert_eq!(line, "worker     started job 20261215-011137-q9sa pid 4242");
        let log = format!("some progress\n{line}\nmore\n");
        assert!(log_shows_start(&log, 4242));
        assert!(!log_shows_start(&log, 424), "a pid that is a prefix");
        assert!(!log_shows_start(&log, 42));
        assert!(!log_shows_start("some progress\n", 4242));
    }

    fn sleeper_group() -> std::process::Child {
        use std::os::unix::process::CommandExt;
        std::process::Command::new("sleep")
            .arg("30")
            .process_group(0)
            .spawn()
            .unwrap()
    }

    #[test]
    fn the_guard_registers_the_worker_and_removes_it_when_dropped() {
        let state = tempfile::tempdir().unwrap();
        let registry = Registry::new(state.path());
        let mut sleeper = sleeper_group();
        let pgid = sleeper.id() as i32;
        let guard = WorkerGuard::register(&registry, pgid, "job-1").unwrap();
        let entries = registry.entries();
        assert_eq!(entries.len(), 1);
        assert_eq!(
            (
                entries[0].pgid,
                entries[0].job.as_str(),
                entries[0].what.as_str()
            ),
            (pgid, "job-1", "worker")
        );
        assert_eq!(
            entries[0].owner_pid,
            std::process::id() as i32,
            "the registering process owns it, so the registry never ends it as an orphan"
        );
        assert!(registry.reap().is_empty(), "a live worker is left alone");
        drop(guard);
        assert!(registry.entries().is_empty());
        let _ = sleeper.kill();
        let _ = sleeper.wait();
    }

    #[test]
    fn a_guard_that_is_never_dropped_leaves_an_entry_that_the_next_reap_removes_once_the_worker_is_dead()
     {
        let state = tempfile::tempdir().unwrap();
        let registry = Registry::new(state.path());
        let mut sleeper = sleeper_group();
        let pgid = sleeper.id() as i32;
        std::mem::forget(WorkerGuard::register(&registry, pgid, "job-1").unwrap());
        let _ = sleeper.kill();
        let _ = sleeper.wait();
        registry.reap();
        assert!(
            registry.entries().is_empty(),
            "a killed worker's entry goes"
        );
    }

    #[test]
    fn the_start_wait_reads_the_log_from_where_this_worker_began() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("w.log");
        let old = format!("{}\n", started_line("j", 7));
        std::fs::write(&log, &old).unwrap();
        // An earlier worker of the job, with the same pid, is not this worker's start.
        let ended = wait_for_start(&log, old.len(), 7, Duration::from_secs(5), &|| false);
        let error = ended.unwrap_err().to_string();
        assert!(error.contains("ended before it began the job"), "{error}");
        // The same log read from its start does show the line.
        assert!(wait_for_start(&log, 0, 7, Duration::from_secs(5), &|| true).unwrap());
    }

    #[test]
    fn the_start_wait_gives_the_last_lines_of_the_log_when_the_worker_ended_first() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("w.log");
        let text: String = (1..=30).map(|n| format!("line {n}\n")).collect();
        std::fs::write(&log, &text).unwrap();
        let error = wait_for_start(&log, 0, 9, Duration::from_secs(5), &|| false)
            .unwrap_err()
            .to_string();
        assert!(error.contains("line 30"), "{error}");
        assert!(error.contains("line 11"), "{error}");
        assert!(!error.contains("line 10\n"), "only the last 20: {error}");
    }

    #[test]
    fn the_start_wait_reports_an_unconfirmed_start_when_the_cap_runs_out_on_a_live_worker() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("w.log");
        std::fs::write(&log, "still reading\n").unwrap();
        let confirmed = wait_for_start(&log, 0, 9, Duration::from_millis(120), &|| true).unwrap();
        assert!(!confirmed);
    }

    #[test]
    fn the_start_wait_sees_a_line_written_after_it_began_to_wait() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("w.log");
        std::fs::write(&log, "").unwrap();
        let writer = {
            let log = log.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(150));
                std::fs::write(&log, format!("{}\n", started_line("j", 9))).unwrap();
            })
        };
        assert!(wait_for_start(&log, 0, 9, Duration::from_secs(10), &|| true).unwrap());
        writer.join().unwrap();
    }

    struct Said(std::sync::Arc<std::sync::Mutex<Vec<String>>>);

    impl Ui for Said {
        fn line(&self, text: &str) {
            self.0.lock().unwrap().push(text.to_string());
        }
    }

    #[test]
    fn the_view_signals_once_at_the_dispatched_line_and_passes_every_line_on() {
        let lines = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let seen = std::sync::Mutex::new(Vec::new());
        let view = StartedView::new(Said(lines.clone()), |job: &str| {
            seen.lock().unwrap().push(job.to_string())
        });
        view.line("reading the request");
        assert!(seen.lock().unwrap().is_empty(), "nothing before dispatch");
        view.line("dispatched 20261215-011137-q9sa · prediction commit abc");
        view.line("dispatched 20261215-011137-q9sa · prediction commit abc");
        view.enter(
            &JobId::parse("20261215-011137-q9sa").unwrap(),
            Stage::Producer,
        );
        assert_eq!(*seen.lock().unwrap(), ["20261215-011137-q9sa"], "once");
        assert_eq!(lines.lock().unwrap().len(), 3, "every line is passed on");
    }

    #[test]
    fn the_view_signals_at_the_first_stage_entered_when_no_dispatch_line_comes() {
        let seen = std::sync::Mutex::new(Vec::new());
        let view = StartedView::new(athena_core::Quiet, |job: &str| {
            seen.lock().unwrap().push(job.to_string())
        });
        view.enter(
            &JobId::parse("20261215-011137-q9sa").unwrap(),
            Stage::Landing,
        );
        view.enter(
            &JobId::parse("20261215-011137-q9sa").unwrap(),
            Stage::Landing,
        );
        assert_eq!(*seen.lock().unwrap(), ["20261215-011137-q9sa"]);
    }

    fn spec(role: Role) -> AgentInvocation {
        AgentInvocation {
            job: "j".into(),
            seq: 1,
            role,
            model: "claude-haiku-5-5".into(),
            effort: "medium".into(),
            system_prompt: String::new(),
            user_prompt: String::new(),
            tools: vec![],
            allowed_tools: vec![],
            permission_mode: "dontAsk".into(),
            workdir: PathBuf::from("/nonexistent"),
            env: Default::default(),
            hook: None,
            max_budget_usd: 1.0,
            timeout: Duration::from_secs(10),
            json_schema: serde_json::json!({}),
            scratch: PathBuf::from("/nonexistent"),
        }
    }

    fn held(dir: &Path, state: &Path, give_up: Duration) -> HeldDriver {
        let registry = Registry::new(state);
        HeldDriver::new(
            FakeAgentDriver::deterministic().with_registry(registry.clone()),
            dir.to_path_buf(),
            registry,
            give_up,
        )
    }

    #[test]
    fn the_hold_waits_at_the_verifier_until_it_is_released() {
        let dir = tempfile::tempdir().unwrap();
        let state = tempfile::tempdir().unwrap();
        let driver = std::sync::Arc::new(held(dir.path(), state.path(), Duration::from_secs(30)));
        let running = {
            let driver = driver.clone();
            std::thread::spawn(move || {
                driver
                    .invoke(&spec(Role::Verifier), &mut athena_agent::NoSink)
                    .is_ok()
            })
        };
        let deadline = Instant::now() + Duration::from_secs(10);
        while !dir.path().join("at-verifier").exists() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(
            dir.path().join("at-verifier").exists(),
            "it says it is held"
        );
        std::thread::sleep(Duration::from_millis(200));
        assert!(!running.is_finished(), "held while nothing is released");
        std::fs::write(dir.path().join("release"), "").unwrap();
        assert!(
            running.join().unwrap(),
            "released, it runs the fake verifier"
        );
    }

    #[test]
    fn the_hold_leaves_every_other_role_alone() {
        let dir = tempfile::tempdir().unwrap();
        let state = tempfile::tempdir().unwrap();
        let driver = held(dir.path(), state.path(), Duration::from_millis(100));
        for role in [Role::Reader, Role::Producer, Role::Planner, Role::Steward] {
            driver
                .invoke(&spec(role), &mut athena_agent::NoSink)
                .unwrap();
        }
        assert!(!dir.path().join("at-verifier").exists());
    }

    #[test]
    fn the_kill_switch_frees_the_hold() {
        let dir = tempfile::tempdir().unwrap();
        let state = tempfile::tempdir().unwrap();
        std::fs::write(Registry::new(state.path()).stop_file(), "").unwrap();
        let driver = held(dir.path(), state.path(), Duration::from_secs(30));
        let result = driver.invoke(&spec(Role::Verifier), &mut athena_agent::NoSink);
        assert!(matches!(result, Err(DriverError::Stopped)), "{result:?}");
    }

    #[test]
    fn a_hold_that_is_never_released_gives_up_with_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let state = tempfile::tempdir().unwrap();
        let driver = held(dir.path(), state.path(), Duration::from_millis(150));
        let result = driver.invoke(&spec(Role::Verifier), &mut athena_agent::NoSink);
        assert!(matches!(result, Err(DriverError::Spawn(_))), "{result:?}");
    }
}

/// How long `athena land --pr` waits for a pull request's checks: thirty looks, twenty seconds apart.
pub fn checks_poll(sleep: &dyn Fn(std::time::Duration)) -> athena_core::gh::Poll<'_> {
    athena_core::gh::Poll {
        attempts: 30,
        delay: std::time::Duration::from_secs(20),
        sleep,
    }
}

/// The running binary's version and source commit, embedded at build time (D45). A build that names no
/// commit counts as dirty.
pub fn build_info() -> Build {
    let commit = option_env!("ATHENA_BUILD_COMMIT").filter(|c| !c.is_empty());
    Build {
        version: env!("CARGO_PKG_VERSION").to_string(),
        source_commit: commit.unwrap_or("unknown").to_string(),
        dirty: commit.is_none() || option_env!("ATHENA_BUILD_DIRTY") != Some("false"),
    }
}

/// Where setup installs Athena (`$ATHENA_HOME/bin/athena`). After a rebuild this is the new binary, whereas
/// the running one may have been replaced on disk.
pub fn installed_binary() -> PathBuf {
    athena_data::paths::athena_home().join("bin/athena")
}

/// Starts `binary` with `args` in `cwd` in the background and returns its pid. It has no input; its output is
/// appended to `log`; it runs in its own process group (not its own session), so a signal sent to the caller's
/// group does not reach it. Nothing waits for it to start: the caller checks that it did.
pub fn spawn_detached(
    binary: &Path,
    args: &[String],
    cwd: &Path,
    log: &Path,
) -> std::io::Result<u32> {
    if let Some(dir) = log.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let out = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log)?;
    let err = out.try_clone()?;
    let mut command = std::process::Command::new(binary);
    command
        .args(args)
        .current_dir(cwd)
        .stdin(std::process::Stdio::null())
        .stdout(out)
        .stderr(err);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    let mut child = command.spawn()?;
    let pid = child.id();
    // Reap the child if it ends while this process is still running, so it is never left as a zombie that
    // looks alive. When this process ends first, the child carries on on its own.
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(pid)
}

/// How long [`start_worker`] waits for the worker to say it began the job.
pub const START_WAIT: Duration = Duration::from_secs(60);

/// How often [`wait_for_start`] looks at the worker's log.
const START_POLL: Duration = Duration::from_millis(50);

/// Where the detached worker of `job` writes: its output, and the reason when it ends before it begins.
pub fn worker_log(state_root: &Path, job: &str) -> PathBuf {
    state_root.join("workers").join(format!("{job}.log"))
}

/// The command line of a worker: `go <job> --worker user|flag`. The hidden `--worker` marks a `go` that was
/// started by [`start_worker`], in a process group of its own, and that registers itself as the job's worker.
pub fn worker_args(job: &str, accepted_by: AcceptedBy) -> Vec<String> {
    let who = match accepted_by {
        AcceptedBy::User => "user",
        AcceptedBy::Flag => "flag",
    };
    vec!["go".into(), job.into(), "--worker".into(), who.into()]
}

/// The line a worker prints once it has begun the job. [`start_worker`] looks for it in the worker's log.
pub fn started_line(job: &str, pid: u32) -> String {
    format!("worker     started job {job} pid {pid}")
}

/// Whether `log` holds the started line of the worker with this pid.
fn log_shows_start(log: &str, pid: u32) -> bool {
    let tail = format!(" pid {pid}");
    log.lines()
        .any(|l| l.starts_with("worker     started job ") && l.ends_with(&tail))
}

/// The job's worker, as it is recorded in the registry. The registry entry names a process group, and the
/// worker is the leader of its own, so its pid is the group's id. The entry is removed when this value is
/// dropped, however the worker ends; when the worker is killed it cannot run, and the next
/// [`Registry::reap`] removes the stale entry instead (see `procs::process_alive`).
///
/// The worker registers itself, and not the command that started it: the registry ends a group whose owner
/// has died, and the owner is the process that registered it.
#[derive(Debug)]
pub struct WorkerGuard {
    registry: Registry,
    pgid: i32,
}

impl WorkerGuard {
    /// Registers process group `pgid` as the worker of `job`.
    pub fn register(registry: &Registry, pgid: i32, job: &str) -> std::io::Result<WorkerGuard> {
        registry.register(pgid, job, "worker")?;
        Ok(WorkerGuard {
            registry: registry.clone(),
            pgid,
        })
    }
}

impl Drop for WorkerGuard {
    fn drop(&mut self) {
        self.registry.unregister(self.pgid);
    }
}

/// The view a worker gives `go`: it passes every progress line to `inner`, and calls `emit` with the job id
/// once, when the job has begun. The job has begun at the `dispatched` progress line, which follows every
/// refusal `go` makes before it starts work (kill switch, lock, an open job, low disk, a hold, the budget),
/// or at the first stage entered, which is all a blocked job's landing retry has.
pub struct StartedView<U: Ui, F: Fn(&str)> {
    inner: U,
    emit: F,
    done: AtomicBool,
}

impl<U: Ui, F: Fn(&str)> std::fmt::Debug for StartedView<U, F> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StartedView")
            .field("done", &self.done)
            .finish_non_exhaustive()
    }
}

impl<U: Ui, F: Fn(&str)> StartedView<U, F> {
    pub fn new(inner: U, emit: F) -> Self {
        StartedView {
            inner,
            emit,
            done: AtomicBool::new(false),
        }
    }

    fn signal(&self, job: &str) {
        if !self.done.swap(true, Ordering::SeqCst) {
            (self.emit)(job);
        }
    }
}

impl<U: Ui, F: Fn(&str)> Ui for StartedView<U, F> {
    fn line(&self, text: &str) {
        self.inner.line(text);
        if text.starts_with("dispatched ")
            && let Some(job) = text.split_whitespace().nth(1)
        {
            self.signal(job);
        }
    }
}

impl<U: Ui, F: Fn(&str)> StageSink for StartedView<U, F> {
    fn enter(&self, job: &JobId, _stage: Stage) {
        self.signal(job.as_str());
    }
}

/// A started worker, as [`start_worker`] reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Worker {
    pub pid: u32,
    pub log: PathBuf,
    /// False when the worker was still running, with no started line, when the wait ran out.
    pub confirmed: bool,
}

/// The last `n` lines of `text`, each on its own line.
fn last_lines(text: &str, n: usize) -> String {
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(n)..].join("\n")
}

/// Waits until the worker with this `pid` has logged that it began the job. The log is read from `offset`, so
/// the lines of an earlier worker of the same job are not taken for this one's. `Ok(true)` when the line is
/// there; `Ok(false)` when `cap` ran out with the worker still running; an error with the last lines of the
/// log when the worker ended without it.
pub fn wait_for_start(
    log: &Path,
    offset: usize,
    pid: u32,
    cap: Duration,
    alive: &dyn Fn() -> bool,
) -> Result<bool> {
    let read = || -> String {
        let bytes = std::fs::read(log).unwrap_or_default();
        String::from_utf8_lossy(bytes.get(offset..).unwrap_or_default()).into_owned()
    };
    let deadline = Instant::now() + cap;
    loop {
        let text = read();
        if log_shows_start(&text, pid) {
            return Ok(true);
        }
        if !alive() {
            // The worker may have written the line and ended between the read and the check.
            let text = read();
            if log_shows_start(&text, pid) {
                return Ok(true);
            }
            bail!(
                "the worker (pid {pid}) ended before it began the job; its log {} ends:\n{}",
                log.display(),
                last_lines(&text, 20)
            );
        }
        if Instant::now() >= deadline {
            return Ok(false);
        }
        std::thread::sleep(START_POLL);
    }
}

/// The one place a job's worker is started: `go <job> --worker` as a detached process of its own, which runs
/// the job and registers itself, so the job outlives this command and whatever started it (a command with a
/// time limit, a container that is reclaimed). It waits up to [`START_WAIT`] for the worker to say it began.
pub fn start_worker(athena: &Athena, job: &str, accepted_by: AcceptedBy) -> Result<Worker> {
    let binary = if athena.athena_bin.exists() {
        athena.athena_bin.clone()
    } else {
        installed_binary()
    };
    let log = worker_log(athena.state.root(), job);
    let offset = std::fs::metadata(&log)
        .map(|m| m.len() as usize)
        .unwrap_or(0);
    let pid = spawn_detached(
        &binary,
        &worker_args(job, accepted_by),
        athena.git.dir(),
        &log,
    )
    .with_context(|| {
        format!(
            "could not start a worker for job {job}; `athena go {job} --wait` runs it in this terminal instead"
        )
    })?;
    let confirmed = wait_for_start(&log, offset, pid, START_WAIT, &|| {
        athena_agent::procs::group_alive(pid as i32)
    })?;
    Ok(Worker {
        pid,
        log,
        confirmed,
    })
}

/// A test hold in a nested run: the fake driver, which waits before a verifier invocation until a file
/// appears. A test that needs a job to be open, with its worker alive, for as long as it chooses sets
/// `ATHENA_FAKE_HOLD_DIR`; with it unset, nothing here runs. The real driver refuses to run in a nested run
/// and never reads the variable.
///
/// Before a verifier invocation the driver creates `<dir>/at-verifier` and waits for `<dir>/release`. By
/// then the job has a kept candidate and a resume mark, so a worker killed there leaves an interrupted job
/// that a retry or a drain resumes.
#[derive(Debug)]
pub struct HeldDriver {
    inner: FakeAgentDriver,
    dir: PathBuf,
    registry: Registry,
    give_up: Duration,
}

/// How long [`HeldDriver`] holds before it gives up with an error, so a test that never releases ends.
pub const HOLD_GIVE_UP: Duration = Duration::from_secs(120);

impl HeldDriver {
    pub fn new(
        inner: FakeAgentDriver,
        dir: PathBuf,
        registry: Registry,
        give_up: Duration,
    ) -> Self {
        HeldDriver {
            inner,
            dir,
            registry,
            give_up,
        }
    }

    fn hold(&self) -> Result<(), DriverError> {
        std::fs::create_dir_all(&self.dir)?;
        std::fs::write(self.dir.join("at-verifier"), "")?;
        let started = Instant::now();
        loop {
            if self.dir.join("release").exists() {
                return Ok(());
            }
            if self.registry.stopped() {
                return Err(DriverError::Stopped);
            }
            if started.elapsed() >= self.give_up {
                return Err(DriverError::Spawn(format!(
                    "the test hold in {} was not released within {}s",
                    self.dir.display(),
                    self.give_up.as_secs()
                )));
            }
            std::thread::sleep(START_POLL);
        }
    }
}

impl AgentDriver for HeldDriver {
    fn info(&self) -> DriverInfo {
        self.inner.info()
    }

    fn invoke(
        &self,
        spec: &AgentInvocation,
        sink: &mut dyn UsageSink,
    ) -> Result<AgentOutput, DriverError> {
        if spec.role == Role::Verifier {
            self.hold()?;
        }
        self.inner.invoke(spec, sink)
    }
}

/// The text `athena --version` shows after the name: the package version, the source commit, and a
/// `dirty` marker when the build does not name a clean commit.
pub fn version_string(build: &Build) -> String {
    let dirty = if build.dirty { ", dirty" } else { "" };
    format!("{} (commit {}{dirty})", build.version, build.source_commit)
}

/// The Claude Code binary setup chose: `$ATHENA_HOME/config.toml`'s `claude_bin`, else `claude` on `PATH`.
pub fn claude_bin() -> PathBuf {
    let config = athena_data::paths::athena_home().join("config.toml");
    if let Ok(text) = std::fs::read_to_string(&config)
        && let Ok(value) = text.parse::<toml::Table>()
        && let Some(bin) = value.get("claude_bin").and_then(|v| v.as_str())
    {
        return PathBuf::from(bin);
    }
    PathBuf::from("claude")
}

/// The real driver, created on first use, so commands that run no agent never start Claude Code.
#[derive(Debug)]
pub struct DeferredDriver {
    pinned: String,
    registry: Registry,
    driver: OnceLock<Result<ClaudeCodeDriver, String>>,
}

impl DeferredDriver {
    pub fn new(pinned: String, registry: Registry) -> Self {
        DeferredDriver {
            pinned,
            registry,
            driver: OnceLock::new(),
        }
    }
}

impl AgentDriver for DeferredDriver {
    fn info(&self) -> DriverInfo {
        DriverInfo {
            name: "claude-code".into(),
            version: self.pinned.clone(),
        }
    }

    fn invoke(
        &self,
        spec: &AgentInvocation,
        sink: &mut dyn UsageSink,
    ) -> Result<AgentOutput, DriverError> {
        let driver = self.driver.get_or_init(|| {
            ClaudeCodeDriver::new(claude_bin(), &self.pinned, self.registry.clone())
                .map_err(|e| e.to_string())
        });
        match driver {
            Ok(driver) => driver.invoke(spec, sink),
            Err(message) => Err(DriverError::Spawn(message.clone())),
        }
    }
}

/// Opens Athena for the repository containing `cwd`. Under the nested-run marker, commands that would
/// call agents or commit (`writes`) run in a scratch copy with the fake driver instead (D47).
pub fn open(cwd: &Path, writes: bool, announce: &dyn Fn(&str)) -> Result<Athena> {
    let (major, minor) = Git::version()?;
    if (major, minor) < athena_git::MIN_GIT_VERSION {
        bail!(
            "git {major}.{minor} is too old; Athena needs 2.40 or later (run ./setup.sh to check prerequisites)"
        );
    }
    let user = Git::discover(cwd).context("Athena runs inside a git repository")?;
    athena_git::attrs::refuse_info_attributes(&user)?;
    let athena_bin = std::env::current_exe().context("locating the athena binary")?;
    let build = build_info();
    if let Some(outer) = nested_marker()
        && writes
    {
        let scratch = athena_core::nested::prepare(&user)?;
        announce(&format!(
            "nested run (ATHENA_NESTED={outer}): working in a scratch copy at {} with fake agents; the repository it was started in is untouched",
            scratch.repo.display()
        ));
        let state = StateDir::new(scratch.state.clone());
        let fake = FakeAgentDriver::deterministic().with_registry(state.registry());
        let driver: std::sync::Arc<dyn AgentDriver> =
            match std::env::var_os("ATHENA_FAKE_HOLD_DIR").filter(|v| !v.is_empty()) {
                Some(dir) => std::sync::Arc::new(HeldDriver::new(
                    fake,
                    PathBuf::from(dir),
                    state.registry(),
                    HOLD_GIVE_UP,
                )),
                None => std::sync::Arc::new(fake),
            };
        return Ok(Athena {
            git: Git::at(&scratch.repo),
            state,
            driver,
            capabilities: capabilities(),
            build,
            athena_bin,
            nested: Some(outer),
            pinner: Box::new(GitPinner),
            jev: None,
        });
    }
    let state = StateDir::for_repository(&user.common_dir()?);
    // The driver only needs the pinned Claude Code version, and is built when an agent first runs. A
    // configuration that does not parse must not stop `check` and `status` from reporting it; commands
    // that run agents read the configuration again, and refuse it there.
    let config = match athena_gate::config_at(&user, user.head()?.as_deref()) {
        Ok(config) => config,
        Err(athena_gate::GateError::Config(_)) if !writes => athena_gate::builtin_config(),
        Err(other) => return Err(other.into()),
    };
    let driver = DeferredDriver::new(config.agents.claude_version.clone(), state.registry());
    Ok(Athena {
        git: user,
        state,
        driver: std::sync::Arc::new(driver),
        capabilities: capabilities(),
        build,
        athena_bin,
        nested: nested_marker(),
        pinner: Box::new(GitPinner),
        jev: athena_core::jev::shadow_from_env(),
    })
}
