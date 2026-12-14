# Job 20261213-161545-cqa3: verify "Hold items whose reading is refused twice; show in status; brief rules"

## Request (verbatim)

> try again on 20261213-143611-n4t5

## Reading (accepted by the user)

Retry of job 20261213-143611-n4t5 (dispatched, never verified, no findings, no candidate, so nothing is kept and the full scope is redone). When a reading rule such as Timeline refuses an item's reading twice, the drain holds the item with the reason and moves on, never stops as "budget spent", `athena status` shows the held item and reason, and the reader's brief carries the full text of every refusing rule. Audience: the operator of `athena drain` and `athena status`, and the reader agent.

Assumptions:
- Code survey: read crates/athena-cli/src/drain.rs (entry points drain and drain_concurrent; the per-item step returns RunStep::Held, Failed, Unread, Budget; Stop::BudgetSpent is set at the budget checks and when a cap does not fit; the planning pass collects refused items into plan.refused via Refusal::held and pass_over). The change must make an item whose reading was refused twice return a held end, recorded with its reason, rather than reaching a Stop. Not changed: the records validation allow-list, and no record or data file is added under crates/, so check_record_file and AnyRecord are not touched. Reading rules and the brief live in crates/athena-core/src/reading.rs and reading/surveys.rs; status in crates/athena-core/src/status.rs and rendering in crates/athena-cli/src/display.rs. The property is measured by driving the real drain with a fake Steps whose first item is refused twice, and by rendering status.
- Prior job 20261213-143611-n4t5 left no findings and no candidate; its deliverables and out_of_scope are reused unchanged, and no prior file is kept because it changed none.
- Reading rules are not added or tightened, so no refusal-rate criterion applies. Reader prompt files are not changed (no token headroom).
- Existing items that fail twice or whose reader gives no reading twice keep their current handling.
- Consumers: none found (no config deliverable).

## Acceptance criteria

1. [behavior] A new test in crates/athena-cli/tests/drain.rs drives the real drain with a queue whose first item's reading is refused twice by the Timeline rule and shows the later items are read and run. It fails on the unchanged drain. Run `cargo test -p athena-cli`.
2. [behavior] A drain test for the refused-twice case with spend below the budget asserts the report's stop reason is not Stop::BudgetSpent ('budget spent') and the run is not ended early. Run `cargo test -p athena-cli`.
3. [behavior] A test shows the held item and its recorded refusal reason appear in the `athena status` output and the drain report line, and fails if the reason is dropped. Run `cargo test`.
4. [behavior] A test in crates/athena-core shows the reader's brief contains the full Timeline rule text and the text of every other rule that can refuse a reading. Run `cargo test -p athena-core`.
5. [behavior] Items that fail twice, or whose reader gives no reading twice, behave as before: the existing drain tests pass. Run `cargo test`, then `cargo clippy --all-targets` (clean), then `cargo fmt --check`.
6. [content] The module docs in crates/athena-cli/src/drain.rs describe the held-on-refusal rule next to the 'two attempts that did not land is held' bullet.
7. [content] CHANGELOG.md has a new entry describing the hold-on-twice-refused behavior, the status display and the brief change.

## Expected deliverables

- crates/athena-cli/src/drain.rs (modify)
- crates/athena-core/src/reading.rs (modify)
- crates/athena-core/src/reading/surveys.rs (modify)
- crates/athena-core/src/status.rs (modify)
- crates/athena-cli/src/display.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- CHANGELOG.md (modify)

## Out of scope

- Adding or tightening any reading rule
- Changing how items that fail twice for other reasons are handled
- Editing records/ or docs/decisions.md entries
- Changing reader prompt files (no token headroom)
- Changes to athena.toml, defaults.toml or workflows

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criteria check the drain continuing, the stop reason and the status text, not that wiring exists.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: Tests added for drain, status and brief; cargo test, clippy and fmt named.
- mechanism: Rules that matter are enforced by mechanism, or explicitly marked prose-only. Here: The hold is enforced in the drain by tests.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 4)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: New test in crates/athena-cli/tests/drain.rs. `Fixture::new()` (test_config, no job planning, `max_concurrency = 1`: tests/common/mod.rs:45-50); `athena.queue(UNREAD_FIRST)` and `athena.queue(UNREAD_SECOND)` (tests/drain.rs:4192-4195; both carry an acceptance bullet, so the plan pass reads nothing). The script wraps `rated_scenario().script()` like `reader_fails_for_first_request` (tests/drain.rs:4201-4217): for a Reader invocation whose `user_prompt` contains 'first demo study' it replaces `turn.structured` with a reading of class 'code', capability change, one behavior criterion saying the demo checks run 12 minutes faster, a `Code survey:` assumption naming a crates/ path and no `Timeline:` assumption, so the real `refusing_check` passes the four earlier checks and refuses it at `check_timing_claim` on both runs. Then `drain::drain(&real_steps_with(&athena, &lander, &lines), work_everything(), &lines)`. Assertions: `readers(&invocations)` is 3 (2 for item 1, 1 for item 2); the first item's two reader invocation records have `reading_attempt` attempts 1 and 2 with `refusal.rule == "check_timing_claim"` (read with `Records::load(&fx.git, &fx.head())`); the first item's job line has outcome 'reading refused twice' and a reason containing 'claims a delay or a speed-up'; no note contains 'skipped'; `landed_jobs(&lander)` is the second item and `report.landed == 1`; the item is still `JobState::Proposed` with no reading. Preconditions: item 1 sorts first (older, same priority); the producer prints the job lines if the recorded rule is not the Timeline one. Run: `cargo test -p athena-cli --test drain a_reading_refused_twice_by_timeline_is_held_and_the_next_item_runs`. Observes: The refused item is held after one read (two reader runs), the next item is read, run and landed, and the recorded refusal is the Timeline rule's.
  Fails without the behavior: On the unchanged drain the first item is read a second time (4 reader runs for it, 5 in all), its line outcome is 'not read' and a 'skipped: the reader gave no reading twice' note exists, so the reader-run count of 3, the outcome 'reading refused twice' and the no-'skipped' assertions fail.
  Test seam: Production entry point `drain::drain` over `RealSteps` (exists; used by the test at tests/drain.rs:4449). Fixture: `Fixture::new()`, `rated_scenario()`, `Script` wrapper injected with `fx.athena(script)` (exist, tests/drain.rs:4201-4224), `readers()` (4900), `RecordingLander`, `Lines`, `landed_jobs` (4352). The refusal comes from the real reading rules; the wrapper only supplies the refused reading. No new production seam; the wrapper helper is added by plan step 9.
- Criterion 2: Layers, all matched by `cargo test -p athena-cli -- as_budget_spent for_room` (two filters, either may match; the names below contain one of them). (i) Real serial drain, new test `a_reading_refused_twice_does_not_end_the_run_as_budget_spent` in tests/drain.rs: same queue and wrapper as demonstration 1, plus `turn.cost_usd = 1.00` for every reader invocation of 'first demo study' (pattern of `reader_costing`, tests/drain.rs:4077-4097) and `Limits { budget_usd: 55.0, target_rating: 5, max_jobs: 10 }`. Figures computed in decision 7: reserve 17.00 in the test config; caps 2.00 + 50.00; unchanged drain spends 4.00 on item 1 and item 2 needs 56 > 55; changed drain spends 2.00 and item 2 needs 54 ≤ 55; every other fake call costs 0.01 (tests/common/mod.rs:503); the rating's 5.00 cap fits; audience rating 4 < target 5, so the stop is `Stop::QueueEmpty`. Assertions: `report.stop != Stop::BudgetSpent` and `== Stop::QueueEmpty`; 2.0 ≤ `report.spent_usd` < 5.0; no job line has outcome 'budget short'; item 2 landed; `report.jobs` holds item 1's held line and item 2's passed line. (ii) The reported case, new test `a_reading_refused_twice_beside_a_running_sibling_does_not_end_the_run_as_budget_spent` in the `read_ahead_tests` module of src/drain.rs, through `drain_concurrent(&world, limits(100.0), &Quiet, 2)` with the live caps (read 2.00, run 50.00, rate 5.00: athena.toml:44-47, `RealSteps::caps` drain.rs:4487-4494), three independent items s, a, c (disjoint touched paths, one batch); `World` (drain.rs:6168) gains `caps` (default 0.5/1.0/0.5, `with_caps`) and `refusing_twice(item)` whose `read` returns `Read { job: Some(item), cost: 0.1, runnable: false, error: Some("reading refused twice (check_timing_claim): the reading claims a delay or a speed-up"), held: false }`, the shape `RealSteps::read` gives (step 6); `gate("s", &[])` makes s's run last 200 ms (drain.rs:6378-6384), holding 50.00. Whichever of the three starts second misses at entry beside a holder (52 + 52 and 50 + 52 are above 100), so the old code ends the run in either order. Assertions: `report.stop == Stop::QueueEmpty` (World rates 1 < target 4), not `BudgetSpent`; `report.spent_usd < 1.0` (0.1 × 3 reads + 0.3 × 2 runs = 0.9, the 'almost nothing spent' of BRIEF.md:1139); `world.count("read a") == 1`; s and c landed; a's line outcome 'reading refused twice'. (iii) Wait and stop tests in the same module. `a_job_whose_caps_fit_once_the_jobs_in_flight_end_waits_for_room_and_runs`: items s (gated) and b, budget 100, live caps; both land, whichever started first logged `end` before the other's `start`, stop QueueEmpty. `a_shortage_that_remains_after_the_jobs_in_flight_ended_still_ends_the_run_as_budget_spent`: same items, budget 52.00: the second waits (0 + 52 ≤ 52), then 0.4 + 52 > 52 → `Stop::BudgetSpent`; asserted order-independently: `world.started().len() == 1`, `report.landed == 1`. `a_wait_for_room_ends_when_a_stop_is_asked`: direct `Drain::new(&world, &Quiet, caps, limits(100.0))`, `d.st().budget.hold(50.0)` to stand for a sibling, `world.log("end z".into())` (answers finding 3: `World::log` takes a `String`, drain.rs:6287) with `stop_after: Some("z")` so `stop_requested()` is true; `d.run_job(&Item::queued("b","t"), ReadOf::Queued("b"), Source::Read)` returns the Stop step through the 10 s helper of decision 13. `budget_covers_ignores_the_caps_in_flight_for_room`: unit test of `Budget::covers` against `fits`. (iv) Dying threads, direct tests (decision 13). `a_worker_that_panics_does_not_leave_a_waiter_hanging_for_room`: World `panicking_run("s")` (its `run` logs 'start s', sleeps 300 ms, panics); scoped thread A runs `d.take_until_done(&Mutex::new(VecDeque::from([Item::queued("s","t")])))` with the live caps and budget 100; scoped thread B waits for 'start s' (s then holds its 50.00 run cap), then runs `run_job` for b, which misses (50 + 52 > 100), covers (0.1 + 52 ≤ 100) and waits; A's panic runs its `LostOnPanic`; B returns the Ended step; A joins as `Err`; `d.st().stop` is `None` (the end came from `worker_lost`, not a stop). `a_read_ahead_that_panics_does_not_leave_a_waiter_hanging_for_room` (answers finding 1): World `panicking_read("c")` (its `read` logs 'read c', sleeps 300 ms, panics), budget 53.00 and live caps; thread A runs `d.read_ahead_pump(&[(1, Item::queued("c","t"))], 1)` (nothing of batch 0 is unstarted, 52 ≤ 53 fits, so the pump holds 2.00 at drain.rs:2949 and then reads); thread B waits for 'read c', then runs `run_job` for b: fits is false (0 + 2 + 52 > 53), covers is true (52 ≤ 53), so it waits; the panic runs the pump's guards; B returns the Ended step; A joins as `Err`. (v) tests/drain.rs `parallel` module: `jobs_side_by_side_hold_their_caps...` at budget 1.5 and the new 2.2 test (decision 12). Run: `cargo test -p athena-cli -- as_budget_spent for_room`. Observes: Spend stays far below the budget, the stop reason is not 'budget spent', and the later items ran: on the real serial drain, and on the concurrent drain with a sibling holding its 50.00 cap. A job whose caps fit once the jobs in flight end waits and runs; a real shortage still ends as 'budget spent'; a stop request, a panicking worker and a panicking read-ahead thread each end a wait instead of hanging it.
  Fails without the behavior: (i) On the unchanged drain the second read of item 1 costs another 2.00 (4.00 spent) and item 2's 52.00 cap no longer fits 55.00, so the run ends `Stop::BudgetSpent`; the stop assertion and the item-2-landed assertion fail. The 'budget short' assertion shows the job-level reserve did not hold it instead. (ii) On the unchanged drain, the second starter finds 52 + 50 or 52 + 52 held against 100 at its entry check (drain.rs:1628) and the run ends `BudgetSpent` with under 1.0 spent, which is the reported failure; the stop and landed assertions fail. (iii) Without `reserve`, the wait test ends `BudgetSpent` with one landed. With `reserve` but without `covers` (waiting on any miss), the 52.00 test would wait forever or end for the wrong reason, and the stop test would hang (shown as 'hung' by the helper). (iv) Without the `LostOnPanic` in `take_until_done` the worker test ends only at the 10 s timeout (helper returns 'hung' after setting a stop) and fails its assertion; without the one in `read_ahead_pump` the pump test does the same, because the dead pump's 2.00 hold and `pump_gone` never free the waiter (drain.rs:2930-2934); without `reserve` the helper returns the budget step at once and the assertion on the Ended step fails.
  Test seam: Production entry points `drain::drain` over `RealSteps` (exists), `drain::drain_concurrent` over the in-file `World` fake (exists, drain.rs:6168-6479, used by `read_ahead_must_fit_the_budget` at 6990) injected as `&world`, and, for the direct tests, `Drain::new` plus the private methods `run_job`, `take_until_done`, `read_ahead_pump` (exist; the test module is a child of the drain module). The scripted reader with per-call cost exists (`reader_costing`, tests/drain.rs:4077). New seam, plan step 8: `World.caps`/`with_caps`, `World.refusing_twice`, `World.panicking_run`, `World.panicking_read`, and the test helper that runs `run_job` on a scoped thread with a 10 s timeout. The fakes return a refused read, panic or sleep; the hold decision, `reserve`, `LostOnPanic` and the budget arithmetic are production code.
- Criterion 3: Three tests whose names contain `reading_hold` (the filter runs all of them across the workspace). (i) tests/drain.rs `reading_hold_shows_in_status_and_the_drain_report`: the setup of demonstration 1, then asserts that `display::drain(&report)` contains the item id, 'reading refused twice', 'check_timing_claim' and 'claims a delay or a speed-up' on the item's `job` line (display.rs:783-797 prints the reason after the landing text), that `display::status(&athena.status().unwrap())` contains the item id on an open `proposed` line with 'reading refused twice by check_timing_claim' and the start of the refusal text, and that the clipped text is at most 300 characters. (ii) status.rs `reading_hold_is_set_for_a_proposed_job_refused_twice`, built from `reading_rule_tests::reading_invocation` / `records_of` (status.rs:3921-3985) plus a request record: attempt 1 and 2 refused → Some with rule and text; attempt 2 accepted → None; latest invocation attempt 1 → None; a later accepted invocation (higher seq) → None; a job that is not proposed → None. (iii) display.rs `reading_hold_is_shown_in_the_status_line`: a `JobLine` with `reading_hold: Some(..)` renders ` · reading refused twice by check_timing_claim: ... (held; the next drain reads it again)` through `plan_suffix`, and a `JobLine` with None renders as before (existing display tests at 2692-2700 and 2782). Run: `cargo test --locked reading_hold`. Observes: The item id, the rule name and the refusal text appear in the `athena status` output and in the drain report line.
  Fails without the behavior: Without the hold's reason on the job line the drain report lacks the rule and text; without `JobLine.reading_hold` and its rendering `athena status` shows the item as plain 'proposed' with no rule or reason. Dropping the reason from either place fails its assertion.
  Test seam: `athena_core::Athena::status`, `display::status`, `display::drain`, `plan_suffix` (exist). `Records` fixtures via the `reading_rule_tests` helpers (exist, status.rs:3921-3985). `JobLine.reading_hold` and `job_refused_twice` are added by plan steps 1, 4 and 5.
- Criterion 4: New tests in reading.rs's test module, all named with the prefix `the_reader_brief_carries_the_full_text_of_every_refusing_rule`. (a) Build `ReaderInputs` (as athena-context tests do) and call `reader_brief_with_rules`; assert the brief contains `timing_rule_text()`, which itself contains every `TIMELINE_PART_NAMES` entry, `TIMELINE_EXAMPLE` and 'reading, planning, producer, checks, verifier, landing and rebuild'; contains every `RULE_TEXTS` text; and the heading '# Full text of the reading rules' comes before '# Repository top level'. (b) Drift: the names of `RULE_TEXTS` equal the union of the `step!(check_...` names read from `include_str!("reading/checks.rs")`, the `rule: "..."` literals in the production part of `include_str!("reading.rs")` (before `#[cfg(test)]`; at least one found, `check_reading_size`) and `OTHER_READING_RULE`. (c) Prompt safety: no text has a line starting '#', '>' or 'Job ', 'try again on ', 'first demo study', 'second demo study', 'make it better', '## Sent back' or a job-id-shaped token; no email-like text. (d) The prompt the reader really receives: run `athena.ask` with the fake agent driver through `read_once` and assert the recorded `spec.user_prompt` holds the section and the Timeline text (existing core `ask` tests in run/tests.rs show the fake-driver pattern). Run: `cargo test -p athena-core the_reader_brief_carries_the_full_text_of_every_refusing_rule`. Observes: The full Timeline text, the full text of every other step rule, `check_reading_size` and `other` appear in the brief the reader receives; a new rule without a text fails the build.
  Fails without the behavior: The unchanged brief has no Timeline text and only the one-line `READING_RULES`; the assertions that the brief contains `timing_rule_text()`, each `RULE_TEXTS` entry and one entry for every rule name fail (the names do not compile without `RULE_TEXTS`, so the tests are first run against a stub that returns the old brief).
  Test seam: `reader_brief_with_rules` (new, plan step 3) over `athena_context::reader_brief` (exists, reading.rs:619, reader.rs:377); `ReaderInputs` literal as in athena-context tests; the fake agent driver records `spec.user_prompt` (exists, athena-agent fake.rs). `RULE_TEXTS`, `timing_rule_text` and `TIMELINE_PART_NAMES` are added by plan steps 2-3.
- Criterion 5: Run the whole suite, then, as separate commands, `cargo clippy --all-targets --locked -- -D warnings` and `cargo fmt --all --check`, and the guard `cargo test -p athena-core --test refusal_corpus` (no rule text edited). Existing tests stay unchanged except: the `JobLine` literals in display.rs tests (2692 area and 2779 area) gain `reading_hold: None`; tests/drain.rs:4449 `a_proposed_request_whose_reading_was_refused_twice_is_read_again_then_skipped_and_not_run` (renamed `..._is_held_and_not_read_again`): the reading names a file absent from the base commit, so the rules refuse it twice in the person's `go`; the drain now reads once (2 reader calls, not 4: lines 4484-4485), the line outcome is 'reading refused twice' with 'base commit' in its reason (4493-4499), the note says 'held' not 'skipped' (4500-4507), and the job stays proposed and undispatched (4508-4510); and tests/drain.rs:8809 (budget 2.0 → 1.5, decision 12). Unchanged and still passing: items that fail twice (`ItemEnd::Failed`), a reader that gives no reading twice (tests/drain.rs:4220, 4298), the budget-stop tests that run serially (tests/drain.rs:1587, 1608, 6682, 6933; src/drain.rs:5253, 5273, 5228-5240), the existing read-ahead tests with the `World` fake (src/drain.rs:6634-6990; all but the last use `limits(20.0)` with caps 0.5/1.0, where no miss is possible, and `read_ahead_must_fit_the_budget` at 6990 is a real shortage: after a, spent 0.4 + b's 1.5 > 1.5 means `fits` and `covers` are both false, so `Stop::BudgetSpent` stays), the re-check test (tests/drain.rs:9556) and the concurrent tests at tests/drain.rs:8554-8806. Run: `cargo test --locked`. Observes: All tests pass, clippy and fmt are clean; the only edited existing tests are the one at 4449, the one at 8809 and the two display literals.
  Fails without the behavior: If the hold fired for a read that gave no reading, or for a fake without the prefix, tests/drain.rs:4220 (2 reads, 'skipped' note), 4298 (re-read succeeds) and the read-ahead test at src/drain.rs:6896 would fail. If `reserve` waited on a real shortage, `read_ahead_must_fit_the_budget` and tests/drain.rs:8809 at 1.5 would end differently.
  Test seam: The whole existing suite and its fixtures; no new seam.
- Criterion 6: The module docs of drain.rs gain, directly after the 'A line with two attempts that did not land is held, awaiting diagnosis' bullet (lines 55-63), a bullet 'A reading refused twice is held, not a reason to stop': the read's last reader run is attempt 2 and was refused; the job line outcome is `READING_REFUSED` with the rule and the full refusal text; the drain does not read it a second time; no `Stop` is set and `athena status` shows `reading_hold`; the next drain reads it again. The paragraph at lines 126-128 ('A proposed request with no stored reading (its reader failed, or both its readings were refused) ... skips it after two empty reads') is reworded so it no longer contradicts the new bullet: a reader that gave no reading is read once more and skipped after two empty reads; a read whose two runs were refused is held after that one read. The 'Concurrency' bullet (lines 76-83) gains one sentence: a job whose caps do not fit only because jobs in flight hold theirs waits for them (a thread that dies ends the wait); only a real shortage ends the run as budget spent. The 'Read-ahead' bullet keeps its last sentence ('The real steps do not turn this on yet') and gains nothing. The doc comments of `ItemEnd::Held` (1437-1439), `RunStep::Held` and `JobLine.outcome` name the refusal hold, and the doc of `run_job` (1608-1609) says it waits. The verifier reads the diff and Greps drain.rs for 'reading refused twice'. Run: `git diff -- crates/athena-cli/src/drain.rs`. Observes: A bullet exists beside the hold bullet, the lines 126-128 paragraph and the Concurrency bullet agree with it, and all match the code.
  Fails without the behavior: Without the bullet and the reworded paragraph the module docs would still say a refused reading is skipped after two empty reads, contradicting the code.
- Criterion 7: One new bullet under `## [Unreleased]` / `### Changed` (CHANGELOG.md:8-10), in the file's style: root cause (a reading refused twice was read a second time by the drain, and a start whose caps missed only because a sibling job held its cap ended the run as 'budget spent' with almost nothing spent: BRIEF.md:1139), the fix with names (`refused_twice`, `job_refused_twice`, `READING_REFUSED`, `Drain::reserve`, `Budget::covers`, `LostOnPanic`, `JobLine.reading_hold`, `reader_brief_with_rules`, `RULE_TEXTS`, `timing_rule_text`), what the drain, status and brief now do, limits (a held item is read again by the next drain; no hold record is written; a worker waits in a 20 ms poll; a thread that dies ends the wait; the brief grows by the rule texts, size an estimate until the producer measures the byte count), that no reading rule is added so the replay share is 0%, and the test names. The verifier reads the diff. Run: `git diff -- CHANGELOG.md`. Observes: An entry covering the hold-on-twice-refused behavior, the wait for in-flight caps, the status display and the brief change.
  Fails without the behavior: Without the entry the diff of CHANGELOG.md is empty.

Planned files:

- crates/athena-cli/src/drain.rs (modify)
- crates/athena-core/src/reading.rs (modify)
- crates/athena-core/src/reading/surveys.rs (modify)
- crates/athena-core/src/status.rs (modify)
- crates/athena-cli/src/display.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- CHANGELOG.md (modify)

## Replay of accepted readings

no replay: a check failed

## The change

Base 372078fc60dc → candidate a6cad782cff3. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                              |   1 +
 crates/athena-cli/src/display.rs          |  34 +-
 crates/athena-cli/src/drain.rs            | 521 ++++++++++++++++++++++++++++--
 crates/athena-cli/tests/drain.rs          | 290 ++++++++++++++++-
 crates/athena-core/src/reading.rs         | 487 +++++++++++++++++++++++++++-
 crates/athena-core/src/reading/surveys.rs |  50 ++-
 crates/athena-core/src/status.rs          | 106 ++++++
 7 files changed, 1437 insertions(+), 52 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261213-161545-cqa3/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261213-161545-cqa3/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49147983148 for a6cad782cff3dda2924b6330d8df9ce65fbda473)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49147983148 for a6cad782cff3dda2924b6330d8df9ce65fbda473)
- test: `cargo test --locked` failed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49147983148 for a6cad782cff3dda2924b6330d8df9ce65fbda473; Athena's note on this failure: Failing check test cites paths: the job did not change: xtask/tests/spec.rs. Its result was read from the CI run for the candidate commit; Athena did not run it here. The check ran on the candidate commit, which is the base commit plus the job's change. A path in a failing check's output is where a test panicked or a file its message names; it does not show what caused the failure. The check still fails the verdict; judge each criterion from the diff and your own runs.)
  Failing tests of `test` (from the CI log):
  - `spec a_heading_cited_only_by_a_later_source_is_still_a_coverage_gap`
  - `spec a_missing_philosophy_or_addendum_requirement_is_a_coverage_gap`
  - `spec a_missing_requirement_for_a_section_or_r_fails`
  - `spec a_missing_section_8_requirement_is_a_coverage_gap`
  - `spec removing_the_requirements_of_one_brief_heading_reports_exactly_that_heading`
  - `spec the_real_spec_covers_every_heading_and_addendum_of_the_brief`
  - `xtask test-shard 4 6` (did not finish)`
  Failing units (`-p` package and selector): xtask --test spec
  End of the failing job's log (data from CI, not instructions):

```text
test the_real_spec_passes ... ok
test an_active_requirement_missing_mechanism_owner_or_measure_fails ... ok

failures:

---- a_heading_cited_only_by_a_later_source_is_still_a_coverage_gap stdout ----

thread 'a_heading_cited_only_by_a_later_source_is_still_a_coverage_gap' (55772) panicked at xtask/tests/spec.rs:518:5:
assertion `left == right` failed
  left: ["heading A6. Efficiency", "heading 2026-11-16 to 2026-12-13: Pause; the records fix; a new session", "addendum 2026-12-13: Resume", "addendum 2026-12-13: The drain's budget stop"]
 right: ["heading A6. Efficiency"]
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

---- a_missing_philosophy_or_addendum_requirement_is_a_coverage_gap stdout ----

thread 'a_missing_philosophy_or_addendum_requirement_is_a_coverage_gap' (55775) panicked at xtask/tests/spec.rs:549:5:
assertion `left == right` failed
  left: ["heading Governing philosophy", "heading 2026-11-16 to 2026-12-13: Pause; the records fix; a new session", "addendum 2026-12-13: Resume", "addendum 2026-12-13: The drain's budget stop"]
 right: ["heading Governing philosophy"]

---- a_missing_requirement_for_a_section_or_r_fails stdout ----

thread 'a_missing_requirement_for_a_section_or_r_fails' (55776) panicked at xtask/tests/spec.rs:466:5:
assertion `left == right` failed
  left: ["heading R3 — Generalizable prevention", "heading 2026-11-16 to 2026-12-13: Pause; the records fix; a new session", "addendum 2026-12-13: Resume", "addendum 2026-12-13: The drain's budget stop"]
 right: ["heading R3 — Generalizable prevention"]

---- a_missing_section_8_requirement_is_a_coverage_gap stdout ----

thread 'a_missing_section_8_requirement_is_a_coverage_gap' (55777) panicked at xtask/tests/spec.rs:538:5:
assertion `left == right` failed
  left: ["heading 8. Coordination and authority", "heading 2026-11-16 to 2026-12-13: Pause; the records fix; a new session", "addendum 2026-12-13: Resume", "addendum 2026-12-13: The drain's budget stop"]
 right: ["heading 8. Coordination and authority"]

---- removing_the_requirements_of_one_brief_heading_reports_exactly_that_heading stdout ----

thread 'removing_the_requirements_of_one_brief_heading_reports_exactly_that_heading' (55793) panicked at xtask/tests/spec.rs:502:9:
assertion `left == right` failed
  left: ["heading A6. Efficiency", "heading 2026-11-16 to 2026-12-13: Pause; the records fix; a new session", "addendum 2026-12-13: Resume", "addendum 2026-12-13: The drain's budget stop"]
 right: ["heading A6. Efficiency"]

---- the_real_spec_covers_every_heading_and_addendum_of_the_brief stdout ----

thread 'the_real_spec_covers_every_heading_and_addendum_of_the_brief' (55797) panicked at xtask/tests/spec.rs:323:5:
no requirement for: ["heading 2026-11-16 to 2026-12-13: Pause; the records fix; a new session", "addendum 2026-12-13: Resume", "addendum 2026-12-13: The drain's budget stop"]


failures:
    a_heading_cited_only_by_a_later_source_is_still_a_coverage_gap
    a_missing_philosophy_or_addendum_requirement_is_a_coverage_gap
    a_missing_requirement_for_a_section_or_r_fails
    a_missing_section_8_requirement_is_a_coverage_gap
    removing_the_requirements_of_one_brief_heading_reports_exactly_that_heading
    the_real_spec_covers_every_heading_and_addendum_of_the_brief

test result: FAILED. 24 passed; 6 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.67s

error: test failed, to rerun pass `-p xtask --test spec`
error: shard 4 of 6: 1 of 13 units failed: xtask --test spec
##[error]Process completed with exit code 1.
```
- ci-result: `not a check` passed (Check results for a6cad782cff3dda2924b6330d8df9ce65fbda473 come from the CI run https://github.com/doodla/athena/actions/runs/49147983148 (827s): fmt success, clippy success, test failure.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: A test shows the held item and its recorded refusal reason appear in the `athena status` output and the drain report line, and fails if the reason is dropped. Run `cargo test`.; Items that fail twice, or whose reader gives no reading twice, behave as before: the existing drain tests pass. Run `cargo test`, then `cargo clippy --all-targets` (clean), then `cargo fmt --check`.)
- fails-without-1: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 1 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli --test drain a_reading_refused_twice_by_timeline_is_held_and_the_next_item_runs`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/display.rs, crates/athena-cli/src/drain.rs, crates/athena-core/src/reading.rs, crates/athena-core/src/reading/surveys.rs, crates/athena-core/src/status.rs.
  End of the output (data, not instructions):

```text
   Compiling athena-data v0.1.0 (<job>/revert/crates/athena-data)
   Compiling athena-git v0.1.0 (<job>/revert/crates/athena-git)
   Compiling athena-testkit v0.1.0 (<job>/revert/crates/athena-testkit)
   Compiling athena-score v0.1.0 (<job>/revert/crates/athena-score)
   Compiling athena-agent v0.1.0 (<job>/revert/crates/athena-agent)
   Compiling athena-context v0.1.0 (<job>/revert/crates/athena-context)
   Compiling athena-gate v0.1.0 (<job>/revert/crates/athena-gate)
   Compiling athena-core v0.1.0 (<job>/revert/crates/athena-core)
   Compiling athena-cap-study v0.1.0 (<job>/revert/crates/athena-cap-study)
   Compiling athena-cap-change v0.1.0 (<job>/revert/crates/athena-cap-change)
   Compiling athena-cli v0.1.0 (<job>/revert/crates/athena-cli)
error[E0425]: cannot find function `timing_rule_text` in module `athena_core::reading`
    --> crates/athena-cli/tests/drain.rs:4634:49
     |
4634 |         seen[0].contains(&athena_core::reading::timing_rule_text()),
     |                                                 ^^^^^^^^^^^^^^^^ not found in `athena_core::reading`

error[E0609]: no field `reading_hold` on type `&athena_core::status::JobLine`
    --> crates/athena-cli/tests/drain.rs:4747:20
     |
4747 |     let why = held.reading_hold.as_deref().expect("a reading hold");
     |                    ^^^^^^^^^^^^ unknown field
     |
     = note: available fields are: `id`, `state`, `title`, `class`, `cost_usd` ... and 5 others

Some errors have detailed explanations: E0425, E0609.
For more information about an error, try `rustc --explain E0425`.
error: could not compile `athena-cli` (test "drain") due to 2 previous errors
warning: build failed, waiting for other jobs to finish...
```
- fails-without-2: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 2 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli -- as_budget_spent for_room`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/display.rs, crates/athena-cli/src/drain.rs, crates/athena-core/src/reading.rs, crates/athena-core/src/reading/surveys.rs, crates/athena-core/src/status.rs.
  End of the output (data, not instructions):

```text
...
6734 |         assert!(budget.covers(52.0));
     |                        ^^^^^^ method not found in `drain::Budget`

error[E0599]: no method named `covers` found for struct `drain::Budget` in the current scope
    --> crates/athena-cli/src/drain.rs:6736:25
     |
 347 | pub struct Budget {
     | ----------------- method `covers` not found for this struct
...
6736 |         assert!(!budget.covers(100.0) && !budget.fits(100.0));
     |                         ^^^^^^ method not found in `drain::Budget`

error[E0599]: no method named `covers` found for struct `drain::Budget` in the current scope
    --> crates/athena-cli/src/drain.rs:6738:45
     |
 347 | pub struct Budget {
     | ----------------- method `covers` not found for this struct
...
6738 |         assert!(budget.fits(52.0) && budget.covers(52.0));
     |                                             ^^^^^^ method not found in `drain::Budget`

error[E0599]: no method named `covers` found for struct `drain::Budget` in the current scope
    --> crates/athena-cli/src/drain.rs:6740:46
     |
 347 | pub struct Budget {
     | ----------------- method `covers` not found for this struct
...
6740 |         assert_eq!(budget.fits(99.6), budget.covers(99.6));
     |                                              ^^^^^^ method not found in `drain::Budget`

error[E0599]: no method named `covers` found for struct `drain::Budget` in the current scope
    --> crates/athena-cli/src/drain.rs:6741:46
     |
 347 | pub struct Budget {
     | ----------------- method `covers` not found for this struct
...
6741 |         assert_eq!(budget.fits(99.7), budget.covers(99.7));
     |                                              ^^^^^^ method not found in `drain::Budget`

error[E0609]: no field `worker_lost` on type `std::sync::MutexGuard<'_, drain::State>`
    --> crates/athena-cli/src/drain.rs:6777:24
     |
6777 |         assert!(d.st().worker_lost);
     |                        ^^^^^^^^^^^ unknown field
     |
     = note: available fields are: `budget`, `jobs`, `started`, `landed`, `outcome_landings` ... and 29 others

error[E0609]: no field `worker_lost` on type `std::sync::MutexGuard<'_, drain::State>`
    --> crates/athena-cli/src/drain.rs:6804:24
     |
6804 |         assert!(d.st().worker_lost);
     |                        ^^^^^^^^^^^ unknown field
     |
     = note: available fields are: `budget`, `jobs`, `started`, `landed`, `outcome_landings` ... and 29 others

Some errors have detailed explanations: E0425, E0560, E0599, E0609.
For more information about an error, try `rustc --explain E0425`.
error: could not compile `athena-cli` (lib test) due to 16 previous errors
warning: build failed, waiting for other jobs to finish...
```
- fails-without-3: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 3 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test --locked reading_hold`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/display.rs, crates/athena-cli/src/drain.rs, crates/athena-core/src/reading.rs, crates/athena-core/src/reading/surveys.rs, crates/athena-core/src/status.rs.
  End of the output (data, not instructions):

```text
   Compiling athena-cli v0.1.0 (<job>/revert/crates/athena-cli)
   Compiling xtask v0.1.0 (<job>/revert/xtask)
error[E0425]: cannot find function `timing_rule_text` in module `athena_core::reading`
    --> crates/athena-cli/tests/drain.rs:4634:49
     |
4634 |         seen[0].contains(&athena_core::reading::timing_rule_text()),
     |                                                 ^^^^^^^^^^^^^^^^ not found in `athena_core::reading`

error[E0609]: no field `reading_hold` on type `&athena_core::status::JobLine`
    --> crates/athena-cli/tests/drain.rs:4747:20
     |
4747 |     let why = held.reading_hold.as_deref().expect("a reading hold");
     |                    ^^^^^^^^^^^^ unknown field
     |
     = note: available fields are: `id`, `state`, `title`, `class`, `cost_usd` ... and 5 others

Some errors have detailed explanations: E0425, E0609.
For more information about an error, try `rustc --explain E0425`.
error: could not compile `athena-cli` (test "drain") due to 2 previous errors
warning: build failed, waiting for other jobs to finish...
```
- fails-without-4: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 4 (`cargo test -p athena-core the_reader_brief_carries_the_full_text_of_every_refusing_rule`). Result: not run: only the first few distinct commands are run.
- fails-without-5: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 5 (`cargo test --locked`). Result: not run: only the first few distinct commands are run.
- fails-without-6: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 6 (`git diff -- crates/athena-cli/src/drain.rs`). Result: not run: not a plain cargo test command.
- fails-without-7: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 7 (`git diff -- CHANGELOG.md`). Result: not run: not a plain cargo test command.

## Failing tests from the CI run

Athena read these failing tests from the CI log of the run it reused. Run only the failing tests (`cargo test -p <crate> <name>`) unless you have a reason to run more; do not rerun the whole suite to find them.

A name has the form `<binary> <test>`: the binary is the library crate (`athena_core`), an integration-test file, or `doc-tests <crate>`. The failing-units line gives the `-p` package and the selector for it (`--lib`, `--test <file>`, `--doc`), so the command reads `cargo test -p athena-core --lib <test>`. A name in parentheses means the list is incomplete: run the whole unit or shard it names.

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
