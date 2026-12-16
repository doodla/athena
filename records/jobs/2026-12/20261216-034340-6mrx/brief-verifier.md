# Job 20261216-034340-6mrx: verify "Relax Code survey and Term ladder wording checks in readings"

## Request (verbatim)

> try again on 20261216-010126-w2f3

## Reading (accepted by the user)

Retry of job 20261216-010126-w2f3 (dispatched, never verified, no findings, no candidate files; its scope is reused and no earlier work is kept). Stop refusing readings for missing `Code survey:` or `Term ladder:` phrasing by relaxing check_code_survey and check_defined_terms; keep real-invariant checks. Audience: the owner, who sees work refused for wording.

Assumptions:
- Job 20261216-010126-w2f3 had no findings and no candidate files, so there is nothing to fix or keep; the scope is reused as the deliverables and out_of_scope below.
- Code survey: read crates/athena-core/src/reading/surveys.rs (check_code_survey, line 199), crates/athena-core/src/reading/terms.rs (check_defined_terms, line 272) and crates/athena-core/src/reading.rs (tests at ~7541 and ~7844 that inspect these functions' doc comments by source text). Entry point is check_reading_text/build_reading; the change adds no record or data file, so check_record_file and AnyRecord are not affected. The property is measured directly by calling check_reading_text on readings.
- Interpretation: 'arbitrary checks' means the phrasing-only checks; real-invariant checks (prior-result scope, governance coverage, criteria evidence, secrets) stay.
- Term ladder: not applicable; the request uses no structural term.

## Acceptance criteria

1. [behavior] Run `cargo test`. It passes, including new tests in crates/athena-core/tests/refusal_corpus.rs showing check_reading_text accepts a code reading with a behavior criterion and no `Code survey:` assumption, and a reading using a structural term with no `Term ladder:` assumption.
2. [behavior] Run `cargo test`. Tests show check_prior_result_and_scope still refuses a missing prior-job scope and check_governance_coverage still refuses an unlisted governance file.
3. [behavior] Run `cargo clippy`. It is clean.
4. [behavior] Run `cargo fmt --check`. It is clean.
5. [content] The diff of crates/athena-core/src/reading/surveys.rs and terms.rs shows check_code_survey and check_defined_terms no longer return an error for a missing phrasing prefix. The diff does not touch secret or personal-data checks or crates/athena-gate.
6. [content] The diff of crates/athena-core/src/reading.rs and reading/replay.rs updates tests and replay expectations to match and removes no test of a real-invariant check.
7. [content] docs/decisions.md gains a new appended decision with a Provenance bullet naming the relaxed checks and why; no existing entry is edited.
8. [content] CHANGELOG.md records the job. The deliverables are the only files changed; athena.toml, defaults.toml and records/ are untouched.
9. [content] Expected 0% of newly refused readings, because the change only loosens refusal.

## Expected deliverables

- crates/athena-core/src/reading/surveys.rs (modify)
- crates/athena-core/src/reading/terms.rs (modify)
- crates/athena-core/src/reading.rs (modify)
- crates/athena-core/tests/refusal_corpus.rs (modify)
- docs/decisions.md (modify)
- CHANGELOG.md (modify)
- crates/athena-core/src/reading/replay.rs (modify)

## Out of scope

- Landing and history checks in crates/athena-gate (history, attribution, invariant)
- Secret and personal-data checks
- athena.toml and defaults.toml changes
- Edits to records/ or existing entries of docs/decisions.md
- crates/athena-context/prompts/reader.md, which has no token headroom
- Relaxing check_prior_result_and_scope, check_governance_coverage, check_criteria_evidence, check_scope_limit, check_records_measure or check_environment_reach

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criteria check readings accepted without the phrasing and real checks still refusing.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: cargo test, clippy and fmt criteria.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 1)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: Run the corpus test target, then the whole suite. The corpus test runs every case through `run`, which calls `refusing_check`, and `the_wrapper_agrees_with_refusing_check_on_every_case` runs the same cases through `check_reading_acceptance`. Three unlabelled cases are new: a code reading with an unlabelled survey, the 7bf8 ladder request with `Ladder: the ordered levels of requirements, from the owner's goals down to the code`, and the 0wtc Hermes request with `Hermes: the studied self-improving agent, not part of Athena`. Three refuse cases are new: a short unlabelled line (`Ladder: levels`), a new record file whose unlabelled survey names no evidence, and the existing no-survey case that stays. reading.rs unit tests cover the same rules through `check_reading_text`. Run: `cargo test -p athena-core --test refusal_corpus && cargo test --locked`. Observes: All tests pass. The three new accept cases are Accepted, and the refuse cases are refused by `check_code_survey` or `check_defined_terms`. `corpus_covers_the_listed_input_forms` passes with every tag in INPUT_FORMS.
  Fails without the behavior: Without the relaxation, check_code_survey refuses the new corpus case `code-reading-with-an-unlabelled-survey-is-accepted` (a behavior criterion, class code, an assumption that names a crates/ path but starts with no `Code survey:`). check_defined_terms refuses `structural-term-ladder-defined-without-the-label-is-accepted`, so the corpus test fails on those ids.
  Test seam: Production entry points: `athena_core::reading::refusing_check` and `check_reading_acceptance` (corpus `run`, refusal_corpus.rs:3070), and `check_reading_text` (replay.rs:54) in the reading.rs unit tests. Fixture: the corpus `case()` helper (refusal_corpus.rs:255), which builds a `Reading` through `base_reading` and sets `class_of_work`, `assumptions` and a behavior criterion by field assignment, as `code-reading-with-a-survey` does at 2324-2337. The reading.rs unit tests use `code_reading` (reading.rs:7335) and `terms_reading` (7586). No double is used, so the logic under test is production code. The seam exists today. The new cases are added in step 6 and the unit tests in step 5. New input forms are listed in the approach.
- Criterion 2: A new corpus test `the_real_invariant_checks_still_refuse` (added in step 6) finds those two cases by id in `cases()`, asserts their `expected` is `Refuse("check_prior_result_and_scope")` and `Refuse("check_governance_coverage")`, and runs `run(&case)` to assert the name that refused. Existing reading.rs tests for the two checks stay unchanged and run in the same suite. Run: `cargo test -p athena-core --test refusal_corpus the_real_invariant_checks_still_refuse && cargo test -p athena-core --lib check_prior_result`. Observes: Both cases refuse by the named check, so the run passes. The existing `check_prior_result_and_scope` and governance-coverage unit tests in reading.rs still pass.
  Fails without the behavior: If the relaxation had loosened `check_prior_result_and_scope` or `check_governance_coverage`, the corpus cases `retry-complaint-reading-omits-the-job` (refusal_corpus.rs:2274) and `request-names-a-governance-file-the-reading-ignores` (2522) would be accepted, and the new test would fail.
  Test seam: Production entry point: `refusing_check` through the corpus `run` (refusal_corpus.rs:3070). The fixtures are the two existing corpus cases, which exist today (cited above). The new test only looks them up by id, and no double is injected. The step that adds the test is step 6.
- Criterion 3: Run the configured clippy check on the tree after the edits. `pub(super)` helpers that are no longer called, and any variable left unused after the edits, are removed. Run: `cargo clippy --all-targets --locked -- -D warnings`. Observes: The command exits 0 with no warnings.
  Fails without the behavior: A leftover unused helper or constant, such as the label filter in `code_surveys` or an unused import, would be a dead_code or unused warning and fail `-D warnings`.
  Test seam: The configured check `cargo clippy --all-targets --locked -- -D warnings`. It exists today and nothing is injected.
- Criterion 4: Run `cargo fmt --all` before finishing, then the check. Run: `cargo fmt --all --check`. Observes: The command exits 0 and prints no diff.
  Fails without the behavior: An unformatted edit or a doc line over the rustfmt width would make `--check` exit non-zero.
  Test seam: The configured fmt check, which exists today. Nothing is injected.
- Criterion 5: Read the diff. surveys.rs: `code_surveys` is renamed `survey_assumptions` with no `starts_with("code survey:")` filter, and the two `bail!` texts no longer ask for a label. terms.rs: `defined_terms` gains the five-word mention rule, and the `bail!` text says `Term <name>:` is one way to define it. `git diff --stat` shows no file under crates/athena-gate, and no secret or personal-data check in the diff. Run: `git diff -- crates/athena-core/src/reading/surveys.rs crates/athena-core/src/reading/terms.rs && git diff --stat`. Observes: Both checks have no error path that tests for a missing label. The diff stat lists only the six deliverables.
  Fails without the behavior: If the label filter in `code_surveys` or the `strip_prefix("term ")` gate in `defined_terms` were the only way to satisfy the checks, the diff would not show them removed, and the stat would show a changed gate or secret file.
- Criterion 6: Read the diff of reading.rs and the corpus test. Tests changed because they pinned the old wording: `code_survey_must_start_with_the_label_and_name_a_crates_path` (reading.rs:7391, now `The Code survey: crates/...` is accepted and a path-free line is refused), `code_survey_new_record_file_needs_named_evidence` (7413, adds unlabelled evidence accepted and prose-only still refused), `code_survey_refusal_is_declared_intended` (7526, becomes a relaxation test: the share parses as Some(0), the doc says it refuses fewer, a missing survey is still refused), the weak lists at 7667-7674 and 8082-8089 (`Ladder:`, `Terms ladder:` and `Hermes: a studied agent here` move to accepted; `Term ladder: levels`, `Term Hermes: agent` and `Term Zeus:` stay refused), and the doc-pin needles at 7970-7986 and 8231, which now describe the relaxed doc comment while the changelog and D164 pins stay. A new test `relaxed_checks_newly_refuse_nothing` runs readings the old rules accepted (labelled survey, labelled term) through `check_reading_text` and asserts Accept for each. The refusal tests for the prior-job scope, governance coverage, criteria evidence, scope limit, records measure and environment reach are not removed. Run: `git diff -- crates/athena-core/src/reading.rs crates/athena-core/tests/refusal_corpus.rs`. Observes: The diff has no deleted `#[test]` for a real-invariant check. Every removed assertion belongs to the label wording of the two relaxed checks, and each has a replacement that tests the relaxed rule.
- Criterion 7: Read the diff. Every line is an addition after the last line of D194, and no earlier line is changed (`DecisionEntries` and the append-only rule at mirrors.rs:241-265 enforce it). The new entry is `## D195 · The code-survey and defined-terms checks accept the wording of the survey and the term, not only their labels`. It has Case (the owner sees work refused for wording), Decision, Alternatives, Tradeoff, Reversal cost and a Provenance bullet that names `check_code_survey` and `check_defined_terms` and says why they were relaxed. Provenance also names what was read, the tests run, and what was not measured (the real share of past readings; the replay at verification measures it). It uses none of `amends`, `supersedes` or `superseded by`. Run: `git diff -- docs/decisions.md`. Observes: The diff is pure additions of one entry whose id follows D194, with a Provenance bullet.
- Criterion 8: Read the CHANGELOG diff: one new item at the top of `### Changed` under `## [Unreleased]` (CHANGELOG.md:14-16) for job 20261216-034340-6mrx, which retries 20261216-010126-w2f3. It names the two checks, the root cause (readings refused for the wording of `Code survey:` and `Term ladder:`), the relaxed rule, the real invariants kept (prior-job scope, governance coverage, criteria evidence, scope limit, records measure, environment reach), the 0% declaration, the tests, and D195. It does not contain `expected 2%`, `3 of the 3 cited jobs` or `20261017-173508-0wtc by no check`, which tests at reading.rs:7947-7953 and refusal_corpus.rs:2069-2070 read. `git diff --stat` shows only the six deliverables. Run: `git diff -- CHANGELOG.md && git diff --stat`. Observes: CHANGELOG.md has one added item. The stat lists crates/athena-core/src/reading/surveys.rs, terms.rs, reading.rs, tests/refusal_corpus.rs, docs/decisions.md and CHANGELOG.md. athena.toml, defaults.toml and records/ do not appear.
- Criterion 9: The new test in reading.rs builds one reading for each form the old rules accepted: a code reading with a labelled survey, with `SURVEY` (reading.rs:7330), and with a labelled record-evidence survey. Another is a docs reading whose request uses `ladder` with `LADDER_DEFINED` (7599), and another uses Hermes with `HERMES_DEFINED` (8025). It asserts `check_reading_text` returns Accept for each. The criterion's own text, `Expected 0% of newly refused readings, because the change only loosens refusal`, is parsed with `replay_declaration` and the test asserts `share == Some(0)` and `reason.is_some()`. The replay at verification measures the real share. Run: `cargo test -p athena-core relaxed_checks_newly_refuse_nothing`. Observes: Every old-accepted reading is Accepted, and the declared share is 0.

Planned files:

- crates/athena-core/src/reading/surveys.rs (modify)
- crates/athena-core/src/reading/terms.rs (modify)
- crates/athena-core/src/reading.rs (modify)
- crates/athena-core/tests/refusal_corpus.rs (modify)
- docs/decisions.md (modify)
- CHANGELOG.md (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within 5 points of the declared share, so the job is not held.

Declared share: 0% of newly refused readings (the job is held above the declared share plus 5 points).
Reason given for the declared share (judge whether it explains why past readings should be refused): Expected 0% of newly refused readings, because the change only loosens refusal.

## The change

Base 41457e69b6b7 → candidate 5f2eada99323. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                               |   1 +
 crates/athena-core/src/reading.rs          | 232 ++++++++++++++++++++++-------
 crates/athena-core/src/reading/surveys.rs  |  40 ++---
 crates/athena-core/src/reading/terms.rs    |  79 ++++++----
 crates/athena-core/tests/refusal_corpus.rs | 113 ++++++++++++++
 docs/decisions.md                          |  45 ++++++
 6 files changed, 402 insertions(+), 108 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261216-034340-6mrx/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261216-034340-6mrx/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49726050342 for 5f2eada99323c69ce95b278f902522e344a2c0e0)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49726050342 for 5f2eada99323c69ce95b278f902522e344a2c0e0)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49726050342 for 5f2eada99323c69ce95b278f902522e344a2c0e0)
- ci-result: `not a check` passed (Check results for 5f2eada99323c69ce95b278f902522e344a2c0e0 come from the CI run https://github.com/doodla/athena/actions/runs/49726050342 (776s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: Run `cargo test`. It passes, including new tests in crates/athena-core/tests/refusal_corpus.rs showing check_reading_text accepts a code reading with a behavior criterion and no `Code survey:` assumption, and a reading using a structural term with no `Term ladder:` assumption.; Run `cargo test`. Tests show check_prior_result_and_scope still refuses a missing prior-job scope and check_governance_coverage still refuses an unlisted governance file.; Run `cargo clippy`. It is clean.; Run `cargo fmt --check`. It is clean.)
- fails-without-1: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 1 (`cargo test -p athena-core --test refusal_corpus && cargo test --locked`). Result: not run: not a plain cargo test command.
- fails-without-2: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 2 (`cargo test -p athena-core --test refusal_corpus the_real_invariant_checks_still_refuse && cargo test -p athena-core --lib check_prior_result`). Result: not run: not a plain cargo test command.
- fails-without-3: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 3 (`cargo clippy --all-targets --locked -- -D warnings`). Result: not run: not a plain cargo test command.
- fails-without-4: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 4 (`cargo fmt --all --check`). Result: not run: not a plain cargo test command.
- fails-without-5: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 5 (`git diff -- crates/athena-core/src/reading/surveys.rs crates/athena-core/src/reading/terms.rs && git diff --stat`). Result: not run: not a plain cargo test command.

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
