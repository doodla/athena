# Job 20261217-004740-jsgr: verify "Detach `athena drain` into a tracked worker so it outlives its caller"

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
> Seen 8 time(s) in 7 jobs. The introspections that record it:
> Introspection 20261026-104733-r58t (job 20261026-100656-h9wq); prevention it proposed: Make `athena retry` and `athena run` start the job under an Athena-tracked, detached worker. The worker should survive the end of the calling command, record its state, and be resumable. The command should return at once with the job id and...
> Introspection 20261215-011111-n8cw (job 20261214-225903-mtq2); prevention it proposed: Give running drains and jobs a custody record. Mark the drain and its in-flight job in state as they run. On startup, or from a supervisor, detect a drain whose process is gone. Then mark the job interrupted, resume it from the last finishe...
> Introspection 20261215-071011-ysdb (job 20261108-164918-yakx); prevention it proposed: Run the drain under a supervisor that survives container restarts, so the process does not depend on a person to relaunch it. At start-up, the supervisor should find jobs left interrupted by a dead process and resume or retry them automatic...
> Introspection 20261215-234428-b7jc (job 20261215-194647-t3ht); prevention it proposed: Give the drain a tracked custody model. It would record the drain and its in-flight job and stage in the state directory with a heartbeat. A supervisor or the session start hook would check on start whether a drain was running and died. If ...
> Introspection 20261216-010055-st70 (job 20261216-001632-kp02); prevention it proposed: Give Athena a custody model for running work. Record the drain and each in-flight job with a heartbeat and a stage checkpoint, including the approved plan. On start, or from a scheduled supervisor outside the job process, detect a drain or ...
> Introspection 20261216-034255-9snq (job 20261216-010126-w2f3); prevention it proposed: Athena should run drain and retry as tracked, detached runs that report liveness. Athena should also provide its own keep-alive that holds the session active while any job runs and restarts itself at the 2-hour limit. After a container rest...
> Introspection 20261216-034321-yd4n (job 20261216-010126-w2f3); prevention it proposed: Add a custody model for running work. Record the drain and its in-flight job in durable state with the stage reached. Add a startup check that finds a drain or job that died mid-run. It should resume at the interrupted stage, keeping passed...
> Introspection 20261217-004724-dzy9 (job 20261216-175442-e2w8); prevention it proposed: Add a supervisor for the drain that survives container restarts. It should be started automatically at session or container start. It should record a heartbeat for the drain and the in-flight job. On start it should detect an interrupted dr...
> 
> Acceptance:
> - The root cause is named in the change description and fixed where it originates, not at one instance
> - A test fails without the change and passes with it, for the cause and not only for one job
> - fmt, clippy and test pass
> 
> Files: crates/

## Reading (accepted by the user)

Root cause: `athena go/ask/retry` already hand a job to a detached worker in its own session (spawn_worker), but `athena drain` still runs the long loop inside the launching process (commands::drain), so a time-limited background command or a reclaimed container kills it. Make `drain` start a detached worker by default (same detach_wanted/spawn_worker path, with --foreground/--json opting out) and return at once with the pid and log; interrupted jobs are already picked up by the next drain via interrupted_work.

Assumptions:
- Code survey: read crates/athena-cli/src/commands.rs (drain at ~342, detach_wanted, spawn_worker, WORKER_ENV, worker marker), crates/athena-cli/src/main.rs (Command::Drain dispatch ~1210, go detach ~1040, worker marker ~656), crates/athena-cli/src/drain.rs (guarded one-drain pid file, drain_restart via wiring::spawn_detached), crates/athena-core/src/steward.rs (interrupted_work, which the drain already retries), crates/athena-cli/tests/detach.rs (real-binary detach test with nested marker and scratch dir). No new record or data file is added, so check_record_file/AnyRecord/round-trip are not touched.
- Existing code: extend commands::detach_wanted, spawn_worker, worker_binary and the display::foreground_notice style notice in crates/athena-cli/src/ rather than writing a new supervisor; reuse drain::guarded so a second live drain is still refused; reuse crates/athena-cli/tests/detach.rs patterns.
- Goal/audience: the operator (Sri) and agents launching `athena drain` from a time-limited background command or a reclaimable container; they should see the drain keep running after the launcher ends.
- The failing stage lacked the knowledge that drain should not live in the caller's process; the fix gives it its own session rather than adding a refusal rule. No refusal rule is added, so no refused-reading share applies.
- Heartbeat/custody records proposed by the introspections are out of scope: existing drain pid file, interrupted_work and `athena retry` already cover detection and resume.
- Field meaning: no existing field or config key is reused; the worker marker ATHENA_JOB_WORKER is read only for `go` today, and drain will be marked with a separate drain-worker path so a stray copy changes no other command.
- Prior jobs 20261026-100656-h9wq, 20261214-225903-mtq2 and 20261108-164918-yakx are cited only as sightings of the class; none recorded a candidate. Their scopes (code_health.rs, status/gh/store/reading/records edits; budgets/admission edits; land.rs and run/mod.rs rebuild work) are not kept here and are excluded in out_of_scope as unrelated or already handled.

## Acceptance criteria

1. [content] The change description names the root cause (a long drain run as a process tied to its launcher's lifetime) and the fix sits in crates/athena-cli/src/commands.rs and main.rs where `drain` is started, not in one job's handling.
2. [behavior] A new test in crates/athena-cli/tests/detach.rs runs the built binary with `drain` under the nested marker with a scratch dir, kills the caller's process group or lets the caller exit, and shows the drain worker (own session, pid in `drain-status`) is still alive and writes its log; run `cargo test -p athena-cli --test detach`. The test fails on the code before the change (drain runs in-process and dies with the caller).
3. [behavior] A unit test of detach_wanted/the drain start path shows `--foreground`, `--json` and a worker itself still run the drain in-process, and a second `athena drain` while one is live is still refused; run `cargo test -p athena-cli`.
4. [content] `athena drain --help` text in crates/athena-cli/src/main.rs and the notice in crates/athena-cli/src/display.rs say the drain runs in a detached worker, its log path, and how to run it in the foreground.
5. [content] CHANGELOG.md has an entry for the change and docs/decisions.md gets a new appended decision with a Provenance bullet; no existing entry is edited.
6. [behavior] cargo fmt --check, cargo clippy and cargo test pass (Athena's recorded checks on the final tree).

## Expected deliverables

- crates/athena-cli/src/commands.rs (modify)
- crates/athena-cli/src/main.rs (modify)
- crates/athena-cli/src/display.rs (modify)
- crates/athena-cli/tests/detach.rs (modify)
- crates/athena-cli/src/drain.rs (modify)
- crates/athena-cli/src/wiring.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)

## Out of scope

- Heartbeat/custody records and a separate supervisor service
- Code-health check files from job 20261026-100656-h9wq (code_health.rs, status.rs, gh.rs, store.rs, reading.rs, records.rs, Cargo changes)
- Budget/admission changes from job 20261214-225903-mtq2 (drain budget stop, admission.rs, budgets tests)
- Landing-rebuild stale-base work from job 20261108-164918-yakx (land.rs, run/mod.rs, athena-git)
- Any new refusal rule
- Edits to athena.toml, defaults.toml, workflows or records/

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criteria check the drain surviving its caller, not that wiring exists.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: Fix at where drain is launched, covering the class rather than one job.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: fmt, clippy and test criterion plus a test failing without the change.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 2)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: Read the diff and the new decision entry. Run: `git diff -- crates/athena-cli/src/commands.rs crates/athena-cli/src/main.rs docs/decisions.md CHANGELOG.md`. Observes: The detach decision sits in `commands::drain` and main.rs, where the drain is started (not in one job's handling). D200's Case and the CHANGELOG bullet name the root cause: a long drain run as a process tied to its launcher's lifetime, which D197 left in place when it detached the job commands.
- Criterion 2: Two new integration tests run the built binary under the nested marker with a persistent scratch directory. Test A, `drain_starts_a_detached_session_leader_worker_and_returns` (empty queue): `athena drain --budget 1000` exits 0 and prints `worker pid N · drain · log L`; L equals `drain::log_file(scratch/state)`; stderr carries the notice once, with the pid, log path, `athena drain-status`, `athena drain-stop --wait` and `--foreground`. After the end line: the first log line is the start line with `session == pid != the test's session`; the end code is 2 and the log holds `Stop::QueueEmpty.label()`; `drain::pid_file` is gone. Test B, `a_drain_survives_the_death_of_its_launcher`: the test queues 4 requests with `nested(.., ["ask","--later",..])` (the producer adds explicit acceptance bullets if the drain reports an item not worked) and starts `sh -c '"$0" drain --budget 1000 > "$1" 2>&1; exec sleep 600'` in its own process group with `ATHENA_DRAIN_WORKER` and `ATHENA_JOB_WORKER` removed. Once the output names the worker, it asserts the worker leads its own session in another group and `drain_state(scratch/state, &RealProcs)` is `Running` with that pid (the parent returns only after this holds). It SIGKILLs the launcher's group and then, in this order, asserts the log has no end line, `RealProcs.start_marker(pid)` is `Some`, and `drain_state` is still `Running(pid)`. A failure message says to queue more items; the assertion is not weakened. Then it writes `drain::stop_file(scratch/state)`, waits for the end line (code 0 or 2), and asserts the log holds a `Stop` label from `Stop::ALL` and the pid file is gone. A `Workers` drop guard kills any worker left on failure. Run: `cargo test -p athena-cli --test detach`. Observes: Both new tests pass; the existing detach tests (go, ask/retry/approve-work `--yes`, survival of a job, foreground, worker mode, json, nested without scratch, kill switch, stray job marker) still pass. The after-kill state proves the worker outlived the caller, not only that it ended eventually. That the 4-item drain stays alive for the check is an estimate (each nested job run takes seconds), not a measurement; the assertions fail loudly if it does not.
  Fails without the behavior: Before the change the drain runs in the launcher. Test A: stdout has no `worker pid` line, so `drain_worker_line` panics. Test B: it fails at the same line. Even without that line, the SIGKILL of the launcher's group kills the in-process drain, so the after-kill assertions fail: the start marker is `None`, and no end line is ever written.
  Test seam: Entry point: `athena drain` through `commands::drain` -> `start_drain_worker` -> `wiring::spawn_worker` -> `drain::guarded` in the worker. Fixture: `Fixture::new()` plus `nested_command` (detach.rs:104) with `ATHENA_NESTED` and a persistent `ATHENA_SCRATCH_DIR`: fake agents, real detach, real pid file; exists. State is read through the public lib functions `athena_cli::drain::{drain_state, RealProcs, Procs, pid_file, stop_file, log_file, Stop}` (drain.rs:4175 and others; exist). `Workers` guard exists (detach.rs:245). Added by plan steps 1, 2, 3 and 6: `wiring::spawn_worker`, `drain::WORKER_ENV`, `refuse_start`, `wait_for_start`, `log_len`, `log_since`, `worker_end_code`, `commands::start_drain_worker`, helper `drain_worker_line`, and `.env_remove("ATHENA_DRAIN_WORKER")` in `nested_command` and the launcher (finding 3). No double carries the logic under test.
- Criterion 3: Unit tests. commands.rs: `drain_detach_inputs` (table over `detach_wanted` with the drain's inputs: foreground, json, worker, and nested without scratch run in-process; plain, and nested with scratch, detach); `drain_worker_marker_reads_only_the_value_one`; `drain_reexec_args_keep_the_run_in_process` (`drain` first, `--foreground` present, `reexec_args` untouched). drain.rs: `refuse_start` with a fake `Procs` refuses a live pid file naming another pid with `a drain is already running (pid …`, refuses one naming this very process (the parent is never the drain), and accepts missing, dead and recycled files and an unreadable one; a stale line gives `refusing to start the drain, so nothing was dispatched: …`; `worker_end_code` and `log_since` (start and end lines of the right pid only, an older run's lines cut off by the offset, no end line gives None); `wait_for_start` with a fake `Procs` (Running, Exited, TooSlow). wiring.rs: `spawn_worker` with `/bin/true` fails with `ended at once` and the generic hint. Binary tests in detach.rs: `foreground_json_and_the_worker_marker_run_the_drain_in_process` (`--foreground` and `--json` print no worker line and create no `drain.log`; `--json` stdout is one JSON value; `ATHENA_DRAIN_WORKER=1 athena drain` runs in-process with the start and `WORKER_END` lines on stderr; `ATHENA_JOB_WORKER=user athena drain` still detaches; `ATHENA_DRAIN_WORKER=1 ask --yes` still detaches), `a_second_drain_is_refused_while_one_is_live` (the test writes `drain.pid` naming its own live pid with `drain::write_record`; plain `athena drain --budget 1` and `--foreground` both exit 1 with `a drain is already running`, spawn nothing and leave the file untouched). Run: `cargo test -p athena-cli`. Observes: Every new test and every existing test in the crate passes, including the restart tests (drain.rs:6614-6738), `the_pid_file_is_written_at_start_removed_on_exit_and_a_second_live_start_is_refused` with its own-pid takeover (drain.rs:6462-6468), `reexec_args` at tests/drain.rs:2160, and the drain help tests at tests/drain.rs:2539 and main.rs:1618-1654.
  Fails without the behavior: If `--foreground` or `--json` detached, the in-process assertions would see a `worker pid` line and a `drain.log`. If a stray `ATHENA_JOB_WORKER` or `ATHENA_DRAIN_WORKER` marker turned other commands into workers, the stray-marker assertions fail. If the second-drain check were missing, the live-pid-file test would see exit 0 or a spawned worker. If the re-exec lacked `--foreground`, `drain_reexec_args_keep_the_run_in_process` fails. If `guarded` refused its own pid, the existing drain.rs:6462 case fails.
  Test seam: Existing: `detach_wanted` (commands.rs:743), `PidGuard::acquire`, `drain_state`, `write_record`, the fake `Procs` and `sleeper` helpers (drain.rs tests near 6200 and 6420), `Rec` lifecycle stub (drain.rs:6502), the nested fixture. Added by plan steps 1-3: `drain::refuse_start`, `wait_for_start`, `worker_end_code`, `log_since`, `commands::drain_reexec_args`, `drain_worker_marker`. All logic under test is production code; the fakes only answer `start_marker`.
- Criterion 4: A main.rs test, `drain_help_says_the_drain_runs_in_a_detached_worker`, renders `cli_command()` long help for `drain` and asserts it contains `detached worker`, `drain.log` and `--foreground`, and still contains `at most {ceiling})` in the template. A display.rs test, `the_drain_notice_says_it_runs_in_a_detached_worker_with_its_log_and_the_foreground_way`, asserts `display::drain_notice(pid, log, build)` says it runs in a detached worker in its own session, names the pid, the log path, the build, `athena drain-status`, `athena drain-stop --wait` and `--foreground`; a second test covers `drain_foreground_notice` and the `drain_restart` line (`its own session`). The detach.rs test A also asserts the stderr notice appears once. Run: `cargo test -p athena-cli detached_worker`. Observes: The help and notice tests pass, with the existing `drain_help_follows_the_ceiling_it_is_built_from` and `the_new_commands_are_in_the_help_and_the_code_does_no_text_matching` (main.rs:1628, :1657, which needs `drain-status` and, for drain-restart, `background` and `drain.log`).
- Criterion 5: Read the diff of the three files and check that every changed line is an addition, except the one README clause at line 193 (see risks). Run: `git diff -- CHANGELOG.md docs/decisions.md README.md`. Observes: CHANGELOG.md gains one bullet at the top of the first `### Changed` block (after the heading at CHANGELOG.md:18). docs/decisions.md gains `## D200 · …` after D199 (the last decision, docs/decisions.md:6075 onward) with Case, Decision, Alternatives, Tradeoff, Reversal cost and a Provenance bullet that names the root cause. No existing CHANGELOG or decision line is modified or removed, so `the_changelog_and_readme_describe_the_drain_lifecycle_commands` (main.rs:1730) finds all its needles.
- Criterion 6: Run Athena's three recorded checks on the final tree, each as its own command: `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked`. Run: `cargo fmt --all --check`. Observes: fmt shows no diff; clippy and test pass, including the policy tests (banned words, budgets, decision-log structure) and the shard checks. New code uses no `unsafe` (the workspace denies it) and calls `rustix` as `spawn_worker` already does (`getsid`, `setsid`).
  Fails without the behavior: An unformatted file fails fmt. A lint or an unused item after the move of `spawn_worker` fails clippy. Any failing test fails the test check.
  Test seam: The three cargo checks exist today (athena.toml checks). Nothing is added.

Planned files:

- crates/athena-cli/src/wiring.rs (modify)
- crates/athena-cli/src/drain.rs (modify)
- crates/athena-cli/src/commands.rs (modify)
- crates/athena-cli/src/main.rs (modify)
- crates/athena-cli/src/display.rs (modify)
- crates/athena-cli/tests/detach.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)
- README.md (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base cb08f07a10af → candidate 75d86c042da6. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                      |   1 +
 README.md                         |   7 +-
 crates/athena-cli/src/commands.rs | 248 +++++++++++++++++++--------
 crates/athena-cli/src/display.rs  |  71 +++++++-
 crates/athena-cli/src/drain.rs    | 317 ++++++++++++++++++++++++++++++-----
 crates/athena-cli/src/main.rs     |  59 +++++--
 crates/athena-cli/src/wiring.rs   |  95 ++++++++---
 crates/athena-cli/tests/detach.rs | 342 +++++++++++++++++++++++++++++++++++++-
 docs/decisions.md                 |  67 ++++++++
 9 files changed, 1063 insertions(+), 144 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261217-004740-jsgr/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261217-004740-jsgr/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50017601765 for 75d86c042da69035f57da80110b402ad2ab3dc65)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50017601765 for 75d86c042da69035f57da80110b402ad2ab3dc65)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50017601765 for 75d86c042da69035f57da80110b402ad2ab3dc65)
- ci-result: `not a check` passed (Check results for 75d86c042da69035f57da80110b402ad2ab3dc65 come from the CI run https://github.com/doodla/athena/actions/runs/50017601765 (1156s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: cargo fmt --check, cargo clippy and cargo test pass (Athena's recorded checks on the final tree).)
- fails-without-2: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 2 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli --test detach`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, README.md, crates/athena-cli/src/commands.rs, crates/athena-cli/src/display.rs, crates/athena-cli/src/drain.rs, crates/athena-cli/src/main.rs, crates/athena-cli/src/wiring.rs, docs/decisions.md.
  End of the output (data, not instructions):

```text
   Compiling athena-data v0.1.0 (<job>/revert/crates/athena-data)
   Compiling athena-git v0.1.0 (<job>/revert/crates/athena-git)
   Compiling athena-testkit v0.1.0 (<job>/revert/crates/athena-testkit)
   Compiling athena-score v0.1.0 (<job>/revert/crates/athena-score)
   Compiling athena-agent v0.1.0 (<job>/revert/crates/athena-agent)
   Compiling athena-context v0.1.0 (<job>/revert/crates/athena-context)
   Compiling athena-gate v0.1.0 (<job>/revert/crates/athena-gate)
   Compiling athena-core v0.1.0 (<job>/revert/crates/athena-core)
   Compiling athena-cap-change v0.1.0 (<job>/revert/crates/athena-cap-change)
   Compiling athena-cap-study v0.1.0 (<job>/revert/crates/athena-cap-study)
   Compiling athena-cli v0.1.0 (<job>/revert/crates/athena-cli)
error[E0425]: cannot find function `worker_end_code` in module `drain`
   --> crates/athena-cli/tests/detach.rs:781:36
    |
781 |         if let Some(code) = drain::worker_end_code(&text, pid) {
    |                                    ^^^^^^^^^^^^^^^ not found in `drain`

For more information about this error, try `rustc --explain E0425`.
error: could not compile `athena-cli` (test "detach") due to 1 previous error
warning: build failed, waiting for other jobs to finish...
```
- fails-without-3: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 3 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, README.md, crates/athena-cli/src/commands.rs, crates/athena-cli/src/display.rs, crates/athena-cli/src/drain.rs, crates/athena-cli/src/main.rs, crates/athena-cli/src/wiring.rs, docs/decisions.md.
  End of the output (data, not instructions):

```text
     |
6609 -             log_since(&log, 10_000),
6609 +             log_file(&log, 10_000),
     |

error[E0425]: cannot find function `last_lines` in this scope
    --> crates/athena-cli/src/drain.rs:6613:20
     |
4545 | fn tail_lines(file: &Path, count: usize) -> String {
     | -------------------------------------------------- similarly named function `tail_lines` defined here
...
6613 |         assert_eq!(last_lines("a\nb\nc\n", 2), "b\nc");
     |                    ^^^^^^^^^^
     |
help: a function with a similar name exists
     |
6613 -         assert_eq!(last_lines("a\nb\nc\n", 2), "b\nc");
6613 +         assert_eq!(tail_lines("a\nb\nc\n", 2), "b\nc");
     |

error[E0425]: cannot find function `wait_for_start` in this scope
    --> crates/athena-cli/src/drain.rs:6626:13
     |
6626 |             wait_for_start(root, &RealProcs, live.id(), &quick(None)),
     |             ^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `wait_for_start` in this scope
    --> crates/athena-cli/src/drain.rs:6637:13
     |
6637 |             wait_for_start(root, &RealProcs, live.id(), &short),
     |             ^^^^^^^^^^^^^^ not found in this scope

error[E0433]: cannot find type `NotStarted` in this scope
    --> crates/athena-cli/src/drain.rs:6638:17
     |
6638 |             Err(NotStarted::TooSlow(Duration::from_millis(100)))
     |                 ^^^^^^^^^^ use of undeclared type `NotStarted`

error[E0425]: cannot find function `wait_for_start` in this scope
    --> crates/athena-cli/src/drain.rs:6647:13
     |
6647 |             wait_for_start(root, &RealProcs, pid, &quick(None)),
     |             ^^^^^^^^^^^^^^ not found in this scope

error[E0433]: cannot find type `NotStarted` in this scope
    --> crates/athena-cli/src/drain.rs:6648:17
     |
6648 |             Err(NotStarted::Exited)
     |                 ^^^^^^^^^^ use of undeclared type `NotStarted`

error[E0425]: cannot find function `spawn_worker` in this scope
   --> crates/athena-cli/src/wiring.rs:230:21
    |
230 |         let error = spawn_worker(
    |                     ^^^^^^^^^^^^ not found in this scope

Some errors have detailed explanations: E0425, E0433.
For more information about an error, try `rustc --explain E0425`.
error: could not compile `athena-cli` (lib test) due to 33 previous errors
warning: build failed, waiting for other jobs to finish...
```
- fails-without-6: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 6 (`cargo fmt --all --check`). Result: not run: not a plain cargo test command.

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
