# Job 20261216-121044-dhdz: verify "Run jobs in a detached Athena-started worker, not the caller's process"

## Request (verbatim)

> Priority: normal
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
> Seen 7 time(s) in 6 jobs. The introspections that record it:
> Introspection 20261026-104733-r58t (job 20261026-100656-h9wq); prevention it proposed: Make `athena retry` and `athena run` start the job under an Athena-tracked, detached worker. The worker should survive the end of the calling command, record its state, and be resumable. The command should return at once with the job id and...
> Introspection 20261215-011111-n8cw (job 20261214-225903-mtq2); prevention it proposed: Give running drains and jobs a custody record. Mark the drain and its in-flight job in state as they run. On startup, or from a supervisor, detect a drain whose process is gone. Then mark the job interrupted, resume it from the last finishe...
> Introspection 20261215-071011-ysdb (job 20261108-164918-yakx); prevention it proposed: Run the drain under a supervisor that survives container restarts, so the process does not depend on a person to relaunch it. At start-up, the supervisor should find jobs left interrupted by a dead process and resume or retry them automatic...
> Introspection 20261215-234428-b7jc (job 20261215-194647-t3ht); prevention it proposed: Give the drain a tracked custody model. It would record the drain and its in-flight job and stage in the state directory with a heartbeat. A supervisor or the session start hook would check on start whether a drain was running and died. If ...
> Introspection 20261216-010055-st70 (job 20261216-001632-kp02); prevention it proposed: Give Athena a custody model for running work. Record the drain and each in-flight job with a heartbeat and a stage checkpoint, including the approved plan. On start, or from a scheduled supervisor outside the job process, detect a drain or ...
> Introspection 20261216-034255-9snq (job 20261216-010126-w2f3); prevention it proposed: Athena should run drain and retry as tracked, detached runs that report liveness. Athena should also provide its own keep-alive that holds the session active while any job runs and restarts itself at the 2-hour limit. After a container rest...
> Introspection 20261216-034321-yd4n (job 20261216-010126-w2f3); prevention it proposed: Add a custody model for running work. Record the drain and its in-flight job in durable state with the stage reached. Add a startup check that finds a drain or job that died mid-run. It should resume at the interrupted stage, keeping passed...
> 
> Acceptance:
> - The root cause is named in the change description and fixed where it originates, not at one instance
> - A test fails without the change and passes with it, for the cause and not only for one job
> - fmt, clippy and test pass
> 
> Files: crates/

## Reading (accepted by the user)

Root cause: every command that runs a job (`go`, `run`, `retry`, via `go_and_report` in crates/athena-cli/src/main.rs) runs it in the caller's own process. A caller with a time limit, or a reclaimed container, kills the job. Fix it there: by default the command re-launches itself as a detached session leader worker (new session, output to a log file), returns at once with the job id, pid and how to check status. The job record and the existing interrupted-job retry then resume it. A `--foreground` flag keeps the old behaviour.

Assumptions:
- Goal and audience: operators and agents who start Athena jobs from time-limited shells or reclaimable containers. They judge it by whether a started job survives its launcher. Evidence: the 7 introspections propose a tracked detached worker.
- Code survey: read crates/athena-cli/src/main.rs (`pre_run_notice`, `go_and_report`, `Command::Go`), crates/athena-cli/src/display.rs (`run_notice`), and crates/athena-cli/src/drain.rs (interrupted-job detection and retry, already present). Records validation is untouched, because no new record or data file is added under crates/. The worker log goes to the state directory, not to records. The property is measured directly: the worker's session id differs from the caller's, and the job completes after the launcher is killed.
- Existing code: the interrupted-job listing and drain retry in crates/athena-cli/src/drain.rs and crates/athena-core/src/steward.rs are reused unchanged for resuming a dead worker. This job adds no custody or heartbeat model. A drain supervisor is out of scope.
- No refusal rule is added. The change gives the caller what it lacked, a job that does not depend on it, and refuses no readings (expected 0% of newly refused readings).
- Detaching defaults on, because the notice that already tells callers to use `nohup` or `setsid` has not prevented the failure. Platform is Unix; the detach uses the standard library's `process::Command` with `pre_exec` and `setsid`, or the `libc` or `rustix` crate if it is already a dependency (buy-first). Prefer the crate already in Cargo.lock.
- Field meaning: no existing field is reused. The new `--foreground` flag and the worker-mode marker are new. No athena.toml or defaults.toml change is needed.
- Prior jobs: 20261026-100656-h9wq (superseded; its code-health work landed in retry 20261026-104801-0pwx), 20261214-225903-mtq2 (budget drain request) and 20261108-164918-yakx (landing rebuild staleness) are cited only as introspection sources. None has a recorded candidate, so no prior work is kept. Their deliverables (code_health.rs, status.rs, gh.rs, steward.rs, run.rs, store.rs, reading.rs, records.rs, Cargo.toml, drain.rs tests budgets.rs, admission.rs, land.rs, run/mod.rs, run/tests.rs, athena-git lib.rs) are dropped as out of scope. Their findings do not apply to this cause.

## Acceptance criteria

1. [content] The change description names the root cause: job runs execute inside the launching command's process, so the job's lifetime equals the caller's. The fix is in `go_and_report` in crates/athena-cli/src/main.rs, which `go`, `run` and `retry` all pass through (check with git diff). It is not special-cased per command or job.
2. [behavior] A new test in crates/athena-cli/tests/ runs the built binary on a proposed job. The command returns at once, prints the job id and a worker pid, and the worker is a different session from the caller. Run with `cargo test`. The test fails on the base commit, where the command runs the job in the foreground.
3. [behavior] A test kills the launching process after the command returns. The job still reaches a closing record, or `athena status` lists it as `running`. It is not left dispatched with no process. Run with `cargo test`.
4. [behavior] A test shows `--foreground` and the internal worker mode (marked by an environment variable or hidden flag, so the worker does not re-detach forever) still run the job in-process. It also shows that jobs not in the proposed state, and `--json` output, keep their existing outputs. Run with `cargo test`.
5. [content] `run_notice` in crates/athena-cli/src/display.rs is reworded so it no longer says the job runs in the foreground. It says the job runs in a detached worker, gives the log path and `athena status` / `athena retry` for follow-up, and its unit test is updated. Check with git diff.
6. [content] CHANGELOG.md has a new entry. docs/decisions.md gets a new appended decision with a Provenance bullet. No existing decision entry and nothing under records/ is edited.
7. [behavior] `cargo fmt --check`, `cargo clippy` and `cargo test` pass, as recorded on the final tree.

## Expected deliverables

- crates/athena-cli/src/main.rs (modify)
- crates/athena-cli/src/display.rs (modify)
- crates/athena-cli/tests/detach.rs (create)
- crates/athena-cli/src/commands.rs (modify)
- crates/athena-cli/Cargo.toml (modify)
- Cargo.lock (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)

## Out of scope

- A drain supervisor, heartbeats or a custody model for running work
- Changing how interrupted jobs are detected or retried in drain.rs
- Budget, admission or landing-rebuild changes from jobs 20261214-225903-mtq2 and 20261108-164918-yakx
- Code-health work from job 20261026-100656-h9wq (code_health.rs, status.rs, gh.rs and related files); it landed in retry 20261026-104801-0pwx and is not redone
- Changes to athena.toml, defaults.toml, workflows or records/

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criteria check that a job survives its launcher being killed, not that a flag exists.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: fmt, clippy and test criterion, plus new tests that fail without the change.
- buy-first: Adopt good, maintained tools and crates before building; build only for needs they don't meet, and record the call. Here: Reuse a crate already in Cargo.lock for setsid before writing unsafe code.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: Fix in the shared `go_and_report` path for all run commands.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 2)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: Read the diff. The detach site is `go_and_report` in main.rs and the helpers it calls in commands.rs; `Command::Go`, `show_proposal`, `prompt_loop` and the per-command handlers carry no detach logic of their own. The CHANGELOG entry and D197 state the root cause in one sentence: the job runs inside the launching command's process, so its lifetime equals the caller's. Also run `cargo test -p athena-cli --bin athena detach_wanted` (the policy as a table: foreground, json, in-worker, nested with and without a scratch directory), `cargo test -p athena-cli --bin athena worker_marker` (the `ATHENA_JOB_WORKER` parser) and `cargo test -p athena-cli --bin athena worker_binary` (the binary-path policy). Run: `git diff -- crates/athena-cli/src/main.rs crates/athena-cli/src/commands.rs CHANGELOG.md docs/decisions.md`. Observes: One detach site shared by go, ask --yes, retry --yes, approve-work --yes, accept-proposal --yes and the Enter prompt; the root cause named in the change description; the policy tables pass.
- Criterion 2: For each of `go <job>`, `ask <text> --yes`, `retry <failed job> --yes` and `approve-work <item> --yes` (fixtures copied from run_notice.rs `seeded` and `a_failed_job`), run the built binary under ATHENA_NESTED plus a tempdir ATHENA_SCRATCH_DIR and time it. Assert exit 0, stdout holds `worker pid <N>` and the job id, and stderr holds the detached notice once, with the same pid, the log path, `athena status`, `athena retry <job>` and `detached worker`, and without `in the foreground` or `nohup`. Then poll the log (120 s ceiling) for `athena worker: pid <P>, session <S>` and `athena worker: ended, exit code 0`. Assert P == N, S == P, and S != `rustix::process::getsid(None)` of the test process. Run: `cargo test -p athena-cli --test detach every_run_command_starts_a_detached_session_leader_worker_and_returns`. Observes: Each command returns at once with the job id and a worker pid; the worker is a session leader in a session other than the caller's; the job runs to its end in it.
  Fails without the behavior: On the base commit `go` runs the job in the foreground: it prints no `worker pid` line and creates no `workers/<job>.log`, so the first assertion fails. If `go_and_report` stopped re-launching, or only `go` and not `retry --yes` and `approve-work --yes` did, the table cases fail. If the worker skipped `setsid`, the parent's `getsid` wait would time out and the command would exit 1; if the parent did not wait, the session assertion S == P would race. If the worker were started from a deleted `current_exe` path the start would fail; every detach test starts through `/proc/self/exe`, so a broken exec through it fails all of them.
  Test seam: Production entry point: the built binary `athena <go|ask --yes|retry --yes|approve-work --yes>` (`env!("CARGO_BIN_EXE_athena")`), main() -> run() -> commands::* -> `go_and_report` (main.rs:966). Guards and preconditions: the job is Proposed with a capability reading; not --json, not worker mode, no --foreground; the kill switch is off and the job lock is free. Fixture: `Fixture::new()` from tests/common/mod.rs (exists) plus env ATHENA_NESTED=<job id> and ATHENA_SCRATCH_DIR=<tempdir>, which makes `wiring::open` (wiring.rs:180-200, exists) build `FakeAgentDriver::deterministic` over the scratch repo; the worker inherits the env and reuses the scratch repo (nested.rs:26-45, exists). Only the model is faked; the detach, the job run and the records are real. A `Workers` drop guard (added in step 8, finding 7) records every `worker pid` the test sees, and on drop kills each worker whose log has no end line with `rustix::process::kill_process_group(pid, SIGKILL)` and waits up to 5 s for the process to go; it is declared after the tempdirs so it drops first. `wait_for_worker_end` only reads the log.
- Criterion 3: (a) `a_job_survives_the_death_of_its_launcher`: start `sh -c '"$0" go "$1" > "$2" 2>&1; exec sleep 600' <athena> <job> <outfile>` as the launcher in its own process group (`CommandExt::process_group(0)`) with the nested and scratch env. Wait until the outfile holds `worker pid <N>` (the command has returned) and the log holds the `session` line. Assert the worker's process group differs from the launcher's. Kill the launcher's whole group with `rustix::process::kill_process_group(launcher pid, SIGKILL)` and reap it. Wait (120 s ceiling) for the log's end line; assert `scratch/repo/FAKE-CHANGE.md` exists, the scratch git log holds `Athena-Verified-Content` (as binary.rs:230-238 asserts), and `Records::load` over `Git::at(scratch/repo)` shows the job in a closed state (not Dispatched). (b) `a_worker_that_ends_before_dispatch_shows_as_ended_in_status` (finding 4): fixture `Fixture::with_config(&with_min_free_gb(&test_config(), 10))` with `ATHENA_FREE_BYTES=9000000000` (tests/common/mod.rs:73, :131; binary.rs:149-181 uses the same pair). Detached `go` returns 0; wait for `ended, exit code 1`; build an `Athena` over the scratch (`Git::at(scratch/repo)`, `StateDir::new(scratch/state)`, `FakeAgentDriver::deterministic()`, `wiring::capabilities()`, as wiring.rs:189-199 does) and assert `status()` lists the job as `proposed` (not `running`) with `worker` containing `exit code 1`, `low disk` and the log path, and `trace(job).worker` the same. (c) `status_shows_an_ended_worker_only_for_a_proposed_job_nothing_holds`: with `Fixture::athena` and an idle scenario, `ask` a proposed job, write a hand-made log (start line, `error: the paused line ...`, end line `exit code 1`) at `athena.state.worker_log(&job)`. Assert the note carries the error line, then that it is absent while `athena.state.try_lock_job` is held, absent after a new start line is appended, and absent for a closed job (from the `a_failed_job` pattern). The pure parser cases (no log, start last, end last, error-line choice, 160-character cut, 64 KiB tail) are unit tests in state.rs. Run: `cargo test -p athena-cli --test detach -- a_job_survives_the_death_of_its_launcher a_worker_that_ends_before_dispatch_shows_as_ended_in_status status_shows_an_ended_worker_only_for_a_proposed_job_nothing_holds`. Observes: After the launcher and its process group are killed, the worker finishes and the job reaches a closing record and a landing; it is not left dispatched with no process. A worker that ended before dispatching is reported by the status reader with its exit code and last error, and is not shown as running.
  Fails without the behavior: On the base commit the job runs inside the `athena` child of the launcher: the output file never holds `worker pid` and no worker log appears, so the first test fails at its first wait. A worker left in the launcher's session or group would die with the group kill, leaving the job dispatched with no `FAKE-CHANGE.md` and no end line. Without `worker_note`, `JobLine.worker` stays None and the second and third tests fail on the missing note, so a worker refused before dispatch would show as a bare `proposed`.
  Test seam: Same production entry and nested-scratch fixture as criterion 2 (exists). The launcher is a real `sh` process started by the test, and the kill is a real SIGKILL to its group; nothing stands in for Athena's logic. For (b) the worker is the real binary run in the scratch fixture; the reader under test is the production `Athena::status`/`trace` over the scratch repo and state, built with the production wiring pieces, and the refusal comes from the real disk gate (run/mod.rs:1120). For (c) the log is written by hand because the log file is the interface between the worker and the reader; the reader is production code. The `Workers` drop guard of criterion 2 also kills the launcher group and any worker still running. Resuming a worker that is itself killed after dispatch is the existing interrupted-job path (status.rs:1112-1117, steward `interrupted_work`, covered by tests/drain.rs `a_dispatched_job_whose_lock_a_live_process_holds_is_not_listed_or_retried` and tests/retry.rs) and is not retested. `worker_note`, `JobLine.worker` and `JobTrace.worker` are added by steps 3 and 4; the test file by step 8.
- Criterion 4: Tests in detach.rs, nested and scratch fixture: (a) `foreground_runs_the_job_in_this_process`: `go <job> --foreground` has `FAKE-CHANGE.md` when the command returns, `<state>/workers` does not exist, stderr has the foreground notice. (b)(c) `worker_mode_runs_in_process_and_keeps_the_accepted_by`: `ATHENA_JOB_WORKER=user athena go <job>` run directly runs in-process, prints the finished text, no `worker pid` line, and no new worker log; with `ATHENA_JOB_WORKER=flag` the job record's `accepted_by`, read from the committed scratch records (`Records::load` on `Git::at(scratch/repo)`, as main.rs:951-955 does), is the flag kind; the detached case from `ask --yes` also records the flag kind. (d)(e) `json_closed_and_unknown_jobs_keep_their_outputs`: `go <job> --json` prints one JSON value with `job` and `state` and no `worker pid`, stderr holds the foreground notice; `go <closed job>` and `go <unknown id>` give the same errors as before (`already closed`, run/mod.rs:528) and no worker log. (f) `nested_without_a_scratch_directory_stays_in_process`: `ask <text> --yes` with ATHENA_NESTED and no ATHENA_SCRATCH_DIR exits 0 with the run finished in the foreground. (g) `the_kill_switch_refuses_before_a_worker_starts`: with `scratch/state/STOP` created (procs.rs:17, :369), `go <job>` exits 1 with `the kill switch is on` and no worker log. (h) `the_worker_marker_is_ignored_outside_go` (finding 5): `ATHENA_JOB_WORKER=user athena ask <text> --yes` still detaches (prints `worker pid`, and its worker's log starts with the session line). Also run `cargo test -p athena-cli --test run_notice` (six tests with `--foreground`: foreground notice once and before the run; `--json` stdout stays one value; no notice for an unknown or closed job) and `cargo test -p athena-cli --test binary` (nested go calls pass `--foreground`). Run: `cargo test -p athena-cli --test detach`. Observes: `--foreground` and worker mode run the job in-process; `--json`, unknown and closed jobs and nested-without-scratch keep their existing outputs; the worker keeps the original AcceptedBy and does not re-detach; the marker has no effect outside `go`; a kill-switch refusal still shows at once.
  Fails without the behavior: Without the `--foreground` flag clap refuses it and (a) fails. Without the worker-marker check the worker would detach again, and a second pid or log line would appear in (b) and (c). Without the Proposed-state, `--json`, kill-switch and nested-no-scratch conditions, the closed-job, `--json`, kill-switch and nested cases would detach and change their outputs. Without the carried accepted-by, (c) records `user` instead of `flag`. Without the `Go`-only gate on worker mode, (h) would not detach and would print no `worker pid` line.
  Test seam: Same binary entry and nested scratch fixture as criterion 2 (exists). `ATHENA_JOB_WORKER` is the production marker the parent sets; the test sets it by hand, which is the interface the worker takes. The accepted-by assertion reads the scratch repo's committed records. The kill switch is the plain `STOP` file under the scratch state directory, which `Registry::stopped` reads (lib.rs:301-306). The `Workers` guard of criterion 2 covers each test that starts a worker. No double replaces the logic under test.
- Criterion 5: Read the diff: `run_notice(job, worker_pid, log, wall_time)` now says the job runs in a detached worker with its own session that outlives the command, gives the estimate, the pid, `kill -0 <pid>`, the log path, `athena status` (`running`, or `interrupted` if the worker died, or `proposed` with `worker ended` if it was refused before it started) and `athena retry <job>`. A new `foreground_notice(job, pid, wall_time)` keeps the old first three lines and replaces the `nohup` line with a pointer to run without `--foreground` or `--json`. Run the unit tests `cargo test -p athena-cli --lib the_run_notice` and `cargo test -p athena-cli --lib the_foreground_notice`; the updated `the_run_notice_says_what_runs_for_how_long_and_how_to_check` (display.rs:2088) requires `detached worker`, the log path, `athena status` and `athena retry <job>` and the absence of `in the foreground` and `nohup`; on the base commit `run_notice` says `runs the whole job ... here, in this process, in the foreground` and advises `nohup`, so that test fails there. Run: `git diff -- crates/athena-cli/src/display.rs`. Observes: The reworded notice names the detached worker, the log path, `athena status` and `athena retry`, and no longer says foreground; the status line and trace show the worker note when present.
- Criterion 6: Read the diff: CHANGELOG.md has a new item under [Unreleased] / Changed naming the root cause, the fix site, the reversal of the earlier `no detach by default`, the 0% newly refused share, the limits (`--json` and nested-without-scratch stay foreground; a container reclaim still ends the worker and `athena retry` or the drain resumes it; a worker killed before dispatch leaves a plain `proposed` job; Unix only; no supervisor; rustix declared in the crate manifest) and the tests. docs/decisions.md gains `## D197 · ...` after D196 with Case, Decision, Alternatives, Tradeoff, Reversal cost and Provenance bullets and no `Amends`, `Supersedes` or `Superseded by` phrase. `git status` shows no path under records/ and the diff shows no changed line in any earlier decision. Also run `cargo test -p xtask` (the decision-link and policy checks, and the shard timings). Run: `git diff -- CHANGELOG.md docs/decisions.md`. Observes: A new changelog entry and one appended decision with a Provenance bullet; no existing decision text and nothing under records/ changes.
- Criterion 7: On the final tree run three commands in turn and read each exit code: `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, and `cargo test --locked` (this demonstration's command). All three must exit 0. Run: `cargo test --locked`. Observes: fmt, clippy and the whole workspace test suite pass, including the new detach tests, the new state.rs unit tests, the updated notice and binary tests, and the xtask shard and policy tests.
  Fails without the behavior: If Cargo.lock lacks `rustix` in the athena-cli entry, `--locked` fails the build. If xtask/shard-timings.txt lacks the `athena-cli --test detach` line, `checked_in_timings_cover_every_workspace_test_unit` fails. If run_notice.rs or binary.rs keep calling the nested `go` without `--foreground`, their assertions fail. If a `JobLine` or `JobTrace` literal in display.rs lacks the new field, the build fails. A clippy lint in the new code fails the clippy command.
  Test seam: Production entry point: Cargo's own `fmt`, `clippy` and `test` over the workspace, with the Athena checks' flags (`--locked`, `-D warnings`). Preconditions: Cargo.lock carries the athena-cli dependency on rustix after step 2, and xtask/shard-timings.txt has the new target (step 10). Fixture: none beyond the suites' own (each test builds its own temp repository and the nested fake driver); nothing is doubled for this criterion. The seam exists today; the new test target is added by step 8.

Planned files:

- crates/athena-cli/src/main.rs (modify)
- crates/athena-cli/src/commands.rs (modify)
- crates/athena-cli/src/display.rs (modify)
- crates/athena-cli/tests/detach.rs (create)
- crates/athena-core/src/state.rs (modify)
- crates/athena-core/src/status.rs (modify)
- crates/athena-cli/tests/run_notice.rs (modify)
- crates/athena-cli/tests/binary.rs (modify)
- crates/athena-cli/Cargo.toml (modify)
- Cargo.lock (modify)
- xtask/shard-timings.txt (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base a0774d693f0d → candidate c08a3d9293cb. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                          |   1 +
 Cargo.lock                            |   1 +
 crates/athena-cli/Cargo.toml          |   1 +
 crates/athena-cli/src/commands.rs     | 239 +++++++++++
 crates/athena-cli/src/display.rs      |  86 +++-
 crates/athena-cli/src/main.rs         | 127 +++++-
 crates/athena-cli/tests/binary.rs     |   7 +-
 crates/athena-cli/tests/detach.rs     | 740 ++++++++++++++++++++++++++++++++++
 crates/athena-cli/tests/run_notice.rs |   8 +-
 crates/athena-core/src/state.rs       | 163 +++++++-
 crates/athena-core/src/status.rs      |  26 +-
 docs/decisions.md                     |  61 +++
 xtask/shard-timings.txt               |   1 +
 13 files changed, 1427 insertions(+), 34 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261216-121044-dhdz/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261216-121044-dhdz/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49887736418 for c08a3d9293cb101ada98434219767262ff655cfe)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49887736418 for c08a3d9293cb101ada98434219767262ff655cfe)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49887736418 for c08a3d9293cb101ada98434219767262ff655cfe)
- ci-result: `not a check` passed (Check results for c08a3d9293cb101ada98434219767262ff655cfe come from the CI run https://github.com/doodla/athena/actions/runs/49887736418 (1159s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: `cargo fmt --check`, `cargo clippy` and `cargo test` pass, as recorded on the final tree.)
- fails-without-2: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 2 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli --test detach every_run_command_starts_a_detached_session_leader_worker_and_returns`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/commands.rs, crates/athena-cli/src/display.rs, crates/athena-cli/src/main.rs, crates/athena-core/src/state.rs, crates/athena-core/src/status.rs, docs/decisions.md, xtask/shard-timings.txt.
  End of the output (data, not instructions):

```text
   |
12 | use athena_core::state::{StateDir, WORKER_END, WORKER_START};
   |                                    ^^^^^^^^^^  ^^^^^^^^^^^^ no `WORKER_START` in `state`
   |                                    |
   |                                    no `WORKER_END` in `state`

error[E0599]: no method named `worker_log` found for struct `StateDir` in the current scope
   --> crates/athena-cli/tests/detach.rs:141:42
    |
141 |     StateDir::new(scratch.join("state")).worker_log(&JobId::parse(job).unwrap())
    |                                          ^^^^^^^^^^ method not found in `StateDir`

error[E0609]: no field `worker` on type `&athena_core::status::JobLine`
   --> crates/athena-cli/tests/detach.rs:505:21
    |
505 |     let note = line.worker.clone().expect("a worker note");
    |                     ^^^^^^ unknown field
    |
    = note: available fields are: `id`, `state`, `title`, `class`, `cost_usd` ... and 6 others

error[E0609]: no field `worker` on type `JobTrace`
   --> crates/athena-cli/tests/detach.rs:515:22
    |
515 |     assert_eq!(trace.worker.as_deref(), Some(note.as_str()));
    |                      ^^^^^^ unknown field
    |
    = note: available fields are: `id`, `state`, `request`, `readings`, `corrections` ... and 16 others

error[E0599]: no method named `worker_log` found for struct `StateDir` in the current scope
   --> crates/athena-cli/tests/detach.rs:526:28
    |
526 |     let log = athena.state.worker_log(&job);
    |                            ^^^^^^^^^^ method not found in `StateDir`

error[E0609]: no field `worker` on type `athena_core::status::JobLine`
   --> crates/athena-cli/tests/detach.rs:540:29
    |
540 |             .and_then(|l| l.worker)
    |                             ^^^^^^ unknown field
    |
    = note: available fields are: `id`, `state`, `title`, `class`, `cost_usd` ... and 6 others

error[E0599]: no method named `worker_log` found for struct `StateDir` in the current scope
   --> crates/athena-cli/tests/detach.rs:566:28
    |
566 |     let log = athena.state.worker_log(&failed);
    |                            ^^^^^^^^^^ method not found in `StateDir`

error[E0609]: no field `worker` on type `&athena_core::status::JobLine`
   --> crates/athena-cli/tests/detach.rs:576:21
    |
576 |     assert_eq!(line.worker, None);
    |                     ^^^^^^ unknown field
    |
    = note: available fields are: `id`, `state`, `title`, `class`, `cost_usd` ... and 6 others

Some errors have detailed explanations: E0432, E0599, E0609.
For more information about an error, try `rustc --explain E0432`.
error: could not compile `athena-cli` (test "detach") due to 8 previous errors
warning: build failed, waiting for other jobs to finish...
```
- fails-without-3: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 3 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli --test detach -- a_job_survives_the_death_of_its_launcher a_worker_that_ends_before_dispatch_shows_as_ended_in_status status_shows_an_ended_worker_only_for_a_proposed_job_nothing_holds`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/commands.rs, crates/athena-cli/src/display.rs, crates/athena-cli/src/main.rs, crates/athena-core/src/state.rs, crates/athena-core/src/status.rs, docs/decisions.md, xtask/shard-timings.txt.
  End of the output (data, not instructions):

```text
  --> crates/athena-cli/tests/detach.rs:12:36
   |
12 | use athena_core::state::{StateDir, WORKER_END, WORKER_START};
   |                                    ^^^^^^^^^^  ^^^^^^^^^^^^ no `WORKER_START` in `state`
   |                                    |
   |                                    no `WORKER_END` in `state`

error[E0599]: no method named `worker_log` found for struct `StateDir` in the current scope
   --> crates/athena-cli/tests/detach.rs:141:42
    |
141 |     StateDir::new(scratch.join("state")).worker_log(&JobId::parse(job).unwrap())
    |                                          ^^^^^^^^^^ method not found in `StateDir`

error[E0609]: no field `worker` on type `&athena_core::status::JobLine`
   --> crates/athena-cli/tests/detach.rs:505:21
    |
505 |     let note = line.worker.clone().expect("a worker note");
    |                     ^^^^^^ unknown field
    |
    = note: available fields are: `id`, `state`, `title`, `class`, `cost_usd` ... and 6 others

error[E0609]: no field `worker` on type `JobTrace`
   --> crates/athena-cli/tests/detach.rs:515:22
    |
515 |     assert_eq!(trace.worker.as_deref(), Some(note.as_str()));
    |                      ^^^^^^ unknown field
    |
    = note: available fields are: `id`, `state`, `request`, `readings`, `corrections` ... and 16 others

error[E0599]: no method named `worker_log` found for struct `StateDir` in the current scope
   --> crates/athena-cli/tests/detach.rs:526:28
    |
526 |     let log = athena.state.worker_log(&job);
    |                            ^^^^^^^^^^ method not found in `StateDir`

error[E0609]: no field `worker` on type `athena_core::status::JobLine`
   --> crates/athena-cli/tests/detach.rs:540:29
    |
540 |             .and_then(|l| l.worker)
    |                             ^^^^^^ unknown field
    |
    = note: available fields are: `id`, `state`, `title`, `class`, `cost_usd` ... and 6 others

error[E0599]: no method named `worker_log` found for struct `StateDir` in the current scope
   --> crates/athena-cli/tests/detach.rs:566:28
    |
566 |     let log = athena.state.worker_log(&failed);
    |                            ^^^^^^^^^^ method not found in `StateDir`

error[E0609]: no field `worker` on type `&athena_core::status::JobLine`
   --> crates/athena-cli/tests/detach.rs:576:21
    |
576 |     assert_eq!(line.worker, None);
    |                     ^^^^^^ unknown field
    |
    = note: available fields are: `id`, `state`, `title`, `class`, `cost_usd` ... and 6 others

Some errors have detailed explanations: E0432, E0599, E0609.
For more information about an error, try `rustc --explain E0432`.
error: could not compile `athena-cli` (test "detach") due to 8 previous errors
```
- fails-without-4: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 4 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli --test detach`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/commands.rs, crates/athena-cli/src/display.rs, crates/athena-cli/src/main.rs, crates/athena-core/src/state.rs, crates/athena-core/src/status.rs, docs/decisions.md, xtask/shard-timings.txt.
  End of the output (data, not instructions):

```text
  --> crates/athena-cli/tests/detach.rs:12:36
   |
12 | use athena_core::state::{StateDir, WORKER_END, WORKER_START};
   |                                    ^^^^^^^^^^  ^^^^^^^^^^^^ no `WORKER_START` in `state`
   |                                    |
   |                                    no `WORKER_END` in `state`

error[E0599]: no method named `worker_log` found for struct `StateDir` in the current scope
   --> crates/athena-cli/tests/detach.rs:141:42
    |
141 |     StateDir::new(scratch.join("state")).worker_log(&JobId::parse(job).unwrap())
    |                                          ^^^^^^^^^^ method not found in `StateDir`

error[E0609]: no field `worker` on type `&athena_core::status::JobLine`
   --> crates/athena-cli/tests/detach.rs:505:21
    |
505 |     let note = line.worker.clone().expect("a worker note");
    |                     ^^^^^^ unknown field
    |
    = note: available fields are: `id`, `state`, `title`, `class`, `cost_usd` ... and 6 others

error[E0609]: no field `worker` on type `JobTrace`
   --> crates/athena-cli/tests/detach.rs:515:22
    |
515 |     assert_eq!(trace.worker.as_deref(), Some(note.as_str()));
    |                      ^^^^^^ unknown field
    |
    = note: available fields are: `id`, `state`, `request`, `readings`, `corrections` ... and 16 others

error[E0599]: no method named `worker_log` found for struct `StateDir` in the current scope
   --> crates/athena-cli/tests/detach.rs:526:28
    |
526 |     let log = athena.state.worker_log(&job);
    |                            ^^^^^^^^^^ method not found in `StateDir`

error[E0609]: no field `worker` on type `athena_core::status::JobLine`
   --> crates/athena-cli/tests/detach.rs:540:29
    |
540 |             .and_then(|l| l.worker)
    |                             ^^^^^^ unknown field
    |
    = note: available fields are: `id`, `state`, `title`, `class`, `cost_usd` ... and 6 others

error[E0599]: no method named `worker_log` found for struct `StateDir` in the current scope
   --> crates/athena-cli/tests/detach.rs:566:28
    |
566 |     let log = athena.state.worker_log(&failed);
    |                            ^^^^^^^^^^ method not found in `StateDir`

error[E0609]: no field `worker` on type `&athena_core::status::JobLine`
   --> crates/athena-cli/tests/detach.rs:576:21
    |
576 |     assert_eq!(line.worker, None);
    |                     ^^^^^^ unknown field
    |
    = note: available fields are: `id`, `state`, `title`, `class`, `cost_usd` ... and 6 others

Some errors have detailed explanations: E0432, E0599, E0609.
For more information about an error, try `rustc --explain E0432`.
error: could not compile `athena-cli` (test "detach") due to 8 previous errors
```
- fails-without-7: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 7 (`cargo test --locked`). Result: not run: only the first few distinct commands are run.

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
