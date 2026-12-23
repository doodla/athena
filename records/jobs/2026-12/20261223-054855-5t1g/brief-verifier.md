# Job 20261223-054855-5t1g: verify "Fix the order-dependent flakes in the disk.rs slot-wait and retry tests"

## Request (verbatim)

> try again on 20261223-015442-ce9j

## Reading (accepted by the user)

Retry of job 20261223-015442-ce9j (dispatched, never verified, no findings, no candidate), which retried 20261222-171836-jcxr. Find why the disk.rs build-folder wait test and a_failed_check_retries_from_the_base fail only in the full parallel run, fix each at its cause, and add tests that fail on the base for that cause. The audience is the verifier and later producers who run cargo test --locked.

Assumptions:
- Job 20261223-015442-ce9j has no candidate and no findings, so nothing is kept or dropped from it. Its scope is reused unchanged: the six deliverables below, with the working-copy marker files (state.rs, close.rs, land.rs, run/mod.rs, main.rs, lifecycle.rs, run/tests.rs) left as on the base because D218 rejected the marker.
- Code survey: read crates/athena-core/src/disk.rs:1441-1470 (the build-folder wait test: spin-poll queue.waiting(), then a fixed 100 ms sleep, then assert the second job has not got the folder) and crates/athena-cli/tests/retry.rs:987-1011 (a_failed_check_retries_from_the_base asserts seen.len()==3 and the send-back brief, a count that depends on how many producer runs happen before the verifier). The cause is probably timing: fixed sleeps, a poll interval and a check timeout under load, and shared global state. The producer must confirm it by reading crates/athena-core/src/slots.rs, crates/athena-core/src/run/checks.rs and crates/athena-cli/tests/common/mod.rs. No record or data file is added, so no records allow-list check applies.
- Goal: no test fails only under the full parallel run. Every test uses its own tempdir or state directory and does not depend on wall-clock sleeps. The test fails on the base when the cause is forced, for example with a delayed poll, a tiny timeout or a shared state directory.
- Neither disk.rs nor retry.rs is a refusal rule, so no refusal-rate figure applies. Landing and retry behavior is not gated differently by this change.
- Prompt files are not edited, because their budgets are full.

## Acceptance criteria

1. [content] CHANGELOG.md has a short entry that names each root cause with a file:line (the disk.rs slot-wait test and the retry test). It says where each is fixed and why that covers the class. It says the working-copy marker is not rebuilt because D218 rejected it.
2. [content] git diff shows the disk.rs build-folder wait test (around crates/athena-core/src/disk.rs:1441) no longer asserts after a fixed sleep. It observes the waiter by a bounded poll or an explicit signal, and uses a per-test state directory.
3. [content] git diff shows crates/athena-cli/tests/retry.rs a_failed_check_retries_from_the_base no longer depends on timing or on a count that varies under load. It still asserts the retry runs from the base: README.md is the base's, greeting.txt is absent, and the send-back brief is present.
4. [content] git diff shows no new refusal in crates/athena-cli/src/main.rs, close.rs or land.rs, no marker in state.rs, and no edit to records/, docs/decisions.md, athena.toml, defaults.toml or any prompt file.
5. [behavior] Run `cargo test -p athena-core disk` and `cargo test -p athena-cli --test retry`. The new tests force the cause and fail on the base code, and pass with the fix. The two named tests pass.
6. [behavior] Run `cargo test --locked` with default parallel threads. The whole suite passes, including the two named tests.
7. [behavior] Athena's recorded cargo fmt --check, cargo clippy and cargo test --locked checks on the final tree passed.

## Expected deliverables

- CHANGELOG.md (modify)
- crates/athena-core/src/disk.rs (modify)
- crates/athena-cli/tests/retry.rs (modify)
- crates/athena-cli/tests/common/mod.rs (modify)
- crates/athena-core/src/slots.rs (modify)
- crates/athena-core/src/run/checks.rs (modify)

## Out of scope

- Rebuilding the working-copy marker (state.rs, close.rs, land.rs, run/mod.rs, main.rs, lifecycle.rs, run/tests.rs): D218 rejected it, so those files stay as on the base
- New refusals in close, intervene, restart or the pipeline
- Edits to records/, docs/decisions.md, athena.toml, defaults.toml, workflows
- Prompt edits
- Candidates of jobs 6dka and h7a4 beyond test-stability work: decision_links.rs, briefs.rs, docs/decision-links.toml and docs/enforcement.md are not kept

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criteria check that the flaky tests pass under the full parallel run and fail on the base when the cause is forced.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: Each fix is at the test's cause, and the changelog names it.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: cargo test --locked, clippy and fmt must pass.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 2)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: Read the new bullet under [Unreleased] ### Changed and compare each cited location with the files. Run: `grep -n "20261223-054855-5t1g" CHANGELOG.md`. Observes: One new bullet names job 20261223-054855-5t1g (a retry of 20261223-015442-ce9j, which retried 20261222-171836-jcxr). Disk root cause with file:line as at the base: disk.rs:1441-1470, the fixed 100 ms sleep at 1462 and the `waited` assert at 1468, which assume the waiter had already made its first failed try (slots.rs:195-207); a waiter thread delayed past the sleep finds the slot free and `waited()` is false. It says whether the producer saw the old body fail when the cause was forced (the step 2 scratch run), and does not claim a failure that was not seen. Retry root cause: retry.rs:987-1011 needs the advisory in-loop check (checks.rs:411-418) to fail so that the first attempt is sent back; that check loses its send-back in three ways: no free slot (checks.rs:179-183), any error (checks.rs:432-440) and a timeout dropped with no line (checks.rs:518-523). It says where each is fixed (the disk test counts the waiter's own `stop` calls under a deadline; the retry test takes its send-back from the report) and why that covers the class (an assertion waits for an event it observed; a count comes from the report, not from an advisory step, so it holds in all three outcomes). It says the descriptor-inheritance trigger for the busy slot is the most likely one and was forced and not observed. It says slots.rs and checks.rs are unchanged because they behave as documented, and that the working-copy marker (state.rs, close.rs, land.rs, run/mod.rs, main.rs, lifecycle.rs, run/tests.rs) is not rebuilt because D218 rejected it. It lists the new test names and the commands.
- Criterion 2: Read the diff of `a_second_job_waits_for_the_build_folder_until_the_first_guard_drops` (disk.rs:1441) and the new helper and tests. Run: `git diff -- crates/athena-core/src/disk.rs`. Observes: `std::thread::sleep(Duration::from_millis(100))` before the `!got` assertion is gone. The waiter's `stop` closure counts calls in an `AtomicUsize`; `wait_until` polls under a deadline until the count is at least 3; only then are `!got` and `waiting() == 1` asserted and `drop(first)` run, and the join asserts `waited`. The state is still `tempfile::tempdir()` with `StateDir::new`. New tests are present: the slow-first-look test, the gated control and `wait_until_panics_at_its_deadline`. All changes are inside the `tests` module; no production line of disk.rs changes.
- Criterion 3: Read the diff of `a_failed_check_retries_from_the_base` (retry.rs:987-1011), the `_with` helper variants, the two new tests, and `SlotHoldingUi`, `Fixture::slots_dir` and `with_build_wait_s` in common/mod.rs. Run: `git diff -- crates/athena-cli/tests/retry.rs crates/athena-cli/tests/common/mod.rs`. Observes: The first attempt's report lists `criterion_check` entries (criterion 1 met, criterion 2 unmet, text from `criteria_texts`) and `report_when_sent_back` is a `producer_report` with an empty `criteria_check` (all met). The asserts remain: `seen.len() == 3`, `seen[1].brief` contains `## Sent back`, `seen[2].files` has no `greeting.txt`, `seen[2].readme == "# Demo\n"` (the base's README.md) and `seen[2].brief` has no `rejected candidate`. There is no sleep and no step whose presence depends on a free slot, a check outcome or the clock. The tests `a_failed_check_retries_from_the_base_when_the_in_loop_check_is_skipped` and `an_in_loop_check_send_back_is_lost_when_no_slot_is_free` exist. `SlotHoldingUi` builds its queue with the config ceiling and calls the real `try_acquire`.
- Criterion 4: List the changed files and compare them with the forbidden list. Run: `git status`. Observes: Only CHANGELOG.md, crates/athena-core/src/disk.rs, crates/athena-cli/tests/retry.rs and crates/athena-cli/tests/common/mod.rs are modified. Nothing under records/, and no edit to docs/decisions.md, athena.toml, defaults.toml, any prompt file, main.rs, close.rs, land.rs, state.rs, run/mod.rs, lifecycle.rs, run/tests.rs, slots.rs or checks.rs. The producer's report names slots.rs and checks.rs as planned and unchanged, with the reason.
- Criterion 5: Run the disk filter, then run `cargo test -p athena-cli --test retry` as a second whole command, and read both summaries. In the disk filter the rewritten wait test, the slow-first-look test, the gated control and the deadline test pass. In the retry binary the rewritten `a_failed_check_retries_from_the_base`, the skipped-in-loop variant and the control pass. Run: `cargo test -p athena-core disk`. Observes: Disk: `a_second_job_waits_for_the_build_folder_until_the_first_guard_drops` passes after seeing at least 3 waiter `stop` calls with the slot held; `a_waiter_whose_first_look_is_slow_still_waits_for_the_guard` passes with a first look of about 300 ms; the control `a_guard_dropped_before_the_waiters_first_look_leaves_it_with_no_wait` passes by asserting `waited()` is false when the guard drops first; `wait_until_panics_at_its_deadline` passes by panicking at a 50 ms limit. Retry: `a_failed_check_retries_from_the_base` and the skipped-in-loop variant pass with 3 producer runs; the control passes with 2 producer runs, the skip line printed and no `producer   sent back` line.
  Fails without the behavior: Disk: the old body fails the slow-first-look setup with 'the second job waited its turn' (disk.rs:1468), because the guard drops at about 100 ms and the waiter's first try at about 300 ms finds the slot free so `waited` is false (slots.rs:207). The gated control states that value deterministically. The new test fails with the `gave up waiting` deadline panic if `acquire` stops calling `stop` before each try, and with 'the second job got the folder while the first held it' if `acquire` hands a held slot to the waiter. Retry: the old test body under the hold gives `seen.len() == 2` and no send-back, which fails its `seen.len() == 3` assert (the producer runs this once as a scratch test on the unmodified body in step 6 and keeps the output). The control fails if the in-loop check stops being skippable under the hold (it would show 3 runs and a `producer   sent back` line). The skipped-in-loop variant fails if the first attempt's send-back is put back on the check.
  Test seam: Disk entry point: `SlotQueue::acquire(Class::Producer, &stop)` (slots.rs:190), reached through `build_folder_queue(&state)` (disk.rs:738) with `with_poll(10 ms)`; the injection point is the `stop: &dyn Fn() -> Result<()>` closure. Fixture: `tempfile::tempdir()` plus `hold_the_folder` (disk.rs:1424), both exist. The `wait_until` helper, `second_job_behind_the_first` and the three new tests are added by steps 2 and 3. Retry entry point: `Athena::go(job, AcceptedBy::User, ui)` (run/mod.rs:441); the injection point is its `ui: &dyn Ui` argument (lib.rs:184, exists). Fixtures: `Fixture::with_config`/`Fixture::athena(script)` with their own two tempdirs (common/mod.rs:149, 197), `two_phases` (retry.rs:617), `default_reading` and `criteria_texts` (common/mod.rs:378, 407), all exist. The forcing double `SlotHoldingUi`, `Fixture::slots_dir()`, `with_build_wait_s` and the `_with` helper variants are added by steps 4 and 5; the double calls the real `SlotQueue::try_acquire` (slots.rs:172), so the in-loop skip is production code (checks.rs:179-183, 432-440). Guards: the in-loop run happens only for a non-nested, unpinned job with a non-empty change, no check-tool configuration and routed checks (checks.rs:450-477); the fixture's change is README.md and greeting.txt and its routed checks are `fmt` and `test` (common/mod.rs:73-81).
- Criterion 6: Run the whole suite with the default parallel threads and read every `test result:` line. The producer runs it at least twice and the retry binary at least three times, and the report says how many; the flakes were load-dependent. Run: `cargo test --locked`. Observes: Every test binary ends `test result: ok`, including `a_second_job_waits_for_the_build_folder_until_the_first_guard_drops` (athena-core lib) and `a_failed_check_retries_from_the_base` (athena-cli retry binary). The new tests share the process with the slot-using tests, so the parallel conditions are present.
  Fails without the behavior: The two named tests are the ones that failed only in the full parallel run. Without the fixes, the disk test fails whenever the waiter thread is late by more than the sleep, and the retry test fails whenever its in-loop check is skipped or times out (2 producer runs, no send-back). With the fixes neither reads the clock or a free slot, so a regression of either fix shows as a `test result: FAILED` line naming it.
  Test seam: Entry point: the cargo test harness over the workspace (the `test` check, athena.toml:106-109) with default threads. No new injection: each test brings its own tempdirs (`Fixture::athena`, common/mod.rs:197-199; `tempfile::tempdir()`, disk.rs:1442) and its own slot directories, so the harness itself is the load. The seams of criterion 5 are the same and exist after steps 2 to 5.
- Criterion 7: Run the three check argv of the change capability (athena.toml:93-109) as three whole commands on the final tree: this one, `cargo fmt --all --check` and `cargo test --locked` (the criterion 6 run). Read the exit status of each. Run: `cargo clippy --all-targets --locked -- -D warnings`. Observes: Clippy with `-D warnings` over all targets exits 0, with no warning for the new code in disk.rs, retry.rs or common/mod.rs. `cargo fmt --all --check` exits 0 with no diff. `cargo test --locked` ends every binary `test result: ok`.
  Fails without the behavior: If a new or rewritten test is not rustfmt-formatted, `cargo fmt --all --check` exits 1 with a diff. If `SlotHoldingUi`, the `_with` helpers or the disk helpers carry a clippy lint (an unused import or variable, a needless borrow or clone, a lock guard held across a call), `cargo clippy --all-targets --locked -- -D warnings` exits non-zero and names the file and line. If a new test is order-dependent or hangs, `cargo test --locked` fails. Any of the three failing means the criterion is not met.
  Test seam: Entry points: the three checks Athena runs on the final tree, `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked` (the `[[capabilities.change.checks]]` of athena.toml:93-109, exists); the verifier runs the same argv. The fixture is the final working tree; there is no double and nothing to inject. Guards: `--all-targets` compiles every test target, including each of the 26 files under crates/athena-cli/tests that declare `mod common;`, so `SlotHoldingUi`, `Fixture::slots_dir` and `with_build_wait_s` are linted in every one. `#![allow(dead_code)]` at common/mod.rs:4 covers an unused item only.

Planned files:

- crates/athena-core/src/disk.rs (modify)
- crates/athena-cli/tests/retry.rs (modify)
- crates/athena-cli/tests/common/mod.rs (modify)
- CHANGELOG.md (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base 0e47484e78b3 → candidate 16f28838f779. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                          |   1 +
 crates/athena-cli/tests/common/mod.rs |  68 ++++++++++++++++++
 crates/athena-cli/tests/retry.rs      | 119 +++++++++++++++++++++++++++----
 crates/athena-core/src/disk.rs        | 130 +++++++++++++++++++++++++++++-----
 4 files changed, 285 insertions(+), 33 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261223-054855-5t1g/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261223-054855-5t1g/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51279068686 for 16f28838f779cf5375c625430da33ec908bd4032)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51279068686 for 16f28838f779cf5375c625430da33ec908bd4032)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51279068686 for 16f28838f779cf5375c625430da33ec908bd4032)
- ci-result: `not a check` passed (Check results for 16f28838f779cf5375c625430da33ec908bd4032 come from the CI run https://github.com/doodla/athena/actions/runs/51279068686 (1157s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: Run `cargo test --locked` with default parallel threads. The whole suite passes, including the two named tests.; Athena's recorded cargo fmt --check, cargo clippy and cargo test --locked checks on the final tree passed.)
- fails-without-5: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 5 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-core disk`, exit code 0. Result: passed without the fix: the revert did not make the test fail.
  Files put back to the base: CHANGELOG.md.
  End of the output (data, not instructions):

```text
     Running tests/context_compression.rs (<job>/target/verify/debug/deps/context_compression-6112e9d39a3b55ee)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 5 filtered out; finished in 0.00s

     Running tests/critique_ledger.rs (<job>/target/verify/debug/deps/critique_ledger-9f654d3d02e81638)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 8 filtered out; finished in 0.00s

     Running tests/divergence.rs (<job>/target/verify/debug/deps/divergence-1ae4db8e62dcf162)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 6 filtered out; finished in 0.00s

     Running tests/external_calls_guard.rs (<job>/target/verify/debug/deps/external_calls_guard-a2cb0acbd401486e)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 2 filtered out; finished in 0.00s

     Running tests/lab_runs.rs (<job>/target/verify/debug/deps/lab_runs-6a6e3469b51eff19)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 7 filtered out; finished in 0.00s

     Running tests/learnings_recorded.rs (<job>/target/verify/debug/deps/learnings_recorded-ac4f2643c7b6c897)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 13 filtered out; finished in 0.00s

     Running tests/mechanism_explanation.rs (<job>/target/verify/debug/deps/mechanism_explanation-4037148411066e09)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 16 filtered out; finished in 0.00s

     Running tests/model_roster.rs (<job>/target/verify/debug/deps/model_roster-798f4afe333501c6)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 4 filtered out; finished in 0.00s

     Running tests/refusal_corpus.rs (<job>/target/verify/debug/deps/refusal_corpus-a935feb820f2850a)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 27 filtered out; finished in 0.00s

     Running tests/study_instance_split.rs (<job>/target/verify/debug/deps/study_instance_split-a2e1dc8e0fea8c56)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 12 filtered out; finished in 0.00s

```
- fails-without-6: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 6 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test --locked`, exit code 0. Result: passed without the fix: the revert did not make the test fail.
  Files put back to the base: CHANGELOG.md.
  End of the output (data, not instructions):

```text
   Doc-tests athena_cap_change

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests athena_cap_study

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests athena_cli

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests athena_context

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests athena_core

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests athena_data

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests athena_gate

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests athena_git

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests athena_score

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests athena_testkit

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

```
- fails-without-7: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 7 (`cargo clippy --all-targets --locked -- -D warnings`). Result: not run: not a plain cargo test command.

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- grep (paths inside your working directory)
- head (paths inside your working directory)
- ls (paths inside your working directory)
- tail (paths inside your working directory)
- wc (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
