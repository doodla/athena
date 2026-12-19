# Job 20261219-183740-48gz: verify "Retry: drain retries stopped requests, then closes as deemed impossible"

## Request (verbatim)

> try again on 20261219-065123-x91d

## Reading (accepted by the user)

Retry of job 20261219-065123-x91d (rejected only because the unrelated flaky test a_failed_check_retries_from_the_base failed in CI). Re-deliver the keep-at-it drain change: a request stopped by 2 unlanded attempts or two refused readings is retried with a diagnosis, then closed with a recorded "deemed impossible" reason after a stated limit. Audience: Sri and the person running Athena, who read the drain and status output.

Assumptions:
- Previous job 20261219-065123-x91d: its candidate's drain work is redone from the base (retry starts from base). Findings addressed: (1) failed test a_failed_check_retries_from_the_base in crates/athena-cli/tests/retry.rs:988 is a known flaky test in code the job did not change; the job does not edit it (out of scope), and the producer must run the full cargo test and cite it, and the verifier may cite a pass on the final tree. (2) crates/athena-cli/src/drain.rs and crates/athena-cli/src/main.rs (drain help) were changed by the candidate and are needed; they are now deliverables, so that work is kept. (3) Missing tests are added: a three-worker ladder test for the 'at most workers minus 1' extra attempts, and a case where repeated identical rejections pause the line. (4) The stale 'awaiting diagnosis' comment in tests/drain.rs is fixed. (5) Refused-reading requests get one reworded or diagnosed attempt before a terminal close, rather than closing straight away. (6) The deem_impossible race is closed by recording the verdict and the close as one step, so a parallel worker cannot pick the request up in between. (7) Gaps stay documented limits: a pull request closed unmerged waiting, and Hestia re-queuing a deemed-impossible cause.
- Code survey: read crates/athena-cli/src/drain.rs (drain loop, wave handling, queue_owed_retry), crates/athena-core/src/scope_guard.rs (D127 hold at 2 unlanded attempts, deem_impossible, around lines 1387-1421), crates/athena-core/src/status.rs (status notes), crates/athena-core/src/reading.rs and steward.rs (refused-reading stop), crates/athena-cli/tests/drain.rs and tests/retry.rs. The entry is the drain command; the line stage is derived from existing records each time, so no new record file or AnyRecord variant is added and check_record_file is not affected. The effect is measured directly by drain tests that run the real drain over built lines and check the queued retry or the recorded close.
- Existing code: the criteria extend crates/athena-core/src/scope_guard.rs, crates/athena-cli/src/drain.rs and crates/athena-core/src/status.rs rather than adding a new mechanism; the append-only docs/decisions.md and docs/decision-links.toml are only appended.
- Term ladder: the retry ladder is the ordered attempts on one line: attempt 1, then retry with diagnosis, then at most a stated number of further attempts, then a terminal 'deemed impossible' close.
- Environment: none beyond local cargo; CI results of the candidate are read only as recorded checks. No workflow, push or PR change; athena.toml and defaults.toml are not changed.
- The bound on retries is a constant in athena-core, not a config key, so no governance file changes; Consumers: none found.

## Acceptance criteria

1. [behavior] A drain test in crates/athena-cli/tests/drain.rs builds a line with 2 unlanded attempts. `cargo test -p athena-cli --test drain` shows the drain no longer only passes it over with 'the drain will not retry it': it queues a retry naming the newest failed job and the attempt number, or closes the request with a recorded 'deemed impossible' reason. The test fails on the old code.
2. [behavior] A drain test with a request whose last two readings were refused shows it gets one diagnosed or reworded attempt, then a recorded terminal close naming the refusing rule, never left passed over with no outcome. Run `cargo test -p athena-cli --test drain`.
3. [behavior] A bounded-retry test shows that a request that keeps failing ends in a recorded 'deemed impossible' reason after a stated limit, so the drain cannot loop forever, and a three-worker test shows at most workers minus 1 extra attempts. Run `cargo test -p athena-core` and `cargo test -p athena-cli --test drain`.
4. [behavior] A drain test shows that repeated identical rejections pause the line, and that recording the deemed-impossible verdict does not queue a request a parallel worker could pick up. Run `cargo test -p athena-cli --test drain`.
5. [content] Grep of crates/ finds no 'awaiting diagnosis' or 'awaiting diagnosis (not built yet)' in crates/athena-core/src/status.rs, scope_guard.rs, crates/athena-cli/src/drain.rs, main.rs or tests/drain.rs; every stopped request in status shows a next retry or a terminal reason.
6. [content] A new appended entry in docs/decisions.md, with a Provenance bullet quoting Sri's words, records the keep-at-it rule, the terminal 'impossible' verdict and the documented limits; docs/decision-links.toml links it if it amends D127; CHANGELOG.md records the change. No existing decisions entry, records/ file or crates/athena-cli/tests/retry.rs is edited.
7. [behavior] The change refuses no more readings than before: expected 0% of newly refused readings. The recorded Athena checks `cargo test --locked`, `cargo clippy --all-targets` and `cargo fmt --check` pass on the final tree, and the producer runs the full `cargo test` and cites it.

## Expected deliverables

- crates/athena-core/src/scope_guard.rs (modify)
- crates/athena-core/src/reading.rs (modify)
- crates/athena-core/src/status.rs (modify)
- crates/athena-core/src/steward.rs (modify)
- crates/athena-cli/src/drain.rs (modify)
- crates/athena-cli/src/main.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)
- docs/decision-links.toml (modify)

## Out of scope

- Fixing the flaky test a_failed_check_retries_from_the_base in crates/athena-cli/tests/retry.rs, or adding a baseline/rerun for failed test checks
- Fixing the build-cache stats permission or building steps 5 to 10 of the async-drain design
- Rewriting job planning or its critic rounds
- The flaky-test cost rule
- Bounding a line whose pull request was closed unmerged, and stopping Hestia from re-queuing a deemed-impossible cause (kept as documented limits)
- Editing records/ or existing decisions entries
- athena.toml, defaults.toml and workflow files

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criteria check a stopped request ending in a retry or a recorded terminal reason, not the code existing.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: cargo test, clippy and fmt are required to pass and be cited.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The fix is in the drain stop rules, not in the single stuck requests.
- thrash-stop: If the same item fails twice in a loop, the loop stops and reports thrashing. Prose-only: no loop code detects it yet. Here: A stated retry bound ends in a terminal close.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 5)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: A new `mod keep_at_it` in crates/athena-cli/tests/drain.rs, in the style of mod line_hold (tests/drain.rs:11412-11728), over a real Fixture with RealSteps and the existing ScriptedLander/`numbered` helpers. A new `rejecting_verdict_for(n)` returns the verdict of `rejecting_verdict` (tests/drain.rs:6097) with words that differ per call (digits are removed by normalise_criterion, scope_guard.rs:249, so vary words), applied to each verifier turn by a wrapper script like `numbered` (11478) that sets turn.structured, so T4 (scope_guard.rs:66) does not pause the line. TEST A `a_line_with_two_unlanded_attempts_gets_a_retry_naming_the_newest_failed_job`: drain 1 with Limits max_jobs = 2: the item fails (attempt 1), its in-loop retry fails (attempt 2, hard 2); the between-waves settle (before the steps.queue() at drain.rs:3900) queues the owed retry; the next run_job returns JobLimit (drain.rs:1878-1879); the after-loop settle writes nothing more. Assert the records before drain 2. Then queue a third request with the same words and run drain 2 with no limit. TEST B `historical_lines_with_no_open_request_are_left_alone` (finding 5): the fixture lines are built OUTSIDE any drain, with Athena::queue, Athena::go (called twice per attempt: read, then run, as tests/drain.rs:6684-6685), Athena::retry (as 3370-3373) and Athena::close, so no code path of the new settle runs while they are built (Athena::settle_lines has no caller except Steps::settle, which only Drain::settle calls). Lines: L2 (words W2) two rejected attempts; L4 (W4) four rejected attempts; LP (W5) two rejected attempts, then a fresh request of W5 that a person closes with Athena::close, so the newest request is closed by a person and none is open; LH (W6) two rejected attempts, then a fresh request of W6 put on hold with Athena::set_hold (reading.rs:1077); and W7, one queued request the drain works and fails twice (the positive control). BEFORE the drain the test loads Records and asserts, through `athena_core::scope_guard::{request_records, group_lines, line_attempts, Verdict}` (all pub), that the hard counts are 2, 4, 2 and 2, that no pause file exists (`pause_path`), and through `steward::queued_work` plus `interrupted_work` that the open set is exactly the LH request and the W7 request, and that LH's request `on_hold()`. It notes the head, runs the drain with max_jobs = 2, then asserts no commit since the head names a request or job of L2, L4, LP or LH, LH's request is still Queued and on hold, and the only new 'try again on' request names W7's newest failed job. Scope_guard unit tests: `a_line_with_no_open_request_whose_newest_request_a_person_closed_gets_no_retry`, `a_line_whose_open_request_is_on_hold_gets_no_retry_and_no_close` (hard 2 and hard 4), `a_line_is_wanted_only_when_open_or_worked`, `an_older_open_request_keeps_its_line_wanted_when_the_newest_request_was_closed`. Run: `cargo test -p athena-cli --test drain keep_at_it::a_line_with_two_unlanded_attempts_gets_a_retry_naming_the_newest_failed_job && cargo test -p athena-cli --test drain keep_at_it::historical_lines_with_no_open_request_are_left_alone && cargo test -p athena-core scope_guard`. Observes: Test A: after drain 1 the records hold one queued job whose request text is 'try again on <newest failed job id>' and the drain notes 'queued retry <id> of <job> (attempt 3 of at most 4)'; the output has no 'will not retry it' line; the after-loop settle queues no second retry. In drain 2 the third request is listed held ('waiting on retry <id>'), the retry runs as attempt 3 and its in-loop retry as attempt 4, and the third request ends Closed(Dropped) with a reason containing 'deemed impossible' and no producer run for it. Test B: the preconditions hold before the drain (hard 2, 4, 2, 2; the open set is the on-hold request and the W7 request); after it the abandoned lines, the person-closed line and the on-hold line have no new commit, and only W7 has a queued retry. The unit tests show no retry or close for an on-hold line at hard 2 and hard 4, none for a no-open line whose newest request a person closed, and a retry for an older open request behind a closed newest one.
  Fails without the behavior: On the old code the line is passed over with 'will not retry it', no retry job is queued and the third request stays open, so the asserts on the queued retry text, on 'attempt 3 of at most 4' and on the close fail. Without the worked-set and on-hold scope, Test B finds a retry or a verdict for L2, L4 or LH, and the unit tests find a retry queued against the hold.
  Test seam: Entry point drain::drain (drain.rs:3691) with RealSteps over a real Fixture; Limits has max_jobs (exists: tests/drain.rs:11424-11478 style, work_everything). The script agent, `numbered` and ScriptedLander are injected through the Fixture (exist); Athena::queue/go/retry/close/set_hold are production entry points (exist). `rejecting_verdict_for(n)` and its wrapper script are added by plan step 11; Steps::settle, Drain::settle, Athena::settle_lines and the worked-set plumbing by steps 2 and 7; the unit tests use the existing `Rig` (rig, rig_counting, scripted verdicts as Option<usize> criterion indices that differ per call; scope_guard.rs:1357-1413).
- Criterion 2: A test in tests/drain.rs using the refusal fixture of the a_request_refused_twice_for_the_same_reason_* tests (tests/drain.rs:4824-5008), whose fake reader is refused by one named rule every time. The fixture makes two refused reads (one `ask` plus one drain read), then runs `drain::drain` with RealSteps. The script records the prompt of every reader invocation with its read number. A second case has the third read accepted. Assert only on the FIRST reader invocation of each read, because each refused read runs a second invocation with the refusal as its correction (reading.rs:545-562). Unit tests in reading.rs cover 0, 1, 2 and 3 refusals, two different rules, a reader failure between, OTHER_READING_RULE, a seeded run stored as attempt 1, an on-hold request never closed. Run: `cargo test -p athena-cli --test drain keep_at_it::a_request_refused_by_one_rule_gets_one_seeded_read_then_a_recorded_close && cargo test -p athena-core reading`. Observes: The reader runs a third time. The first invocation of read 1 and of read 2 carries no refusal heading; the first invocation of read 3 carries the refusal heading, the rule id and the stored text (the seed). After the third refusal the request is Closed(Dropped) with a reason containing 'deemed impossible' and the rule id, and it is not in steps.queue(). The seeded run is stored as attempt 1, so the rung counts 3 reads, not 4. In the accepted case the third reading is accepted and the item runs normally.
  Fails without the behavior: Old code stops at two refusals (drain.rs:2459-2461): no third read, no close, so every assert fails. A plain third read with no seed fails the first-invocation prompt assert.
  Test seam: drain::drain with RealSteps and the fake reader script (exist). `refusal_rung`, `refusal_seed`, `read_seeded` (reading.rs), `steward::diagnose_work`, Steps::diagnose_owed and the close in settle are added by plan steps 3, 4, 7 and 8.
- Criterion 3: (a) scope_guard.rs unit tests on the hold and the rung with the existing `Rig`: hard 1 gives no hold; hard 2 and 3 hold a fresh unstarted request only; hard 4 gives Impossible; `two_open_retries_on_one_line_are_not_held_and_a_fresh_request_is`; `a_closed_retry_item_asked_at_hard_four_is_held` and `a_closed_fresh_item_asked_at_hard_four_is_held` (finding 2); a closed fresh item and a closed retry item at hard 2, 3 and 4 give the Retry rung or Impossible; four verified-but-unlanded attempts are waiting and never Impossible; the Superseded tests of decision 6. (b) `a_failing_line_ends_in_a_recorded_deemed_impossible_reason_after_four_attempts`: a serial drain over a line that never lands asserts exactly 4 hard attempts and a Dropped verdict job whose reason names 'deemed impossible after 4 attempts'. (c) `a_three_worker_drain_overshoots_the_limit_by_at_most_two`: the line is built outside the drain (three same-words requests each rejected, so hard 3, then three `Athena::queue_retry` requests of three different failed jobs), each retry's reading with disjoint touched paths so the plan puts them in ONE group; it runs `drain::drain_concurrent(&steps, limits, &ui, 3)`; the fake producer counts in-flight attempts with an AtomicUsize and waits, bounded, until 3 are in flight. (d) `a_retry_item_that_started_at_one_failure_ends_with_a_queued_retry`. Run: `cargo test -p athena-core && cargo test -p athena-cli --test drain keep_at_it`. Observes: (a) every rung as listed, including both retries Run and both closed items at hard 4 held. (b) exactly 4 hard attempts and the recorded 'deemed impossible after 4 attempts' reason. (c) max_overlap >= 2 (all three started), total hard attempts between 4 and 6 (4 + (3 - 1)), a deemed-impossible close exists, the drain ends Stop::QueueEmpty. (d) a queued 'try again on' job (attempt 4 of at most 4) after a retry item that started at hard 1 failed twice.
  Fails without the behavior: Without the ladder, same-words requests are passed over with no limit and no terminal close. If retries held each other max_overlap would be 0; if rule (b) did not hold a closed item at its own loop top the total would reach 9 and the 4..6 assert fail; without the cap a failing line would loop.
  Test seam: drain::drain_concurrent exists (drain.rs:3706; used by tests/drain.rs:4997, 10316, 10385). Athena::line_holds exists (scope_guard.rs:1079) and gains the kind-aware rule (plan step 1); settle_lines, GIVE_UP_ATTEMPTS and LineHold.kind are added by steps 1 and 2. The in-flight counter is test closure state shared across worker threads as the existing concurrent tests do; the failed jobs and queued retries are built with Athena::queue, go and queue_retry (exist).
- Criterion 4: Two tests in tests/drain.rs. (a) A verifier that rejects with the SAME unmet criterion twice (rejected_twice(rejecting_verdict(), rejecting_verdict()), tests/drain.rs:7323-7339): after `drain::drain`, steps.paused(&[item]) is non-empty (T4_REJECTIONS = 2, scope_guard.rs:66) and settle queued nothing for the line (settle skips paused lines via line_pause, scope_guard.rs:1010). (b) A line is driven to hard 4 with no open request while this drain worked it. The test lists every commit of the records branch since the head noted before the drain, loads Records at each commit (Records::load, as reading.rs:1324 does) and checks the verdict job. A second drain runs no producer for the line. Run: `cargo test -p athena-cli --test drain keep_at_it::identical_rejections_pause_the_line_and_the_verdict_is_one_commit`. Observes: (a) the item ends Paused and no 'try again on' job is queued. (b) At every commit in the range the verdict job is absent or already closed; no commit shows an open queued request on the line; the one commit that adds it also holds its Score and Outcome (Dropped, 'closed: deemed impossible: ...'). It is not in steps.queue().
  Fails without the behavior: Without pause-first ordering the ladder would queue a retry on a paused line (retry_request refuses it, reading.rs:1328, so a note instead of Paused). Without the single-commit verdict a commit would show an open queued request, which the commit-range assert catches.
  Test seam: drain::drain with RealSteps, steps.paused and steps.queue() (exist; paused-line tests at tests/drain.rs:7342-7460). record_verdict and settle_lines are added by plan step 2; the commit walk uses the fixture's Git handle (exists).
- Criterion 5: A tests/drain.rs test reads the five files of the criterion with std::fs from CARGO_MANIFEST_DIR (status.rs, scope_guard.rs, drain.rs, main.rs, tests/drain.rs) and asserts none contains the old phrases; the phrases are built with join so the test file does not contain them. Sites to clear (Grep of crates/): main.rs:312-313; drain.rs:55, 62, 938-939, 2529, 2921 (and the ItemEnd::Awaiting sites 1671, 2427, 3392); scope_guard.rs:1124, 1138, 1825; tests/drain.rs:11561, 11571, 11595, 11623, 11651, 11679, 11726; status.rs has none. status.rs unit tests build a records fixture with an OPEN request on a stopped line at hard 2 (retry owed), with an open retry, with unlanded pull requests (waiting for the host), at hard 4 with an open carrier (will be closed), a retry item that failed twice at hard 3, a line whose open request is on hold, a line whose newest request a person closed but with an older open request (retry owed), a paused line, and a refused request at 2 and at 3 reads, and assert status() `next` has one line for each; and that an old closed line with no open request has none. The drain --help text is asserted to state the ladder, the limits 4 and 3, the kill-switch, process-death and panic limit, and the other documented limits. Run: `cargo test -p athena-cli --test drain keep_at_it::no_stale_wording_and_every_stopped_request_shows_a_next_step && cargo test -p athena-core status`. Observes: No match for the old phrases. Status lines such as 'line L: 2 attempts did not land; retry of J owed (attempt 3 of at most 4)', 'waiting on retry R', 'waiting for the host to take pull request #N', 'will be closed as deemed impossible after 4 attempts', 'on hold: athena release R lets the ladder go on', and for a refused request 'a diagnosed read is owed' or 'closed: deemed impossible'.
  Fails without the behavior: The old hold note and help still hold the phrase, so the scan fails. Without stopped_lines status shows no next line for a stopped request, so the status asserts fail.
  Test seam: Athena::status (status.rs:1244) with a Records fixture; Athena::stopped_lines is added by plan step 5. display.rs renders `next` unchanged. The scan reads files directly; no seam is needed.
- Criterion 6: Append D212 after D211 (docs/decisions.md:6658) in the format of D127 (decisions.md:3173-3206: Status, Case, Decision, Alternatives, Tradeoff, Reversal cost, Provenance). It says 'Amends D127' and records the keep-at-it rule, the limits 4 and 3, the settle step and its scope (wanted lines: not on hold, an open request or worked, tail rule), the single-commit verdict, and the documented limits: a pull request closed unmerged is not bounded; Hestia may re-queue a deemed-impossible cause; a re-ask with the same words joins the line and is closed again until the words change; the refused-read count is per request and alternating rules do not reach 3; a retry owed to a line with no open request is lost when settle cannot queue it (the kill switch, the config budget preflight) or does not run (process death, worker panic), with `athena retry <job>` the way back. The Provenance bullet quotes only text the producer is given, verbatim and labelled (the request text of this job 'try again on 20261219-065123-x91d' and the accepted reading's sentence); it says Sri's earlier wording is not in the snapshot (no records/) and invents no quote. Append [[link]] older = 'D127', newer = 'D212', status = 'amended' to docs/decision-links.toml (the file's single [[governs]] table names no path of this change, so no extra reconciliation is required) and an Unreleased entry in CHANGELOG.md. Run: `git diff --stat`. Observes: docs/decisions.md and docs/decision-links.toml show added lines only; CHANGELOG.md shows an Unreleased addition; nothing under records/, no crates/athena-cli/tests/retry.rs, no crates/athena-core/src/reading/retry.rs and no earlier decisions text appear. `cargo test --locked` runs the decisions and links tests of xtask and passes.
- Criterion 7: The plan adds no reading check, parser, stem list or refusal text. `refusal_rung` and `refusal_seed` count refusals that build_reading and refusing_check already made (reading.rs:737-753, 1572-1596); the seed changes only the correction text of the reader brief; closing a request at 3 refusals ends a request, it does not refuse a reading. Superseded compares request words with the existing `normalise` (scope_guard.rs:35, 856), a grouping function, not a gate. Input forms of the new counters, each with a reading.rs unit test: one refusal, two by one rule, three, two different rules, a reader failure between, OTHER_READING_RULE, a seeded run stored as attempt 1. No form of INPUT_FORMS is touched, so no corpus case is added; crates/athena-core/tests/refusal_corpus.rs reads reading.rs and its children by include_str (refusal_corpus.rs:3232-3247) and locates `pub fn refusing_check(` and `pub fn check_reading_acceptance(` by heading, so the plan leaves those two functions and their `step!(check_...)` lines untouched; the cases that read them are corpus_cases_get_the_expected_outcome (3168), corpus_covers_the_listed_input_forms (3213), every_acceptance_check_has_a_refusing_corpus_case (3292) and no_check_bypasses_refusing_check (3719). The producer and the verifier run `cargo test -p athena-core --test refusal_corpus` unchanged, and the producer runs the full `cargo test --locked`, citing a_failed_check_retries_from_the_base (crates/athena-cli/tests/retry.rs:988), a known flaky test in code this job does not change; the verifier may cite a pass on the final tree. Also `cargo clippy --all-targets --locked -- -D warnings` and `cargo fmt --all --check`. Run: `cargo test -p athena-core --test refusal_corpus && cargo test --locked && cargo clippy --all-targets --locked -- -D warnings && cargo fmt --all --check`. Observes: The three recorded checks pass (test, clippy, fmt) and the refusal corpus is unchanged; newly refused readings are 0, because no code path adds a refusal: a request that was refused twice is read once more, never refused earlier.
  Fails without the behavior: A change that altered reading acceptance would fail the reading.rs rule tests and refusal_corpus; a clippy or fmt slip fails the recorded checks; a seeded read stored as attempt 2 would fail the read_ends unit test.
  Test seam: cargo over the workspace. build_reading and refusing_check are unchanged; the seeded read goes through the same read_once. The seeded parameter is added by plan step 3 and driven by reading.rs unit tests with the fake agent.

Planned files:

- crates/athena-core/src/scope_guard.rs (modify)
- crates/athena-core/src/reading.rs (modify)
- crates/athena-core/src/steward.rs (modify)
- crates/athena-core/src/status.rs (modify)
- crates/athena-cli/src/drain.rs (modify)
- crates/athena-cli/src/main.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)
- docs/decision-links.toml (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within 5 points of the declared share, so the job is not held.

Declared share: 0% of newly refused readings (the job is held above the declared share plus 5 points).

## The change

Base 4e6ded71c9c6 → candidate 78ea492c2577. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                          |    1 +
 crates/athena-cli/src/decisions.rs    |    4 +-
 crates/athena-cli/src/drain.rs        |  218 +++++--
 crates/athena-cli/src/main.rs         |   19 +-
 crates/athena-cli/tests/drain.rs      |  782 ++++++++++++++++++++-----
 crates/athena-core/src/reading.rs     |  278 ++++++---
 crates/athena-core/src/scope_guard.rs | 1036 +++++++++++++++++++++++++++++++--
 crates/athena-core/src/status.rs      |    4 +-
 crates/athena-core/src/steward.rs     |   29 +-
 docs/decision-links.toml              |    8 +
 docs/decisions.md                     |   62 ++
 11 files changed, 2099 insertions(+), 342 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261219-183740-48gz/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261219-183740-48gz/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50540460621 for 78ea492c257708e1b8ed02c521514cc81fd78769)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50540460621 for 78ea492c257708e1b8ed02c521514cc81fd78769)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50540460621 for 78ea492c257708e1b8ed02c521514cc81fd78769)
- ci-result: `not a check` passed (Check results for 78ea492c257708e1b8ed02c521514cc81fd78769 come from the CI run https://github.com/doodla/athena/actions/runs/50540460621 (1264s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: The change refuses no more readings than before: expected 0% of newly refused readings. The recorded Athena checks `cargo test --locked`, `cargo clippy --all-targets` and `cargo fmt --check` pass on the final tree, and the producer runs the full `cargo test` and cites it.)
- fails-without-1: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 1 (`cargo test -p athena-cli --test drain keep_at_it::a_line_with_two_unlanded_attempts_gets_a_retry_naming_the_newest_failed_job && cargo test -p athena-cli --test drain keep_at_it::historical_lines_with_no_open_request_are_left_alone && cargo test -p athena-core scope_guard`). Result: not run: not a plain cargo test command.
- fails-without-2: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 2 (`cargo test -p athena-cli --test drain keep_at_it::a_request_refused_by_one_rule_gets_one_seeded_read_then_a_recorded_close && cargo test -p athena-core reading`). Result: not run: not a plain cargo test command.
- fails-without-3: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 3 (`cargo test -p athena-core && cargo test -p athena-cli --test drain keep_at_it`). Result: not run: not a plain cargo test command.
- fails-without-4: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 4 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli --test drain keep_at_it::identical_rejections_pause_the_line_and_the_verdict_is_one_commit`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/drain.rs, crates/athena-cli/src/main.rs, crates/athena-core/src/reading.rs, crates/athena-core/src/scope_guard.rs, crates/athena-core/src/status.rs, crates/athena-core/src/steward.rs, docs/decision-links.toml, docs/decisions.md.
  End of the output (data, not instructions):

```text
   Compiling dyn-clone v1.0.20
   Compiling hashbrown v0.17.1
   Compiling regex-automata v0.4.18
   Compiling anyhow v1.0.104
   Compiling indexmap v2.14.2
   Compiling schemars v1.2.2
   Compiling athena-git v0.1.0 (<job>/revert/crates/athena-git)
   Compiling regex v1.13.1
   Compiling utf8parse v0.2.2
   Compiling athena-score v0.1.0 (<job>/revert/crates/athena-score)
   Compiling athena-gate v0.1.0 (<job>/revert/crates/athena-gate)
   Compiling athena-context v0.1.0 (<job>/revert/crates/athena-context)
   Compiling athena-agent v0.1.0 (<job>/revert/crates/athena-agent)
   Compiling anstyle-parse v1.0.0
   Compiling syn v2.0.119
   Compiling toml_edit v0.23.10+spec-1.0.0
   Compiling anstyle v1.0.14
   Compiling colorchoice v1.0.5
   Compiling is_terminal_polyfill v1.70.2
   Compiling anstyle-query v1.1.5
   Compiling anstream v1.0.0
   Compiling heck v0.5.0
   Compiling clap_lex v1.1.1
   Compiling strsim v0.11.1
   Compiling clap_derive v4.6.7
   Compiling clap_builder v4.6.7
   Compiling athena-core v0.1.0 (<job>/revert/crates/athena-core)
   Compiling athena-testkit v0.1.0 (<job>/revert/crates/athena-testkit)
   Compiling clap v4.6.7
   Compiling athena-cap-change v0.1.0 (<job>/revert/crates/athena-cap-change)
   Compiling athena-cap-study v0.1.0 (<job>/revert/crates/athena-cap-study)
   Compiling athena-cli v0.1.0 (<job>/revert/crates/athena-cli)
error[E0425]: cannot find function `deemed_impossible_jobs` in module `athena_core::scope_guard`
    --> crates/athena-cli/tests/drain.rs:5143:35
     |
5143 |         athena_core::scope_guard::deemed_impossible_jobs(&records),
     |                                   ^^^^^^^^^^^^^^^^^^^^^^ not found in `athena_core::scope_guard`

error[E0425]: cannot find function `deemed_impossible_jobs` in module `athena_core::scope_guard`
     --> crates/athena-cli/tests/drain.rs:12108:43
      |
12108 |         assert!(athena_core::scope_guard::deemed_impossible_jobs(&after).is_empty());
      |                                           ^^^^^^^^^^^^^^^^^^^^^^ not found in `athena_core::scope_guard`

error[E0425]: cannot find function `deemed_impossible_jobs` in module `athena_core::scope_guard`
     --> crates/athena-cli/tests/drain.rs:12159:40
      |
12159 |             !athena_core::scope_guard::deemed_impossible_jobs(&after).is_empty(),
      |                                        ^^^^^^^^^^^^^^^^^^^^^^ not found in `athena_core::scope_guard`

error[E0599]: no method named `settle` found for struct `athena_cli::drain::RealSteps<'a>` in the current scope
     --> crates/athena-cli/tests/drain.rs:11928:27
      |
11928 |         let notes = steps.settle(&[item.clone(), newest.clone()]);
      |                           ^^^^^^ method not found in `athena_cli::drain::RealSteps<'_>`

Some errors have detailed explanations: E0425, E0599.
For more information about an error, try `rustc --explain E0425`.
error: could not compile `athena-cli` (test "drain") due to 4 previous errors
warning: build failed, waiting for other jobs to finish...
```
- fails-without-5: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 5 (`cargo test -p athena-cli --test drain keep_at_it::no_stale_wording_and_every_stopped_request_shows_a_next_step && cargo test -p athena-core status`). Result: not run: not a plain cargo test command.
- fails-without-7: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 7 (`cargo test -p athena-core --test refusal_corpus && cargo test --locked && cargo clippy --all-targets --locked -- -D warnings && cargo fmt --all --check`). Result: not run: not a plain cargo test command.

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
