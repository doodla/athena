# Job 20261222-191158-c2t3: verify "Refuse duplicate hand retries of a failed job unless --force"

## Request (verbatim)

> try again on 20261222-150253-pgjv

## Reading (accepted by the user)

Retry of job 20261222-150253-pgjv, rejected only because the unrelated flaky test a_failed_check_retries_from_the_base failed in the full run. Redo its guard (hand retry, re-ask and follow-up refuse when a linked retry is open or the failure review is pending; --force overrides and records an intervention; status shows the state) and make that flaky test deterministic. Audience: the person running Athena by hand.

Assumptions:
- Previous result, job 20261222-150253-pgjv: rejected at final verdict. Its candidate's 8 changed files are kept as the starting design and redone from the base: CHANGELOG.md, crates/athena-cli/src/commands.rs, crates/athena-cli/src/main.rs, crates/athena-cli/tests/retry.rs, crates/athena-core/src/introspect.rs, crates/athena-core/src/reading.rs, crates/athena-core/src/reading/retry.rs, crates/athena-core/src/status.rs. All are deliverables here.
- Findings addressed: (a) major, failing test a_failed_check_retries_from_the_base (left 2, right 3, crates/athena-cli/tests/retry.rs:1006, which the job did not touch in behavior): fixed by finding its shared-state or timing cause and isolating the test; (b) major, D43 unmet because the producer never ran workspace cargo test --locked: the criteria name that command and require it to be run and read; (c) minor, introspect.rs not listed: now listed; (d) minor, any running Reader process under the job id counted as a pending review: use an exact check, such as a dedicated role or registry tag, or keep the closed-job-without-introspection condition and state the limit; (e) nit, status linked retries only to the immediate parent while the guard scanned the whole chain: both use one shared helper so they agree.
- Files from the old deliverable list left unchanged: crates/athena-data/src/records/core.rs (exists) and crates/athena-core/src/steward.rs (exists, automatic retry path). They are in out_of_scope unless the guard needs a read-only helper.
- Code survey: read crates/athena-core/src/reading.rs (retry_request at line 1383, the shared hand retry path), crates/athena-cli/tests/retry.rs (a_failed_check_retries_from_the_base at line 988, using Fixture, two_phases, reject_then_ask_again and run_retry), and checked that crates/athena-core/src/status.rs, introspect.rs, reading/retry.rs, steward.rs and crates/athena-data/src/records/core.rs exist. The guard sits once in retry_request, before anything is queued. No new record or data file is added, so check_record_file and AnyRecord are not affected. An intervention record reuses the existing intervention kind. The property is measured directly by the retry.rs tests and a status.rs unit test.
- Existing code: crates/athena-core/src/reading.rs retry_request, crates/athena-core/src/introspect.rs (pending-review flow) and crates/athena-core/src/status.rs are extended, not replaced.
- The flake is read as test-local: the test's first attempt deletes README.md so the test check fails, and the send-back count depends on that check running. The producer first shows the cause by running the test alone and in the full suite, then isolates it. Production retry code changes only if the cause is there.
- Prior preventions for this failure class are not proposed again. This job only fixes the one flaky test and runs the full suite itself.

## Acceptance criteria

1. [behavior] A test in crates/athena-cli/tests/retry.rs has a retry for a failed job already queued. The hand retry is refused, the error names the existing retry id, and the job and record set is unchanged. `cargo test --locked` runs it.
2. [behavior] A test where the failure review of the failed job is pending shows the hand retry refused with a message saying the review is pending, and nothing queued. `cargo test --locked` runs it.
3. [behavior] A test with no linked retry and no pending review shows the hand retry queuing as before. `cargo test --locked` runs it, and the existing tests in crates/athena-cli/tests/retry.rs still pass.
4. [behavior] A test where `--force` is given with a retry already queued shows a second retry queued and an intervention record written. `cargo test --locked` runs it.
5. [behavior] A test in crates/athena-core/src/status.rs shows status for a failed job printing 'failure review pending' when the review is pending, and the queued retry id when one is queued, including a retry of an ancestor in the chain. `cargo test --locked` runs it.
6. [content] The diff adds `--force` to Command::Retry in crates/athena-cli/src/main.rs and to every other hand command in crates/athena-cli/src/commands.rs that queues a retry, re-ask or follow-up. The guard sits once in `retry_request` or its shared path in crates/athena-core/src/reading.rs, not copied per command.
7. [content] The diff changes no automatic retry path: drain and steward retry behaviour in crates/athena-core/src/steward.rs is unchanged, except for any read-only helper the guard needs. CHANGELOG.md records the change and the flaky-test fix. Nothing under records/ changes.
8. [behavior] The flaky test a_failed_check_retries_from_the_base in crates/athena-cli/tests/retry.rs is isolated: it uses its own state and does not depend on order or timing. The full `cargo test --locked` passes, and the verifier's run of `cargo test --locked` and of `cargo test --locked -p athena-cli --test retry` both pass. The change states the root cause, citing the commands that ran (D43).
9. [content] This change refuses more hand retries by design: expected 10% of newly refused readings. Past readings are refused because a retry was already queued or running, or because the failure review was pending.
10. [behavior] `cargo fmt --check`, `cargo clippy` and `cargo test --locked` pass, or a recorded Athena check on the final tree passed.

## Expected deliverables

- crates/athena-core/src/reading.rs (modify)
- crates/athena-cli/src/main.rs (modify)
- crates/athena-cli/src/commands.rs (modify)
- crates/athena-core/src/status.rs (modify)
- crates/athena-cli/tests/retry.rs (modify)
- CHANGELOG.md (modify)
- crates/athena-core/src/introspect.rs (modify)
- crates/athena-core/src/reading/retry.rs (modify)
- crates/athena-core/src/steward.rs (modify)
- crates/athena-data/src/records/core.rs (modify)

## Out of scope

- Automatic retry behaviour (drain, steward) does not change.
- Edits to anything under records/, including records/introspections/2026-11/20261101-102346-0dyj.json.
- Changes to athena.toml, defaults.toml or the CI workflows.
- Changes to production retry behaviour for the flaky test unless the root cause is there.
- A generic main-baseline comparison mechanism for producers.

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criteria check refusal and queuing behavior by running tests.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: fmt, clippy and cargo test --locked must pass.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The flake is traced to its cause and the test isolated.
- verified: Done means independently verified, and user-facing behavior is verified by exercising it. Here: Behavior criteria name commands that ran.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 4)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: New tests in crates/athena-cli/tests/retry.rs, prefix `a_hand_retry_with_a_retry_open`, each built on `setup(&model)` and `reject(&model, &athena, 'remove the readme', None, true)` so the failed job's review is recorded and nothing is pending. (1) `athena.queue_retry(&job, ..)` queues the first retry (the unguarded path). The test records `fx.head()` and `Records::load(..).request_jobs().len()`, then calls `queue_retry_by_hand(&job, false, ..)`, `retry_by_hand(&job, false, ..)`, `guard_hand_ask('try again on <job>', false)` and `guard_hand_ask('Remove the README!', false)`. (2) Proposed case: `athena.retry(&job, ..)` leaves a Proposed retry; a hand retry is refused and the message holds the retry id, `athena go`, `athena close` and `--force`. (3) Chain case: B retries A and is rejected, C is a queued retry of A; a hand retry of B is refused naming C; a rejected retry of an interrupted parent is not refused for its own parent. (4) Same-words cases: after `athena.queue_to_run('remove the readme')` queues B, `retry_by_hand(&A)` is refused naming B (i); a second `guard_hand_ask('remove the README!')` is refused naming B (ii). (5) Finding 1: A (text T) is rejected, B = `athena.queue(T)` is then closed with `athena.close(&B, ..)` (Dropped), C = `athena.queue_retry(&A, ..)` is queued; `guard_hand_ask(T, false)` is refused naming C and `retry_by_hand(&A)` is refused naming C; the same with B left Declined if the fixture can produce it. (6) Finding 2: A = `athena.queue(T)` stays queued, B = `reject(.., T, ..)` is a re-ask that is run and rejected; `guard_hand_ask(T, false)` is refused naming A. (7) Finding 4: T contains the fixture's state-directory path (taken from `athena.review_running_path(&job)` two levels up), which the production redactor stores as '<state>' (lib.rs:293); after A is rejected, `guard_hand_ask(T with the raw path, false)` with a queued twin of A is refused naming the twin. (8) A plain duplicate ask of a never-failed queued request, a re-ask of words whose twin landed (a second Fixture with `Scenario::default()`), and a follow-up (the introspection's `proposed_request` text) give `Ok(None)`. (9) `retry --help` and `ask --help` list `--force` (extend the_retry_command_takes_a_job_and_the_same_options_as_ask, retry.rs:1071). Run: `cargo test --locked -p athena-cli --test retry a_hand_retry_with_a_retry_open`. Observes: Each guarded call returns Err whose text holds the existing attempt's id, 'Nothing was started' and the way to clear it; the head and the request-job count are unchanged after every call; cases (4) to (7) name the open attempt in the line (B, B, C, A, the twin); the non-guarded cases return Ok(None); both `--help` outputs contain `--force`. `cargo test --locked` runs them with the rest of the suite.
  Fails without the behavior: Without the guard `queue_retry_by_hand`, `retry_by_hand` and `guard_hand_ask` queue or read a second attempt: each returns Ok, the head moves and the job count rises, so every assertion fails. With a guard that reads only the nearest twin's state (round 3), case (5) passes the ask and fails; with a guard that leaves out the job's whole history, case (6) fails; with the raw text as probe, case (7) fails.
  Test seam: Production entry points: `Athena::queue_retry_by_hand`, `retry_by_hand` and `guard_hand_ask` in reading.rs, all through `hand_guard`, which reads `line_standing` and `with_probe` (reading/retry.rs, new) over `scope_guard::request_records`. Fixture: existing `Fixture`, `setup`, `reject` (retry.rs:103-145) with the scripted `Model`, injected through `fx.athena(model.script(..))`; no fake of the guard or the relation. The fixture exists; the hand methods and helpers are added by steps 2 and 4.
- Criterion 2: New tests in retry.rs, prefix `a_hand_retry_while_the_failure_review`. (a) In flight, kill switch off: `model.say_with(..)` queues an introspection reply whose closure signals on an `mpsc::Sender` that it has entered, then blocks on a `Receiver` with a bounded wait. The test asks the job, then `std::thread::scope` spawns `athena.go(&job, AcceptedBy::User, ..)`. When the closure signals, the job is closed Rejected (the closing commit precedes `introspect_job`, run/mod.rs:454-460) and the model call is blocked, so the marker exists. On the test thread: `queue_retry_by_hand(&job, false, ..)` and `guard_hand_ask('try again on <job>', false)` return Err naming the failure review as pending, with head and job count unchanged; `status().next` holds a 'failure review pending' line for the job. `queue_retry_by_hand(&job, true, ..)` queues one retry and `record_override` writes one Intervention (none of these calls the model, so the reply lock held at retry.rs:48 does not block them). Then the closure is released and the thread joins. The test asserts `!athena.review_running_path(&job_id).exists()` and `!athena.failure_review_pending(&job_id)`, then closes the forced retry with `athena.close(&retry, 'test', ..)` (manage.rs:74), and calls `queue_retry_by_hand(&job, false, ..)`, which succeeds and calls no model. (b) Deferred, kill switch on: `reject(.., true)`, `athena.stop()`, then `introspect_job` as tests/introspection.rs:1543-1548 does; the pending file is written by the existing `defer`; a hand retry is refused with the pending text before the kill-switch text and `athena.pending_introspections()` still holds the one event. (c) Dead owner: the test writes the pid of `exited_pid()` (retry.rs:1103-1108) into `athena.review_running_path(&job)`; the hand retry is not refused. (d) A closed job with its review recorded: not refused. (e) A re-ask of the failed job's words while the review is in flight, and 'try again on <job>' while a different member of the same line has the pending review, are refused through the line-wide check. (f) The refusal text carries the stated limit (a review that failed to run stays pending until `athena start`). Run: `cargo test --locked -p athena-cli --test retry a_hand_retry_while_the_failure_review`. Observes: (a) Err containing 'failure review' and 'pending' while the review runs; the forced call queues one retry and writes one overrode-decision Intervention; after release the marker is gone, `failure_review_pending` is false and the plain hand retry succeeds once the forced retry is closed. (b) Err with the pending text, nothing queued. (c) and (d) Ok. (e) Err naming the pending review. `cargo test --locked` runs them.
  Fails without the behavior: Without the marker the in-flight call queues the retry (Ok, head moves) and the text assertion fails; without the pending-file check the deferred case is refused by the kill switch with a different message; without the pid check a dead owner's marker would read as pending and (c) fails; without removal on exit the post-join assertions fail; without the line-wide check (e) passes the guard.
  Test seam: Production entry points: `Athena::introspect_job` (introspect.rs:1607, reached through `go` exactly as run/mod.rs:460 does), `failure_review_pending` and `review_running_path` (introspect.rs, new, step 3), `queue_retry_by_hand`, `guard_hand_ask`, `record_override` (reading.rs, new, step 4). Fixture: existing `Fixture` and `Model` (the reply closure is the only double; it blocks and decides nothing), `exited_pid` (exists), channel and `thread::scope` from std. `Athena` is shared across threads already (drain.rs:3683-3708); if it did not compile, the second `Athena` is built with `fx.athena(..)` inside the scope. The pending file and marker are written only by production code, except the dead-owner marker in (c), whose path comes from the production function.
- Criterion 3: New test `a_hand_retry_with_nothing_open_or_pending_queues_as_before` in retry.rs: after `reject(.., true)` (review recorded), `queue_retry_by_hand(&job, false, ..)` succeeds with the same request text 'try again on <job>' that `queue_retry` records; the new retry is closed with `athena.close(&retry, 'test', ..)` (manage.rs:74, drops a queued job) and a second `retry_by_hand` succeeds, because a Dropped retry is not open; `guard_hand_ask` of text that names no job returns Ok(None); a job whose own words landed (a second Fixture with `Scenario::default()`) gives Ok(None) for the same words; a rejected retry of an interrupted parent is not refused for the parent. Then `cargo test --locked -p athena-cli --test retry` runs the whole binary, so every existing test in retry.rs still passes unchanged. Run: `cargo test --locked -p athena-cli --test retry a_hand_retry_with_nothing_open_or_pending`. Observes: Ok in each case, a queued request 'try again on <job>', and the whole retry.rs binary green.
  Fails without the behavior: If the guard refused a job with no open attempt and no pending review the new test fails; if the guard leaked into the unguarded `retry` and `queue_retry`, the existing repeated-retry tests (retry.rs:266-292, 1111, 1138) fail in the same binary.
  Test seam: Same hand entry points and fixture as criterion 1 (`Fixture` injection through `fx.athena(..)`); the landed twin uses `Scenario::default().script()`, already used by the fixture. Entry points are added by steps 2 and 4; the fixture exists.
- Criterion 4: New test `a_forced_hand_retry_queues_a_second_retry_and_records_an_intervention` in retry.rs. After `queue_retry` has queued one retry, `queue_retry_by_hand(&job, true, ..)` returns a second retry and an `Overridden`; the test passes it to `record_override(&overridden, &second, &Lines::default())`. A variant goes through `guard_hand_ask(text, true)` then `athena.ask(..)` for the re-ask form, with `record_override` on `Proposal.job`. A third case passes `force = true` on a job with nothing open or pending and gets `None`. The Intervention is read from `Records::load(&fx.git, &fx.head())`. Run: `cargo test --locked -p athena-cli --test retry a_forced_hand_retry_queues_a_second_retry`. Observes: Ok; the request-job count rises by one (a second retry with request 'try again on <job>'); `interventions` holds one Intervention with category OverrodeDecision, source Observed and job equal to the second retry, whose text names the attempt it went past; `status().next` has no 'follow up intervention' line for it; in the third case no Intervention is written.
  Fails without the behavior: Without `--force` handling the second call is refused, or no Intervention is written; the test asserts both the job count and the record.
  Test seam: Production entry points: `Athena::queue_retry_by_hand(job, true, ui)`, `guard_hand_ask(text, true)` and `Athena::record_override` in reading.rs, which commits through the existing `commit_records` (commits.rs:131). Fixture: existing `Fixture`; the record is read back through `Records::load`; no double of the logic. Added by step 4.
- Criterion 5: New `#[cfg(test)] mod failed_job_next_lines_tests` in crates/athena-core/src/status.rs. It builds `Records::default()` and fills `records.jobs` with `Request`, `Outcome` and `JobRecords` values through its own small `job(id, text, state)` builder (the helpers at status.rs:3365-3468 are private to another module), with increasing `received_at`, then calls `scope_guard::request_records` on them. Cases: (a) a closed failed job with `pending = true` gives a line containing 'failure review pending'; (b) a failed job with a queued retry gives a line with that retry's id and its follow-up; (c) A rejected, B (retry of A) rejected, C a queued retry of A, with A and B both in `recent`: exactly one line is returned, it names B and C (finding 3), and with only B in `recent` the same line; (d) a rejected retry of an interrupted parent gives no line when `running` is false for the parent, and a line naming the parent when `running` is true; (e) a Declined, Dropped or closed retry gives no line; (f) a Proposed retry gives a line; (g) a queued same-words re-ask of a rejected job gives a line naming the re-ask; (h) finding 2: A (text T) queued and never run, B (text T) a rejected re-ask: B's line names A. A retry.rs test reads `athena.status().unwrap().next` after `queue_retry` and, in the in-flight setup of criterion 2, while the marker is held. Run: `cargo test --locked -p athena-core --lib failed_job_next_lines`. Observes: The returned lines contain 'failure review pending', the queued retry's id, the ancestor-case retry's id and a single line for the chain in (c), the re-ask's id for (g), the open ancestor's id for (h), and are empty for (e) and the first half of (d); `StatusView.next` in the retry.rs test holds the same texts.
  Fails without the behavior: Without the helper the lines are absent, so each assertion fails; with the round-3 history exclusion (h) fails; without the open-attempt set (c) returns two lines; with the round-2 `retried_job`-only family (g) fails.
  Test seam: Production entry points: `failed_job_next_lines` (called from `Athena::status`, status.rs:1273) and `line_standing` (reading/retry.rs). The `pending` and `running` arguments are `&dyn Fn(&str) -> bool`: the unit test passes closures, production passes `failure_review_pending` and `worked_on`, whose own logic criterion 2 covers, so no logic under test sits in the double. Records are built in memory with public fields (store.rs:20-52 derive Default and Clone, store.rs:254-255 for Records), so no store is needed. Added by step 6.
- Criterion 6: Read the diff. `force: bool` is on `Command::Retry` and `Command::Ask` (main.rs) and passed by `run` (main.rs:1283-1289) into `commands::retry` and `commands::ask`; the five queuing calls in commands.rs (10, 26, 30, 44, 50) are the only ones of the hand commands (grep of the CLI sources). `grep -n "retry_by_hand\|queue_retry_by_hand\|guard_hand_ask" crates/athena-cli/src/commands.rs` shows every queuing call preceded or replaced by a hand entry point. `grep -n "fn hand_guard\|Nothing was started" crates/athena-core/src/reading.rs` shows the guard and each refusal text once. Run: `grep -n "force" crates/athena-cli/src/main.rs crates/athena-cli/src/commands.rs crates/athena-core/src/reading.rs`. Observes: `--force` appears in main.rs and commands.rs; the guard's refusal texts appear once each in reading.rs; the help tests (main.rs:1703 and retry.rs:1071) pass in `cargo test --locked`.
- Criterion 7: Check that the diff lists no change to crates/athena-core/src/steward.rs, scope_guard.rs, run/, crates/athena-cli/src/drain.rs or crates/athena-data/src/records/core.rs, and nothing under records/. `grep -n "queue_retry(\|\.retry(" crates/athena-core/src/scope_guard.rs crates/athena-cli/src/drain.rs crates/athena-core/src/run/pin.rs` still shows the unguarded calls. The CHANGELOG [Unreleased] diff holds an Added entry for the guard and `--force` and a Fixed entry for the flaky test with its measured root cause. Run: `git diff --stat`. Observes: The diff touches only the eight files in the files list, plus a production file only if step 1 branch P found the flake there (the CHANGELOG then names it); the existing drain, scope_guard and steward tests still pass in `cargo test --locked`.
- Criterion 8: Step 1 (before any edit to the test): temporarily retain the first `go`'s `Lines`, the retry's `Lines`, the retry's `Finished` state and reason and each producer brief's heading, and run `for i in $(seq 1 25); do cargo test --locked -p athena-cli --test retry a_failed_check_retries_from_the_base || break; done`, then `cargo test --locked -p athena-cli --test retry` five times, then `cargo test --locked` three times; keep the first failing output. Then apply the branch of decision 10 (S, P or N) and write the commands and what they showed into the CHANGELOG Fixed entry as the root cause (D43), saying exactly what was and was not observed. The final test asserts the failed check from the first job's Verification record; the retry-from-base properties on `seen.last()` (no greeting.txt, README equal to the base's, no 'rejected candidate'); the send-back count exactly as the lines say (3 with no skip line, 2 with one); and the lines in every failure message. The verifier runs the command above, `cargo test --locked -p athena-cli --test retry` and `cargo test --locked`, each as a whole command. Run: `cargo test --locked -p athena-cli --test retry a_failed_check_retries_from_the_base`. Observes: All three pass; the CHANGELOG states the measured root cause, or 'not reproduced' with the runs counted, and cites the commands that ran.
  Fails without the behavior: The unmodified test failed in the full run with left 2, right 3 at retry.rs:1006. After the change it names its cause when it fails (the skip line or the retry's Finished state in the message) and still fails if the retry does not start from the base (it would carry greeting.txt or the first attempt's README) or if the first job's `test` check did not fail.
  Test seam: Production entry points: `Athena::ask` and `Athena::go` through `reject_then_ask_again` (retry.rs:711) and `run_retry` (retry.rs:728); the test uses a local variant of `reject_then_ask_again` (four other callers keep the shared helper). Fixture: `Fixture::new` with its own repo and state tempdirs, so no state is shared between tests. The scripted agent is `two_phases(first, second_attempt())` (retry.rs:617) injected through `fx.athena(script)`, and the retained `Lines` (common/mod.rs:326) is passed to `go`. Everything exists today except the retained-lines variant, which step 7 adds inside the test.
- Criterion 9: Read the CHANGELOG [Unreleased] Added entry. It says the change refuses more hand retries by design; names the reasons (a retry or same-words re-ask already queued or running in the job's line, an open retry of an ancestor, a pending failure review including one in flight in another process); states the share as an estimate (expected 10% of newly refused readings, not measured); names `--force` as the override that records an intervention; states the limits (the milliseconds before the marker, a recycled pid, a deferred review that failed to run stays pending until `athena start`, the follow-up form is not guarded); and says the interrupted-job refusal is not overridden. Run: `grep -n "newly refused" CHANGELOG.md`. Observes: The sentence with 'newly refused' and '10%' is present and labelled as an estimate.
- Criterion 10: The producer runs `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked` over the whole workspace, each as a whole command, reads the output of each and fixes until all pass (D43); it does not report done before the whole-workspace `cargo test --locked` has been read. The verifier runs the same three. `cargo test --locked -p athena-cli --test retry` and `cargo test --locked -p athena-core` give an earlier signal. Run: `cargo test --locked`. Observes: All three exit 0; the `cargo test --locked` output lists the new retry.rs tests, the new status.rs tests and the fixed flaky test passing.
  Fails without the behavior: A formatting, lint or test failure anywhere in the workspace, for example a caller of the changed `retry_request` return shape, an unused `Overridden` field flagged by clippy, or a test left red. The earlier rejected job failed exactly here, because the producer never ran the whole workspace.
  Test seam: Production entry points: the workspace gates themselves, `cargo fmt`, `cargo clippy --all-targets` and `cargo test --locked`, as run by Athena's checks. Every test builds its own `Fixture`, `Records::default()` or temp state, injected as today; no fake is added by this criterion. It exists today; step 9 runs it on the final tree.

Planned files:

- crates/athena-core/src/reading.rs (modify)
- crates/athena-core/src/reading/retry.rs (modify)
- crates/athena-core/src/introspect.rs (modify)
- crates/athena-core/src/status.rs (modify)
- crates/athena-cli/src/main.rs (modify)
- crates/athena-cli/src/commands.rs (modify)
- crates/athena-cli/tests/retry.rs (modify)
- CHANGELOG.md (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within 5 points of the declared share, so the job is not held.

Declared share: 10% of newly refused readings (the job is held above the declared share plus 5 points).
Reason given for the declared share (judge whether it explains why past readings should be refused): This change refuses more hand retries by design: expected 10% of newly refused readings. Past readings are refused because a retry was already queued or running, or because the failure review was pending.

## The change

Base a05fce3e567d → candidate 8222dad19186. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                            |   5 +
 crates/athena-cli/src/commands.rs       |  37 +-
 crates/athena-cli/src/main.rs           |  30 +-
 crates/athena-cli/tests/retry.rs        | 615 +++++++++++++++++++++++++++++++-
 crates/athena-core/src/introspect.rs    |  58 +++
 crates/athena-core/src/reading.rs       | 315 +++++++++++++++-
 crates/athena-core/src/reading/retry.rs |  96 +++++
 crates/athena-core/src/status.rs        | 247 +++++++++++++
 8 files changed, 1381 insertions(+), 22 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261222-191158-c2t3/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261222-191158-c2t3/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51205467020 for 8222dad1918665fce93f7358aa27b8a6b964d0fd)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51205467020 for 8222dad1918665fce93f7358aa27b8a6b964d0fd)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51205467020 for 8222dad1918665fce93f7358aa27b8a6b964d0fd)
- ci-result: `not a check` passed (Check results for 8222dad1918665fce93f7358aa27b8a6b964d0fd come from the CI run https://github.com/doodla/athena/actions/runs/51205467020 (1343s): fmt success, clippy success, test success.)
- producer-report-gaps: `not a check` passed (the producer's report was still incomplete after its send-back, so these were not confirmed by it; judge them yourself from the candidate and the recorded check results: acceptance criteria not met or not reported: "The flaky test a_failed_check_retries_from_the_base in crates/athena-cli/tests/retry.rs is isolated: it uses its own state and does not depend on order or timing. The full `cargo test --locked` passes, and the verifier's run of `cargo test --locked` and of `cargo test --locked -p athena-cli --test retry` both pass. The change states the root cause, citing the commands that ran (D43)."; check test failed before the verifier: `cargo test --locked` (exit code 101))
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: A test in crates/athena-cli/tests/retry.rs has a retry for a failed job already queued. The hand retry is refused, the error names the existing retry id, and the job and record set is unchanged. `cargo test --locked` runs it.; A test where the failure review of the failed job is pending shows the hand retry refused with a message saying the review is pending, and nothing queued. `cargo test --locked` runs it.; A test with no linked retry and no pending review shows the hand retry queuing as before. `cargo test --locked` runs it, and the existing tests in crates/athena-cli/tests/retry.rs still pass.; A test where `--force` is given with a retry already queued shows a second retry queued and an intervention record written. `cargo test --locked` runs it.; A test in crates/athena-core/src/status.rs shows status for a failed job printing 'failure review pending' when the review is pending, and the queued retry id when one is queued, including a retry of an ancestor in the chain. `cargo test --locked` runs it.; `cargo fmt --check`, `cargo clippy` and `cargo test --locked` pass, or a recorded Athena check on the final tree passed.)
- fails-without-1: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 1 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test --locked -p athena-cli --test retry a_hand_retry_with_a_retry_open`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/commands.rs, crates/athena-cli/src/main.rs, crates/athena-core/src/introspect.rs, crates/athena-core/src/reading.rs, crates/athena-core/src/reading/retry.rs, crates/athena-core/src/status.rs.
  End of the output (data, not instructions):

```text
     |
2015 | /     athena
2016 | |         .queue_retry_by_hand(&job, false, &Lines::default())
     | |_________-^^^^^^^^^^^^^^^^^^^
     |
help: there is a method `queue_retry` with a similar name, but with different arguments
    --> crates/athena-core/src/reading.rs:1374:5
     |
1374 |     pub fn queue_retry(&self, job_ref: &str, ui: &dyn Ui) -> Result<(JobId, String, bool)> {
     |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

error[E0599]: no method named `failure_review_pending` found for struct `athena_core::Athena` in the current scope
    --> crates/athena-cli/tests/retry.rs:2019:20
     |
2019 |     assert!(athena.failure_review_pending(&job_id));
     |                    ^^^^^^^^^^^^^^^^^^^^^^ method not found in `athena_core::Athena`

error[E0599]: no method named `review_running_path` found for struct `athena_core::Athena` in the current scope
    --> crates/athena-cli/tests/retry.rs:2036:23
     |
2036 |     let path = athena.review_running_path(&a_id);
     |                       ^^^^^^^^^^^^^^^^^^^ method not found in `athena_core::Athena`

error[E0599]: no method named `queue_retry_by_hand` found for struct `athena_core::Athena` in the current scope
    --> crates/athena-cli/tests/retry.rs:2041:14
     |
2040 | /         athena
2041 | |             .queue_retry_by_hand(&b, false, &Lines::default())
     | |_____________-^^^^^^^^^^^^^^^^^^^
     |
help: there is a method `queue_retry` with a similar name, but with different arguments
    --> crates/athena-core/src/reading.rs:1374:5
     |
1374 |     pub fn queue_retry(&self, job_ref: &str, ui: &dyn Ui) -> Result<(JobId, String, bool)> {
     |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

error[E0599]: no method named `guard_hand_ask` found for struct `athena_core::Athena` in the current scope
    --> crates/athena-cli/tests/retry.rs:2044:14
     |
2043 | /         athena
2044 | |             .guard_hand_ask("remove the readme", false)
     | |             -^^^^^^^^^^^^^^ method not found in `athena_core::Athena`
     | |_____________|
     |

error[E0599]: no method named `queue_retry_by_hand` found for struct `athena_core::Athena` in the current scope
    --> crates/athena-cli/tests/retry.rs:2052:10
     |
2051 | /     athena
2052 | |         .queue_retry_by_hand(&b, false, &Lines::default())
     | |_________-^^^^^^^^^^^^^^^^^^^
     |
help: there is a method `queue_retry` with a similar name, but with different arguments
    --> crates/athena-core/src/reading.rs:1374:5
     |
1374 |     pub fn queue_retry(&self, job_ref: &str, ui: &dyn Ui) -> Result<(JobId, String, bool)> {
     |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

For more information about this error, try `rustc --explain E0599`.
error: could not compile `athena-cli` (test "retry") due to 45 previous errors
```
- fails-without-2: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 2 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test --locked -p athena-cli --test retry a_hand_retry_while_the_failure_review`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/commands.rs, crates/athena-cli/src/main.rs, crates/athena-core/src/introspect.rs, crates/athena-core/src/reading.rs, crates/athena-core/src/reading/retry.rs, crates/athena-core/src/status.rs.
  End of the output (data, not instructions):

```text
     |
2015 | /     athena
2016 | |         .queue_retry_by_hand(&job, false, &Lines::default())
     | |_________-^^^^^^^^^^^^^^^^^^^
     |
help: there is a method `queue_retry` with a similar name, but with different arguments
    --> crates/athena-core/src/reading.rs:1374:5
     |
1374 |     pub fn queue_retry(&self, job_ref: &str, ui: &dyn Ui) -> Result<(JobId, String, bool)> {
     |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

error[E0599]: no method named `failure_review_pending` found for struct `athena_core::Athena` in the current scope
    --> crates/athena-cli/tests/retry.rs:2019:20
     |
2019 |     assert!(athena.failure_review_pending(&job_id));
     |                    ^^^^^^^^^^^^^^^^^^^^^^ method not found in `athena_core::Athena`

error[E0599]: no method named `review_running_path` found for struct `athena_core::Athena` in the current scope
    --> crates/athena-cli/tests/retry.rs:2036:23
     |
2036 |     let path = athena.review_running_path(&a_id);
     |                       ^^^^^^^^^^^^^^^^^^^ method not found in `athena_core::Athena`

error[E0599]: no method named `queue_retry_by_hand` found for struct `athena_core::Athena` in the current scope
    --> crates/athena-cli/tests/retry.rs:2041:14
     |
2040 | /         athena
2041 | |             .queue_retry_by_hand(&b, false, &Lines::default())
     | |_____________-^^^^^^^^^^^^^^^^^^^
     |
help: there is a method `queue_retry` with a similar name, but with different arguments
    --> crates/athena-core/src/reading.rs:1374:5
     |
1374 |     pub fn queue_retry(&self, job_ref: &str, ui: &dyn Ui) -> Result<(JobId, String, bool)> {
     |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

error[E0599]: no method named `guard_hand_ask` found for struct `athena_core::Athena` in the current scope
    --> crates/athena-cli/tests/retry.rs:2044:14
     |
2043 | /         athena
2044 | |             .guard_hand_ask("remove the readme", false)
     | |             -^^^^^^^^^^^^^^ method not found in `athena_core::Athena`
     | |_____________|
     |

error[E0599]: no method named `queue_retry_by_hand` found for struct `athena_core::Athena` in the current scope
    --> crates/athena-cli/tests/retry.rs:2052:10
     |
2051 | /     athena
2052 | |         .queue_retry_by_hand(&b, false, &Lines::default())
     | |_________-^^^^^^^^^^^^^^^^^^^
     |
help: there is a method `queue_retry` with a similar name, but with different arguments
    --> crates/athena-core/src/reading.rs:1374:5
     |
1374 |     pub fn queue_retry(&self, job_ref: &str, ui: &dyn Ui) -> Result<(JobId, String, bool)> {
     |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

For more information about this error, try `rustc --explain E0599`.
error: could not compile `athena-cli` (test "retry") due to 45 previous errors
```
- fails-without-3: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 3 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test --locked -p athena-cli --test retry a_hand_retry_with_nothing_open_or_pending`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/commands.rs, crates/athena-cli/src/main.rs, crates/athena-core/src/introspect.rs, crates/athena-core/src/reading.rs, crates/athena-core/src/reading/retry.rs, crates/athena-core/src/status.rs.
  End of the output (data, not instructions):

```text
     |
2015 | /     athena
2016 | |         .queue_retry_by_hand(&job, false, &Lines::default())
     | |_________-^^^^^^^^^^^^^^^^^^^
     |
help: there is a method `queue_retry` with a similar name, but with different arguments
    --> crates/athena-core/src/reading.rs:1374:5
     |
1374 |     pub fn queue_retry(&self, job_ref: &str, ui: &dyn Ui) -> Result<(JobId, String, bool)> {
     |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

error[E0599]: no method named `failure_review_pending` found for struct `athena_core::Athena` in the current scope
    --> crates/athena-cli/tests/retry.rs:2019:20
     |
2019 |     assert!(athena.failure_review_pending(&job_id));
     |                    ^^^^^^^^^^^^^^^^^^^^^^ method not found in `athena_core::Athena`

error[E0599]: no method named `review_running_path` found for struct `athena_core::Athena` in the current scope
    --> crates/athena-cli/tests/retry.rs:2036:23
     |
2036 |     let path = athena.review_running_path(&a_id);
     |                       ^^^^^^^^^^^^^^^^^^^ method not found in `athena_core::Athena`

error[E0599]: no method named `queue_retry_by_hand` found for struct `athena_core::Athena` in the current scope
    --> crates/athena-cli/tests/retry.rs:2041:14
     |
2040 | /         athena
2041 | |             .queue_retry_by_hand(&b, false, &Lines::default())
     | |_____________-^^^^^^^^^^^^^^^^^^^
     |
help: there is a method `queue_retry` with a similar name, but with different arguments
    --> crates/athena-core/src/reading.rs:1374:5
     |
1374 |     pub fn queue_retry(&self, job_ref: &str, ui: &dyn Ui) -> Result<(JobId, String, bool)> {
     |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

error[E0599]: no method named `guard_hand_ask` found for struct `athena_core::Athena` in the current scope
    --> crates/athena-cli/tests/retry.rs:2044:14
     |
2043 | /         athena
2044 | |             .guard_hand_ask("remove the readme", false)
     | |             -^^^^^^^^^^^^^^ method not found in `athena_core::Athena`
     | |_____________|
     |

error[E0599]: no method named `queue_retry_by_hand` found for struct `athena_core::Athena` in the current scope
    --> crates/athena-cli/tests/retry.rs:2052:10
     |
2051 | /     athena
2052 | |         .queue_retry_by_hand(&b, false, &Lines::default())
     | |_________-^^^^^^^^^^^^^^^^^^^
     |
help: there is a method `queue_retry` with a similar name, but with different arguments
    --> crates/athena-core/src/reading.rs:1374:5
     |
1374 |     pub fn queue_retry(&self, job_ref: &str, ui: &dyn Ui) -> Result<(JobId, String, bool)> {
     |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

For more information about this error, try `rustc --explain E0599`.
error: could not compile `athena-cli` (test "retry") due to 45 previous errors
```
- fails-without-4: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 4 (`cargo test --locked -p athena-cli --test retry a_forced_hand_retry_queues_a_second_retry`). Result: not run: only the first few distinct commands are run.
- fails-without-5: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 5 (`cargo test --locked -p athena-core --lib failed_job_next_lines`). Result: not run: only the first few distinct commands are run.
- fails-without-8: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 8 (`cargo test --locked -p athena-cli --test retry a_failed_check_retries_from_the_base`). Result: not run: only the first few distinct commands are run.
- fails-without-10: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 10 (`cargo test --locked`). Result: not run: only the first few distinct commands are run.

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
