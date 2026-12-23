# Job 20261223-074351-4dzw: verify "Let athena priority change any open, non-running request"

## Request (verbatim)

> try again on 20261222-194513-16t4

## Reading (accepted by the user)

Retry of job 20261222-194513-16t4: `athena priority <job> <level>` accepts any open request that is not running (queued, read/proposed, interrupted), so an urgent read request runs ahead of older high ones in plan and drain. Fixes the earlier findings: a new appended decision amending D122, a plan test with older high-priority items, and the stale 'queued request' wording in records.rs and hestia.rs.

Assumptions:
- Goal and audience: the person running Athena (Sri) needs to move five already-read high-priority design requests ahead of 72 older high ones; plan and drain order by the latest priority record, then age.
- Previous result, job 20261222-194513-16t4 (rejected, verdict fail): its candidate changed CHANGELOG.md, crates/athena-cli/src/main.rs, crates/athena-cli/tests/drain.rs, crates/athena-core/src/reading.rs and docs/records.md. All five are kept as deliverables and built on. Each finding is addressed: (1) major, no decision appended: append a new decision amending D122 with a Provenance bullet; (2) major, plan test lacked older high items: the test is rewritten; (3) minor, stale doc comment at crates/athena-data/src/records.rs:520: fixed; (4) nit, hestia.rs:2985 message: reworded. crates/athena-cli/src/drain.rs and docs/decisions.md were listed but not changed by the candidate; drain.rs stays a low-probability deliverable, decisions.md is now needed.
- Code survey: read crates/athena-core/src/reading.rs (set_priority, set_hold), crates/athena-core/src/store.rs (priority records, latest by n wins), crates/athena-core/src/hestia.rs:2985 (reprioritise message), crates/athena-data/src/records.rs (priority record doc at line 520). The entry point is `athena priority` in crates/athena-cli/src/main.rs, which calls set_priority. Plan and drain rank through drain::plan in crates/athena-cli/src/drain.rs by the latest priority record, then age. The records validation accepts `athena.priority/1` through `AnyRecord::Priority` and `check_record_file` in crates/athena-data/src/records.rs:1455. The change edits only a doc comment there, adds no record type or file, and the existing round-trip tests cover it. Priority is measured directly through the order drain::plan returns, not through a stand-in.
- Existing change: the guard in set_priority should mirror set_hold: accept Queued, Proposed and Dispatched/interrupted, refuse a running job (self.running) and closed or landed jobs.
- D122 in docs/decisions.md (about lines 3020-3041) says priority is accepted only for a queued request and rejects alternative (f). The new decision amends it; docs/decision-links.toml gets a link only if the amend rule requires it.
- The change refuses fewer readings, not more, so no refusal-rate criterion applies.

## Acceptance criteria

1. [behavior] A test in crates/athena-cli/tests/drain.rs creates at least two older high-priority queued items and one read (proposed) request, sets the read request to urgent, and asserts drain::plan orders it ahead of every older high item. Run `cargo test -p athena-cli --test drain`; it passes.
2. [behavior] A test asserts set_priority on a running job is refused with a message saying it is running, and on a landed or closed job is still refused, with HEAD unchanged. Run `cargo test -p athena-cli --test drain`.
3. [behavior] A test shows a priority record on a read job appears in status().open priority and in plan order, with the request record unchanged. Run `cargo test -p athena-core`.
4. [content] grep finds no 'only a queued request can be given a priority' in crates/ or docs/. set_priority in crates/athena-core/src/reading.rs accepts Queued, Proposed and Dispatched, checks self.running, and its doc comment says so.
5. [content] docs/decisions.md has a new appended decision that amends D122 and names D122 in a Provenance bullet. No existing entry is edited. The diff of docs/decisions.md contains only added lines.
6. [content] docs/records.md priority rows, the `priority` help text in crates/athena-cli/src/main.rs, the doc comment at crates/athena-data/src/records.rs:520 and the message at crates/athena-core/src/hestia.rs:2985 no longer say priority applies only to a queued request.
7. [content] CHANGELOG.md has a new entry under Unreleased/Changed for the change.
8. [behavior] `cargo fmt --check`, `cargo clippy` and `cargo test` pass on the final tree, as recorded by Athena's checks.

## Expected deliverables

- crates/athena-core/src/reading.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- crates/athena-cli/src/main.rs (modify)
- docs/records.md (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)
- crates/athena-data/src/records.rs (modify)
- crates/athena-core/src/hestia.rs (modify)
- crates/athena-cli/src/drain.rs (modify)

## Out of scope

- Changing how equal priorities are ordered (age) or the urgent/high tier caps.
- Changing hold or release behavior.
- Reordering Sri's five requests themselves; that is an operator action after the change lands.
- Editing records/ or existing docs/decisions.md entries.

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criteria check an urgent read request ordering ahead of older high items in drain::plan, not the existence of code.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: fmt, clippy and test criteria on the final tree.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The guard, help text, docs, the hestia message and the D122 decision are all updated, not only one instance.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 2)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: New test `a_priority_record_on_a_read_request_puts_it_ahead_of_older_high_ones` in crates/athena-cli/tests/drain.rs, beside the test at 9013. Steps: `Fixture::new()`, `fx.athena(deterministic())`. Queue three older requests with `athena.queue("Tidy the notes in docs.\nPriority: high")` and two same-shaped variants. Then `athena.ask("Tidy the newest notes in docs.\nPriority: high", &Quiet)`. Assert the read job is Proposed and the other three are Queued. Take `drain::plan(&real_steps(&athena, &lander), 10.0, &Quiet)`. Assert every `report.entries` rung is equal, `plan.order.len() == 4` and `plan.order.last()` is the read job. Load the read job's request record. Call `athena.set_priority(read, "urgent")`. Plan again. Assert `order[0]` is the read job and `order[1..]` is the three older ids in their old order; the request record is equal to the one before; `priorities.len() == 1`; `request_jobs().len() == 4`; `athena.status().unwrap().open` shows Urgent for the read job and High for the others. The first block of `a_priority_record_overrides_the_priority_in_the_request_text` is edited the same way. The brief's command runs the whole file; to run the new test alone use `cargo test -p athena-cli --test drain a_priority_record`. Run: `cargo test -p athena-cli --test drain`. Observes: The whole drain test file passes. Order before: [older1, older2, older3, read]. After the record: [read, older1, older2, older3]. The request record is unchanged and the records hold exactly one priority record.
  Fails without the behavior: With the old `state() != Queued` guard, `set_priority` on the read job returns an error and the test's `unwrap` panics. If `person_set` or `JobRecords::priority()` ignored the record, the read job would stay last and the final order assert would fail.
  Test seam: Production entry points: `Athena::set_priority` (reading.rs:1096) and `drain::plan` (drain.rs:4326) over `RealSteps` (`real_steps`). Fixture: `Fixture`, `RecordingLander`, `Quiet` and `deterministic()` (`athena_agent::fake::deterministic_turn`, tests/drain.rs:9009), injected through `fx.athena(script)`. Guards and preconditions: a valid level; the job is Queued, Proposed or Dispatched and not running (a fresh fixture has no registry entries). The seam exists today (tests/drain.rs:9013-9075 and 9094-9103 use the same pieces); no plan step adds a helper.
- Criterion 2: (a) Rewrite `setting_a_priority_rejects_an_unknown_level_an_unknown_job_and_a_job_that_is_not_queued` (drain.rs:9077-9111) as `..._and_a_closed_job`: keep the unknown-level and unknown-job asserts, each with HEAD unchanged; replace the proposed-job refusal with `athena.close(job, "no longer wanted", &Quiet)`; then `set_priority` fails with a message containing 'only an open request' and HEAD is unchanged. Run the same through the binary, `athena_cli_run(&fx, &["priority", job, "urgent"])` (precedent: the hold test at 9473-9481): not ok, text on stderr, HEAD unchanged. (b) In `mod resume_order`, new test `a_priority_is_set_on_an_interrupted_job_and_refused_while_a_process_works_on_it` over `merge_sweep_retry_cut_by_a_restart()`: `set_priority(&cut.interrupted, "urgent")` succeeds (state still Dispatched, one priority record, and `steps.plan_entry(&cut.interrupted)` says Urgent); `set_priority(&cut.retried, "high")` fails (a failed, closed job), HEAD unchanged. Then register `exited_pid()` for the interrupted job as at drain.rs:7013-7019, assert `cut.athena.running(..)`, assert `set_priority(.., "low")` succeeds and `running` is now false. Then spawn `sleep 60` in its own process group, register it as at drain.rs:12392-12411, assert `set_priority(.., "high")` fails with a message containing 'running now' and `cut.fx.head()` is unchanged; kill and wait for the child, then `registry().reap()`. (c) New test `a_priority_is_refused_for_a_rejected_and_for_a_landed_job` in `mod resume_order`: over `later_similar_task_retry_cut_by_a_restart()` the job `cut.retried` is Rejected, so `set_priority` fails naming 'rejected' with HEAD unchanged; with `Fixture::new()` and `Scenario::default().script()`, `ask` and `go` a job to `OutcomeState::Landed` (first assert, as lifecycle.rs:352-369), then `set_priority` fails naming 'landed' with HEAD unchanged. Run the whole file: `cargo test -p athena-cli --test drain`; or `cargo test -p athena-cli --test drain priority` for these tests. Run: `cargo test -p athena-cli --test drain`. Observes: A running job is refused with 'running now'; closed, failed, rejected and landed jobs are refused naming their state; HEAD is unchanged after each refusal; an interrupted job takes the record both with no registry entry and with a dead one.
  Fails without the behavior: Without the `running` check the registered job takes a record and the `unwrap_err` panics. Without the reap the dead-entry case is refused and its `unwrap` panics. If the state guard stayed Queued-only, the interrupted job would be refused. If the Closed arm were dropped, the closed, failed, rejected and landed asserts fail on `unwrap_err`.
  Test seam: Production entry points: `Athena::set_priority` and the `athena priority` binary (`CARGO_BIN_EXE_athena` via `athena_cli_run`, drain.rs:9397). Fixtures: `Fixture`, `athena.close`, the `Cut` fixtures (drain.rs:12104-12192, real interrupted, failed and rejected jobs), `exited_pid` (drain.rs:6994) and `athena.state.registry().register` with a live `sleep` child (the pattern of drain.rs:12392-12411). No double stands in for the guard; the fake agent only answers reader and producer turns. Each fixture has its own state directory, so a registry entry cannot leak into another test. All of these exist today; the plan adds tests only.
- Criterion 3: New tests in the tests module of crates/athena-core/src/reading.rs (the filter `a_priority` also matches the existing `a_priority_line_in_the_request_sets_the_plan_priority`; `cargo test -p athena-core` runs them all). (a) `a_priority_record_on_a_read_job_shows_in_status_and_plan_order`: `crate::code_health::tests::set_up()` (code_health.rs:1324) gives an `Athena` over a scratch git repo with the shipped athena.toml. Queue two jobs with `athena.queue`; texts end in a bullet `- it is done` and carry `Priority: high`. Make the second job read: load `Records`, then `athena.commit_records(&[NewFile::record(&AnyRecord::Reading(Box::new(final_reading(job))))], &message(..))` (final_reading, reading.rs:2937). Keep a copy of its request record. Build both entries with `plan_entry(job, Some(Ladder::Implementation), &lookup)` as at reading.rs:3430-3441: before the record `Plan::build(&entries).order` is [older, read]. Call `set_priority(read, "urgent")`. Assert `athena.status().unwrap().open` lists the read job (state 'proposed') with `Priority::Urgent` and the other with `Priority::High`; rebuild the entries from the reloaded records: `Plan::build` order is [read, older]. Assert the request record is equal before and after and `priorities.len() == 1`. (b) `a_priority_is_refused_for_a_declined_job_and_for_a_job_a_process_works_on`: a queued job given a declined reading (`capability = None`, criteria and deliverables cleared, as at reading.rs:3509-3515) is refused naming 'declined'. A dispatched job from `crate::status::records_worktree_tests::job_record` and `commit_in_tree` (status.rs:2168, 2218) takes a record with no registry entry; with a dead entry (a spawned `true` in its own group, waited, then registered) it takes a record and `running` is false afterwards; with a live `sleep 60` entry (a local guard that kills and waits on drop, as `Reaper` in scope_guard.rs:3574-3582) it is refused with 'running now'. HEAD is unchanged for each refusal. Run: `cargo test -p athena-core --lib a_priority`. Observes: Both tests pass: the read job's status priority is urgent, it leads the plan, its request record is unchanged, and the declined and running refusals leave HEAD as it was.
  Fails without the behavior: With the old guard the first `set_priority` call on the read job returns an error and test (a) fails at once; test (b) fails on the dispatched job's first call.
  Test seam: Production entry points: `Athena::set_priority`, `Athena::status` (status.rs:1273; `scan_jobs` lists proposed jobs as open, status.rs:1222-1227) and `reading::plan_entry` with `Plan::build`. Fixtures: `set_up()` (exists, pub(crate)), `final_reading` (exists, reading.rs:2937), `records_worktree_tests::job_record` and `commit_in_tree` (exist, pub(crate)), `athena.state.registry()`. The reading goes in through `commit_records`, the production method; run/tests.rs:3453-3490 commits Request, Reading and Job records with no invocation the same way. No double holds logic under test; the plan adds no seam.
- Criterion 4: Run the grep; it must print nothing (exit 1). Then read `set_priority` in crates/athena-core/src/reading.rs: `matches!(job.state(), JobState::Queued | JobState::Proposed | JobState::Dispatched)`, the call to `registry().reap()` and `self.running(` after it, and the doc comment, which names queued, read and interrupted requests, the reap and the refusals. `grep -n "self.running" crates/athena-core/src/reading.rs` lists `set_hold` and `set_priority`. Run: `grep -rn "only a queued request can be given a priority" crates docs`. Observes: No output from the grep. The doc comment above `set_priority` says it accepts queued, read and interrupted requests and refuses a running, declined, blocked or closed one.
  Fails without the behavior: Before the change the grep prints reading.rs:1109.
- Criterion 5: Run the diff numstat and read the deleted column; it must be 0. Then `grep -n "^## D221" docs/decisions.md` (D221 follows D220) and `grep -n "Amends D122" docs/decisions.md` (one hit); read the Provenance bullet, which names D122. Run each as its own command: `cargo test -p athena-cli --lib the_decision_log_is_well_formed_and_only_appended_to`, `cargo test -p athena-cli --test backtest the_real_log_has_no_condition_a_finding_against_the_confirmed_list` and `cargo test -p athena-data decision_links`. Run: `git diff --numstat -- docs/decisions.md`. Observes: `<added> 0 docs/decisions.md`: only added lines. The three tests pass, so the new phrase pairs with exactly one link and the log is still well formed.
  Fails without the behavior: An edit to an existing entry shows a non-zero deleted column and fails the pinned-prefix hash; a phrase without its link fails the backtest test; a missing Provenance bullet fails the log test.
- Criterion 6: Run the grep and read each hit. docs/records.md lines 34 and 92 now say a priority is for an open request that is not running (queued, read or interrupted). The `priority` help text at main.rs:212-217 and its argument doc say the same. The records.rs:520 doc comment and the hestia.rs:2985 message no longer say queued. The hits that stay are not about priority applying only to a queued request: records.md:16 (the state definition), main.rs:46 and 64 (`ask --later`, `retry --yes`), main.rs:1129 (a function doc), hestia.rs:1571 (the Queued-only backfill path, still true), tests in hestia.rs, and records.rs:560 (the hold record's own comment, out of scope). Also run `grep -n "The queued jobs whose priority" crates/athena-cli/src/drain.rs`, which prints nothing. Then `cargo test -p athena-core --lib hestia`, which passes because the message keeps 'already covers the cause'. Run: `grep -n "queued request" docs/records.md crates/athena-cli/src/main.rs crates/athena-data/src/records.rs crates/athena-core/src/hestia.rs`. Observes: No remaining hit states that priority applies only to a queued request, and the hestia tests pass.
  Fails without the behavior: Before the change the hits include records.md:34 and 92, main.rs:212 and 215, records.rs:520 and hestia.rs:2985.
- Criterion 7: Read the first bullet under `## [Unreleased]` / `### Changed` (CHANGELOG.md:8-12; the newest bullet sits first). It must name job 20261223-074351-4dzw (a retry of 20261222-194513-16t4), the root cause (the Queued-only guard and the statements that repeated it, with D122 alternative (f)'s reason), the fix at `set_priority` including the reap, decision D221, the tests by name, the limits, and the sentence 'adds no refusal; it refuses fewer requests than before' with no percentage. It must not use the person's name or the banned words (xtask/tests/policy.rs boundary scan). Run: `grep -n "20261223-074351-4dzw" CHANGELOG.md`. Observes: Exactly one hit, a line between `### Changed` and `### Added`.
  Fails without the behavior: Without the bullet the grep prints nothing.
- Criterion 8: After `cargo fmt --all` in step 7, run the three checks Athena runs, each as its own whole command on the final tree: `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked`. No dependency changes, so `--locked` holds. Run: `cargo test --locked`. Observes: All three exit 0. Among the tests that run: the new and rewritten drain tests, the new core tests, hestia's backfill tests, `the_real_log_has_no_condition_a_finding_against_the_confirmed_list`, the decision-log test, the refusal corpus and the boundary-word scan in xtask.
  Fails without the behavior: A formatting drift, a clippy warning (for example an unused import in the new tests), a test still asserting 'only a queued request', a D221 phrase with no link (backtest.rs:131-141), an edited old log entry (decisions.rs pin), a boundary word in the new prose (xtask/tests/policy.rs), or a hestia message without 'already covers the cause' (the count of 7 at hestia.rs:5775) makes one of the three checks fail.
  Test seam: Production entry points: the three cargo commands that are Athena's own fmt, clippy and test checks, run over the whole workspace at the repository root. No fake or fixture is added; the doubles inside the tests (`FakeAgentDriver::deterministic()`, `Fixture`, `RecordingLander`) are existing ones and are not changed. The seam exists today.

Planned files:

- crates/athena-core/src/reading.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- crates/athena-cli/src/main.rs (modify)
- docs/records.md (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)
- docs/decision-links.toml (modify)
- crates/athena-data/src/records.rs (modify)
- crates/athena-core/src/hestia.rs (modify)
- crates/athena-cli/src/drain.rs (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base 65902de6cae7 → candidate 1a419b951ca4. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                      |   5 +
 crates/athena-cli/src/drain.rs    |   2 +-
 crates/athena-cli/src/main.rs     |   7 +-
 crates/athena-cli/tests/drain.rs  | 209 ++++++++++++++++++++++++++++++++++++--
 crates/athena-core/src/hestia.rs  |   5 +-
 crates/athena-core/src/reading.rs | 181 +++++++++++++++++++++++++++++++--
 crates/athena-data/src/records.rs |   3 +-
 docs/decision-links.toml          |   7 ++
 docs/decisions.md                 |  48 +++++++++
 docs/records.md                   |   4 +-
 10 files changed, 449 insertions(+), 22 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261223-074351-4dzw/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261223-074351-4dzw/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51349151190 for 1a419b951ca49c1a4d506f7321be6ba4b8704f22)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51349151190 for 1a419b951ca49c1a4d506f7321be6ba4b8704f22)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51349151190 for 1a419b951ca49c1a4d506f7321be6ba4b8704f22)
- ci-result: `not a check` passed (Check results for 1a419b951ca49c1a4d506f7321be6ba4b8704f22 come from the CI run https://github.com/doodla/athena/actions/runs/51349151190 (1346s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: `cargo fmt --check`, `cargo clippy` and `cargo test` pass on the final tree, as recorded by Athena's checks.)
- fails-without-1: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 1, 2 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli --test drain`, exit code 101. Result: the named test command failed without the fix (exit 101).
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/drain.rs, crates/athena-cli/src/main.rs, crates/athena-core/src/hestia.rs, crates/athena-core/src/reading.rs, crates/athena-data/src/records.rs, docs/decision-links.toml, docs/decisions.md, docs/records.md.
  End of the output (data, not instructions):

```text
test the_real_steps_hold_a_job_on_low_disk_without_a_failure_and_a_later_drain_runs_the_same_job ... ok
test unmerged::a_concurrent_drain_sweeps_at_both_ends ... ok
test unmerged::a_job_not_landed_in_this_run_is_not_swept_again_at_its_end ... ok
test unmerged::a_job_a_landed_pull_request_carries_is_not_swept_again ... ok
test unmerged::a_held_line_gets_one_landing_and_a_note_for_each_other_job ... ok
test unmerged::a_held_line_whose_retry_ended_waiting_is_landed_by_the_next_drain ... ok
test unmerged::a_line_taken_by_a_later_landing_is_not_listed_in_the_next_drain ... ok
test unmerged::a_pending_pull_request_gets_one_look_between_jobs_and_is_not_a_failure ... ok
test unmerged::a_pull_request_that_turns_green_while_a_job_runs_is_merged_before_the_next_job ... ok
test unreadable_at_reports_what_the_running_schema_rejects ... ok
test what_the_source_check_costs_is_added_to_the_spend_even_when_it_fails ... ok
test with_no_improvement_request_queued_the_order_and_the_report_are_unchanged ... ok
test unmerged::a_verified_job_with_an_unmerged_pull_request_is_listed_and_landed_before_queued_work ... ok
test unmerged::a_job_the_host_took_a_closed_job_a_merged_unverified_one_and_a_queued_request_are_not_swept ... ok
test unmerged::a_waiting_job_is_not_failed_and_is_listed_again_and_a_landed_one_is_merged_once ... ok

failures:

---- a_priority_record_overrides_the_priority_in_the_request_text stdout ----

thread 'a_priority_record_overrides_the_priority_in_the_request_text' (12849) panicked at crates/athena-cli/tests/drain.rs:9030:50:
called `Result::unwrap()` on an `Err` value: job 20261223-141805-x44g is proposed; only a queued request can be given a priority
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

---- a_priority_record_on_a_read_request_puts_it_ahead_of_older_high_ones stdout ----

thread 'a_priority_record_on_a_read_request_puts_it_ahead_of_older_high_ones' (11042) panicked at crates/athena-cli/tests/drain.rs:9179:42:
called `Result::unwrap()` on an `Err` value: job 20261223-141806-pstt is proposed; only a queued request can be given a priority

---- resume_order::a_priority_is_set_on_an_interrupted_job_and_refused_while_a_process_works_on_it stdout ----

thread 'resume_order::a_priority_is_set_on_an_interrupted_job_and_refused_while_a_process_works_on_it' (3036) panicked at crates/athena-cli/tests/drain.rs:12529:9:
job 20261223-142103-cmka is failed; only a queued request can be given a priority

---- setting_a_priority_rejects_an_unknown_level_an_unknown_job_and_a_closed_job stdout ----

thread 'setting_a_priority_rejects_an_unknown_level_an_unknown_job_and_a_closed_job' (10481) panicked at crates/athena-cli/tests/drain.rs:9113:40:
called `Result::unwrap()` on an `Err` value: job 20261223-142111-6sqx is proposed; only a queued request can be given a priority

---- resume_order::a_priority_is_refused_for_a_rejected_and_for_a_landed_job stdout ----

thread 'resume_order::a_priority_is_refused_for_a_rejected_and_for_a_landed_job' (2292) panicked at crates/athena-cli/tests/drain.rs:12159:17:
the process died

thread 'resume_order::a_priority_is_refused_for_a_rejected_and_for_a_landed_job' (2292) panicked at crates/athena-cli/tests/drain.rs:12591:9:
job 20261223-142105-21c7 is rejected; only a queued request can be given a priority


failures:
    a_priority_record_on_a_read_request_puts_it_ahead_of_older_high_ones
    a_priority_record_overrides_the_priority_in_the_request_text
    resume_order::a_priority_is_refused_for_a_rejected_and_for_a_landed_job
    resume_order::a_priority_is_set_on_an_interrupted_job_and_refused_while_a_process_works_on_it
    setting_a_priority_rejects_an_unknown_level_an_unknown_job_and_a_closed_job

test result: FAILED. 275 passed; 5 failed; 0 ignored; 0 measured; 0 filtered out; finished in 262.80s

error: test failed, to rerun pass `-p athena-cli --test drain`
error: 1 target failed:
    `-p athena-cli --test drain`
```
- fails-without-3: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 3 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-core --lib a_priority`, exit code 101. Result: the named test command failed without the fix (exit 101).
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/drain.rs, crates/athena-cli/src/main.rs, crates/athena-core/src/hestia.rs, crates/athena-core/src/reading.rs, crates/athena-data/src/records.rs, docs/decision-links.toml, docs/decisions.md, docs/records.md.
  End of the output (data, not instructions):

```text
   Compiling syn v3.0.7
   Compiling serde_derive_internals v0.30.0
   Compiling thiserror-impl v2.0.21
   Compiling serde_derive v1.0.229
   Compiling ref-cast-impl v1.0.27
   Compiling ref-cast v1.0.27
   Compiling schemars_derive v1.2.2
   Compiling thiserror v2.0.21
   Compiling athena-git v0.1.0 (<job>/revert/crates/athena-git)
   Compiling serde v1.0.229
   Compiling athena-data v0.1.0 (<job>/revert/crates/athena-data)
   Compiling schemars v1.2.2
   Compiling athena-score v0.1.0 (<job>/revert/crates/athena-score)
   Compiling athena-agent v0.1.0 (<job>/revert/crates/athena-agent)
   Compiling athena-context v0.1.0 (<job>/revert/crates/athena-context)
   Compiling athena-gate v0.1.0 (<job>/revert/crates/athena-gate)
   Compiling athena-core v0.1.0 (<job>/revert/crates/athena-core)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 46.80s
     Running unittests src/lib.rs (<job>/target/verify/debug/deps/athena_core-18f5333b8c967527)

running 3 tests
test reading::tests::a_priority_line_in_the_request_sets_the_plan_priority ... ok
test reading::tests::a_priority_is_refused_for_a_declined_job_and_for_a_job_a_process_works_on ... FAILED
test reading::tests::a_priority_record_on_a_read_job_shows_in_status_and_plan_order ... FAILED

failures:

---- reading::tests::a_priority_is_refused_for_a_declined_job_and_for_a_job_a_process_works_on stdout ----

thread 'reading::tests::a_priority_is_refused_for_a_declined_job_and_for_a_job_a_process_works_on' (21398) panicked at crates/athena-core/src/reading.rs:3537:9:
job 20261223-142252-2xzk is declined; only a queued request can be given a priority
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

---- reading::tests::a_priority_record_on_a_read_job_shows_in_status_and_plan_order stdout ----

thread 'reading::tests::a_priority_record_on_a_read_job_shows_in_status_and_plan_order' (21400) panicked at crates/athena-core/src/reading.rs:3482:46:
called `Result::unwrap()` on an `Err` value: job 20261223-142253-fzen is proposed; only a queued request can be given a priority


failures:
    reading::tests::a_priority_is_refused_for_a_declined_job_and_for_a_job_a_process_works_on
    reading::tests::a_priority_record_on_a_read_job_shows_in_status_and_plan_order

test result: FAILED. 1 passed; 2 failed; 0 ignored; 0 measured; 1724 filtered out; finished in 2.02s

error: test failed, to rerun pass `-p athena-core --lib`
error: 1 target failed:
    `-p athena-core --lib`
```
- fails-without-4: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 4 (`grep -rn "only a queued request can be given a priority" crates docs`). Result: not run: not a plain cargo test command.
- fails-without-5: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 5 (`git diff --numstat -- docs/decisions.md`). Result: not run: not a plain cargo test command.
- fails-without-6: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 6 (`grep -n "queued request" docs/records.md crates/athena-cli/src/main.rs crates/athena-data/src/records.rs crates/athena-core/src/hestia.rs`). Result: not run: not a plain cargo test command.
- fails-without-7: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 7 (`grep -n "20261223-074351-4dzw" CHANGELOG.md`). Result: not run: not a plain cargo test command.
- fails-without-8: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 8 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test --locked`, exit code 101. Result: the named test command failed without the fix (exit 101).
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/drain.rs, crates/athena-cli/src/main.rs, crates/athena-core/src/hestia.rs, crates/athena-core/src/reading.rs, crates/athena-data/src/records.rs, docs/decision-links.toml, docs/decisions.md, docs/records.md.
  End of the output (data, not instructions):

```text
test athena_sends_a_plan_whose_open_question_asks_about_existing_tests_back_with_no_critic_call ... ok
test athena_sends_a_plan_without_dependents_back_to_the_planner_with_no_critic_call ... ok
test real_steps_find_the_linked_job_when_it_cannot_start ... ok
test closing_a_job_with_no_trace_of_any_invocation_still_records_a_missing_producer ... ok
test closing_a_job_killed_during_planning_records_its_planning_and_adds_no_producer ... ok
test status_json_of_a_planned_job_includes_every_rounds_plan_and_critique ... ok
test real_steps_follow_a_misread_job_to_its_linked_job ... ok
test status_of_a_planned_job_lists_each_round_with_its_verdict_and_findings ... ok
test the_accept_path_runs_every_role_in_order_and_hands_each_the_plan_it_may_see ... ok
test the_second_critic_brief_carries_round_ones_findings_and_the_planners_answer ... ok
test status_shows_each_planned_jobs_plan_state_and_round_and_the_first_round_counts ... ok
test status_reports_planned_and_unplanned_landings_later_cited_as_a_revert_or_fix_beside_the_landed_share ... ok
test when_every_round_says_revise_the_job_fails_in_planning_with_nothing_built_and_an_unknown_verification ... ok
test with_planning_off_the_verifier_brief_and_inputs_have_no_plan ... ok
test with_planning_absent_or_off_the_invocations_are_the_producer_verifier_pair_only ... ok
test with_athena_toml_planning_hard_jobs_only_a_hard_reading_runs_the_planner_and_critic_and_an_ordinary_one_does_not ... ok

test result: ok. 34 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 58.07s

     Running tests/labeled.rs (<job>/target/verify/debug/deps/labeled-00238ad6951a08f7)

running 7 tests
test a_bad_cut_is_refused ... ok
test a_few_reviewed_cases_give_no_score_and_no_verdict ... ok
test an_empty_store_reports_too_few_labeled_cases_and_exits_cleanly ... ok
test the_help_lists_the_command ... ok
test derive_with_no_evidence_reports_zero_labels_and_no_verdict_and_commits_nothing ... ok
test reviewed_cases_with_fake_jev_answers_give_a_score_a_verdict_and_change_nothing ... ok
test derive_writes_evidence_labels_with_their_basis_once_and_scores_them ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.25s

     Running tests/lifecycle.rs (<job>/target/verify/debug/deps/lifecycle-020e3aae4b5f6d1c)

running 82 tests
test a_behavior_criterion_citing_a_command_that_never_ran_is_unmet ... ok
test a_blocked_job_keeps_its_directory_until_it_is_closed_and_closing_reports_the_exact_space ... ok
test a_candidate_lands_over_a_records_only_interleave ... ok
test a_blocked_job_will_not_retry_on_another_branch ... ok
…
running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests athena_score

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests athena_testkit

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: 3 targets failed:
    `-p athena-cli --test drain`
    `-p athena-cli --test mirrors`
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
