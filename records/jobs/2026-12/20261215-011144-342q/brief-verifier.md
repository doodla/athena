# Job 20261215-011144-342q: verify "Let drain start calls until actual spend reaches the budget"

## Request (verbatim)

> try again on 20261214-225903-mtq2

## Reading (accepted by the user)

Retry of job 20261214-225903-mtq2 (rejected, never verified, no findings, no candidate kept). I read "the budget" as the `athena drain --budget` limit: a call is refused today when spend plus its cap exceeds the budget, so drain stops with money left. Change it so a call may start while spend is below the budget, and drain stops as "budget spent" only once spend reaches it. The audience is the person running drain.

Assumptions:
- Previous job 20261214-225903-mtq2: no findings and no changed files were recorded, so nothing is carried over. This retry starts from the base and keeps that job's deliverables. Its out_of_scope items stay: the per-job [budget] job_usd 'budget short' hold and the per-role caps in athena.toml, edits to existing docs/decisions.md entries or records/, and prompt files.
- Code survey: read crates/athena-cli/src/drain.rs. `Budget::fits` (line ~386) is spent+held+cap<=total. `Budget::room` (~392) returns Fits, Wait (spent+cap<=total but held beside it), or Short (spent+cap>total). Short ends the run as Stop::BudgetSpent at the call sites around lines 1721, 2707, 2749, 2922, 3036 and 3493. Existing tests are near lines 5231, 5745, 5765 and 7498. crates/athena-core/src/admission.rs mentions budget 12 times, so I checked it for the same rule. No record or data file is added, so there is no record-validation concern.
- Design: new rule. A call may start if spent+held+cap<=total, or if nothing is in flight (held==0) and spent<total. When spent<total but caps are held beside it and the sum would exceed total, the result is Room::Wait. Room::Short applies only when spent>=total. So concurrent workers never start past the total beside in-flight calls. The cap still bounds a single call's overshoot.
- Field meaning: Budget.total is the --budget value in USD and `spent` is the actual cost added by Budget::add. Neither is reused for a new purpose.
- The change makes drain refuse fewer calls, not more, so no refusal-rate criterion is needed. Config: athena.toml and defaults.toml are not changed.
- admission.rs is kept as a possible deliverable in case it holds a matching pre-check of spend+cap against the budget. If it does not, it stays unchanged.

## Acceptance criteria

1. [content] In crates/athena-cli/src/drain.rs, Budget::fits and Budget::room let a call start when spent < total and nothing is in flight, even if spent+cap > total. Room::Short applies only once spent >= total. The module docs, the Room docs and the Stop::BudgetSpent notes describe the new rule. Check with git diff.
2. [behavior] A test in drain.rs or crates/athena-cli/tests/budgets.rs shows a drain with budget 1.00 and spent 0.60 starts a call capped at 0.80, and then ends as 'budget spent' once spend reaches 1.00. It fails on the old Budget::room. Run `cargo test -p athena-cli`.
3. [behavior] A test shows that with spent < total and held caps in flight, a call whose cap would pass the total beside them gets Room::Wait. It starts only after the in-flight calls end, and never beside them past the total. Run `cargo test -p athena-cli`.
4. [behavior] Existing budget and drain tests that asserted the old stop (spend+cap>budget) are updated to the new rule. `cargo test` passes, `cargo clippy --all-targets` is clean and `cargo fmt --check` passes.
5. [content] A new appended entry in docs/decisions.md records the change with a Provenance bullet, and existing entries are not edited. CHANGELOG.md lists the change.

## Expected deliverables

- crates/athena-cli/src/drain.rs (modify)
- crates/athena-cli/tests/budgets.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- docs/decisions.md (modify)
- CHANGELOG.md (modify)
- crates/athena-core/src/admission.rs (modify)

## Out of scope

- The per-job [budget] job_usd 'budget short' hold and the per-role caps in athena.toml.
- Editing existing entries in docs/decisions.md or anything under records/.
- Prompt files.
- athena.toml, defaults.toml and workflow files.

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criteria check drain starting a call and then stopping at the budget, run with cargo test.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: cargo test, clippy and fmt --check must pass.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The fix changes the admission rule in Budget::fits and Budget::room, not one call site.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 1)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: Read the diff of the non-test code and docs of drain.rs. Run: `git diff -- crates/athena-cli/src/drain.rs`. Observes: `Budget::fits` is `spent + held + cap <= total + EPS || (idle && !spent_up)` and `Budget::room` returns Short only when `spent_up()` (spent >= total to the tolerance), Wait when not `fits` and not spent_up, Fits when `fits`. The wording of the rule is updated at the module docs (the Concurrency bullet ~80-82, read-ahead ~93, the re-check ~109-110, the Budget bullet ~208-211), the Room variants (~355-361), the Budget `held` doc (~369-371), the `fits` and `room` docs, `Stop::BudgetSpent` (~1106-1108), `Stop::meaning` (~1177), the LandStep and ItemEnd docs (~1551, ~1584) and the comments at ~773, ~1720 and ~3021-3024. A search of drain.rs for 'plus the next call' and 'spend plus the cap exceeds' leaves no old wording. The phrases 'budget spent' and the stop label are unchanged.
- Criterion 2: The filter runs two tests that share the prefix `a_call_may_start_below_the_budget`: a unit test in drain.rs (`a_call_may_start_below_the_budget_and_room_turns_short_once_spend_reaches_it`) and an integration test in crates/athena-cli/tests/drain.rs (`a_call_may_start_below_the_budget_and_drain_stops_as_budget_spent_once_it_is_reached`). Unit: `Budget::new(1.0)`, `add(0.6)`; `room(0.8) == Room::Fits` and `fits(0.8)`; then `add(0.4)` makes spent 1.0 and `room(0.8) == Room::Short` and `!fits(0.8)`; a spend of 1.0 less 1e-12 is Short too. Integration: `Stub { items: vec!["a","b","c"], outcomes: passing(), ratings: RefCell::new(vec![3,3,3]), ..Stub::default() }` run by `drain::drain(&stub, limits(1.0), &Quiet)`. The Stub costs are read 0.1, run 0.5, rating 0.2; its caps are 0.2, 1.0 and 0.3 (tests/drain.rs:38-39, 127-134, 204-322). Run: `cargo test -p athena-cli a_call_may_start_below_the_budget`. Observes: Unit: Fits at spent 0.6 with cap 0.8, Short at spent 1.0. Integration: after item a, spent is 0.8; b needs 0.2+1.0 of caps, and 0.8+1.2 > 1.0, which the old rule refused, but b starts because spent < total and nothing is in flight. The log is `read a, run a, land a, rate, read b, run b, land b`. After b, spent is 1.4 >= 1.0, so the rating is not taken (no second `rate`), `report.stop == Stop::BudgetSpent`, landed is 2, `report.queued` is [c] and `display::drain(&report)` contains 'budget spent'.
  Fails without the behavior: With the old `Budget::room`, `room(0.8)` at spent 0.6 is Short (0.6+0.8 > 1.0), so the unit Fits assertion fails. In the integration test b is never read: the log ends after `rate`, spend is 0.8, queued is [b, c], and the assertions on `read b`, spend 1.4 and landed 2 fail.
  Test seam: Production entry points: `Budget::room` and `Budget::fits` (drain.rs:386-400) directly in the unit test, and `drain::drain` (the loop: run_job 1699, rate 2703, ItemEnd::Budget 2917) in the integration test. Fixture: `Stub` (tests/drain.rs:41), with `passing()` (328) and `limits()` (332), injected by struct literal. All exist today (read). The loop logic stays in drain.rs and not in the double. The two new tests are added by plan steps 3 and 4.
- Criterion 3: The filter runs two tests that share the prefix `a_cap_that_would_pass_the_total_beside_held_caps_waits`: a unit test in drain.rs and an integration test in the concurrent module of tests/drain.rs (`..._waits_and_starts_after_they_end`). Unit: `Budget::new(10.0)`, `add(3.0)`, `hold(6.0)`: `room(5.0) == Wait`, `room(100.0) == Wait`, `room(1.0) == Fits` (3+6+1 = 10 exactly) and `!fits(5.0)`; `release(6.0)` leaves nothing in flight, so `room(100.0) == Fits`; `add(7.0)` makes spent 10, so `room(0.1) == Short`; a residue case (`hold(0.1)`, `hold(0.2)`, `release(0.1)`, `release(0.2)`) still gives `room(50.0) == Fits`. Integration: `Shared { items: vec!["a","b"], plan: independent(&["a","b"]), run_ms: 300, ..Shared::default() }` run through `run_with(&shared, 2, 1.7)`, which calls `drain::drain_concurrent` with 2 workers. Also run `cargo test -p athena-cli jobs_side_by_side`: the rewritten `jobs_side_by_side_hold_their_caps_so_they_cannot_overspend_the_budget` uses budget 0.5. Run: `cargo test -p athena-cli a_cap_that_would_pass_the_total_beside_held_caps_waits`. Observes: Unit: Wait, Wait, Fits, Fits, Short, Fits as listed. Integration at 1.7: each job holds 1.2 and 2.4 > 1.7, so the second waits while spent < total. `shared.peak == 1`, the second `start` entry in the log comes after the first job's `end`, both jobs land (`landed_jobs == [a, b]`), spend is 1.6 within 1e-9 and the stop is `QueueEmpty`; this holds whether b starts before or after a's rating. Rewritten test at 0.5: `peak == 1`, the first job starts alone although 1.2 > 0.5, and the second is Short once spend is 0.6, so the stop is `BudgetSpent`, 1 job landed and `report.spent_usd` is 0.6, above the budget by less than the call's cap.
  Fails without the behavior: With the old rule the 1.7 run ends after one job: after the first job's run, spent 0.6 + 1.2 > 1.7 is Short, so it stops as BudgetSpent with one landed, and 'both jobs land' fails. A variant that starts a call whenever spent < total and ignores held caps gives `peak == 2`, so the `peak == 1` assertions fail and the unit `room(5.0) == Wait` fails. A variant that lets Wait turn into Fits while caps are still held fails the Wait assertions.
  Test seam: Production entry points: `Budget::room` and `Budget::fits` (unit, no double), and `drain::drain_concurrent` (drain.rs:3261) through `Drain::run_job` (1699), `Drain::reserve` (3025) and the wait in `pause` (3014). Fixture: the `Shared` thread-safe stub (tests/drain.rs ~8960-9134, with `active`/`peak` counters at 8987-8988 and 9051-9052) and the `run_with` helper (9144); both exist today (read). Injection is by struct literal and the helper's budget argument; the stub's costs (read 0.1, run 0.5, rate 0.2) and caps (0.2, 1.0, 0.3) are data, and the budget logic under test is the drain's own. The two new tests are added by plan steps 3 and 4.
- Criterion 4: Run the whole workspace suite. After it passes, run `cargo clippy --all-targets --locked -- -D warnings` and `cargo fmt --all --check`. The tests that assert the old stop are rewritten to the new stop point. In drain.rs unit tests: `room_tells_waiting_for_a_running_call_from_a_real_shortfall` (5231; room(5.0) after spent 7 becomes Fits and Short is shown at spent 10), `a_call_starts_only_when_spend_plus_its_cap_fits` (5720; renamed, fits(2.01) at nothing in flight is true while held 0.1 and spent 1.5 refuses 0.51), `nothing_starts_after_a_job_cost_more_than_its_cap_not_even_the_retry_reading` (5735; run_cost 2.5 so spent is 3.0), `a_reading_that_used_up_the_room_for_the_run_stops_before_the_run` (5756; read_cost 1.4 and budget 1.4, log is only the read), `read_ahead_must_fit_the_budget` (7492; `read b` is logged only after `end a`, since a's hold blocks the read-ahead, and b is then read), `reserve_waits_for_a_held_cap_to_come_back_and_gives_up_on_a_real_shortfall` (7997; the Short half first releases the 6 and adds 19 so spent is 20, because with 6 still held and spent 1 the cap-20 call would now Wait for ever). In tests/drain.rs: `the_pass_reads_only_within_the_budget` (658; limits(0.0) reads nothing, limits(1.0) reads), `a_budget_too_small_for_the_next_call_stops_with_the_rest_still_queued` (1578; limits(0.8), renamed), `a_rating_that_does_not_fit_the_budget_is_not_taken` (1596; limits(1.1), and the room-for-rating half limits(1.2)), `plan_reserves_only_the_read_cap_with_the_stub_caps` (6092; drain at 0.3 now reads, at 0.0 it does not), `the_default_plan_budget_affords_a_read_where_drain_would_need_a_read_and_a_run` (6057; drain half `budget_usd: 0.0`, renamed), `an_approval_that_does_not_fit_the_budget_is_not_made_and_the_proposal_stays_open` (6573; limits(0.0) refuses, limits(1.1) approves), `passed_over_item_is_logged_once_with_its_reason` (7290-7301; limits(0.8)), `the_source_check_runs_only_when_its_whole_cap_fits_and_otherwise_drain_stops_as_budget_spent` (7541; first half limits(0.8)), `jobs_side_by_side_hold_their_caps_so_they_cannot_overspend_the_budget` (9427; budget 0.5), `a_re_check_that_does_not_fit_the_budget_is_not_run_and_ends_the_run_for_the_budget` (10409; limits(0.6) so spent 0.6 has reached the budget at the re-check, with the spend assertion `<= 0.6 + 1e-9`). Unchanged by the rule and left as they are: `jobs_side_by_side_wait_for_each_others_caps...` (9445), `a_re_check_waits_for_the_run_beside_it_and_then_runs` (10436), `a_rating_waits_for_the_run_beside_it...` (9615), `a_refused_reading_beside_a_running_job...` (9574), `a_worker_that_panics...` (9643) and `reserve_gives_up_a_wait_once_a_thread_has_panicked` (8021). Others that fail get the same treatment (move the budget to the spend the run reaches, or assert the new start); a guard on another behavior is never loosened. `a_refused_reading_made_ahead_gives_back_its_cap...` (7504, budget 2.8) is rerun and adjusted only if it fails. Run: `cargo test --locked`. Observes: All tests pass, clippy and fmt exit 0 with no `#[allow]` added. Each rewritten test asserts the new stop point (spend >= budget, or a start while spend < budget), not spend+cap > budget.
  Fails without the behavior: Two ways. (a) With the rule unchanged and the rewritten tests in place, they fail: for example `a_reading_that_used_up_the_room_for_the_run_stops_before_the_run` expects the log [read] but the old rule never starts the job (1.5 > 1.4); the rewritten `read_ahead_must_fit_the_budget` expects b to be read after a ends but the old rule stops first; the rewritten approval test expects an approval at 1.1 but the old rule refuses. (b) With the new rule and the old tests unedited, they fail: at 1.9 the old 1578 test sees `read b` in the log and not `[read a, run a, land a, rate]`, the old 10409 test sees the re-check run, and the old 6057 test sees a reader run at budget 2.0.
  Test seam: Production entry points: `drain::drain` (serial), `drain::drain_concurrent` (2 workers), `drain::plan` and `Drain::reserve`, all reaching `Budget::room` and `Budget::fits`. Fixtures that exist today (read): `Stub` (tests/drain.rs:41), `Shared` (~8960), `Priced` (9465), `Rebasing` (10094) and the `Fixture` with `real_steps` (6057-6084) in tests/drain.rs, and `Stub` (drain.rs:5250), `World` (~6700) and `Lane` (~7800) among the drain.rs unit tests. Injection is by struct literal passed to the entry point with a `limits(budget)` value. The rewrites are plan steps 3 and 4. The guarded loop logic stays in drain.rs and is never inside a double.
- Criterion 5: Read the diff of both files. Run: `git diff -- docs/decisions.md CHANGELOG.md`. Observes: docs/decisions.md only gains a D193 section after the last line of D192 (line 5772). It has Case, Decision, Alternatives, Tradeoff, Reversal cost and a Provenance bullet. The Provenance names `Budget::fits` and `Budget::room`, the files read, the tests run, and what was not measured (how often drain now overshoots the budget). It does not contain 'amends' or 'supersedes', and no earlier line changes. CHANGELOG.md gains one bullet at the top of `## [Unreleased]` / `### Changed`: the root cause (`Budget::room` and `fits` compared spend plus the whole cap with the budget, so a call was refused with money left), the new rule and its limits (spend can pass `--budget` by up to one call's overshoot; a request whose reading spends the budget is read and not run; held caps are never started beside past the total), the tests, and the follow-ups outside this change (the `athena drain --help` text in main.rs and docs/design/async-drain.md:179). Existing bullets are untouched.

Planned files:

- crates/athena-cli/src/drain.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- docs/decisions.md (modify)
- CHANGELOG.md (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base 9ee67f6e777a → candidate e184ca9f5f07. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                     |   1 +
 crates/athena-cli/src/drain.rs   | 213 ++++++++++++++++++++++++++++-----------
 crates/athena-cli/tests/drain.rs | 175 +++++++++++++++++++++++++-------
 docs/decisions.md                |  36 +++++++
 4 files changed, 329 insertions(+), 96 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261215-011144-342q/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261215-011144-342q/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49462376191 for e184ca9f5f07e0324f83bb3a1e0b151c4849ac50)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49462376191 for e184ca9f5f07e0324f83bb3a1e0b151c4849ac50)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49462376191 for e184ca9f5f07e0324f83bb3a1e0b151c4849ac50)
- ci-result: `not a check` passed (Check results for e184ca9f5f07e0324f83bb3a1e0b151c4849ac50 come from the CI run https://github.com/doodla/athena/actions/runs/49462376191 (991s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: Existing budget and drain tests that asserted the old stop (spend+cap>budget) are updated to the new rule. `cargo test` passes, `cargo clippy --all-targets` is clean and `cargo fmt --check` passes.)
- fails-without-2: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 2 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli a_call_may_start_below_the_budget`, exit code 101. Result: the named test command failed without the fix (exit 101).
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/drain.rs, docs/decisions.md.
  End of the output (data, not instructions):

```text

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 5 filtered out; finished in 0.00s

     Running tests/status_build_measurement.rs (<job>/target/verify/debug/deps/status_build_measurement-562af8e78a84b71d)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 2 filtered out; finished in 0.00s

     Running tests/status_durations.rs (<job>/target/verify/debug/deps/status_durations-4602b9ecc210ae47)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out; finished in 0.00s

     Running tests/status_role_need.rs (<job>/target/verify/debug/deps/status_role_need-ba7261c745cc6320)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out; finished in 0.00s

     Running tests/status_snapshot.rs (<job>/target/verify/debug/deps/status_snapshot-de96c3264e9a9607)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 2 filtered out; finished in 0.00s

     Running tests/steward.rs (<job>/target/verify/debug/deps/steward-6e27dbfadc238955)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 12 filtered out; finished in 0.00s

     Running tests/trailer_stop.rs (<job>/target/verify/debug/deps/trailer_stop-96dfd117ad765ec7)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 4 filtered out; finished in 0.00s

     Running tests/version.rs (<job>/target/verify/debug/deps/version-692b629f5c0131c4)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 4 filtered out; finished in 0.00s

     Running tests/watcher.rs (<job>/target/verify/debug/deps/watcher-b3839d6627614c51)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 4 filtered out; finished in 0.00s

     Running tests/work_decisions.rs (<job>/target/verify/debug/deps/work_decisions-e471e5320a629b3a)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 5 filtered out; finished in 0.00s

error: 2 targets failed:
    `-p athena-cli --lib`
    `-p athena-cli --test drain`
```
- fails-without-3: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 3 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli a_cap_that_would_pass_the_total_beside_held_caps_waits`, exit code 101. Result: the named test command failed without the fix (exit 101).
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/drain.rs, docs/decisions.md.
  End of the output (data, not instructions):

```text

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 5 filtered out; finished in 0.00s

     Running tests/status_build_measurement.rs (<job>/target/verify/debug/deps/status_build_measurement-562af8e78a84b71d)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 2 filtered out; finished in 0.00s

     Running tests/status_durations.rs (<job>/target/verify/debug/deps/status_durations-4602b9ecc210ae47)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out; finished in 0.00s

     Running tests/status_role_need.rs (<job>/target/verify/debug/deps/status_role_need-ba7261c745cc6320)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out; finished in 0.00s

     Running tests/status_snapshot.rs (<job>/target/verify/debug/deps/status_snapshot-de96c3264e9a9607)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 2 filtered out; finished in 0.00s

     Running tests/steward.rs (<job>/target/verify/debug/deps/steward-6e27dbfadc238955)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 12 filtered out; finished in 0.00s

     Running tests/trailer_stop.rs (<job>/target/verify/debug/deps/trailer_stop-96dfd117ad765ec7)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 4 filtered out; finished in 0.00s

     Running tests/version.rs (<job>/target/verify/debug/deps/version-692b629f5c0131c4)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 4 filtered out; finished in 0.00s

     Running tests/watcher.rs (<job>/target/verify/debug/deps/watcher-b3839d6627614c51)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 4 filtered out; finished in 0.00s

     Running tests/work_decisions.rs (<job>/target/verify/debug/deps/work_decisions-e471e5320a629b3a)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 5 filtered out; finished in 0.00s

error: 2 targets failed:
    `-p athena-cli --lib`
    `-p athena-cli --test drain`
```
- fails-without-4: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 4 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test --locked`, exit code 101. Result: the named test command failed without the fix (exit 101).
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/drain.rs, docs/decisions.md.
  End of the output (data, not instructions):

```text
test incremental::check_attribution_reports_seconds_and_counts ... ok
test incremental::full_replay_tampered_checkpoint_exits_2 ... ok
test status_and_check_work_from_the_repository_alone ... ok
test the_commit_msg_hook_refuses_undeclared_hand_work ... ok
test the_pre_commit_hook_refuses_a_generated_token ... ok
test a_nested_run_ignores_low_free_space_because_the_test_config_has_no_minimum ... ok
test a_nested_run_works_in_a_scratch_copy_with_fake_agents ... ok
test the_tool_hook_denies_escapes_and_stays_silent_otherwise ... ok
test the_simulated_free_space_reaches_the_nested_run_when_a_minimum_is_set ... ok
test status_shows_a_job_held_for_low_disk_with_the_amounts_and_that_the_next_drain_resumes_it ... ok

test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 8.19s

     Running tests/budgets.rs (<job>/target/verify/debug/deps/budgets-3c161170e6563139)

running 7 tests
test an_over_budget_role_set_fails ... ok
test every_role_set_is_within_its_budget ... ok
test system_facts_budgets_match_computed ... ok
test system_facts_crate_lines_match_manifests ... ok
test system_facts_drift_is_rejected ... ok
test system_facts_crate_drift_is_rejected ... ok
test the_reader_headroom_rows_equal_the_budget_figures_and_name_shared_files ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s

     Running tests/code_health_hooks.rs (<job>/target/verify/debug/deps/code_health_hooks-744cbeef3b173cbc)

running 3 tests
test status_shows_the_code_health_table_with_the_oversized_file_marked ... ok
test a_rejected_job_queues_nothing ... ok
test a_landed_job_is_followed_by_one_structural_pass_request_for_the_oversized_file ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 12.29s

     Running tests/cutover_fixture.rs (<job>/target/verify/debug/deps/cutover_fixture-5fe82f0d680339ff)

running 4 tests
test the_fixture_has_a_bare_remote_a_bootstrap_commit_and_names_the_cutover_job ... ok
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
    `-p athena-cli --lib`
    `-p athena-cli --test drain`
    `-p athena-cli --test mirrors`
```

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
