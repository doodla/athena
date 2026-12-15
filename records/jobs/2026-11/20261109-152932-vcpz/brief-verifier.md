# Job 20261109-152932-vcpz: verify "Show a failed job's producer report to its introspection"

## Request (verbatim)

> Make the review (introspection) of a failed job see why the producer stopped. Today event_of_job in crates/athena-core/src/introspect.rs builds the event from the job title, outcome.reason and verification details only. When a job fails with no verification, the outcome reason only points to the producer report. Job 20261017-205554-zaj2's producer said plainly that it stopped because the base lacked a schema that an earlier job was meant to add. Its introspection 20261109-075105-011b still said 'the cause of the empty run is not recorded', blamed job size, and filed the job under an existing failure class. That led to root-cause job 20261109-075120-7zqw, which was rejected because its premise did not fit the job, and it narrowed retry 20261109-075131-e5cg. Fix: when a failed job has a final producer report, put that report's summary, open issues and desires into the event, redacted and bounded in length. Add a test with a no-change producer report and show the stated reason reaches the introspection input. The test must fail without the change.
> 
> Acceptance:
> - The change is made as described: The review of a failed job sees only the outcome reason, not the producer's stated reason for stopping, so it guesses a cause and queues fixes for the wrong one
> - No unrelated behavior changes; the existing tests pass
> - fmt, clippy and test pass
> 
> Files: crates/athena-core/src/introspect.rs

## Reading (accepted by the user)

In event_of_job (crates/athena-core/src/introspect.rs), when a failed job has a final producer report on its candidate, add the report's summary, open issues, desires and no-change detail to the event text, redacted and clipped. A new test with a no-change report shows the stated reason reaches the introspection input and fails without the change. The audience is the introspection run and the maintainers who read its output.

Assumptions:
- Code survey: read crates/athena-core/src/introspect.rs (event_of_job at about line 1579, failure_details, pre_verdict_block, clip, TEXT_CAP, DETAIL_CAP, the test helpers producer_report and athena_with_candidate) and crates/athena-data/src/records.rs (ProducerReport with summary, open_issues, desires and no_change; Candidate.producer_report). The entry point is introspect_job, which calls event_of_job, and the event goes to introspect and the answer schema. No record or data file is added, so no record validation or round-trip test changes.
- The report is read from job_records.candidate.producer_report, which run/candidate.rs stores even when there is no change, so the no-change case is covered without touching run code.
- Jobs 20261017-205554-zaj2, 20261109-075120-7zqw and 20261109-075131-e5cg are cited only as the evidence of the failure. Their candidates are not retried or changed here, and none of their files are deliverables.
- Goal: the introspection of a failed job sees why the producer stopped, so it stops guessing the cause. The audience is the introspection model and the maintainers who read its records.
- The producer report is already redacted when stored, but the event text is redacted again for safety. Block text uses the same caps as the verification details. The existing introspection redactor may already cover the event, and the producer should use whichever fits.

## Acceptance criteria

1. [content] In crates/athena-core/src/introspect.rs, event_of_job appends a producer-report block to the event's what for a Failed job when candidate.producer_report is present. The block holds the summary, each open issue, each desire and the no_change detail, bounded with the existing clip, TEXT_CAP and DETAIL_CAP helpers and passed through the redactor. The diff shows this.
2. [content] A failed job with no report keeps the same what as before (title and outcome reason, plus failure_details when verification exists). failure_details and the Rejected path are unchanged in the diff, and no other file changes except CHANGELOG.md.
3. [behavior] A new unit test in introspect.rs builds a failed job with no verification and a candidate whose producer_report has no_change (kind blocked, detail naming a missing schema from an earlier job). It asserts that this detail and the summary appear in the event what, and that an over-long open issue is clipped. Run cargo test -p athena-core introspect; the test passes.
4. [behavior] The new test fails without the change: with the report block removed from event_of_job, cargo test -p athena-core introspect fails on the new test's assertion. Athena's recorded fails-without check shows this.
5. [content] A secret-shaped string in the report's summary or desires is absent from the event text, shown by a test assertion or by the redaction call in the diff.
6. [behavior] The recorded fmt, clippy and test checks on the final tree pass, and the existing introspect tests still pass.

## Expected deliverables

- crates/athena-core/src/introspect.rs (modify)
- CHANGELOG.md (modify)

## Out of scope

- Changing the producer or its report format, the outcome reason text, or run/candidate.rs
- Changing failure_details, rejected-job handling, or the failure-class logic
- Retrying or redoing jobs 20261017-205554-zaj2, 20261109-075120-7zqw or 20261109-075131-e5cg, or re-running their introspections
- Prompt files, athena.toml, defaults.toml and workflows

## User defaults that apply

- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: New unit test for the change; fmt, clippy and test criteria
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: The test asserts the stated reason reaches the event text and fails without the change
- public: Everything committed is public: no secrets, credentials, or personal data, and transcripts are redacted. Here: The report text is redacted before it enters the event
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 1)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: Read the diff of `event_of_job` and of the new `producer_report_block` in introspect.rs. Run: `git diff -- crates/athena-core/src/introspect.rs`. Observes: `event_of_job` loads `head` once and, only for OutcomeState::Failed with `candidate.producer_report` Some, appends the string `producer_report_block` returns. The helper takes the summary, the first DETAIL_CAP open issues and desires and the no_change kind and detail, calls `redact_all` once, clips each string with `clip(.., TEXT_CAP)`, and writes the `more(total)` line for each list past the cap.
- Criterion 2: The new tests (c) and (d) assert `what` exactly. (c): a Failed job with no candidate, one whose candidate has `producer_report: None`, and one whose report has an empty summary, no lists and no_change None, each give `what == ": the producer made no change"` (the title is empty in the fixture, as `starts_with(": verification failed")` at 2857 shows). (d): a Rejected job whose report has a summary and a no_change gives exactly `": verification failed"`. `git diff --stat` shows only introspect.rs and CHANGELOG.md, and the diff shows no hunk in `failure_details`, `pre_verdict_block` or the Rejected arm. The module and function doc rewording is comment text only. Run: `cargo test -p athena-core introspect`. Observes: All introspect tests pass, the equalities hold, and the diff is limited to the two files.
  Fails without the behavior: If the block were built for a Failed job with no report, or for a Rejected job, `a_failed_job_without_a_report_keeps_the_old_text` and `a_rejected_job_event_has_no_report_block` would fail on their equality assertions with `what`. If `failure_details` or the Rejected path changed, `an_event_carries_the_unmet_criterion_and_the_major_finding` (2840) and the pre-verdict tests (2936-2990) would fail.
  Test seam: Production entry point: `Athena::event_of_job` (introspect.rs:1579), called as `what_of_with` does (2872-2879). Fixture: `athena_with_outcome` over a tempdir git repo with the stored outcome and candidate records committed (extension of `athena_with_candidate`, 2202-2265). The records are injected as committed files, and no double stands in for the logic. The helper's new parameters are added by plan step 3; `candidate_with` (2902) and `producer_report` (2881) exist.
- Criterion 3: Unit test `a_failed_job_event_carries_the_producers_stated_reason` in introspect.rs. Fixture: state Failed, reason 'the producer made no change', no verification, athena.toml and defaults.toml committed, and a candidate whose report has summary 'Stopped: the base has no ledger schema', no_change kind `blocked` with detail 'the base lacks the ledger schema that job 20261017-100000-abcd was to add', one desire, and nine open issues: the first is 2000 'x' and the rest are 'issue 2' to 'issue 9'. It calls `event_of_job` and asserts on `what`. Run: `cargo test -p athena-core introspect`. Observes: The test passes. `what` starts with ': the producer made no change'. It contains the summary, the no_change detail with the kind (`blocked`) and the desire. The long open issue appears as 400 'x' followed by '...' and not as 401 'x'. 'issue 8' appears, 'issue 9' does not, and the line '- (1 more not shown)' appears. 'Failed checks' does not appear.
  Fails without the behavior: With the report block missing from `event_of_job`, `what` is only the title and the outcome reason. `a_failed_job_event_carries_the_producers_stated_reason` then fails at its first assertion, that `what` contains the no_change detail (the base lacks the schema that an earlier job was to add).
  Test seam: Production entry point: `Athena::event_of_job` (introspect.rs:1579), called through the new `what_of_failed` helper in the style of `what_of_with` (2872). Guards and preconditions: a Failed outcome, a stored candidate record with `producer_report` Some, and athena.toml and defaults.toml at head, which the lazy redactor reads. Fixture: tempdir git repo from `athena_with_outcome(OutcomeState::Failed, "the producer made no change", None, Some(candidate_with(Some(report))), true)`, injected as committed record files. The `FakeAgentDriver` at 2248 is never called by `event_of_job`. The helper and `what_of_failed` are added by plan step 3; `candidate_with` and `producer_report` exist today.
- Criterion 4: The same test as criterion 3. Its assertions check for report text that exists in no other part of `what` (the outcome reason is only 'the producer made no change'), so they hold only when the block is appended. Run: `cargo test -p athena-core introspect`. Observes: With the change the test passes. With the production lines reverted and the test kept, it fails on the detail assertion and the rest of the module is green.
  Fails without the behavior: Athena's recorded fails-without run keeps the test and takes the `producer_report_block` call out of `event_of_job`. The first assertion of `a_failed_job_event_carries_the_producers_stated_reason`, that `what` contains the no_change detail, then panics, so `cargo test -p athena-core introspect` exits 101. Every other introspect test passes in that run.
  Test seam: The same as criterion 3. The revert removes only the production lines, so the fixture, the helper and the test exist in both runs. `event_of_job` is the production entry point, and the injected input is the committed candidate record.
- Criterion 5: Unit test `the_report_text_in_an_event_is_redacted`. It builds the token at run time as `["gh","p_"].concat()` plus 'Zq8rT2vK9mW4xN7bP3cH6jL1sD5fG0aYuE2i' (the form at reading.rs:2262-2266), so no secret-shaped literal is written in a file. The summary is `format!("key {token}")`; one desire is `format!("use {token}")`; a second desire is 390 'y', a space and the token, so the 400-character cut falls inside the token. It calls `event_of_job` on the Failed fixture with committed config. The redaction is the production `Redactor` with the real gitleaks, as in the tests at introspect.rs:2372 and reading.rs:2260. Run: `cargo test -p athena-core introspect`. Observes: `!what.contains(&token)`, `!what.contains(&token[..8])`, and `what.contains("[secret:github-pat]")`. The diff also shows `redact_all` before `clip`.
  Fails without the behavior: If the `redact_all` call is removed, the token stays in `what` and `the_report_text_in_an_event_is_redacted` fails at `!what.contains(&token)`. If the clip ran before the redaction, the 390-character desire would be cut inside the token and a fragment such as `ghp_Zq8r` would remain, and the fragment assertion would fail.
  Test seam: The same entry point and fixture as criterion 3. The redactor is the production one, built inside `event_of_job` through `JobConfig::at` and `Athena::redactor` (lib.rs:284) from the committed athena.toml, so it is no double. The gitleaks binary is already needed by the existing tests at 2372 and 2423, so the test runs where they run.
- Criterion 6: Athena records the three checks on the final tree; the verifier runs them as three whole commands, `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked`. It also runs `cargo test -p athena-core introspect` for the existing introspect tests and `cargo test -p athena-cli --test introspection` for the callers of `introspect_job`. Run: `cargo test --locked`. Observes: Each command exits 0. The existing introspect tests (`what_of`, `what_of_with` and the pre-verdict tests) pass unchanged. The cli introspection tests (introspect_job at tests/introspection.rs:1124, 1546, 1548 and 1584) pass because their Failed jobs hold `producer_report: None` (1165) and their Rejected jobs get no block.
  Fails without the behavior: Without the change the recorded `test` check is red: the two new tests (`a_failed_job_event_carries_the_producers_stated_reason`, `the_report_text_in_an_event_is_redacted`) panic and `cargo test --locked` exits 101. Two mutations of the change would also turn existing tests red. First, an eager `JobConfig::at` at the top of `event_of_job`: `an_event_carries_the_unmet_criterion_and_the_major_finding` (2840) and the pre-verdict tests (2936-2990) panic at `.unwrap()`, because their fixture has no athena.toml (capability.rs:37). Second, a report block for a report with nothing to show: `a_failed_job_without_a_report_keeps_the_old_text` fails. A formatting slip in the new code fails `cargo fmt --all --check`, and an unused value or too many arguments fails clippy `-D warnings`.
  Test seam: Production entry points, all existing and read in the code: `Athena::event_of_job` (introspect.rs:1579) through `what_of` (2830) and `what_of_with` (2872) over the tempdir repo from `athena_with_candidate` (2202), which keeps its signature; and `Athena::introspect_job` (1398) through `setup(...)` in crates/athena-cli/tests/introspection.rs, a fixture that commits athena.toml (line 377). The `go` path (run/mod.rs:451) reaches the same function in the run tests. The injected input is committed records in a git repo, and the model driver double is `FakeAgentDriver`, which stands in only for the model and not for the logic under test. No new seam is needed for this criterion; the new tests' helper is added by step 3.

Planned files:

- crates/athena-core/src/introspect.rs (modify)
- CHANGELOG.md (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base f77b3f1e4193 → candidate ebab454fb411. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                         |   1 +
 crates/athena-core/src/introspect.rs | 266 ++++++++++++++++++++++++++++++++---
 2 files changed, 244 insertions(+), 23 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261109-152932-vcpz/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261109-152932-vcpz/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49631104324 for ebab454fb411b2177908f96fd2c02aff1cab7dd2)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49631104324 for ebab454fb411b2177908f96fd2c02aff1cab7dd2)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49631104324 for ebab454fb411b2177908f96fd2c02aff1cab7dd2)
- ci-result: `not a check` passed (Check results for ebab454fb411b2177908f96fd2c02aff1cab7dd2 come from the CI run https://github.com/doodla/athena/actions/runs/49631104324 (897s): fmt success, clippy success, test success.)
- fails-without-2: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 2, 3, 4, 5 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-core introspect`, exit code 101. Result: the named test command failed without the fix (exit 101).
  Files put back to the base: CHANGELOG.md, crates/athena-core/src/introspect.rs.
  End of the output (data, not instructions):

```text
running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 19 filtered out; finished in 0.00s

     Running tests/context_compression.rs (<job>/target/verify/debug/deps/context_compression-6112e9d39a3b55ee)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 5 filtered out; finished in 0.00s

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

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 25 filtered out; finished in 0.00s

     Running tests/study_instance_split.rs (<job>/target/verify/debug/deps/study_instance_split-a2e1dc8e0fea8c56)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 12 filtered out; finished in 0.00s

error: 1 target failed:
    `-p athena-core --lib`
```
- fails-without-6: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 6 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test --locked`, exit code 101. Result: the named test command failed without the fix (exit 101).
  Files put back to the base: CHANGELOG.md, crates/athena-core/src/introspect.rs.
  End of the output (data, not instructions):

```text
running 16 tests
test athena_with_a_record_is_complete ... ok
test athena_match_ignores_case ... ok
test blank_source_does_not_count ... ok
test athena_with_only_prompt_code_run_is_reported ... ok
test empty_input_gives_no_gaps ... ok
test complete_explanation_has_no_gaps ... ok
test missing_prompt_is_reported ... ok
test non_athena_without_records_is_not_flagged ... ok
test several_defects_give_gaps_in_order ... ok
test missing_code_is_reported ... ok
test missing_run_is_reported ... ok
test spec_check_refuses_a_none_mechanism ... ok
test spec_check_refuses_a_wrong_owner ... ok
test spec_check_refuses_a_wrong_status_label ... ok
test spec_check_refuses_a_measure_without_the_command ... ok
test spec_entry_has_a_real_mechanism ... ok

test result: ok. 16 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.11s

     Running tests/model_roster.rs (<job>/target/verify/debug/deps/model_roster-4f4dca6fdb90909f)

running 4 tests
test jev_is_the_gateway_model ... ok
test spec_entry_has_a_real_mechanism ... ok
test a_copy_without_haiku_is_refused_by_the_loader ... ok
test the_repository_roles_cover_opus_sonnet_and_haiku ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/refusal_corpus.rs (<job>/target/verify/debug/deps/refusal_corpus-6e4ac01af7df59cb)

running 25 tests
test approve_request_has_the_generators_shapes ... ok
test ambiguous_name_changelog_and_decision ... ok
test defined_terms_decision_and_changelog ... ok
test defined_terms_replay_over_the_cited_jobs ... ok
test corpus_cases_get_the_expected_outcome ... ok
test corpus_covers_the_listed_input_forms ... ok
…
   Doc-tests athena_git

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests athena_score

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests athena_testkit

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: 1 target failed:
    `-p athena-core --lib`
```

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
