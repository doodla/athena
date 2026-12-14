# Job 20261214-125330-zwk2: verify "Stop drain ending as budget spent after a refused reading"

## Request (verbatim)

> try again on 20261214-125119-0hjy

## Reading (accepted by the user)

Retry of job 20261214-125119-0hjy (dispatched, never verified, no findings, no candidate recorded), itself a retry of 20261213-132113-bdnq and 20261213-123530-7zzm: fix the drain so it ends as BudgetSpent only when spend plus the next call's cap really exceeds the budget, and a twice-refused reading holds no cap and does not end the run. Audience: Sri and drain operators reading the report.

Assumptions:
- Code survey: read crates/athena-cli/src/drain.rs (Stop::BudgetSpent at ~1071, budget checks near 2603, 2647, 2820, 3353; read-ahead held amount) and crates/athena-cli/tests/drain.rs (existing BudgetSpent tests at 1587, 1608, 7551, 9437, 10188). Entry point is the drain loop and drain_concurrent; the property is measured directly by report.stop, spent and the held amount in the real drain, not via a stand-in. No record or data file under crates/ is added.
- Job 20261214-125119-0hjy had no candidate and no findings, so nothing is kept or dropped from it; the work starts from base with the same scope and deliverables.
- Root cause assumed to be a held read-ahead cap that a refused reading never releases, or a budget check that counts it; the producer confirms in drain.rs.
- Environment: none; local cargo only, no CI, push or records reach.

## Acceptance criteria

1. [behavior] Run `cargo test -p athena-cli --test drain`: a new test builds a drain with a $100 budget, one item whose reading is refused twice, and a second item. It asserts stop is not Stop::BudgetSpent, spent stays far below the budget, the refused item is passed over, and the second item is read and run. The test fails on the base code.
2. [behavior] Run `cargo test -p athena-cli`: existing budget tests still pass, including read_ahead_must_fit_the_budget and tests expecting Stop::BudgetSpent when spend plus the next cap really exceeds the budget.
3. [behavior] Run `cargo test -p athena-cli`: a drain_concurrent test with read-ahead and two refused readings of one item under a large budget shows the held amount returning to zero and a later item still starting.
4. [content] The diff to crates/athena-cli/src/drain.rs removes the cause that ended the run as BudgetSpent after a refused reading; the doc comments on Stop::BudgetSpent and the 'budget spent' text in crates/athena-cli/src/main.rs and crates/athena-cli/src/display.rs, if reworded, match the behavior.
5. [content] CHANGELOG.md has an entry naming the drain's budget stop after a refused reading, citing 20261213-123530-7zzm and 20261213-132113-bdnq as retried jobs and 20261214-125119-0hjy as the previous attempt.
6. [behavior] Run `cargo clippy --all-targets` and `cargo fmt --check` as separate commands; Athena's recorded passing checks on the final tree count (D115).
7. [content] The change adds no reading or refusal rule: expected 0% of newly refused readings. Nothing changes under records/, docs/decisions.md, athena.toml, defaults.toml or workflows.

## Expected deliverables

- crates/athena-cli/src/drain.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- CHANGELOG.md (modify)
- crates/athena-cli/src/main.rs (modify)
- crates/athena-cli/src/display.rs (modify)

## Out of scope

- Adding or tightening any reading rule
- Changing how items that fail twice for other reasons are handled
- Editing records/ or docs/decisions.md entries
- Changing reader prompt files (no token headroom)
- Changes to athena.toml, defaults.toml or workflows
- crates/athena-core/src/reading.rs, crates/athena-core/src/reading/surveys.rs and crates/athena-core/src/status.rs
- Changing the cost caps themselves or counting a request's possible cost differently

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criteria check the drain's stop and spend with a test that fails on base.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: Tests, clippy and fmt criteria included.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: Fix the held cap cause, not one instance.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 2)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: New test in `mod parallel` of crates/athena-cli/tests/drain.rs, with a new `Priced` Steps stub. Caps are read 2.0, run 50.0 and rate 5.0, as athena.toml:44,47 and RealSteps::caps (drain.rs:4593-4599). Read costs 0.1, run 0.5 and rating 0.2. A read sleeps 100 ms and is logged as `read <item>`. The item `stale` is refused every time with `Read{job: Some, error: Some, runnable: false}`, the shape RealSteps::read gives a refused reading (drain.rs:4760-4766). The item `ok` is runnable and lands. The plan is `independent(&['stale','ok'])`, one group of two. It calls `drain::drain_concurrent(&stub, limits(100.0), &lines, 2)` with `lines = Lines::default()`. Run: `cargo test -p athena-cli --test drain a_refused_reading_beside_a_running_job_does_not_end_the_run_as_budget_spent`. Observes: The report ends with Stop::QueueEmpty, not BudgetSpent, with about $1.0 spent of $100 (asserted below $5). The log has `read stale` twice, `read ok` once, `start ok` once and no `start stale`. landed_jobs is ['ok']. The stale item has two 'not read' job lines. The UI has a line starting `plan       stale passed over:` that contains `skipped`. One worker waits for the other's 52 held, then both finish.
  Fails without the behavior: On base the second worker's start check (drain.rs:1650) sees 52 held + 52 > 100 and gives RunStep::Budget, then ItemEnd::Budget, then set_stop(BudgetSpent) (2815-2820). The assertion stop == QueueEmpty fails, `read ok` is never logged and the landed list is empty. The 100 ms reads keep the two holds overlapping on any scheduling.
  Test seam: Production entry `drain::drain_concurrent` (drain.rs:3121) with the real Budget, run_job, attempts and finish. The `Priced` stub is injected as the first argument, `&(dyn Steps + Sync)`; its caps, costs and refusals are data, and no budget logic is in it. `Lines` (tests/common/mod.rs:308) is the Ui. The Steps-impl pattern exists today (`Shared`, tests/drain.rs:9006); the `Priced` stub is added by plan step 10.
- Criterion 2: Run the whole crate: lib unit tests (drain.rs `tests`, `read_ahead_tests`, `landing_queue_tests`) and every integration file. I read each BudgetSpent assertion. Tests/drain.rs 1587, 1608, 7551 and 10188 use one worker (`drain::drain`, or drain_concurrent with bound 1 and read_ahead 0), so held is 0 and room equals fits. drain.rs 5484 and 5504 use `drain`. drain.rs 7227 (read_ahead_must_fit_the_budget) is a chain, one item per wave, and after a's job spent 0.4 + 1.5 > 1.5 with nothing in flight, which is Short. Only tests/drain.rs 9437 changes premise; its budget is edited to 1.7 (step 10). Run: `cargo test -p athena-cli`. Observes: All pass. At 9427 with 1.7, b waits while a holds, then 0.6 + 1.2 > 1.7 with nothing in flight gives BudgetSpent, peak 1, one job landed, spent 0.8. The new 2.0 variant ends QueueEmpty with both landed and 1.6 spent.
  Fails without the behavior: If the wait ended the run as BudgetSpent too late, or never, the tests that pin a real shortfall would fail: a_budget_too_small_for_the_next_call_stops_with_the_rest_still_queued (1578), a_rating_that_does_not_fit_the_budget_is_not_taken (1596), the_source_check_runs_only_when_its_whole_cap_fits (7541), a_re_check_that_does_not_fit_the_budget_is_not_run (10174), read_ahead_must_fit_the_budget (drain.rs 7221), the unit tests at 5484 and 5504, and the 1.7 test.
  Test seam: Existing production entries `drain::drain` and `drain::drain_concurrent` with the existing stubs (`Stub`, `Shared`, `Rebasing`, `World`). Nothing is added for this criterion.
- Criterion 3: New unit test in drain.rs `read_ahead_tests`, modelled on read_ahead_of_a_refused_reading_is_reported_as_when_it_starts (7127). The items are a, then b and c depending only on a, with `.refusing('b')`, window 1 and `.gate('a', &['read b'])`. World caps are read 0.5, run 1.0, rate 0.5 (6544-6549); read costs 0.1, run 0.3, rate 0. It runs for budget 20.0 (the brief's large budget) and 2.8. At 2.8 b is read ahead while a runs (0.1 + 1.0 held + 1.5 <= 2.8) and refused. c is read ahead too. In wave 2, after a's spend of 0.6, b needs 1.5 and c 1.0, so 3.1 > 2.8 and the second start must wait, though each fits alone (2.1). It builds `Drain::new(&world, &Quiet, caps, limits(budget))`, which is drain_concurrent's own construction (3127-3129). It runs `drain_with(&d, &world, false, |d, wave, later| d.run_parallel(wave, later, 2))` and then reads `d.st().budget`. The module is a direct child of `drain`, so the private `held` field is visible. Run: `cargo test -p athena-cli --lib drain::read_ahead_tests::a_refused_reading_made_ahead_gives_back_its_cap_and_the_later_item_waits_and_starts`. Observes: For both budgets: stop is QueueEmpty; held < 1e-9 after the drain, so the read-ahead's cap and the refused reading's cap are back to zero; the notes contain 'the reading made ahead of b was dropped'; `read b` is logged 3 times (once ahead, twice at its turn); `start c` is logged and report.landed == 2 (a and c); b is passed over as failed twice.
  Fails without the behavior: At 2.8 on base the second worker of wave 2 gets RunStep::Budget at drain.rs:1650, so stop is BudgetSpent, `start c` or b's re-read is missing and landed is 1. If a refused reading made ahead kept its read cap held (a missing release at 3046 or 3058), `held < 1e-9` fails at both budgets.
  Test seam: Production `drain_with` (drain.rs:3176) with `run_parallel` (2924), the real read-ahead pump (3015) and the real Budget. The `World` stub (6399) is injected as `&S`. `refusing()` (6475), `gate()` (6498) and `Drain::new` direct use (tests at 7610) exist today. The only new access is reading `d.st().budget.held`.
- Criterion 4: Read the diff. In drain.rs: `Budget::room` and `Room`; `Drain::reserve`; the start loop and the post-read reserve in run_job; the reserve calls in rate, the source check and recheck_after_rebase; the `crashed` flag; CrashOnDrop in take_until_done and read_ahead_pump; RunStep::Requested; and the reworded docs on Stop::BudgetSpent, Stop::meaning, the Concurrency bullet, the re-check bullet and rerun_cap. In main.rs: the line at 278 reworded to say the cap counts once the calls still running have ended. `git diff --stat` shows display.rs untouched, since display.rs:770-771 prints Stop::meaning(). Run: `git diff crates/athena-cli/src/drain.rs crates/athena-cli/src/main.rs`. Observes: The checks that ended the run on a sibling's held cap (1650, 1679, 2602, 2643, 1862) are gone and replaced by waits. The remaining Stop::BudgetSpent producers are finish for ItemEnd::Budget (2820), rate (2603), the source check (2647) and the restart branch (3353); all of them now mean spend plus the cap with nothing in flight that could change it. The three wordings (doc comment, meaning, help line) say the same.
- Criterion 5: Read the new bullet under `## [Unreleased]` / `### Fixed` (line 29). It names the drain's budget stop after a refused reading and cites 20261213-123530-7zzm and 20261213-132113-bdnq as the retried jobs and 20261214-125119-0hjy as the previous attempt. It states the root cause (the start check and four other reserve sites counted other workers' in-flight caps, and one failure ended the whole run; about $0.39 of $100 spent; athena.toml:205 and 44,47). It says the read-ahead hold leak the brief assumed was not found, and why. It lists the five reserve sites, the `crashed` guard, the edited test (9427, 2.0 to 1.7, with a 2.0 case added), the known cost (a waiting rating, source check or re-check holds the landing lock), and the test commands. No refusal rule is added (0% newly refused). Run: `git diff CHANGELOG.md`. Observes: The bullet is present with all three job ids.
- Criterion 6: On the final tree, run `cargo clippy --all-targets --locked -- -D warnings`, then as a separate command `cargo fmt --all --check`, the same commands as Athena's recorded checks (D115). Run: `cargo clippy --all-targets --locked -- -D warnings`. Observes: Both exit 0 with no output.
  Fails without the behavior: An unused import or variant, a needless borrow in a wait loop, a too-many-arguments or large-enum warning from the new RunStep or Room variants, or a test warning would fail clippy under -D warnings. Unformatted code would fail the separate fmt check.
  Test seam: Existing: the repository's cargo toolchain and Cargo.lock.
- Criterion 7: List the changed files. Run: `git diff --stat`. Observes: Only crates/athena-cli/src/drain.rs, crates/athena-cli/src/main.rs, crates/athena-cli/tests/drain.rs and CHANGELOG.md. Nothing under records/, docs/decisions.md, athena.toml, defaults.toml or workflows, and not athena-core's reading.rs, reading/surveys.rs or status.rs. The diff holds no change to `check_reading_*`, `set_aside_work` or Read.error handling, so no reading is newly refused: 0%. No refusal or matching rule is added or changed, so no refusal_corpus case applies and `cargo test -p athena-core --test refusal_corpus` is not a demonstration.

Planned files:

- crates/athena-cli/src/drain.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- CHANGELOG.md (modify)
- crates/athena-cli/src/main.rs (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within 5 points of the declared share, so the job is not held.

Declared share: 0% of newly refused readings (the job is held above the declared share plus 5 points).

## The change

Base c6c46447933d → candidate 7fa9f4ee48c2. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                     |   1 +
 crates/athena-cli/src/drain.rs   | 309 ++++++++++++++++++++++++++++++++++-----
 crates/athena-cli/src/main.rs    |   3 +-
 crates/athena-cli/tests/drain.rs | 263 ++++++++++++++++++++++++++++++++-
 4 files changed, 539 insertions(+), 37 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261214-125330-zwk2/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261214-125330-zwk2/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49321572554 for 7fa9f4ee48c2463a92b19ced1765a99d4ebb7ee2)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49321572554 for 7fa9f4ee48c2463a92b19ced1765a99d4ebb7ee2)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49321572554 for 7fa9f4ee48c2463a92b19ced1765a99d4ebb7ee2)
- ci-result: `not a check` passed (Check results for 7fa9f4ee48c2463a92b19ced1765a99d4ebb7ee2 come from the CI run https://github.com/doodla/athena/actions/runs/49321572554 (886s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: Run `cargo clippy --all-targets` and `cargo fmt --check` as separate commands; Athena's recorded passing checks on the final tree count (D115).)
- fails-without-1: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 1 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli --test drain a_refused_reading_beside_a_running_job_does_not_end_the_run_as_budget_spent`, exit code 101. Result: the named test command failed without the fix (exit 101).
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/drain.rs, crates/athena-cli/src/main.rs.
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
   Compiling athena-cap-change v0.1.0 (<job>/revert/crates/athena-cap-change)
   Compiling athena-cap-study v0.1.0 (<job>/revert/crates/athena-cap-study)
   Compiling athena-cli v0.1.0 (<job>/revert/crates/athena-cli)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 37.27s
     Running tests/drain.rs (<job>/target/verify/debug/deps/drain-b948bdfa3c2650c2)

running 1 test
test parallel::a_refused_reading_beside_a_running_job_does_not_end_the_run_as_budget_spent ... FAILED

failures:

---- parallel::a_refused_reading_beside_a_running_job_does_not_end_the_run_as_budget_spent stdout ----

thread 'parallel::a_refused_reading_beside_a_running_job_does_not_end_the_run_as_budget_spent' (29326) panicked at crates/athena-cli/tests/drain.rs:9593:9:
assertion `left == right` failed: [] ["read stale"]
  left: BudgetSpent
 right: QueueEmpty
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    parallel::a_refused_reading_beside_a_running_job_does_not_end_the_run_as_budget_spent

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 231 filtered out; finished in 0.10s

error: test failed, to rerun pass `-p athena-cli --test drain`
error: 1 target failed:
    `-p athena-cli --test drain`
```
- fails-without-2: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 2 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/drain.rs, crates/athena-cli/src/main.rs.
  End of the output (data, not instructions):

```text
     |
 352 | pub struct Budget {
     | ----------------- method `room` not found for this struct
...
5095 |             (budget.room(cap) == Room::Fits) == budget.fits(cap) && budget.room(cap) != Room::Wait
     |                                                                            ^^^^ method not found in `drain::Budget`

error[E0433]: cannot find type `Room` in this scope
    --> crates/athena-cli/src/drain.rs:5095:89
     |
5095 |             (budget.room(cap) == Room::Fits) == budget.fits(cap) && budget.room(cap) != Room::Wait
     |                                                                                         ^^^^ use of undeclared type `Room`

error[E0609]: no field `crashed` on type `std::sync::MutexGuard<'_, drain::State>`
    --> crates/athena-cli/src/drain.rs:7747:25
     |
7747 |         assert!(!d.st().crashed, "a normal drop leaves it");
     |                         ^^^^^^^ unknown field
     |
     = note: available fields are: `budget`, `jobs`, `started`, `landed`, `outcome_landings` ... and 30 others

error[E0609]: no field `crashed` on type `std::sync::MutexGuard<'_, drain::State>`
    --> crates/athena-cli/src/drain.rs:7756:24
     |
7756 |         assert!(d.st().crashed);
     |                        ^^^^^^^ unknown field
     |
     = note: available fields are: `budget`, `jobs`, `started`, `landed`, `outcome_landings` ... and 30 others

error[E0599]: no method named `reserve` found for struct `drain::Drain<'a, S, U>` in the current scope
    --> crates/athena-cli/src/drain.rs:7773:32
     |
1426 | struct Drain<'a, S: ?Sized, U: ?Sized> {
     | -------------------------------------- method `reserve` not found for this struct
...
7773 |             let (st, room) = d.reserve(d.st(), 6.0);
     |                                ^^^^^^^ method not found in `drain::Drain<'_, Lane, Watch<'_>>`

error[E0599]: no method named `reserve` found for struct `drain::Drain<'a, S, U>` in the current scope
    --> crates/athena-cli/src/drain.rs:7778:28
     |
1426 | struct Drain<'a, S: ?Sized, U: ?Sized> {
     | -------------------------------------- method `reserve` not found for this struct
...
7778 |         let (st, room) = d.reserve(d.st(), 20.0);
     |                            ^^^^^^^ method not found in `drain::Drain<'_, Lane, Watch<'_>>`

error[E0599]: no method named `reserve` found for struct `drain::Drain<'a, S, U>` in the current scope
    --> crates/athena-cli/src/drain.rs:7799:28
     |
1426 | struct Drain<'a, S: ?Sized, U: ?Sized> {
     | -------------------------------------- method `reserve` not found for this struct
...
7799 |         let (st, room) = d.reserve(d.st(), 6.0);
     |                            ^^^^^^^ method not found in `drain::Drain<'_, Lane, Watch<'_>>`

Some errors have detailed explanations: E0422, E0433, E0599, E0609.
For more information about an error, try `rustc --explain E0422`.
error: could not compile `athena-cli` (lib test) due to 20 previous errors
warning: build failed, waiting for other jobs to finish...
```
- fails-without-3: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 3 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli --lib drain::read_ahead_tests::a_refused_reading_made_ahead_gives_back_its_cap_and_the_later_item_waits_and_starts`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/drain.rs, crates/athena-cli/src/main.rs.
  End of the output (data, not instructions):

```text
    --> crates/athena-cli/src/drain.rs:5095:76
     |
 352 | pub struct Budget {
     | ----------------- method `room` not found for this struct
...
5095 |             (budget.room(cap) == Room::Fits) == budget.fits(cap) && budget.room(cap) != Room::Wait
     |                                                                            ^^^^ method not found in `drain::Budget`

error[E0433]: cannot find type `Room` in this scope
    --> crates/athena-cli/src/drain.rs:5095:89
     |
5095 |             (budget.room(cap) == Room::Fits) == budget.fits(cap) && budget.room(cap) != Room::Wait
     |                                                                                         ^^^^ use of undeclared type `Room`

error[E0609]: no field `crashed` on type `std::sync::MutexGuard<'_, drain::State>`
    --> crates/athena-cli/src/drain.rs:7747:25
     |
7747 |         assert!(!d.st().crashed, "a normal drop leaves it");
     |                         ^^^^^^^ unknown field
     |
     = note: available fields are: `budget`, `jobs`, `started`, `landed`, `outcome_landings` ... and 30 others

error[E0609]: no field `crashed` on type `std::sync::MutexGuard<'_, drain::State>`
    --> crates/athena-cli/src/drain.rs:7756:24
     |
7756 |         assert!(d.st().crashed);
     |                        ^^^^^^^ unknown field
     |
     = note: available fields are: `budget`, `jobs`, `started`, `landed`, `outcome_landings` ... and 30 others

error[E0599]: no method named `reserve` found for struct `drain::Drain<'a, S, U>` in the current scope
    --> crates/athena-cli/src/drain.rs:7773:32
     |
1426 | struct Drain<'a, S: ?Sized, U: ?Sized> {
     | -------------------------------------- method `reserve` not found for this struct
...
7773 |             let (st, room) = d.reserve(d.st(), 6.0);
     |                                ^^^^^^^ method not found in `drain::Drain<'_, Lane, Watch<'_>>`

error[E0599]: no method named `reserve` found for struct `drain::Drain<'a, S, U>` in the current scope
    --> crates/athena-cli/src/drain.rs:7778:28
     |
1426 | struct Drain<'a, S: ?Sized, U: ?Sized> {
     | -------------------------------------- method `reserve` not found for this struct
...
7778 |         let (st, room) = d.reserve(d.st(), 20.0);
     |                            ^^^^^^^ method not found in `drain::Drain<'_, Lane, Watch<'_>>`

error[E0599]: no method named `reserve` found for struct `drain::Drain<'a, S, U>` in the current scope
    --> crates/athena-cli/src/drain.rs:7799:28
     |
1426 | struct Drain<'a, S: ?Sized, U: ?Sized> {
     | -------------------------------------- method `reserve` not found for this struct
...
7799 |         let (st, room) = d.reserve(d.st(), 6.0);
     |                            ^^^^^^^ method not found in `drain::Drain<'_, Lane, Watch<'_>>`

Some errors have detailed explanations: E0422, E0433, E0599, E0609.
For more information about an error, try `rustc --explain E0422`.
error: could not compile `athena-cli` (lib test) due to 20 previous errors
```
- fails-without-6: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 6 (`cargo clippy --all-targets --locked -- -D warnings`). Result: not run: not a plain cargo test command.

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
