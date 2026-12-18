# Job 20261109-152932-6mak: verify "Keep the original request's goal in a 'try again on' retry"

## Request (verbatim)

> Make a 'try again on <job>' retry keep the original request's goal and deliverables. The retry seed in crates/athena-core/src/reading/retry.rs carries the introspection's proposed_request, and readers have adopted it as the retry's whole scope. Retry 20261108-041939-fqaz of 20261108-023649-67f6 wrote 'its skill work is dropped and not retried here' and did only the formatting fix. Retry 20261109-075131-e5cg of 20261017-205554-zaj2 was 'narrowed as its introspection proposed' and left part of the original request to an unqueued follow-up. Fix: in the seed text and the reader brief, label the introspection's proposal as a prevention to add, not a replacement for the original request. Add a reading check that refuses a retry reading whose criteria drop an outcome of the original request, unless a recorded correction from the user drops it. Add a test with a fixture where the proposal is narrower than the original request; the test must fail without the change.
> 
> Acceptance:
> - The change is made as described: A 'try again on' retry takes the failed job's review proposal as its scope and drops the user's original request
> - No unrelated behavior changes; the existing tests pass
> - fmt, clippy and test pass
> 
> Files: crates/athena-core/src/reading/retry.rs

## Reading (accepted by the user)

Retry readings (e.g. jobs 20261108-041939-fqaz, 20261109-075131-e5cg) adopted the introspection's proposed_request as the whole scope. The seed text and reader brief will label it a prevention to add, not a replacement for the original request. A new reading check refuses a retry reading whose criteria drop an original outcome without a recorded user correction.

Assumptions:
- Goal and audience: the reader agent and the user who types 'try again on <job>' and expects the original request done; the verifier judges the check and the test.
- Code survey: read crates/athena-core/src/reading/retry.rs (earlier_attempt_with, retry_introspection, retry_cause build RetryCause), crates/athena-core/src/reading/checks.rs (check_prior_result_and_scope, which checks job id named, scope listed, files accounted for), crates/athena-context/src/briefs/reader.rs (RetryCause, retry_cause_section, which prints 'Proposed next request, the starting point for this retry'), and crates/athena-cli/src/commands.rs (athena retry seeds from proposed_request). No new record or data file is added, so check_record_file and AnyRecord are untouched.
- The seed text is the 'Proposed next request, the starting point for this retry' wording in the reader brief section, and the proposal text carried by RetryCause. 'Retry' here means a request of the form 'try again on <job>'.
- The 'prior request outcomes' are the carried EarlierAttempt.request and reading_criteria; a dropped outcome is a prior criterion with no matching reading criterion or out_of_scope item. Matching is a conservative text/path overlap, not semantic. A recorded correction in EarlierAttempt.corrections that mentions the dropped item exempts it.
- The check is added to checks.rs and called where check_prior_result_and_scope is called; the request names only retry.rs, but the fix needs reader.rs and checks.rs, which are listed.
- Prompt files are untouched because the reader prompt has 2 tokens of headroom; the wording lives in Rust brief code.
- Governance files (athena.toml, defaults.toml, workflows) need no change.

## Acceptance criteria

1. [content] crates/athena-context/src/briefs/reader.rs no longer calls the proposal 'the starting point for this retry'; the section says the proposed request is a prevention to add on top of the original request, which stays the goal and deliverables (check with git diff).
2. [content] The seed wording in crates/athena-core/src/reading/retry.rs and in crates/athena-cli/src/commands.rs (if it carries the proposal) labels the proposal the same way (git diff).
3. [content] crates/athena-core/src/reading/checks.rs adds a check, called with check_prior_result_and_scope, that refuses a retry reading whose criteria drop an outcome of the earlier attempt's original request, unless an entry in the attempt's corrections drops it. The refusal names the dropped outcome.
4. [behavior] A new test uses a fixture whose proposed_request is narrower than the original request (like job 20261108-041939-fqaz's formatting-only proposal against a skills request). It checks that a reading covering only the proposal is refused, that one covering both is accepted, and that one dropping an outcome with a correction that drops it is accepted. Run cargo test; the refusal assertion fails when the new check is reverted.
5. [behavior] Earlier tests keep passing (cargo test, recorded check), including crates/athena-cli/tests/retry.rs and the existing check_prior_result_and_scope tests. Athena's recorded fmt, clippy and test checks pass on the final tree.
6. [behavior] The change refuses more readings and the higher refusal rate is intended: expected 5% of newly refused readings, because only retry readings that drop an original outcome without a user correction are affected. The replay passes no earlier attempts, so it cannot measure this.
7. [content] CHANGELOG.md has an entry under Unreleased recording the change.

## Expected deliverables

- crates/athena-core/src/reading/retry.rs (modify)
- crates/athena-core/src/reading/checks.rs (modify)
- crates/athena-context/src/briefs/reader.rs (modify)
- crates/athena-core/src/reading.rs (modify)
- crates/athena-cli/tests/retry.rs (modify)
- crates/athena-cli/src/commands.rs (modify)
- CHANGELOG.md (modify)

## Out of scope

- Fixes to the earlier jobs' own work: job 20261108-041939-fqaz (landed, formatting fix kept as is, its timed-out-work finding not addressed here), 20261108-023649-67f6 (skills work not redone) and 20261109-075131-e5cg (its study-pinning work not redone). None had files changed here.
- Changing which introspections can seed a retry, or the loosens-a-gate filter.
- Changes to prompt files, athena.toml, defaults.toml or workflows.
- Semantic or model-based matching of outcomes; the check is a conservative text match.

## User defaults that apply

- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: Criteria require a failing-without test and passing fmt, clippy and test.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: The test exercises the refusal on a narrower-proposal fixture.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: Fix both the seed text and the brief, and add a check, rather than one case.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 3)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: Read `git diff -- crates/athena-context/src/briefs/reader.rs`: the label at reader.rs:92 is replaced by 'Proposed next request, a prevention to add on top of the original request (the earlier job's request above stays the goal and deliverables), not a replacement for it:', `earlier_attempt_section` gains the generic sentence and prints the original outcomes the retried job's reading no longer lists. The cli tests read the brief the fake reader was actually given (`Model::last_brief`, tests/retry.rs:39-41): the seeded retry brief contains 'prevention to add on top of the original request' and not 'the starting point for this retry'; the plain unseeded retry brief holds the generic sentence and none of 'Prevention' or 'Proposed next request' (the existing absence assertion at tests/retry.rs:568-572 stays); the chain test's brief holds the heading and the root's outcome. Run: `cargo test -p athena-cli --test retry original_outcome`. Observes: The cli tests pass; the diff shows the label replaced and grep finds 'starting point for this retry' nowhere in the repository.
- Criterion 2: Read the diff: the doc comments of `retry_introspection`/`retry_cause` (retry.rs), `Athena::retry` (reading.rs) and `commands::retry` (commands.rs) carry the same label ('a prevention to add on top of the original request, not a replacement for it'). commands.rs:26-40 prints no proposal text (only a fallback note), so only its doc comment changes; the seed carried by `RetryCause.proposed_request` is unchanged data. README.md and the help text are not in the diff (decision 7). Run: `git diff -- crates/athena-core/src/reading/retry.rs crates/athena-cli/src/commands.rs crates/athena-core/src/reading.rs`. Observes: The same label in each file and no change in what `athena retry` prints or stores.
- Criterion 3: Read the diff of checks.rs: `check_original_request_kept`, its helpers (`terms`, union match, drop-cue sentences with the negation guard), one `step!(check_original_request_kept(reading, attempt))` line right after the `check_prior_result_and_scope` step, and a doc comment with the root cause, 'This check refuses more readings; the higher refusal rate is intended', 'expected 5% of newly refused readings' and the replay note. The corpus run shows the new step has a refusing case and nothing bypasses `refusing_check`. The refusal text names every dropped outcome, says the proposal is a prevention to add, and says a user correction drops an outcome only with a line that says `drop` and quotes it. Run: `cargo test -p athena-core --test refusal_corpus`. Observes: The corpus tests pass with the new step: `every_acceptance_check_has_a_refusing_corpus_case` (refusal_corpus.rs:3292), `no_check_bypasses_refusing_check` (:3719), `corpus_covers_the_listed_input_forms`, and the new case ids of decision 8 with `check_original_request_kept` as the refusing check in (a), (d), (e). I cannot run it; I cite only the case ids and tests I read or add.
- Criterion 4: Unit tests in reading.rs (names contain 'original_outcome') on a fixture shaped like job 20261108-041939-fqaz: an `EarlierAttempt` with `original_outcomes` = ['[content] skills/review.md describes the review steps', '[behavior] cargo fmt --check passes'] and a proposal narrower than the original (formatting only). (a) a reading with only the formatting criterion is refused through `refusing_check` as `check_original_request_kept` and the error names the skills outcome; (b) a reading with both is accepted; (c) the skills outcome moved into `out_of_scope` and the summary, with no criterion, is refused; (d) formatting-only accepted when `attempt.corrections` holds 'Drop the skills review work, only fix formatting.'; (e) accepted when only `retry_corrections` holds that line; (f) refused when a correction mentions the skills outcome with no drop cue; 'Drop the skills work' (fewer than half the terms) is refused; (g) refused for 'Only touch skills/review.md; do not change README', for the negated 'Do not drop skills/review.md' and for 'Ignore the clippy warnings in skills/review.md'; (h) 'README.md has a Usage section' stays dropped when only 'README.md ends with a greeting line' is present; (i) a follow-up prior in `referenced` is never checked, and no `original_outcomes`, a declining reading or a question reading pass; (j) records built with `closed_job`/`records_of_jobs` (reading.rs:1624-1679) and a stored reading: a job stopped as a misread gives empty `original_outcomes` from the production `earlier_attempt`, and its retry reading dropping those criteria is accepted; (k) chain A (skills + formatting) -> B (formatting only, with correction 'drop the skills review work') -> 'try again on B': the root's skills outcome is in `original_outcomes`, a formatting-only reading is refused without B's correction and accepted with it; (l) a Correction n = 0 on the retry job's own record is found by `with_retry_corrections` and exempts the outcome; (m) `readingless_correction` returns the Correction and Intervention for a retry job with a known class and no n = 0, and None when n = 0 exists, when the request is not a retry, or when the class is unknown. Two cli tests in tests/retry.rs: `a_retry_that_drops_an_original_outcome_is_refused_until_covered_or_corrected` (original reading has 'README.md ends with a greeting line' and 'README.md has a Usage section'; the original job is rejected and introspected with a formatting-only `proposed_request`; `athena.retry` reads the narrow reading twice (read and re-read), so it returns a proposal with no reading and a `reader_error` naming the Usage criterion; `athena.correct(job, 'drop the README.md usage section', ..)` is accepted and `Records::load` then shows `correction-0` for the job with that text and an Intervention naming the job (the gate accepted both); a second `athena.correct` with an unrelated line is accepted with the narrow reading, so the recorded line, not the live one, exempts it; a second scenario where the reader returns both outcomes is accepted with no correction) and `a_retry_of_a_retry_keeps_the_original_outcomes_and_shows_them` (a retry J2 narrowed through a correction is rejected and introspected; the brief of 'try again on J2' holds the heading and the Usage outcome; its narrow reading is accepted through J2's recorded correction, and refused when the reader returns a reading with a different topic). Run: `cargo test --workspace --locked original_outcome`. Observes: All pass. Reverting the check (removing the `step!` line or making the function return Ok) makes the refusal assertions fail: the rule-name assertions in (a), (c), (f), (g), (h), (k), the cli `reader_error` assertion and the corpus cases (a), (d), (e).
  Fails without the behavior: With the `step!(check_original_request_kept(..))` line removed or the function returning Ok, the proposal-only reading is accepted: unit (a) `refusing_check` returns None, the cli `retry` returns a proposal with a reading and no `reader_error`, and corpus case (a) expects a refusal that does not come. Adding 'ignore', 'only' or 'do not' to the cue list makes (g) pass wrongly and fail. Dropping the `correct` record write makes the cli second `correct` step refused again and the chain test refused. Dropping the live push makes the first cli `correct` stay refused.
  Test seam: Production entry points: `refusing_check` (checks.rs:521), `earlier_attempt` (retry.rs:11), `Athena::retry` (reading.rs:1279), `Athena::correct` (reading.rs:1341), `readingless_correction` (new, plan step 3). Unit tests pass hand-built `EarlierAttempt` and `Reading` through the existing helpers `scoped_reading` (reading.rs:4219) and `prior()` (:4274) and build records with the existing `closed_job`/`records_of_jobs` (:1624-1679); a stored reading for (j), (k), (m) is added in the test module by plan step 7. The cli tests use the existing fake reader `Model::script`/`Scenario` (tests/retry.rs:43-111) with `common::reading` and `common::naming_earlier_jobs` (common/mod.rs:317-357), wrapped by a test-local script that rewrites only the Reader's structured output (full reading when the brief has no '# Earlier attempt', narrow reading when it has, both switched by a flag), injected through `fx.athena(..)`; the check, the record write and the gate are production. All seams exist today; `original_outcomes`, `retry_corrections` and the helper are added by plan steps 2-4.
- Criterion 5: Run the three recorded checks, then the targeted suites: `cargo test -p athena-cli --test retry`, `cargo test -p athena-core reading::tests::` (the existing `check_prior_result_and_scope` tests, reading.rs:4312-4975), `cargo test -p athena-core --test refusal_corpus`, `cargo test -p athena-context`, `cargo test -p athena-cli --test budgets`. Existing retry tests keep passing because their fake reader returns one fixed reading (`default_reading`, common/mod.rs:359-368) for original and retry, so each retry keeps every original criterion, and `naming_earlier_jobs` changes only the summary. The core fixtures were read for finding 5: `base_script` returns one fixed criterion (run/tests.rs:225-249); `naming_the_retried_job` (run/tests.rs:2295-2316) rewrites only `reading['summary']` of later reads; the scripts that vary criteria only add (`script_editing` :3944-3950 on every read; the limit script :5428-5444 adds LIMIT on reads at or after `limit_from`; `with_behavior_criteria` :6558-6566 on every read) or replace criterion 0 identically on every read (:11029), so no retry reading there drops a criterion; the misread re-read tests retry a misread job, whose `original_outcomes` is empty. The remaining core call sites (scope_guard.rs, run/mod.rs, run_pin_tests.rs, lifecycle.rs) are covered by `cargo test --locked`; a fixture whose retry criteria differ is aligned, the check is never loosened. New and old tests keep functions short because `reading_rs_functions_stay_under_the_function_limit` (code_health.rs:1903, MAX_FN_LINES = 200 at :41) measures reading.rs; `correct` is 140 lines today. Run: `cargo test --locked`. Observes: All pass, with `cargo fmt --all --check` and `cargo clippy --all-targets --locked -- -D warnings` clean.
  Fails without the behavior: If the check refused a retry whose reading repeats the original criteria, existing tests such as `a_retry_brief_carries_the_result_and_scope_and_a_reading_without_them_is_refused` (tests/retry.rs:231) would fail, since their reader returns the same criteria for original and retry. If the misread skip were missing, the pin.rs re-read tests in run/tests.rs would fail. If a Correction n = 0 broke the gate or a consumer, the new cli `correct` step would fail at `commit_records`.
  Test seam: Entry points are the real test suites and the existing seams: the cli `Model`/`Script` harness, the `prior()`/`earlier()` fixtures and the records helpers. Nothing new is injected.
- Criterion 6: A test modeled on `prior_result_refusal_is_declared_intended` (reading.rs:4776). It calls `replay_declaration` on the text 'The change refuses more readings and the higher refusal rate is intended: expected 5% of newly refused readings' and asserts the share is 5. It reads the doc comment of `check_original_request_kept` with `include_str!("reading/checks.rs")` and asserts it carries 'This check refuses more readings; the higher refusal rate is intended', 'expected 5% of newly refused readings' and the note that the replay passes no earlier attempts (replay.rs:51-55), so the 5% is an expectation, not a measurement. It asserts CHANGELOG.md carries the same phrases. Run: `cargo test -p athena-core original_request_refusal_is_declared_intended`. Observes: The test passes and the declared share parses as 5.
  Fails without the behavior: If the checks.rs doc loses the sentence or the replay note, or CHANGELOG.md loses the phrases, the test fails; if the criterion text stops parsing as a 5% share, `replay_declaration` returns another share and the assertion fails.
  Test seam: Production entry point `replay_declaration` (used at reading.rs:4785) with a hand-built `Criterion`; it exists. The doc and CHANGELOG are read with `include_str!`, as the existing test does; the new test is added in plan step 7.
- Criterion 7: Read the diff: one item under `## [Unreleased]` (Added) naming the request, the root cause (the retry seed carried the proposal as the whole scope and no check compared a reading with the original request), the fix (brief wording and printed outcomes, `check_original_request_kept`, `original_outcomes`, `retry_corrections`, the recorded n = 0 correction in `correct`), the declared 'expected 5% of newly refused readings', the limits (text overlap only; a short drop line sharing fewer than half of an outcome's terms does not exempt it; a second line given to a job with no reading is live only, with a printed note; 'skip'/'drop' of a constraint can still exempt; README.md and the help text are unchanged; the replay cannot measure the share) and the tests. Run: `git diff -- CHANGELOG.md`. Observes: The entry exists under Unreleased and the criterion 6 test finds its phrases.

Planned files:

- crates/athena-core/src/reading/retry.rs (modify)
- crates/athena-core/src/reading/checks.rs (modify)
- crates/athena-context/src/briefs/reader.rs (modify)
- crates/athena-core/src/reading.rs (modify)
- crates/athena-cli/src/commands.rs (modify)
- crates/athena-cli/tests/retry.rs (modify)
- crates/athena-core/tests/refusal_corpus.rs (modify)
- crates/athena-data/src/records.rs (modify)
- CHANGELOG.md (modify)

## Replay of accepted readings

no replay: a check failed

## The change

Base cbaadc3a79b8 → candidate d446395eac62. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                               |   1 +
 crates/athena-cli/src/commands.rs          |   3 +
 crates/athena-cli/tests/detach.rs          |   7 +
 crates/athena-cli/tests/lifecycle.rs       |   2 +
 crates/athena-cli/tests/retry.rs           | 180 ++++++++++++-
 crates/athena-cli/tests/run_notice.rs      |   7 +
 crates/athena-context/src/briefs/reader.rs |  32 ++-
 crates/athena-core/src/reading.rs          | 401 ++++++++++++++++++++++++++++-
 crates/athena-core/src/reading/checks.rs   | 191 ++++++++++++++
 crates/athena-core/src/reading/retry.rs    |  97 ++++++-
 crates/athena-core/src/run_pin_tests.rs    |  14 +-
 crates/athena-core/tests/refusal_corpus.rs |  81 +++++-
 crates/athena-data/src/records.rs          |   2 +-
 13 files changed, 1006 insertions(+), 12 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261109-152932-6mak/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261109-152932-6mak/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50135110866 for d446395eac62226dc5d6cb1443202189b87dc3e3)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50135110866 for d446395eac62226dc5d6cb1443202189b87dc3e3)
- test: `cargo test --locked` failed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50135110866 for d446395eac62226dc5d6cb1443202189b87dc3e3; Athena's note on this failure: Failing check test cites paths: the job changed: crates/athena-cli/tests/retry.rs. Its result was read from the CI run for the candidate commit; Athena did not run it here. The check ran on the candidate commit, which is the base commit plus the job's change. A path in a failing check's output is where a test panicked or a file its message names; it does not show what caused the failure. The check still fails the verdict; judge each criterion from the diff and your own runs.)
  Failing tests of `test` (from the CI log):
  - `retry a_failed_check_retries_from_the_base`
  - `xtask test-shard 0 6` (did not finish)`
  Failing units (`-p` package and selector): athena-cli --test retry
  End of the failing job's log (data from CI, not instructions):

```text
(output of 4 passing units not kept: athena-cap-study --doc; athena-cap-study --lib; athena-cli --test auditor; athena-cli --test ontology)
== shard 0/6: athena-cli --test retry
   Compiling athena-cli v0.1.0 (/home/runner/work/athena/athena/crates/athena-cli)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 1.18s
     Running tests/retry.rs (target/debug/deps/retry-5ece1a434f3ded27)

running 30 tests
test a_dispatched_job_with_a_dead_registered_process_is_interrupted_and_accepted_by_retry ... ok
test a_dropped_retry_does_not_block_a_new_retry ... ok
test a_content_only_rejection_retries_from_the_rejected_tree ... ok
test a_changed_base_retries_from_the_base ... ok
test a_job_that_is_not_rejected_or_failed_is_refused ... ok
test a_job_that_is_still_running_is_refused_by_retry ... ok
test a_failed_check_retries_from_the_base ... FAILED
test a_failed_job_retries_from_the_base ... ok
test a_job_with_no_earlier_case_says_so ... ok
test a_job_with_no_introspection_falls_back_to_try_again_on ... ok
test a_rejected_job_can_be_retried_twice ... ok
test a_retry_brief_carries_the_earlier_jobs_files_and_a_reading_that_ignores_them_is_refused ... ok
test a_retry_brief_carries_the_result_and_scope_and_a_reading_without_them_is_refused ... ok
test a_second_retry_of_an_interrupted_job_is_refused_naming_the_first ... ok
test a_retry_that_drops_an_original_outcome_is_refused_until_covered_or_corrected ... ok
test a_retry_starts_from_the_introspection_and_shows_earlier_cases_and_tried_preventions ... ok
test an_idle_producer_reporting_already_done_fails_with_the_kind_and_evidence ... ok
test a_stale_job_can_be_retried ... ok
test a_seeded_retry_that_changes_nothing_goes_on_with_the_seeded_candidate ... ok
test a_retry_of_a_narrowed_retry_keeps_and_shows_the_original_outcomes ... ok
test an_idle_producer_reporting_blocked_fails_with_the_blocker ... ok
test an_idle_producer_reporting_gave_up_fails_with_the_reason ... ok
test an_idle_producer_reporting_nothing_fails_naming_the_missing_no_change_field ... ok
test an_interrupted_job_is_tried_again_with_its_original_request ... ok
test an_unseeded_run_whose_producer_changes_nothing_still_fails ... ok
test an_unmet_behavior_criterion_retries_from_the_base ... ok
test the_retry_command_takes_a_job_and_the_same_options_as_ask ... ok
test status_shows_retried_as_and_no_retry_hint ... ok
test status_names_the_follow_up_of_a_rejected_retry ... ok
test retrying_a_login_expiry_stop_resumes_from_the_kept_work ... ok

failures:

---- a_failed_check_retries_from_the_base stdout ----

thread 'a_failed_check_retries_from_the_base' (23131) panicked at crates/athena-cli/tests/retry.rs:1184:5:
assertion `left == right` failed: first run, its send-back, and the retry
  left: 2
 right: 3
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    a_failed_check_retries_from_the_base

test result: FAILED. 29 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 66.36s

error: test failed, to rerun pass `-p athena-cli --test retry`

(output of 8 passing units not kept: athena-cli --test status_role_need; athena-core --test comparison; athena-core --test mechanism_explanation; athena-gate --doc; athena-git --lib; xtask --bin xtask; +2 more)
error: shard 0 of 6: 1 of 13 units failed: athena-cli --test retry
##[error]Process completed with exit code 1.
```
- ci-result: `not a check` passed (Check results for d446395eac62226dc5d6cb1443202189b87dc3e3 come from the CI run https://github.com/doodla/athena/actions/runs/50135110866 (1174s): fmt success, clippy success, test failure.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: A new test uses a fixture whose proposed_request is narrower than the original request (like job 20261108-041939-fqaz's formatting-only proposal against a skills request). It checks that a reading covering only the proposal is refused, that one covering both is accepted, and that one dropping an outcome with a correction that drops it is accepted. Run cargo test; the refusal assertion fails when the new check is reverted.; Earlier tests keep passing (cargo test, recorded check), including crates/athena-cli/tests/retry.rs and the existing check_prior_result_and_scope tests. Athena's recorded fmt, clippy and test checks pass on the final tree.)
- fails-without-4: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 4 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test --workspace --locked original_outcome`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/commands.rs, crates/athena-context/src/briefs/reader.rs, crates/athena-core/src/reading.rs, crates/athena-core/src/reading/checks.rs, crates/athena-core/src/reading/retry.rs, crates/athena-data/src/records.rs.
  End of the output (data, not instructions):

```text
     |                            ^^^^^^^^^^^^^^^^^ unknown field
     |
     = note: available fields are: `introspection`, `job`, `request`, `failed`, `findings` ... and 11 others

error[E0609]: no field `original_outcomes` on type `athena_context::briefs::EarlierAttempt`
    --> crates/athena-core/src/reading.rs:5072:18
     |
5072 |                 .original_outcomes
     |                  ^^^^^^^^^^^^^^^^^ unknown field
     |
     = note: available fields are: `introspection`, `job`, `request`, `failed`, `findings` ... and 11 others

error[E0425]: cannot find function `with_retry_corrections` in this scope
    --> crates/athena-core/src/reading.rs:5105:25
     |
5105 |         let unchanged = with_retry_corrections(&attempt, &records, &retry_id);
     |                         ^^^^^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `with_retry_corrections` in this scope
    --> crates/athena-core/src/reading.rs:5114:23
     |
5114 |         let checked = with_retry_corrections(&attempt, &records, &retry_id);
     |                       ^^^^^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0609]: no field `retry_corrections` on type `athena_context::briefs::EarlierAttempt`
    --> crates/athena-core/src/reading.rs:5120:21
     |
5120 |             attempt.retry_corrections.is_empty(),
     |                     ^^^^^^^^^^^^^^^^^ unknown field
     |
     = note: available fields are: `introspection`, `job`, `request`, `failed`, `findings` ... and 11 others

error[E0425]: cannot find function `readingless_correction` in this scope
    --> crates/athena-core/src/reading.rs:5139:13
     |
5139 |             readingless_correction(&records, &retry, &request, "drop the skills work").unwrap();
     |             ^^^^^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `readingless_correction` in this scope
    --> crates/athena-core/src/reading.rs:5149:17
     |
5149 |         assert!(readingless_correction(&records, &retry, "add a thing", "x").is_none());
     |                 ^^^^^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `readingless_correction` in this scope
    --> crates/athena-core/src/reading.rs:5151:17
     |
5151 |         assert!(readingless_correction(&records, &retry, &unknown, "x").is_none());
     |                 ^^^^^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `readingless_correction` in this scope
    --> crates/athena-core/src/reading.rs:5154:17
     |
5154 |         assert!(readingless_correction(&records, &retry, &request, "second").is_none());
     |                 ^^^^^^^^^^^^^^^^^^^^^^ not found in this scope

Some errors have detailed explanations: E0425, E0609.
For more information about an error, try `rustc --explain E0425`.
error: could not compile `athena-core` (lib test) due to 18 previous errors
warning: build failed, waiting for other jobs to finish...
```
- fails-without-5: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 5 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test --locked`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/commands.rs, crates/athena-context/src/briefs/reader.rs, crates/athena-core/src/reading.rs, crates/athena-core/src/reading/checks.rs, crates/athena-core/src/reading/retry.rs, crates/athena-data/src/records.rs.
  End of the output (data, not instructions):

```text
   Compiling athena-cli v0.1.0 (<job>/revert/crates/athena-cli)
   Compiling athena-core v0.1.0 (<job>/revert/crates/athena-core)
error[E0609]: no field `original_outcomes` on type `EarlierAttempt`
    --> crates/athena-core/tests/refusal_corpus.rs:2369:17
     |
2369 |         attempt.original_outcomes = vec![
     |                 ^^^^^^^^^^^^^^^^^ unknown field
     |
     = note: available fields are: `introspection`, `job`, `request`, `failed`, `findings` ... and 11 others

For more information about this error, try `rustc --explain E0609`.
error: could not compile `athena-core` (test "refusal_corpus") due to 1 previous error
warning: build failed, waiting for other jobs to finish...
```
- fails-without-6: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 6 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-core original_request_refusal_is_declared_intended`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/commands.rs, crates/athena-context/src/briefs/reader.rs, crates/athena-core/src/reading.rs, crates/athena-core/src/reading/checks.rs, crates/athena-core/src/reading/retry.rs, crates/athena-data/src/records.rs.
  End of the output (data, not instructions):

```text
     = note: available fields are: `introspection`, `job`, `request`, `failed`, `findings` ... and 11 others

error[E0425]: cannot find function `with_retry_corrections` in this scope
    --> crates/athena-core/src/reading.rs:5105:25
     |
5105 |         let unchanged = with_retry_corrections(&attempt, &records, &retry_id);
     |                         ^^^^^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `with_retry_corrections` in this scope
    --> crates/athena-core/src/reading.rs:5114:23
     |
5114 |         let checked = with_retry_corrections(&attempt, &records, &retry_id);
     |                       ^^^^^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0609]: no field `retry_corrections` on type `athena_context::briefs::EarlierAttempt`
    --> crates/athena-core/src/reading.rs:5120:21
     |
5120 |             attempt.retry_corrections.is_empty(),
     |                     ^^^^^^^^^^^^^^^^^ unknown field
     |
     = note: available fields are: `introspection`, `job`, `request`, `failed`, `findings` ... and 11 others

error[E0425]: cannot find function `readingless_correction` in this scope
    --> crates/athena-core/src/reading.rs:5139:13
     |
5139 |             readingless_correction(&records, &retry, &request, "drop the skills work").unwrap();
     |             ^^^^^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `readingless_correction` in this scope
    --> crates/athena-core/src/reading.rs:5149:17
     |
5149 |         assert!(readingless_correction(&records, &retry, "add a thing", "x").is_none());
     |                 ^^^^^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `readingless_correction` in this scope
    --> crates/athena-core/src/reading.rs:5151:17
     |
5151 |         assert!(readingless_correction(&records, &retry, &unknown, "x").is_none());
     |                 ^^^^^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `readingless_correction` in this scope
    --> crates/athena-core/src/reading.rs:5154:17
     |
5154 |         assert!(readingless_correction(&records, &retry, &request, "second").is_none());
     |                 ^^^^^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0609]: no field `original_outcomes` on type `EarlierAttempt`
    --> crates/athena-core/tests/refusal_corpus.rs:2369:17
     |
2369 |         attempt.original_outcomes = vec![
     |                 ^^^^^^^^^^^^^^^^^ unknown field
     |
     = note: available fields are: `introspection`, `job`, `request`, `failed`, `findings` ... and 11 others

For more information about this error, try `rustc --explain E0609`.
error: could not compile `athena-core` (test "refusal_corpus") due to 1 previous error
warning: build failed, waiting for other jobs to finish...
Some errors have detailed explanations: E0425, E0609.
For more information about an error, try `rustc --explain E0425`.
error: could not compile `athena-core` (lib test) due to 18 previous errors
```

## Failing tests from the CI run

Athena read these failing tests from the CI log of the run it reused. Run only the failing tests (`cargo test -p <crate> <name>`) unless you have a reason to run more; do not rerun the whole suite to find them.

A name has the form `<binary> <test>`: the binary is the library crate (`athena_core`), an integration-test file, or `doc-tests <crate>`. The failing-units line gives the `-p` package and the selector for it (`--lib`, `--test <file>`, `--doc`), so the command reads `cargo test -p athena-core --lib <test>`. A name in parentheses means the list is incomplete: run the whole unit or shard it names.

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
