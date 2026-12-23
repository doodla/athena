# Job 20261222-150253-pgjv: verify "Refuse duplicate hand retries of a failed job unless --force"

## Request (verbatim)

> try again on 20261103-134819-0e5f

## Reading (accepted by the user)

Retry of job 20261103-134819-0e5f, which was dispatched but never verified and left no findings or candidate. Redo it from the base: hand retry, re-ask and follow-up commands refuse when a linked retry is queued or running or the failure review is pending. `--force` allows a second retry and records an intervention, and `athena status` shows the state. The audience is the person running Athena by hand.

Assumptions:
- Previous job 20261103-134819-0e5f: it was dispatched and never verified. It recorded no findings and no candidate files, so there is nothing to keep or drop. All 8 of its deliverables are re-listed here, and its out_of_scope items are kept: automatic retry behaviour (drain, steward) does not change, and nothing under records/ changes, including the named introspection file.
- Code survey: crates/athena-core/src/reading.rs (`retry`, `queue_retry` and `retry_request` at about lines 1364-1441, which hold the shared guards: line pause, `retries_by_job`, `retry_target`, preflight); crates/athena-core/src/reading/retry.rs (`retries_by_job` at line 246); crates/athena-cli/src/main.rs (`Command::Retry { job, yes, json }` at about line 1289); crates/athena-cli/src/commands.rs (`ask` at line 7, `retry` at line 34, `correct` at line 254); crates/athena-data/src/records/core.rs (a `RecordKind::Intervention` kind at about line 197). The guard goes in `retry_request`, which both the interactive and the `--yes` queued path call. Today `retry_request` refuses a repeat retry only for an interrupted (dispatched) job. The new rule widens that to failed jobs and adds the pending-review case.
- Existing code: the guard extends `retry_request` and reuses `retries_by_job` in crates/athena-core/src/reading/retry.rs. Status display extends crates/athena-core/src/status.rs. The intervention record reuses the existing Intervention record kind in crates/athena-data/src/records/core.rs. The producer must find how a pending failure review is represented (steward or introspection records in crates/athena-core/src/steward.rs) and reuse that, not add a parallel check.
- Hand commands in scope: `athena retry`, plus any other hand command that calls the shared retry or follow-up path in reading.rs. The producer checks `correct`, `ask` and the `go` family. Each such command gets `--force` and routes through the one guard.
- A `retry` of a retry of a failed job counts as linked to the original through `retries_by_job` and `retry_target`.
- Refusals: this change refuses more hand retries by design. Expected 10% of newly refused readings, since these are mostly duplicates of an already-queued retry.
- Term failure review pending: Athena's own post-failure review of the job (steward or introspection) has been requested and has no result recorded yet. The producer takes the exact definition from the existing record flow.

## Acceptance criteria

1. [behavior] A test in crates/athena-cli/tests/retry.rs has a retry for a failed job already queued. The hand retry is refused, the error names the existing retry id, and the job and record set is unchanged. `cargo test` runs it.
2. [behavior] A test where the failure review of the failed job is pending shows the hand retry refused with a message saying the review is pending, and nothing queued. `cargo test` runs it.
3. [behavior] A test with no linked retry and no pending review shows the hand retry queuing a proposal exactly as before. `cargo test` runs it, and the existing tests in crates/athena-cli/tests/retry.rs still pass.
4. [behavior] A test where `--force` is given with a retry already queued shows a second retry queued and an intervention record written. `cargo test` runs it.
5. [behavior] A test in crates/athena-core/src/status.rs shows `athena status` for a failed job printing 'failure review pending' when the review is pending, and the queued retry id when one is queued. `cargo test` runs it.
6. [content] The diff adds `--force` to Command::Retry in crates/athena-cli/src/main.rs and to every other hand command that queues a retry, re-ask or follow-up. The guard sits once in `retry_request` or its shared path in crates/athena-core/src/reading.rs, not copied per command.
7. [content] The diff touches no automatic retry path. The drain and steward retry behaviour in crates/athena-core/src/steward.rs is unchanged, except for any read-only helper the guard needs. CHANGELOG.md records the change. Nothing under records/ changes.
8. [content] This change refuses more hand retries by design: expected 10% of newly refused readings. Past readings are refused because a retry was already queued or running, or because the failure review was pending.
9. [behavior] `cargo fmt --check`, `cargo clippy` and `cargo test` pass, or a recorded Athena check on the final tree passed.

## Expected deliverables

- crates/athena-core/src/reading.rs (modify)
- crates/athena-cli/src/main.rs (modify)
- crates/athena-cli/src/commands.rs (modify)
- crates/athena-core/src/status.rs (modify)
- crates/athena-cli/tests/retry.rs (modify)
- CHANGELOG.md (modify)
- crates/athena-data/src/records/core.rs (modify)
- crates/athena-core/src/steward.rs (modify)
- crates/athena-core/src/reading/retry.rs (modify)

## Out of scope

- Automatic retry behaviour (drain, steward) does not change.
- Edits to anything under records/, including records/introspections/2026-11/20261101-102346-0dyj.json.
- Changes to athena.toml, defaults.toml or the CI workflows.

## User defaults that apply

- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: Each of the four acceptance cases gets a test, and fmt, clippy and test must pass.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: Criteria check the refusal, the unchanged queue and the written intervention, not that flags or types exist.
- mechanism: Rules that matter are enforced by mechanism, or explicitly marked prose-only. Here: The rule is enforced in the shared path in code, not in prose.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: A single guard in `retry_request`, not a per-command copy.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 2)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: Run the filtered tests. Library test `hand_retry_refuses_a_second_retry_of_a_failed_job_naming_the_first`: `setup`, `reject` a job, `queue_retry_by_hand(&job, false)` queues retry R1; record `fx.head()` and the request-job count; then `queue_retry_by_hand(&job, false)` and `retry_by_hand(&job, false)` must both be Err; a plain `athena.queue_retry(&job)` in the same fixture still succeeds. Binary test `cli_retry_refuses_a_second_retry_of_a_failed_job_naming_the_first`: after the in-process first retry is queued and the tree is committed, run `athena retry <job>` nested; `cli_ask_refuses_a_second_retry_by_a_re_ask_naming_the_first` runs `athena ask "Try Again On <job>."`. Also `hand_retry_refuses_a_retry_of_a_retry_against_the_original`: reject F, retry it by hand, run the retry to rejection, queue a hand retry R2 of that retry, then `queue_retry_by_hand(F)` and `queue_retry_by_hand(R1)` are refused naming R2, and after `athena.close(R2)` a hand retry is allowed again. Run: `cargo test -p athena-cli --test retry refuses_a_second`. Observes: Each library error contains R1's id, the job id, 'Nothing was started' and '--force'; `fx.head()` and the request-job count are unchanged. Each binary run exits non-zero, stderr names R1 and the job, and the scratch repository's request-job count equals the one it was copied with. In the chain test the error names R2. The automatic `queue_retry` still queues, which shows the guard is hand-only.
  Fails without the behavior: Without the guard the second call queues a new job: the Err assertion, the id-in-message assertion and the head and job-count equality all fail, and the binary exits 0.
  Test seam: Production entry points `Athena::queue_retry_by_hand`, `retry_by_hand`, `ask_by_hand` and the binary's `commands::retry` and `commands::ask`. Fixture: `Fixture`, `setup`, `reject` (exist, tests/retry.rs:103-145) and a new `nested(root, scratch, args)` helper copied from detach.rs:105-121. The by-hand methods and the helper are added by plan steps 3, 4 and 7. No double stands in for the logic: the fake agent only answers the reader and the introspection.
- Criterion 2: Three tests. (A) `hand_retry_refuses_during_the_running_failure_review`: two `Athena` handles on one `Fixture`; handle 1 runs `go` on a job that is rejected (the scenario deletes README.md); its fake script, on the introspection prompt, registers a live sleeper under `spec.job` and `spec.role.as_str()`, calls handle 2's `retry_by_hand` and `queue_retry_by_hand` (unforced) and records the errors and `head()` before and after, then unregisters. After `go` returns, handle 2's `retry_by_hand` succeeds. (B) `hand_retry_refuses_while_the_failure_review_is_pending`: `reject(..., introspect=false)`; write an `athena_core::introspect::Event` (trigger Rejection, job = the job) as JSON into `introspect_pending_dir()/job-<id>.json`; assert `pending_introspections()` lists it; both hand calls are Err; with `registry().stop_all()` first the error is the kill-switch text, not 'pending'; after `start`, `model.say_with(answer)` and `athena.run_pending_introspections(...)` the file is gone and `retry_by_hand` succeeds. (C) `cli_retry_refuses_while_the_failure_review_is_pending`: create `scratch/state/introspect-pending/` first, write the event file there, run `athena retry <job>` nested. Run: `cargo test -p athena-cli --test retry failure_review`. Observes: In (A) and (B) both unforced calls are Err with text containing 'failure review', the job id and 'pending', and the head is unchanged; with the switch on the text contains 'kill switch'; after the review records, the same call succeeds in the same fixture, which shows the refusal came from the guard. (C) exits non-zero with the same text and the scratch request-job count unchanged.
  Fails without the behavior: Without the pending-review check the first call in each test succeeds and moves the head, so the 'pending' assertion fails; without the live-window part (A) fails while (B) passes; without the kill-switch-first order the switch-on assertion in (B) fails.
  Test seam: Entry points `retry_by_hand`, `queue_retry_by_hand`, `jobs_with_pending_review` (plan steps 2 to 4). Pending state is the real queue directory and the real registry directory of the fixture's state dir (`introspect_pending_dir`, state.rs:108; `registry()`, state.rs:102). The test writes the same `Event` struct `defer` serialises (introspect.rs:944, 1649). The only double is the fake driver's script, which emulates the registration the real driver makes (claude.rs:732) from the real spec; the guard, the record lookup and the queue read are production code.
- Criterion 3: Run the whole file. New test `hand_retry_with_nothing_linked_queues_as_before`: after `reject(...)`, `retry_by_hand(&job, false)` and `athena.retry(&job)` in a second fixture give the same stored request text ('try again on <job>'), the same job state (Proposed), the same seeded flag, and `Records.interventions` is unchanged. The same file holds every existing test, among them `a_rejected_job_can_be_retried_twice` (:1329), `a_second_retry_of_an_interrupted_job_is_refused_naming_the_first` (:1111), `a_queued_retry_of_an_interrupted_job_is_listed_once_and_a_second_is_refused` (:1138) and `a_dropped_retry_does_not_block_a_new_retry` (:1264). Also `hand_re_ask_with_no_job_keeps_the_existing_error` and `hand_re_ask_of_a_job_that_is_not_failed_keeps_the_existing_error`. Run: `cargo test -p athena-cli --test retry`. Observes: The new test passes and every existing test in the file still passes. `cargo test -p athena-core` also passes, which shows the library `retry` and `queue_retry` callers (run/tests.rs, scope_guard.rs, run_pin_tests.rs) see no change.
  Fails without the behavior: If the guard also ran for `Automatic` callers, `a_rejected_job_can_be_retried_twice` and the scope_guard tests would fail; if it refused with nothing linked or pending, the new test would fail.
  Test seam: Entry point `retry_by_hand` over the existing fixture; the existing tests are the regression demonstration. `retry_by_hand` is added by plan step 4.
- Criterion 4: Tests `hand_retry_with_force_queues_a_second_retry_and_records_an_intervention` (library), `cli_retry_with_force_queues_a_second_retry_and_records_an_intervention` and `cli_ask_with_force_queues_a_second_retry_and_records_an_intervention`. Library: queue R1 with `queue_retry_by_hand(&job, false)`, note `interventions.len()`, call `queue_retry_by_hand(&job, true)` and `ask_by_hand("try again on <job>", true)`; then with the pending event file written call `retry_by_hand(&job, true)`. Binary: `athena ask --later --force "try again on <job>"` and `athena retry <job> --force --json`, nested, over a copy that already holds R1; each is first run without `--force` and refused. Run: `cargo test -p athena-cli --test retry with_force`. Observes: Forced calls return Ok with a job id different from R1. The records show two or more retries of the job. `Records.interventions` grew by exactly one per forced call, with category `overrode-decision`, source `observed`, job = the new retry, and `what` naming R1 (or the pending review). `athena.status().next` has no 'follow up' line for it. A forced call with nothing linked or pending writes no intervention. The binary runs exit 0 and the scratch records hold the new request and the intervention.
  Fails without the behavior: Without the force branch the second call is refused and the Ok assertion fails; without `record_override` the intervention count does not grow; if `commands::retry` dropped `force` the binary run exits non-zero.
  Test seam: Entry points `queue_retry_by_hand`, `retry_by_hand`, `ask_by_hand`, `queue_by_hand`, `record_override` (plan steps 3 and 4) and the binary's `--force` flag (step 6). The intervention is written by the real `commit_records` and read back with `Records::load`; no double.
- Criterion 5: In status.rs tests add `a_failed_job_shows_its_pending_review_and_its_queued_retry`. Use `crate::code_health::tests::set_up()` and `commit_in_tree` to commit a failed job F (job record plus an `Outcome` record with state Failed, as in the builder at status.rs:2559) and, separately, a queued request R with text 'try again on F'. Write an `Event` file for F into `athena.state.introspect_pending_dir()`. Call the real `athena.status()` and read `next`. Then: remove the file (no pending line); commit a Recorded rejection/failure introspection for F with the file present (no pending line); commit an Outcome that closes R (no retry line); register a live sleeper under F with the introspection role (pending line again). A second test over `failed_job_lines` with the `job(...)` and `records(...)` builders (status.rs:2517-2580) checks the skip of a retry already shown by `stopped_lines`. Run: `cargo test -p athena-core --lib failed_job_shows_its_pending_review`. Observes: With the file present, `next` holds a line containing F and 'failure review pending'; with R queued it holds a line containing F, R and 'queued'. With no file, a Recorded introspection, or R closed, the matching line is absent. A retry whose id already heads a `request <id>:` line gives no second line.
  Fails without the behavior: Without the new function the test does not compile; without the logic the line assertions fail.
  Test seam: Production entry point `Athena::status` (status.rs:1273) over a real repository, plus the new pure `failed_job_lines` (plan step 5). The pending set comes from the real queue directory and registry; no double.
- Criterion 6: Run the grep, then `grep -rn "hand_retry_override" crates/` and `grep -n "already has retry" crates/athena-cli/src` and `cargo test -p athena-cli --test retry the_retry_command_takes_a_job_and_the_same_options_as_ask`. The help test is extended to require `--force` in `retry --help` and `ask --help`. Run: `grep -n "force" crates/athena-cli/src/main.rs crates/athena-cli/src/commands.rs crates/athena-core/src/reading.rs crates/athena-core/src/reading/retry.rs`. Observes: `force` appears in `Command::Retry` and `Command::Ask` in main.rs, is passed through `commands::retry` and `commands::ask` to the `*_by_hand` methods, and `Command::Correct` and `Command::Go` have none. `hand_retry_override` is defined once in retry.rs and called from `retry_request` and `hand_text_override` only. The refusal text appears only under crates/athena-core and not in crates/athena-cli. The help test passes.
- Criterion 7: Read the diff, then run `cargo test -p athena-core` (scope_guard, steward, run tests) and `cargo test -p athena-cli --test drain` (automatic retry tests, among them `a_line_with_two_unlanded_attempts_gets_a_retry_naming_the_newest_failed_job` at tests/drain.rs:12519). Run: `git diff --stat`. Observes: The stat lists no file under records/, no athena.toml, defaults.toml or workflow, and no change in steward.rs, drain.rs, scope_guard.rs, run/pin.rs or records/core.rs. `retries_by_job` and `misread_successor` are unchanged. introspect.rs changes only by one constant, the use of it in `introspection_spec`, and two read-only methods. CHANGELOG.md has a new Unreleased entry. The drain and steward tests pass.
- Criterion 8: Read the new Unreleased 'Changed' entry. Run: `grep -n "10% of newly refused" CHANGELOG.md`. Observes: The entry states the root cause (the one retry guard covered only interrupted jobs, so a hand retry of a failed job with a retry queued or running, or while its review was pending, started the same work twice), the guard location (`hand_retry_override`, reached from `retry_request` and the by-hand ask wrappers), the hand-only scope, the two refusal reasons, `--force` and the intervention, the status lines, why records/core.rs and steward.rs are not edited, the limits (the pending window ends a moment before the record commits; a landed retry does not block; the chain scan blocks a retry of an ancestor), the tests, and 'expected 10% of newly refused readings', labelled an estimate that was not measured because records/ is absent from the producer's copy.
- Criterion 9: Run the three Athena checks on the final tree, then `cargo test -p athena-core --test refusal_corpus` and `cargo test -p athena-cli --test budgets`. I could not run any of them while planning, so no result is claimed. Run: `cargo fmt --all --check && cargo clippy --all-targets --locked -- -D warnings && cargo test --locked`. Observes: All three commands exit 0. The corpus and the budget tests pass unchanged: no prompt or brief text changes, so the budget lines in docs/system-facts.md stay as they are.
  Fails without the behavior: A formatting difference, a clippy warning (for example an unused `RetryBy` variant or an unused `Override` field) or any failing test makes the command exit non-zero.
  Test seam: The real cargo tools over the final tree; no double.

Planned files:

- crates/athena-core/src/reading/retry.rs (modify)
- crates/athena-core/src/reading.rs (modify)
- crates/athena-core/src/introspect.rs (modify)
- crates/athena-core/src/status.rs (modify)
- crates/athena-cli/src/main.rs (modify)
- crates/athena-cli/src/commands.rs (modify)
- crates/athena-cli/tests/retry.rs (modify)
- CHANGELOG.md (modify)

## Replay of accepted readings

no replay: a check failed

## The change

Base da080ed6da47 → candidate a4a14792cc85. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                            |   1 +
 crates/athena-cli/src/commands.rs       |  27 +-
 crates/athena-cli/src/main.rs           |  18 +-
 crates/athena-cli/tests/retry.rs        | 673 +++++++++++++++++++++++++++++++-
 crates/athena-core/src/introspect.rs    |  57 ++-
 crates/athena-core/src/reading.rs       |  84 +++-
 crates/athena-core/src/reading/retry.rs | 283 +++++++++++++-
 crates/athena-core/src/status.rs        | 290 ++++++++++++++
 8 files changed, 1406 insertions(+), 27 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261222-150253-pgjv/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261222-150253-pgjv/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51115518186 for a4a14792cc855cf5b22ced0f1469afd56b80eddc)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51115518186 for a4a14792cc855cf5b22ced0f1469afd56b80eddc)
- test: `cargo test --locked` failed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51115518186 for a4a14792cc855cf5b22ced0f1469afd56b80eddc; Athena's note on this failure: Failing check test cites paths: the job changed: crates/athena-cli/tests/retry.rs. Its result was read from the CI run for the candidate commit; Athena did not run it here. The check ran on the candidate commit, which is the base commit plus the job's change. A path in a failing check's output is where a test panicked or a file its message names; it does not show what caused the failure. The check still fails the verdict; judge each criterion from the diff and your own runs.)
  Failing tests of `test` (from the CI log):
  - `retry a_failed_check_retries_from_the_base`
  - `xtask test-shard 0 6` (did not finish)`
  Failing units (`-p` package and selector): athena-cli --test retry
  End of the failing job's log (data from CI, not instructions):

```text
test a_failed_check_retries_from_the_base ... FAILED
test a_failed_job_retries_from_the_base ... ok
test a_job_with_no_earlier_case_says_so ... ok
test a_job_with_no_introspection_falls_back_to_try_again_on ... ok
test a_queued_retry_of_an_interrupted_job_is_listed_once_and_a_second_is_refused ... ok
test a_rejected_job_can_be_retried_twice ... ok
test a_second_retry_of_an_interrupted_job_is_refused_naming_the_first ... ok
test a_retry_brief_carries_the_earlier_jobs_files_and_a_reading_that_ignores_them_is_refused ... ok
test a_retry_brief_carries_the_result_and_scope_and_a_reading_without_them_is_refused ... ok
test an_idle_producer_reporting_already_done_fails_with_the_kind_and_evidence ... ok
test a_stale_job_can_be_retried ... ok
test a_retry_starts_from_the_introspection_and_shows_earlier_cases_and_tried_preventions ... ok
test a_seeded_retry_that_changes_nothing_goes_on_with_the_seeded_candidate ... ok
test an_idle_producer_reporting_blocked_fails_with_the_blocker ... ok
test an_idle_producer_reporting_gave_up_fails_with_the_reason ... ok
test an_idle_producer_reporting_nothing_fails_naming_the_missing_no_change_field ... ok
test an_unseeded_run_whose_producer_changes_nothing_still_fails ... ok
test an_interrupted_job_is_tried_again_with_its_original_request ... ok
test cli_ask_refuses_a_second_retry_by_a_re_ask_naming_the_first ... ok
test cli_retry_refuses_a_second_retry_of_a_failed_job_naming_the_first ... ok
test an_unmet_behavior_criterion_retries_from_the_base ... ok
test cli_retry_refuses_while_the_failure_review_is_pending ... ok
test cli_ask_with_force_queues_a_second_retry_and_records_an_intervention ... ok
test hand_re_ask_with_no_job_keeps_the_existing_error ... ok
test hand_re_ask_of_a_job_that_is_not_failed_keeps_the_existing_error ... ok
test hand_re_ask_refuses_in_any_letter_case_with_trailing_punctuation ... ok
test hand_retry_of_an_interrupted_job_with_a_standing_retry_needs_force ... ok
test cli_retry_with_force_queues_a_second_retry_and_records_an_intervention ... ok
test hand_retry_refuses_a_second_retry_of_a_failed_job_naming_the_first ... ok
test hand_retry_refuses_during_the_running_failure_review ... ok
test hand_retry_refuses_a_retry_of_a_retry_against_the_original ... ok
test hand_retry_refuses_while_the_failure_review_is_pending ... ok
test status_names_the_follow_up_of_a_rejected_retry ... ok
test hand_retry_with_force_queues_a_second_retry_and_records_an_intervention ... ok
test the_retry_command_takes_a_job_and_the_same_options_as_ask ... ok
test retrying_a_login_expiry_stop_resumes_from_the_kept_work ... ok
test status_shows_retried_as_and_no_retry_hint ... ok
test hand_retry_with_nothing_linked_queues_as_before ... ok

failures:
error: test failed, to rerun pass `-p athena-cli --test retry`

---- a_failed_check_retries_from_the_base stdout ----

thread 'a_failed_check_retries_from_the_base' (23530) panicked at crates/athena-cli/tests/retry.rs:1010:5:
assertion `left == right` failed: first run, its send-back, and the retry
  left: 2
 right: 3
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    a_failed_check_retries_from_the_base

test result: FAILED. 43 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 84.05s


(output of 9 passing units not kept: athena-cli --test status_role_need; athena-context --doc; athena-core --test comparison; athena-core --test learnings_recorded; athena-git --lib; athena-testkit --doc; +3 more)
error: shard 0 of 6: 1 of 14 units failed: athena-cli --test retry
##[error]Process completed with exit code 1.
```
- ci-result: `not a check` passed (Check results for a4a14792cc855cf5b22ced0f1469afd56b80eddc come from the CI run https://github.com/doodla/athena/actions/runs/51115518186 (978s): fmt success, clippy success, test failure.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: A test in crates/athena-cli/tests/retry.rs has a retry for a failed job already queued. The hand retry is refused, the error names the existing retry id, and the job and record set is unchanged. `cargo test` runs it.; A test where the failure review of the failed job is pending shows the hand retry refused with a message saying the review is pending, and nothing queued. `cargo test` runs it.; A test with no linked retry and no pending review shows the hand retry queuing a proposal exactly as before. `cargo test` runs it, and the existing tests in crates/athena-cli/tests/retry.rs still pass.; A test where `--force` is given with a retry already queued shows a second retry queued and an intervention record written. `cargo test` runs it.; A test in crates/athena-core/src/status.rs shows `athena status` for a failed job printing 'failure review pending' when the review is pending, and the queued retry id when one is queued. `cargo test` runs it.; `cargo fmt --check`, `cargo clippy` and `cargo test` pass, or a recorded Athena check on the final tree passed.)
- fails-without-1: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 1 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli --test retry refuses_a_second`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/commands.rs, crates/athena-cli/src/main.rs, crates/athena-core/src/introspect.rs, crates/athena-core/src/reading.rs, crates/athena-core/src/reading/retry.rs, crates/athena-core/src/status.rs.
  End of the output (data, not instructions):

```text
1895 | /         for error in [
1896 | |             athena
1897 | |                 .ask_by_hand(&text, false, &Lines::default())
1898 | |                 .unwrap_err()
...    |
1909 | |             assert_refused_naming(&error, &job, &first);
1910 | |         }
     | |_________^ doesn't have a size known at compile-time
     |
     = help: the trait `Sized` is not implemented for `str`
note: required by an implicit `Sized` bound in `Option`
    --> /rustc/2d8144b7880597b6e6d3dfd63a9a9efae3f533d3/library/core/src/option.rs:597:0

error[E0599]: no method named `ask_by_hand` found for struct `athena_core::Athena` in the current scope
    --> crates/athena-cli/tests/retry.rs:1921:10
     |
1920 |       let error = athena
     |  _________________-
1921 | |         .ask_by_hand("try again on", false, &Lines::default())
     | |         -^^^^^^^^^^^ method not found in `athena_core::Athena`
     | |_________|
     |

error[E0599]: no method named `ask_by_hand` found for struct `athena_core::Athena` in the current scope
    --> crates/athena-cli/tests/retry.rs:1939:10
     |
1938 |       let error = athena
     |  _________________-
1939 | |         .ask_by_hand(&format!("try again on {proposed}"), true, &Lines::default())
     | |         -^^^^^^^^^^^ method not found in `athena_core::Athena`
     | |_________|
     |

error[E0599]: no method named `ask_by_hand` found for struct `athena_core::Athena` in the current scope
    --> crates/athena-cli/tests/retry.rs:1947:10
     |
1946 | /     athena
1947 | |         .ask_by_hand("add a greeting", true, &Lines::default())
     | |         -^^^^^^^^^^^ method not found in `athena_core::Athena`
     | |_________|
     |

error[E0599]: no method named `queue_retry_by_hand` found for struct `athena_core::Athena` in the current scope
    --> crates/athena-cli/tests/retry.rs:1993:10
     |
1992 |       let (first, _, _) = athena
     |  _________________________-
1993 | |         .queue_retry_by_hand(&job, false, &Lines::default())
     | |_________-^^^^^^^^^^^^^^^^^^^
     |
help: there is a method `queue_retry` with a similar name, but with different arguments
    --> crates/athena-core/src/reading.rs:1374:5
     |
1374 |     pub fn queue_retry(&self, job_ref: &str, ui: &dyn Ui) -> Result<(JobId, String, bool)> {
     |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

Some errors have detailed explanations: E0277, E0599.
For more information about an error, try `rustc --explain E0277`.
error: could not compile `athena-cli` (test "retry") due to 35 previous errors
warning: build failed, waiting for other jobs to finish...
```
- fails-without-2: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 2 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli --test retry failure_review`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/commands.rs, crates/athena-cli/src/main.rs, crates/athena-core/src/introspect.rs, crates/athena-core/src/reading.rs, crates/athena-core/src/reading/retry.rs, crates/athena-core/src/status.rs.
  End of the output (data, not instructions):

```text
     |
1895 | /         for error in [
1896 | |             athena
1897 | |                 .ask_by_hand(&text, false, &Lines::default())
1898 | |                 .unwrap_err()
...    |
1909 | |             assert_refused_naming(&error, &job, &first);
1910 | |         }
     | |_________^ doesn't have a size known at compile-time
     |
     = help: the trait `Sized` is not implemented for `str`
note: required by an implicit `Sized` bound in `Option`
    --> /rustc/2d8144b7880597b6e6d3dfd63a9a9efae3f533d3/library/core/src/option.rs:597:0

error[E0599]: no method named `ask_by_hand` found for struct `athena_core::Athena` in the current scope
    --> crates/athena-cli/tests/retry.rs:1921:10
     |
1920 |       let error = athena
     |  _________________-
1921 | |         .ask_by_hand("try again on", false, &Lines::default())
     | |         -^^^^^^^^^^^ method not found in `athena_core::Athena`
     | |_________|
     |

error[E0599]: no method named `ask_by_hand` found for struct `athena_core::Athena` in the current scope
    --> crates/athena-cli/tests/retry.rs:1939:10
     |
1938 |       let error = athena
     |  _________________-
1939 | |         .ask_by_hand(&format!("try again on {proposed}"), true, &Lines::default())
     | |         -^^^^^^^^^^^ method not found in `athena_core::Athena`
     | |_________|
     |

error[E0599]: no method named `ask_by_hand` found for struct `athena_core::Athena` in the current scope
    --> crates/athena-cli/tests/retry.rs:1947:10
     |
1946 | /     athena
1947 | |         .ask_by_hand("add a greeting", true, &Lines::default())
     | |         -^^^^^^^^^^^ method not found in `athena_core::Athena`
     | |_________|
     |

error[E0599]: no method named `queue_retry_by_hand` found for struct `athena_core::Athena` in the current scope
    --> crates/athena-cli/tests/retry.rs:1993:10
     |
1992 |       let (first, _, _) = athena
     |  _________________________-
1993 | |         .queue_retry_by_hand(&job, false, &Lines::default())
     | |_________-^^^^^^^^^^^^^^^^^^^
     |
help: there is a method `queue_retry` with a similar name, but with different arguments
    --> crates/athena-core/src/reading.rs:1374:5
     |
1374 |     pub fn queue_retry(&self, job_ref: &str, ui: &dyn Ui) -> Result<(JobId, String, bool)> {
     |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

Some errors have detailed explanations: E0277, E0599.
For more information about an error, try `rustc --explain E0277`.
error: could not compile `athena-cli` (test "retry") due to 35 previous errors
```
- fails-without-3: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 3 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli --test retry`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/commands.rs, crates/athena-cli/src/main.rs, crates/athena-core/src/introspect.rs, crates/athena-core/src/reading.rs, crates/athena-core/src/reading/retry.rs, crates/athena-core/src/status.rs.
  End of the output (data, not instructions):

```text
     |
1895 | /         for error in [
1896 | |             athena
1897 | |                 .ask_by_hand(&text, false, &Lines::default())
1898 | |                 .unwrap_err()
...    |
1909 | |             assert_refused_naming(&error, &job, &first);
1910 | |         }
     | |_________^ doesn't have a size known at compile-time
     |
     = help: the trait `Sized` is not implemented for `str`
note: required by an implicit `Sized` bound in `Option`
    --> /rustc/2d8144b7880597b6e6d3dfd63a9a9efae3f533d3/library/core/src/option.rs:597:0

error[E0599]: no method named `ask_by_hand` found for struct `athena_core::Athena` in the current scope
    --> crates/athena-cli/tests/retry.rs:1921:10
     |
1920 |       let error = athena
     |  _________________-
1921 | |         .ask_by_hand("try again on", false, &Lines::default())
     | |         -^^^^^^^^^^^ method not found in `athena_core::Athena`
     | |_________|
     |

error[E0599]: no method named `ask_by_hand` found for struct `athena_core::Athena` in the current scope
    --> crates/athena-cli/tests/retry.rs:1939:10
     |
1938 |       let error = athena
     |  _________________-
1939 | |         .ask_by_hand(&format!("try again on {proposed}"), true, &Lines::default())
     | |         -^^^^^^^^^^^ method not found in `athena_core::Athena`
     | |_________|
     |

error[E0599]: no method named `ask_by_hand` found for struct `athena_core::Athena` in the current scope
    --> crates/athena-cli/tests/retry.rs:1947:10
     |
1946 | /     athena
1947 | |         .ask_by_hand("add a greeting", true, &Lines::default())
     | |         -^^^^^^^^^^^ method not found in `athena_core::Athena`
     | |_________|
     |

error[E0599]: no method named `queue_retry_by_hand` found for struct `athena_core::Athena` in the current scope
    --> crates/athena-cli/tests/retry.rs:1993:10
     |
1992 |       let (first, _, _) = athena
     |  _________________________-
1993 | |         .queue_retry_by_hand(&job, false, &Lines::default())
     | |_________-^^^^^^^^^^^^^^^^^^^
     |
help: there is a method `queue_retry` with a similar name, but with different arguments
    --> crates/athena-core/src/reading.rs:1374:5
     |
1374 |     pub fn queue_retry(&self, job_ref: &str, ui: &dyn Ui) -> Result<(JobId, String, bool)> {
     |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

Some errors have detailed explanations: E0277, E0599.
For more information about an error, try `rustc --explain E0277`.
error: could not compile `athena-cli` (test "retry") due to 35 previous errors
```
- fails-without-4: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 4 (`cargo test -p athena-cli --test retry with_force`). Result: not run: only the first few distinct commands are run.
- fails-without-5: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 5 (`cargo test -p athena-core --lib failed_job_shows_its_pending_review`). Result: not run: only the first few distinct commands are run.
- fails-without-9: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 9 (`cargo fmt --all --check && cargo clippy --all-targets --locked -- -D warnings && cargo test --locked`). Result: not run: not a plain cargo test command.

## Failing tests from the CI run

Athena read these failing tests from the CI log of the run it reused. Run only the failing tests (`cargo test -p <crate> <name>`) unless you have a reason to run more; do not rerun the whole suite to find them.

A name has the form `<binary> <test>`: the binary is the library crate (`athena_core`), an integration-test file, or `doc-tests <crate>`. The failing-units line gives the `-p` package and the selector for it (`--lib`, `--test <file>`, `--doc`), so the command reads `cargo test -p athena-core --lib <test>`. A name in parentheses means the list is incomplete: run the whole unit or shard it names.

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
