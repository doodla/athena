# Job 20261223-114608-cxpx: verify "Match governance names only in a request's own words, not copied"

## Request (verbatim)

> In check_governance_coverage (crates/athena-core/src/reading/checks.rs), match GOVERNANCE_BY_NAMED_PATH phrases only against the request's own words. Leave out the sections the steward request builder copies in ("## Source", "## Evidence" and quoted records), so a file name that appears only in quoted evidence (here "./setup.sh" in a copied audience rating) no longer refuses the reading. Add a test: a steward-built request whose evidence quotes setup.sh, and whose own text does not name it, passes the check. A request whose own text names setup.sh is still refused. Then make sure the still-queued homepage evidence fix (20261220-171405-hdva) can be read and run. Add a CHANGELOG.md entry.
> 
> Acceptance:
> - The change is made as described: The reading rule check_governance_coverage matches governance file names inside copied evidence, so the queued fix for the live homepage error was dropped as impossible
> - No unrelated behavior changes; the existing tests pass
> - fmt, clippy and test pass
> 
> Files: crates/athena-core/src/reading/checks.rs, ./setup.sh, CHANGELOG.md

## Reading (accepted by the user)

Make check_governance_coverage ignore the "## Source" onward text (Source, Evidence, quoted records) of a steward-built approved-work request, so a file name only in copied evidence (e.g. "./setup.sh") no longer refuses the reading; this unblocks queued job 20261220-171405-hdva. Add tests for both cases and a CHANGELOG entry.

Assumptions:
- Code survey: read crates/athena-core/src/reading/checks.rs (check_governance_coverage, GOVERNANCE_BY_NAMED_PATH, has_phrase use on the lowercased request), crates/athena-core/src/reading/terms.rs (APPROVAL_ANCHOR, plain_request_prose which already stops at the '## Source' line of an approved-work request), crates/athena-core/src/work_decisions.rs (approve_request builds the steward request with '## Source' and '## Evidence'), and tests in crates/athena-core/src/reading.rs near line 5517. Entry point is check_governance_coverage(reading, request); the change narrows only the text matched in the phrase loop, not the deliverable-based checks. No record or data file is added, so no AnyRecord/check_record_file change.
- Goal and audience: the Athena operator and the drain, who need the queued homepage fix to be readable; the reading rule must still refuse requests whose own text names a governance file.
- Own words means: for a request containing APPROVAL_ANCHOR, the text before the '## Source' line; any other request is matched whole, as now. Existing helper in terms.rs is reused or extended rather than a new parser.
- This request's own text names setup.sh (its Files line), so this reading lists setup.sh in out_of_scope as unchanged and names it in a criterion; xtask changes belong to job 20261220-171405-hdva.
- Job 20261220-171405-hdva (queued, never verified, no candidate, 0 changed files, 0 findings) is not retried here: its site/decisions change is kept as separate queued work and is dropped from this change. This change addresses its blocker, that the reading was refused because copied evidence named setup.sh, so it can be read and dispatched afterwards.
- Environment: none reached; no workflow, push or records read. Running the queued job itself is done by Athena's drain after this lands, not by this change.
- Expected 1% of newly refused readings: the change only refuses fewer readings.

## Acceptance criteria

1. [content] In crates/athena-core/src/reading/checks.rs, the phrase loop over GOVERNANCE_BY_NAMED_PATH in check_governance_coverage matches against the request text before the '## Source' heading of a steward-built (APPROVAL_ANCHOR) request, and against the whole request otherwise (visible in git diff).
2. [content] A new test in crates/athena-core/src/reading.rs builds a request in the shape of work_decisions::approve_request whose '## Evidence' quotes './setup.sh' and whose own text does not name it; check_governance_coverage returns Ok for a reading that does not cover setup.sh.
3. [content] A new test shows a steward-built request whose own text (before '## Source') names setup.sh is still refused, with the error naming setup.sh; the existing test a_request_naming_a_governance_path_is_refused_until_it_is_covered is unchanged.
4. [content] CHANGELOG.md has a new entry under Unreleased describing that governance file names are matched only in the request's own words and not in copied evidence, citing job 20261220-171405-hdva.
5. [content] setup.sh is not changed by the diff (out_of_scope); git diff touches only checks.rs, reading.rs (tests) and CHANGELOG.md, with no change to xtask/ and no unrelated behavior change.
6. [behavior] Run cargo test -p athena-core: the two new tests and all existing governance and defined-terms tests pass.
7. [behavior] Run cargo fmt --check and cargo clippy --all-targets (or Athena's recorded checks on the same tree) and cargo test: all pass.

## Expected deliverables

- crates/athena-core/src/reading/checks.rs (modify)
- crates/athena-core/src/reading.rs (modify)
- CHANGELOG.md (modify)
- crates/athena-core/src/reading/terms.rs (modify)

## Out of scope

- setup.sh (named in the request's Files line; not changed)
- xtask/src/site.rs and xtask/src/decisions.rs and the homepage evidence fix itself (job 20261220-171405-hdva, left queued as separate work)
- Other reading checks, athena.toml, defaults.toml and workflows
- Changes to check_defined_terms behavior

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criteria check that evidence-only mentions pass and own-text mentions are still refused, by tests that run.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: New tests plus cargo test, clippy and fmt.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: Fixes the matched text of the rule, not the one request.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 1)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: Read the diff of the phrase loop and the helper. Run: `git diff -- crates/athena-core/src/reading/checks.rs crates/athena-core/src/reading/terms.rs`. Observes: checks.rs:679 lowercases `own_request_text(request)` and not `request` for the GOVERNANCE_BY_NAMED_PATH loop. The helper in terms.rs returns the text before the `## Source` line only when APPROVAL_ANCHOR is present, and the whole request otherwise.
- Criterion 2: New unit test in reading.rs, in the tests module next to a_governance_path_that_only_looks_like_a_name_is_not_named. It builds the request text with the same layout as approve_request (title, the anchor sentence, Proposal and Rung lines, then `## Source`, source text, `## Evidence` and `### 1. ... ./setup.sh ...`) and calls check_governance_coverage with `governed_reading(&["src/site.rs"], &["the site builds"], &["the logo"])`. A control asserts that the same text with the anchor sentence removed (a hand-written request) is still refused, so the cut, not the reading, makes it pass. Run: `cargo test -p athena-core --lib a_steward_built_request_whose_evidence_quotes_setup_sh_passes_the_governance_check`. Observes: Ok for the steward-shaped request; Err naming setup.sh for the anchorless control.
  Fails without the behavior: With the old `request.to_lowercase()` match, the Evidence line `./setup.sh` makes has_phrase true (the `.` and `/` are non-alphanumeric boundaries), governance_is_covered is false for a reading that lists and names no setup.sh, and check_governance_coverage returns Err, so the test fails.
  Test seam: Production entry point `check_governance_coverage(&Reading, &str)` (checks.rs:654, pub, called directly in tests at reading.rs:5565 and 6808). Fixture `governed_reading` exists (reading.rs:5451). The request is a plain string built in the test from the same literal layout as work_decisions.rs:299-305; no double is used, and the cut logic is not in the test.
- Criterion 3: New unit test. It uses the same builder with the title or the text before `## Source` naming setup.sh (e.g. "Make setup.sh install jq") and `./setup.sh` again in the Evidence. It calls check_governance_coverage on an uncovered reading, then on a reading with `out_of_scope` naming setup.sh, which passes. The existing test a_request_naming_a_governance_path_is_refused_until_it_is_covered (reading.rs:5517) is not edited and is run with it. Run: `cargo test -p athena-core --lib a_steward_built_request_whose_own_text_names_setup_sh_is_still_refused`. Observes: Err whose text contains `setup.sh`; Ok once out_of_scope names it; the existing test still passes.
  Fails without the behavior: If the helper cut the text before the anchor or everywhere, the title naming setup.sh would be dropped and the call would return Ok; the assertion that the error contains `setup.sh` would fail.
  Test seam: Same as criterion 2: `check_governance_coverage` and `governed_reading` both exist today.
- Criterion 4: Read the new first entry under `## [Unreleased]` / `### Changed`. Run: `grep -n "setup.sh" CHANGELOG.md | head -n 5`. Observes: An entry that says governance file names are matched only in the request's own words and not in copied Source or Evidence, cites job 20261220-171405-hdva and this job, and names the tests.
- Criterion 5: List the files in the diff. Run: `git diff --stat`. Observes: Only crates/athena-core/src/reading/checks.rs, crates/athena-core/src/reading/terms.rs, crates/athena-core/src/reading.rs and CHANGELOG.md appear. setup.sh, xtask/ and tests/refusal_corpus.rs are absent. The checks.rs diff touches only the doc comment and the match line.
- Criterion 6: Run the whole athena-core suite, which includes the lib tests and tests/refusal_corpus.rs. Run: `cargo test -p athena-core`. Observes: All pass. Also run `cargo test -p athena-core --test refusal_corpus`. The corpus cases `request-names-a-governance-file-the-reading-ignores` (refuse), `request-names-a-governance-file-the-reading-excludes` (accept) and `delivery-request-naming-a-workflow-fails-governance-first` (refuse) use plain requests that are matched whole, so they are expected unchanged. I read these cases but did not run them.
  Fails without the behavior: Without the helper the two new tests fail (criterion 2 test returns Err; criterion 3 test is unaffected by removal but would fail if the cut were too wide). The existing governance tests (a_request_naming_a_governance_path_is_refused_until_it_is_covered, a_request_with_only_common_words_and_no_governance_path_is_accepted, a_governance_path_that_only_looks_like_a_name_is_not_named, the defined-terms tests at reading.rs:8360-8450) must stay green.
  Test seam: Entry points `check_governance_coverage` and `check_reading_acceptance` exist (checks.rs:494, 654). The new tests use the existing `governed_reading` fixture; the step that adds the tests adds no other seam.
- Criterion 7: Run Athena's three recorded checks (fmt, clippy, test) on the tree. Run: `cargo fmt --all --check && cargo clippy --all-targets --locked -- -D warnings && cargo test --locked`. Observes: All three exit 0. The helper is used by checks.rs (no dead_code warning), and the callers of check_reading_acceptance in other crates (cli drain tests, steward.rs:428) are only affected by accepting more.
  Fails without the behavior: A formatting slip, an unused helper or a failing test in any crate would fail the matching command.
  Test seam: The existing check commands; no seam added.

Planned files:

- crates/athena-core/src/reading/terms.rs (modify)
- crates/athena-core/src/reading/checks.rs (modify)
- crates/athena-core/src/reading.rs (modify)
- CHANGELOG.md (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base 7695bb1178e9 → candidate 7f036953d34b. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                             |  5 +++
 crates/athena-core/src/reading.rs        | 61 ++++++++++++++++++++++++++++++++
 crates/athena-core/src/reading/checks.rs |  7 ++--
 crates/athena-core/src/reading/terms.rs  | 17 +++++++++
 4 files changed, 88 insertions(+), 2 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261223-114608-cxpx/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261223-114608-cxpx/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51379905615 for 7f036953d34b19e678c42a6b0e6bcff8fb794425)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51379905615 for 7f036953d34b19e678c42a6b0e6bcff8fb794425)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51379905615 for 7f036953d34b19e678c42a6b0e6bcff8fb794425)
- ci-result: `not a check` passed (Check results for 7f036953d34b19e678c42a6b0e6bcff8fb794425 come from the CI run https://github.com/doodla/athena/actions/runs/51379905615 (903s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: Run cargo fmt --check and cargo clippy --all-targets (or Athena's recorded checks on the same tree) and cargo test: all pass.)
- fails-without-2: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 2 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-core --lib a_steward_built_request_whose_evidence_quotes_setup_sh_passes_the_governance_check`, exit code 101. Result: the named test command failed without the fix (exit 101).
  Files put back to the base: CHANGELOG.md, crates/athena-core/src/reading/checks.rs, crates/athena-core/src/reading/terms.rs.
  End of the output (data, not instructions):

```text
   Compiling sha2 v0.10.9
   Compiling serde_derive v1.0.229
   Compiling thiserror-impl v2.0.21
   Compiling serde_spanned v1.1.2
   Compiling jiff-core v0.1.1
   Compiling toml v0.9.12+spec-1.1.0
   Compiling rustix v1.1.5
   Compiling linux-raw-sys v0.12.1
   Compiling ref-cast v1.0.27
   Compiling jiff v0.2.38
   Compiling bitflags v2.13.2
   Compiling ref-cast-impl v1.0.27
   Compiling serde_derive_internals v0.30.0
   Compiling aho-corasick v1.1.5
   Compiling regex-syntax v0.8.11
   Compiling athena-data v0.1.0 (<job>/revert/crates/athena-data)
   Compiling fastrand v2.5.0
   Compiling once_cell v1.21.4
   Compiling tempfile v3.27.0
   Compiling regex-automata v0.4.18
   Compiling schemars_derive v1.2.2
   Compiling anyhow v1.0.104
   Compiling hashbrown v0.17.1
   Compiling equivalent v1.0.2
   Compiling dyn-clone v1.0.20
   Compiling schemars v1.2.2
   Compiling indexmap v2.14.2
   Compiling regex v1.13.1
   Compiling athena-git v0.1.0 (<job>/revert/crates/athena-git)
   Compiling syn v2.0.119
   Compiling toml_edit v0.23.10+spec-1.0.0
   Compiling athena-score v0.1.0 (<job>/revert/crates/athena-score)
   Compiling athena-context v0.1.0 (<job>/revert/crates/athena-context)
   Compiling athena-gate v0.1.0 (<job>/revert/crates/athena-gate)
   Compiling athena-agent v0.1.0 (<job>/revert/crates/athena-agent)
   Compiling athena-testkit v0.1.0 (<job>/revert/crates/athena-testkit)
   Compiling athena-core v0.1.0 (<job>/revert/crates/athena-core)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 55.68s
     Running unittests src/lib.rs (<job>/target/verify/debug/deps/athena_core-18f5333b8c967527)

running 1 test
test reading::tests::a_steward_built_request_whose_evidence_quotes_setup_sh_passes_the_governance_check ... FAILED

failures:

---- reading::tests::a_steward_built_request_whose_evidence_quotes_setup_sh_passes_the_governance_check stdout ----

thread 'reading::tests::a_steward_built_request_whose_evidence_quotes_setup_sh_passes_the_governance_check' (25818) panicked at crates/athena-core/src/reading.rs:6840:74:
the reading was refused because the outcome needs governance files it does not cover: setup.sh (the request names "setup.sh", so the reading must say whether the job changes it); list each missing path as a deliverable and name it in an acceptance criterion, or, if this job must not change it, name it in out_of_scope; admission refuses a governance change that is not both listed and named, and only after the producer has finished
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    reading::tests::a_steward_built_request_whose_evidence_quotes_setup_sh_passes_the_governance_check

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1728 filtered out; finished in 0.00s

error: test failed, to rerun pass `-p athena-core --lib`
error: 1 target failed:
    `-p athena-core --lib`
```
- fails-without-3: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 3 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-core --lib a_steward_built_request_whose_own_text_names_setup_sh_is_still_refused`, exit code 0. Result: passed without the fix: the revert did not make the test fail.
  Files put back to the base: CHANGELOG.md, crates/athena-core/src/reading/checks.rs, crates/athena-core/src/reading/terms.rs.
  End of the output (data, not instructions):

```text
    Finished `test` profile [unoptimized + debuginfo] target(s) in 0.04s
     Running unittests src/lib.rs (<job>/target/verify/debug/deps/athena_core-18f5333b8c967527)

running 1 test
test reading::tests::a_steward_built_request_whose_own_text_names_setup_sh_is_still_refused ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1728 filtered out; finished in 0.00s

```
- fails-without-6: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 6 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-core`, exit code 101. Result: the named test command failed without the fix (exit 101).
  Files put back to the base: CHANGELOG.md, crates/athena-core/src/reading/checks.rs, crates/athena-core/src/reading/terms.rs.
  End of the output (data, not instructions):

```text
test the_firstmate_rationale_records_carry_their_rationale ... ok
test spec_entry_has_a_real_mechanism ... ok

test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.06s

     Running tests/mechanism_explanation.rs (<job>/target/verify/debug/deps/mechanism_explanation-4037148411066e09)

running 16 tests
test blank_source_does_not_count ... ok
test athena_with_only_prompt_code_run_is_reported ... ok
test athena_match_ignores_case ... ok
test athena_with_a_record_is_complete ... ok
test missing_code_is_reported ... ok
test complete_explanation_has_no_gaps ... ok
test missing_prompt_is_reported ... ok
test empty_input_gives_no_gaps ... ok
test missing_run_is_reported ... ok
test non_athena_without_records_is_not_flagged ... ok
test several_defects_give_gaps_in_order ... ok
test spec_check_refuses_a_wrong_status_label ... ok
test spec_check_refuses_a_wrong_owner ... ok
test spec_check_refuses_a_none_mechanism ... ok
test spec_check_refuses_a_measure_without_the_command ... ok
test spec_entry_has_a_real_mechanism ... ok

test result: ok. 16 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.08s

     Running tests/model_roster.rs (<job>/target/verify/debug/deps/model_roster-798f4afe333501c6)

running 4 tests
test jev_is_the_gateway_model ... ok
test spec_entry_has_a_real_mechanism ... ok
test a_copy_without_haiku_is_refused_by_the_loader ... ok
test the_repository_roles_cover_opus_sonnet_and_haiku ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/refusal_corpus.rs (<job>/target/verify/debug/deps/refusal_corpus-a935feb820f2850a)

…
test nested_data_files_are_allowed ... ok
test short_ids_do_not_match_ordinary_text ... ok
test every_study_instance_holds_no_code_and_a_pin ... ok
test spec_check_refuses_a_wrong_owner ... ok
test spec_check_refuses_a_measure_without_the_command ... ok
test the_study_capability_names_no_instance ... ok
test spec_check_refuses_a_wrong_status_label ... ok
test spec_check_refuses_a_none_mechanism ... ok
test spec_entry_has_a_real_mechanism ... ok

test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.07s

   Doc-tests athena_core

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: 1 target failed:
    `-p athena-core --lib`
```
- fails-without-7: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 7 (`cargo fmt --all --check && cargo clippy --all-targets --locked -- -D warnings && cargo test --locked`). Result: not run: not a plain cargo test command.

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
