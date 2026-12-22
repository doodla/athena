# Job 20261222-112252-17b1: verify "Record failed reads as failed invocations and fix the cause"

## Request (verbatim)

> try again on 20261103-015135-qhhy

## Reading (accepted by the user)

Retry of job 20261103-015135-qhhy (dispatched, never verified, no findings): when a read gives no reading, record the reader invocation as a failure with the error in detail, find why no structured output returns and fix it at its origin, add a fake-reader test and a CHANGELOG entry. The goal is for the user to see and count reader failures in records.

Assumptions:
- Previous result, job 20261103-015135-qhhy: it had no candidate, no findings and was not verified, so nothing is kept; this retry starts from the base and keeps its same six deliverables as allowed scope.
- Jobs 20261102-205332-qv3s and 20261102-171907-ab85 are evidence only; their landed files stay as landed and are not reworked.
- Code survey: crates/athena-core/src/reading.rs. The read path (around lines 734-754) calls invoke_and_record, then returns (None, record, Some(ReadError::Failed(..))) for a non-success outcome or for output.structured == None. In the structured-None case the record keeps outcome Success and detail None. first_reading (about line 1283) writes the invocation files and puts the error only in the commit body via failed_reading_body. The fix sets record.outcome to a failure and record.detail to the error before the record is stored, so the invocation file carries it. The InvocationOutcome and detail field are existing record fields, so no new record type or allow-list entry is needed.
- Code survey: crates/athena-agent/src/stream.rs and claude.rs parse the agent's output and set structured. The producer should read how structured output is captured, such as the schema tool call and turn or budget limits. It should fix the cause there, or in the reader prompt in crates/athena-context/src/briefs.rs, where the stored errors point. If the stored errors show no single cause, the CHANGELOG entry says so and what was checked.
- Existing code: crates/athena-core/src/reading.rs, crates/athena-core/src/run/tests.rs and the existing fake-reader test helpers there are extended for the new test. No new files are created.
- Files other than reading.rs, CHANGELOG.md and tests are touched only if the cause lies there; those files are listed with lower probability.

## Acceptance criteria

1. [content] In crates/athena-core/src/reading.rs, when the reader gives no reading (structured output missing, or a non-success outcome), the diff sets record.outcome to a non-Success value and record.detail to the reader's error text (e.g. 'the reader returned no structured reading') before the record is stored in first_reading's files.
2. [behavior] A new test with a fake reader that returns no structured reading, named with 'no_structured', reads the stored invocation record and asserts a failure outcome and the error text in detail. Run `cargo test -p athena-core no_structured`. It fails on the old code, where the outcome is success and detail is null.
3. [content] CHANGELOG.md has a new entry saying failed reads are recorded as failed invocations with the error in detail. It names the root cause of the missing reading, citing the stored error text, and the fix. If the stored errors show no single cause, it says so and what was checked.
4. [content] The cause is fixed at its origin in the diff (reader schema, prompt, budget or turn limit, or how crates/athena-agent reports a missing structured output), not only recorded as a symptom.
5. [content] The diff touches none of the files changed by jobs 20261102-205332-qv3s or 20261102-171907-ab85 except CHANGELOG.md and tests. It adds no new record types or data files and does not change athena.toml or defaults.toml.
6. [behavior] Athena's recorded fmt, clippy and test checks on the final tree pass, including the existing reading tests (`cargo test -p athena-core`).

## Expected deliverables

- crates/athena-core/src/reading.rs (modify)
- CHANGELOG.md (modify)
- crates/athena-core/src/run/tests.rs (modify)
- crates/athena-agent/src/stream.rs (modify)
- crates/athena-context/src/briefs.rs (modify)
- crates/athena-agent/src/claude.rs (modify)

## Out of scope

- Rework of job 20261102-205332-qv3s (CI failing-test hand-off to the verifier); its changed files stay as landed.
- Rework of job 20261102-171907-ab85 (homepage and README wording): README.md, studies/firstmate-work-handling/intro.json, xtask/src/site.rs and xtask/tests/site_page.rs stay as landed.
- New record types or data files; changes to athena.toml or defaults.toml.
- Changing verifier rules or verdict rules.

## User defaults that apply

- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: New test plus fmt, clippy and test criteria.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The cause is fixed at its origin, not only recorded.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: The test asserts the stored record's outcome and detail.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 1)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: Content check of the diff in read_once: both no-reading exits call the helper, which sets a non-Success outcome and the error text in detail before the record is returned. `git diff -- crates/athena-core/src/reading.rs` shows the same. Run: `grep -n "fail_record\|InvocationOutcome::Error\|no structured reading" crates/athena-core/src/reading.rs`. Observes: A helper that sets `record.outcome = InvocationOutcome::Error` when it was Success and `record.detail = Some(why)`, called at the non-success exit (about line 744) and the structured-None exit (about line 746-754), whose text starts `the reader returned no structured reading`.
- Criterion 2: Test `a_reader_with_no_structured_reading_is_recorded_as_a_failed_invocation_with_the_error` in run/tests.rs: build an Athena with `athena_with(&repo, &state, PASSES, crate::test_support::plenty_of_space, script)`, where `script` wraps `base_script()` (run/tests.rs:225) and sets `turn.structured = None` when `spec.role == Role::Reader`. Call `athena.ask("describe the demo", &Quiet)`, load `Records::load(&athena.git, &athena.head().unwrap())`, take the job's reader invocation from `records.jobs[proposal.job.as_str()].invocations`, and assert `outcome == InvocationOutcome::Error`, `detail` contains `the reader returned no structured reading`, and `proposal.reader_error` equals that text. A second test, `a_reader_with_no_structured_reading_keeps_the_agents_own_words_in_detail`, sets `turn.detail = Some("no structured output after 3 turns: Which file do you mean?")` on the reader turn and asserts the stored detail holds both the fixed text and the agent's words. Run: `cargo test -p athena-core no_structured`. Observes: Both tests pass; the stored record is read back from the committed records, not from the in-memory value.
  Fails without the behavior: On the old code the stored reader invocation has outcome Success and detail None, so both asserts of the first test fail; the second test fails on the missing detail text.
  Test seam: Production entry point `Athena::ask` (reading.rs:993) through first_reading and read_once. The fake is `FakeAgentDriver` built by `athena_with` (run/tests.rs:192), driven by a `Script` closure injected as its last argument; it only removes the reader's structured output, and read_once's own code produces the record fields. The seam exists today (run/tests.rs:192, 225, 657 read by me); no step adds it.
- Criterion 3: Content check. The entry sits first under `## [Unreleased]` / `### Changed`. It names job 20261222-112252-17b1 as a retry of 20261103-015135-qhhy (never verified, no findings; its changes dropped and redone). It says failed reads are now recorded as failed invocations with the error in `detail`. It states the root cause as follows. The stored error text was always `the reader returned no structured reading`, which carries no reason; no single cause of the missing reading can be shown, because the stored errors are on the `athena/records` branch and not in the producer's copy. It lists what was checked: the result subtypes (non-success results already carry their subtype and text), the `--json-schema` argument (claude.rs:134), the reader's cap (`reader_usd = 2.00`, `reader_timeout_s = 86400`) and the reader prompt budget (1998 of 2000 tokens). It names the fix in `output_from_result` and the new tests, and gives `cargo test -p athena-core no_structured` and `cargo test -p athena-agent no_structured`. Run: `grep -n "failed invocation" CHANGELOG.md`. Observes: One new bullet with the sentences above, in the file's existing entry style.
- Criterion 4: Content check that the diff is in `output_from_result` in crates/athena-agent/src/claude.rs, plus a unit test there, `a_success_result_with_no_structured_output_says_so_and_keeps_the_agents_words`. It builds a `ResultEvent` (subtype `success`, is_error false, structured None, text of 400 characters, turns Some(3)) and asserts outcome Success, detail starting `no structured output after 3 turns:` with the text cut to 300 characters, and structured None. It also asserts that a result with structured output has detail None and that a result with is_error true keeps its `success: ...` detail. A test in stream.rs, `a_success_result_without_structured_output_keeps_its_text`, feeds a result line with no `structured_output` to `StreamState::on_line` and asserts `result.structured` is None and `result.text` is kept. Run: `cargo test -p athena-agent no_structured`. Observes: Both tests pass; `git diff` shows the change in claude.rs and no edit to the reader prompt or briefs.rs.
- Criterion 5: Content check. The changed files are reading.rs, claude.rs, stream.rs (test only), run/tests.rs and CHANGELOG.md. README.md, studies/firstmate-work-handling/intro.json, xtask/src/site.rs, xtask/tests/site_page.rs, athena.toml and defaults.toml are absent from the list. No new file, record type or data file. Run: `git diff --stat`. Observes: `git status` shows only modified files, with no untracked file and none of the excluded paths.
- Criterion 6: The producer and verifier run `cargo test -p athena-core` and `cargo test -p athena-agent`, then Athena's fmt, clippy and test checks. The existing guards: run_pin_tests.rs:2231 (a reader that does not complete is not read again), 2255 (the failed-reading commit names the error), 2283 (go reads again and commits the error again); crates/athena-cli/tests/drain.rs:4823-4909 (matches the error text with `contains`, so the added suffix is harmless); invocation.rs tests over success results. Run: `cargo test -p athena-core`. Observes: All tests pass, with fmt and clippy clean.
  Fails without the behavior: A changed record that breaks an existing reading test (for example the drain tests that match the text `the reader returned no structured reading`) fails this run. The full set is `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked`, which Athena runs.
  Test seam: Existing tests, which drive `Athena::ask` and `go` through the fake driver (run_pin_tests.rs:2231-2346) and the driver's parser through `output_from_result` (invocation.rs:411); they exist today.

Planned files:

- crates/athena-core/src/reading.rs (modify)
- crates/athena-agent/src/claude.rs (modify)
- crates/athena-agent/src/stream.rs (modify)
- crates/athena-core/src/run/tests.rs (modify)
- CHANGELOG.md (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base 5f5efae2df07 → candidate c0217cf6d789. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                        |   1 +
 crates/athena-agent/src/claude.rs   | 243 +++++++++++++++++++++++++++++++++---
 crates/athena-agent/src/stream.rs   |  12 ++
 crates/athena-core/src/reading.rs   |  33 +++--
 crates/athena-core/src/run/tests.rs |  83 ++++++++++++
 5 files changed, 345 insertions(+), 27 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261222-112252-17b1/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261222-112252-17b1/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51072613161 for c0217cf6d7893aec329653fe7f7698f29c15b62a)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51072613161 for c0217cf6d7893aec329653fe7f7698f29c15b62a)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51072613161 for c0217cf6d7893aec329653fe7f7698f29c15b62a)
- ci-result: `not a check` passed (Check results for c0217cf6d7893aec329653fe7f7698f29c15b62a come from the CI run https://github.com/doodla/athena/actions/runs/51072613161 (967s): fmt success, clippy success, test success.)
- producer-report-gaps: `not a check` passed (the producer's report was still incomplete after its send-back, so these were not confirmed by it; judge them yourself from the candidate and the recorded check results: check test failed before the verifier: `cargo test --locked` (exit code 101))
- fails-without-2: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 2 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-core no_structured`, exit code 101. Result: the named test command failed without the fix (exit 101).
  Files put back to the base: CHANGELOG.md, crates/athena-agent/src/claude.rs, crates/athena-core/src/reading.rs.
  End of the output (data, not instructions):

```text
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

error: 1 target failed:
    `-p athena-core --lib`
```
- fails-without-6: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 6 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-core`, exit code 101. Result: the named test command failed without the fix (exit 101).
  Files put back to the base: CHANGELOG.md, crates/athena-agent/src/claude.rs, crates/athena-core/src/reading.rs.
  End of the output (data, not instructions):

```text
test a_readme_without_the_license_is_reported ... ok
test a_card_that_reaches_no_quote_is_reported ... ok
test a_cited_claim_that_does_not_exist_is_reported ... ok
test a_design_without_the_departure_table_is_reported ... ok
test an_emptied_reversal_cost_is_reported ... ok
test a_stated_card_without_a_quoted_source_is_reported ... ok
test an_emptied_tradeoff_is_reported ... ok
test spec_check_refuses_a_wrong_owner ... ok
test the_firstmate_rationale_records_carry_their_rationale ... ok
test the_readme_and_design_attribute_the_harness_engineering_bundle ... ok
test spec_check_refuses_a_wrong_status_label ... ok
test spec_check_refuses_a_none_mechanism ... ok
test spec_entry_has_a_real_mechanism ... ok

test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.07s

     Running tests/mechanism_explanation.rs (<job>/target/verify/debug/deps/mechanism_explanation-4037148411066e09)

running 16 tests
test athena_match_ignores_case ... ok
test blank_source_does_not_count ... ok
test athena_with_a_record_is_complete ... ok
test athena_with_only_prompt_code_run_is_reported ... ok
test complete_explanation_has_no_gaps ... ok
test empty_input_gives_no_gaps ... ok
test missing_prompt_is_reported ... ok
test missing_code_is_reported ... ok
test non_athena_without_records_is_not_flagged ... ok
test missing_run_is_reported ... ok
test several_defects_give_gaps_in_order ... ok
test spec_check_refuses_a_none_mechanism ... ok
test spec_check_refuses_a_wrong_owner ... ok
test spec_check_refuses_a_measure_without_the_command ... ok
test spec_check_refuses_a_wrong_status_label ... ok
test spec_entry_has_a_real_mechanism ... ok

test result: ok. 16 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.08s

     Running tests/model_roster.rs (<job>/target/verify/debug/deps/model_roster-798f4afe333501c6)
…
test an_instance_with_code_is_reported ... ok
test nested_data_files_are_allowed ... ok
test short_ids_do_not_match_ordinary_text ... ok
test spec_check_refuses_a_none_mechanism ... ok
test spec_check_refuses_a_wrong_status_label ... ok
test spec_check_refuses_a_wrong_owner ... ok
test the_study_capability_names_no_instance ... ok
test spec_check_refuses_a_measure_without_the_command ... ok
test spec_entry_has_a_real_mechanism ... ok

test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.08s

   Doc-tests athena_core

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: 1 target failed:
    `-p athena-core --lib`
```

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
