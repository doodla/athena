# Job 20261220-154258-6zfy: verify "Resume interrupted retry jobs after a restart instead of leaving them"

## Request (verbatim)

> Observed, not diagnosed: on 20 December two machine restarts (7:52pm Pacific Saturday and about 7:30am Pacific Sunday) each cut a job short: the merge-sweep retry after $11.75 of planning, and the retry of the later-similar-task line after its code was written. Both now sit 'interrupted' and the queue moved on to other work without resuming or retrying either. Earlier, the request to fix the root cause of restarts killing long runs was closed as landed after its retry added only a written fact; its first attempt was rejected because it did not touch the recorded cause.

## Reading (accepted by the user)

Two jobs interrupted by restarts (a retry after planning, a retry after code was written) stayed 'interrupted' while the drain moved on. I read this as: find the recorded cause in the interrupted-job listing and drain, fix it so a later drain resumes such jobs, and prove it with a test that replays the case.

Assumptions:
- Goal and audience: Sri, who runs the drain. After a machine restart, the next drain must resume each interrupted job (including a job that is itself a retry) with no manual command, and `athena status` must stop showing it as stuck 'interrupted'.
- Code survey: I read crates/athena-cli/src/drain.rs (module docs lines 158-217, the interrupted-job handling around lines 1978-2064, 2490-2593, 5571-5580 and 5899) and crates/athena-core/src/steward.rs (`interrupted_work` at line 476, `DRAINED_CHANNELS` at line 342 = steward and cli channels only, `REQUEST_CHANNEL`, `USER_QUEUE_CHANNEL`), plus `retried_job` in crates/athena-core/src/reading/retry.rs and crates/athena-core/src/reading.rs `retry`. The entry point is `drain_with`, which calls `Steps::queue`, then `approved_work`, `queued_work` and `interrupted_work`. `interrupted_work` skips a job when its process is running, a retry already names it, or its request channel is not in `DRAINED_CHANNELS`. I did not read the records validation allow-list. The change should add no new record kind, so `check_record_file` and `AnyRecord` should be unaffected; if the producer adds one it must name them.
- Unconfirmed cause: I did not find which filter in `interrupted_work` or `retried_job` excluded the two jobs. I could not read records/. Candidates: (a) the retry job's request text is 'try again on <job>', and `retried_job` or `retry_reference` may mark the interrupted retry as already retried; (b) the retry job's request channel may not be in `DRAINED_CHANNELS`; (c) a per-item attempt or tried limit. The producer must find the real cause from code and tests before fixing it, not patch one instance.
- Existing code: docs/design/restart-tolerance.md (D194, proposed, option A: settle leftover in-flight rows at drain start), docs/design/async-drain.md section 7, crates/athena-cli/src/drain.rs and crates/athena-core/src/steward.rs. The fix extends these and does not adopt Temporal. The earlier closed request that landed only a written fact is not repeated: the change must alter behavior and tests.
- Previous results: (1) the rejected first attempt of the 'fix the root cause of restarts killing long runs' request did not touch the recorded cause; (2) its retry landed only a doc fact. Neither is re-run. This job's deliverables are the code that makes the restart case resume. Files from the earlier attempts are not assumed kept.
- Field meaning: no reused field or config key is expected. `DRAINED_CHANNELS` is reused as documented ('the steward's and ask --later's requests'); widening it is only acceptable if the cause is the channel, and the producer must say why it fits.
- The two interrupted jobs in the user's records are not edited, since records are append-only. The proof is a fault-injection test with the `Steps` seam, shaped like those in crates/athena-cli/tests/drain.rs and retry.rs, in which an interrupted retry job is listed and run by the next drain.
- Environment: none. No CI workflow, push or PR change is needed. athena.toml and defaults.toml are not expected to change.
- Term planning: used in the request as job planning (planner and critic, $11.75 spent). It is not queue planning.

## Acceptance criteria

1. [behavior] A new test in crates/athena-cli/tests/drain.rs or crates/athena-core/src/steward.rs sets up a job that is itself a retry ('try again on <job>' request), dispatched with no process and no outcome, as after a restart. It asserts that `interrupted_work` lists it and that the next drain runs it. Run `cargo test` and the test passes. It fails on the base commit, shown by the test asserting the old outcome (job left interrupted).
2. [behavior] A second test covers a job interrupted after its candidate was built (the 'code written' case). The next drain resumes it from the kept candidate with no new producer call (`resume_seed`), and the job lands or reaches a closing record exactly once. Run `cargo test`.
3. [behavior] A test shows a restart-interrupted job is not retried twice: after the drain retries it, a second listing skips it, and a job whose process is still running is never listed. Run `cargo test`.
4. [content] The diff changes non-test code in crates/athena-core/src/steward.rs and/or crates/athena-cli/src/drain.rs at the filter or limit that excluded the interrupted retry jobs. The module docs in drain.rs name that cause under 'Root cause'. The change is not only a doc change.
5. [content] A new appended entry in docs/decisions.md records the cause, the fix and the rejected alternatives (Temporal, per docs/design/restart-tolerance.md), with a Provenance bullet. No existing entry of docs/decisions.md is edited. If the entry amends D194 or an earlier drain decision, docs/decision-links.toml gets a link. CHANGELOG.md records the job.
6. [content] docs/design/restart-tolerance.md and the drain.rs module docs state which restart rows are now built and which remain proposed. They state that the cause was read from code and tests, not from a kill run, unless a test performs one.
7. [behavior] `cargo fmt --check`, `cargo clippy` and `cargo test` pass on the final tree (recorded Athena checks on the same tree count, D115). `athena status` output for an interrupted retry job (display.rs, covered by an existing or new test) names the stage and why it is interrupted.

## Expected deliverables

- crates/athena-core/src/steward.rs (modify)
- crates/athena-cli/src/drain.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- crates/athena-cli/tests/retry.rs (modify)
- crates/athena-core/src/reading/retry.rs (modify)
- crates/athena-core/src/reading.rs (modify)
- docs/design/restart-tolerance.md (modify)
- docs/decisions.md (modify)
- docs/decision-links.toml (modify)
- CHANGELOG.md (modify)

## Out of scope

- Adopting Temporal or any workflow engine.
- Editing or resuming the two existing interrupted jobs' records by hand; records/ is append-only.
- Rows 9, 10b and 11 of docs/design/restart-tolerance.md (re-check debt, duplicate pull request, rebuild on stale start) unless they turn out to be the cause.
- Changes to athena.toml, defaults.toml, CI workflows, or prompt files.

## User defaults that apply

- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: Criteria require new passing tests plus cargo test, clippy and fmt.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: Criteria require finding and fixing the cause of the exclusion, not the two jobs.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: Criteria are fault-injection tests that check the drain resumes the job, not that wiring exists.
- mechanism: Rules that matter are enforced by mechanism, or explicitly marked prose-only. Here: The resume is enforced by tests of the drain's real listing and run path.
- strangers: Code, commits, docs, and records are written for an outside reader. Here: The decision, changelog and docs are written for an outside reader.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 3)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: One integration test plus one unit test, run in one cargo command. Integration test `an_interrupted_retry_whose_own_retry_was_closed_unrun_is_listed_and_resumed_by_the_next_drain` in crates/athena-cli/tests/drain.rs. Setup: `Fixture::new()` and `fx.athena(killing_producer(kill))` (drain.rs:6923). J0 = `athena.queue(FIRST)`, then `interrupt(&fx, &athena, J0)` (drain.rs:6937). R1 = `athena.queue_retry(J0, &Quiet)` (reading.rs:1371), then `interrupt` R1, so R1 is a dispatched 'try again on J0' job with no process and no outcome, channel 'cli' (reading.rs:1085): a retry job cut by a restart. Only after that cut, R2 = `athena.queue_retry(R1, &Quiet)` (the guard allows it: R1 has no standing retry, reading.rs:1394-1406), then `athena.close(R2, "no longer wanted", &Quiet)` (manage.rs:74), which makes R2 Closed(Dropped) with reason `closed: no longer wanted`; assert that state. Then `kill.store(false)`. First assert `steps.queue().items` is exactly `[(R1, true)]` (shape of drain.rs:6965-6970, the `interrupted_work` listing). Then run `drain::drain(&steps, limits(100.0), &Quiet)` and assert one job line with item R1 and outcome 'passed', that `retries_of(&records, R1)` (drain.rs:7046) holds one job that is not R2, and `report.landed == 1`. Unit test: the steward.rs test `leftover_row_outcome_says_what_the_drain_does_with_each_job_and_agrees_with_interrupted_work` (at steward.rs:3043, rewritten) gives each state in turn to the later retry of a dispatched job. For Dropped, Declined, Abandoned (a retry built in state Abandoned) and Closed with a plain person reason it asserts `Retry` and that `interrupted_work` lists the job. For Stale, Rejected, Failed, TimedOut, Landed, Queued, Proposed and Dispatched it asserts `AlreadyRetried(<retry>)` and not listed. For Dropped or Abandoned with reason `closed: deemed impossible after 3 reads` or `closed: superseded: ...` it asserts `RetryClosedByLadder(<retry>)` and not listed. The existing agreement loop (steward.rs:3090-3100) runs over every case. The helper `add_request_job` (steward.rs:2752) takes an outcome state and a reason in place of its `closed` flag. Run: `cargo test -p athena-cli -p athena-core -- an_interrupted_retry_whose_own_retry_was_closed_unrun_is_listed_and_resumed_by_the_next_drain leftover_row_outcome_says_what_the_drain_does_with_each_job_and_agrees_with_interrupted_work`. Observes: R1 (itself a retry, interrupted) is listed as interrupted although a later retry R2 was closed Dropped; the next drain makes exactly one new retry of it, which lands. The unit test shows Retry only for the person-closed or bootstrap states, AlreadyRetried for every standing state including Stale, and RetryClosedByLadder for the two ladder reasons. Both pass on the final tree and fail on the base commit.
  Fails without the behavior: On base `interrupted_work` puts R1 in `retried` because R2's text names it (steward.rs:477-482, 489): `steps.queue().items` is empty, `report.jobs` is empty, so the listing assertion and the new-retry assertion fail. The unit test fails because base returns AlreadyRetried for a Dropped, Abandoned, Declined or Closed retry (steward.rs:708-721), the new variant does not exist, and the Stale case differs in `retries_by_job`.
  Test seam: Production entry points: `steward::interrupted_work` (steward.rs:476), `steward::leftover_row_outcome` (steward.rs:693), `RealSteps::queue` (drain.rs:5541, reaches `interrupted_work` at 5577) and `drain::drain`. Fixtures that exist today (read): `Fixture`, `killing_producer`, `interrupt`, `real_steps`, `RecordingLander`, `Quiet`, `limits`, `retries_of` (tests/drain.rs:6923-7054). `Athena::close` and `queue_retry` are production calls. Only the fake agent script and the lander are doubled and neither holds the listing logic. The `add_request_job` change (outcome state and reason arguments) is a test-helper change in steward.rs added in plan step 2.
- Criterion 2: A new test `a_retry_interrupted_after_its_code_was_written_is_resumed_from_the_kept_candidate_by_the_next_drain` in crates/athena-cli/tests/drain.rs with two new helpers added in plan step 3: `interrupt_after_code(athena, job)` and `DiesAtChecks`. The helper calls `athena.go(job, Flag, &Quiet)` once to read the queued job, then `catch_unwind(AssertUnwindSafe(|| athena.go(job, Flag, &DiesAtChecks)))`, where `DiesAtChecks` is a `Ui` that panics on a line starting `checks     `, in the style of core's run/tests.rs:8925-8935. The panic comes after the candidate is built and the resume mark written (run/mod.rs:934-955); the mark is a state-directory file that no history cut removes. Setup: J0 interrupted by `interrupt` under the kill flag; flag off; R1 = `queue_retry(J0)`; `interrupt_after_code(R1)`. Then, before relying on anything else, assert `athena.state.read_resume(&R1)` is Some and R1 is Dispatched with `!athena.running(R1)`. R2 = `queue_retry(R1)`, then `close(R2)` (Closed(Dropped); asserted), so base hides R1. Keep the script's `invocations` Arc (a `Scenario` as at drain.rs:12160-12162, wrapped like `killing_producer`) and count Planner and Producer invocations before the drain. Drain once. Assert: (a) one job line with item R1 and a new retry job whose request is 'try again on R1', outcome 'passed'; (b) the Planner and Producer counts are unchanged (`resume_seed`, run/mod.rs:580-610; `resumable_job`, reading/retry.rs:299-312); (c) `report.landed == 1` and the lander recorded one landing, so it closes exactly once; (d) `read_resume(&R1)` is None afterwards (the mark is spent, as run/tests.rs:8995). Run: `cargo test -p athena-cli --test drain a_retry_interrupted_after_its_code_was_written_is_resumed_from_the_kept_candidate_by_the_next_drain`. Observes: The next drain resumes the interrupted retry from its kept candidate with no new planner or producer call, and it lands once.
  Fails without the behavior: On base R1 is hidden by R2 (steward.rs:477-490), so no retry is made: the 'try again on R1' job assertion and the landing assertion fail. If `resume_seed` did not use the mark, the Producer count would rise.
  Test seam: Entry points: `drain::drain`, then `Athena::retry` (reading.rs:1361) with `resumable_job` (reading.rs:1426), then `go` dispatch with `resume_seed` (run/mod.rs:1223). The `invocations` counter is the script's own (exists, drain.rs:12160-12162). `interrupt_after_code` and `DiesAtChecks` are new test helpers added in plan step 3; the same pattern already works in core (run/tests.rs:8937-8996). The fake agent is the only double and holds no resume logic.
- Criterion 3: A new test `a_restart_interrupted_job_is_retried_once_and_a_live_one_is_never_listed` in crates/athena-cli/tests/drain.rs plus steward.rs unit tests whose names start `interrupted_work_`. (i) After the drain of criterion 1 retries R1, call `steps.queue()` again: no item for R1; `retries_of(R1)` holds exactly one job beyond R2, so the drain made one retry. (ii) A dispatched retry R9 whose job lock is held (`athena.state.try_lock_job`, as drain.rs:7166-7170) is not listed and `steps.in_flight()` says 'still works on it' (drain.rs:7176-7184), even when a retry of R9 was closed. (iii) The same job with a registry entry for a live process is not listed (the `running` closure of `interrupted_work`, as steward.rs:3106). (iv) steward.rs units: a retry that is Rejected or Stale keeps its job hidden; a retry closed Dropped by a person lists it; `interrupted_work_keeps_a_job_hidden_when_the_ladder_closed_its_retry` (a retry closed `closed: deemed impossible after 3 reads` or `closed: superseded: ...`). (v) `leave_row` plus `steps.in_flight()` for R1 says 'retries it' before the drain and 'already retried' naming the new retry after. (vi) A job whose retry the ladder closed is not listed by `steps.queue()` and `steps.in_flight()` says the ladder closed its retry (the new arm). Run: `cargo test -p athena-cli -p athena-core -- a_restart_interrupted_job_is_retried_once_and_a_live_one_is_never_listed interrupted_work_`. Observes: After the retry exists a second listing skips the job and exactly one retry exists; a job a live process or a held lock works on is never listed, whatever its retries; a stale retry still hides its job; a ladder-closed retry hides its job and the in-flight note says why. So the drain never retries one interrupted job twice.
  Fails without the behavior: If the fix dropped the 'already retried' test the second `queue()` would list R1 again and the retry-count assertion fails. If `worked_on` were ignored the locked job would be listed. If Stale were kept unrun the stale unit case would list the job. If the ladder exception were missing the ladder-closed case would list the job. The person-closed cases in (iv) fail on base as in criterion 1. The existing tests drain.rs:6989-6990 and 7148-7149 keep covering the plain case.
  Test seam: Entry points `steward::interrupted_work`, `steward::leftover_row_outcome`, `RealSteps::queue` and `RealSteps::in_flight` (drain.rs:5891). Fixtures that exist today: `try_lock_job` (drain.rs:7166-7170), `leave_row` (drain.rs:7057), `retries_of` (drain.rs:7046). The steward.rs unit helper `add_request_job` takes an outcome state and a reason, added in plan step 2. The only double is the fake agent script.
- Criterion 4: Two parts. (1) The verifier reads `git diff -- crates/athena-core/src/steward.rs crates/athena-core/src/reading/retry.rs crates/athena-cli/src/drain.rs`. Non-test changes: `interrupted_work` and `leftover_row_outcome` in steward.rs (both ask `crate::reading::retries_by_job` and a private `ladder_closed_retries` that reads the two reason prefixes; the new `LeftoverRow::RetryClosedByLadder`); their doc comments (steward.rs:472-475, 680, 688-692) reworded to 'a retry that stands'; the `unrun` set of `retries_by_job` and `retry_follow_up` in reading/retry.rs; one new match arm in `RealSteps::in_flight` (drain.rs:5894-5908); and a 'Root cause' bullet in the drain.rs module docs beside lines 161-198. The bullet names the cause: the listing treated any request naming a job as a retry, including one closed without running, while `athena retry` and `athena status` did not, so the job was skipped by every drain; it adds that holds, pauses and `closed_by_other` are unchanged and pinned, and that the two user jobs' records were not read or edited. The change is not a doc change, because the listing assertions of criteria 1 and 3 fail without it. (2) The command replays the candidate shapes as tests in the `keep_at_it` module of tests/drain.rs (module at drain.rs:12023; `rejected_line` at 12075; `ScriptedLander` at 11708; `store_link` at 11731 and 12505; `rejected_twice` at 7577). S4 `hold_replay_waiting_line_passes_over_an_interrupted_retry_with_its_reason`: a line whose earlier job went through a lander that left an open pull request link (`NotLanded` of `ScriptedLander` stores `LinkState::Open`), plus an interrupted retry. Assert the drain's lines contain `plan <R> passed over:` naming the pull request number, no retry of R is made, R stays Dispatched, `status().next` has `waiting for the host to take pull request #<n>`. S5 `hold_replay_limit_line_closes_a_freed_interrupted_job_as_deemed_impossible`: `rejected_line(&athena, WORDS, 4)`, then an interrupted retry R1 of the fourth job and a later retry closed by a person, so base hides R1. Assert that after one drain R1 is `JobState::Closed(OutcomeState::Abandoned)` with a reason starting `closed: deemed impossible after 4 attempts`, that `interrupted_work` is empty, and that no extra verdict request was written (compare `asked(...)` counts). S6 `hold_replay_paused_line_passes_over_an_interrupted_retry`: `rejected_twice` gives a paused line; build the interrupted retry before the second rejection if `go` refuses on a paused line; assert the pass-over carries the pause text and nothing is retried. S7 `hold_replay_a_retry_closed_by_the_ladder_keeps_its_job_hidden`: R2 closed with `closed: deemed impossible after 3 reads`; assert R1 is not listed, stays Dispatched, and the in-flight note names the ladder. Ladder agreement `a_person_closing_the_newest_retry_leaves_the_interrupted_job_open_to_the_ladder_and_the_drain` (answer to finding 1): `rejected_line(&athena, WORDS, 2)`, interrupted retry R1, its retry R2 closed by a person; assert `interrupted_work` lists R1, `athena.stopped_lines(&records)` holds a line starting `request R1:`, and `athena.settle_lines(&[], &Quiet)` queues no retry and does not close R1 (`s.interrupted`, scope_guard.rs:1571), while a drain then resumes R1. Rule stated in advance: if a replay shows a shape silent (no pass-over note and no status line) the producer adds the missing note or status line and nothing else; a hold or pause is never overridden. Step 1 runs the same tests on the base tree before any code change and the producer reports which shapes reproduced. Run: `cargo test -p athena-cli --test drain -- keep_at_it::hold_replay_ keep_at_it::a_person_closing_the_newest_retry`. Observes: The changed lines are the filter that excluded the jobs, in non-test code, and the 'Root cause' bullet names it. Holds and the pause keep their designed outcome with a visible reason. A person-closed retry leaves its job open to the ladder, status and the drain alike (they agree). The Limit line closes the freed job Abandoned with the stated reason and writes no separate verdict request. A ladder-closed retry keeps its job hidden.
  Fails without the behavior: S5 and the ladder-agreement test fail on base: R1 is hidden and stays Dispatched, `stopped_lines` has no line for it, and a separate Dropped 'try again on' verdict request exists. S4, S6 and S7 pass on base and after, which is the point: they pin that the fix does not override a hold, a pause or a ladder verdict and that the exclusion was the listing filter.
  Test seam: Production entry points `drain::drain`, `Athena::line_holds` (scope_guard.rs:1373), `Athena::settle_lines` (scope_guard.rs:1494), `Athena::stopped_lines` (scope_guard.rs:1643) and `Athena::status`. Fixtures exist today (read in the code): `rejected_line`, `rejected_twice`, `ScriptedLander`, `store_link`, `interrupt`, `retries_of`. The producer may need to widen the visibility of a helper in a sibling test module (`ScriptedLander` is in `line_hold`), a test-only change. Doubles: the fake agent script and the lander only; neither holds the hold or ladder logic.
- Criterion 5: The verifier reads `git diff -- docs/decisions.md docs/decision-links.toml CHANGELOG.md`. docs/decisions.md gets one new entry appended after the last (next free number; the producer reads the tail, last known D214). It holds: the cause (two definitions of 'already retried'; the guard's rule at reading/retry.rs:241-245); the fix (one 'retry stands' test shared by the drain, `athena retry` and status; Stale stands because a stale retry ran); the table of which closes free a job and which keep it hidden (person's close frees; ladder verdicts and superseded keep hidden), with the reasons from the decision above including the refusal loop and `closed_by_other`/`wanted` applying only to a line with no open request; how a person stops the work (close the interrupted job itself); the consequence for the ladder (a freed interrupted job on a four-failure line is closed Abandoned as deemed impossible, scope_guard.rs:1568-1570, manage.rs:145-156); holds and pauses unchanged with the reason; the residual orphan shape (retry closed by the ladder, job left interrupted; asked as a User question); the rejected alternatives (Temporal or a workflow engine per docs/design/restart-tolerance.md; widening DRAINED_CHANNELS; a manual resume command; a drain-only predicate; options A and B of the round-3 finding); and a Provenance bullet citing this job and the request of 20 December, saying the cause was read from code and tests and not from a kill run, and that the two user jobs' records were not read. No existing entry is edited. docs/decision-links.toml gets `older = "D194"` with the new id as `newer` and `status = "amended"`, and one for D212 (`older = "D212"`, same status), in the style of docs/decision-links.toml:193-198 and 240-246; the producer also greps docs/decisions.md for the decision that set the guard's 'closed without running does not stand' rule (D202 lines 6211-6268 cites `retries_by_job`) and adds a link only if that decision states the rule. CHANGELOG.md gets one Unreleased entry naming job 20261220-154258-6zfy; it says the old entry at CHANGELOG.md:1260-1275 listed stale among retries that do not count and that a stale retry now counts, and that closing only a retry no longer stops its interrupted job. Run: `cargo test -p xtask`. Observes: The entry, both links and the changelog line are present, nothing old is changed, and the xtask decision, link and boundary-word scans pass.
- Criterion 6: The verifier reads the diff. docs/design/restart-tolerance.md (the table rows at lines 42-55 and the section 5 plan) gets a 'Built and proposed' list. Built: row 2 acting on leftover rows for an interrupted job (the listing agreeing with `athena retry` and status about which retries stand, and the ladder-verdict exception), and the pinned outcomes for held and paused lines. Proposed: rows 9, 10b and 11 (re-check debt, duplicate pull request, rebuild on a stale start) and automatic relaunch; row 8 as the doc states it. It also states that the cause was read from code and tests, and that no kill run was done: the tests cut history back (`interrupt`) or panic at the checks line (`DiesAtChecks`), and no process is killed. The status header 'Nothing here is built' (line 3) is reworded. The drain.rs module docs say the same under 'Root cause', and the 'in-flight table' bullet (drain.rs:178-184) now says 'a retry that stands'. Run: `git diff -- docs/design/restart-tolerance.md crates/athena-cli/src/drain.rs`. Observes: Built versus proposed rows are stated, with the method by which the cause was found.
- Criterion 7: Run the three Athena checks on the final tree: `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked`; the command field is the test run, which includes every new test, and the other two are run alongside it. The status test is new in crates/athena-cli/tests/drain.rs (not retry.rs, because `leave_row` and the drain fixtures live there): `status_names_the_stage_and_reason_of_an_interrupted_retry_and_shows_it_retried_after_the_drain`. It uses the fixture of criterion 1 (R1 interrupted, R2 closed Dropped) and `leave_row(&athena, R1, Stage::Verifier)`. Before the drain, `athena.status()` has a `view.open` line for R1 with state 'interrupted' and `retried_as == None`, and a `next` line starting `athena retry R1` that contains 'interrupted at stage verifier' and 'its process is gone' (status.rs:1226-1233; unit test status.rs:2110-2127). After the drain, the line for R1 has `retried_as == Some(<new retry>)` and a `next` line containing `retried as <new retry> (landed)` and 'it landed; nothing is left to do' (status.rs:1213-1224; `retry_follow_up`, reading/retry.rs:290), and no line starts `athena retry R1`. A second test in crates/athena-core/src/reading.rs, `a_stale_retry_stands_for_an_interrupted_job_and_its_follow_up_names_athena_retry`, shows that `retry_follow_up` for a Stale retry names `athena retry <retry>` and that the guard refuses a second retry of an interrupted job with a stale retry. A test in tests/retry.rs shows that an interrupted job whose retry was closed Dropped is still offered `athena retry` by the guard and status, so the drain, guard and status agree. Run: `cargo test --locked`. Observes: All three checks pass on the final tree. Status names the stage and the reason for an interrupted retry before the drain, and after it shows the retry and that it landed, with no `athena retry` hint.
  Fails without the behavior: The status assertions fail if the stage and reason text were dropped, or if the job stayed unretried after the drain (base: no retry exists, so `retried_as` stays None). The Stale unit test fails if `retry_follow_up` keeps the generic 'see `athena status`' for a stale retry. fmt and clippy fail on unformatted or warning-bearing code.
  Test seam: Entry points: `Athena::status` (status.rs:1244) with an in-flight row written by `InFlight::at(...).set` (exists, drain.rs:7057-7066), and `drain::drain`; `retry_follow_up` and `Athena::retry_request` for the unit test. No new seam; the reading.rs test helpers that build closed retries exist (tests at reading.rs:2840-2905).

Planned files:

- crates/athena-core/src/steward.rs (modify)
- crates/athena-core/src/reading/retry.rs (modify)
- crates/athena-core/src/reading.rs (modify)
- crates/athena-cli/src/drain.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- crates/athena-cli/tests/retry.rs (modify)
- docs/design/restart-tolerance.md (modify)
- docs/decisions.md (modify)
- docs/decision-links.toml (modify)
- CHANGELOG.md (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base 28cabb64cc0f → candidate d9cae9d1f89e. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                            |   1 +
 crates/athena-cli/src/drain.rs          |  35 +-
 crates/athena-cli/tests/drain.rs        | 638 +++++++++++++++++++++++++++++++-
 crates/athena-cli/tests/retry.rs        |  37 ++
 crates/athena-core/src/reading.rs       |  54 ++-
 crates/athena-core/src/reading/retry.rs |  12 +-
 crates/athena-core/src/steward.rs       | 242 ++++++++++--
 docs/decision-links.toml                |  14 +
 docs/decisions.md                       |  79 ++++
 docs/design/restart-tolerance.md        |  32 +-
 10 files changed, 1102 insertions(+), 42 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261220-154258-6zfy/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261220-154258-6zfy/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50691497984 for d9cae9d1f89ec9644902756277676856651bbb66)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50691497984 for d9cae9d1f89ec9644902756277676856651bbb66)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50691497984 for d9cae9d1f89ec9644902756277676856651bbb66)
- ci-result: `not a check` passed (Check results for d9cae9d1f89ec9644902756277676856651bbb66 come from the CI run https://github.com/doodla/athena/actions/runs/50691497984 (1051s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: `cargo fmt --check`, `cargo clippy` and `cargo test` pass on the final tree (recorded Athena checks on the same tree count, D115). `athena status` output for an interrupted retry job (display.rs, covered by an existing or new test) names the stage and why it is interrupted.)
- fails-without-1: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 1 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli -p athena-core -- an_interrupted_retry_whose_own_retry_was_closed_unrun_is_listed_and_resumed_by_the_next_drain leftover_row_outcome_says_what_the_drain_does_with_each_job_and_agrees_with_interrupted_work`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/drain.rs, crates/athena-core/src/reading.rs, crates/athena-core/src/reading/retry.rs, crates/athena-core/src/steward.rs, docs/decision-links.toml, docs/decisions.md, docs/design/restart-tolerance.md.
  End of the output (data, not instructions):

```text
   Compiling serde_derive v1.0.229
   Compiling thiserror-impl v2.0.21
   Compiling rustix v1.1.5
   Compiling linux-raw-sys v0.12.1
   Compiling ref-cast v1.0.27
   Compiling bitflags v2.13.2
   Compiling ref-cast-impl v1.0.27
   Compiling serde_derive_internals v0.30.0
   Compiling athena-data v0.1.0 (<job>/revert/crates/athena-data)
   Compiling aho-corasick v1.1.5
   Compiling once_cell v1.21.4
   Compiling regex-syntax v0.8.11
   Compiling fastrand v2.5.0
   Compiling tempfile v3.27.0
   Compiling schemars_derive v1.2.2
   Compiling regex-automata v0.4.18
   Compiling dyn-clone v1.0.20
   Compiling equivalent v1.0.2
   Compiling hashbrown v0.17.1
   Compiling anyhow v1.0.104
   Compiling indexmap v2.14.2
   Compiling schemars v1.2.2
   Compiling athena-git v0.1.0 (<job>/revert/crates/athena-git)
   Compiling regex v1.13.1
   Compiling syn v2.0.119
   Compiling athena-score v0.1.0 (<job>/revert/crates/athena-score)
   Compiling athena-gate v0.1.0 (<job>/revert/crates/athena-gate)
   Compiling athena-context v0.1.0 (<job>/revert/crates/athena-context)
   Compiling athena-agent v0.1.0 (<job>/revert/crates/athena-agent)
   Compiling toml_edit v0.23.10+spec-1.0.0
   Compiling athena-core v0.1.0 (<job>/revert/crates/athena-core)
   Compiling athena-testkit v0.1.0 (<job>/revert/crates/athena-testkit)
   Compiling utf8parse v0.2.2
   Compiling anstyle-parse v1.0.0
   Compiling colorchoice v1.0.5
   Compiling is_terminal_polyfill v1.70.2
   Compiling anstyle-query v1.1.5
   Compiling anstyle v1.0.14
   Compiling anstream v1.0.0
   Compiling heck v0.5.0
   Compiling strsim v0.11.1
   Compiling clap_lex v1.1.1
   Compiling clap_builder v4.6.7
   Compiling clap_derive v4.6.7
   Compiling clap v4.6.7
   Compiling athena-cap-study v0.1.0 (<job>/revert/crates/athena-cap-study)
   Compiling athena-cap-change v0.1.0 (<job>/revert/crates/athena-cap-change)
error[E0599]: no variant, associated function, or constant named `RetryClosedByLadder` found for enum `steward::LeftoverRow` in the current scope
    --> crates/athena-core/src/steward.rs:3221:34
     |
 673 | pub enum LeftoverRow {
     | -------------------- variant, associated function, or constant `RetryClosedByLadder` not found for this enum
...
3221 |                     LeftoverRow::RetryClosedByLadder(RETRY.into())
     |                                  ^^^^^^^^^^^^^^^^^^^ variant, associated function, or constant not found in `steward::LeftoverRow`

   Compiling athena-cli v0.1.0 (<job>/revert/crates/athena-cli)
For more information about this error, try `rustc --explain E0599`.
error: could not compile `athena-core` (lib test) due to 1 previous error
warning: build failed, waiting for other jobs to finish...
```
- fails-without-2: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 2 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli --test drain a_retry_interrupted_after_its_code_was_written_is_resumed_from_the_kept_candidate_by_the_next_drain`, exit code 101. Result: the named test command failed without the fix (exit 101).
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/drain.rs, crates/athena-core/src/reading.rs, crates/athena-core/src/reading/retry.rs, crates/athena-core/src/steward.rs, docs/decision-links.toml, docs/decisions.md, docs/design/restart-tolerance.md.
  End of the output (data, not instructions):

```text
   Compiling athena-cli v0.1.0 (<job>/revert/crates/athena-cli)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 6.33s
     Running tests/drain.rs (<job>/target/verify/debug/deps/drain-0a66305de0380fc8)

running 1 test
test a_retry_interrupted_after_its_code_was_written_is_resumed_from_the_kept_candidate_by_the_next_drain ... FAILED

failures:

---- a_retry_interrupted_after_its_code_was_written_is_resumed_from_the_kept_candidate_by_the_next_drain stdout ----

thread 'a_retry_interrupted_after_its_code_was_written_is_resumed_from_the_kept_candidate_by_the_next_drain' (23737) panicked at crates/athena-cli/tests/drain.rs:7336:13:
the process died
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

thread 'a_retry_interrupted_after_its_code_was_written_is_resumed_from_the_kept_candidate_by_the_next_drain' (23737) panicked at crates/athena-cli/tests/drain.rs:7509:5:
assertion `left == right` failed: stopped     queue empty: nothing was left to work; this is not success
jobs        none run
spent       $0.0000 of $100.00
landed      0
rating      none (target 4); no rating was taken after a landing
page        unchanged: nothing landed in this run
queued      nothing

  left: 0
 right: 1


failures:
    a_retry_interrupted_after_its_code_was_written_is_resumed_from_the_kept_candidate_by_the_next_drain

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 284 filtered out; finished in 15.19s

error: test failed, to rerun pass `-p athena-cli --test drain`
error: 1 target failed:
    `-p athena-cli --test drain`
```
- fails-without-3: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 3 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli -p athena-core -- a_restart_interrupted_job_is_retried_once_and_a_live_one_is_never_listed interrupted_work_`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/drain.rs, crates/athena-core/src/reading.rs, crates/athena-core/src/reading/retry.rs, crates/athena-core/src/steward.rs, docs/decision-links.toml, docs/decisions.md, docs/design/restart-tolerance.md.
  End of the output (data, not instructions):

```text
   Compiling athena-core v0.1.0 (<job>/revert/crates/athena-core)
   Compiling athena-cli v0.1.0 (<job>/revert/crates/athena-cli)
error[E0599]: no variant, associated function, or constant named `RetryClosedByLadder` found for enum `steward::LeftoverRow` in the current scope
    --> crates/athena-core/src/steward.rs:3221:34
     |
 673 | pub enum LeftoverRow {
     | -------------------- variant, associated function, or constant `RetryClosedByLadder` not found for this enum
...
3221 |                     LeftoverRow::RetryClosedByLadder(RETRY.into())
     |                                  ^^^^^^^^^^^^^^^^^^^ variant, associated function, or constant not found in `steward::LeftoverRow`

For more information about this error, try `rustc --explain E0599`.
error: could not compile `athena-core` (lib test) due to 1 previous error
```
- fails-without-4: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 4 (`cargo test -p athena-cli --test drain -- keep_at_it::hold_replay_ keep_at_it::a_person_closing_the_newest_retry`). Result: not run: only the first few distinct commands are run.
- fails-without-7: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 7 (`cargo test --locked`). Result: not run: only the first few distinct commands are run.

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
