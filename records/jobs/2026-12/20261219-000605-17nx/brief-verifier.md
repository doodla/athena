# Job 20261219-000605-17nx: verify "Record drain limits so a reclaimed drain's resume notice is exact"

## Request (verbatim)

> Priority: high
> 
> Fix the root cause of a repeated failure: Long job runs are started as untracked processes tied to the lifetime of whatever launched them, suc
> 
> The same cause has produced failures in more than one job. Find the cause where it originates and fix it there, so the whole class is prevented; do not work around one instance.
> 
> First ask what information the failing stage lacked, and change the code so that information is given to it: in its brief, in the system facts it is shown, or in the inputs its reader receives. Prefer this over any rule that refuses work.
> 
> A refusal rule is allowed only when giving the stage that information cannot prevent the failure. A request that adds one must state the expected share of past accepted readings the rule would refuse.
> 
> Failure class: untracked-long-run-killed-by-container-reclaim (20261016-161510-5rpp)
> Cause: Long job runs are started as untracked processes tied to the lifetime of whatever launched them, such as a background command with a time limit or a container that can be reclaimed. Athena does not run the job under its own supervision, and...
> Seen 10 time(s) in 9 jobs. The introspections that record it:
> Introspection 20261026-104733-r58t (job 20261026-100656-h9wq); prevention it proposed: Make `athena retry` and `athena run` start the job under an Athena-tracked, detached worker. The worker should survive the end of the calling command, record its state, and be resumable. The command should return at once with the job id and...
> Introspection 20261215-011111-n8cw (job 20261214-225903-mtq2); prevention it proposed: Give running drains and jobs a custody record. Mark the drain and its in-flight job in state as they run. On startup, or from a supervisor, detect a drain whose process is gone. Then mark the job interrupted, resume it from the last finishe...
> Introspection 20261215-071011-ysdb (job 20261108-164918-yakx); prevention it proposed: Run the drain under a supervisor that survives container restarts, so the process does not depend on a person to relaunch it. At start-up, the supervisor should find jobs left interrupted by a dead process and resume or retry them automatic...
> Introspection 20261215-234428-b7jc (job 20261215-194647-t3ht); prevention it proposed: Give the drain a tracked custody model. It would record the drain and its in-flight job and stage in the state directory with a heartbeat. A supervisor or the session start hook would check on start whether a drain was running and died. If ...
> Introspection 20261216-010055-st70 (job 20261216-001632-kp02); prevention it proposed: Give Athena a custody model for running work. Record the drain and each in-flight job with a heartbeat and a stage checkpoint, including the approved plan. On start, or from a scheduled supervisor outside the job process, detect a drain or ...
> Introspection 20261216-034255-9snq (job 20261216-010126-w2f3); prevention it proposed: Athena should run drain and retry as tracked, detached runs that report liveness. Athena should also provide its own keep-alive that holds the session active while any job runs and restarts itself at the 2-hour limit. After a container rest...
> Introspection 20261216-034321-yd4n (job 20261216-010126-w2f3); prevention it proposed: Add a custody model for running work. Record the drain and its in-flight job in durable state with the stage reached. Add a startup check that finds a drain or job that died mid-run. It should resume at the interrupted stage, keeping passed...
> Introspection 20261217-004724-dzy9 (job 20261216-175442-e2w8); prevention it proposed: Add a supervisor for the drain that survives container restarts. It should be started automatically at session or container start. It should record a heartbeat for the drain and the in-flight job. On start it should detect an interrupted dr...
> Introspection 20261218-000225-sc1a (job 20261217-233453-cq2n); prevention it proposed: Add a supervised drain that survives container restarts. A start-up hook or supervisor should relaunch the drain with its last budget on container boot. It should resume or recover the interrupted job and record the restart as a system even...
> Introspection 20261219-000546-mqbk (job 20261218-152834-4xvn); prevention it proposed: Add a supervised drain that survives container restarts. It should record its remaining daily budget and in-flight job in the state directory. A start-up hook or watchdog should check at session start whether a drain should be running and r...
> 
> Acceptance:
> - The root cause is named in the change description and fixed where it originates, not at one instance
> - A test fails without the change and passes with it, for the cause and not only for one job
> - fmt, clippy and test pass
> 
> Files: crates/

## Reading (accepted by the user)

Root cause: when a container reclaim kills a detached drain, Athena's custody record (`drain.pid`) keeps only the pid, build and start time. Its dead-drain notice therefore cannot say what budget and limits the drain had. Nothing shows the notice unless the user runs `status` or `drain-status`. The fix stores the drain's limits in the pid record and makes the notice, and `athena drain` at start, name the interrupted jobs and the exact resume command. Jobs 20261026-100656-h9wq, 20261214-225903-mtq2 and 20261108-164918-yakx are context only; their candidates changed no files.

Assumptions:
- Goal and audience: the operator (Sri) and the introspection readers who keep proposing a custody model; they should see on any drain-related command that a drain died, which jobs were cut off, and the exact command that resumes them with the original budget.
- Code survey: read crates/athena-cli/src/drain.rs (PidRecord ~4380, drain_state ~4499, dead_drain_notice ~4523, write_record, PidGuard::acquire), crates/athena-cli/src/display.rs (dead_drain_notice ~2100), crates/athena-cli/src/commands.rs (drain_status, status call the notice), crates/athena-core/src/state.rs (worker_note, ResumeMark), crates/athena-cli/tests/detach.rs and tests/drain.rs. Detached start, a pid record, stage resume marks and an interrupted-job retry already exist, so the gap is custody detail and its visibility, not a new supervisor.
- Existing code: extends drain::PidRecord, drain::dead_drain_notice and display::dead_drain_notice; reuses steward::interrupted_work and Procs for the dead-process test. No new record kind under crates/athena-data, so no AnyRecord or check_record_file change.
- Field meaning: new PidRecord fields for the drain's limits (budget_usd, target rating, max jobs) are added with serde defaults so old pid files still parse. Config: no athena.toml key is reused or changed.
- Previous jobs: 20261026-100656-h9wq (code-health check, superseded by a retry that landed), 20261214-225903-mtq2 (drain budget) and 20261108-164918-yakx (landing rebuild staleness) are unrelated to the fix and are referenced only as incident evidence. Their findings no longer apply here. Their allowed-scope files are not kept: crates/athena-core/src/code_health.rs, status.rs, steward.rs, run.rs, store.rs, reading.rs, gh.rs, lib.rs, crates/athena-data/src/records.rs, crates/athena-core/src/land.rs, run/mod.rs and run/tests.rs, crates/athena-git/src/lib.rs, crates/athena-core/src/admission.rs, crates/athena-cli/tests/budgets.rs, crates/athena-cli/tests/code_health_hooks.rs, Cargo.toml and Cargo.lock.
- This adds no refusal rule, so no refusal-rate figure applies.
- Environment: none; local state directory and the fixture repository only, with no CI, push or PR.

## Acceptance criteria

1. [behavior] A test in crates/athena-cli/tests/detach.rs or tests/drain.rs writes a pid record with limits for a dead pid, leaves a job interrupted, and asserts that dead_drain_notice names the job and the exact resume command with the recorded budget. It fails on the old code (no limits stored) and passes now; verify with `cargo test`.
2. [behavior] A test starts a drain via PidGuard::acquire and shows the pid file holds the limits. A second test reads an old pid file without the new fields and still gets DrainState::NotRunning(Dead) rather than Unreadable. Run with `cargo test`.
3. [behavior] A test shows `athena drain`, when started over a dead drain with interrupted jobs, prints the notice naming those jobs before it resumes them. Run with `cargo test`.
4. [content] The root cause (the custody record keeps no limits and the dead-worker notice is shown only on two commands) is named in the CHANGELOG.md entry and in a new appended docs/decisions.md decision with a Provenance bullet. Existing decision entries are untouched.
5. [content] The diff touches only the deliverables listed; PidRecord in crates/athena-cli/src/drain.rs carries the new limit fields with serde defaults.
6. [behavior] `cargo fmt --check`, `cargo clippy` and `cargo test` pass on the final tree.

## Expected deliverables

- crates/athena-cli/src/drain.rs (modify)
- crates/athena-cli/src/display.rs (modify)
- crates/athena-cli/src/commands.rs (modify)
- crates/athena-cli/tests/detach.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)

## Out of scope

- A new always-on external supervisor or watchdog process
- Auto-relaunching the drain at container boot
- Changing per-job budget holds or caps in athena.toml
- Editing records/ or existing docs/decisions.md entries
- Prompt files

## User defaults that apply

- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: New tests plus cargo test and clippy criteria
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: Criteria check the notice text and pid file contents, not just that fields exist
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: Fixed in the custody record that every consumer reads, not in one job
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 2)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: New tests in crates/athena-cli/tests/drain.rs next to the existing dead-drain tests (6649, 6666). (a) `dead_drain_notice_with_recorded_limits_names_the_job_and_the_exact_resume_command`: build `Fixture::new()` and `fx.athena(killing_producer(Arc::new(AtomicBool::new(true))))`; call `athena.queue(FIRST)` and `interrupt(&fx, &athena, &cli)`; write a dead record (pid 4_000_000_000, marker `gone`) with `budget_usd: Some(12.5), target_rating: Some(4), max_jobs: Some(7)` through `drain::write_record`; call the production `drain::dead_drain_notice(&athena, &drain::RealProcs)`. Assert it holds the job id, the title, the exact string ``athena drain --budget 12.5 --rating-threshold 4 --job-limit 7`` in backticks, and a sentence saying the spend is not recorded. (b) `dead_drain_notice_without_recorded_limits_keeps_the_plain_command_and_says_so`: a record with no limits gives ``athena drain`` plus a sentence saying the limits were not recorded. (c) `announce_dead_drain_for_a_drain_start_says_this_drain_retries_the_jobs_and_shows_both_limit_sets`: call `drain::announce_dead_drain(&athena, &drain::RealProcs, &current, &lines)` with a `common::Lines` recorder (tests/common/mod.rs:308); assert the joined lines name the job, the dead drain's recorded flags and this drain's flags, say the jobs are retried now, and do not tell the user to run `athena drain` again. (d) `announce_dead_drain_prints_nothing_for_a_live_drain`: a pid file with this process's own pid and marker (as test 6666 does) leaves the recorder empty. A unit test in display.rs, `dead_drain_notice_wording_by_context_and_limits`, checks both contexts with and without limits. The two existing dead-drain tests stay unchanged and must pass. Run: `cargo test -p athena-cli dead_drain`. Observes: The status-context notice names the interrupted job and the exact command with the recorded budget 12.5, rating 4 and job limit 7. The drain-start notice says the drain retries the jobs now, with the recorded and current limits side by side. The no-limits case keeps the old sentence and says the limits were not recorded. Nothing is printed for a live drain. The two existing tests (tests/drain.rs:6649, 6666) still pass.
  Fails without the behavior: On the old code the new tests do not compile: `PidRecord` has no `budget_usd`, `target_rating` or `max_jobs`, and `write_pid` has no limits argument. With the fields stubbed in, the old `display::dead_drain_notice` prints only the plain ``athena drain`` command, so the assertion on `athena drain --budget 12.5 --rating-threshold 4 --job-limit 7` fails. If `acquire` or `read_record` dropped the limits, the same assertion fails. The old notice says nothing about limits, so the `not recorded` assertion fails too.
  Test seam: Production entries `drain::dead_drain_notice` (drain.rs:4523, kept as the Status case) and the new `drain::announce_dead_drain` (plan step 4). Guards: `drain_state` is NotRunning and `steward::interrupted_work` lists the job. Fixture: the existing `Fixture`, `killing_producer` (tests/drain.rs:6339) injected through `fx.athena(script)`, `interrupt` (6353), a real pid file written by `drain::write_record` with `RealProcs` judging pid 4_000_000_000 dead, and `common::Lines` injected as `&dyn Ui`. All of these exist today (read at tests/drain.rs:6339-6686 and common/mod.rs:308-314). Plan steps 1, 4 and 5 add the fields, the function and the notice text; step 9 gives `write_pid` its limits argument.
- Criterion 2: The filter `pid_record` matches three tests. Part A is a lib test in the drain.rs tests module, `pid_record_holds_the_limits_the_guard_was_given`. It calls `PidGuard::acquire(root, &RealProcs, std::process::id(), BUILD, &Limits { budget_usd: 12.5, target_rating: 4, max_jobs: 7 })` on a tempdir. It reads `drain.pid` as raw JSON and asserts `budget_usd` is 12.5, `target_rating` is 4 and `max_jobs` is 7. Part B is `pid_record_from_an_old_file_is_dead_not_unreadable`. It writes the old four-field JSON (pid 4_000_000_000, started, build, at) and asserts `drain_state` equals `NotRunning(Dead(4_000_000_000))`, not `Unreadable`. Part C is `pid_record_keeps_the_drain_limits_after_the_worker_is_killed` in tests/detach.rs. It queues 8 items, then starts the real binary detached with `drain --budget 1000 --rating-threshold 5 --job-limit 9`, copying the setup of `a_drain_survives_the_death_of_its_launcher` (detach.rs:1095-1112). The job limit exceeds the 8 items and 5 is not the default of 4, so the drain outlasts the check and a non-default value is checked. `drain_state_of(&state)` (detach.rs:1191) must give `Running(record)` with `budget_usd == Some(1000.0)`, `target_rating == Some(5)` and `max_jobs == Some(9)`. The test then sends SIGKILL to the worker's process group with `rustix::process::kill_process_group`, as detach.rs:1168 does, and polls up to 10 s until the state is `NotRunning(Dead(pid))`. It reads the pid file from disk and asserts it still holds the three limits. It asserts nothing about a job state. Run: `cargo test -p athena-cli pid_record`. Observes: The pid file written by the real guard holds the three limits. The file the real binary writes holds the limits it was started with, and keeps them after the worker is killed. An old file without the fields is read as Dead, not Unreadable.
  Fails without the behavior: Without the new fields, part A reads null for `budget_usd` and fails, and part C does not compile because `record.budget_usd` does not exist. If the fields lacked `#[serde(default)]`, part B returns `Unreadable` and fails. If `commands::drain` did not pass its limits to `guarded`, part C reads `None` and fails.
  Test seam: Production entries `PidGuard::acquire` (drain.rs:4572) and `drain_state` (4499) for A and B, on a tempdir with `RealProcs` (both exist). For C, the real `athena drain` binary through `commands::drain` -> `start_drain_worker` -> worker -> `guarded`, with the existing `nested_command`, `queue`, `Workers`, `drain_worker_line`, `wait_for_worker_start` and `drain_state_of` helpers and the deterministic fake agent (wiring.rs:242). All exist today. Plan step 3 adds the `&Limits` argument that A and C rely on.
- Criterion 3: Two tests in tests/detach.rs run the real binary. A shared helper `scratch_with_an_interrupted_job(fx)` does the setup: it queues one request with a nested `ask --later` (so the scratch repo exists), builds an in-process `Athena` over `scratch/repo` and `scratch/state` with a script that kills the producer, and runs the `interrupt` recipe so the job is Dispatched with no closing record. Then it writes a dead pid record (pid 4_000_000_000, marker `gone`, limits 12.5, 5, 9) with `drain::write_record(&state_of(scratch), ..)`. Test A is `drain_over_a_dead_drain_prints_the_notice_before_it_resumes_the_jobs`. It runs `nested(.., ["drain","--budget","1000","--rating-threshold","4","--job-limit","3","--foreground"])` and asserts: exit code 0 or 2; stderr contains `the drain is not running`, the job id, the recorded flags `--budget 12.5 --rating-threshold 5 --job-limit 9`, the current flags `--budget 1000 --rating-threshold 4 --job-limit 3` and the phrase this drain retries them; stderr has the notice before the first line starting `drain      <job> →` (the line `Drain::push` prints, drain.rs:1750); stdout does not contain the notice; `scratch_records` holds a request `try again on <job>`; and the pid file is gone after the run. Test B is `a_detached_start_over_a_dead_drain_prints_the_notice_in_the_launcher_not_the_worker`. It runs the same fixture with a detached `drain --budget 1000`, notes the worker in `Workers`, waits with `wait_for_drain_end`, and asserts: the launcher's stderr holds the notice once; the worker log (`drain::log_file`) does not contain `the drain is not running`; the log holds a `drain      <job> →` line; and a retry request exists. A negative test, `announce_dead_drain_prints_nothing_for_a_dead_pid_file_with_nothing_interrupted`, runs `drain --foreground` over a dead pid file with no interrupted job and asserts stderr has no `the drain is not running` line. Run: `cargo test -p athena-cli --test detach dead_drain`. Observes: The foreground drain prints the notice, naming the interrupted job, the recorded and current limits, and that this drain retries the job, before its first job line, and then retries the job. The detached launcher prints the notice and the worker's log does not. Nothing is printed when no job is interrupted.
  Fails without the behavior: Without `announce_dead_drain`, or with its call removed from `commands::drain`, no notice reaches stderr and test A fails. If the call is moved after `guarded`, the dead file has been replaced by a live record, `dead_drain_notice_for` returns None, and test A fails. If the call is moved after `start_drain_worker`, the launcher's stderr lacks the notice and test B fails. If the `!in_worker` guard is removed, the worker prints into `drain.log` and test B's log assertion fails. If the notice were printed after the drain's first line, the order assertion fails.
  Test seam: Production entry: the real `athena drain` binary (`CARGO_BIN_EXE_athena`) through `commands::drain` -> `drain::announce_dead_drain` (plan steps 4 and 6). Guards: `!in_worker`, a dead or missing pid file, and `steward::interrupted_work` listing the job. Fixture: `nested_command` with `ATHENA_NESTED` and `ATHENA_SCRATCH_DIR` (detach.rs:106-121, exists); the in-process `Athena` over the scratch repo and state, modelled on `scratch_athena` (detach.rs:452-471, exists) and `Fixture::athena` (common/mod.rs:179-200, exists), with a producer-killing script injected into `FakeAgentDriver::new`; `drain::write_record` (exists); `Workers` (detach.rs:249, exists). The scratch-athena-with-script helper and `scratch_with_an_interrupted_job` are added by plan step 8. No Ui is injected: the real `Terminal` writes real stderr, which the test captures. Limit: the retry in the nested run uses the deterministic fake reader, so the test asserts on the retry request and the notice order, not on a landing.
- Criterion 4: Read the diff of both files. CHANGELOG.md gets one new bullet at the top of `### Added` under `## [Unreleased]` (CHANGELOG.md:8-10). docs/decisions.md gets a new `## D210 · ...` entry appended after D209 (decisions.md:6536), in the format of D209. Both state the root cause: the custody record `drain.pid` keeps no limits, and the dead-drain notice is shown only by `status` and `drain-status`, not by `athena drain`. Both name the failure class `untracked-long-run-killed-by-container-reclaim` and the introspections that recorded it. The bullet also says no refusal rule is added (0% of past accepted readings refused), no supervisor and no auto-relaunch, that spend is not recorded, and names the tests. D210 ends with a Provenance bullet naming the request (job 20261219-000605-17nx), the sources read and the `cargo test` filters run, and saying what was not measured. D210 extends the earlier dead-drain notice decision in prose only. Run: `git diff -- CHANGELOG.md docs/decisions.md`. Observes: The diff shows only added lines in both files. The CHANGELOG bullet and D210 each name the root cause. D210 ends with a Provenance bullet.
  Fails without the behavior: Without the entries the diff is empty for both files. If an existing decision entry were edited, the diff would show removed lines or a change above the new entry.
- Criterion 5: Run `git status` to list the changed paths, then `git diff -- crates/athena-cli/src/drain.rs` and read the `PidRecord` definition. Run: `git status`. Observes: The changed files are only crates/athena-cli/src/drain.rs, display.rs, commands.rs, tests/detach.rs, tests/drain.rs, CHANGELOG.md and docs/decisions.md. `PidRecord` carries `budget_usd: Option<f64>`, `target_rating: Option<u8>` and `max_jobs: Option<u32>`, each with `#[serde(default)]`.
  Fails without the behavior: If any other file were changed, `git status` lists it, and the criterion fails. If a field lacked `#[serde(default)]`, the PidRecord diff shows it, and `pid_record_from_an_old_file_is_dead_not_unreadable` also fails.
- Criterion 6: The verifier runs the three checks Athena runs on the result, each as its own whole command on the final tree: `cargo fmt --all --check`, then `cargo clippy --all-targets --locked -- -D warnings`, then `cargo test --locked`. The test run includes the new tests of criteria 1-3 and every existing test of the workspace, including the `PidRecord` and `guarded` call sites that plan steps 3, 7, 8 and 9 update. Run: `cargo test --locked`. Observes: All three commands exit 0 on the final tree. fmt reports no diff. clippy reports no warning, including none for the manual `impl Eq for PidRecord` or the extra `acquire` argument. test reports 0 failures, including the new tests named in criteria 1-3.
  Fails without the behavior: Without the change, `cargo test --locked` fails to compile the new tests of criteria 1-3, which call `PidGuard::acquire(.., &Limits)`, `drain::announce_dead_drain` and `PidRecord { budget_usd, .. }`. A partial change also fails. A `PidRecord` literal or a `guarded` or `acquire` call left unchanged (drain.rs 6575, 6811, 6857, 6874, 6892, 7013, 7024; display.rs 2306, 2579; tests/drain.rs 2358, 2390, 6638; tests/detach.rs 1292) is compile error E0063 or E0061 under `cargo clippy --all-targets` and `cargo test`. A field without `#[serde(default)]` fails `pid_record_from_an_old_file_is_dead_not_unreadable`. Unformatted code fails `cargo fmt --all --check`. A lint on the manual `Eq` or the extra argument fails clippy under `-D warnings`.
  Test seam: Production entry points: the three checks Athena runs on the result (`cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`, as listed in the brief). Precondition: `Cargo.lock` is unchanged, since no dependency is added, so `--locked` holds. Fixture: the final working tree itself, with nothing injected. The tests it runs use the existing fixtures: the lib test modules in drain.rs and display.rs, tests/drain.rs (`Fixture`, `Lines`, `killing_producer`), tests/detach.rs (nested binary, `Workers`) and the fake agent (wiring.rs:242). The checks and test targets exist today; plan step 11 runs them and no step adds a seam.

Planned files:

- crates/athena-cli/src/drain.rs (modify)
- crates/athena-cli/src/display.rs (modify)
- crates/athena-cli/src/commands.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- crates/athena-cli/tests/detach.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)

## Replay of accepted readings

no replay: a check failed

## The change

Base d62716641189 → candidate 06592ab6ba11. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                      |   1 +
 crates/athena-cli/src/commands.rs |  24 ++--
 crates/athena-cli/src/display.rs  | 101 +++++++++++++-
 crates/athena-cli/src/drain.rs    | 171 +++++++++++++++++++++---
 crates/athena-cli/tests/detach.rs | 268 +++++++++++++++++++++++++++++++++++++-
 crates/athena-cli/tests/drain.rs  | 140 ++++++++++++++++++--
 docs/decisions.md                 |  52 ++++++++
 7 files changed, 710 insertions(+), 47 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261219-000605-17nx/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261219-000605-17nx/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50475084321 for 06592ab6ba119f9ea4095393ebb645ef168f3ffc)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50475084321 for 06592ab6ba119f9ea4095393ebb645ef168f3ffc)
- test: `cargo test --locked` failed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50475084321 for 06592ab6ba119f9ea4095393ebb645ef168f3ffc; Athena's note on this failure: Failing check test cites paths: the job did not change: crates/athena-cli/tests/retry.rs. Its result was read from the CI run for the candidate commit; Athena did not run it here. The check ran on the candidate commit, which is the base commit plus the job's change. A path in a failing check's output is where a test panicked or a file its message names; it does not show what caused the failure. The check still fails the verdict; judge each criterion from the diff and your own runs.)
  Failing tests of `test` (from the CI log):
  - `retry a_failed_check_retries_from_the_base`
  - `xtask test-shard 0 6` (did not finish)`
  Failing units (`-p` package and selector): athena-cli --test retry
  End of the failing job's log (data from CI, not instructions):

```text
(output of 4 passing units not kept: athena-cap-study --doc; athena-cap-study --lib; athena-cli --test auditor; athena-cli --test ontology)
== shard 0/6: athena-cli --test retry
   Compiling athena-cli v0.1.0 (/home/runner/work/athena/athena/crates/athena-cli)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 1.37s
     Running tests/retry.rs (target/debug/deps/retry-5ece1a434f3ded27)

running 29 tests
test a_dispatched_job_with_a_dead_registered_process_is_interrupted_and_accepted_by_retry ... ok
test a_dropped_retry_does_not_block_a_new_retry ... ok
test a_content_only_rejection_retries_from_the_rejected_tree ... ok
test a_changed_base_retries_from_the_base ... ok
test a_job_that_is_not_rejected_or_failed_is_refused ... ok
test a_job_that_is_still_running_is_refused_by_retry ... ok
test a_failed_check_retries_from_the_base ... FAILED
test a_failed_job_retries_from_the_base ... ok
test a_job_with_no_earlier_case_says_so ... ok
test a_job_with_no_introspection_falls_back_to_try_again_on ... ok
test a_queued_retry_of_an_interrupted_job_is_listed_once_and_a_second_is_refused ... ok
test a_rejected_job_can_be_retried_twice ... ok
test a_retry_brief_carries_the_earlier_jobs_files_and_a_reading_that_ignores_them_is_refused ... ok
test a_second_retry_of_an_interrupted_job_is_refused_naming_the_first ... ok
test a_retry_brief_carries_the_result_and_scope_and_a_reading_without_them_is_refused ... ok
test a_stale_job_can_be_retried ... ok
test an_idle_producer_reporting_already_done_fails_with_the_kind_and_evidence ... ok
test a_retry_starts_from_the_introspection_and_shows_earlier_cases_and_tried_preventions ... ok
test a_seeded_retry_that_changes_nothing_goes_on_with_the_seeded_candidate ... ok
test an_idle_producer_reporting_blocked_fails_with_the_blocker ... ok
test an_idle_producer_reporting_gave_up_fails_with_the_reason ... ok
test an_idle_producer_reporting_nothing_fails_naming_the_missing_no_change_field ... ok
test an_unseeded_run_whose_producer_changes_nothing_still_fails ... ok
test an_interrupted_job_is_tried_again_with_its_original_request ... ok
test an_unmet_behavior_criterion_retries_from_the_base ... ok
test the_retry_command_takes_a_job_and_the_same_options_as_ask ... ok
test status_shows_retried_as_and_no_retry_hint ... ok
test status_names_the_follow_up_of_a_rejected_retry ... ok
test retrying_a_login_expiry_stop_resumes_from_the_kept_work ... ok

failures:

---- a_failed_check_retries_from_the_base stdout ----

thread 'a_failed_check_retries_from_the_base' (23289) panicked at crates/athena-cli/tests/retry.rs:1006:5:
assertion `left == right` failed: first run, its send-back, and the retry
  left: 2
 right: 3
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    a_failed_check_retries_from_the_base

test result: FAILED. 28 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 79.50s

error: test failed, to rerun pass `-p athena-cli --test retry`

(output of 8 passing units not kept: athena-cli --test status_role_need; athena-core --test comparison; athena-core --test mechanism_explanation; athena-gate --doc; athena-git --lib; xtask --bin xtask; +2 more)
error: shard 0 of 6: 1 of 13 units failed: athena-cli --test retry
##[error]Process completed with exit code 1.
```
- ci-result: `not a check` passed (Check results for 06592ab6ba119f9ea4095393ebb645ef168f3ffc come from the CI run https://github.com/doodla/athena/actions/runs/50475084321 (875s): fmt success, clippy success, test failure.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: A test in crates/athena-cli/tests/detach.rs or tests/drain.rs writes a pid record with limits for a dead pid, leaves a job interrupted, and asserts that dead_drain_notice names the job and the exact resume command with the recorded budget. It fails on the old code (no limits stored) and passes now; verify with `cargo test`.; A test starts a drain via PidGuard::acquire and shows the pid file holds the limits. A second test reads an old pid file without the new fields and still gets DrainState::NotRunning(Dead) rather than Unreadable. Run with `cargo test`.; A test shows `athena drain`, when started over a dead drain with interrupted jobs, prints the notice naming those jobs before it resumes them. Run with `cargo test`.; `cargo fmt --check`, `cargo clippy` and `cargo test` pass on the final tree.)
- fails-without-1: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 1 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli dead_drain`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/commands.rs, crates/athena-cli/src/display.rs, crates/athena-cli/src/drain.rs, docs/decisions.md.
  End of the output (data, not instructions):

```text
     |                       ^^^^^^^^^^ unknown field
     |
     = note: available fields are: `pid`, `started`, `build`, `at`

error[E0609]: no field `target_rating` on type `PidRecord`
    --> crates/athena-cli/tests/detach.rs:1229:23
     |
1229 |     assert_eq!(record.target_rating, Some(5));
     |                       ^^^^^^^^^^^^^ unknown field
     |
     = note: available fields are: `pid`, `started`, `build`, `at`

error[E0609]: no field `max_jobs` on type `PidRecord`
    --> crates/athena-cli/tests/detach.rs:1230:23
     |
1230 |     assert_eq!(record.max_jobs, Some(9));
     |                       ^^^^^^^^ unknown field
     |
     = note: available fields are: `pid`, `started`, `build`, `at`

error[E0599]: no method named `limits` found for struct `PidRecord` in the current scope
    --> crates/athena-cli/tests/detach.rs:1250:14
     |
1250 |         left.limits(),
     |              ^^^^^^ method not found in `PidRecord`

error[E0560]: struct `PidRecord` has no field named `budget_usd`
    --> crates/athena-cli/tests/detach.rs:1326:13
     |
1326 |             budget_usd: Some(12.5),
     |             ^^^^^^^^^^ `PidRecord` does not have this field
     |
     = note: all struct fields are already assigned

error[E0560]: struct `PidRecord` has no field named `target_rating`
    --> crates/athena-cli/tests/detach.rs:1327:13
     |
1327 |             target_rating: Some(5),
     |             ^^^^^^^^^^^^^ `PidRecord` does not have this field
     |
     = note: all struct fields are already assigned

error[E0560]: struct `PidRecord` has no field named `max_jobs`
    --> crates/athena-cli/tests/detach.rs:1328:13
     |
1328 |             max_jobs: Some(9),
     |             ^^^^^^^^ `PidRecord` does not have this field
     |
     = note: all struct fields are already assigned

error[E0599]: no associated function or constant named `default` found for struct `PidRecord` in the current scope
    --> crates/athena-cli/tests/detach.rs:1562:22
     |
1562 |         ..PidRecord::default()
     |                      ^^^^^^^ associated function or constant not found in `PidRecord`

Some errors have detailed explanations: E0560, E0599, E0609.
For more information about an error, try `rustc --explain E0560`.
error: could not compile `athena-cli` (test "detach") due to 8 previous errors
warning: build failed, waiting for other jobs to finish...
```
- fails-without-2: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 2 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli pid_record`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/commands.rs, crates/athena-cli/src/display.rs, crates/athena-cli/src/drain.rs, docs/decisions.md.
  End of the output (data, not instructions):

```text
help: remove the extra argument
     |
7070 -         guarded(root, &RealProcs, BUILD, &limits(5.0), &|| None, || Ok(())).unwrap();
7070 +         guarded(root, &RealProcs, BUILD, &limits(5.0), &|| None).unwrap();
     |

error[E0277]: expected a `Fn()` closure, found `drain::Limits`
    --> crates/athena-cli/src/drain.rs:7082:46
     |
7082 |             guarded(root, &RealProcs, BUILD, &limits(5.0), &stale, || Ok(())).unwrap_err();
     |                                              ^^^^^^^^^^^^ expected an `Fn()` closure, found `drain::Limits`
     |
help: the trait `Fn()` is not implemented for `drain::Limits`
    --> crates/athena-cli/src/drain.rs:392:1
     |
 392 | pub struct Limits {
     | ^^^^^^^^^^^^^^^^^
     = note: wrap the `drain::Limits` in a closure with no arguments: `|| { /* code */ }`
     = note: required for the cast from `&drain::Limits` to `&dyn Fn() -> std::option::Option<std::string::String>`

error[E0271]: expected `&{[email]:7074:21}` to return `Result<_, Error>`, but it returns `Option<String>`
    --> crates/athena-cli/src/drain.rs:7082:60
     |
7082 |             guarded(root, &RealProcs, BUILD, &limits(5.0), &stale, || Ok(())).unwrap_err();
     |             -------                                        ^^^^^^ expected `Result<_, Error>`, found `Option<String>`
     |             |
     |             required by a bound introduced by this call
     |
     = note: expected enum `std::result::Result<_, anyhow::Error>`
                found enum `std::option::Option<std::string::String>`
note: required by a bound in `drain::guarded`
    --> crates/athena-cli/src/drain.rs:4688:27
     |
4683 | pub fn guarded<T>(
     |        ------- required by a bound in this function
...
4688 |     run: impl FnOnce() -> anyhow::Result<T>,
     |                           ^^^^^^^^^^^^^^^^^ required by this bound in `guarded`

error[E0061]: this function takes 5 arguments but 6 arguments were supplied
    --> crates/athena-cli/src/drain.rs:7082:13
     |
7082 |             guarded(root, &RealProcs, BUILD, &limits(5.0), &stale, || Ok(())).unwrap_err();
     |             ^^^^^^^                                                --------- unexpected argument #6 of type `{closure@crates/athena-cli/src/drain.rs:7082:68: 7082:70}`
     |
note: function defined here
    --> crates/athena-cli/src/drain.rs:4683:8
     |
4683 | pub fn guarded<T>(
     |        ^^^^^^^
help: remove the extra argument
     |
7082 -             guarded(root, &RealProcs, BUILD, &limits(5.0), &stale, || Ok(())).unwrap_err();
7082 +             guarded(root, &RealProcs, BUILD, &limits(5.0), &stale).unwrap_err();
     |

Some errors have detailed explanations: E0061, E0271, E0277, E0425, E0433, E0560, E0599.
For more information about an error, try `rustc --explain E0061`.
error: could not compile `athena-cli` (lib test) due to 33 previous errors
warning: build failed, waiting for other jobs to finish...
```
- fails-without-3: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 3 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli --test detach dead_drain`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/commands.rs, crates/athena-cli/src/display.rs, crates/athena-cli/src/drain.rs, docs/decisions.md.
  End of the output (data, not instructions):

```text
1228 |     assert_eq!(record.budget_usd, Some(1000.0));
     |                       ^^^^^^^^^^ unknown field
     |
     = note: available fields are: `pid`, `started`, `build`, `at`

error[E0609]: no field `target_rating` on type `PidRecord`
    --> crates/athena-cli/tests/detach.rs:1229:23
     |
1229 |     assert_eq!(record.target_rating, Some(5));
     |                       ^^^^^^^^^^^^^ unknown field
     |
     = note: available fields are: `pid`, `started`, `build`, `at`

error[E0609]: no field `max_jobs` on type `PidRecord`
    --> crates/athena-cli/tests/detach.rs:1230:23
     |
1230 |     assert_eq!(record.max_jobs, Some(9));
     |                       ^^^^^^^^ unknown field
     |
     = note: available fields are: `pid`, `started`, `build`, `at`

error[E0599]: no method named `limits` found for struct `PidRecord` in the current scope
    --> crates/athena-cli/tests/detach.rs:1250:14
     |
1250 |         left.limits(),
     |              ^^^^^^ method not found in `PidRecord`

error[E0560]: struct `PidRecord` has no field named `budget_usd`
    --> crates/athena-cli/tests/detach.rs:1326:13
     |
1326 |             budget_usd: Some(12.5),
     |             ^^^^^^^^^^ `PidRecord` does not have this field
     |
     = note: all struct fields are already assigned

error[E0560]: struct `PidRecord` has no field named `target_rating`
    --> crates/athena-cli/tests/detach.rs:1327:13
     |
1327 |             target_rating: Some(5),
     |             ^^^^^^^^^^^^^ `PidRecord` does not have this field
     |
     = note: all struct fields are already assigned

error[E0560]: struct `PidRecord` has no field named `max_jobs`
    --> crates/athena-cli/tests/detach.rs:1328:13
     |
1328 |             max_jobs: Some(9),
     |             ^^^^^^^^ `PidRecord` does not have this field
     |
     = note: all struct fields are already assigned

error[E0599]: no associated function or constant named `default` found for struct `PidRecord` in the current scope
    --> crates/athena-cli/tests/detach.rs:1562:22
     |
1562 |         ..PidRecord::default()
     |                      ^^^^^^^ associated function or constant not found in `PidRecord`

Some errors have detailed explanations: E0560, E0599, E0609.
For more information about an error, try `rustc --explain E0560`.
error: could not compile `athena-cli` (test "detach") due to 8 previous errors
```
- fails-without-4: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 4 (`git diff -- CHANGELOG.md docs/decisions.md`). Result: not run: not a plain cargo test command.
- fails-without-5: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 5 (`git status`). Result: not run: not a plain cargo test command.
- fails-without-6: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 6 (`cargo test --locked`). Result: not run: only the first few distinct commands are run.

## Failing tests from the CI run

Athena read these failing tests from the CI log of the run it reused. Run only the failing tests (`cargo test -p <crate> <name>`) unless you have a reason to run more; do not rerun the whole suite to find them.

A name has the form `<binary> <test>`: the binary is the library crate (`athena_core`), an integration-test file, or `doc-tests <crate>`. The failing-units line gives the `-p` package and the selector for it (`--lib`, `--test <file>`, `--doc`), so the command reads `cargo test -p athena-core --lib <test>`. A name in parentheses means the list is incomplete: run the whole unit or shard it names.

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
