# Job 20261218-075623-27bm: verify "Measure T5 on active agent time, not elapsed wall time"

## Request (verbatim)

> Also lift the time or check against activity or something to actually check if the agent is working
> 
> ---
> Relay note from the person running Athena: Sri wrote this right after asking to lift the pause on the Hades build line. That line was paused by the scope guard's T5 signal: "159 minutes of agent time with no accepted candidate (flag at 60, pause at 120)", across two tries that cost $3.37 together. Sri's words above are the request; this note only says which rule they refer to.

## Reading (accepted by the user)

Sri wants the scope guard's T5 signal to check that the agent is actually working. Today `agent_minutes` is the whole dispatch-to-verdict elapsed time, so a stalled or idle run counts as agent time. I read this as: count only time the agent was active (summed invocation durations) toward T5, so a pause happens only on real work with no accepted candidate. The 60/120 thresholds stay as they are.

Assumptions:
- Goal and audience: Sri (owner) and whoever runs the drain want T5 to pause a line only when an agent is really working without result. A line that merely sat idle or stalled should not be paused.
- Ambiguity: 'lift the time' could mean raise the limit. I assume the primary ask is to base the check on actual activity, and I keep T5_FLAG_MINUTES=60 and T5_PAUSE_MINUTES=120 unchanged.
- Code survey: crates/athena-core/src/scope_guard.rs. T5_* constants are at lines 66-69, `t5_wall_time` at 470, `AttemptRecord.agent_minutes` at 146, and it is built at ~703 from `totals.wall_time_execution`, which is rounded to minutes. MarkNumbers is at 551 and the pause message at 984. crates/athena-core/src/run/mod.rs `RunClock` (1563) is elapsed time since dispatch less build-folder waits, and it is written at 2700 and in run/verification.rs:457. crates/athena-core/src/scoring.rs `totals` (112) holds the per-invocation records. crates/athena-core/src/status.rs already measures busy time as merged invocation intervals. That is the model for active time.
- Existing code: reuse the invocation wall-time records in scoring.rs and the busy-interval logic in status.rs rather than adding a new timer. Docs: docs/design/scope-guard.md line 120 defines T5.
- Field meaning: `agent_minutes` is documented as 'elapsed agent time' (scope_guard.rs:146, :468). Its source must change from dispatch-to-verdict elapsed to summed or merged invocation durations, and the doc comments must say so.
- Environment: none. No CI workflow, push or records-branch access is needed. Existing records are read only. The T5 pause only affects the Hades line state files.
- Consumers: no athena.toml or defaults.toml change is needed, because the thresholds are code constants. Existing recorded attempts without invocation data fall back to the wall time they already have.
- Term ladder: not applicable. The request uses no ladder, rung or tier terms.
- This tightens no refusal rule. It makes T5 pause less often, so no refusal-rate figure applies.

## Acceptance criteria

1. [behavior] A new unit test in crates/athena-core/src/scope_guard.rs, or in the module that builds AttemptRecord, gives an attempt with 159 minutes elapsed but under 60 minutes of invocation time. It shows `t5_wall_time` returns Level::None. Check by running `cargo test -p athena-core`.
2. [behavior] A test shows an attempt with 130 minutes of active invocation time still yields Level::Pause, so the guard still pauses a genuinely long unproductive line. Check by running `cargo test -p athena-core`.
3. [content] In the diff, `agent_minutes` in the AttemptRecord construction (scope_guard.rs near line 703) is derived from invocation activity time and no longer from `wall_time_execution` alone. Its doc comments and the T5 doc comment at ~468 say 'active'.
4. [content] docs/design/scope-guard.md T5 row (line 120) is updated to say T5 counts active agent time. The constants 60 and 120 are unchanged in scope_guard.rs.
5. [content] The pause message and mark (scope_guard.rs ~984) still read '... minutes of agent time with no accepted candidate (flag at 60, pause at 120)', so crates/athena-cli/tests/drain.rs assertions at lines 753 and 1074 still hold.
6. [behavior] `cargo test` passes, `cargo clippy --all-targets` is clean and `cargo fmt --check` passes. Athena's recorded check on the final tree may serve as evidence.
7. [content] CHANGELOG.md has an entry for the change. The deliverables are limited to the scope guard code, its tests, the T5 doc row and CHANGELOG.md.

## Expected deliverables

- crates/athena-core/src/scope_guard.rs (modify)
- docs/design/scope-guard.md (modify)
- CHANGELOG.md (modify)
- crates/athena-core/src/scoring.rs (modify)
- crates/athena-core/src/run/mod.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)

## Out of scope

- Changing the 60/120-minute thresholds or other signals T1-T4.
- Lifting the current Hades pause by hand or editing state or records files.
- Editing docs/decisions.md existing entries or anything under records/.

## User defaults that apply

- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: Criteria require new passing tests plus clippy and fmt.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: Criteria check T5 levels under idle versus active inputs by running tests.
- small: Prefer one focused change; size is a design choice, not a wish list. Here: One focused change to how T5 minutes are measured.
- lazy-requests: Requests are short; recover hidden requirements from the repository before asking. Here: Recovered the target rule from the relay note and the code.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 1)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: New unit test `t5_ignores_idle_elapsed_time` in `watcher_tests` (scope_guard.rs), step 4. It starts from `rejected_job()` (:2198), sets `outcome.totals.wall_time_execution` to `Quantity::measured(159.0*60.0, Unit::Seconds, ..)`, and replaces `job.invocations` with clones of the rig's verifier invocation, each given a distinct seq, a role, and `started_at`/`ended_at` from `jiff::Timestamp::from_second(minutes*60)`: a Producer 0 to 30 min, a Planner 20 to 30 min (inside the producer's interval, so merged), a Verifier 100 to 115 min. Merged active time is 30 + 15 = 45 min. It calls `attempt_of(&job, false, false)` and asserts `agent_minutes == 45`, then asserts `t5_wall_time(&[attempt]) == Level::None`. It also asserts that the same job with the invocations removed falls back to 159 and Level::Pause, which pins the fallback arm. It asserts only `agent_minutes` and the T5 level, not `progress`, which the replaced invocations may change. Run: `cargo test -p athena-core t5_ignores_idle_elapsed_time`. Observes: The attempt carries 45 active minutes although 159 minutes elapsed, and T5 is Level::None.
  Fails without the behavior: If `agent_minutes` still came from `wall_time_execution`, the 159-minute elapsed total would give agent_minutes 159 and `t5_wall_time` would return Level::Pause, so both the `agent_minutes == 45` assertion and the `Level::None` assertion would fail. Fails too if `active_seconds` counted the overlapping planner run twice (it would give 55, not 45).
  Test seam: Production entry points: `attempt_of` (scope_guard.rs:677, private, reached from the in-file test module) calling `crate::scoring::active_seconds` (added by plan step 1), then `t5_wall_time` (:470). Guards: `attempt_of` needs `job.job` set and a final state (:678-679), which `rejected_job()` gives (Closed Rejected); `t5_wall_time` returns None early only when `done(attempts)` (:471), and a Rejected attempt is not done. Fixture: `rejected_job()` (:2198, exists, real rig record made with FakeAgentDriver); it is injected by editing the stored `JobRecords` fields directly. No double holds the measure: `active_seconds` is production code from step 1.
- Criterion 2: New unit test `t5_still_pauses_on_130_active_minutes` in `watcher_tests`, same fixture and helper as criterion 1. A helper `with_active(job, &[(Role, start_min, end_min)], wall_min)` returns the job with its invocations and `wall_time_execution` replaced. Case A: a Producer 0 to 80 and a Verifier 100 to 150 (not overlapping, 130 active min) with `wall_time_execution` 400 min gives `agent_minutes == 130` and `t5_wall_time == Level::Pause`. Case B: 70 active minutes gives Level::Flag. Case C: 50 gives Level::None. The 60 and 120 boundaries therefore run through the real attempt builder, in the same test. Run: `cargo test -p athena-core t5_still_pauses_on_130_active_minutes`. Observes: 130 active minutes gives Pause, 70 gives Flag, 50 gives None, each with a 400-minute elapsed total beside it.
  Fails without the behavior: If the new measure dropped or truncated invocation time (returned 0, or kept only one invocation), `t5_wall_time` would return Level::None or Flag and the Level::Pause assertion would fail. If it used the 400-minute `wall_time_execution`, the 70-minute case would give Pause instead of Flag and the 50-minute case Pause instead of None.
  Test seam: Same as criterion 1: `attempt_of` (:677) then `t5_wall_time` (:470); fixture `rejected_job()` (:2198, exists). The helper `with_active` is added in plan step 4 and only edits record fields; it contains no T5 logic.
- Criterion 3: Read the diff. In `attempt_of`, `agent_minutes` is computed from `crate::scoring::active_seconds(&job.invocations)`, with `wall_time_execution` only in the `or_else` fallback. The doc comments say 'active': module doc line 5, the consts at :66 and :68, the `AttemptRecord.agent_minutes` field at :146, the `t5_wall_time` doc at :468-469 and the `MarkNumbers.agent_minutes` doc at :550. The new scoring.rs test `active_seconds_merges_overlap_and_skips_readers_and_bad_intervals` covers the helper: overlap is merged, a reader is excluded, `ended_at < started_at` is skipped, and an empty list gives None. Run it with `cargo test -p athena-core active_seconds`. Run: `git diff -- crates/athena-core/src/scope_guard.rs crates/athena-core/src/scoring.rs`. Observes: The diff content above, and the helper's unit test passing.
- Criterion 4: Read the diff. The T5 row (docs/design/scope-guard.md:120) says the threshold is 60 minutes of active agent time (merged invocation run time, not elapsed time since dispatch) with no accepted candidate, and keeps the Effect cell 'Flag; pause at 120 minutes'. The diff has no change to `T5_FLAG_MINUTES = 60` (:67) or `T5_PAUSE_MINUTES = 120` (:69). A new test `t5_thresholds_are_unchanged` in `mod tests` asserts both values (`cargo test -p athena-core t5_thresholds_are_unchanged`). Other rows and section 5.1 are not touched. Run: `git diff -- docs/design/scope-guard.md crates/athena-core/src/scope_guard.rs`. Observes: The doc row changed, the two constants did not, and the pinning test passes.
- Criterion 5: New unit test `t5_pause_message_keeps_its_wording` in `mod tests`. It builds `[att(Verdict::Rejected, Some(..), 0.1, 130)]` and calls `evaluate_before_attempt` with a MarkNumbers whose `agent_minutes` is 130, the way `near_complete_t3_detail_says_why_no_pause` does (:2895-2917). It takes the `T5` fact from `facts(..)` and asserts its detail equals '130 minutes of agent time with no accepted candidate (flag at 60, pause at 120)' and its level equals 'pause'. A second assertion does the same for 61 minutes at 'flag'. Also run `cargo test -p athena-cli --test drain` unchanged, which checks that lines 753 and 1074 still hold; `cargo test --locked` in criterion 6 includes it. Run: `cargo test -p athena-core t5_pause_message_keeps_its_wording`. Observes: The exact T5 detail text and levels; the drain suite still passes with drain.rs unedited.
  Fails without the behavior: If the wording at scope_guard.rs:984 changed (for example 'active minutes' replacing 'minutes of agent time'), the exact-text assertion would fail. The drain suite builds its expected text in `flag_text` (drain.rs:750-755), so it depends on the guard's wording only through that format.
  Test seam: Production entry points: `evaluate_before_attempt` (scope_guard.rs:512) and `facts` (:911), both private and reached from the in-file test module. Fixture: `att` (:2639, exists) and a hand-built `MarkNumbers` (:541). No fake or double is used; the test reads the message the production code produces.
- Criterion 6: Run the three checks Athena runs on the final tree, each as its own whole command: `cargo test --locked`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo fmt --all --check`. All three must exit 0. The new code uses `Vec` sort and merge and `jiff` (already a dependency of athena-core, Cargo.toml:18), so `--locked` holds with no lockfile change. Athena's recorded check on the final tree is the same evidence. Run: `cargo test --locked`. Observes: All three commands exit 0; the new tests of criteria 1, 2 and 5 are among the tests that ran.
  Fails without the behavior: Each check fails on the matching fault. A missing or misnamed `active_seconds` (or a missing `Role` use) breaks the build, so `cargo test --locked` exits non-zero. If `attempt_of` still read `wall_time_execution`, `t5_ignores_idle_elapsed_time` fails inside that same run. A changed message at :984 fails `t5_pause_message_keeps_its_wording`, and if the guard's real output changed, the drain suite. An unused import or an unneeded cast in the new code fails `cargo clippy --all-targets --locked -- -D warnings`. An unformatted line fails `cargo fmt --all --check`.
  Test seam: The production entry points are the three cargo commands of Athena's own check list, run on the real working tree with the diff applied. No fake or fixture stands in for the code. They exist today (named in the brief's check list); the plan adds no check. The tests they run are added by steps 1 and 4.
- Criterion 7: Read the diff: one new bullet at the top of `### Changed` under `## [Unreleased]` (CHANGELOG.md:27), in the style of its neighbours. It gives the request, the root cause (the elapsed dispatch-to-verdict clock counted as agent time), the fix (merged invocation intervals, reader excluded, fallback for records with no invocations), what did not change (60/120, the message, `RunClock`, records, `athena.toml`), '0% of past accepted readings newly refused' (no reading rule), limits and the test names. Run `git status` to see the changed-file set: exactly scope_guard.rs, scoring.rs, docs/design/scope-guard.md and CHANGELOG.md. Run: `git diff -- CHANGELOG.md`. Observes: One changelog entry; the changed-file set is the four files.

Planned files:

- crates/athena-core/src/scoring.rs (modify)
- crates/athena-core/src/scope_guard.rs (modify)
- docs/design/scope-guard.md (modify)
- CHANGELOG.md (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base a4dbb6bf4d2f → candidate 9ed302a9aa52. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                          |   1 +
 crates/athena-core/src/scope_guard.rs | 160 +++++++++++++++++++++++++++++++---
 crates/athena-core/src/scoring.rs     |  67 ++++++++++++++
 docs/design/scope-guard.md            |   2 +-
 4 files changed, 217 insertions(+), 13 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261218-075623-27bm/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261218-075623-27bm/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50331600572 for 9ed302a9aa520f62e0541209804dc354da2aa210)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50331600572 for 9ed302a9aa520f62e0541209804dc354da2aa210)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50331600572 for 9ed302a9aa520f62e0541209804dc354da2aa210)
- ci-result: `not a check` passed (Check results for 9ed302a9aa520f62e0541209804dc354da2aa210 come from the CI run https://github.com/doodla/athena/actions/runs/50331600572 (1179s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: `cargo test` passes, `cargo clippy --all-targets` is clean and `cargo fmt --check` passes. Athena's recorded check on the final tree may serve as evidence.)
- fails-without-1: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 1 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-core t5_ignores_idle_elapsed_time`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-core/src/scope_guard.rs, crates/athena-core/src/scoring.rs, docs/design/scope-guard.md.
  End of the output (data, not instructions):

```text
   Compiling syn v3.0.7
   Compiling athena-testkit v0.1.0 (<job>/revert/crates/athena-testkit)
   Compiling serde_derive_internals v0.30.0
   Compiling serde_derive v1.0.229
   Compiling thiserror-impl v2.0.21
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
error[E0425]: cannot find function `active_seconds` in this scope
   --> crates/athena-core/src/scoring.rs:212:20
    |
212 |         assert_eq!(active_seconds(&runs), Some(50.0 * 60.0));
    |                    ^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `active_seconds` in this scope
   --> crates/athena-core/src/scoring.rs:219:20
    |
219 |         assert_eq!(active_seconds(&runs), Some(10.0 * 60.0));
    |                    ^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `active_seconds` in this scope
   --> crates/athena-core/src/scoring.rs:221:20
    |
221 |         assert_eq!(active_seconds(&[]), None);
    |                    ^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `active_seconds` in this scope
   --> crates/athena-core/src/scoring.rs:222:20
    |
222 |         assert_eq!(active_seconds(&[run(1, Role::Reader, 0, 30)]), None);
    |                    ^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `active_seconds` in this scope
   --> crates/athena-core/src/scoring.rs:223:20
    |
223 |         assert_eq!(active_seconds(&[run(1, Role::Producer, 30, 0)]), None);
    |                    ^^^^^^^^^^^^^^ not found in this scope

For more information about this error, try `rustc --explain E0425`.
error: could not compile `athena-core` (lib test) due to 5 previous errors
warning: build failed, waiting for other jobs to finish...
```
- fails-without-2: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 2 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-core t5_still_pauses_on_130_active_minutes`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-core/src/scope_guard.rs, crates/athena-core/src/scoring.rs, docs/design/scope-guard.md.
  End of the output (data, not instructions):

```text
   Compiling athena-core v0.1.0 (<job>/revert/crates/athena-core)
error[E0425]: cannot find function `active_seconds` in this scope
   --> crates/athena-core/src/scoring.rs:212:20
    |
212 |         assert_eq!(active_seconds(&runs), Some(50.0 * 60.0));
    |                    ^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `active_seconds` in this scope
   --> crates/athena-core/src/scoring.rs:219:20
    |
219 |         assert_eq!(active_seconds(&runs), Some(10.0 * 60.0));
    |                    ^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `active_seconds` in this scope
   --> crates/athena-core/src/scoring.rs:221:20
    |
221 |         assert_eq!(active_seconds(&[]), None);
    |                    ^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `active_seconds` in this scope
   --> crates/athena-core/src/scoring.rs:222:20
    |
222 |         assert_eq!(active_seconds(&[run(1, Role::Reader, 0, 30)]), None);
    |                    ^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `active_seconds` in this scope
   --> crates/athena-core/src/scoring.rs:223:20
    |
223 |         assert_eq!(active_seconds(&[run(1, Role::Producer, 30, 0)]), None);
    |                    ^^^^^^^^^^^^^^ not found in this scope

For more information about this error, try `rustc --explain E0425`.
error: could not compile `athena-core` (lib test) due to 5 previous errors
```
- fails-without-5: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 5 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-core t5_pause_message_keeps_its_wording`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-core/src/scope_guard.rs, crates/athena-core/src/scoring.rs, docs/design/scope-guard.md.
  End of the output (data, not instructions):

```text
   Compiling athena-core v0.1.0 (<job>/revert/crates/athena-core)
error[E0425]: cannot find function `active_seconds` in this scope
   --> crates/athena-core/src/scoring.rs:212:20
    |
212 |         assert_eq!(active_seconds(&runs), Some(50.0 * 60.0));
    |                    ^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `active_seconds` in this scope
   --> crates/athena-core/src/scoring.rs:219:20
    |
219 |         assert_eq!(active_seconds(&runs), Some(10.0 * 60.0));
    |                    ^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `active_seconds` in this scope
   --> crates/athena-core/src/scoring.rs:221:20
    |
221 |         assert_eq!(active_seconds(&[]), None);
    |                    ^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `active_seconds` in this scope
   --> crates/athena-core/src/scoring.rs:222:20
    |
222 |         assert_eq!(active_seconds(&[run(1, Role::Reader, 0, 30)]), None);
    |                    ^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `active_seconds` in this scope
   --> crates/athena-core/src/scoring.rs:223:20
    |
223 |         assert_eq!(active_seconds(&[run(1, Role::Producer, 30, 0)]), None);
    |                    ^^^^^^^^^^^^^^ not found in this scope

For more information about this error, try `rustc --explain E0425`.
error: could not compile `athena-core` (lib test) due to 5 previous errors
```
- fails-without-6: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 6 (`cargo test --locked`). Result: not run: only the first few distinct commands are run.

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
