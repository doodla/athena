# Job 20261221-190619-k3s4: verify "Brief producers to isolate shared process or machine state in tests"

## Request (verbatim)

> Priority: high
> 
> Fix the root cause of a repeated failure: The new marker is process-wide or machine-wide state: a working-copy marker that landing and rebuild
> 
> The same cause has produced failures in more than one job. Find the cause where it originates and fix it there, so the whole class is prevented; do not work around one instance.
> 
> First ask what information the failing stage lacked, and change the code so that information is given to it: in its brief, in the system facts it is shown, or in the inputs its reader receives. Prefer this over any rule that refuses work.
> 
> A refusal rule is allowed only when giving the stage that information cannot prevent the failure. A request that adds one must state the expected share of past accepted readings the rule would refuse.
> 
> Failure class: new-test-shares-global-state-order-dependent-fails-in-parallel-run (20261215-163839-r3hz)
> Cause: The new marker is process-wide or machine-wide state: a working-copy marker that landing and rebuild sections also take. Tests for it were written without isolating that state per test, for example with a per-test state directory or a seria...
> Seen 2 time(s) in 2 jobs. The introspections that record it:
> Introspection 20261215-163825-b9hg (job 20261109-054532-zryy); prevention it proposed: Add a code check that runs the tests a job adds or changes, together with the full suite, several times in parallel and in shuffled order, before the verifier runs. Report any test that fails only in the combined run. Tell the producer in i...
> Introspection 20261221-190557-z8f1 (job 20261217-223501-6dka); prevention it proposed: Two protections together would prevent the whole class. First, the producer must run the full `cargo test --locked` in the foreground, or a tracked run, and read its output. It may report a test-based criterion met only from output it has s...
> 
> Acceptance:
> - The root cause is named in the change description and fixed where it originates, not at one instance
> - A test fails without the change and passes with it, for the cause and not only for one job
> - fmt, clippy and test pass
> 
> Files: crates/

## Reading (accepted by the user)

Root cause: the producer brief says nothing about tests that touch process-wide or machine-wide state (lock files, flock, env vars, cwd, fds inherited by child processes), so jobs 20261109-054532-zryy and 20261217-223501-6dka ended with order-dependent or flaky tests that pass alone and fail in the parallel suite. Fix by giving the producer that information: add a brief section in crates/athena-context/src/briefs.rs, next to existing_tests_section, with a test that fails without it. No refusal rule is added.

Assumptions:
- Code survey: I read crates/athena-context/src/briefs.rs (producer_brief at line 734, existing_tests_section at line 844, called at line 765). I grepped crates/athena-core/src/state.rs and land.rs. The working-copy marker (hold_working_copy and related) is absent on the base, and so are `mentioning` and MENTION_CAP, so neither earlier candidate is on the base. This is a prompt-text change, with no record or data file added.
- Existing code: crates/athena-context/src/briefs.rs (existing_tests_section) is extended with a sibling section. The reading reuses its pattern and call site.
- Goal and audience: producers writing tests, and the verifier who judges them. The information the failing stage lacked was that a test sharing global state passes alone but fails in the parallel suite.
- The brief goes to the producer only, which is an enabled role. Reader prompt budget is full, so no reader or contract prompt file is touched. The text lives in briefs.rs, outside the prompt-file token budgets.
- The request's 'Files: crates/' is read as allowing only crates/athena-context/src/briefs.rs, plus the default CHANGELOG.md.

## Acceptance criteria

1. [content] crates/athena-context/src/briefs.rs gains a producer-brief section, called from producer_brief_with_evidence next to existing_tests_section. It tells the producer that a test touching process-wide or machine-wide state (lock files, flock, environment variables, current directory, file descriptors inherited by child processes) must isolate that state per test or be serialized or polled. It also tells the producer to run the full crate's tests in parallel and read the output. The root cause is named in the CHANGELOG.md entry.
2. [behavior] A new unit test in briefs.rs asserts that the rendered producer brief contains the shared-state guidance. It fails on the base tree, where the guidance is absent, and passes with the change. Run `cargo test -p athena-context producer_brief`.
3. [content] The change adds no refusal or gate rule. It adds information to the producer brief only, so the refused-reading share is 0%. Job 20261109-054532-zryy: its guard candidate (state.rs, land.rs, close.rs, run/mod.rs, run/tests.rs, main.rs, lifecycle.rs) is dropped and not redone. Its findings are addressed at the cause by the brief guidance. Job 20261217-223501-6dka: its decision-links candidate is dropped and not redone. Its flaky disk.rs failure is unrelated.
4. [behavior] cargo fmt --check, cargo clippy and cargo test pass, per Athena's recorded checks on the final tree.
5. [content] CHANGELOG.md has an entry for the change.

## Expected deliverables

- crates/athena-context/src/briefs.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)

## Out of scope

- Implementing the working-copy marker or guard from job 20261109-054532-zryy (CHANGELOG.md, state.rs, land.rs, close.rs, run/mod.rs, run/tests.rs, main.rs and lifecycle.rs of that candidate are dropped)
- The decision-links changes of job 20261217-223501-6dka (decision_links.rs, checks.rs, run/tests.rs, docs/decision-links.toml, docs/enforcement.md of that candidate are dropped)
- Any new refusal rule or check that runs tests in shuffled parallel order
- Fixing the flaky disk.rs test
- Edits to existing entries of docs/decisions.md, records/, athena.toml, defaults.toml, workflows

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: A criterion checks the brief text through a test that fails on the base.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: fmt, clippy and test are a criterion.
- mechanism: Rules that matter are enforced by mechanism, or explicitly marked prose-only. Here: A brief unit test enforces the guidance. The rule is information only.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 1)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: Run the new unit test. It renders the producer brief three ways with the real `producer_brief` and `producer_brief_with_evidence`: plain, retry (`retry.retry_from = Some(seed())`) and `Some("/tmp/ev")`. In each it cuts the section under `## Tests that touch shared process or machine state` and asserts that it names lock files, `flock`, environment variables, the current directory and file descriptors, says to isolate per test, serialize or poll, says to run `cargo test -p <crate>` in parallel and read the output, and does not name `cargo test --locked`. Then Grep CHANGELOG.md for the new bullet that names the root cause. Run: `cargo test -p athena-context producer_brief`. Observes: The test is listed `ok`. The CHANGELOG.md bullet under `## [Unreleased]` / `### Changed` states the cause: the producer brief never told the producer that tests touching process-wide or machine-wide state must be isolated, serialized or polled, and must be run in the parallel run of their crate.
  Fails without the behavior: Without `shared_state_tests_section` and its call after briefs.rs:765, the brief has no such heading, and the `.expect` on the heading panics.
  Test seam: Production entry points `producer_brief` (briefs.rs:734) and `producer_brief_with_evidence` (briefs.rs:740). Fixtures: the existing test helpers `producer_inputs(None)` and `seed()` used at briefs.rs:4736-4740; they are passed as arguments. Nothing is a double: the real brief text is rendered and read. The seam exists (read at briefs.rs:4735-4763); the section function and its call are added by plan steps 1 and 2, and the test by step 3.
- Criterion 2: Run the command on the final tree and see the new test `producer_brief_tells_the_producer_to_isolate_or_serialize_tests_that_touch_shared_state` among those passing, beside the existing `producer_brief_tells_the_producer_to_run_existing_tests_that_read_its_output`. To see the failure, remove the one call line after briefs.rs:765 (or read the base tree, where the heading is absent) and rerun. Run: `cargo test -p athena-context producer_brief`. Observes: The new test is listed `ok` and the other producer_brief tests still pass. On the base tree, or with the call line removed, the new test fails at `.expect("the producer brief has the shared-state section")`.
  Fails without the behavior: On the base tree the heading `## Tests that touch shared process or machine state` is absent, so `.find(...).expect(...)` panics and the test fails. It passes only once the section exists and is called from producer_brief_with_evidence.
  Test seam: Entry point `producer_brief_with_evidence` (briefs.rs:740), through `producer_brief` for the plain and retry cases. Fixtures `producer_inputs(None)` and `seed()` exist today (briefs.rs:4736-4740). Injection is by argument: the retry variant sets `retry.retry_from = Some(seed())` and the evidence variant passes `Some("/tmp/ev")`. The section function and call are added by plan steps 1 and 2; the test by step 3.
- Criterion 3: Read the diff of briefs.rs, CHANGELOG.md and docs/decisions.md. The only code edits are one section builder, its one call and one test. No file under crates/athena-core/src/reading*, admission.rs, any gate, check or config is touched. Read that the CHANGELOG.md bullet and D218 state that no refusal rule or check is added, that the share of past accepted readings newly refused is 0%, and that both earlier candidates are dropped and not redone. Run: `git diff`. Observes: The diff holds no refusal rule or check. The text records the 0% share, and the drop of the guard of job 20261109-054532-zryy and of the decision links and flaky disk.rs test of job 20261217-223501-6dka.
- Criterion 4: Run Athena's three recorded checks on the final tree, in this order: `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`. The fixture is the repository working tree itself, so nothing is a double. Besides the new test, the full suite runs the checks that guard this change: the policy scan (xtask/tests/policy.rs:1018, 88-113), the producer-brief banned-words test (xtask/tests/policy.rs:376), the mirror checks (Rule::DecisionEntries, Rule::AppendOnly) and the tests that read the stored brief (crates/athena-core/src/run/tests.rs:1155, crates/athena-cli/tests/lifecycle.rs:790 and 837). They look for specific pieces, not the whole brief or its length. Run: `cargo test --locked`. Observes: All three commands exit 0. The new test, the policy and mirror tests, and the stored-brief tests pass with the longer brief.
  Fails without the behavior: With the call after briefs.rs:765 removed but the new test kept, `cargo test --locked` exits non-zero when `producer_brief_tells_the_producer_to_isolate_or_serialize_tests_that_touch_shared_state` panics at its heading `.expect`. A D218 with the wrong id or no Provenance bullet fails the mirror test (decision_log_problems, mirrors.rs:354-402). A banned word in the new text fails the boundary scan. `cargo fmt --all --check` exits non-zero if the new function or test is not rustfmt-formatted. `cargo clippy ... -D warnings` exits non-zero on a new lint, for example useless_format if the section used `format!` with no arguments.
  Test seam: Entry points are the three cargo commands that Athena's checks run (the commands listed under 'Checks Athena will run'), which the verifier may run directly. Fixture: the repository working tree with this change applied, injected by running from its root. The seam exists today (the cargo commands and the xtask, athena-core and athena-cli test targets that read briefs.rs, docs/decisions.md and the stored brief were read). The new test and section that the full suite exercises are added by plan steps 1 to 5.
- Criterion 5: Read the diff of CHANGELOG.md and docs/decisions.md. Run: `git diff`. Observes: One new bullet is first under `## [Unreleased]` / `### Changed`. It names the root cause, the function names, the test and the 0% share. docs/decisions.md ends with `## D218 ·`, after D217, with a Provenance bullet, and the lines up to the end of D217 (line 7097) are unchanged.

Planned files:

- crates/athena-context/src/briefs.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base ed488a557411 → candidate 0496de309f8e. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                        |  1 +
 crates/athena-context/src/briefs.rs | 57 +++++++++++++++++++++++++++++++++++++
 docs/decisions.md                   | 25 ++++++++++++++++
 3 files changed, 83 insertions(+)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261221-190619-k3s4/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261221-190619-k3s4/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50920613079 for 0496de309f8e0f838d7e224561c3dbb13e5f919a)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50920613079 for 0496de309f8e0f838d7e224561c3dbb13e5f919a)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50920613079 for 0496de309f8e0f838d7e224561c3dbb13e5f919a)
- ci-result: `not a check` passed (Check results for 0496de309f8e0f838d7e224561c3dbb13e5f919a come from the CI run https://github.com/doodla/athena/actions/runs/50920613079 (1242s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: cargo fmt --check, cargo clippy and cargo test pass, per Athena's recorded checks on the final tree.)
- fails-without-1: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 1, 2 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-context producer_brief`, exit code 101. Result: the named test command failed without the fix (exit 101).
  Files put back to the base: CHANGELOG.md, crates/athena-context/src/briefs.rs, docs/decisions.md.
  End of the output (data, not instructions):

```text
   Compiling libc v0.2.190
   Compiling getrandom v0.3.4
   Compiling athena-data v0.1.0 (<job>/revert/crates/athena-data)
   Compiling athena-context v0.1.0 (<job>/revert/crates/athena-context)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 18.30s
     Running unittests src/lib.rs (<job>/target/verify/debug/deps/athena_context-6da838b4f8c2a29c)

running 24 tests
test briefs::tests::producer_brief_asks_for_a_no_change_outcome_when_the_tree_is_unchanged ... ok
test briefs::tests::an_unseeded_producer_brief_is_a_base_snapshot_without_a_retry_section ... ok
test briefs::tests::a_seeded_producer_brief_carries_the_findings_and_says_the_work_starts_from_the_candidate ... ok
test briefs::tests::producer_brief_has_no_time_budget_section ... ok
test briefs::tests::producer_brief_tells_the_producer_the_replay_is_checked_while_it_works ... ok
test briefs::tests::producer_brief_requires_checkable_evidence_in_the_snapshot ... ok
test briefs::tests::producer_brief_tells_how_to_leave_a_criterion_to_athenas_checks ... ok
test briefs::tests::producer_brief_says_how_the_verifier_checks_each_criterion ... ok
test briefs::tests::producer_brief_without_criteria_has_no_verifier_checks_section ... ok
test briefs::tests::producer_brief_tells_the_producer_to_run_existing_tests_that_read_its_output ... ok
test briefs::tests::producer_brief_tells_the_producer_to_isolate_or_serialize_tests_that_touch_shared_state ... FAILED
test briefs::tests::producer_briefs_carry_no_predictions ... ok
test briefs::tests::producer_briefs_list_every_criterion_to_copy_and_ask_for_one_entry_each ... ok
test briefs::tests::producer_briefs_carry_the_pin_with_the_exemption_when_set ... ok
test briefs::tests::producer_briefs_list_classes_seen_in_three_jobs_and_leave_out_two ... ok
test briefs::tests::producer_briefs_list_the_boundary_words_before_the_checks ... ok
test briefs::tests::producer_briefs_say_athena_runs_the_checks_before_the_verifier ... ok
test briefs::tests::producer_briefs_say_how_athena_judges_the_real_records_run_and_ask_for_no_output_change ... ok
test briefs::tests::producer_briefs_say_what_the_verifier_can_see ... ok
test briefs::tests::producer_briefs_tell_the_producer_to_run_the_boundary_scan ... ok
test briefs::tests::producer_briefs_tell_the_producer_to_run_the_mirror_check ... ok
test briefs::tests::the_producer_brief_names_the_evidence_snapshot_and_says_the_working_copy_has_no_records ... ok
test briefs::tests::producer_briefs_without_a_pin_have_no_pin_section ... ok
test briefs::tests::the_producer_brief_carries_the_recorded_shape_of_each_cited_job ... ok

failures:

---- briefs::tests::producer_brief_tells_the_producer_to_isolate_or_serialize_tests_that_touch_shared_state stdout ----

thread 'briefs::tests::producer_brief_tells_the_producer_to_isolate_or_serialize_tests_that_touch_shared_state' (5005) panicked at crates/athena-context/src/briefs.rs:4776:18:
the producer brief has the shared-state section
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    briefs::tests::producer_brief_tells_the_producer_to_isolate_or_serialize_tests_that_touch_shared_state

test result: FAILED. 23 passed; 1 failed; 0 ignored; 0 measured; 160 filtered out; finished in 0.01s

error: test failed, to rerun pass `-p athena-context --lib`
error: 1 target failed:
    `-p athena-context --lib`
```
- fails-without-4: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 4 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test --locked`, exit code 101. Result: the named test command failed without the fix (exit 101).
  Files put back to the base: CHANGELOG.md, crates/athena-context/src/briefs.rs, docs/decisions.md.
  End of the output (data, not instructions):

```text
test a_wait_past_the_limit_exits_75_and_never_starts_cargo ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.02s

     Running tests/status_build_measurement.rs (<job>/target/verify/debug/deps/status_build_measurement-5e991d8752d6b461)

running 3 tests
test status_prints_the_later_similar_task_line_from_the_view ... ok
test status_prints_the_improvement_cycle_line_for_both_outcomes ... ok
test status_prints_the_latest_build_measurement_line ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.11s

     Running tests/status_durations.rs (<job>/target/verify/debug/deps/status_durations-49877b6766c577d0)

running 1 test
test status_prints_the_check_durations_line ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.16s

     Running tests/status_role_need.rs (<job>/target/verify/debug/deps/status_role_need-4cccff3f93428352)

running 1 test
test status_prints_the_role_need_line_only_when_a_role_is_a_retire_candidate ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.22s

     Running tests/status_snapshot.rs (<job>/target/verify/debug/deps/status_snapshot-ab65cfb414962564)

running 2 tests
test status_snapshot_names_a_missing_directory_and_refuses_a_job_argument ... ok
test status_snapshot_reads_records_and_history_from_the_snapshot_with_no_records_in_the_current_directory ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 9.61s

     Running tests/steward.rs (<job>/target/verify/debug/deps/steward-c6098437e36153d5)

running 12 tests
test a_missing_token_reaches_the_owner_with_its_brief_and_a_plain_gap_does_not ... ok
…

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests athena_score

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests athena_testkit

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: 2 targets failed:
    `-p athena-cli --test mirrors`
    `-p athena-context --lib`
```

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
