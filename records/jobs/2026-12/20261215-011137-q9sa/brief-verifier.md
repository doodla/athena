# Job 20261215-011137-q9sa: verify "Run accepted jobs under a detached, tracked worker that survives callers"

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
> Seen 2 time(s) in 2 jobs. The introspections that record it:
> Introspection 20261026-104733-r58t (job 20261026-100656-h9wq); prevention it proposed: Make `athena retry` and `athena run` start the job under an Athena-tracked, detached worker. The worker should survive the end of the calling command, record its state, and be resumable. The command should return at once with the job id and...
> Introspection 20261215-011111-n8cw (job 20261214-225903-mtq2); prevention it proposed: Give running drains and jobs a custody record. Mark the drain and its in-flight job in state as they run. On startup, or from a supervisor, detect a drain whose process is gone. Then mark the job interrupted, resume it from the last finishe...
> 
> Acceptance:
> - The root cause is named in the change description and fixed where it originates, not at one instance
> - A test fails without the change and passes with it, for the cause and not only for one job
> - fmt, clippy and test pass
> 
> Files: crates/

## Reading (accepted by the user)

Root cause: `athena ask --yes`, `athena retry --yes` and `athena go` run a long job inside the calling process (`go_and_report` in crates/athena-cli/src/main.rs), so a command time limit or a reclaimed container kills it with no custody. Fix it at that entry point: these commands start the job through the existing `wiring::spawn_detached` as a worker registered in the process registry, and return at once with the job id and log path. The drain's existing interrupted-job pickup then resumes it if the worker dies. Prior jobs 20261026-100656-h9wq and 20261214-225903-mtq2 are addressed in the assumptions.

Assumptions:
- Goal and audience: the operator, or an agent, who starts a job with `athena ask --yes` or `athena retry --yes` from a time-limited command or a reclaimable container, and the verifier who runs the tests. They want the job to survive the caller and, if its worker dies, to be resumed.
- Root cause: the job runs inside the launching process, so it lives only as long as that process. Athena starts no supervised worker of its own. Both introspections (20261026-104733-r58t, 20261215-011111-n8cw) ask for a detached, tracked worker with resume. The interrupted-job pickup already exists in drain.rs (steward::interrupted_work), so the missing piece is the start path.
- Code survey: I read crates/athena-cli/src/main.rs (`show_proposal` and `go_and_report` run the job in-process; `run` dispatches Command::Retry to commands::retry), crates/athena-cli/src/commands.rs (`retry`, `ask`), crates/athena-cli/src/wiring.rs (`spawn_detached` starts a detached process group; `installed_binary`), and crates/athena-cli/src/drain.rs (Lifecycle::spawn reuses spawn_detached; the module doc says interrupted jobs are retried and the in-flight table is only noted). The drain runs a worker through `Steps::run` and `registry().reap()`. I did not find a records change: no new record or data file is added, so check_record_file and AnyRecord are not touched. The property is measured directly: after the command returns, a process separate from the caller is running the job and the registry holds it.
- Existing code: the change reuses crates/athena-cli/src/wiring.rs `spawn_detached` and `installed_binary`, crates/athena-core/src/steward.rs `interrupted_work`, and the process registry via `state.registry()`. It adds no second supervisor.
- Design choice: a detached start becomes the default for `--yes` runs, with a `--wait` flag keeping the old in-process behavior for tests and attended use. The default JSON output gains `worker_pid` and `log`.
- Prior job 20261026-100656-h9wq (an abandoned retry of the code-health check; its retry 20261026-104801-0pwx landed a3728b4): it has no candidate and its only finding was Superseded. Its deliverables (code_health.rs, status.rs, gh.rs, steward.rs, records.rs, Cargo.lock and the rest) are dropped. None is carried into this change.
- Prior job 20261214-225903-mtq2 (budget drain change to drain.rs, admission.rs, tests/budgets.rs): it was dispatched, has no candidate and has no findings. Its work is unrelated to custody and is dropped. This change touches drain.rs only to add a test and doc lines.
- No config or workflow change is needed: athena.toml, defaults.toml and .github/workflows are not touched. No prompt files change, because the reader prompt has no token headroom.
- This adds no refusal rule, so no refused-share figure applies. It refuses nothing that was accepted before.

## Acceptance criteria

1. [content] The change description names the root cause: jobs started by `athena ask --yes` and `athena retry --yes` run in the launching process, with no supervised worker. The fix is in the shared start path `show_proposal` and `go_and_report` in crates/athena-cli/src/main.rs, which now starts a worker through `wiring::spawn_detached`. `git diff` shows that path changed, not one command only.
2. [content] `ask --yes`, `retry --yes` and `go` share one start function in crates/athena-cli/src, so the whole class is covered. `git diff` shows no copy of the spawn code in individual commands.
3. [behavior] A new test in crates/athena-cli/tests (for example detached_worker.rs) runs the real binary through `retry --yes` with the fake agent driver. The command returns at once with the job id and a live worker pid that is not the caller's pid and is in a different process group. The test then waits until the job closes. It fails on the old code, where the job ran in the caller. Run `cargo test -p athena-cli --test detached_worker`.
4. [behavior] A test kills the worker mid-run. It then checks that `steward::interrupted_work` lists the job and that a drain pass resumes it from the kept candidate with no one running `athena retry`. It fails without the change, because the old in-process run left no worker record to find. Run `cargo test -p athena-cli` and `cargo test -p athena-core`.
5. [behavior] A test for the cause: ending the caller process (SIGKILL to the caller's group) does not stop the detached job. Run `cargo test -p athena-cli --test detached_worker`.
6. [behavior] `--wait` keeps the old attended in-process behavior, and the existing tests in crates/athena-cli/tests/retry.rs and drain.rs still pass. Run `cargo test`.
7. [content] The module docs in crates/athena-cli/src/drain.rs, a new appended entry in docs/decisions.md with a Provenance bullet, and CHANGELOG.md record the new start behavior. No existing decisions entry is edited.
8. [behavior] `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass. Each is run as its own command, or is a recorded Athena check on the final tree.

## Expected deliverables

- crates/athena-cli/src/main.rs (modify)
- crates/athena-cli/src/commands.rs (modify)
- crates/athena-cli/src/wiring.rs (modify)
- crates/athena-cli/tests/detached_worker.rs (create)
- crates/athena-cli/src/drain.rs (modify)
- crates/athena-cli/tests/retry.rs (modify)
- crates/athena-core/src/steward.rs (modify)
- crates/athena-cli/src/display.rs (modify)
- docs/decisions.md (modify)
- CHANGELOG.md (modify)

## Out of scope

- Everything in the abandoned 20261026-100656-h9wq scope: code_health.rs, status.rs, gh.rs, records.rs, Cargo.lock changes, and the design-review role.
- Everything in 20261214-225903-mtq2: the budget drain behavior, admission.rs and tests/budgets.rs.
- A refusal rule or any new gate on readings.
- Supervising the drain process itself across container reclaim. The existing drain-restart and the interrupted-job pickup stay as they are.
- Editing existing docs/decisions.md entries, anything under records/, athena.toml, defaults.toml, workflows and prompt files.

## User defaults that apply

- rust: All code is Rust. Non-Rust files appear only where a platform requires them, and each is listed with its reason. Here: All changes and tests are Rust.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: New tests cover the detach, the survival of the caller and the resume path.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The fix is in the shared start path, not in one command or one job.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: Criteria run the real binary and check that a separate worker survives and is resumed.
- buy-first: Adopt good, maintained tools and crates before building; build only for needs they don't meet, and record the call. Here: It reuses the existing spawn_detached, registry and interrupted_work instead of adding a supervisor.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 3)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: Read the diff. `go_and_report` and `show_proposal` in main.rs take the start mode and call `wiring::start_worker`. The new D194 entry and the CHANGELOG line name the root cause (the job ran in the launching process with no supervised, registered worker) and the detached tracked worker that fixes it. D194 also names the `dispatched ` line match and its pin test, the hold behavior, and the pid-reuse tradeoff. Run: `git diff -- crates/athena-cli/src/main.rs crates/athena-cli/src/wiring.rs docs/decisions.md CHANGELOG.md`. Observes: The shared start path changed, not one command. The decisions entry and the changelog name the cause and the fix.
- Criterion 2: The test lists crates/athena-cli/src and asserts that the files containing `spawn_detached(` are exactly wiring.rs and drain.rs, and that commands.rs and main.rs contain neither `spawn_detached` nor `Command::new(`. `git diff -- crates/athena-cli/src/commands.rs crates/athena-cli/src/main.rs` shows `ask`, `retry`, `go`, AcceptProposal and ApproveWork only passing `wait` to one function. The behavior tests for criteria 3 and 5 (retry, ask) and the `go` detach in the criterion 4 setup run through the same function. Run: `cargo test -p athena-cli --test detached_worker only_the_shared_start_path_spawns_a_worker`. Observes: One spawn site (`wiring::start_worker`) serves ask, retry, accept-proposal, approve-work and go; no individual command copies it.
  Fails without the behavior: A copy of the spawn code in commands.rs or main.rs makes the file list differ, so the test fails. On the old tree the test also fails because wiring.rs has no `start_worker`.
  Test seam: Reads the source files of crates/athena-cli/src with `std::fs`: no process and no double. The test file is created in plan step 11 and the function it pins is added in step 3.
- Criterion 3: Test `retry_yes_returns_at_once_with_a_live_worker_in_another_process_group`. Setup: `Fixture::new()`, the nested env (ATHENA_NESTED, ATHENA_SCRATCH_DIR) and hold dir H1. `ask` creates job A. `go A` (detached) is held at `<H1>/at-verifier`. The test kills the worker group with `sh -c 'kill -KILL -- -PGID'`, so A is interrupted with a kept candidate (helper `interrupted_in_scratch`). Then, with a fresh hold dir H2, it runs the real binary `retry A --yes --json` spawned with `.process_group(0)` and waits for the command to exit (30 s cap, fails, never hangs). Assertions: the command exits 0 while `<H2>/release` does not exist, `<H2>/at-verifier` appears within 30 s, and the new job B is not Closed in `Records::load(Git::at(scratch/repo))`. The JSON has `job`, `state:"started"`, `worker_pid`, `log` and `confirmed:true`. `worker_pid` is not the caller's pid, and `/proc/<worker_pid>/stat` has pgrp (field 5) equal to worker_pid, different from the caller's group id and the test's group, with a state field that is not `Z`. The log file exists and holds `worker     started job`. Only then does the test create `<H2>/release` and poll (60 s cap) until B is Closed(Landed). A second test in the same file, `the_worker_view_signals_once_after_dispatch_and_not_on_a_refusal`, runs the real `Athena::go_with_stages` in process with `wiring::StartedView` and counts emissions: one, after the `dispatched ` line, for a Proposed job; none when the kill switch is on; one on `enter(Landing)` for a Blocked job. Run: `cargo test -p athena-cli --test detached_worker retry_yes_returns_at_once_with_a_live_worker_in_another_process_group`. Observes: The command returns at once with a job id, a live worker pid in another process group, and the log path, while the held job is still open. After release the job closes landed. The signal fires only after dispatch.
  Fails without the behavior: On the old tree the setup step fails first: `go A` runs in the caller and has no `HeldDriver` hold, so it lands A and returns, and `<H1>/at-verifier` never appears, so the setup wait times out. If only the hold existed and `retry` still ran in the caller, the main step would fail: the command would not exit while `<H2>/release` is absent, and the JSON would have no `worker_pid`.
  Test seam: Production entry point: the real binary's `retry` -> `commands::retry` -> `show_proposal` -> `go_and_report(Start::Detach)` -> `wiring::start_worker` -> `spawn_detached`, and in the worker `go --worker flag` -> `WorkerGuard::register` -> `Athena::go_with_stages` with `StartedView`. Guards: job Proposed with a capability reading; nested marker plus ATHENA_SCRATCH_DIR (else it stays in-process); preflight (not stopped, not running, lock free). Fixtures: `Fixture` and `test_config` (tests/common/mod.rs, exist) and the nested env as binary.rs:200-209 (exists). The hold is `ATHENA_FAKE_HOLD_DIR`, read by `HeldDriver` in `wiring::open`'s nested branch (plan step 3 adds it, with unit tests). `StartedView` and `WorkerGuard` are added in step 3. The helpers `interrupted_in_scratch`, `pgrp_of` and `wait_closed` are added in step 10.
- Criterion 4: Real binary: `ask` then `go A` detached (assert `worker_pid` in its JSON), hold H1, SIGKILL the worker group. In-process `Athena` over scratch/repo and scratch/state (struct literal as tests/common/mod.rs:179-199, `StateDir::new(scratch/state).with_free_space(plenty_of_space)`, `FakeAgentDriver::deterministic()`, no hold). Call `registry().reap()`. Assert `athena.running(A)` is false, `steward::interrupted_work(&records, &|j| athena.running(j))` lists A, and `state.read_resume(A)` holds the candidate. Run `drain::drain(&RealSteps{athena, ui:&Quiet, page:&StubPage, lander:&RecordingLander}, limits(100.0), &Quiet)`. Assert one drain job with outcome `passed` whose request is `try again on A`, that A is not listed again, and that the new job's recorded invocations include no Producer and no Planner role. `cargo test -p athena-agent` runs the zombie-aware liveness unit tests and `cargo test -p athena-core` the existing resume test (run/tests.rs:8318), each as its own command. Run: `cargo test -p athena-cli --test detached_worker a_killed_worker_leaves_an_interrupted_job_that_a_drain_pass_resumes_from_the_kept_candidate`. Observes: The killed worker's job is listed as interrupted and the drain resumes it from the kept candidate with no planner or producer run and no one running `athena retry`.
  Fails without the behavior: Without the change there is no detached worker to kill: `go A` runs in the test's own child and lands, so the 'command returned and `<H1>/at-verifier` exists' step times out. Without the zombie-aware liveness, the stale entry of a killed, unreaped worker survives `reap()` where PID 1 does not reap, and `interrupted_work` does not list A.
  Test seam: Production entry points: `steward::interrupted_work` (exists, steward.rs:474) and `drain::drain` with `RealSteps` (exists; used by tests/drain.rs:6327-6336 and :6396). Fixtures: `StubPage` and `RecordingLander` copied from tests/drain.rs:2594-2618 into the new file (small stubs, no logic under test). The worker is the real binary under the nested marker with the `HeldDriver` hold (step 3). The in-process Athena is built over the worker's scratch dirs by a helper (step 10). Liveness comes from the zombie-aware procs.rs (step 2).
- Criterion 5: Test `ending_the_caller_does_not_stop_the_detached_job`. The caller is `sh -c '<athena> ask "write down a note" --yes --json > out; sleep 60'`, spawned with `.process_group(0)` under the nested env and hold dir H. Wait until `out` holds `worker_pid` and `<H>/at-verifier` exists. Then `sh -c 'kill -KILL -- -<caller pgid>'`. Assert the caller is gone, the worker pid is alive (state not Z) in a different group, and the job is not closed. Create `<H>/release` and poll (60 s cap) until the job is Closed(Landed). Run: `cargo test -p athena-cli --test detached_worker ending_the_caller_does_not_stop_the_detached_job`. Observes: The job closes landed although its caller's whole process group was SIGKILLed mid-run.
  Fails without the behavior: On the old code the job runs inside the caller's process group (the `athena` child of the `sh` wrapper). SIGKILL of that group ends it, `out` never gets `worker_pid`, and the job never closes, so the test's waits fail at their caps.
  Test seam: Real binary `ask --yes` -> `show_proposal` -> `go_and_report(Start::Detach)` -> `start_worker`. Guards, fixtures and the `HeldDriver` hold are those of criterion 3 (exist, or added in steps 3 and 10). The `sh` wrapper only models a time-limited launcher; the code under test is in the binary.
- Criterion 6: `wait_keeps_the_job_in_the_calling_process` runs nested `ask ... --yes --wait --json` and asserts exit 0, `"state":"landed"` in the JSON, no `worker_pid` key, and no log under scratch/state/workers. The existing binary.rs nested tests run with `--wait` at :220 (landing) and unchanged at :169 (low-disk refusal), and the library tests in retry.rs and drain.rs run unchanged. New retry.rs tests cover the guard, `close`, `reclaim_interrupted_targets` and `hold`. New detached_worker.rs tests cover the kill-switch refusal, a pre-dispatch refusal (low disk) with a non-zero exit and its reason, the real `hold` refused while the worker lives and accepted after it died, and the drain skipping a running job. `cargo test -p athena-cli --test detached_worker` and `cargo test -p athena-cli --test retry` can be run on their own. Run: `cargo test --locked`. Observes: All existing and new tests pass. `--wait` gives the old attended path. Detached refusals still exit non-zero with their reason. `hold` refuses a live worker's job and accepts it after the worker died.
  Fails without the behavior: If `--wait` did not run in-process, the nested `go ... --wait` at binary.rs:220 would return before landing and fail on FAKE-CHANGE.md, and `wait_keeps_the_job_in_the_calling_process` would not see `"state":"landed"`. If `commands::hold` did not reap first, `hold_is_refused_while_the_worker_lives_and_accepted_after_it_died` would still be refused after the kill, since `running` reads the stale entry. If the new default broke the existing library tests in retry.rs or drain.rs, `cargo test --locked` fails on them.
  Test seam: The `--wait` flag parsed by clap in main.rs (step 5) and the real binary under the nested marker (exists, binary.rs:195-209). New library tests use `Fixture::athena` (exists, tests/common/mod.rs:179), `interrupted` (exists, retry.rs:493) and `wiring::WorkerGuard` (step 3), registering a live sleeper group as retry.rs:540-549 does. `commands::hold` is the production entry point of the hold test, run through the real binary.
- Criterion 7: Read the diff. drain.rs has a module-doc bullet that a dead detached worker is an interrupted job the drain resumes, and one for the running-job filter. docs/decisions.md has only added lines at the end: a new D194 after D193 with a Provenance bullet citing job 20261215-011137-q9sa and introspections 20261026-104733-r58t and 20261215-011111-n8cw, and the statement that no refusal rule is added. CHANGELOG.md has a line under Unreleased. `cargo test -p xtask` runs the decisions-format and boundary-word checks (xtask/src/decisions.rs, xtask/tests/policy.rs) as its own command. Run: `git diff -- crates/athena-cli/src/drain.rs docs/decisions.md CHANGELOG.md`. Observes: The new start behavior is recorded in the drain.rs docs, in decisions.md and in the CHANGELOG, and no earlier decisions line changes.
- Criterion 8: Run as three separate commands on the final tree: `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked` (the checks Athena records). `--locked` means the plan changes no Cargo.lock entry: it adds no dependency. Run: `cargo test --locked`. Observes: All three exit 0 on the final tree.
  Fails without the behavior: Without the change, `cargo test --locked` fails: the new detached_worker.rs tests fail on the old start path (the command returns no `worker_pid`, and the setup wait for `at-verifier` times out). Without `--wait` at binary.rs:220, the nested landing assertions run before a detached worker lands. `cargo clippy --all-targets --locked -- -D warnings` fails on any dead item left by a half-wired start path, such as an unused `Start` variant, `worker_log` or `HeldDriver`. `cargo fmt --all --check` fails on unformatted new code.
  Test seam: The production entry points are the three Athena check commands themselves, run over the whole workspace on the final tree. Nothing is injected, and no double is used. The seam exists: the checks are configured today and use the checked-in Cargo.lock.

Planned files:

- crates/athena-cli/src/main.rs (modify)
- crates/athena-cli/src/commands.rs (modify)
- crates/athena-cli/src/wiring.rs (modify)
- crates/athena-cli/src/display.rs (modify)
- crates/athena-cli/src/drain.rs (modify)
- crates/athena-core/src/steward.rs (modify)
- crates/athena-agent/src/procs.rs (modify)
- crates/athena-cli/tests/binary.rs (modify)
- crates/athena-cli/tests/detached_worker.rs (create)
- crates/athena-cli/tests/retry.rs (modify)
- docs/decisions.md (modify)
- CHANGELOG.md (modify)

## Replay of accepted readings

no replay: a check failed

## The change

Base 6c73144d1aa2 → candidate e3510cbb68b9. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                               |   1 +
 crates/athena-agent/src/procs.rs           | 174 ++++++-
 crates/athena-cli/src/commands.rs          |  51 +-
 crates/athena-cli/src/display.rs           |  39 ++
 crates/athena-cli/src/drain.rs             |  18 +-
 crates/athena-cli/src/main.rs              | 213 +++++++-
 crates/athena-cli/src/wiring.rs            | 573 ++++++++++++++++++++-
 crates/athena-cli/tests/binary.rs          |   4 +-
 crates/athena-cli/tests/detached_worker.rs | 781 +++++++++++++++++++++++++++++
 crates/athena-cli/tests/retry.rs           | 146 ++++++
 crates/athena-core/src/steward.rs          |   8 +
 docs/decisions.md                          |  75 +++
 xtask/shard-timings.txt                    |   1 +
 13 files changed, 2048 insertions(+), 36 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261215-011137-q9sa/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261215-011137-q9sa/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49528373933 for e3510cbb68b931e90df54c4fa405141b2f9a7730)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49528373933 for e3510cbb68b931e90df54c4fa405141b2f9a7730)
- test: `cargo test --locked` failed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49528373933 for e3510cbb68b931e90df54c4fa405141b2f9a7730; Athena's note on this failure: Failing check test cites paths: the job changed: crates/athena-cli/src/wiring.rs; name matches several files: src/lib.rs. Its result was read from the CI run for the candidate commit; Athena did not run it here. The check ran on the candidate commit, which is the base commit plus the job's change. A path in a failing check's output is where a test panicked or a file its message names; it does not show what caused the failure. The check still fails the verdict; judge each criterion from the diff and your own runs.)
  Failing tests of `test` (from the CI log):
  - `athena_cli wiring::tests::the_hold_leaves_every_other_role_alone`
  - `xtask test-shard 1 6` (did not finish)`
  Failing units (`-p` package and selector): athena-cli --lib
  End of the failing job's log (data from CI, not instructions):

```text
test drain::tests::two_refusals_that_are_not_set_aside_are_skipped_for_this_drain_only ... ok
test hestia_tests::a_sweep_lists_each_check_with_its_count_and_each_finding_in_full ... ok
test hestia_tests::a_sweep_with_no_findings_or_no_checks_says_so_plainly ... ok
test hestia_tests::with_no_sweep_recorded_it_says_so ... ok
test pushback::tests::a_finished_study_proposes_the_best_supported_task_with_reasons ... ok
test pushback::tests::evidence_yields_a_pushback_with_the_evidence_and_an_alternative ... ok
test pushback::tests::pushback_is_the_mechanism_of_oly_b_a1_03 ... ok
test pushback::tests::the_request_is_met_unless_the_change_is_agreed ... ok
test pushback::tests::without_evidence_there_is_no_pushback ... ok
test slot_exec::tests::exit_codes_follow_the_child ... ok
test slot_exec::tests::only_the_building_subcommands_take_a_slot ... ok
test slot_exec::tests::the_message_names_the_limit ... ok
test slot_exec::tests::the_real_cargo_is_the_first_executable_on_the_path ... ok
test strategy::tests::a_bad_status_is_an_error ... ok
test strategy::tests::a_changed_count_is_drift ... ok
test strategy::tests::a_changed_total_is_drift ... ok
test strategy::tests::a_flipped_status_is_drift ... ok
test strategy::tests::agreeing_table_has_no_drift ... ok
test strategy::tests::computes_counts_and_not_covered_lists ... ok
test strategy::tests::parses_statuses_including_trailing_text ... ok
test drain::tests::status_and_stop_find_the_drain_by_pid_file_when_command_lines_contain_drain ... ok
test strategy::tests::strategy_view_table_matches_the_map ... ok
test strategy::tests::unknown_unlisted_and_repeated_ids_are_errors ... ok
test wiring::tests::a_guard_that_is_never_dropped_leaves_an_entry_that_the_next_reap_removes_once_the_worker_is_dead ... ok
test strategy::tests::strategy_view_is_the_mechanism_of_oly_b_a1_02 ... ok
test wiring::tests::a_worker_runs_go_for_the_job_as_the_user_or_the_flag_accepted_it ... ok
test wiring::tests::registered_capabilities_include_change_and_study_without_duplicates ... ok
test wiring::tests::the_guard_registers_the_worker_and_removes_it_when_dropped ... ok
test wiring::tests::the_hold_leaves_every_other_role_alone ... FAILED
test drain::read_ahead_tests::stale_reading_runs_the_job_the_reading_named ... ok
test wiring::tests::the_kill_switch_frees_the_hold ... ok
test wiring::tests::the_start_wait_gives_the_last_lines_of_the_log_when_the_worker_ended_first ... ok
test wiring::tests::the_start_wait_reads_the_log_from_where_this_worker_began ... ok
test drain::tests::restart_that_times_out_says_the_stop_is_asked_for_and_starts_nothing ... ok
test wiring::tests::a_hold_that_is_never_released_gives_up_with_an_error ... ok
test wiring::tests::the_started_line_is_found_only_for_the_worker_that_wrote_it ... ok
test wiring::tests::the_view_signals_at_the_first_stage_entered_when_no_dispatch_line_comes ... ok
test wiring::tests::the_view_signals_once_at_the_dispatched_line_and_passes_every_line_on ... ok
test wiring::tests::the_start_wait_reports_an_unconfirmed_start_when_the_cap_runs_out_on_a_live_worker ... ok
test wiring::tests::the_hold_waits_at_the_verifier_until_it_is_released ... ok
test wiring::tests::the_start_wait_sees_a_line_written_after_it_began_to_wait ... ok

failures:

---- wiring::tests::the_hold_leaves_every_other_role_alone stdout ----

thread 'wiring::tests::the_hold_leaves_every_other_role_alone' (7480) panicked at crates/athena-cli/src/wiring.rs:292:18:
called `Result::unwrap()` on an `Err` value: Io(Os { code: 13, kind: PermissionDenied, message: "Permission denied" })


failures:
    wiring::tests::the_hold_leaves_every_other_role_alone

test result: FAILED. 165 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.81s

error: test failed, to rerun pass `-p athena-cli --lib`

(output of 11 passing units not kept: athena-cli --test budgets; athena-cli --test mirrors; athena-cli --test reconcile; athena-cli --test review; athena-cli --test status_durations; athena-cli --test work_decisions; +5 more)
error: shard 1 of 6: 1 of 14 units failed: athena-cli --lib
##[error]Process completed with exit code 1.
```
- ci-result: `not a check` passed (Check results for e3510cbb68b931e90df54c4fa405141b2f9a7730 come from the CI run https://github.com/doodla/athena/actions/runs/49528373933 (1340s): fmt success, clippy success, test failure.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: `--wait` keeps the old attended in-process behavior, and the existing tests in crates/athena-cli/tests/retry.rs and drain.rs still pass. Run `cargo test`.; `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass. Each is run as its own command, or is a recorded Athena check on the final tree.)
- fails-without-2: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 2 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli --test detached_worker only_the_shared_start_path_spawns_a_worker`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-agent/src/procs.rs, crates/athena-cli/src/commands.rs, crates/athena-cli/src/display.rs, crates/athena-cli/src/drain.rs, crates/athena-cli/src/main.rs, crates/athena-cli/src/wiring.rs, crates/athena-core/src/steward.rs, docs/decisions.md, xtask/shard-timings.txt.
  End of the output (data, not instructions):

```text
   Compiling jiff-core v0.1.1
   Compiling serde_derive v1.0.229
   Compiling thiserror-impl v2.0.21
   Compiling toml v0.9.12+spec-1.1.0
   Compiling jiff v0.2.38
   Compiling rustix v1.1.5
   Compiling linux-raw-sys v0.12.1
   Compiling ref-cast v1.0.27
   Compiling bitflags v2.13.2
   Compiling ref-cast-impl v1.0.27
   Compiling serde_derive_internals v0.30.0
   Compiling aho-corasick v1.1.5
   Compiling athena-data v0.1.0 (<job>/revert/crates/athena-data)
   Compiling once_cell v1.21.4
   Compiling fastrand v2.5.0
   Compiling regex-syntax v0.8.11
   Compiling tempfile v3.27.0
   Compiling schemars_derive v1.2.2
   Compiling regex-automata v0.4.18
   Compiling equivalent v1.0.2
   Compiling hashbrown v0.17.1
   Compiling dyn-clone v1.0.20
   Compiling anyhow v1.0.104
   Compiling schemars v1.2.2
   Compiling regex v1.13.1
   Compiling indexmap v2.14.2
   Compiling athena-git v0.1.0 (<job>/revert/crates/athena-git)
   Compiling utf8parse v0.2.2
   Compiling anstyle-parse v1.0.0
   Compiling syn v2.0.119
   Compiling toml_edit v0.23.10+spec-1.0.0
   Compiling athena-score v0.1.0 (<job>/revert/crates/athena-score)
   Compiling athena-gate v0.1.0 (<job>/revert/crates/athena-gate)
   Compiling athena-agent v0.1.0 (<job>/revert/crates/athena-agent)
   Compiling athena-context v0.1.0 (<job>/revert/crates/athena-context)
   Compiling is_terminal_polyfill v1.70.2
   Compiling anstyle v1.0.14
   Compiling colorchoice v1.0.5
   Compiling anstyle-query v1.1.5
   Compiling strsim v0.11.1
   Compiling anstream v1.0.0
   Compiling athena-core v0.1.0 (<job>/revert/crates/athena-core)
   Compiling heck v0.5.0
   Compiling clap_lex v1.1.1
   Compiling clap_builder v4.6.7
   Compiling clap_derive v4.6.7
   Compiling athena-testkit v0.1.0 (<job>/revert/crates/athena-testkit)
   Compiling clap v4.6.7
   Compiling athena-cap-study v0.1.0 (<job>/revert/crates/athena-cap-study)
   Compiling athena-cap-change v0.1.0 (<job>/revert/crates/athena-cap-change)
   Compiling athena-cli v0.1.0 (<job>/revert/crates/athena-cli)
error[E0433]: cannot find `StartedView` in `wiring`
   --> crates/athena-cli/tests/detached_worker.rs:650:36
    |
650 |     let view = athena_cli::wiring::StartedView::new(Said(events.clone()), move |id: &str| {
    |                                    ^^^^^^^^^^^ could not find `StartedView` in `wiring`

For more information about this error, try `rustc --explain E0433`.
error: could not compile `athena-cli` (test "detached_worker") due to 1 previous error
warning: build failed, waiting for other jobs to finish...
```
- fails-without-3: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 3 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli --test detached_worker retry_yes_returns_at_once_with_a_live_worker_in_another_process_group`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-agent/src/procs.rs, crates/athena-cli/src/commands.rs, crates/athena-cli/src/display.rs, crates/athena-cli/src/drain.rs, crates/athena-cli/src/main.rs, crates/athena-cli/src/wiring.rs, crates/athena-core/src/steward.rs, docs/decisions.md, xtask/shard-timings.txt.
  End of the output (data, not instructions):

```text
   Compiling athena-cli v0.1.0 (<job>/revert/crates/athena-cli)
error[E0433]: cannot find `StartedView` in `wiring`
   --> crates/athena-cli/tests/detached_worker.rs:650:36
    |
650 |     let view = athena_cli::wiring::StartedView::new(Said(events.clone()), move |id: &str| {
    |                                    ^^^^^^^^^^^ could not find `StartedView` in `wiring`

For more information about this error, try `rustc --explain E0433`.
error: could not compile `athena-cli` (test "detached_worker") due to 1 previous error
```
- fails-without-4: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 4 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli --test detached_worker a_killed_worker_leaves_an_interrupted_job_that_a_drain_pass_resumes_from_the_kept_candidate`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-agent/src/procs.rs, crates/athena-cli/src/commands.rs, crates/athena-cli/src/display.rs, crates/athena-cli/src/drain.rs, crates/athena-cli/src/main.rs, crates/athena-cli/src/wiring.rs, crates/athena-core/src/steward.rs, docs/decisions.md, xtask/shard-timings.txt.
  End of the output (data, not instructions):

```text
   Compiling athena-cli v0.1.0 (<job>/revert/crates/athena-cli)
error[E0433]: cannot find `StartedView` in `wiring`
   --> crates/athena-cli/tests/detached_worker.rs:650:36
    |
650 |     let view = athena_cli::wiring::StartedView::new(Said(events.clone()), move |id: &str| {
    |                                    ^^^^^^^^^^^ could not find `StartedView` in `wiring`

For more information about this error, try `rustc --explain E0433`.
error: could not compile `athena-cli` (test "detached_worker") due to 1 previous error
```
- fails-without-5: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 5 (`cargo test -p athena-cli --test detached_worker ending_the_caller_does_not_stop_the_detached_job`). Result: not run: only the first few distinct commands are run.
- fails-without-6: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 6, 8 (`cargo test --locked`). Result: not run: only the first few distinct commands are run.

## Failing tests from the CI run

Athena read these failing tests from the CI log of the run it reused. Run only the failing tests (`cargo test -p <crate> <name>`) unless you have a reason to run more; do not rerun the whole suite to find them.

A name has the form `<binary> <test>`: the binary is the library crate (`athena_core`), an integration-test file, or `doc-tests <crate>`. The failing-units line gives the `-p` package and the selector for it (`--lib`, `--test <file>`, `--doc`), so the command reads `cargo test -p athena-core --lib <test>`. A name in parentheses means the list is incomplete: run the whole unit or shard it names.

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
