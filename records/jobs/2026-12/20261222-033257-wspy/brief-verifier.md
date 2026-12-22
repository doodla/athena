# Job 20261222-033257-wspy: verify "Refuse reader criteria that run athena on real records/ queue"

## Request (verbatim)

> try again on 20261222-032142-957v

## Reading (accepted by the user)

Retry of job 20261222-032142-957v (never verified, no findings; its changes were discarded, so its nine-file scope is redone, not kept): add a reading check, called from refusing_check, that refuses an acceptance criterion running athena status/plan or similar against the real records/ queue unless the request has a Depends on 20261030-070002-d103 line. Goal: stop readers setting criteria the records-free producer copy cannot run. Audience: Athena admission and the verifier.

Assumptions:
- Code survey: read crates/athena-core/src/reading/checks.rs (refusing_check at line 546 runs one step!(check(..)) line per check, with request passed to some) and crates/athena-core/src/reading/topics.rs (dependency_ids_in(text) -> Vec<RecordId> at line 25). The new check goes in crates/athena-core/src/reading/surveys.rs and is called by one new step! line. No record or data file is added, so no AnyRecord or round-trip test is touched.
- Retry of job 20261222-032142-957v: it recorded no findings and no candidate files, so nothing is carried over. Its nine deliverables are redone here: the surveys.rs, checks.rs, reading.rs, refusal_corpus.rs and CHANGELOG.md changes, plus any pin or count updates (briefs.rs, reader.rs, run_pin_tests.rs, gate_counts.rs) if the new check changes them.
- Exemption: the request's text contains a Depends on 20261030-070002-d103 line, found via dependency_ids_in. Fixture or temp-dir athena runs are not refused. Whether d103 has landed is left to admission's dependency hold.
- Prompt budget: the reader prompt has 2 tokens left, so reader.md is not grown; any brief edit stays within budget, or is skipped.
- Refusal rate: the change refuses more readings, intended; expected 3% of newly refused readings.
- Governance: athena.toml, defaults.toml and .github/workflows do not need to change.

## Acceptance criteria

1. [content] crates/athena-core/src/reading/surveys.rs defines a public check taking the reading and the request. checks.rs calls it in one new step! line of refusing_check. It refuses a criterion that runs athena status, plan or a similar command against the real records/ queue.
2. [content] The check passes when dependency_ids_in(request) contains 20261030-070002-d103, and that is the only exemption. Its error names the criterion by number and text and says to depend on job 20261030-070002-d103 or use a fixture.
3. [behavior] Run `cargo test -p athena-core`. A new unit test in crates/athena-core/src/reading.rs, built from the e5sg shape ('run athena status on the real records') and the sz3z shape, shows the criterion is refused without a Depends on line and accepted with 'Depends on 20261030-070002-d103'. It also shows criteria that run athena on a fixture or temp dir are not refused.
4. [behavior] Run `cargo test -p athena-core --test refusal_corpus`. A new corpus case in crates/athena-core/tests/refusal_corpus.rs has the new check as the refusing one, and the coverage test passes with the new step! line.
5. [behavior] Run `cargo test`. All existing tests pass. The change refuses more readings and the higher refusal rate is intended: expected 3% of newly refused readings.
6. [content] CHANGELOG.md has a new entry for the check. No file under records/, athena.toml, defaults.toml or .github/workflows/ changes.
7. [behavior] Run `cargo fmt --check` and `cargo clippy --workspace --all-targets -- -D warnings`. Both pass, or Athena's recorded check passes on the same final tree.

## Expected deliverables

- crates/athena-core/src/reading/surveys.rs (modify)
- crates/athena-core/src/reading/checks.rs (modify)
- crates/athena-core/src/reading.rs (modify)
- crates/athena-core/tests/refusal_corpus.rs (modify)
- CHANGELOG.md (modify)
- crates/athena-context/src/briefs.rs (modify)
- crates/athena-context/src/briefs/reader.rs (modify)
- crates/athena-core/src/run_pin_tests.rs (modify)
- crates/athena-core/src/gate_counts.rs (modify)

## Out of scope

- Building the evidence snapshot itself (job 20261030-070002-d103); its candidate files are neither kept nor redone here
- Any change under records/, which never changes
- Changing athena.toml, defaults.toml, workflow files or the throughput computation
- Refusing criteria that run athena against fixtures or temporary records
- Checking from inside the reading check whether d103 has landed; admission's Depends on hold covers that

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criteria check the refusal and acceptance behavior through tests, not the existence of code.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: Unit and corpus tests are added; cargo test, fmt and clippy must pass.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 2)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: Read the diff. surveys.rs gains `pub fn check_real_records_run(reading: &Reading, request: &str) -> Result<()>`, exported by `pub use surveys::*` (reading.rs:72). It refuses a Behavior criterion that runs an athena read command against a live-queue phrase. checks.rs gains exactly one `step!(check_real_records_run(reading, request));` line in `refusing_check`, directly after the `check_timing_claim` step, and one READING_RULES entry (`[&str; 16]`). Then run `cargo test -p athena-core real_records_run_has_one_step_line`, which asserts one step line, its position after `check_timing_claim`, the READING_RULES entry, the source signature, and `[`check_real_records_run`]` in the `check_reading_acceptance` doc. `cargo test -p athena-core --test refusal_corpus no_check_bypasses_refusing_check` shows no direct call was added to `check_reading_acceptance`. Run: `git diff -- crates/athena-core/src/reading/surveys.rs crates/athena-core/src/reading/checks.rs`. Observes: The diff shows one new public function with the (reading, request) signature and one new step line. Both test runs pass, including the existing `timing_claim_has_one_step_line` (reading.rs:9550) and the other adjacency pins.
- Criterion 2: The unit tests in reading.rs `mod tests` call the production `refusing_check` through `refuser_for` (reading.rs:8059), `check_real_records_run` directly, and the wrapper `check_reading_acceptance`. `real_records_run_only_a_depends_line_for_d103_exempts` asserts: the plain line `Depends on 20261030-070002-d103`, the marked forms `- Depends on ...` and `DEPENDS ON: ...`, and the retry link `try again on 20261030-070002-d103` give None; a request that only cites the id in prose (`see job 20261030-070002-d103`) and a `Depends on` line for another job id are still refused. `real_records_run_error_names_the_criterion_and_the_repairs` asserts the error holds `criterion 2`, the quoted criterion text, `20261030-070002-d103`, `depend on job`, `fixture`, and `--snapshot`, and that the wrapper's text is identical. No fake is used; the Reading is built in the test and the request is a plain string. Run: `cargo test -p athena-core real_records_run`. Observes: All tests pass: only a Depends line for d103 exempts, and the error names the criterion by number and text and gives both repairs.
- Criterion 3: New tests `real_records_run_*` in crates/athena-core/src/reading.rs `mod tests`, using `behavior_reading(&[text])` (reading.rs:5797, a docs reading that passes every other check) and `refuser_for(reading, request)` (reading.rs:8059). (a) `..._refuses_the_e5sg_and_sz3z_shapes_without_a_depends_line_and_accepts_them_with_one`: each shape refused with `Some("check_real_records_run")` for the request `Review the guide`, and `None` for `Review the guide\nDepends on 20261030-070002-d103`. (b) `..._does_not_refuse_fixture_temp_dir_snapshot_job_records_or_content`: 'Run `athena status` on a fixture of three jobs', '... in a temp dir the test builds', 'Run `athena status --snapshot evidence` on the real records', `cargo run -p athena-cli -- status --snapshot evidence` on the real records, a bare 'Run `athena status`: rounds per landed job are computed from the job records', `athena status` with a `records/` word only as a path in the sentence, and a CONTENT criterion with the e5sg text, all give `None`. (c) `..._refuses_a_contrast_with_a_fixture_and_a_snapshot_flag_on_another_command`: 'Run `athena status` on the real records, not a fixture' and 'on the real records rather than a temp dir', `athena plan --snapshot evidence` on the real records, and `athena status --snapshot e` plus `athena plan` in one criterion are each refused, and `cargo test -p athena-cli --test drain` on the real records is not. (d) a whole-word case: `athenas status` and `unreal records` are not matched. (e) `..._refusal_is_declared_intended`: the doc comment above `pub fn check_real_records_run(` holds the declaration and parses to `share == Some(3)` through `replay_declaration`. The tests run the whole crate, so every existing test also runs. Run: `cargo test -p athena-core`. Observes: The e5sg and sz3z shapes are refused without a Depends line and accepted with `Depends on 20261030-070002-d103`. Fixture, temp-dir, snapshot, job-records and content criteria are not refused. The contrast criterion is refused.
  Fails without the behavior: Without the check, the e5sg criterion ('Run `athena status` on the real records and list the open jobs') and the sz3z criterion ('Run `athena plan` against the real records/ queue: the new item is listed held') are accepted, so `assert_eq!(refuser_for(..), Some("check_real_records_run"))` fails. Without the Depends exemption, the `None` assertions for the request `Review the guide\nDepends on 20261030-070002-d103` fail. If the trigger ignored the live-queue phrase, the fixture, temp-dir and job-records accept assertions fail. If the check exempted any `--snapshot`, the `athena plan --snapshot` refusal assertion fails.
  Test seam: Production entry points `refusing_check` (checks.rs:546) and `check_reading_acceptance` (checks.rs:493), called through the existing test helpers `refuser_for` (reading.rs:8059), `behavior_reading` (reading.rs:5797) and `add_behavior` (reading.rs:5412). The Reading is built in the test and the request is a string; there is no double. The seam exists today (read at those lines); the new tests are added in plan step 5.
- Criterion 4: Add `real_records_run_cases()` to refusal_corpus.rs, wired into `cases()` (corpus:323-333), with the 15 cases mapped in the decisions (8 Refuse, 7 Accept). Each is built with `case(id, source, forms, request, bullets_expected, expected)` (corpus:261), then `criteria[0].kind = Behavior` and `repo_files = None`. Add the 14 tags to `INPUT_FORMS` and set its length to 91. Add the test `real_records_run_step_and_declaration`, modelled on `records_measure_refusal_is_declared_intended` (corpus:3551): `acceptance_check_names(reading_source())` contains `check_real_records_run`, the doc above `pub fn check_real_records_run(` holds the declaration, 'estimate' and 'Limits:', the declaration parses to `Some(3)`, and CHANGELOG.md holds `reading::check_real_records_run`, `20261030-070002-d103`, `higher refusal rate is intended` and `expected 3% of newly refused readings`. The producer and the verifier both run this command. I did not run it; no result is cited. Run: `cargo test -p athena-core --test refusal_corpus`. Observes: All corpus tests pass: the new refusing cases are refused by `check_real_records_run`, the accepting cases are accepted, the wrapper agrees on every case (corpus:3188), the coverage test finds a refusing case for the new step, and the input-form list is covered.
  Fails without the behavior: Without the `step!` line, the Refuse cases (`real-records-run-athena-status-e5sg` and the others) are accepted, so `corpus_cases_get_the_expected_outcome` (corpus:3168) reports a mismatch. With the step but no refusing case, `every_acceptance_check_has_a_refusing_corpus_case` (corpus:3292) fails naming `check_real_records_run`. With a tag in a case but not in INPUT_FORMS, or the reverse, `corpus_covers_the_listed_input_forms` (corpus:3213) fails. If the check refused the `--snapshot` shape, the Accept cases at corpus:447, 456 and `real-records-run-status-snapshot-accepted` fail.
  Test seam: Production entry point `refusing_check` through the corpus's `run(c)` (corpus:3157). The fixtures `case()` (corpus:261), `base_reading()` (corpus:192), `repo_files()` (corpus:248) and `lines()` (corpus:283) exist today; the new cases, tags and the declaration test are added in plan steps 6 to 8. No double is used.
- Criterion 5: Run the full workspace tests. A search of rs files for criteria holding an athena command and a live-queue phrase (`real records`, `live records`, `real queue`, `live queue`, `records/ queue`, `records/ directory`) found only `status --snapshot` shapes: corpus:375 and 462, run/tests.rs:6585, reading.rs:9142, 9204, 9216, and the example at surveys.rs:594. All are exempt. The shapes at reading.rs:9244 and 9355-9365 hold no `athena` token. The reader brief's own READING_RULES (briefs/reader.rs:305) is untouched, so briefs.rs:5299, 5327 and 5814 hold. The change refuses more readings and the higher refusal rate is intended: the doc comment, the CHANGELOG entry and the corpus test declare `expected 3% of newly refused readings`, labelled an estimate. Nothing in the snapshot measures it, because records/ is absent. The replay at verification (`replay_cases`, window of 50 jobs, the running job excluded: replay.rs:9, 142) measures the real share. It holds a job above 3% + 5 points (replay.rs:161, 304). Run: `cargo test`. Observes: No existing test fails. The declared share is present and parses.
  Fails without the behavior: If the check also refused the `--snapshot` or `job records` shapes, these fail: the Accept cases corpus:447 and 456, the bare-command Accept case at corpus:2876, and the reading.rs tests at 6076-6090 and 9318-9370. If the step sat after `check_records_measure`, `timing_claim_has_one_step_line` (reading.rs:9550) fails. If READING_RULES lacked the name, `every_reading_check_step_is_in_the_reading_rule_list` (gate_counts.rs:971) fails.
  Test seam: The whole test suite. The entry points are `refusing_check` and `check_reading_acceptance` through their existing callers; no new seam.
- Criterion 6: Run `git status`, then `git diff -- CHANGELOG.md`. The changed paths are: crates/athena-core/src/reading/surveys.rs, crates/athena-core/src/reading/checks.rs, crates/athena-core/src/reading.rs, crates/athena-core/tests/refusal_corpus.rs, CHANGELOG.md. The CHANGELOG diff adds one `- ` item under `## [Unreleased]` / `### Changed` (CHANGELOG.md:8-10) that names `reading::check_real_records_run`, d103, the two command shapes, the live-queue phrases, the `status --snapshot` exemption, the Depends exemption, the declaration with the estimate label, and the limits. It does not contain the strings `reading::check_history_fixture`, `reading::check_scope_limit`, `reading::check_defined_terms`, `reading::check_records_measure` or `reading::check_timing_claim`, because the tests at reading.rs:9094 and 10229 and corpus:1561, 3605 and 3688 look items up by those strings. Nothing under records/, athena.toml, defaults.toml or .github/workflows appears. Run: `git status`. Observes: `git status` lists exactly those five paths and no others.
- Criterion 7: Run `cargo fmt --all --check`, then `cargo clippy --workspace --all-targets -- -D warnings` (and Athena's recorded `cargo clippy --all-targets --locked -- -D warnings`). Every constant and helper added in surveys.rs is used by `check_real_records_run`. New test helpers are used by at least one test. Run: `cargo fmt --all --check`. Observes: Both commands exit 0 on the final tree.
  Fails without the behavior: Unformatted code, an unused constant or helper (dead_code), a missing `INPUT_FORMS` length update (compile error), or a doc-comment lint fails these.
  Test seam: The cargo commands themselves; no new seam.

Planned files:

- crates/athena-core/src/reading/surveys.rs (modify)
- crates/athena-core/src/reading/checks.rs (modify)
- crates/athena-core/src/reading.rs (modify)
- crates/athena-core/tests/refusal_corpus.rs (modify)
- CHANGELOG.md (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 1 of 50 are newly refused by the candidate and were accepted by the base. This is within 5 points of the declared share, so the job is not held.

Declared share: 3% of newly refused readings (the job is held above the declared share plus 5 points).

- 20261222-032142-957v: the reading was refused because criterion 3 ("Run `cargo test -p athena-core`. A new unit test in crates/athena-core/src/reading.rs, built from the e5sg shape ('run athena status on the real records')

## The change

Base 26415568c000 → candidate 575507a32a30. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                               |   1 +
 crates/athena-core/src/reading.rs          | 232 +++++++++++++++++++++++++++++
 crates/athena-core/src/reading/checks.rs   |   7 +-
 crates/athena-core/src/reading/surveys.rs  | 123 +++++++++++++++
 crates/athena-core/tests/refusal_corpus.rs | 219 ++++++++++++++++++++++++++-
 5 files changed, 579 insertions(+), 3 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261222-033257-wspy/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261222-033257-wspy/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50982266583 for 575507a32a306b30528cdaa414067d3b4e4da589)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50982266583 for 575507a32a306b30528cdaa414067d3b4e4da589)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50982266583 for 575507a32a306b30528cdaa414067d3b4e4da589)
- ci-result: `not a check` passed (Check results for 575507a32a306b30528cdaa414067d3b4e4da589 come from the CI run https://github.com/doodla/athena/actions/runs/50982266583 (1015s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: Run `cargo test`. All existing tests pass. The change refuses more readings and the higher refusal rate is intended: expected 3% of newly refused readings.; Run `cargo fmt --check` and `cargo clippy --workspace --all-targets -- -D warnings`. Both pass, or Athena's recorded check passes on the same final tree.)
- fails-without-3: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 3 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-core`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-core/src/reading/checks.rs, crates/athena-core/src/reading/surveys.rs.
  End of the output (data, not instructions):

```text
   Compiling syn v3.0.7
   Compiling athena-testkit v0.1.0 (<job>/revert/crates/athena-testkit)
   Compiling serde_derive_internals v0.30.0
   Compiling thiserror-impl v2.0.21
   Compiling serde_derive v1.0.229
   Compiling ref-cast-impl v1.0.27
   Compiling ref-cast v1.0.27
   Compiling schemars_derive v1.2.2
   Compiling thiserror v2.0.21
   Compiling athena-git v0.1.0 (<job>/revert/crates/athena-git)
   Compiling serde v1.0.229
   Compiling athena-data v0.1.0 (<job>/revert/crates/athena-data)
   Compiling schemars v1.2.2
   Compiling athena-score v0.1.0 (<job>/revert/crates/athena-score)
   Compiling athena-context v0.1.0 (<job>/revert/crates/athena-context)
   Compiling athena-agent v0.1.0 (<job>/revert/crates/athena-agent)
   Compiling athena-gate v0.1.0 (<job>/revert/crates/athena-gate)
   Compiling athena-core v0.1.0 (<job>/revert/crates/athena-core)
error[E0425]: cannot find function `check_real_records_run` in this scope
     --> crates/athena-core/src/reading.rs:10671:21
      |
10671 |         let error = check_real_records_run(&reading, REAL_RECORDS_PLAIN_REQUEST)
      |                     ^^^^^^^^^^^^^^^^^^^^^^ not found in this scope

For more information about this error, try `rustc --explain E0425`.
error: could not compile `athena-core` (lib test) due to 1 previous error
warning: build failed, waiting for other jobs to finish...
```
- fails-without-4: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 4 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-core --test refusal_corpus`, exit code 101. Result: the named test command failed without the fix (exit 101).
  Files put back to the base: CHANGELOG.md, crates/athena-core/src/reading/checks.rs, crates/athena-core/src/reading/surveys.rs.
  End of the output (data, not instructions):

```text

running 27 tests
test ambiguous_name_changelog_and_decision ... ok
test approve_request_has_the_generators_shapes ... ok
test defined_terms_decision_and_changelog ... ok
test defined_terms_replay_over_the_cited_jobs ... ok
test corpus_covers_the_listed_input_forms ... ok
test delivery_verb_replay_over_the_cited_jobs ... ok
test design_existing_code_refusal_is_declared_intended ... ok
test environment_cache_scope_refusal_is_declared_intended ... ok
test corpus_cases_get_the_expected_outcome ... FAILED
test generated_request_has_the_generators_shapes ... ok
test environment_reach_refusal_is_declared_intended ... ok
test no_check_bypasses_refusing_check ... ok
test plan_side::a_plan_case_that_expects_the_wrong_outcome_is_reported ... ok
test plan_side::an_impact_case_that_expects_the_wrong_outcome_is_reported ... ok
test plan_side::impact_cases_get_the_expected_outcome ... ok
test plan_side::open_question_cases_get_the_expected_outcome ... ok
test plan_side::plan_cases_get_the_expected_outcome ... ok
test plan_side::the_complete_ci_reuse_case_names_the_rule_the_search_finds ... ok
test queued_work_holds_a_proposed_request_whose_stored_reading_leaves_a_term_undefined ... ok
test real_records_run_step_and_declaration ... FAILED
test an_extra_check_with_no_case_is_reported ... ok
test history_fixture_refusal_is_declared_intended ... ok
test records_measure_refusal_is_declared_intended ... ok
test timing_claim_refusal_is_declared_intended ... ok
test the_real_invariant_checks_still_refuse ... ok
test every_acceptance_check_has_a_refusing_corpus_case ... ok
test the_wrapper_agrees_with_refusing_check_on_every_case ... ok

failures:

---- corpus_cases_get_the_expected_outcome stdout ----

thread 'corpus_cases_get_the_expected_outcome' (18538) panicked at crates/athena-core/tests/refusal_corpus.rs:3351:5:
real-records-run-athena-status-e5sg (jobs e5sg and sz3z, criteria that run athena on the real records; rebuilt from the job brief): expected Refuse("check_real_records_run"), got accepted
real-records-run-athena-plan-queue-sz3z (jobs e5sg and sz3z, criteria that run athena on the real records; rebuilt from the job brief): expected Refuse("check_real_records_run"), got accepted
real-records-run-cargo-athena-cli-status (jobs e5sg and sz3z, criteria that run athena on the real records; rebuilt from the job brief): expected Refuse("check_real_records_run"), got accepted
real-records-run-contrasted-with-fixture (jobs e5sg and sz3z, criteria that run athena on the real records; rebuilt from the job brief): expected Refuse("check_real_records_run"), got accepted
real-records-run-plan-with-snapshot-flag (jobs e5sg and sz3z, criteria that run athena on the real records; rebuilt from the job brief): expected Refuse("check_real_records_run"), got accepted
real-records-run-snapshot-status-and-live-plan (jobs e5sg and sz3z, criteria that run athena on the real records; rebuilt from the job brief): expected Refuse("check_real_records_run"), got accepted
real-records-run-d103-cited-not-depended (jobs e5sg and sz3z, criteria that run athena on the real records; rebuilt from the job brief): expected Refuse("check_real_records_run"), got accepted
real-records-run-depends-on-other-job (jobs e5sg and sz3z, criteria that run athena on the real records; rebuilt from the job brief): expected Refuse("check_real_records_run"), got accepted
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

---- real_records_run_step_and_declaration stdout ----

thread 'real_records_run_step_and_declaration' (18913) panicked at crates/athena-core/tests/refusal_corpus.rs:3792:5:
assertion failed: acceptance_check_names(reading_source()).contains(&"check_real_records_run".to_string())


failures:
    corpus_cases_get_the_expected_outcome
    real_records_run_step_and_declaration

test result: FAILED. 25 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.77s

error: test failed, to rerun pass `-p athena-core --test refusal_corpus`
error: 1 target failed:
    `-p athena-core --test refusal_corpus`
```
- fails-without-5: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 5 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-core/src/reading/checks.rs, crates/athena-core/src/reading/surveys.rs.
  End of the output (data, not instructions):

```text
   Compiling athena-data v0.1.0 (<job>/revert/crates/athena-data)
   Compiling athena-git v0.1.0 (<job>/revert/crates/athena-git)
   Compiling athena-testkit v0.1.0 (<job>/revert/crates/athena-testkit)
   Compiling athena-context v0.1.0 (<job>/revert/crates/athena-context)
   Compiling athena-score v0.1.0 (<job>/revert/crates/athena-score)
   Compiling athena-gate v0.1.0 (<job>/revert/crates/athena-gate)
   Compiling athena-agent v0.1.0 (<job>/revert/crates/athena-agent)
   Compiling athena-core v0.1.0 (<job>/revert/crates/athena-core)
   Compiling xtask v0.1.0 (<job>/revert/xtask)
   Compiling athena-cap-study v0.1.0 (<job>/revert/crates/athena-cap-study)
   Compiling athena-cap-change v0.1.0 (<job>/revert/crates/athena-cap-change)
   Compiling athena-cli v0.1.0 (<job>/revert/crates/athena-cli)
error[E0425]: cannot find function `check_real_records_run` in this scope
     --> crates/athena-core/src/reading.rs:10671:21
      |
10671 |         let error = check_real_records_run(&reading, REAL_RECORDS_PLAIN_REQUEST)
      |                     ^^^^^^^^^^^^^^^^^^^^^^ not found in this scope

For more information about this error, try `rustc --explain E0425`.
error: could not compile `athena-core` (lib test) due to 1 previous error
warning: build failed, waiting for other jobs to finish...
```
- fails-without-7: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 7 (`cargo fmt --all --check`). Result: not run: not a plain cargo test command.

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
