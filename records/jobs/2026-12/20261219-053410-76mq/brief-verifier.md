# Job 20261219-053410-76mq: verify "Retry: loosen Athena's numeric caps so jobs run on and can be measured"

## Request (verbatim)

> try again on 20261218-152755-bchr

## Reading (accepted by the user)

Retry of job 20261218-152755-bchr: raise the per-role USD caps, job cap, max_readings, max_rounds and ci_wait_s in athena.toml so jobs stop failing on arbitrary limits, keeping the earlier candidate's test pins and decision record. Its only failing check, the disk.rs build-folder test, did not come from the cap change. This retry checks it on the base and fixes it if it is flaky.

Assumptions:
- Goal and audience: the user, who runs Athena, wants jobs to run to completion instead of failing on arbitrary caps. Recorded duration and cost per job are then used to tune Athena later.
- Job 20261218-152755-bchr is addressed as follows. Its approach is kept: nine caps raised, check_timeout_s left at 14400, test pins added, D208 appended, CHANGELOG bullet added. Its one failing check, disk::tests::dropping_the_build_folder_removes_the_jobs_target_and_the_holder_file_before_the_slot_is_free (disk.rs:1405), is in code the job did not change and passed on the base in CI. The retry runs it alone and in the full suite, and if it is flaky it fixes the cause in crates/athena-core/src/disk.rs. The earlier minor findings are addressed in the same retry: the Budget::fits and pick_ahead reserve effect is documented in D208, and the duplicated pin helper (test_support.rs and config.rs tests) is kept in step.
- Code survey: read crates/athena-core/src/disk.rs (the failing test at lines 1390-1406, using build_folder_queue and try_acquire). The knobs are in athena.toml lines 44-56 and 222-226. The consumers are the config validation and budget-sum tests in crates/athena-data/src/config.rs, admission in crates/athena-core/src/admission.rs, and the pins in crates/athena-core/src/test_support.rs. No records or data files are added, so no record round-trip check applies.
- Consumers: crates/athena-data/src/config.rs (validation and budget-sum), crates/athena-core/src/admission.rs, crates/athena-core/src/reading.rs, crates/athena-core/src/test_support.rs, crates/athena-core/src/run/tests.rs, crates/athena-core/src/run_pin_tests.rs, crates/athena-cli/src/drain.rs (Budget::fits, pick_ahead), crates/athena-cli/tests/.
- job_usd must stay at or above the admission reserve, 20 + 50 x (30 + 30) + 100 + 50 = 3170 for the new values (from the earlier producer's report, which is an estimate). So job_usd rises about 100 times, not 10. The 10x criterion applies to the other caps.
- Raising the caps is not a new refusal rule, so no refusal-rate replay applies. It relaxes limits.
- Provenance: the call is recorded in a new appended docs/decisions.md entry. No existing entry or records/ file is edited. No docs/decision-links.toml link is needed unless the entry amends an earlier decision.

## Acceptance criteria

1. [content] git diff athena.toml shows reader_usd, producer_usd, verifier_usd, planner_usd, critic_usd, max_readings, max_rounds and ci_wait_s each at least 10 times the old values (2, 10, 5, 3, 3, 5, 5, 1500). job_usd is at least the admission reserve for the new caps. The comments say the limits are loosened so durations and costs can be observed and tuned later.
2. [content] git diff shows a new appended docs/decisions.md entry with a Provenance bullet. It says how the user can tell it worked: jobs that previously ended on a cost cap, round cap or CI-wait expiry now run on, and per-job duration and cost in records are the data for tuning. It names check_timeout_s as kept (or changed). No existing decisions entry or records/ file is edited. CHANGELOG.md has a new entry.
3. [content] No new config keys or production code paths are added. Changes outside athena.toml, CHANGELOG.md and docs/decisions.md are limited to test pins and test support (the listed test files), config.rs tests and, only if the build-folder test proves flaky, the fix in crates/athena-core/src/disk.rs.
4. [behavior] cargo test --locked passes on the final tree, recorded by Athena's test check. This covers the config budget-sum tests, the admission and drain tests with pinned caps, and disk::tests::dropping_the_build_folder_removes_the_jobs_target_and_the_holder_file_before_the_slot_is_free. The test also passes when run on its own (cargo test --locked -p athena-core --lib disk::tests).
5. [behavior] cargo clippy --all-targets --locked -- -D warnings is clean, and cargo fmt --all --check passes, on the final tree.
6. [content] If disk.rs changes, the decisions entry or CHANGELOG names the root cause of the build-folder test's failure (for example shared state or timing). The fix is in the cause, not by loosening the assertion.

## Expected deliverables

- athena.toml (modify) (a governance file: allowed because the reading lists it)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)
- crates/athena-data/src/config.rs (modify)
- crates/athena-core/src/test_support.rs (modify)
- crates/athena-core/src/run/tests.rs (modify)
- crates/athena-core/src/run_pin_tests.rs (modify)
- crates/athena-core/src/admission.rs (modify)
- crates/athena-core/src/reading.rs (modify)
- crates/athena-cli/tests/common/mod.rs (modify)
- crates/athena-cli/tests/job_plan.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- crates/athena-core/src/disk.rs (modify)

## Out of scope

- Adding new observation or analysis tooling; existing records already carry durations and costs.
- Changing config validation to support an explicit 'unlimited' value.
- Removing landing, history, secret or scope guards.
- Editing records/ or existing decision entries.
- Changing check_timeout_s, the hung-test guard (stage timeouts are already 24h).
- Changing crates/athena-cli/src/drain.rs behavior (Budget::fits and pick_ahead stay as they are; the effect is only documented).

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: A criterion states how the user will tell it worked: jobs run past the old caps, and the recorded duration and cost per job are the data.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: Criteria require cargo test, clippy and fmt to pass.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The flaky build-folder test is diagnosed and fixed at its cause if it is flaky.
- small: Prefer one focused change; size is a design choice, not a wish list. Here: Config values, test pins and the decision record only. No new keys.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 2)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: Read the diff of athena.toml against the base values 2, 10, 5, 3, 3, 5, 5, 1500 and the reserve 3170. Run: `git diff athena.toml`. Observes: reader_usd = 20.00, producer_usd = 100.00, verifier_usd = 50.00, planner_usd = 30.00, critic_usd = 30.00, max_readings = 50, max_rounds = 50, ci_wait_s = 15000, job_usd = 3200.00 (at least the reserve 20 + 50×60 + 100 + 50 = 3170). The comments above [budget] and [job_plan] say the limits are loosened so jobs run on and per-job duration and cost can be observed and tuned later. check_timeout_s = 14400 is not in the diff.
- Criterion 2: Read the diff of the decisions file and the changelog, and check that no removed lines and no records/ path appear. Run: `git diff docs/decisions.md CHANGELOG.md`. Observes: A new D210 after D209, only added lines, with a Provenance bullet that says how to tell it worked: jobs that ended on a cost cap, round cap, reading cap or CI-wait expiry now run on, and per-job duration and cost in the job and invocation records are the data for tuning. D210 names check_timeout_s kept at 14400, the Budget::fits and pick_ahead reserve effect, the verifier_usd side effect on steward, auditor, audience and pin runs, the compiled-in copy of athena.toml and that nothing reads a cap from it, and the build-folder test outcome. CHANGELOG.md has one new bullet at the top of [Unreleased].
- Criterion 3: List the changed files and read the non-test hunks. Confirm that athena-data's Config structs gain no key and that disk.rs and slots.rs are absent. Run: `git diff --stat`. Observes: Only athena.toml, CHANGELOG.md, docs/decisions.md and the listed test files appear. In config.rs, reading.rs, admission.rs and run_pin_tests.rs every hunk is inside a #[cfg(test)] module. test_support.rs gains only the pin helper and its test. Neither crates/athena-core/src/disk.rs nor crates/athena-core/src/slots.rs is listed, so the throwaway stress test was removed. No Config field is added.
- Criterion 4: Run the whole suite, then the disk tests by themselves. Run: `cargo test --locked`. Observes: All tests pass, including the config.rs budget-sum tests (shipped file at the new values, old values through the pin), the pinned-lines tests in config.rs and core test_support.rs, the reading.rs reserve tests, the admission tests, the cli drain, lifecycle, detach and job_plan tests through the pinned test_config(), and disk::tests::dropping_the_build_folder_removes_the_jobs_target_and_the_holder_file_before_the_slot_is_free. The same test passes alone with `cargo test --locked -p athena-core --lib disk::tests`.
  Fails without the behavior: Without the pins, `job_usd_below_the_reserve_is_refused_by_the_budget_check`, `every_cap_moves_the_reserve_and_the_threshold_by_exactly_that_amount`, `baseline_runs_locally_when_mains_run_stays_in_progress_to_the_bound` and `admission_refuses_a_job_short_of_the_whole_planning_reserve` fail on figures like $47.00 and 76 polls. Without the job_usd raise, `the_repository_budget_caps_cover_their_sum` and `shipped_budget_covers_the_reserve` fail in check_budget. If a pin table drifts from the nine-line literal, the exact-lines tests fail.
  Test seam: Production entry points: `Config::parse`, `Config::check_budget` and `budget_required` (config.rs:936-957) on the real athena.toml read with include_str (config.rs:967; exists); `budget_reserve` (reading.rs:129; exists); `Athena::preflight` and `admit` (exist); the cli tests' `test_config()` (tests/common/mod.rs:37; exists), which calls the pin helper. The fixture is the real athena.toml. The only double is `with_pinned_caps`, a text rewrite of the nine key lines that holds no logic under test; plan step 2 adds it to core and step 3 adds the config.rs copy. The disk test drives `BuildFolder::drop` and `SlotQueue::try_acquire` on a tempdir (exists; unchanged).
- Criterion 5: Run clippy with warnings denied, then the format check, over the final tree. Run: `cargo clippy --all-targets --locked -- -D warnings`. Observes: Clippy exits clean, including the new test-only helpers (each is called by a test, so none is dead code), and `cargo fmt --all --check` reports no differences.
  Fails without the behavior: An unused import, a helper copy no test calls, or an unformatted test hunk fails clippy -D warnings or `cargo fmt --all --check`.
  Test seam: Production entry points are cargo clippy and cargo fmt over the workspace; there is no fixture. The core helper is used by core tests (run/tests.rs, run_pin_tests.rs, admission.rs, reading.rs) and the cli tests (exists once plan steps 2-6 are done); the config.rs copy is used by the config.rs tests.
- Criterion 6: disk.rs is deliberately not changed, so the criterion's condition is not met; the demonstration checks that the test is still the immediate assertion and that D210 and the CHANGELOG state what was run, the outcome and, if the stress run reproduced it, the named cause and the proposed fix. Run: `git diff --stat`. Observes: Neither crates/athena-core/src/disk.rs nor crates/athena-core/src/slots.rs is listed, so the assertion at disk.rs:1405 is still immediate and no loosening was made. The D210 build-folder paragraph and the CHANGELOG bullet state the commands run (the test alone, the full athena-core lib suite, the throwaway stress) and either (a) the cause (a forked child holding a copy of the slot's lock, with no Drop on Slot, slots.rs:74-79) and the proposed `impl Drop for Slot` calling `File::unlock`, left for a follow-up job, or (b) that the failure was not reproduced and the cause is unconfirmed. `cargo test --locked -p athena-core --lib disk::tests` passes.

Planned files:

- athena.toml (modify)
- docs/decisions.md (modify)
- CHANGELOG.md (modify)
- crates/athena-data/src/config.rs (modify)
- crates/athena-core/src/test_support.rs (modify)
- crates/athena-core/src/run/tests.rs (modify)
- crates/athena-core/src/run_pin_tests.rs (modify)
- crates/athena-core/src/admission.rs (modify)
- crates/athena-core/src/reading.rs (modify)
- crates/athena-cli/tests/common/mod.rs (modify)
- crates/athena-cli/tests/job_plan.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base fbc32b96d9f1 → candidate 722a8584322c. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                            |   1 +
 athena.toml                             |  23 ++++---
 crates/athena-cli/tests/common/mod.rs   |   8 ++-
 crates/athena-cli/tests/drain.rs        |   4 +-
 crates/athena-cli/tests/job_plan.rs     |   5 +-
 crates/athena-core/src/admission.rs     |   8 ++-
 crates/athena-core/src/reading.rs       |  20 +++---
 crates/athena-core/src/run/tests.rs     |   4 +-
 crates/athena-core/src/run_pin_tests.rs |   4 +-
 crates/athena-core/src/test_support.rs  |  82 +++++++++++++++++++++++++
 crates/athena-data/src/config.rs        | 104 ++++++++++++++++++++++++++------
 docs/decisions.md                       |  64 ++++++++++++++++++++
 12 files changed, 281 insertions(+), 46 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261219-053410-76mq/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261219-053410-76mq/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50461757394 for 722a8584322c8902b8623efd0dbfc1e5af66aacf)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50461757394 for 722a8584322c8902b8623efd0dbfc1e5af66aacf)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50461757394 for 722a8584322c8902b8623efd0dbfc1e5af66aacf)
- ci-result: `not a check` passed (Check results for 722a8584322c8902b8623efd0dbfc1e5af66aacf come from the CI run https://github.com/doodla/athena/actions/runs/50461757394 (1139s): fmt success, clippy success, test success.)
- producer-report-gaps: `not a check` passed (the producer's report was still incomplete after its send-back, so these were not confirmed by it; judge them yourself from the candidate and the recorded check results: check test failed before the verifier: `cargo test --locked` (exit code 101))
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: cargo clippy --all-targets --locked -- -D warnings is clean, and cargo fmt --all --check passes, on the final tree.)
- fails-without-4: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 4 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test --locked`, exit code 101. Result: the named test command failed without the fix (exit 101).
  Files put back to the base: CHANGELOG.md, athena.toml, docs/decisions.md.
  End of the output (data, not instructions):

```text
test a_wait_past_the_limit_exits_75_and_never_starts_cargo ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.02s

     Running tests/status_build_measurement.rs (<job>/target/verify/debug/deps/status_build_measurement-5e991d8752d6b461)

running 2 tests
test status_prints_the_improvement_cycle_line_for_both_outcomes ... ok
test status_prints_the_latest_build_measurement_line ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.08s

     Running tests/status_durations.rs (<job>/target/verify/debug/deps/status_durations-49877b6766c577d0)

running 1 test
test status_prints_the_check_durations_line ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.09s

     Running tests/status_role_need.rs (<job>/target/verify/debug/deps/status_role_need-4cccff3f93428352)

running 1 test
test status_prints_the_role_need_line_only_when_a_role_is_a_retire_candidate ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.14s

     Running tests/status_snapshot.rs (<job>/target/verify/debug/deps/status_snapshot-ab65cfb414962564)

running 2 tests
test status_snapshot_names_a_missing_directory_and_refuses_a_job_argument ... ok
test status_snapshot_reads_records_and_history_from_the_snapshot_with_no_records_in_the_current_directory ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 5.64s

     Running tests/steward.rs (<job>/target/verify/debug/deps/steward-c6098437e36153d5)

running 12 tests
test a_missing_token_reaches_the_owner_with_its_brief_and_a_plain_gap_does_not ... ok
test a_plain_github_blind_spot_recorded_first_does_not_hide_a_later_token_need ... ok
…
running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests athena_score

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests athena_testkit

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: 3 targets failed:
    `-p athena-cli --test mirrors`
    `-p athena-core --lib`
    `-p athena-data --lib`
```
- fails-without-5: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 5 (`cargo clippy --all-targets --locked -- -D warnings`). Result: not run: not a plain cargo test command.

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
