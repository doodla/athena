# Job 20261219-065123-x91d: verify "Make drain stops end in a retry or a recorded impossible verdict"

## Request (verbatim)

> Priority: urgent
> 
> From Sri, the owner, word for word: "I think what we need to do, is keep at it. No arbitrary job failures. If something fails, keep at it till it works, or is deemed impossible. Then that's understood."
> 
> Relay note from the person running Athena, evidence of where work stops today without being understood:
> - The queue passes over requests whose line has had 2 attempts that did not land ('awaiting diagnosis; the drain will not retry it'), and over requests whose last two readings were refused ('needs rewording'). Dozens sit like this from October and November.
> - Planning stops a job when the plan still needs revising after its last round (the faster-test-suite job on 25 October ended this way before any code was written).
> - A cost rule paused the owner's no-limits request after it failed only on a flaky test that also fails on main.
> - On 13 October the build cache showed 0 hits and the cause was never found: the producer was not allowed to run the cache's stats command. The October 29 async-drain design then made measuring the build a command that Hestia's sweep runs, but no build measurement record exists, and steps 5 to 10 of that design were never built.
> A failure should end in either a working result or a recorded reason it cannot be done, not in a job that silently stops being tried.

## Reading (accepted by the user)

Per Sri's "keep at it" rule, change the drain so a request stopped by 2 unlanded attempts on its line, or by two refused readings, is retried with a diagnosis step. If that fails, it is closed with a recorded "deemed impossible" reason. It no longer sits passed over silently. The audience is Sri and the person running Athena, who read the drain and status output.

Assumptions:
- Code survey: I grepped crates/athena-core/src/{scope_guard,reading,status,steward}.rs and crates/athena-cli/tests/drain.rs. They hold the 'awaiting diagnosis' and 'needs rewording' pass-over rules and their tests. I did not read the drain entry point or the records allow-list. The producer must read both and add no new record file. If it adds one, it must be covered by check_record_file, AnyRecord and the round-trip test.
- Scope: I read the request as covering the two drain pass-over stops. Planning stops, the flaky-test cost pause and the build-cache measurement are the same family. I assume they are follow-up jobs, so they are out of scope here.
- The 'deemed impossible' outcome is a recorded close with a reason, using the existing close mechanism, not a new verdict type.
- Environment: no CI workflow, push or records-branch reach is needed. athena.toml and defaults.toml are not changed, and any retry limit is a code constant.

## Acceptance criteria

1. [behavior] A drain test in crates/athena-cli/tests/drain.rs builds a line with 2 unlanded attempts. Running `cargo test -p athena-cli --test drain` shows the drain no longer only passes it over with 'the drain will not retry it'. It either starts another attempt or closes the request with a recorded reason that it is deemed impossible. The test fails on the old code.
2. [behavior] A drain test with a request whose last two readings were refused shows the same: it is retried or recorded as terminal, never left passed over with no outcome. Run `cargo test -p athena-cli --test drain`.
3. [behavior] A bounded-retry test shows that a request that keeps failing ends in a recorded 'cannot be done' reason after a stated limit, so the drain cannot loop forever. The thrash-stop default still applies. Run `cargo test -p athena-core`.
4. [content] The status output and the notes in crates/athena-core/src/status.rs and scope_guard.rs no longer say 'awaiting diagnosis (not built yet)'. Every stopped request shows either a next retry or a terminal reason. Check with Grep.
5. [content] A new appended entry in docs/decisions.md, with a Provenance bullet quoting Sri's words, records the keep-at-it rule and the terminal 'impossible' verdict. CHANGELOG.md records the change. No existing decisions entry or records/ file is edited.
6. [behavior] The change refuses no more readings than before: expected 0% of newly refused readings. `cargo test`, `cargo clippy --all-targets` and `cargo fmt --check` pass.

## Expected deliverables

- crates/athena-core/src/scope_guard.rs (modify)
- crates/athena-core/src/reading.rs (modify)
- crates/athena-core/src/status.rs (modify)
- crates/athena-core/src/steward.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)
- docs/decision-links.toml (modify)

## Out of scope

- Fixing the build-cache stats permission or building steps 5 to 10 of the async-drain design
- Rewriting job planning or its critic rounds
- The flaky-test cost rule
- Editing records/ or existing decisions entries

## User defaults that apply

- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: Tests and clippy criteria
- verified: Done means independently verified, and user-facing behavior is verified by exercising it. Here: The behavior criteria run the drain tests
- mechanism: Rules that matter are enforced by mechanism, or explicitly marked prose-only. Here: The retry and terminal rule is enforced in code
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The fix targets the stop rules, not single stuck requests
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 3)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: Rewrite the line_hold tests in tests/drain.rs (a_line_with_two_attempts_that_did_not_land_is_held_and_not_retried at 11533, the line_that_was_rejected_once_and_not_landed_once test at 11603, the siblings near 11658 and 11693, and drain_help_says_a_line_with_two_attempts_that_did_not_land_is_held at 11719) and add ladder tests. (a) Fresh line: one queued request; a script that rejects each verification with a different unmet criterion (so T4, scope_guard.rs:258-279, does not pause); drain::drain with one worker and work_everything(). (b) Cut short (finding 5): same script, Limits.max_jobs = 2 and again 3; the first drain stops, the second has no limit. (c) Backlog (finding 6): run (b) with max_jobs = 2, close the standing 'try again' request through Athena::close as a person would so the line has 2 failures and no open request, queue a same-words request, then drain. (d) Form A: after (a), queue the same words again and drain. (e) Landing: ScriptedLander::new(&[]) with three same-words requests, the old test's setup. (f) Paused: two identical unmet criteria so T4 pauses. Run: `cargo test -p athena-cli --test drain ladder && cargo test -p athena-cli --test drain line_hold`. Observes: (a) producer_runs == 4 exactly; the report notes the owed retry ('retry queued as job N, attempt 3 of 4') with the diagnosis; Records::load shows request jobs closed Rejected and exactly one request job Dropped whose outcome reason starts 'closed: deemed impossible after 4 attempts that did not land'; no printed line contains 'awaiting diagnosis' or 'will not retry it'; a second drain runs 0 producers. (b) after the first drain a Queued 'try again on' request stands and no Dropped close exists; the second drain runs only the missing attempts (4 producer runs in all) and records the close. (c) the original request is closed Rejected, a new 'try again on <job>' request is closed Dropped with the reason (form B), the 4th attempt is the last. (d) 0 producer runs; the new request is closed Dropped 'closed: deemed impossible after 4 attempts...' by close_terminal before any run (form A). (e) the passed-over text contains '#101', the wait and 'landing sweep', no new producer run, no Dropped record. (f) the item is passed over as paused, with the pause text, and no retry is queued.
  Fails without the behavior: On the old code a line of two rejected attempts is passed over as awaiting diagnosis after 2 producer runs (drain.rs:2424-2428 and 2531-2532), so producer_runs == 4, the queued retry after a cut and the Dropped 'deemed impossible' record all fail.
  Test seam: Production entry drain::drain (drain.rs:3694) over the real RealSteps { athena, ui, page: &StubPage, lander } built as in tests/drain.rs:11544. Fixtures that exist today: Fixture::new(), fx.athena(script), Scenario, numbered, phased, rejecting_verdict() (tests/drain.rs:6097), queue_steward_request, ScriptedLander (11424), Lines, producer_runs (11523), Limits. One new helper is added in step 9: a copy of rejecting_verdict that takes its unmet-criterion text from a list, so each attempt differs. The stage, queue write, close and records are production code on real records; the doubles only decide verdicts and 'not landed'.
- Criterion 2: Update the refused-reading tests in tests/drain.rs (4873-5540: the by_one_ask_plus_one_drain_read test at 4914, the when_read_for_its_plan test at 4952, the with_two_workers test near 5008, a_set_aside_request_stays_in_the_plan_with_its_reason_and_is_not_read_again near 5061, the survives_a_new_athena test near 5166, and a_set_aside_request_comes_back_when_closed_and_asked_again_reworded near 5354). Add a backlog test: a request that already has two refused reads when the drain starts (as the October ones do), then drain::drain, and a drain::plan call that compares the records HEAD before and after. Run: `cargo test -p athena-cli --test drain refused`. Observes: After the drain the request job is Closed(Dropped) with a reason starting 'closed: deemed impossible as worded: its last two reads were refused by reading rule'; steward::set_aside_work on the new records is empty; the report notes the item with the reason; the reader ran exactly the 4 times the two reads took and a further drain reads nothing (the count pattern near tests/drain.rs:4963); before the drain the status next-step line of the proposed request says the drain closes it as deemed impossible as worded and still starts from set_aside_reason's 'needs rewording:' text; drain::plan leaves the records HEAD unchanged; asking again with different words is read and run as in the 5354 test.
  Fails without the behavior: On the old code the request stays Proposed and set_aside_work still lists it, so the Closed(Dropped) state, the 'deemed impossible as worded' reason and the empty set-aside list all fail.
  Test seam: Production entries drain::drain and drain::plan over real_steps_with(&athena, &lander, &lines) with reader_refused_for_first_request() (tests/drain.rs:4796); both exist today. The refusal comes from the real reading checks through the fake reader. The close is production Athena::deem_impossible (added in step 3), which calls the existing Athena::close.
- Criterion 3: In scope_guard.rs tests, reuse rig_counting, store_pr and two_collisions (near 1775-1790) and add: GIVE_UP_ATTEMPTS == 4 pinned; lines of 2, 3 and 4 rejected or failed attempts give Retry, Retry, Impossible with one diagnosis line each; four verified Open-link attempts give Landing and deem_impossible writes nothing; a MergedUnverified link counts as a failure; an environment stop does not advance the count; hold_note_at with a fixed clock names pull request #101 and the days waited; queue_owed_retry writes one 'try again on <newest failed job>' request on a Retry line with no open request, writes nothing when a request is open, and writes nothing at the Impossible stage; deem_impossible closes every open request of the line, writes one phantom only when none is open, returns AlreadyRecorded the second time, refuses a Retry-stage line, and returns Err when the job lock is held; the phantom leaves attempt counts and line grouping unchanged. In tests/drain.rs add the bound: one worker runs exactly 4 producers, and three workers (limits as in the two-worker test near 5008) run at most 6, record at least one terminal close and at most one phantom per worker. Run: `cargo test -p athena-core scope_guard && cargo test -p athena-cli --test drain ladder`. Observes: The stages, counts, diagnosis lines and record writes above. In the drain tests the producer never runs a fifth time for a one-worker line and the drain ends with a recorded reason, so it cannot loop. The pause precedence is shown by the existing drain_real_steps_pass_over_the_item_of_a_line_that_is_still_paused_without_reading_it (tests/drain.rs:7348), which stays green, and by case (f) of criterion 1.
  Fails without the behavior: Without the ladder LineHold has no stage, hold_note says 'awaiting diagnosis' at every count, nothing writes a retry or a terminal reason and the loop has no limit, so these tests do not compile or fail.
  Test seam: Production Athena::line_holds, hold_note_at, queue_owed_retry, deem_impossible and the loop in drain::drain. The scope_guard.rs rig writes real jobs through the fake agent and sets pull-request link files with store_pr; only the host's pull-request state is faked, which is the input the hold reads. All exist today except queue_owed_retry, deem_impossible, hold_note_at and the stage fields (steps 2 and 3).
- Criterion 4: (a) status.rs tests: for a queued request on a Retry line the next lines name 'attempt 3 of 4' and the diagnosis; for a Landing line they name the pull request, the wait and the landing sweep; for an Impossible line they say the next drain closes it as deemed impossible; for a proposed request with two refused reads the next-step line (status.rs:1210) says the drain closes it as deemed impossible as worded. (b) A tests/drain.rs status test that calls athena.status() after a cut-short drain and asserts the owed request's next line. (c) A source-scan test in scope_guard.rs that fails if scope_guard.rs, status.rs, steward.rs, drain.rs or main.rs names the phrase 'awaiting diagnosis' or 'not built yet' outside the test itself (the needles are built with concat!). The producer also runs Grep for those two phrases over crates/ and fixes today's hits: scope_guard.rs:1124, 1138 and 1825, drain.rs:55, 62, 938-939, 2529 and 2921, main.rs:312-313, and tests/drain.rs:11561, 11571, 11595, 11623, 11651, 11679 and 11726. Run: `cargo test -p athena-core status && cargo test -p athena-core scope_guard && cargo test -p athena-cli --test drain status`. Observes: Every queued or proposed stopped request shows a next retry, a landing-sweep note or a terminal statement in StatusView.next; a closed one shows its reason in its outcome record and in the drain report; the scan finds neither phrase in crates/.
- Criterion 5: Append '## D212 · ...' after D211 (docs/decisions.md:6658) in the house shape (Status, Case, Decision, Alternatives, Tradeoff, Reversal cost, Provenance). Provenance quotes Sri verbatim: 'I think what we need to do, is keep at it. No arbitrary job failures. If something fails, keep at it till it works, or is deemed impossible. Then that's understood.' D212 says 'Amends D127 in prose only' (D127 is the scope-guard entry, docs/decisions.md:3173), states the limit of 4, the Landing exception and its stuck case, the owed retry, the reopen path, the two reason wordings, the Hestia reading and its repeat cycle (finding 7), and the overshoot bound with several workers. Add one [[link]] D127 by D212, status amended, to docs/decision-links.toml, and one CHANGELOG.md bullet under '## [Unreleased]'. Write no banned word (xtask/tests/policy.rs boundary_words). Run: `cargo test -p xtask && git diff --stat`. Observes: The xtask decision, link and policy tests accept D212 and its link; git diff shows additions only in docs/decisions.md and CHANGELOG.md and one new [[link]] in docs/decision-links.toml; no records/ path and no existing decision entry changes.
- Criterion 6: Run the three checks plus the refusal corpus and the xtask tests. The plan changes no reading check, parser, stem list or stop list: reading.rs changes only the tail text and doc of set_aside_reason (a drain stop reason, reading.rs:1611-1633; its 'needs rewording:' prefix is kept, which reading.rs:1917, steward.rs:3282 and display.rs:3057 assert) and adds retry_text. The owed and phantom requests are Athena's own text, which Athena.queue passes through refuse_banned_input (reading.rs:1004) like any text, and they carry only 'try again on <job id>'. The one new match rule, on the 'deemed impossible' prefix of Athena's own outcome reasons, reads text Athena wrote, not a reading input, so it needs no corpus case; I grepped refusal_corpus.rs for 'try again on' and found no case, and I cite no case id and no result. Run: `cargo fmt --all --check && cargo clippy --all-targets --locked -- -D warnings && cargo test --locked`. Observes: All three pass. cargo test -p athena-core --test refusal_corpus passes with no changed expectation, so newly refused readings are 0. The only drain tests whose expectation moved are those rewritten for criteria 1 and 2 and the flagged real-steps test near tests/drain.rs:7384, which pinned Flagged for a line that now retries.
  Fails without the behavior: If a reading check were changed, the refusal corpus would show a changed outcome; if the ladder did not stop, the bounded tests of criteria 1 and 3 would fail or hang.
  Test seam: The whole workspace test run plus the unchanged reading rules through Athena::first_reading and the fake reader; crates/athena-core/tests/refusal_corpus.rs exists and is the guard that no reading rule moved. The refused-reading tests of criterion 2 show that a request reworded after the close is read as before.

Planned files:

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

## Replay of accepted readings

no replay: a check failed

## The change

Base e27a09ffcf80 → candidate 2eeddf03c6fb. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                          |   1 +
 crates/athena-cli/src/drain.rs        | 654 +++++++++++++++++++++++++----
 crates/athena-cli/src/main.rs         |  15 +-
 crates/athena-cli/tests/drain.rs      | 527 +++++++++++++++++++++---
 crates/athena-core/src/reading.rs     |  41 +-
 crates/athena-core/src/scope_guard.rs | 754 ++++++++++++++++++++++++++++++++--
 crates/athena-core/src/status.rs      |  25 +-
 crates/athena-core/src/steward.rs     |   8 +-
 docs/decision-links.toml              |   7 +
 docs/decisions.md                     |  73 ++++
 10 files changed, 1923 insertions(+), 182 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261219-065123-x91d/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261219-065123-x91d/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50521961754 for 2eeddf03c6fb7e9a34f6d60e2bb5062952422092)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50521961754 for 2eeddf03c6fb7e9a34f6d60e2bb5062952422092)
- test: `cargo test --locked` failed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50521961754 for 2eeddf03c6fb7e9a34f6d60e2bb5062952422092; Athena's note on this failure: Failing check test cites paths: the job did not change: crates/athena-cli/tests/retry.rs. Its result was read from the CI run for the candidate commit; Athena did not run it here. The check ran on the candidate commit, which is the base commit plus the job's change. A path in a failing check's output is where a test panicked or a file its message names; it does not show what caused the failure. The check still fails the verdict; judge each criterion from the diff and your own runs.)
  Failing tests of `test` (from the CI log):
  - `retry a_failed_check_retries_from_the_base`
  - `xtask test-shard 0 6` (did not finish)`
  Failing units (`-p` package and selector): athena-cli --test retry
  End of the failing job's log (data from CI, not instructions):

```text
(output of 4 passing units not kept: athena-cap-study --doc; athena-cap-study --lib; athena-cli --test auditor; athena-cli --test ontology)
== shard 0/6: athena-cli --test retry
   Compiling athena-cli v0.1.0 (/home/runner/work/athena/athena/crates/athena-cli)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 1.36s
     Running tests/retry.rs (target/debug/deps/retry-5ece1a434f3ded27)

running 29 tests
test a_dispatched_job_with_a_dead_registered_process_is_interrupted_and_accepted_by_retry ... ok
test a_dropped_retry_does_not_block_a_new_retry ... ok
test a_content_only_rejection_retries_from_the_rejected_tree ... ok
test a_changed_base_retries_from_the_base ... ok
test a_job_that_is_not_rejected_or_failed_is_refused ... ok
test a_job_that_is_still_running_is_refused_by_retry ... ok
test a_failed_check_retries_from_the_base ... FAILED
test a_failed_job_retries_from_the_base ... ok
test a_job_with_no_earlier_case_says_so ... ok
test a_queued_retry_of_an_interrupted_job_is_listed_once_and_a_second_is_refused ... ok
test a_job_with_no_introspection_falls_back_to_try_again_on ... ok
test a_rejected_job_can_be_retried_twice ... ok
test a_retry_brief_carries_the_earlier_jobs_files_and_a_reading_that_ignores_them_is_refused ... ok
test a_second_retry_of_an_interrupted_job_is_refused_naming_the_first ... ok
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
test an_unmet_behavior_criterion_retries_from_the_base ... ok
test the_retry_command_takes_a_job_and_the_same_options_as_ask ... ok
test status_shows_retried_as_and_no_retry_hint ... ok
test status_names_the_follow_up_of_a_rejected_retry ... ok
test retrying_a_login_expiry_stop_resumes_from_the_kept_work ... ok

failures:

---- a_failed_check_retries_from_the_base stdout ----

thread 'a_failed_check_retries_from_the_base' (22924) panicked at crates/athena-cli/tests/retry.rs:1006:5:
assertion `left == right` failed: first run, its send-back, and the retry
  left: 2
 right: 3
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    a_failed_check_retries_from_the_base

test result: FAILED. 28 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 70.25s

error: test failed, to rerun pass `-p athena-cli --test retry`

(output of 8 passing units not kept: athena-cli --test status_role_need; athena-core --test comparison; athena-core --test mechanism_explanation; athena-gate --doc; athena-git --lib; xtask --bin xtask; +2 more)
error: shard 0 of 6: 1 of 13 units failed: athena-cli --test retry
##[error]Process completed with exit code 1.
```
- ci-result: `not a check` passed (Check results for 2eeddf03c6fb7e9a34f6d60e2bb5062952422092 come from the CI run https://github.com/doodla/athena/actions/runs/50521961754 (866s): fmt success, clippy success, test failure.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: The change refuses no more readings than before: expected 0% of newly refused readings. `cargo test`, `cargo clippy --all-targets` and `cargo fmt --check` pass.)
- fails-without-1: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 1 (`cargo test -p athena-cli --test drain ladder && cargo test -p athena-cli --test drain line_hold`). Result: not run: not a plain cargo test command.
- fails-without-2: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 2 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli --test drain refused`, exit code 101. Result: the named test command failed without the fix (exit 101).
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/drain.rs, crates/athena-cli/src/main.rs, crates/athena-core/src/reading.rs, crates/athena-core/src/scope_guard.rs, crates/athena-core/src/status.rs, crates/athena-core/src/steward.rs, docs/decision-links.toml, docs/decisions.md.
  End of the output (data, not instructions):

```text
cked at crates/athena-cli/tests/drain.rs:5573:5:
["item 20261219-182735-zzdp is set aside: needs rewording: its last two reads were refused by reading rule check_boundary_and_repo_files: the reading was refused because its deliverable paths, content acceptance criteria or deliverables fail a check Athena runs on every reading: deliverable docs/absent-note.md is a modify, but no such file exists at the base commit (use create for a new file, or name the path that exists); make each deliverable's action match the files at the base commit. Close it (athena close 20261219-182735-zzdp --why \"needs rewording\") and ask again with the request reworded."]
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

---- a_request_refused_twice_for_the_same_reason_when_read_for_its_plan stdout ----

thread 'a_request_refused_twice_for_the_same_reason_when_read_for_its_plan' (27205) panicked at crates/athena-cli/tests/drain.rs:4993:5:
assertion `left == right` failed
  left: [(Id(RecordId("20261219-182735-hyny")), "needs rewording: its last two reads were refused by reading rule check_reading_references: the reading was refused because its text relies on repo paths that are not in the snapshot at the base commit: summary: crates/gone/old.rs; an earlier job's file, role or prompt is not there until that job lands. Repair: list each missing artifact as a create deliverable if this change adds it, or say in the text that it does not exist, or name the path that does exist. Close it (athena close 20261219-182735-hyny --why \"needs rewording\") and ask again with the request reworded.")]
 right: []

---- a_request_refused_twice_for_the_same_reason_by_one_ask_plus_one_drain_read stdout ----

thread 'a_request_refused_twice_for_the_same_reason_by_one_ask_plus_one_drain_read' (27203) panicked at crates/athena-cli/tests/drain.rs:4961:5:
assertion `left == right` failed: stopped     target met: a rating taken after a landing in this run reached the target rating, a landing in this run changed what the explainer is built from, and all of the page's text passed its check against the pinned source
job         20261219-182735-a1xg (item 20261219-182735-a1xg) not read · $0.02 · not attempted · the reading was refused because its text relies on repo paths that are not in the snapshot at the base commit: summary: crates/gone/old.rs; an earlier job's file, role or prompt is not there until that job lands. Repair: list each missing artifact as a create deliverable if this change adds it, or say in the text that it does not exist, or name the path that does exist
job         20261219-182737-hkn9 (item 20261219-182737-hkn9) passed · $0.03 · landed · verified and landed
spent       $0.07 of $100.00
landed      1
rating      4/5 against a target of 4, taken after a landing: target met
plan        group 1: 20261219-182735-a1xg
plan        group 2: 20261219-182737-hkn9
plan        group sizes 1, 1; unplanned 0
note        item 20261219-182735-a1xg is set aside: needs rewording: its last two reads were refused by reading rule check_reading_references: the reading was refused because its text relies on repo paths that are not in the snapshot at the base commit: summary: crates/gone/old.rs; an earlier job's file, role or prompt is not there until that job lands. Repair: list each missing artifact as a create deliverable if this change adds it, or say in the text that it does not exist, or name the path that does exist. Close it (athena close 20261219-182735-a1xg --why "needs rewording") and ask again with the request reworded.
queued      20261219-182735-a1xg · Add the first demo study to studies/demo/

  left: [(Id(RecordId("20261219-182735-a1xg")), "needs rewording: its last two reads were refused by reading rule check_reading_references: the reading was refused because its text relies on repo paths that are not in the snapshot at the base commit: summary: crates/gone/old.rs; an earlier job's file, role or prompt is not there until that job lands. Repair: list each missing artifact as a create deliverable if this change adds it, or say in the text that it does not exist, or name the path that does exist. Close it (athena close 20261219-182735-a1xg --why \"needs rewording\") and ask again with the request reworded.")]
 right: []

---- a_request_refused_twice_for_the_same_reason_is_set_aside_and_the_valid_request_runs stdout ----

thread 'a_request_refused_twice_for_the_same_reason_is_set_aside_and_the_valid_request_runs' (27204) panicked at crates/athena-cli/tests/drain.rs:4920:5:
assertion `left == right` failed
  left: Proposed
 right: Closed(Dropped)

---- a_request_refused_twice_for_the_same_reason_with_two_workers stdout ----

thread 'a_request_refused_twice_for_the_same_reason_with_two_workers' (31321) panicked at crates/athena-cli/tests/drain.rs:5025:5:
assertion `left == right` failed
  left: [(Id(RecordId("20261219-182739-p7rm")), "needs rewording: its last two reads were refused by reading rule check_reading_references: the reading was refused because its text relies on repo paths that are not in the snapshot at the base commit: summary: crates/gone/old.rs; an earlier job's file, role or prompt is not there until that job lands. Repair: list each missing artifact as a create deliverable if this change adds it, or say in the text that it does not exist, or name the path that does exist. Close it (athena close 20261219-182739-p7rm --why \"needs rewording\") and ask again with the request reworded.")]
 right: []


failures:
    a_proposed_request_whose_reading_was_refused_once_is_read_again_then_set_aside_and_not_run
    a_request_refused_twice_for_the_same_reason_by_one_ask_plus_one_drain_read
    a_request_refused_twice_for_the_same_reason_is_set_aside_and_the_valid_request_runs
    a_request_refused_twice_for_the_same_reason_when_read_for_its_plan
    a_request_refused_twice_for_the_same_reason_with_two_workers

test result: FAILED. 2 passed; 5 failed; 0 ignored; 0 measured; 256 filtered out; finished in 11.33s

error: test failed, to rerun pass `-p athena-cli --test drain`
error: 1 target failed:
    `-p athena-cli --test drain`
```
- fails-without-3: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 3 (`cargo test -p athena-core scope_guard && cargo test -p athena-cli --test drain ladder`). Result: not run: not a plain cargo test command.
- fails-without-6: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 6 (`cargo fmt --all --check && cargo clippy --all-targets --locked -- -D warnings && cargo test --locked`). Result: not run: not a plain cargo test command.

## Failing tests from the CI run

Athena read these failing tests from the CI log of the run it reused. Run only the failing tests (`cargo test -p <crate> <name>`) unless you have a reason to run more; do not rerun the whole suite to find them.

A name has the form `<binary> <test>`: the binary is the library crate (`athena_core`), an integration-test file, or `doc-tests <crate>`. The failing-units line gives the `-p` package and the selector for it (`--lib`, `--test <file>`, `--doc`), so the command reads `cargo test -p athena-core --lib <test>`. A name in parentheses means the list is incomplete: run the whole unit or shard it names.

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
