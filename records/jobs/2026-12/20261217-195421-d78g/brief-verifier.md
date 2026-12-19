# Job 20261217-195421-d78g: verify "Make the drain pick up a newly added urgent item at the next job"

## Request (verbatim)

> Priority: high
> 
> Fix the root cause of a repeated failure: The drain was built as a plain oldest-first consumer. Queue items carry no priority and the drain ha
> 
> The same cause has produced failures in more than one job. Find the cause where it originates and fix it there, so the whole class is prevented; do not work around one instance.
> 
> First ask what information the failing stage lacked, and change the code so that information is given to it: in its brief, in the system facts it is shown, or in the inputs its reader receives. Prefer this over any rule that refuses work.
> 
> A refusal rule is allowed only when giving the stage that information cannot prevent the failure. A request that adds one must state the expected share of past accepted readings the rule would refuse.
> 
> Failure class: queue-has-no-priority-or-graceful-stop (20261016-035328-4qr3)
> Cause: The drain was built as a plain oldest-first consumer. Queue items carry no priority and the drain has no control channel to stop after the current job or to reorder pending items. The only lever an the person running Athena has over a running drain is killi...
> Seen 2 time(s) in 2 jobs. The introspections that record it:
> Introspection 20261016-035314-g07e (job 20261010-154002-g61b); prevention it proposed: Add a priority field to queue items, with the drain picking the highest priority first and the oldest within a priority. Re-read the queue between jobs so a newly added urgent item is picked up at the next job boundary. Add a graceful stop ...
> Introspection 20261217-195406-v6fe (job 20261215-091445-50y0); prevention it proposed: Make the drain re-read the plan before it starts each job, so a new urgent item is picked next. Also add a graceful stop or restart that waits for the running job to finish. Either change would remove the need for a manual restart when prio...
> 
> Acceptance:
> - The root cause is named in the change description and fixed where it originates, not at one instance
> - A test fails without the change and passes with it, for the cause and not only for one job
> - fmt, clippy and test pass
> 
> Files: crates/

## Reading (accepted by the user)

The queue-has-no-priority-or-graceful-stop class (introspections 20261016-035314-g07e, 20261217-195406-v6fe; jobs 20261010-154002-g61b, 20261215-091445-50y0) is read as: the drain gave the operator no way to reorder or stop it without a kill. The code already has priority tiers, a per-wave re-read of the queue and a stop file. So I read the work as closing the remaining gap. The gap I assume is that a reading made ahead for a lower-priority item can still be dispatched ahead of a newly arrived urgent item. The fix goes in crates/athena-cli/src/drain.rs, with a regression test.

Assumptions:
- Goal and audience: the person running Athena, who wants to add an urgent item or stop a running drain without killing it.
- Code survey: I read crates/athena-cli/src/drain.rs. Its entry point is run_pass (about line 3640). It reads steps.queue(), then d.prepare builds the plan, and the loop (about lines 3729-3773) re-reads the queue and re-plans after each wave. Steps::stop_requested and the stop file already stop at a job boundary. Steps::plan_ahead and pick_ahead (about line 3429) read ahead. I did not find the read-ahead path that drops a stale read-ahead when the re-planned order changes; that is the suspected gap. The tests are in crates/athena-cli/tests/drain.rs and the tests module inside drain.rs, which use fake Steps.
- Existing code: crates/athena-cli/src/drain.rs, crates/athena-core/src/plan.rs and crates/athena-cli/tests/drain.rs. The change extends their ordering and read-ahead logic and adds no new queue field.
- Root cause named in the change: the drain's read-ahead and wave dispatch were fixed from the first plan, so a later urgent item had no way to override them. The fix gives the dispatch step the re-planned order.
- No refusal rule is added. The fix gives the stage the information it lacked.
- No record or data file is added, so the records validation allow-list is unaffected.
- Field meaning: no existing field is reused; no new queue field is added.

## Acceptance criteria

1. [content] The change description in the CHANGELOG.md entry names the root cause (the drain used an order or read-ahead fixed before a newly added urgent item arrived) and the code location where it is fixed in crates/athena-cli/src/drain.rs.
2. [behavior] A new test in crates/athena-cli/src/drain.rs or crates/athena-cli/tests/drain.rs runs the drain loop end to end with fake Steps. An urgent item appears in the queue while an older normal item has already been read ahead. The test asserts the urgent item is dispatched next and the stale read-ahead is not used. It fails on the base tree and passes with the change. Run `cargo test -p athena-cli` and name the test.
3. [behavior] A test for the same cause with a second shape (a stop requested while a read-ahead is pending) shows that no new job starts after the current one and that the item stays queued. Run `cargo test -p athena-cli`.
4. [behavior] cargo fmt --check passes.
5. [behavior] cargo clippy passes with no warnings.
6. [behavior] cargo test passes.
7. [content] CHANGELOG.md has an entry for the job and no other governance file is changed.

## Expected deliverables

- crates/athena-cli/src/drain.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- CHANGELOG.md (modify)
- crates/athena-core/src/plan.rs (modify)

## Out of scope

- Job 20261010-154002-g61b: its candidate changed nothing, so its crates/athena-core/src/run.rs, crates/athena-core/src/store.rs and docs/design/reviews/athena-v0-acceptance-1.md edits are dropped. The m7 retry request was closed as stale and is not redone.
- Job 20261215-091445-50y0: its candidate files CHANGELOG.md, docs/decisions.md, docs/design/hades.md, docs/design/hestia.md and docs/spec.toml are dropped. The Hades design work is not part of this change, and so are its D203 and decision-links findings. CHANGELOG.md is touched only by this job's own entry.
- Adding the Hades role.
- Any refusal rule, so there is no refused-reading share to state.
- Changes to athena.toml, defaults.toml or workflows.
- Rewriting the queue storage format.

## User defaults that apply

- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: Regression tests plus fmt, clippy and test criteria.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The cause is named in the CHANGELOG entry and fixed in the drain's ordering path.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: The criteria run the drain loop through fake Steps.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 1)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: Read the diff of CHANGELOG.md and of drain.rs. The entry is under `[Unreleased]` / `### Fixed`, before the first existing entry at CHANGELOG.md:57. It must name the root cause (the drain re-read the queue and re-planned only after a whole group, so an urgent item added during a group waited for it, and a reading made ahead never decides dispatch order), the place of the fix (`drain_with` and `wave_size` in crates/athena-cli/src/drain.rs), the barrier trade-off, the test names, and that no refusal rule is added. Run: `git diff -- CHANGELOG.md`. Observes: One new entry for this job that names the cause, the location, the trade-off and the tests; no other CHANGELOG line changes.
- Criterion 2: New test in the drain.rs tests module. Fixture: `World::new(1, ...)` with n1 `src/n1.rs`, n2 `src/n2.rs`, n3 `src/shared/n3.rs`, n4 `src/shared/n4.rs` (normal, disjoint, so the first plan is one group of four). `.gate("n1", &["read n3"])` holds n1 until n3's reading is made ahead. `.arriving("start n1", "u", &["src/shared/"], Priority::Urgent)` makes u appear in `queue()` once 'start n1' is logged. Run `drain_concurrent(&world, limits(20.0), &Quiet, 2)`. Assert: stop is QueueEmpty; `started()[..2]` sorted is [n1, n2]; `started()[2] == "u"`; `started()[3..]` sorted is [n3, n4]; `at("read n3") < at("end n1")` (the reading was made ahead under the old plan); `count("read X") == 1` for n1, n2, n3, n4 and u (n3's reading is used at its own turn, not discarded or used for u); five items landed. Run: `cargo test -p athena-cli --lib an_urgent_item_added_while_a_wave_runs_starts_before_the_rest_of_its_group`. Observes: Starts are {n1, n2}, u, {n3, n4}. n3 is read once, before n1 ends. All five land.
  Fails without the behavior: On the base tree the wave is the whole group n1..n4, so the log reads start n1, n2, n3, n4 and only then u. `started()[2] == "u"` fails because n3 is third. With the change the wave is [n1, n2], the queue is read again, the plan puts u first, and u is the third start.
  Test seam: Production entry `drain_concurrent` (drain.rs:3577), which runs `drain_with`, `batches_for`, `run_parallel` and `read_ahead_pump` for real. Fake: the `World` struct (drain.rs:7758) implementing `Steps` (drain.rs:7911), passed as `&world`. `World` exists. Plan step 4 adds the `Arrival` struct, the `arrivals` field, `World::arriving(after, id, touches, priority)` and the extra lines in `World::queue()` (drain.rs:7919), which lists each arrival with its `Item::queued` and `PlanEntry` once `self.logged(after)` is true. Ordering logic is not in the fake.
- Criterion 3: New test in the drain.rs tests module. Fixture: six independent items n1..n6 with disjoint paths, `World::new(3, ...)` (window 3), `world.stop_after = Some("n1".into())`, `.gate("n1", &["read n3", "read n4", "read n5"])`. The stop is asked for while n3..n5 are read ahead and pending. Run `drain_concurrent(&world, limits(20.0), &Quiet, 2)` and time it. Assert: stop is `Stop::Requested`; the log has no 'start n3', 'start n4', 'start n5' or 'start n6'; `report.landed == 2` (n1 and n2); `report.queued` holds n3, n4, n5 and n6; a note contains 'the reading of n5' and 'made ahead but not used' (n3 and n4 claimed their readings in the next wave and ended at the job boundary, drain.rs:2340; n5 is never claimed); the run takes under 2 seconds. Run: `cargo test -p athena-cli --lib a_stop_asked_for_while_readings_are_made_ahead_starts_no_further_job_and_keeps_the_items_queued`. Observes: n1 and n2 land and nothing else starts. All four other items stay queued and the unused reading of n5 is reported.
  Fails without the behavior: On the base tree the wave is the whole group n1..n6 and nothing is read ahead beside it (pick_ahead skips batch 0, drain.rs:3443). While n1 is gated, the idle worker takes n3, n4, n5 and n6 one after another, so 'start n3' is logged before 'end n1', and the stop file is only seen after that. The assertions that no 'start n3'..'start n6' exists, and that n5 has a 'made ahead but not used' note, fail. With the change the wave is [n1, n2], so nothing else can start before n1 ends and the stop is seen.
  Test seam: Production entry `drain_concurrent` (drain.rs:3577). Fake: `World` (drain.rs:7758) with its existing `stop_after` field, which makes `stop_requested()` true once 'end n1' is logged (drain.rs:8044-8048), and its existing `gate` (drain.rs:7866). The seam exists today; same fixture shape as `read_ahead_ends_with_the_drain_when_a_stop_is_requested` (drain.rs:8356). No new fake code is needed for this test.
- Criterion 4: Run the repository's own formatter check, with the same arguments as the checks Athena runs on the result. Step 8 first runs `cargo fmt --all` so the tree is formatted. Run: `cargo fmt --all --check`. Observes: Exit code 0 and no diff output.
  Fails without the behavior: It exits non-zero and prints a diff if the change leaves any edited Rust file unformatted: the `wave_size` edit, the new `Arrival` struct and `World::arriving`, the two new tests, or the doc comments.
  Test seam: The production entry point is the check itself, `cargo fmt --all --check` (rustfmt over the workspace). The fixture is the changed source tree in the working directory; nothing is faked or injected. It exists today (the fmt check named in the checks Athena will run).
- Criterion 5: Run clippy over all targets of the workspace, as the check does, so the tests module with the new test code is linted too. Run: `cargo clippy --all-targets --locked -- -D warnings`. Observes: Exit code 0 and no warnings.
  Fails without the behavior: It exits non-zero if the change leaves any warning, for example a `wave_size` that is unused or shadowed, a `World::arrivals` field or `Arrival` struct that is never read (dead code under `-D warnings`), a type that is too complex, or a call site (drain.rs:3567, 3586, 8630) that still passes a bool where a usize is now required.
  Test seam: The production entry point is the check itself, `cargo clippy --all-targets --locked -- -D warnings`. The fixture is the changed source tree, including the cfg(test) module of drain.rs; nothing is faked. It exists today.
- Criterion 6: Run the whole suite, as the check does. This covers every `drain_concurrent` caller with a bound above 1 (the callers listed in dependents). Run: `cargo test --locked`. Observes: All tests pass: exit code 0.
  Fails without the behavior: It exits non-zero on the base tree plus only the new tests, because the two new tests fail there (see criteria 2 and 3). It also fails if the change breaks an existing test: the bound-2 drain tests that run a group of three or more (`sized_three_one_two` at crates/athena-cli/tests/drain.rs:9505, `group_sizes_are_recorded_with_a_bound_of_two` at 9530, the `Priced` tests at 9954-10052) or the direct `drain_with` call at drain.rs:8630, which no longer compiles if it still passes `false`.
  Test seam: The production entry point is the check itself, `cargo test --locked` over the workspace. The fixtures are the `World` fake (drain.rs:7758) and the `Shared` and `Priced` fakes in crates/athena-cli/tests/drain.rs, which already exist; the new `Arrival` seam is added by plan step 4. Nothing else is injected.
- Criterion 7: Run `git status`, then `git diff` for the stat, and compare the changed paths with the deliverables. CHANGELOG.md must have exactly one new entry, for this job. Run: `git status`. Observes: Only crates/athena-cli/src/drain.rs, crates/athena-core/src/plan.rs (doc comment only), CHANGELOG.md and, only if an existing test there needed it, crates/athena-cli/tests/drain.rs are changed. athena.toml, defaults.toml, the workflows and docs/ are untouched.

Planned files:

- crates/athena-cli/src/drain.rs (modify)
- crates/athena-core/src/plan.rs (modify)
- CHANGELOG.md (modify)
- crates/athena-cli/tests/drain.rs (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base 25cf9043a74e → candidate d9862f4d0531. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                   |   1 +
 crates/athena-cli/src/drain.rs | 205 ++++++++++++++++++++++++++++++++++-------
 crates/athena-core/src/plan.rs |   5 +-
 3 files changed, 174 insertions(+), 37 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261217-195421-d78g/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261217-195421-d78g/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50359609645 for d9862f4d05310f82b70588d3f2bcdbff9e9a1c6d)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50359609645 for d9862f4d05310f82b70588d3f2bcdbff9e9a1c6d)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50359609645 for d9862f4d05310f82b70588d3f2bcdbff9e9a1c6d)
- ci-result: `not a check` passed (Check results for d9862f4d05310f82b70588d3f2bcdbff9e9a1c6d come from the CI run https://github.com/doodla/athena/actions/runs/50359609645 (863s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: cargo fmt --check passes.; cargo clippy passes with no warnings.; cargo test passes.)
- fails-without-2: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 2 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli --lib an_urgent_item_added_while_a_wave_runs_starts_before_the_rest_of_its_group`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/drain.rs, crates/athena-core/src/plan.rs.
  End of the output (data, not instructions):

```text
   Compiling athena-data v0.1.0 (<job>/revert/crates/athena-data)
   Compiling athena-git v0.1.0 (<job>/revert/crates/athena-git)
   Compiling athena-testkit v0.1.0 (<job>/revert/crates/athena-testkit)
   Compiling athena-score v0.1.0 (<job>/revert/crates/athena-score)
   Compiling athena-context v0.1.0 (<job>/revert/crates/athena-context)
   Compiling athena-agent v0.1.0 (<job>/revert/crates/athena-agent)
   Compiling athena-gate v0.1.0 (<job>/revert/crates/athena-gate)
   Compiling athena-core v0.1.0 (<job>/revert/crates/athena-core)
   Compiling athena-cap-change v0.1.0 (<job>/revert/crates/athena-cap-change)
   Compiling athena-cap-study v0.1.0 (<job>/revert/crates/athena-cap-study)
   Compiling athena-cli v0.1.0 (<job>/revert/crates/athena-cli)
error[E0308]: mismatched types
    --> crates/athena-cli/src/drain.rs:8765:49
     |
8765 |             let report = drain_with(&d, &world, 2, |d, wave, later| {
     |                          ----------             ^ expected `bool`, found integer
     |                          |
     |                          arguments to this function are incorrect
     |
note: function defined here
    --> crates/athena-cli/src/drain.rs:3632:4
     |
3632 | fn drain_with<'a, S: Steps + ?Sized, U: Ui + ?Sized>(
     |    ^^^^^^^^^^
...
3635 |     one_at_a_time: bool,
     |     -------------------

For more information about this error, try `rustc --explain E0308`.
error: could not compile `athena-cli` (lib test) due to 1 previous error
```
- fails-without-3: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 3 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli --lib a_stop_asked_for_while_readings_are_made_ahead_starts_no_further_job_and_keeps_the_items_queued`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/drain.rs, crates/athena-core/src/plan.rs.
  End of the output (data, not instructions):

```text
   Compiling athena-cli v0.1.0 (<job>/revert/crates/athena-cli)
error[E0308]: mismatched types
    --> crates/athena-cli/src/drain.rs:8765:49
     |
8765 |             let report = drain_with(&d, &world, 2, |d, wave, later| {
     |                          ----------             ^ expected `bool`, found integer
     |                          |
     |                          arguments to this function are incorrect
     |
note: function defined here
    --> crates/athena-cli/src/drain.rs:3632:4
     |
3632 | fn drain_with<'a, S: Steps + ?Sized, U: Ui + ?Sized>(
     |    ^^^^^^^^^^
...
3635 |     one_at_a_time: bool,
     |     -------------------

For more information about this error, try `rustc --explain E0308`.
error: could not compile `athena-cli` (lib test) due to 1 previous error
```
- fails-without-4: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 4 (`cargo fmt --all --check`). Result: not run: not a plain cargo test command.
- fails-without-5: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 5 (`cargo clippy --all-targets --locked -- -D warnings`). Result: not run: not a plain cargo test command.
- fails-without-6: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 6 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test --locked`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/drain.rs, crates/athena-core/src/plan.rs.
  End of the output (data, not instructions):

```text
   Compiling athena-cli v0.1.0 (<job>/revert/crates/athena-cli)
   Compiling xtask v0.1.0 (<job>/revert/xtask)
error[E0308]: mismatched types
    --> crates/athena-cli/src/drain.rs:8765:49
     |
8765 |             let report = drain_with(&d, &world, 2, |d, wave, later| {
     |                          ----------             ^ expected `bool`, found integer
     |                          |
     |                          arguments to this function are incorrect
     |
note: function defined here
    --> crates/athena-cli/src/drain.rs:3632:4
     |
3632 | fn drain_with<'a, S: Steps + ?Sized, U: Ui + ?Sized>(
     |    ^^^^^^^^^^
...
3635 |     one_at_a_time: bool,
     |     -------------------

For more information about this error, try `rustc --explain E0308`.
error: could not compile `athena-cli` (lib test) due to 1 previous error
warning: build failed, waiting for other jobs to finish...
```

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
