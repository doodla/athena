# Job 20261218-152755-bchr: verify "Raise Athena's cost and wait caps so limits stop failing jobs"

## Request (verbatim)

> I think let's remove all sorts of arbitrary limits and just observe how long things take and then use the data to improve Athena because I see that all these stupid limits are failing way too many jobs. Let's keep progress in mind and let things run and then we will analyze why they ran that long and make things faster on the backend, right? That's what the other agents and roles are for

## Reading (accepted by the user)

Reading: the user wants Athena's arbitrary limits (per-role USD caps, job cap, planning rounds, reading count, CI wait, check timeout) relaxed so jobs run to completion, and wants durations/costs observed for later tuning. Stage timeouts are already 24h, so the live limits that can still fail jobs are the USD caps and similar numeric bounds in athena.toml; I raise them to very high values.

Assumptions:
- Goal and audience: Sri, who judges whether jobs stop failing on caps; later analysis roles use the recorded durations and costs. Records already hold durations and costs, so no new observation code is added.
- Code survey: crates/athena-data/src/config.rs validates budget caps as positive finite numbers (reader_usd at line 755, max_readings and max_rounds nonzero at lines 764 and 801) and has no 'unlimited' value; crates/athena-core/src/run/mod.rs and run/checks.rs read check_timeout_s and ci_wait_s from config; crates/athena-agent/src/claude.rs:131 passes --max-budget-usd. So 'no limit' is expressed as very large values, not a code change.
- Existing code: the change reuses the [budget] and [job_plan] keys in athena.toml and the validation in crates/athena-data/src/config.rs unchanged; no new keys.
- Field meaning: reader_usd, producer_usd, verifier_usd, job_usd, planner_usd, critic_usd are documented in athena.toml as per-role spend caps; max_readings and max_rounds as attempt counts; ci_wait_s as the CI wait before local checks (athena.toml:54-56, live values 2, 10, 5, 50, 3, 3, 5, 5, 1500). The meaning is unchanged, only the values rise.
- Term ladder: 'limits' means the numeric caps in athena.toml [budget] and [job_plan] (USD caps, max_readings, max_rounds, ci_wait_s, check_timeout_s). The 24h stage timeouts are already effectively unbounded and stay. The Bash timeouts (bash_*_timeout_ms) are also left alone.
- Consumers: crates/athena-data/src/config.rs (parse and validate), crates/athena-core/src/run/mod.rs, crates/athena-core/src/run/checks.rs, crates/athena-core/src/run/planning.rs, crates/athena-agent/src/claude.rs. Config tests in config.rs assert the sum relation job_usd vs. role caps; the new values must keep those invariants and keep cargo test passing, with any test that pins old live values updated.
- Environment: none; local repository files only, no CI, push or PR reach.
- Assumed that the landing guards (history check, gitleaks, scope guard) and the thrash-stop default are not 'arbitrary limits' and stay; the user may want them reviewed separately.

## Acceptance criteria

1. [content] athena.toml [budget] and [job_plan] diff shows reader_usd, producer_usd, verifier_usd, job_usd, planner_usd, critic_usd, max_readings, max_rounds and ci_wait_s raised to values at least 10 times the old ones (git diff athena.toml), and the comments explain that limits are loosened so durations and costs can be observed and tuned later.
2. [content] No new keys or code paths are added: git diff shows only athena.toml, CHANGELOG.md and an appended docs/decisions.md entry with a Provenance bullet recording the call; no existing decisions entry or records/ file is edited.
3. [behavior] The config still loads and validates with the new values: cargo test --locked passes (including the config budget-sum tests in crates/athena-data/src/config.rs and any test reading athena.toml), run as the recorded check on the final tree.
4. [behavior] cargo clippy --all-targets --locked -- -D warnings is clean and cargo fmt --all --check passes.
5. [content] The decisions entry states how the user will tell it worked: jobs that previously ended on a cost cap, round cap or CI-wait expiry now run on, and the recorded duration and cost per job are the data for later tuning; the higher caps are intended and the entry names the check_timeout_s hung-test guard as kept or changed explicitly.

## Expected deliverables

- athena.toml (modify) (a governance file: allowed because the reading lists it)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)
- crates/athena-data/src/config.rs (modify)

## Out of scope

- Adding new observation or analysis tooling; existing records already carry durations and costs.
- Changing config validation to support an explicit 'unlimited' value.
- Removing landing, history, secret or scope guards.
- Editing records/ or existing decision entries.

## User defaults that apply

- lazy-requests: Requests are short; recover hidden requirements from the repository before asking. Here: Found from athena.toml and config.rs that stage timeouts are already 24h, so the remaining failing limits are the USD and count caps.
- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criteria check that config loads with the new values and that the caps are raised, not just that files changed.
- mechanism: Rules that matter are enforced by mechanism, or explicitly marked prose-only. Here: Validation in config.rs keeps enforcing positive caps; the tests guard the budget-sum invariants.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 2)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: Read the athena.toml diff against the base commit. Compare each of the nine value lines with its old value and read each added comment. Run: `git diff -- athena.toml`. Observes: Nine value lines changed: reader_usd 2.00 to 20.00, producer_usd 10.00 to 100.00, verifier_usd 5.00 to 50.00, job_usd 50.00 to 5000.00, max_readings 5 to 50, ci_wait_s 1500 to 15000, planner_usd 3.00 to 30.00, critic_usd 3.00 to 30.00, max_rounds 5 to 50; each at least 10 times the old value. check_timeout_s stays 14400 and the 24-hour stage timeouts are unchanged. New comments say the limits are loosened so durations and costs can be observed and tuned later, that the job cap covers the 3170 reserve, and that the check limit is kept as the hung-test guard. The comments hold no table-header text for the planning table, no name of the CI wait key and no cap key followed by ' = ' (config.rs:1707-1712 and job_plan.rs:1335 search the raw text).
- Criterion 2: Read the diff stat, then `git diff -U0 -- athena.toml` for the key set and the head of the decisions diff for the append. Run: `git diff --stat`. Observes: athena.toml: only value and comment lines, no key added or removed. CHANGELOG.md: one added bullet. docs/decisions.md: lines added only at the end (D208 with a Provenance bullet), none changed above it. Nothing under records/. The other files in the stat are test-only: config.rs tests, core test_support.rs and the core and cli test fixtures (run/tests.rs, run_pin_tests.rs, admission.rs, reading.rs, cli tests common/mod.rs, job_plan.rs, drain.rs), each needed for criterion 3. No config field, key or production function is added. config.rs is itself in the brief's expected deliverables, so the criterion cannot be read as only three files; the user is asked.
- Criterion 3: Run the whole suite on the final tree. Focused looks first: `cargo test --locked -p athena-data the_repository_caps_are_loosened_and_cover_their_reserve`, `cargo test --locked -p athena-core reading::tests::shipped_budget_covers_the_reserve` and `cargo test --locked -p athena-cli --test drain the_live_caps_start_one_job_at_any_budget`. Run: `cargo test --locked`. Observes: All tests pass. The new config.rs test parses the live athena.toml (`REPO_CONFIG`, config.rs:967, unpinned) with `Config::parse` (config.rs:663) and checks every cap is at least its design value, check_timeout_s is 14400, job_usd is at least `budget_required()` (3170) and `check_budget()` is Ok (config.rs:948). The new drain test builds `Caps` from the same three fields as `RealSteps::caps` (drain.rs:5249-5256) and asserts the real `Budget::room`: Fits for one job at Budget::new(0.01), Wait at 2 x (read + run) - 1 with one job held, Fits at 2 x (read + run). Pinned fixtures keep their old arithmetic ($21.50 and $1.50 short in run_pin_tests, 47.0 in reading.rs). athena-data/tests/repo_config.rs, the mirrors test and the xtask policy tests read the new file unchanged.
  Fails without the behavior: Without the pins and literal edits, run_pin_tests `when_the_budget_runs_out_before_the_rerun_the_reason_reports_the_budget` fails: its replace of 'job_usd = 50.00' (run_pin_tests.rs:974) matches nothing, so the tight budget is never set. Admission `a_job_usd_below_the_stage_caps_is_a_configuration_violation` fails its assert_ne (admission.rs:2020). reading `shipped_budget_covers_the_reserve` fails (3170, not 47.0; reading.rs:2133). The config.rs budget tests fail on the old numbers. Without the new athena.toml values, `the_repository_caps_are_loosened_and_cover_their_reserve` fails on the first assert. Without the idle clause in `Budget::fits` (drain.rs:449), the new drain test fails at Budget::new(0.01).
  Test seam: Production entry points: `Config::parse` and `Config::check_budget` (exist, config.rs:663 and 948) and `Budget::room` and `Budget::hold` in crates/athena-cli/src/drain.rs (exist, lines 455 and 470, reached through the public `athena_cli::drain` module). The fixture is the real athena.toml by `include_str!` (exists: config.rs:967, tests/drain.rs:1437 already does it). The pin is `with_design_caps`, added in plan step 2 (core test_support.rs) with a private copy in config.rs tests (step 3); it only rewrites the nine cap values before parsing, and the parse and reserve logic under test stay real. The new drain test is added in step 7 and uses no fake: real `Budget`, real parsed config.
- Criterion 4: Run clippy, then `cargo fmt --all --check`, on the final tree. Run: `cargo clippy --all-targets --locked -- -D warnings`. Observes: Both finish with no warning and no formatting diff. `with_design_caps` is a pub function in a pub module compiled for tests and the test-support feature (lib.rs:164-165), so it raises no dead-code warning; the private `design_caps` in config.rs is used by tests only and sits inside the cfg(test) module; `--all-targets` builds the cli test crates, where common/mod.rs already has `#![allow(dead_code)]`.
  Fails without the behavior: Without the formatting and lint fixes in the new test code (unused import, needless borrow, long line, unused helper), `cargo fmt --all --check` or clippy fails; both are the recorded checks (athena.toml:93-102) run on the final tree.
  Test seam: The recorded fmt and clippy checks (athena.toml:93-102). They read only the source tree, and nothing is injected; the seam exists.
- Criterion 5: Read the added D208 entry and the CHANGELOG bullet. Run: `git diff -- docs/decisions.md CHANGELOG.md`. Observes: D208 has Status, Case, Decision, Alternatives, Tradeoff, Reversal cost and a `- **Provenance:**` bullet labelled stated (the user's request, job 20261218-152755-bchr). It says: (a) how Sri tells it worked: jobs that used to end on a cost cap, the round cap or a CI-wait expiry now run on, and the recorded duration and cost per job (invocation and job records) are the data for later tuning; (b) the higher caps are intended, and job_usd is 5000 because the reserve is 3170; (c) check_timeout_s stays 14400 as the hung-test guard, named as kept; (d) the untouched bounds (24-hour stage timeouts, bash timeouts, scope-guard thresholds, landing guards); (e) a drain needs --budget of at least 2 x (20 + 5000) = 10040 for two jobs at once, and below that the second waits, a single job still starts, and one job or reading may overshoot a small --budget; (f) the CI wait only delays local checks; (g) the roles outside jobs now cap at 50 (verifier_usd calls: steward, Hestia, auditor, audience, source check) and 20 (introspection reader), two jobs at once can cost up to 2 x 5000. The CHANGELOG bullet repeats the limits and lists the tests.

Planned files:

- athena.toml (modify)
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

## Replay of accepted readings

no replay: a check failed

## The change

Base 6b1a64d3b8c4 → candidate c2e989e3fda0. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                            |  1 +
 athena.toml                             | 31 +++++++-----
 crates/athena-cli/tests/common/mod.rs   |  5 +-
 crates/athena-cli/tests/drain.rs        | 25 +++++++++
 crates/athena-cli/tests/job_plan.rs     |  3 +-
 crates/athena-core/src/admission.rs     |  6 ++-
 crates/athena-core/src/reading.rs       |  5 +-
 crates/athena-core/src/run/tests.rs     |  3 +-
 crates/athena-core/src/run_pin_tests.rs |  3 +-
 crates/athena-core/src/test_support.rs  | 80 +++++++++++++++++++++++++++++
 crates/athena-data/src/config.rs        | 90 ++++++++++++++++++++++++++++-----
 docs/decisions.md                       | 15 ++++++
 12 files changed, 234 insertions(+), 33 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261218-152755-bchr/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261218-152755-bchr/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed
- test: `cargo test --locked` failed (ran with --no-fail-fast added to the configured command; Athena's note on this failure: Failing check test cites paths: the job did not change: crates/athena-core/src/disk.rs, crates/athena-core/tests/automation_register.rs, crates/athena-core/tests/buy_first.rs, crates/athena-core/tests/comparison.rs, crates/athena-core/tests/context_compression.rs, crates/athena-core/tests/divergence.rs, crates/athena-core/tests/external_calls_guard.rs, crates/athena-core/tests/lab_runs.rs, crates/athena-core/tests/learnings_recorded.rs, crates/athena-core/tests/mechanism_explanation.rs. The same check passed on the base commit (read from https://github.com/doodla/athena/actions/runs/50359609645). The check ran on the candidate commit, which is the base commit plus the job's change. A path in a failing check's output is where a test panicked or a file its message names; it does not show what caused the failure. The check still fails the verdict; judge each criterion from the diff and your own runs.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: The config still loads and validates with the new values: cargo test --locked passes (including the config budget-sum tests in crates/athena-data/src/config.rs and any test reading athena.toml), run as the recorded check on the final tree.; cargo clippy --all-targets --locked -- -D warnings is clean and cargo fmt --all --check passes.)
- fails-without-3: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 3 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test --locked`, exit code 101. Result: the named test command failed without the fix (exit 101).
  Files put back to the base: CHANGELOG.md, athena.toml, docs/decisions.md.
  End of the output (data, not instructions):

```text
test derive_writes_evidence_labels_with_their_basis_once_and_scores_them ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.61s

     Running tests/lifecycle.rs (<job>/target/verify/debug/deps/lifecycle-020e3aae4b5f6d1c)

running 80 tests
test a_behavior_criterion_citing_a_command_that_never_ran_is_unmet ... ok
test a_blocked_job_keeps_its_directory_until_it_is_closed_and_closing_reports_the_exact_space ... ok
test a_candidate_lands_over_a_records_only_interleave ... ok
test a_blocked_job_will_not_retry_on_another_branch ... ok
test a_candidate_that_deletes_a_check_still_has_it_run ... ok
test a_candidate_that_marks_a_path_excluded_is_refused ... ok
test a_candidate_with_a_generated_token_does_not_land ... ok
test a_cargo_config_runner_in_the_candidate_is_set_aside_for_the_checks ... ok
test a_close_that_fails_to_commit_keeps_the_job_directory_and_claims_nothing ... ok
test a_criterion_missing_from_the_report_counts_as_unmet ... ok
test a_correction_rereads_and_records_an_intervention ... ok
test a_criterion_still_unmet_after_the_send_back_reaches_the_verifier_flagged ... ok
test a_check_already_failing_on_the_base_does_not_reject_a_job_that_leaves_it_failing ... ok
test a_criterion_still_unmet_after_the_send_back_with_no_change_fails_the_job ... ok
test a_directory_that_cannot_be_removed_gives_a_warning_naming_it_and_the_close_still_succeeds ... ok
test a_detached_head_at_landing_is_refused_naming_the_head_and_the_branch ... ok
test a_failed_job_deletes_its_build_cache_and_reports_the_space ... ok
test a_criterion_unmet_before_verification_goes_back_to_the_producer_not_the_verifier ... ok
test a_failing_check_still_runs_the_verifier_and_every_criterion_is_judged ... ok
test a_governance_change_must_be_a_listed_deliverable_named_in_a_criterion ... ok
test a_fake_driver_go_runs_only_the_reader_producer_and_verifier ... ok
test a_job_finished_on_a_branch_without_its_records_changes_nothing ... ok
test a_job_finished_on_a_branch_with_its_records_goes_stale ... ok
test a_job_over_budget_is_refused_before_its_next_invocation ... ok
test a_governed_change_on_the_branch_makes_the_job_stale ... ok
test a_hand_written_verification_does_not_make_a_landing ... ok
test a_job_lands_when_head_is_on_the_dispatch_branch ... ok
test a_killed_invocation_is_recorded_with_bounds ... ok
test a_legacy_other_record_starting_mistake_colon_is_counted_in_status_and_audit_and_not_rewritten ... ok
test a_landed_job_deletes_its_build_cache_and_reports_the_space ... ok
test a_killed_producer_keeps_nothing_and_a_job_in_time_leaves_no_note ... ok
test a_plan_that_finds_the_problem_gone_lists_no_file_and_ends_at_the_critic ... ok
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
    `-p athena-cli --test drain`
    `-p athena-cli --test mirrors`
```
- fails-without-4: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 4 (`cargo clippy --all-targets --locked -- -D warnings`). Result: not run: not a plain cargo test command.

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
