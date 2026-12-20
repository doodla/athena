# Job 20261219-161326-gtjj: verify "Merge green verified PRs even when the drain ends for disk or login"

## Request (verbatim)

> Priority: normal
> 
> Fix the root cause of a repeated failure: A merge is tied to the drain run that started the job's pull request, not to the job's state. A run
> 
> The same cause has produced failures in more than one job. Find the cause where it originates and fix it there, so the whole class is prevented; do not work around one instance.
> 
> First ask what information the failing stage lacked, and change the code so that information is given to it: in its brief, in the system facts it is shown, or in the inputs its reader receives. Prefer this over any rule that refuses work.
> 
> A refusal rule is allowed only when giving the stage that information cannot prevent the failure. A request that adds one must state the expected share of past accepted readings the rule would refuse.
> 
> Failure class: drain-ends-before-merging-green-pr-main-behind-base-later-jobs-held-for-disk (20261116-125756-s1cd)
> Cause: A merge is tied to the drain run that started the job's pull request, not to the job's state. A run builds its work list when it starts. A verified job whose pull request is green but unmerged is not on a new run's list, and nothing sweeps ...
> Seen 4 time(s) in 4 jobs. The introspections that record it:
> Introspection 20261217-235418-r35h (job 20261216-121029-kr5f); prevention it proposed: At the start of every drain run, and again before it ends, sweep for jobs that are verified with an open pull request whose required checks are green. Merge each through the normal land path before taking new work. Surface any such job olde...
> Introspection 20261218-021514-9ey3 (job 20261217-162035-bhbx); prevention it proposed: At drain start, and on a regular cadence, sweep for verified jobs whose PR is open and not merged. Re-check each one's mergeability and land it when it is clean. If it is conflicted, rebase it or flag it to the person running Athena. Show a...
> Introspection 20261218-101632-hng9 (job 20261218-085718-q11n); prevention it proposed: Make merging a step of the job's state, not of one run. A retry worker should merge its own green pull request after landing. As a backstop, every drain start and every retry end should sweep for verified jobs with an open, mergeable pull r...
> Introspection 20261218-225302-r7aq (job 20261218-225245-paxg); prevention it proposed: Make merging a verified job's pull request part of the job's own lifecycle. After each job lands, and at each job boundary, the drain should sweep all verified jobs with an open pull request. It should merge the green ones and recheck held ...
> 
> Acceptance:
> - The root cause is named in the change description and fixed where it originates, not at one instance
> - A test fails without the change and passes with it, for the cause and not only for one job
> - fmt, clippy and test pass
> 
> Files: crates/

## Reading (accepted by the user)

Retry-style follow-up on 20261216-121029-kr5f, 20261217-162035-bhbx and 20261218-085718-q11n (cited as evidence; their landed work is kept untouched). The drain's sweep of verified jobs with unmerged pull requests (`Drain::sweep_unmerged`) is skipped once the run has stopped for an environment cause (`Stop::Environment`: low disk, expired login), so green pull requests stay unmerged exactly when a run ends early. Fix it where it originates: `sweep_blocked`, so a merge follows the job's state and not the run's stop reason.

Assumptions:
- Goal and audience: the person running Athena, who needs a verified job's green pull request merged by the next drain pass, including a run that ended for disk or login, not left behind main.
- Code survey: read crates/athena-cli/src/drain.rs (drain_with at ~3827; sweep_unmerged ~2309; sweep_blocked ~2271, which lists Stop::Environment as blocking; set_stop(Stop::Environment) at ~3422; Drain::land ~2208; Steps::unmerged and land_once) and crates/athena-core/src/steward.rs (landable_work). Entry point is drain_with: Start sweep, waves with Between sweeps, then End sweep. The end sweep runs after the loop on every exit, but returns early when sweep_blocked() holds. No record or data file is added, so no records allow-list or round-trip test applies. The property is measured directly by running the real Drain through a Steps double and observing which jobs reach Steps::land_once / land and the report's landed list.
- The existing sweep (D-numbered, documented in the drain.rs module docs) already lands verified unmerged jobs at start, between waves and at end. The remaining gap is that Stop::Environment blocks it. Merging a green PR needs neither the producer login nor build disk, so Environment is dropped from sweep_blocked for jobs that only need landing; Requested, Rebuilt, RebuildFailed and NeedsReinstall keep blocking. A blocked job whose landing retry runs Steps::run (needs the producer and disk) stays skipped under Environment and is noted.
- Main behind base: a landing that needs a rebase and re-check is still handled by the ordinary Drain::land step (recheck_after_rebase); if it cannot finish for disk it reports not landed as a note with the job id and is not a failure.
- This is not a new refusal rule; it removes a skip, so no share of past readings is refused (expected 0% of newly refused readings).
- Previous jobs: 20261216-121029-kr5f (misread reread; its changed files such as run/mod.rs and reading/retry.rs are kept as landed, not touched here); 20261217-162035-bhbx and 20261218-085718-q11n (Hades docs; docs/design/hades.md, hestia.md, spec.toml and decision-links.toml are kept, not touched). Their verifier findings concern other matters and do not apply to this cause; only the cited unmerged-PR symptom is addressed.
- CHANGELOG.md is a default-written deliverable and docs/decisions.md gets a new appended decision with a Provenance bullet; no existing entry is edited.

## Acceptance criteria

1. [content] The change description and a new appended docs/decisions.md decision (with a Provenance bullet) name the root cause: a verified job's merge was skipped by the run's environment stop reason instead of following the job's state; the fix is in `sweep_blocked`/`sweep_unmerged` in crates/athena-cli/src/drain.rs, and the drain.rs module docs and CHANGELOG.md say so.
2. [behavior] A new test in crates/athena-cli/src/drain.rs (or crates/athena-cli/tests/drain.rs) drives the real `drain` with a Steps double where an item fails for low disk (ending the run with Stop::Environment) while a verified job with a green unmerged pull request is listed by `Steps::unmerged`; it asserts the job is landed, appears in the report's landed list, and the stop reason stays environment. Run `cargo test` to see it pass; it fails on the base code, where the end sweep returns early.
3. [behavior] A second test shows the sweep still does not land when the run was stopped by request, and that a blocked verified job (needing Steps::run) is not retried under an environment stop but is noted with its job id; `cargo test` passes.
4. [behavior] A test with a different environment cause (expired producer login) and a different job shows the same landing, so the test covers the cause and not one job.
5. [content] CHANGELOG.md has an entry describing only what the diff does; docs/decisions.md is changed only by appending a new decision; nothing under records/ and no governance file (athena.toml, defaults.toml, workflows) changes.
6. [behavior] cargo fmt --check, cargo clippy and cargo test pass on the candidate (recorded Athena checks on the same tree).

## Expected deliverables

- crates/athena-cli/src/drain.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)
- docs/decision-links.toml (modify)

## Out of scope

- Changing how jobs are planned, read or verified, or the misread reread of job 20261216-121029-kr5f (its files run/mod.rs, run/planning.rs, run/pin.rs, reading.rs, reading/retry.rs, job_plan.rs, outputs.rs, fake.rs are kept as landed)
- Hades design documents from jobs 20261217-162035-bhbx and 20261218-085718-q11n (docs/design/hades.md, hestia.md, spec.toml are kept as landed)
- Changing athena.toml, defaults.toml, workflows or any prompt file
- Editing existing entries of docs/decisions.md or anything under records/
- Adding any new refusal rule
- Freeing disk or changing the disk-hold logic itself

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: A behavior criterion runs the real drain and checks the job is merged, not that the code exists.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: Fix in sweep_blocked, which gates every sweep phase, not at one job.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: New tests plus fmt, clippy and test criteria.
- strangers: Code, commits, docs, and records are written for an outside reader. Here: Root cause stated in decision, docs and CHANGELOG.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 2)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: Read the diff. D214 (appended after D213, decisions.md:6795-6819), the CHANGELOG entry (top of Unreleased/Added), the drain.rs module docs (the Stop::Environment bullet at 79-90 and the unmerged-merge bullet at 205-215) and the doc comments of `sweep_blocked` and `sweep_unmerged` must each name the root cause: a verified job's merge was skipped by the run's environment stop reason instead of following the job's state, fixed in `sweep_blocked`/`sweep_unmerged`. D214 must say 'Amends D207', carry the exit table, and end with a Provenance bullet. Then run `cargo test -p athena-cli decisions` as its own command to see that the phrase and the link D207 to D214 resolve. Run: `git diff -- crates/athena-cli/src/drain.rs docs/decisions.md CHANGELOG.md docs/decision-links.toml`. Observes: The cause and the fix location are stated in all four places, D214 ends in a Provenance bullet, and the decisions tests pass.
- Criterion 2: Drive `drain::drain(&stub, limits(5.0), &Quiet)` with `Stub { items: ["a","b"], outcomes: [Failed, Failed, Landed], run_reason: Some("environment: low disk"), late_unmerged: [("j-green", false)], ..Stub::default() }`. Assert the log is exactly `read a, run a, reread a, run a-retry, land j-green` (b never read; no `rate`, no `rebuild`); `report.stop == Stop::Environment`; `report.landed == 1`; `report.jobs` holds a line for j-green with landing `landed`; a note names j-green; `display::drain(&report)` holds `j-green`. Run: `cargo test -p athena-cli --test drain env_stop_sweep_lands_a_green_pull_request_after_a_low_disk_stop`. Observes: The End sweep lands the green pull request after the run ended for low disk; the stop stays environment; the landing is neither rated nor rebuilt (it touched no build path).
  Fails without the behavior: On the base code `sweep_blocked` is true for Stop::Environment (drain.rs:2279), so `sweep_unmerged` returns at 2310. The log has no `land j-green`, `report.landed` is 0 and no job line exists, so the assertions fail.
  Test seam: Entry point: `drain::drain` (drain.rs:3757) into `drain_with` (3827), so the real `Drain::sweep_unmerged(Sweep::End)` at 3989. Guards: `finish(Failed)` sets Environment from `StopCause::of` of the item's last reason (3418-3423), as the existing tests at tests/drain.rs:1242 and 1275 do; the Start sweep (3846) must list nothing, so `late_unmerged` lists only once a job has run. Fixture: the existing `Stub: Steps` (tests/drain.rs:41-379), injected as `&stub`. Plan step 2 adds `late_unmerged` and `stop_when_landing` and their use in `Stub::unmerged` (355) and `Stub::land` (294); everything else exists. The gate, the job choice and the landing step are production code; the double only answers the lists and records calls.
- Criterion 3: The prefix runs all seven new tests; the three that answer this criterion are named here. (a) `env_stop_sweep_after_a_requested_stop_lands_nothing`: `Stub { items: ["a","b","c"], outcomes: passing(), ratings: [1,1,1], stop_when_running: Some("a"), late_unmerged: [("j-late", false)] }`; the log must be exactly `read a, run a, land a, rate`, with no `land j-late`, and the stop is Requested. (b) `env_stop_sweep_retries_a_blocked_job_under_an_environment_stop`: Environment as in criterion 2 with `outcomes: [Failed, Failed, Landed, Rejected]` and `late_unmerged: [("j-blocked-ok", true), ("j-blocked-bad", true), ("j-green", false)]`; the log must read `..., run j-blocked-ok, land j-blocked-ok, run j-blocked-bad, land j-green`, `report.landed == 2`, a note contains `j-blocked-bad` and `blocked`, the stop is Environment. (c) `env_stop_sweep_a_stop_asked_for_during_the_sweep_ends_it_after_an_environment_stop`: Environment as in criterion 2, `late_unmerged: [("j-first", false), ("j-second", false)]`, `stop_when_landing: Some("j-first")`; the log has `land j-first` and no `land j-second`, `report.landed == 1`, the stop stays Environment. Also (d) `env_stop_sweep_ends_at_an_unreadable_landed_config`: `config_unreadable_after_landing: Some("unknown field")` with two late jobs under Environment; only the first lands and the report's stop is NeedsReinstall (4013-4017). Run: `cargo test -p athena-cli --test drain env_stop_sweep`. Observes: A stop request still ends all landing; a stop request typed during the sweep after an environment stop ends it; a blocked job is retried and landed under an environment stop, and one whose retry does not land is a note with its id; an unreadable landed config ends the sweep.
  Fails without the behavior: (a) Fails if Requested stopped blocking: `land j-late` appears. (b) Fails on the base code (nothing is swept after Environment, so `run j-blocked-ok` is missing) and fails on the round-1 design (a blocked job skipped under Environment). (c) Fails without the new `stop_requested()` break: `set_stop(Requested)` is a no-op behind Environment and Environment no longer blocks, so `land j-second` appears. The round-1 test could not show this (its stop was already Requested, so the top check at 2310 returned first). (d) Fails without the `unreadable_config` guard: `land j-second` appears.
  Test seam: Entry point: `drain::drain` into `drain_with`, End sweep at 3989. Guards: `Drain::sweep_unmerged` checks `steps.stop_requested()` before each job (2352) and `sweep_blocked()` (2355); a blocked job reaches `Steps::run` at 2370 and `Drain::land` at 2397. Fixture: the existing `Stub` injected as `&stub`: `stop_when_running` (exists, 72 and 240), `run_reason` (exists, 107), `outcomes` (exists, popped by `Stub::run` 274-279, so the retry of a blocked job lands when its outcome is Landed), `config_unreadable_after_landing` (exists, 104 and 315). Plan step 2 adds `late_unmerged` (with its blocked flag) and `stop_when_landing`. The retry-or-skip decision and the loop break are production code in `sweep_unmerged`, not in the double.
- Criterion 4: Same entry point as criterion 2 with a different cause and a different job: `Stub { items: ["c"], outcomes: [Failed, Failed, Landed], run_reason: Some("environment: producer login expired: API Error: 401") (the text used at tests/drain.rs:1248), late_unmerged: [("j-other", false)], ratings: [5], .. }`. Assert `land j-other` is in the log, `report.landed == 1`, its job line says `landed`, the stop is Environment and no `rate` is logged. A further test, `env_stop_sweep_a_landing_is_not_rated_but_is_rebuilt_when_due`, uses `Stub { items: ["a","b"], outcomes: [Failed, Failed], run_reason: Some("environment: low disk"), late_unmerged: [("j-core", false)], unrelated: ["j-core"], rebuild: Some(Ok(())), ..Stub::old_build() }` and checks `rebuilds(&stub) == 1`, no `rate`, and the stop still Environment; the same stub with `rebuild: Some(Err("no space left on device"))` ends as `Stop::RebuildFailed` with `report.rebuild_output` holding that text. No UsageLimit test is added: that stop was never in `sweep_blocked`. Run: `cargo test -p athena-cli --test drain env_stop_sweep_lands_a_green_pull_request_after_an_expired_login_stop`. Observes: The same landing for another environment cause and another job, so the tests cover the stop-reason class and not one job; the rebuild follows the job's change to Athena's own code, and the rating is skipped.
  Fails without the behavior: On the base code the sweep is blocked by Stop::Environment for this cause too, so `land j-other` is missing. A fix that special-cased low disk would also fail here. The rebuild test fails if `finish(LandedUnrated)` skipped `rebuild_if_due` (no `rebuild` in the log) or still called `rate()` (a `rate` entry appears).
  Test seam: Same as criterion 2: `drain::drain` into `drain_with` and the End sweep, over the existing `Stub` injected as `&stub`. `run_reason` supplies the expired-login closing reason that `StopCause::of` reads at drain.rs:3419. `late_unmerged` is added in plan step 2; the `rebuilds` helper (tests/drain.rs:2133), `rebuild`, `unrelated` and `Stub::old_build()` exist. The rebuild decision (`rebuild_if_due`, 3296) and the rating skip (the `LandedUnrated` arm of `finish`) are production code.
- Criterion 5: Only crates/athena-cli/src/drain.rs, crates/athena-cli/tests/drain.rs, CHANGELOG.md, docs/decisions.md and docs/decision-links.toml may change, with nothing under records/ and no athena.toml, defaults.toml, workflow or prompt file. Then `git diff -- docs/decisions.md docs/decision-links.toml`: the decisions.md hunk has added lines only, after D213; decision-links.toml adds one `[[link]]` and its comment. Read the CHANGELOG hunk: it lists only what the diff does (the gate, the loop break, the unrated landing, the tests, the limits, 0% newly refused). Then run `cargo test -p athena-cli decisions` and `cargo test -p xtask --test policy` as separate commands. Run: `git diff --stat`. Observes: Only the five deliverables change; the decisions log is append-only; the log, the links and the boundary scan pass.
- Criterion 6: On the candidate tree run three whole commands one after another: `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`. Tests that must still pass beside the new ones: the lib module `unmerged_sweep` (drain.rs:9641 onward, including `a_stop_request_ends_the_sweep_before_any_landing` 9823 and `the_end_sweep_does_not_run_after_a_requested_stop` 9902), `mod unmerged` with real records and `SweepLander` (tests/drain.rs:12197), the Environment tests at tests/drain.rs:1242 and 1275, the stop test at 1443, and the rebuild tests that go through `finish(Landed)` (tests/drain.rs:2138 onward). No dependency is added, so `--locked` holds. Run: `cargo test --locked`. Observes: fmt, clippy and the full test run pass; the new tests and every existing drain test pass together.
  Fails without the behavior: A new `ItemEnd` variant missing from the `match` in `finish` (3374-3480), or a `Stub` field set in the wrong place, fails clippy or the test build. The existing tests the gate touches would also fail if Requested stopped blocking: `a_stop_request_ends_the_sweep_before_any_landing` (drain.rs:9823) and `the_end_sweep_does_not_run_after_a_requested_stop` (9902).
  Test seam: Entry point: the cargo test harness running the drain suites, which call the production `drain::drain` (drain.rs:3757) into `drain_with` (3827) and `Drain::sweep_unmerged`. Fixtures, injected as the `Steps` argument: (a) `Stub: Steps` in tests/drain.rs:41-379 (exists; plan step 2 adds two fields, both defaulting to empty/None, so the ~150 existing tests see the old list); (b) `Sweeper: Steps` in `mod unmerged_sweep` (drain.rs:9648, exists, unchanged); (c) the real `RealSteps` over real records with `SweepLander` (tests/drain.rs:12197 onward, exists, unchanged). The logic under test stays in drain.rs, not in any double.

Planned files:

- crates/athena-cli/src/drain.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)
- docs/decision-links.toml (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base 815fc13da04a → candidate 8976c05f4fbf. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                     |   1 +
 crates/athena-cli/src/drain.rs   |  77 +++++++++++---
 crates/athena-cli/tests/drain.rs | 212 ++++++++++++++++++++++++++++++++++++++-
 docs/decision-links.toml         |   8 ++
 docs/decisions.md                |  66 ++++++++++++
 5 files changed, 346 insertions(+), 18 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261219-161326-gtjj/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261219-161326-gtjj/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50626430712 for 8976c05f4fbf093268a664e6a591ef89b49013ee)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50626430712 for 8976c05f4fbf093268a664e6a591ef89b49013ee)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50626430712 for 8976c05f4fbf093268a664e6a591ef89b49013ee)
- ci-result: `not a check` passed (Check results for 8976c05f4fbf093268a664e6a591ef89b49013ee come from the CI run https://github.com/doodla/athena/actions/runs/50626430712 (1051s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: A new test in crates/athena-cli/src/drain.rs (or crates/athena-cli/tests/drain.rs) drives the real `drain` with a Steps double where an item fails for low disk (ending the run with Stop::Environment) while a verified job with a green unmerged pull request is listed by `Steps::unmerged`; it asserts the job is landed, appears in the report's landed list, and the stop reason stays environment. Run `cargo test` to see it pass; it fails on the base code, where the end sweep returns early.; A second test shows the sweep still does not land when the run was stopped by request, and that a blocked verified job (needing Steps::run) is not retried under an environment stop but is noted with its job id; `cargo test` passes.; cargo fmt --check, cargo clippy and cargo test pass on the candidate (recorded Athena checks on the same tree).)
- fails-without-2: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 2 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli --test drain env_stop_sweep_lands_a_green_pull_request_after_a_low_disk_stop`, exit code 101. Result: the named test command failed without the fix (exit 101).
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/drain.rs, docs/decision-links.toml, docs/decisions.md.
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
    Finished `test` profile [unoptimized + debuginfo] target(s) in 35.23s
     Running tests/drain.rs (<job>/target/verify/debug/deps/drain-0a66305de0380fc8)

running 1 test
test env_stop_sweep_lands_a_green_pull_request_after_a_low_disk_stop ... FAILED

failures:

---- env_stop_sweep_lands_a_green_pull_request_after_a_low_disk_stop stdout ----

thread 'env_stop_sweep_lands_a_green_pull_request_after_a_low_disk_stop' (2860) panicked at crates/athena-cli/tests/drain.rs:1332:5:
assertion `left == right` failed: b is not started, and the landing is not rated
  left: ["read a", "run a", "reread a", "run a-retry"]
 right: ["read a", "run a", "reread a", "run a-retry", "land j-green"]
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    env_stop_sweep_lands_a_green_pull_request_after_a_low_disk_stop

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 273 filtered out; finished in 0.00s

error: test failed, to rerun pass `-p athena-cli --test drain`
error: 1 target failed:
    `-p athena-cli --test drain`
```
- fails-without-3: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 3 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli --test drain env_stop_sweep`, exit code 101. Result: the named test command failed without the fix (exit 101).
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/drain.rs, docs/decision-links.toml, docs/decisions.md.
  End of the output (data, not instructions):

```text
test env_stop_sweep_a_landing_is_not_rated_but_is_rebuilt_when_due ... FAILED
test env_stop_sweep_ends_at_an_unreadable_landed_config ... FAILED
test env_stop_sweep_a_stop_asked_for_during_the_sweep_ends_it_after_an_environment_stop ... FAILED
test env_stop_sweep_lands_a_green_pull_request_after_a_low_disk_stop ... FAILED
test env_stop_sweep_lands_a_green_pull_request_after_an_expired_login_stop ... FAILED
test env_stop_sweep_retries_a_blocked_job_under_an_environment_stop ... FAILED

failures:

---- env_stop_sweep_a_landing_is_not_rated_but_is_rebuilt_when_due stdout ----

thread 'env_stop_sweep_a_landing_is_not_rated_but_is_rebuilt_when_due' (2887) panicked at crates/athena-cli/tests/drain.rs:1475:5:
assertion `left == right` failed: ["read a", "run a", "reread a", "run a-retry"]
  left: 0
 right: 1

---- env_stop_sweep_ends_at_an_unreadable_landed_config stdout ----

thread 'env_stop_sweep_ends_at_an_unreadable_landed_config' (2890) panicked at crates/athena-cli/tests/drain.rs:1457:5:
["read a", "run a", "reread a", "run a-retry"]
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

---- env_stop_sweep_a_stop_asked_for_during_the_sweep_ends_it_after_an_environment_stop stdout ----

thread 'env_stop_sweep_a_stop_asked_for_during_the_sweep_ends_it_after_an_environment_stop' (2888) panicked at crates/athena-cli/tests/drain.rs:1439:5:
["read a", "run a", "reread a", "run a-retry"]

---- env_stop_sweep_lands_a_green_pull_request_after_a_low_disk_stop stdout ----

thread 'env_stop_sweep_lands_a_green_pull_request_after_a_low_disk_stop' (2891) panicked at crates/athena-cli/tests/drain.rs:1332:5:
assertion `left == right` failed: b is not started, and the landing is not rated
  left: ["read a", "run a", "reread a", "run a-retry"]
 right: ["read a", "run a", "reread a", "run a-retry", "land j-green"]

---- env_stop_sweep_lands_a_green_pull_request_after_an_expired_login_stop stdout ----

thread 'env_stop_sweep_lands_a_green_pull_request_after_an_expired_login_stop' (2892) panicked at crates/athena-cli/tests/drain.rs:1362:5:
["read c", "run c", "reread c", "run c-retry"]

---- env_stop_sweep_retries_a_blocked_job_under_an_environment_stop stdout ----

thread 'env_stop_sweep_retries_a_blocked_job_under_an_environment_stop' (2893) panicked at crates/athena-cli/tests/drain.rs:1400:5:
assertion `left == right` failed
  left: ["read a", "run a", "reread a", "run a-retry"]
 right: ["read a", "run a", "reread a", "run a-retry", "run j-blocked-ok", "land j-blocked-ok", "run j-blocked-bad", "land j-green"]


failures:
    env_stop_sweep_a_landing_is_not_rated_but_is_rebuilt_when_due
    env_stop_sweep_a_stop_asked_for_during_the_sweep_ends_it_after_an_environment_stop
    env_stop_sweep_ends_at_an_unreadable_landed_config
    env_stop_sweep_lands_a_green_pull_request_after_a_low_disk_stop
    env_stop_sweep_lands_a_green_pull_request_after_an_expired_login_stop
    env_stop_sweep_retries_a_blocked_job_under_an_environment_stop

test result: FAILED. 1 passed; 6 failed; 0 ignored; 0 measured; 267 filtered out; finished in 0.00s

error: test failed, to rerun pass `-p athena-cli --test drain`
error: 1 target failed:
    `-p athena-cli --test drain`
```
- fails-without-4: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 4 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli --test drain env_stop_sweep_lands_a_green_pull_request_after_an_expired_login_stop`, exit code 101. Result: the named test command failed without the fix (exit 101).
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/drain.rs, docs/decision-links.toml, docs/decisions.md.
  End of the output (data, not instructions):

```text
    Finished `test` profile [unoptimized + debuginfo] target(s) in 0.06s
     Running tests/drain.rs (<job>/target/verify/debug/deps/drain-0a66305de0380fc8)

running 1 test
test env_stop_sweep_lands_a_green_pull_request_after_an_expired_login_stop ... FAILED

failures:

---- env_stop_sweep_lands_a_green_pull_request_after_an_expired_login_stop stdout ----

thread 'env_stop_sweep_lands_a_green_pull_request_after_an_expired_login_stop' (2956) panicked at crates/athena-cli/tests/drain.rs:1362:5:
["read c", "run c", "reread c", "run c-retry"]
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    env_stop_sweep_lands_a_green_pull_request_after_an_expired_login_stop

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 273 filtered out; finished in 0.00s

error: test failed, to rerun pass `-p athena-cli --test drain`
error: 1 target failed:
    `-p athena-cli --test drain`
```
- fails-without-6: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 6 (`cargo test --locked`). Result: not run: only the first few distinct commands are run.

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
