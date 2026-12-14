# Job 20261108-113154-n4ae: verify "Re-measure structural-pass files at read and dispatch; retire if clean"

## Request (verbatim)

> When a 'Structural pass: <path>' request is read or dispatched, re-measure the named file on the current snapshot with the code-health measure. Put the fresh production-line count, longest function and the limit breached into the reading and its acceptance criteria, replacing the numbers from when it was queued. If the file is no longer over any limit, retire the request with that reason instead of dispatching it. Acceptance: (1) a test queues a structural pass, grows the file past a second limit, and shows the reading's criteria name the new count and the limit that now applies; (2) a test shows a file back under its limits makes the request retire, not dispatch; (3) fmt, clippy and test pass.
> 
> Acceptance:
> - The change is made as described: Code-health structural-pass requests keep their queue-time line counts; files grow before dispatch and the split jobs are rejected or go stale
> - No unrelated behavior changes; the existing tests pass
> - fmt, clippy and test pass
> 
> Files: crates/athena-core/src/code_health.rs

## Reading (accepted by the user)

When a "Structural pass: <path>" request is read or dispatched, code health re-measures that file on the current snapshot. The fresh production-line count, longest function and breached limit replace the queue-time numbers in the reading and its criteria. If the file is under every limit, the request is retired with that reason and not dispatched. The audience is the Athena operator and verifier, who see accurate criteria instead of stale ones.

Assumptions:
- Code survey: read crates/athena-core/src/code_health.rs (STRUCTURAL_MARKER, measure_source, breaches, compute, structural_text, structural_pass_open, code_health_check) and crates/athena-core/src/run/mod.rs (dispatch). Existing structural_text renders the numbers at queue time from FileHealth. compute re-measures all files at a head and git snapshot. No record or data file is added, so the records allow-list and AnyRecord are untouched. The property is measured directly by compute or measure_source on the current head.
- Which hook point to use is uncertain: the request says 'read or dispatched', and I read only the top of run/mod.rs dispatch and not the reading path in reading.rs. I assume the new logic lives in code_health.rs as a pure function over (request text, Git, head, records, now), and run/mod.rs calls it before the reader brief and before dispatch.
- Retiring a request reuses the existing close/abandon outcome mechanism, so no new record type is added. I did not locate the exact close function; the producer must find it.
- This is not a new refusal rule on readings. It retires stale requests. No replay-refusal percentage applies.
- Requests whose path is not measured, or that cannot be measured, are left as queued and dispatch as before. The request's numbers are not trusted when the file is still over a limit.
- Field meaning: no reused field or config key. The thresholds come from existing MAX_FILE_LINES, BUSY_FILE_LINES and MAX_FN_LINES constants.
- Consumers: none found, since no config is changed.

## Acceptance criteria

1. [content] crates/athena-core/src/code_health.rs adds a public function that takes a structural-pass request (first line starting with STRUCTURAL_MARKER) and the current git snapshot. It re-measures the named path with measure_source and breaches, and returns either a refreshed request text built by structural_text or a retirement carrying a reason. Check by reading the diff.
2. [content] The refreshed text carries the fresh line count, longest function name and length, and the limit actually breached now. It does not reuse the queue-time numbers. Check in the diff that it is built from a fresh FileHealth, not parsed from the old request.
3. [behavior] A new unit test in code_health.rs queues a structural pass for a file over one limit, then grows the file past a second limit (for example a long line count and a long function) and commits it. It asserts the refreshed criteria name the new line count and the newly applicable limit and do not contain the old count. Run: cargo test -p athena-core code_health.
4. [behavior] A new unit test shows a queued structural pass whose file has been reduced under all limits is retired and not dispatched. The retirement reason names the file as no longer over any limit, and a closed outcome or retire result is produced. Run: cargo test -p athena-core code_health.
5. [content] The read/dispatch path in crates/athena-core/src/run/mod.rs, and the reading path if needed, calls the new function for requests with the Structural pass marker. Other requests are untouched. Check by reading the diff and Grep for the call site.
6. [behavior] No unrelated behavior changes. Existing structural-pass tests such as structural_text_lists_acceptance_naming_the_breached_limits and the steward and cli code_health_hooks tests still pass. Run: cargo test.
7. [behavior] fmt, clippy and test pass. Run: cargo fmt --check, cargo clippy, cargo test.
8. [content] CHANGELOG.md records the change, as the changelog default requires.

## Expected deliverables

- crates/athena-core/src/code_health.rs (modify)
- crates/athena-core/src/run/mod.rs (modify)
- CHANGELOG.md (modify)
- crates/athena-core/src/reading.rs (modify)
- crates/athena-core/src/run/tests.rs (modify)

## Out of scope

- Changing the code-health thresholds or what counts as a measured file
- Changing how design-review requests are queued
- Editing records/ or docs/decisions.md entries

## User defaults that apply

- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: New unit tests for the refresh and retire paths, plus fmt, clippy and test criteria.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: Criteria run the real tests that exercise a growing file and a shrunk file.
- mechanism: Rules that matter are enforced by mechanism, or explicitly marked prose-only. Here: The re-measure is enforced in the dispatch path, not in prose.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 2)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: Read the diff for the new public items: `Remeasured`, `Fresh`, `remeasure_structural(git, head, records, request_text, now)`, `apply_fresh_criteria`, `retired_reason`, `StructuralRetired`. Then run `cargo test -p athena-core remeasure` to see the function return `Over`, `Clean` and `NotApplicable`. Run: `git diff -- crates/athena-core/src/code_health.rs`. Observes: A pub function takes the request text and the git snapshot (`&Git`, `head`, `&Records`, `now`). It returns `NotApplicable`, `Over(Fresh)` with text from `structural_text` and criteria from `limit_criteria`, or `Clean(reason)` naming the file. The fresh text for a grown file is built by `structural_text`, and `go` turns a `Clean` into a retirement.
- Criterion 2: Read the diff. `remeasure_structural` takes the path from the first line only, reads the blob with `show_file(head, path)`, runs `measure_source` and `breaches`, and builds the `FileHealth` through `file_health`. `Fresh.text` is `structural_text(&health)` and `Fresh.criteria` is `limit_criteria(&health)`. No number is parsed from the request. The test `remeasure_grown_file_names_the_new_count_and_both_limits_not_the_old_count` backs this: the old text holds '2001 production lines' and the fresh text and criteria do not. Run: `git diff -- crates/athena-core/src/code_health.rs`. Observes: The count, the longest function name and length and the breached limits all come from the fresh `FileHealth`. The test asserts the new numbers appear and the queue-time count does not.
- Criterion 3: This filter runs two layers.
(a) code_health.rs unit tests `remeasure_grown_file_names_the_new_count_and_both_limits_not_the_old_count` and `apply_fresh_criteria_replaces_only_the_limit_criteria`. `set_up()` makes a real repo. `land` commits a 2001-line `crates/x/src/big.rs` (`big_file()`; limit: file length). `athena.code_health_check(now)` queues the pass (the old request text holds '2001 production lines, over the limit of 2000'). `land` commits a grown file, `filler(2100)` plus `function("sprawl", 250)`: 2352 production lines (2100 + 250 + 2) and a 252-line function, so the function limit now applies too. `remeasure_structural(&athena.git, &head, &records, &old_text, now)` returns `Over(fresh)`. Assert `fresh.text` and `fresh.criteria` hold '2352 production lines, over the limit of 2000' and 'function sprawl is 252 lines, over the limit of 200' and do not hold '2001'. `apply_fresh_criteria` on a Vec holding a stale prefixed criterion and an unrelated one removes only the stale one and puts the fresh ones first.
(b) run/tests.rs `structural_pass_remeasure_reading_carries_fresh_numbers`: the same repo steps over `repo_with_planning(1)`, then `athena.go(job, AcceptedBy::User, &Quiet)` on the queued pass. It returns `GoResult::Reread`.
(c) `structural_pass_remeasure_dispatch_rereads_a_stale_reading_and_briefs_every_role_with_fresh_text`: `go(User)` reads the pass (Proposed, 2001 lines), the file grows, `go(Flag)` rereads (`readings.len() == 2`) and dispatches. Run: `cargo test -p athena-core remeasure`. Observes: (a) The fresh text and criteria name the new count and both limits that apply and omit the old count. (b) The reading's `acceptance_criteria` contain the two fresh criterion texts and no '2001 production lines'; the Reader prompt recorded in `Calls` holds '2352 production lines'; the stored Request record still holds the queue-time text. (c) The recorded Reader, Planner, Critic, Producer and Verifier prompts each hold '2352 production lines'; the Planner, Critic, Producer and Verifier prompts hold no '2001 production lines' (the second Reader prompt carries the earlier reading as history, so it is excluded from the absence check). The test asserts the prompts and `readings.len()`, not the job's final verdict, because the base fake producer reports only one criterion.
  Fails without the behavior: Without the re-measure, the reader prompt and the reading keep the queue-time '2001 production lines, over the limit of 2000', so the assertions for '2352 production lines', 'function sprawl is 252 lines' and the absence of '2001' fail. Without the dispatch stale check `readings.len()` stays 1 and the producer, planner and verifier prompts hold the old count.
  Test seam: Entry points: `code_health::remeasure_structural` and `apply_fresh_criteria` (added by plan steps 2-4) and `Athena::go` (run/mod.rs:417) -> `read_queued` -> `first_reading` -> `read_for` -> `read_once` -> `fresh_structural` (step 6), and `go` -> `dispatch` -> stale check (step 7). Fixtures that exist: code_health.rs `set_up` (1073), `land` (1027), `big_file` (1054) and `athena.code_health_check` (756); step 1 makes `function` and `filler` (828, 837) `pub(crate)`. In run/tests.rs: `repo_with_planning` (294), `athena_with` (192), `planning_script`, `good_plan`, `accepting_critique` and the `Calls` recorder (1287-1347), injected as the `script` argument of `athena_with`. `Calls` already records every role's prompt (1323-1327), so no new double is needed. The structural-pass flow tests are added in step 11. Nothing in the logic under test is inside a double; the fake agents only answer.
- Criterion 4: This filter runs `go_retires_a_clean_structural_pass_and_never_reads_it`, `retired_reason_matches_only_a_pass_retired_by_code_health` and `structural_pass_remeasure_retires_a_proposed_pass_after_shrinking`.
(a) code_health.rs: `set_up()`; a hand commit with no trailers (an intervention-shaped commit); `land` a 2001-line big.rs; `code_health_check` queues the pass; `land` a small file (`function("big", 3)`) over it. Call `athena.go(job, AcceptedBy::Flag, &Quiet)` on the athena with no capability. Assert `Err` downcasting to `StructuralRetired` whose reason holds 'crates/x/src/big.rs' and 'no longer over any limit'. Reload Records: the job is `Closed(Dropped)`, `outcome.reason` starts `closed: retired by code health: `, `job.invocations` is empty, `open_structural_passes` is empty, `retired_reason(job)` gives the reason, and `landings(&git, &head).len()` equals the number of `land` calls (the retire commit is not a landing). A second `go` bails 'already closed (dropped)'.
(b) run/tests.rs: read the pass first (`go(User)` gives Reread, state Proposed), shrink the file, then `go(Flag)`. Assert the same retirement, `readings.len() == 1`, and that `Calls` holds no Planner, Producer or Verifier prompt.
(c) For the drain, also run `cargo test -p athena-cli a_retired_structural_pass`: the test `a_retired_structural_pass_is_passed_over_once_not_failed_twice` drives `drain(&steps, limits(5.0), &Quiet)` with a fake `Steps` named `Retiring` (modelled on `Refused`, drain.rs tests 5273-5387). Its `read` returns `Read{job: None, error: Some("job j1 retired: ...")}` and counts calls; its `retired` answers after the first read. Run: `cargo test -p athena-core retire`. Observes: A file back under every limit is closed with a reason naming it and is never read again or dispatched, whether it was still Queued or already Proposed. The drain makes one read, no second attempt, no 'failed twice' note, and a note 'item j1 is retired: ...'.
  Fails without the behavior: Without the retire hook, `go` on the queued pass reads and dispatches it (a Reader invocation is made and there is no `dropped` outcome), so the downcast to `StructuralRetired`, the `Closed(Dropped)` state and the empty `invocations` assertions fail. Without `ItemEnd::Retired`, the drain test sees two reads and the 'failed twice' report.
  Test seam: Entry points: `Athena::go` (run/mod.rs:417) -> `go_job` -> `retire_clean_structural_pass` (step 5) -> `close_with` (manage.rs:82, exists). Fixtures that exist: code_health.rs `athena_over` (977, real athena.toml and defaults.toml at head, no capability, since the retire happens before any reader), `set_up`, `land`, `big_file`, `Quiet`; run/tests.rs `repo_with_planning`, `athena_with`, `planning_script` + `Calls`. Drain: `Drain` run through `drain(&steps, limits(5.0), &Quiet)` exists; the `Retiring` fake `Steps` and the `Steps::retired` default method, `ItemEnd::Retired`, `attempts` check and `finish` arm are added by step 9. The fake sits at the `Steps` trait boundary; the item loop under test (`attempts`, `finish`) is real. The real `Steps::retired` implementation is a thin call to `retired_reason`, which the code_health test covers on real records after a real `go`.
- Criterion 5: Read the diff and Grep for `remeasure_structural`, `fresh_structural` and `retire_clean_structural_pass`. Expected call sites: `go_job` (mod.rs, one call after `records.resolve`); `dispatch` (stale check, `refreshed_job` shadow, the moved `redactor` line); `read_once` (reading.rs, the helper call and one `apply_fresh_criteria` line). Each is guarded by the `Structural pass: ` marker inside `remeasure_structural`, which returns `NotApplicable` for every other request, so other requests take the old path. The same diff shows run/pin.rs is not edited. Run: `git diff -- crates/athena-core/src/run/mod.rs crates/athena-core/src/reading.rs crates/athena-cli/src/drain.rs`. Observes: The read and dispatch paths call the new function for structural requests only, and the drain change is the 'retired' end only.
- Criterion 6: Run the whole suite with the existing tests unchanged. Included: `structural_text_lists_acceptance_naming_the_breached_limits` (code_health.rs:1325) and `structural_pass_queues_one_request_citing_the_numbers_and_none_on_a_rerun` (1236), which assert the exact bullets; `code_health_counts_lines_functions_weekly_landings_and_citations` (1081); the run/tests.rs go-based flow tests (for example 643, 935, 1122); the config-change reread tests in run_pin_tests.rs (2309-2328); the drain tests, including `a_second_refusal_in_one_drain_ends_the_item_set_aside_not_skipped`; and the cli `code_health_hooks` and `steward` tests. Also run `cargo test -p athena-core --test refusal_corpus` (not run by the planner, so no result is cited) to see that the reading gate is unchanged: `refusing_check` is not edited. Run: `cargo test --locked`. Observes: All tests pass. Non-structural requests read, plan and dispatch as before, because the first line check returns `NotApplicable`. `compute` output and `structural_text` bullets are identical.
  Fails without the behavior: A regression in `compute`, `structural_text`, `go_job`, the read path or the drain item loop fails the named existing tests.
  Test seam: Existing production entry points `Athena::go`, `compute`, `structural_text`, `refusing_check` and `drain`, with their existing fixtures. Nothing is added for this criterion.
- Criterion 7: Run the three Athena checks in turn: `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`. New items carry doc comments where a neighbor has one, and `retired` has a default so no `Steps` implementer needs an edit. Run: `cargo clippy --all-targets --locked -- -D warnings`. Observes: All three exit 0.
  Fails without the behavior: A formatting, lint or test failure anywhere in the workspace, for example an unused import or a missing match arm for `ItemEnd::Retired`.
  Test seam: The cargo commands themselves.
- Criterion 8: Read the diff. A new bullet under `## [Unreleased]` -> `### Changed` (CHANGELOG.md:8-10) says that a structural-pass request is measured again when it is read and when it is dispatched, so its reading and criteria carry the current count, longest function and breached limit; that a file back under every limit is retired as `dropped` with that reason and is not dispatched; that a stale accepted reading is read again at dispatch (its commit subject still names the configuration); that the drain reports a retirement once as retired; and that the stored request is unchanged. Run: `git diff -- CHANGELOG.md`. Observes: The changelog bullet exists and matches the behavior.

Planned files:

- crates/athena-core/src/code_health.rs (modify)
- crates/athena-core/src/reading.rs (modify)
- crates/athena-core/src/run/mod.rs (modify)
- crates/athena-core/src/run/tests.rs (modify)
- crates/athena-cli/src/drain.rs (modify)
- CHANGELOG.md (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base 4adef22d6f83 → candidate 2855117bd294. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                          |   1 +
 crates/athena-cli/src/drain.rs        | 141 ++++++++
 crates/athena-core/src/code_health.rs | 597 ++++++++++++++++++++++++++++++++--
 crates/athena-core/src/reading.rs     |   6 +-
 crates/athena-core/src/run/mod.rs     |  24 +-
 crates/athena-core/src/run/tests.rs   | 246 ++++++++++++++
 6 files changed, 980 insertions(+), 35 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261108-113154-n4ae/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261108-113154-n4ae/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49365085467 for 2855117bd29480eed49b1001b88037ecf304397a)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49365085467 for 2855117bd29480eed49b1001b88037ecf304397a)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49365085467 for 2855117bd29480eed49b1001b88037ecf304397a)
- ci-result: `not a check` passed (Check results for 2855117bd29480eed49b1001b88037ecf304397a come from the CI run https://github.com/doodla/athena/actions/runs/49365085467 (771s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: No unrelated behavior changes. Existing structural-pass tests such as structural_text_lists_acceptance_naming_the_breached_limits and the steward and cli code_health_hooks tests still pass. Run: cargo test.; fmt, clippy and test pass. Run: cargo fmt --check, cargo clippy, cargo test.)
- fails-without-3: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 3 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-core remeasure`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/drain.rs, crates/athena-core/src/code_health.rs, crates/athena-core/src/reading.rs, crates/athena-core/src/run/mod.rs.
  End of the output (data, not instructions):

```text
     |                                      ^^^^^^^^^^^^^ use of undeclared type `CriterionKind`

error[E0433]: cannot find type `Remeasured` in this scope
    --> crates/athena-core/src/code_health.rs:1499:17
     |
1499 |                 Remeasured::NotApplicable,
     |                 ^^^^^^^^^^ use of undeclared type `Remeasured`

error[E0433]: cannot find type `Remeasured` in this scope
    --> crates/athena-core/src/code_health.rs:1513:13
     |
1513 |             Remeasured::NotApplicable
     |             ^^^^^^^^^^ use of undeclared type `Remeasured`

error[E0425]: cannot find function `retired_reason` in this scope
    --> crates/athena-core/src/code_health.rs:1571:13
     |
1571 |             retired_reason(closed).as_deref(),
     |             ^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `retired_reason` in this scope
    --> crates/athena-core/src/code_health.rs:1627:20
     |
1627 |         assert_eq!(retired_reason(load().jobs.get(job.as_str()).unwrap()), None);
     |                    ^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `retired_reason` in this scope
    --> crates/athena-core/src/code_health.rs:1635:20
     |
1635 |         assert_eq!(retired_reason(closed), None);
     |                    ^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `retired_reason` in this scope
    --> crates/athena-core/src/code_health.rs:1647:13
     |
1647 |             retired_reason(records.jobs.get(other.as_str()).unwrap()),
     |             ^^^^^^^^^^^^^^ not found in this scope

error[E0433]: cannot find type `Remeasured` in this scope
    --> crates/athena-core/src/code_health.rs:1400:13
     |
1400 |         let Remeasured::Over(fresh) = remeasure(&athena, &old, now) else {
     |             ^^^^^^^^^^ use of undeclared type `Remeasured`

error[E0433]: cannot find type `Remeasured` in this scope
    --> crates/athena-core/src/code_health.rs:1433:13
     |
1433 |         let Remeasured::Over(fresh) = remeasure(&athena, &old, now) else {
     |             ^^^^^^^^^^ use of undeclared type `Remeasured`

error[E0433]: cannot find type `Remeasured` in this scope
    --> crates/athena-core/src/code_health.rs:1471:13
     |
1471 |         let Remeasured::Clean(reason) = remeasure(&athena, &old, now) else {
     |             ^^^^^^^^^^ use of undeclared type `Remeasured`

Some errors have detailed explanations: E0422, E0425, E0433.
For more information about an error, try `rustc --explain E0422`.
error: could not compile `athena-core` (lib test) due to 23 previous errors
warning: build failed, waiting for other jobs to finish...
```
- fails-without-4: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 4 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-core retire`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/drain.rs, crates/athena-core/src/code_health.rs, crates/athena-core/src/reading.rs, crates/athena-core/src/run/mod.rs.
  End of the output (data, not instructions):

```text
1455 |         assert_eq!(criteria[2].kind, CriterionKind::Behavior);
     |                                      ^^^^^^^^^^^^^ use of undeclared type `CriterionKind`

error[E0433]: cannot find type `Remeasured` in this scope
    --> crates/athena-core/src/code_health.rs:1499:17
     |
1499 |                 Remeasured::NotApplicable,
     |                 ^^^^^^^^^^ use of undeclared type `Remeasured`

error[E0433]: cannot find type `Remeasured` in this scope
    --> crates/athena-core/src/code_health.rs:1513:13
     |
1513 |             Remeasured::NotApplicable
     |             ^^^^^^^^^^ use of undeclared type `Remeasured`

error[E0425]: cannot find function `retired_reason` in this scope
    --> crates/athena-core/src/code_health.rs:1571:13
     |
1571 |             retired_reason(closed).as_deref(),
     |             ^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `retired_reason` in this scope
    --> crates/athena-core/src/code_health.rs:1627:20
     |
1627 |         assert_eq!(retired_reason(load().jobs.get(job.as_str()).unwrap()), None);
     |                    ^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `retired_reason` in this scope
    --> crates/athena-core/src/code_health.rs:1635:20
     |
1635 |         assert_eq!(retired_reason(closed), None);
     |                    ^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `retired_reason` in this scope
    --> crates/athena-core/src/code_health.rs:1647:13
     |
1647 |             retired_reason(records.jobs.get(other.as_str()).unwrap()),
     |             ^^^^^^^^^^^^^^ not found in this scope

error[E0433]: cannot find type `Remeasured` in this scope
    --> crates/athena-core/src/code_health.rs:1400:13
     |
1400 |         let Remeasured::Over(fresh) = remeasure(&athena, &old, now) else {
     |             ^^^^^^^^^^ use of undeclared type `Remeasured`

error[E0433]: cannot find type `Remeasured` in this scope
    --> crates/athena-core/src/code_health.rs:1433:13
     |
1433 |         let Remeasured::Over(fresh) = remeasure(&athena, &old, now) else {
     |             ^^^^^^^^^^ use of undeclared type `Remeasured`

error[E0433]: cannot find type `Remeasured` in this scope
    --> crates/athena-core/src/code_health.rs:1471:13
     |
1471 |         let Remeasured::Clean(reason) = remeasure(&athena, &old, now) else {
     |             ^^^^^^^^^^ use of undeclared type `Remeasured`

Some errors have detailed explanations: E0422, E0425, E0433.
For more information about an error, try `rustc --explain E0422`.
error: could not compile `athena-core` (lib test) due to 23 previous errors
```
- fails-without-6: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 6 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test --locked`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/drain.rs, crates/athena-core/src/code_health.rs, crates/athena-core/src/reading.rs, crates/athena-core/src/run/mod.rs.
  End of the output (data, not instructions):

```text
    --> crates/athena-core/src/code_health.rs:1499:17
     |
1499 |                 Remeasured::NotApplicable,
     |                 ^^^^^^^^^^ use of undeclared type `Remeasured`

error[E0433]: cannot find type `Remeasured` in this scope
    --> crates/athena-core/src/code_health.rs:1513:13
     |
1513 |             Remeasured::NotApplicable
     |             ^^^^^^^^^^ use of undeclared type `Remeasured`

error[E0425]: cannot find function `retired_reason` in this scope
    --> crates/athena-core/src/code_health.rs:1571:13
     |
1571 |             retired_reason(closed).as_deref(),
     |             ^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `retired_reason` in this scope
    --> crates/athena-core/src/code_health.rs:1627:20
     |
1627 |         assert_eq!(retired_reason(load().jobs.get(job.as_str()).unwrap()), None);
     |                    ^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `retired_reason` in this scope
    --> crates/athena-core/src/code_health.rs:1635:20
     |
1635 |         assert_eq!(retired_reason(closed), None);
     |                    ^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `retired_reason` in this scope
    --> crates/athena-core/src/code_health.rs:1647:13
     |
1647 |             retired_reason(records.jobs.get(other.as_str()).unwrap()),
     |             ^^^^^^^^^^^^^^ not found in this scope

   Compiling athena-cap-change v0.1.0 (<job>/revert/crates/athena-cap-change)
   Compiling athena-cap-study v0.1.0 (<job>/revert/crates/athena-cap-study)
   Compiling athena-cli v0.1.0 (<job>/revert/crates/athena-cli)
error[E0433]: cannot find type `Remeasured` in this scope
    --> crates/athena-core/src/code_health.rs:1400:13
     |
1400 |         let Remeasured::Over(fresh) = remeasure(&athena, &old, now) else {
     |             ^^^^^^^^^^ use of undeclared type `Remeasured`

error[E0433]: cannot find type `Remeasured` in this scope
    --> crates/athena-core/src/code_health.rs:1433:13
     |
1433 |         let Remeasured::Over(fresh) = remeasure(&athena, &old, now) else {
     |             ^^^^^^^^^^ use of undeclared type `Remeasured`

error[E0433]: cannot find type `Remeasured` in this scope
    --> crates/athena-core/src/code_health.rs:1471:13
     |
1471 |         let Remeasured::Clean(reason) = remeasure(&athena, &old, now) else {
     |             ^^^^^^^^^^ use of undeclared type `Remeasured`

Some errors have detailed explanations: E0422, E0425, E0433.
For more information about an error, try `rustc --explain E0422`.
error: could not compile `athena-core` (lib test) due to 23 previous errors
warning: build failed, waiting for other jobs to finish...
```
- fails-without-7: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 7 (`cargo clippy --all-targets --locked -- -D warnings`). Result: not run: not a plain cargo test command.

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
