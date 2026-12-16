# Job 20261216-095326-fn2z: verify "Recover jobs orphaned by a killed drain and report why in status"

## Request (verbatim)

> try again on 20261215-205424-c14v

## Reading (accepted by the user)

Retry of job 20261215-205424-c14v. Its channel-filter premise was wrong: every production request is on `cli` or `steward`, so the filter excludes nothing. The new reading targets the real gaps. The drain only notes leftover in-flight rows and acts on none, and `athena status` does not say why a job is interrupted. A job whose lock is still held by a live process is not protected from a duplicate retry. Audience: the operator who relaunches the drain after a container reclaim.

Assumptions:
- Previous job 20261215-205424-c14v: it stopped in planning, with no candidate and no changed files. Critic findings, each addressed: (blocker) the DRAINED_CHANNELS premise is dropped, and the filter in steward::interrupted_work is left as it is. (major) The demonstrations use only `cli` and `steward` requests, as production writes them. (major) The lock-probe guard is its own change with its own test and is not counted as the root-cause fix. (minor) A concurrent `go` of the same job is checked and reported in the diff. The earlier deliverables reading.rs and the channel change in steward.rs are dropped. drain.rs, status.rs, tests/drain.rs and CHANGELOG.md are kept as targets of the new work.
- Code survey: I read crates/athena-core/src/steward.rs (interrupted_work, lines 474-507; DRAINED_CHANNELS, line 342), crates/athena-core/src/status.rs (Athena::running at line 1096 and state_name, which shows 'interrupted'), crates/athena-agent/src/procs.rs (Registry::entries, reap, register at lines 373-413), crates/athena-core/src/state.rs (try_lock_job and job_lock_held, lines 145-159), and crates/athena-cli/src/drain.rs (module docs at lines 141-159, drain_with at lines 3338-3355, the Steps queue at line 4811 and reap at lines 4811 and 4960). Entry point: drain_with runs reclaim_interrupted, then the in-flight note, then steps.queue(), which reaps the registry and then calls interrupted_work. The registry is therefore already reaped before a dispatched job is listed, so the drain already retries a dispatched `cli` or `steward` job whose process is gone. What is missing is that the in-flight row is only noted ('it is not acted on') and status gives no reason or stage. No new record or data file under crates/ is added, so no check_record_file or AnyRecord change is needed. The property is measured directly: the drain pass is run end to end on real records and the retry job and the status text are read.
- Existing code: crates/athena-cli/src/drain.rs (the Steps::in_flight note and the drain_with in-flight loop), crates/athena-core/src/steward.rs::interrupted_work, crates/athena-core/src/status.rs (state_name and the status renderer), and crates/athena-core/src/state.rs::job_lock_held are extended. The new behavior reuses the existing in-flight table (IN_FLIGHT_FILE) and does not add a new store.
- Assumption: the production custody evidence is the in-flight row (job, stage, worktree) plus the dispatched job record. The reading therefore (a) makes the drain turn each leftover row into a stated recovery, either 'retried as job X from stage S' or 'left alone because the process is live', and (b) lets `athena status` show an interrupted job's last stage and the reason. The three occurrences left a dead drain, stale in-flight rows and dispatched jobs. Recovery by drain already existed and nothing relaunched the drain, so a new OS-level supervisor is out of scope. A drain relaunch by the operator then recovers everything with an explanation.
- Assumption: the live-process guard is Athena::running extended with job_lock_held (state.rs:159), so a job whose lock a live process holds is never listed as interrupted. This is a separate safety fix. The producer must name the code that handles a 'job is already running' refusal during drain_concurrent, or show that a worker never locks a job interrupted_work can list.
- Assumption: this is not a new refusal rule. It adds information to notes and status and narrows retry only for lock-held jobs. The expected share of past accepted readings newly refused is 0%.

## Acceptance criteria

1. [content] The CHANGELOG.md entry and the module docs in crates/athena-cli/src/drain.rs name the root cause: a job run's lifetime is tied to its launching process and a killed drain left in-flight rows only noted, never acted on or explained. They do not claim that the channel filter was widened. The diff shows DRAINED_CHANNELS and the channel filter in steward.rs unchanged.
2. [behavior] A new test in crates/athena-cli/tests/drain.rs builds records with a `cli` job and a `steward` job, each dispatched, with an in-flight row left and no live process. It runs the drain pass end to end. It shows each job is retried exactly once (one new retry job per original) and that the drain's notes state the recovery for each row, naming the job and the stage. It must fail on the old code, where the row is only 'not acted on'. Check with cargo test.
3. [behavior] A new test in crates/athena-cli/tests/drain.rs, or a unit test in crates/athena-core/src/steward.rs, shows a dispatched job whose job lock is held by a live process is not listed or retried. It fails on the old code (the job is retried) and passes on the new. Check with cargo test.
4. [behavior] A new test in crates/athena-core/src/status.rs shows `athena status` for an interrupted job prints its last in-flight stage and why it is interrupted (its process is gone). A job whose process is alive prints running with no such text. It fails on the old code. Check with cargo test.
5. [behavior] cargo fmt --check, cargo clippy and cargo test all pass on the final tree (a recorded Athena check on the same tree counts).
6. [content] CHANGELOG.md has an entry for the change. The module docs of crates/athena-cli/src/drain.rs no longer say the drain 'acts on none (recovery is later work)' and describe the new recovery notes.

## Expected deliverables

- crates/athena-cli/src/drain.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- crates/athena-core/src/status.rs (modify)
- CHANGELOG.md (modify)
- crates/athena-core/src/steward.rs (modify)
- crates/athena-core/src/state.rs (modify)

## Out of scope

- The channel filter DRAINED_CHANNELS in steward::interrupted_work is not widened or removed, and crates/athena-core/src/reading.rs is not changed. Their earlier deliverables from 20261215-205424-c14v are dropped.
- The code-health work of job 20261026-100656-h9wq, including code_health.rs, gh.rs, display.rs and store.rs
- The budget removal of job 20261214-225903-mtq2 and the athena.toml caps
- The landing-rebuild staleness work of job 20261108-164918-yakx (land.rs, run/mod.rs, athena-git)
- A new OS-level detached daemon, container supervisor or automatic relaunch of a killed drain
- Edits to existing docs/decisions.md entries or records/

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criteria check the recovery and the status output on records shaped like production (`cli` and `steward` requests), not wiring.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The cause is traced against the real writers: every production request is on `cli` or `steward`. The fix targets the unexplained in-flight rows, not the channel filter.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: New tests plus fmt, clippy and test pass.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 1)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: Read the diff. The CHANGELOG entry and the drain.rs module-doc hunk state the root cause as the code shows it. A job run's lifetime is tied to its launching process. A killed drain leaves dispatched jobs and in-flight rows. The rows were only noted ('not acted on'), never explained, and liveness was judged by the registry alone. Neither says the channel filter was widened. Read the steward.rs hunks: they hold only added lines (the new enum, function and tests). No '-' line touches `DRAINED_CHANNELS` (steward.rs:342) or the filter in `interrupted_work` (steward.rs:491-494). Run: `git diff -- CHANGELOG.md crates/athena-cli/src/drain.rs crates/athena-core/src/steward.rs`. Observes: The CHANGELOG and module-doc hunks name the root cause. The steward.rs diff is pure additions, with no removed or changed line near `DRAINED_CHANNELS` or the channel filter.
  Fails without the behavior: Without the wording, the diff would have no root-cause sentence. If the channel filter had been edited, a '-' line in steward.rs near 342 or 491-494 would show.
- Criterion 2: New test in crates/athena-cli/tests/drain.rs. Entry point: `drain::drain(&steps, work_everything(), &Quiet)` over `real_steps(&athena, &lander)`, which drives the real `RealSteps::in_flight`, `queue`, `read`, `run` and `Athena::go_with_stages`. Setup uses existing helpers. `Fixture::new()`; `fx.athena(killing_producer(kill))` (tests/drain.rs:6287); `athena.queue(FIRST)` for the `cli` job; `queue_steward_request(&athena, SECOND)` for the `steward` job (tests/drain.rs:2621); `interrupt(&fx, &athena, &job)` for each (tests/drain.rs:6301); then `kill` is set to false. A row for each job is written with `InFlight::at(athena.state.root()).set(InFlightRow{job, stage: Verifier for the cli job and Checks for the steward job, worktree: athena.state.work_dir(&id)})`. No registry entry and no job lock exist, so there is no live process. Both channels are the ones production writes (`cli`, `steward`). Assertions on the report and records. For each original J, exactly one request job has the text 'try again on J'. A note contains J, its stage name and 'retried as job X', where X is that retry's id. A start note per row contains J, its stage and 'retries it'. No note contains 'not acted on'. `report.landed == 2`. in-flight.json is gone at the end (`InFlight::at(root).read().rows` is empty). Run: `cargo test -p athena-cli --test drain a_killed_drains_in_flight_rows_are_recovered_and_each_recovery_is_stated`. Observes: Two retry jobs, one per original. Notes name each original job, its stage and its retry job. Both retries land and the table is empty.
  Fails without the behavior: On the old code `RealSteps::in_flight` yields 'it is not acted on' for each row (drain.rs:5075), and nothing names the retry job. The 'retried as job X' assertion, the 'retries it' assertion and the absence-of-'not acted on' assertion fail. If the recovery were wrongly applied twice, the exactly-one-retry assertion fails.
  Test seam: Production entry point `drain::drain`, taking `RealSteps` over the real `Athena`. The fake is the scripted agent `killing_producer` over `rated_scenario()`, injected through `fx.athena(script)`, plus `RecordingLander` (tests/drain.rs:5548). The in-flight rows are written by the real `InFlight::at(..).set`. All of these exist today (read at tests/drain.rs:5548, 6287, 6301, 2621, 5575). The hook `Steps::recovered` and the rewritten `RealSteps::in_flight` are added by plan steps 4 and 5. The logic under test (`leftover_row_outcome`, `recovered`) stays in production code, not in the double.
- Criterion 3: New test in crates/athena-cli/tests/drain.rs. Interrupt a `cli` job as in the test at tests/drain.rs:6369: `fx.athena(killing_producer(kill))`, `athena.queue(FIRST)`, `interrupt`, then kill false. Write one in-flight row for it. Take `let held = athena.state.try_lock_job(&id).unwrap().expect("free")` in the test, as another process would. The registry has no entry, which is the state of a live job between agent calls. Assert `steps.queue().unwrap().items` is empty. Assert `steps.in_flight()` has a line for the job containing 'left alone' and 'still works on it'. Run `drain::drain(&steps, work_everything(), &Quiet)` and assert `report.jobs` is empty and no request job has the text 'try again on <id>'. Then `drop(held)`, assert `queue()` lists the job with `interrupted == true`, and `in_flight()` now says 'retries it'. A second command, `cargo test -p athena-core steward::`, runs new unit tests of `leftover_row_outcome`. They cover Live (closure true), Retry, AlreadyRetried, NotInterrupted (a closed job), NoRecord and OtherChannel (a `web` request). Run: `cargo test -p athena-cli --test drain a_dispatched_job_whose_lock_a_live_process_holds_is_not_listed_or_retried`. Observes: With the lock held, no item is listed, no retry job is created and the row is reported as left alone. With the lock released, the item is listed as interrupted. The unit tests cover every outcome variant.
  Fails without the behavior: The old queue closure calls `Athena::running`, which reads the registry only, so a lock-held job with no registry entry is listed as interrupted and retried. The empty-queue, no-retry and 'left alone' assertions fail. In the unit tests, a `leftover_row_outcome` that ignores the closure fails the Live case.
  Test seam: Production entry points `RealSteps::queue` (drain.rs:4789-4833), `RealSteps::in_flight` and `drain::drain`. The fixture is the real `StateDir::try_lock_job` (state.rs:145), injected by calling it in the test. flock conflicts between separate open file descriptions in one process, as the existing tests at state.rs:958-966 and disk.rs:1315 rely on, so the in-process lock stands in for another process. The `worked_on` closure and `leftover_row_outcome` are added by plan steps 2 and 3. `try_lock_job`, `real_steps`, `interrupt` and `killing_producer` exist.
- Criterion 4: New tests in the `records_worktree_tests` module of crates/athena-core/src/status.rs, or a new test module beside it. Entry point `Athena::status` (status.rs:1200). Setup: `crate::code_health::tests::set_up()` and `commit_in_tree(&athena, &[job_record(TREE_JOB, "c")])` (status.rs:1915-1982). That makes a dispatched job (`JobRecords::state` returns Dispatched when a job record exists with no outcome, store.rs:151) that status lists as 'interrupted'. Case 1: write `<state root>/in-flight.json` with serde_json as one `crate::state::InFlightRow` at `Stage::Verifier` for that job, then call `athena.status()`. Assert the open line's state is 'interrupted' and that a `view.next` entry that starts with `athena retry <job>` contains 'verifier' and 'process is gone'. Case 2: hold `athena.state.try_lock_job(&JobId::parse(TREE_JOB).unwrap())` (it creates the job directory, state.rs:125-135) and call status. Assert the state is 'running', `jobs_by_state` has 'running' and not 'interrupted', and no `next` entry names the job, 'verifier' or 'process is gone'. Case 3: an interrupted job with no row says 'stage unknown'. The `next` entries are what `athena status` prints (display.rs:1513). Run: `cargo test -p athena-core status::`. Observes: The interrupted job's next line names its last in-flight stage and why it is interrupted (its process is gone). The job whose lock a live process holds shows running with no such text.
  Fails without the behavior: The old `open_job_next_lines` prints only 'athena retry <id>   # reads it again to resume' (status.rs:1190), with no stage and no reason, and `state_name` shows a lock-held job as 'interrupted' (status.rs:1103). The 'verifier' / 'process is gone' assertions and the case 2 'running' assertion fail.
  Test seam: Production entry point `Athena::status`. The fixtures are the real `set_up()` Athena (crates/athena-core/src/code_health.rs tests) with real records committed by `commit_in_tree`, the real job lock, and a real in-flight.json written to the state directory. These exist (status.rs:1915-1982). `InFlightRow`, `StateDir::in_flight_stage` and `Athena::worked_on` are added by plan steps 1 and 2.
- Criterion 5: Run the three checks Athena runs, each as its own whole command on the final tree, in this order: `cargo fmt --all --check`, then `cargo clippy --all-targets --locked -- -D warnings`, then `cargo test --locked`. All three must exit 0. The test run includes the new tests of criteria 2-4, the new unit tests in steward.rs and state.rs, and the existing in-flight table tests (tests/drain.rs:5754-5995), the interrupted-job tests (tests/drain.rs:6267-6514) and the concurrent-drain tests (tests/drain.rs:4618 and 9208). It also includes tests/retry.rs:1138-1169, which asserts the interrupted `next` line starts with 'athena retry <job>', and tests/binary.rs:321-340, which reads the interrupted line of a held job. A recorded Athena check on the same tree counts. Run: `cargo test --locked`. Observes: `cargo fmt --all --check` exits 0 with no diff. `cargo clippy` exits 0 with no warning. `cargo test --locked` exits 0 with no failed test across the workspace.
  Fails without the behavior: Each check fails if its part of the change is missing or wrong. (a) fmt fails on any unformatted hunk in the large drain.rs or tests/drain.rs edits. (b) clippy with `-D warnings` fails on an import left unused after `InFlightRow` moves out of drain.rs, on a `LeftoverRow` variant or helper that nothing uses, or on an unused `_old` parameter misuse. (c) test fails on the old tree in the new tests of criteria 2, 3 and 4, and on a half-done tree in the updated test at tests/drain.rs:5947, which asserts the new note text and not 'not acted on'. It also fails if `Steps::recovered` had no default body, because the `Stub` implementations in tests/drain.rs would not compile.
  Test seam: Production entry point: the cargo toolchain over the whole workspace, with the same commands and `--locked` as the Athena checks (fmt, clippy and test), so Cargo.lock is not changed. The fixture is the final tree itself, with no double. The tests it runs drive `RealSteps` over the real `Athena` with the scripted agent `killing_producer` (tests/drain.rs:6287, `fx.athena(script)`, exists) and `Athena::status` over `set_up()` (status.rs:1915-1982, exists). The new tests and hooks are added by plan steps 1-8, and fmt, clippy and test are run in step 10.
- Criterion 6: Read the diff. CHANGELOG.md `[Unreleased]` (CHANGELOG.md:8) gains an entry that names the root cause and the three changes: a stated recovery per row, the lock-aware liveness guard, and the stage and reason in status. The drain.rs module docs no longer contain 'it acts on none (recovery is later work)' (now at drain.rs:157). They describe the per-row recovery notes (live and left alone, retried as a new job, or left alone with the reason), the 'retried as job X' note and the lock-aware liveness. The old comment 'recovery is later work' at drain.rs:3351 and the `Steps::in_flight` doc at drain.rs:771-773 ('The drain only notes these lines') are also updated. Run: `git diff -- CHANGELOG.md crates/athena-cli/src/drain.rs`. Observes: A CHANGELOG hunk is added under Unreleased. The old sentence appears as a removed line and the new description is present in the module docs.
  Fails without the behavior: Without the change the diff has no CHANGELOG hunk and the module docs still say the drain acts on none.

Planned files:

- crates/athena-core/src/state.rs (modify)
- crates/athena-core/src/steward.rs (modify)
- crates/athena-core/src/status.rs (modify)
- crates/athena-cli/src/drain.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- CHANGELOG.md (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base fc4ba26b7490 → candidate 61c3efccca76. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                      |   1 +
 crates/athena-cli/src/drain.rs    | 115 +++++++++++++++++-----
 crates/athena-cli/tests/drain.rs  | 202 +++++++++++++++++++++++++++++++++++---
 crates/athena-core/src/state.rs   |  58 +++++++++++
 crates/athena-core/src/status.rs  | 117 +++++++++++++++++++++-
 crates/athena-core/src/steward.rs | 174 ++++++++++++++++++++++++++++++++
 6 files changed, 631 insertions(+), 36 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261216-095326-fn2z/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261216-095326-fn2z/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49785509634 for 61c3efccca76d3413eb68daf4991df1788ce2af0)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49785509634 for 61c3efccca76d3413eb68daf4991df1788ce2af0)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49785509634 for 61c3efccca76d3413eb68daf4991df1788ce2af0)
- ci-result: `not a check` passed (Check results for 61c3efccca76d3413eb68daf4991df1788ce2af0 come from the CI run https://github.com/doodla/athena/actions/runs/49785509634 (955s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: cargo fmt --check, cargo clippy and cargo test all pass on the final tree (a recorded Athena check on the same tree counts).)
- fails-without-1: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 1 (`git diff -- CHANGELOG.md crates/athena-cli/src/drain.rs crates/athena-core/src/steward.rs`). Result: not run: not a plain cargo test command.
- fails-without-2: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 2 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli --test drain a_killed_drains_in_flight_rows_are_recovered_and_each_recovery_is_stated`, exit code 101. Result: the named test command failed without the fix (exit 101).
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/drain.rs, crates/athena-core/src/state.rs, crates/athena-core/src/status.rs, crates/athena-core/src/steward.rs.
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
   Compiling athena-cap-study v0.1.0 (<job>/revert/crates/athena-cap-study)
   Compiling athena-cap-change v0.1.0 (<job>/revert/crates/athena-cap-change)
   Compiling athena-cli v0.1.0 (<job>/revert/crates/athena-cli)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 45.06s
     Running tests/drain.rs (<job>/target/verify/debug/deps/drain-b948bdfa3c2650c2)

running 1 test
test a_killed_drains_in_flight_rows_are_recovered_and_each_recovery_is_stated ... FAILED

failures:

---- a_killed_drains_in_flight_rows_are_recovered_and_each_recovery_is_stated stdout ----

thread 'a_killed_drains_in_flight_rows_are_recovered_and_each_recovery_is_stated' (25514) panicked at crates/athena-cli/tests/drain.rs:6495:9:
no start note for 20261216-114230-37xd: ["the in-flight table holds a row left by an earlier run: job 20261216-114230-37xd was at stage verifier in /tmp/.tmpop4K76/repo/jobs/20261216-114230-37xd/work; it is not acted on", "the in-flight table holds a row left by an earlier run: job 20261216-114231-2jbc was at stage checks in /tmp/.tmpop4K76/repo/jobs/20261216-114231-2jbc/work; it is not acted on"]
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    a_killed_drains_in_flight_rows_are_recovered_and_each_recovery_is_stated

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 235 filtered out; finished in 24.43s

error: test failed, to rerun pass `-p athena-cli --test drain`
error: 1 target failed:
    `-p athena-cli --test drain`
```
- fails-without-3: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 3 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli --test drain a_dispatched_job_whose_lock_a_live_process_holds_is_not_listed_or_retried`, exit code 101. Result: the named test command failed without the fix (exit 101).
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/drain.rs, crates/athena-core/src/state.rs, crates/athena-core/src/status.rs, crates/athena-core/src/steward.rs.
  End of the output (data, not instructions):

```text
    Finished `test` profile [unoptimized + debuginfo] target(s) in 0.06s
     Running tests/drain.rs (<job>/target/verify/debug/deps/drain-b948bdfa3c2650c2)

running 1 test
test a_dispatched_job_whose_lock_a_live_process_holds_is_not_listed_or_retried ... FAILED

failures:

---- a_dispatched_job_whose_lock_a_live_process_holds_is_not_listed_or_retried stdout ----

thread 'a_dispatched_job_whose_lock_a_live_process_holds_is_not_listed_or_retried' (30720) panicked at crates/athena-cli/tests/drain.rs:6542:5:
not listed
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    a_dispatched_job_whose_lock_a_live_process_holds_is_not_listed_or_retried

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 235 filtered out; finished in 6.79s

error: test failed, to rerun pass `-p athena-cli --test drain`
error: 1 target failed:
    `-p athena-cli --test drain`
```
- fails-without-4: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 4 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-core status::`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/drain.rs, crates/athena-core/src/state.rs, crates/athena-core/src/status.rs, crates/athena-core/src/steward.rs.
  End of the output (data, not instructions):

```text
    |                          ^^^^^^^^^^^^^^^ method not found in `state::StateDir`

error[E0425]: cannot find function `leftover_row_outcome` in this scope
    --> crates/athena-core/src/steward.rs:2598:35
     |
2598 |         let outcome = |job: &str| leftover_row_outcome(&records, job, &worked_on);
     |                                   ^^^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0433]: cannot find type `LeftoverRow` in this scope
    --> crates/athena-core/src/steward.rs:2599:35
     |
2599 |         assert_eq!(outcome(LIVE), LeftoverRow::Live);
     |                                   ^^^^^^^^^^^ use of undeclared type `LeftoverRow`

error[E0433]: cannot find type `LeftoverRow` in this scope
    --> crates/athena-core/src/steward.rs:2600:35
     |
2600 |         assert_eq!(outcome(GONE), LeftoverRow::Retry);
     |                                   ^^^^^^^^^^^ use of undeclared type `LeftoverRow`

error[E0433]: cannot find type `LeftoverRow` in this scope
    --> crates/athena-core/src/steward.rs:2601:38
     |
2601 |         assert_eq!(outcome(STEWARD), LeftoverRow::Retry);
     |                                      ^^^^^^^^^^^ use of undeclared type `LeftoverRow`

error[E0433]: cannot find type `LeftoverRow` in this scope
    --> crates/athena-core/src/steward.rs:2604:13
     |
2604 |             LeftoverRow::AlreadyRetried(RETRY_OF_RETRIED.into())
     |             ^^^^^^^^^^^ use of undeclared type `LeftoverRow`

error[E0433]: cannot find type `LeftoverRow` in this scope
    --> crates/athena-core/src/steward.rs:2608:13
     |
2608 |             LeftoverRow::NotInterrupted("abandoned".into())
     |             ^^^^^^^^^^^ use of undeclared type `LeftoverRow`

error[E0433]: cannot find type `LeftoverRow` in this scope
    --> crates/athena-core/src/steward.rs:2610:34
     |
2610 |         assert_eq!(outcome(WEB), LeftoverRow::OtherChannel("web".into()));
     |                                  ^^^^^^^^^^^ use of undeclared type `LeftoverRow`

error[E0433]: cannot find type `LeftoverRow` in this scope
    --> crates/athena-core/src/steward.rs:2611:38
     |
2611 |         assert_eq!(outcome(MISSING), LeftoverRow::NoRecord);
     |                                      ^^^^^^^^^^^ use of undeclared type `LeftoverRow`

error[E0433]: cannot find type `LeftoverRow` in this scope
    --> crates/athena-core/src/steward.rs:2620:33
     |
2620 |                 outcome(job) == LeftoverRow::Retry,
     |                                 ^^^^^^^^^^^ use of undeclared type `LeftoverRow`

Some errors have detailed explanations: E0422, E0425, E0433, E0599.
For more information about an error, try `rustc --explain E0422`.
error: could not compile `athena-core` (lib test) due to 21 previous errors
warning: build failed, waiting for other jobs to finish...
```
- fails-without-5: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 5 (`cargo test --locked`). Result: not run: only the first few distinct commands are run.
- fails-without-6: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 6 (`git diff -- CHANGELOG.md crates/athena-cli/src/drain.rs`). Result: not run: not a plain cargo test command.

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
