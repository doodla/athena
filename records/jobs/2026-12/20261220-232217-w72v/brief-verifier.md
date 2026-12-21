# Job 20261220-232217-w72v: verify "Diagnose and fix why a drain skipped two restart-interrupted jobs"

## Request (verbatim)

> try again on 20261220-154258-6zfy

## Reading (accepted by the user)

Retry of job 20261220-154258-6zfy, as its introspection 20261220-232136-1y3x proposed: first show from the recorded state of jobs 20261219-085152-gm3f and 20261219-220436-8t5d which step skipped them after the restart, then make the smallest non-test change at that step. The earlier candidate's retry-ladder change (closed or stale retries, retries_by_job) is dropped, since the verifier found it does not apply to those two jobs.

Assumptions:
- Code survey: read crates/athena-core/src/steward.rs (interrupted_work, line 476: lists Dispatched jobs on DRAINED_CHANNELS that are not running and not named by any 'try again on <job>' request) and crates/athena-cli/src/drain.rs (the queue builder near line 5577 calls interrupted_work after registry().reap() with athena.worked_on as the liveness check; dead_drain_notice near line 4746 uses the same call). Candidate causes the producer must check against the two jobs' records: the worked_on liveness (registry or job lock surviving a reboot), line holds or limits applied to the jobs' lines after listing (the verifier saw line 8jgz rejected and 4p14 failed), the drain's ordering or wave limits, and the retried set. No record file or AnyRecord change is expected; check_record_file is not needed.
- Job 20261220-154258-6zfy is addressed as follows. Blocker (named cause does not match the reported jobs): fixed by requiring a recorded diagnosis from the real records of 20261219-085152-gm3f (merge-sweep retry, dispatched 2026-12-20T02:40Z) and 20261219-220436-8t5d (later-similar-task retry, dispatched 2026-12-20T14:23Z) before any code, and by a test that rebuilds each job's recorded state. Major (retries_by_job semantics widened, stale retries counted as standing, person-closed retries resuming the original): dropped; those semantics stay as on base unless the diagnosis shows they are the cause, and then the CHANGELOG says so. Minor (section 10 inserted above the last bullet of restart-tolerance.md): moot if the doc is edited, which must append after the last bullet.
- Audience: the owner who watches the drain, and the verifier who reads the diagnosis and runs the replay tests. Goal: a restarted drain resumes both reported jobs, or a job in the same recorded state.
- The job producer reads the two jobs' records if they are visible to it; my copy has no records/. If a record cannot be read, the diagnosis says so and builds the fixture from the state quoted in the earlier verification (both dispatched, no outcome, channel cli, no request names either job) rather than guessing a cause.
- Existing code: crates/athena-core/src/steward.rs interrupted_work and leftover_row_outcome, crates/athena-cli/src/drain.rs (queue building, worked_on use), crates/athena-cli/tests/drain.rs, docs/design/restart-tolerance.md. The change extends these and adds no new module.

## Acceptance criteria

1. [content] A diagnosis is appended to docs/decisions.md as a new entry (no existing entry edited) with a Provenance bullet. It cites, for each of jobs 20261219-085152-gm3f and 20261219-220436-8t5d, the recorded facts (dispatch time, channel, state, line holds or limits, liveness) and names the single step that skipped it after the restart. It states whether it was read from records or from code. Check with git diff on docs/decisions.md.
2. [content] The non-test diff is confined to the step the diagnosis names, in crates/athena-core/src/steward.rs and/or crates/athena-cli/src/drain.rs. It does not change crates/athena-core/src/reading/retry.rs (retries_by_job), crates/athena-core/src/reading.rs, or how closing or stale retries are counted, unless the diagnosis entry names that as the cause and CHANGELOG.md says so. Check with git diff.
3. [behavior] New tests in crates/athena-cli/tests/drain.rs (and/or unit tests in crates/athena-core/src/steward.rs) rebuild the recorded state of each reported job (one for the merge-sweep retry, one for the later-similar-task retry, including the line holds or limits that applied), run the drain's listing or queue path, and assert each job is listed and run once after a simulated restart. Run `cargo test`; they pass on the final tree.
4. [behavior] Each replay test fails on the base commit and passes with the fix. Check with `cargo test` on the final tree, and read the test assertions to confirm they assert the old outcome (job left interrupted) is gone.
5. [behavior] A test shows a job whose process is still running (worked_on true) is never listed, and a job that the drain already resumed is not resumed a second time. Run `cargo test`.
6. [behavior] `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass on the final tree (recorded Athena checks on the same tree count, D115).
7. [content] CHANGELOG.md has a new entry naming the cause found, the fix, and that jobs 20261219-085152-gm3f and 20261219-220436-8t5d are the reported cases. docs/design/restart-tolerance.md, if edited, appends its text after the last existing bullet and states which rows are built and that the cause was read from records, code or a kill run.
8. [content] No governance file (athena.toml, defaults.toml, .github/workflows, prompts) and nothing under records/ is changed. Check with git diff --stat.

## Expected deliverables

- crates/athena-core/src/steward.rs (modify)
- crates/athena-cli/src/drain.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- docs/decisions.md (modify)
- CHANGELOG.md (modify)
- docs/design/restart-tolerance.md (modify)
- docs/decision-links.toml (modify)
- crates/athena-core/src/reading/retry.rs (modify)

## Out of scope

- Adopting Temporal or any workflow engine.
- Editing or resuming the two existing interrupted jobs' records by hand; records/ is append-only.
- Dropped from job 20261220-154258-6zfy's candidate (not kept): the changes to crates/athena-core/src/reading.rs and crates/athena-cli/tests/retry.rs, and the retries_by_job, stale-retry and person-closed-retry semantic changes, unless the diagnosis shows they are the cause.
- Rows 9, 10b and 11 of docs/design/restart-tolerance.md unless they turn out to be the cause.
- Changes to athena.toml, defaults.toml, CI workflows, or prompt files.

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: The criteria check that the two reported cases resume, via replay tests failing on base, not that code exists.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: A recorded diagnosis from the two jobs' records is required before the fix.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: cargo fmt --check, clippy and test must pass.
- small: Prefer one focused change; size is a design choice, not a wish list. Here: Only the step the diagnosis names changes; earlier shared-semantics changes are dropped.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 2)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: Read the diff of docs/decisions.md and confirm the hunks are additions only and that one new entry D215 follows D214 (docs/decisions.md:6821-end). Read the entry for these parts. For each of jobs 20261219-085152-gm3f and 20261219-220436-8t5d: dispatch time (2026-12-20T02:40Z and 2026-12-20T14:23Z), channel cli, state Dispatched with no outcome, no request naming it, the grouping link (`retry_of` for the first, `same_text_as` for the second), the hold the line carries (Waiting, derived from scope_guard.rs:1383-1388 and needing an open pull request) and liveness (no registry process or held lock after a reboot, state.rs:178-189 and drain.rs:5575). The entry names the single step and says in a bullet that the facts are quoted from the brief and the earlier verification and derived from code, not read from records (the snapshot has none). It lists the steps ruled out by code with file:line, the three not settled by code (pause file, user hold, plan refusal) and the Host fact that tells them apart. It carries the exit table, 'Amends D212 (3)' with the tradeoff of one new attempt per interrupted job, the status-wording note, Alternatives, Tradeoff, Reversal cost and a Provenance bullet. `docs/decision-links.toml` gains one [[link]] older = "D212", newer = "D215", status = "amended" with a comment in the style of the neighbouring links. Run: `git diff docs/decisions.md docs/decision-links.toml`. Observes: Additions only; D215 present with the Provenance bullet; per-job facts for both jobs; one named step; 'read from code, the brief and the earlier verification'; one new `amended` link.
- Criterion 2: Read the stat, then `git diff crates/athena-cli/src/drain.rs`. The only non-test source hunk is the filter in `RealSteps::held`, its doc comment, the module note near drain.rs:161-209 and the `HoldKind` import (`steward::LeftoverRow` is already used at drain.rs:5877). crates/athena-core/src/steward.rs, scope_guard.rs, reading.rs and reading/retry.rs do not appear, so `retries_by_job` and the counting of closed or stale retries are untouched, as D215 does not name them as the cause. Run: `git diff --stat`. Observes: One non-test source file changed, crates/athena-cli/src/drain.rs; the other paths are crates/athena-cli/tests/drain.rs, docs/decisions.md, docs/decision-links.toml, CHANGELOG.md and docs/design/restart-tolerance.md.
- Criterion 3: Run the two replay tests in `mod line_hold`: `a_retry_interrupted_on_a_line_the_merge_sweep_could_not_land_is_resumed_once` (shape of 20261219-085152-gm3f) and `a_re_ask_of_the_same_words_interrupted_on_a_line_waiting_for_the_host_is_resumed_once` (shape of 20261219-220436-8t5d). Each builds its line through `drain::drain` over `ScriptedLander` (open pr-links) and makes the interrupted job with `athena.queue_retry` or `athena.queue` plus `interrupt` over a killing producer, as the decisions describe. Before the drain each asserts: (a) `steps.queue()` lists the job with `interrupted: true`; the job is Dispatched with no outcome and channel cli; replay 1 asserts `retries_of(records, X) == [R]`; (b) `athena.line_holds` gives `HoldKind::Waiting` with `attempts == 2`, the line's first request id as `line`, and the verified job(s) in `unlanded`; (c) `steps.held(&[job])` is empty; (c2) in the fixture none of the other steps applies: `steps.paused(&[job])`, `steps.set_aside(&[job])` and `steps.flagged(&[job])` are empty, and `steps.plan_entry(job)` has `missing()` empty and `on_hold` false. After `drain::drain`: (d) the producer ran once more; `report.jobs` has one line whose item is the interrupted job and whose job is a new one; `retries_of(records, job)` has exactly that retry (request 'try again on <job>'); `ui.passed_over(job)` is None; for replay 1 the lander's `asked` list shows the sweep looked at A before the producer ran; (e) the scripted answer for the resumed job is landed, so `report.landed == 1` and `line_holds` for the line is empty afterwards. Run: `cargo test -p athena-cli --test drain line_hold::`. Observes: Both tests pass on the final tree. (b) and (c2) show the fixture is the Waiting state base `held` returned and that no pause, set-aside, flag, user hold or plan refusal explains the skip there; (c), (d) and (e) show the old outcome (job left interrupted and passed over) is gone.
  Fails without the behavior: Without the `RealSteps::held` filter, `held(&[job])` returns one entry ('nothing is retried or closed while the host may still take those pull requests'). `prepare` refuses the item, `attempts` returns `ItemEnd::Stopped` at drain.rs:2517-2520, the producer count does not rise and no retry is made. Assertions (c), (d) and (e) fail; (a), (b) and (c2) still pass.
  Test seam: Production entry points `RealSteps::queue` (drain.rs:5541), `RealSteps::held` (5455) and `drain::drain` (3802), built as `RealSteps { athena, ui, page, lander }` exactly as the existing line_hold tests do (tests/drain.rs:11810). Fixtures: `ScriptedLander` (tests/drain.rs:11690) is injected through `RealSteps.lander`; it writes the pr-link and answers the landing, and the hold is derived by production code from those files. The fake agent comes from `fx.athena(numbered(...))`. Existing today: `interrupt` (6937), `queue_steward_request`, `rejecting_verdict` and `phased`, `retries_of` (7046), `Athena::queue_retry` (reading.rs:1371), `Athena::set_hold` (reading.rs:1132), `Lines::passed_over` (11777). Step 1 adds `killing_over(inner, kill)` (the body of `killing_producer` at 6923 over any script) and `ScriptedLander::answer_next(bool)` in `mod line_hold`.
- Criterion 4: Run on the final tree (pass). Then read the assertions of both replay tests and `git diff crates/athena-cli/src/drain.rs`: the only production hunk is the filter, and each test asserts the negation of the base outcome (`held(&[job])` empty, producer runs +1, a retry exists, no passed-over line). `git stash` and a checkout of base are not in the verifier's command list, so the proof that each test fails on base is structural: assertion (b) reads the unchanged `Athena::line_holds` and shows the hold base returned, and (c) and (d) name what the filter changes. The producer also runs both tests on the unchanged tree before the fix, and once with the filter removed after it, and reports the failing assertion of each in its report. Run: `cargo test -p athena-cli --test drain line_hold::`. Observes: Each test holds an assertion base cannot meet; the diff has no other non-test change that could make them pass.
  Fails without the behavior: On base the Waiting hold in `RealSteps::held` stays, so each replay test fails at (c), (d) or (e): the job is held, no producer runs and no retry exists. A replay test that passed on base would not replay the skip, and step 2 forbids keeping one.
  Test seam: Same as criterion 3: production `RealSteps::held`, `RealSteps::queue` and `drain::drain` over real records, with `ScriptedLander` and the fake agent injected. The seam exists today; the helpers are added by step 1.
- Criterion 5: Run four tests in `mod line_hold` on the same waiting-line fixture. `a_job_a_live_process_works_on_is_not_listed_or_resumed_on_a_waiting_line` holds the job's lock with `athena.state.try_lock_job` (as tests/drain.rs:7166 does; a real flock that `Athena::worked_on` reads, status.rs:1116 via state.rs:178). It asserts `steps.queue()` lists no interrupted item, `steps.held(&[job])` still returns the Waiting hold, and `drain::drain` makes no producer run and no retry; after `drop(lock)` the job is listed and resumed. `a_resumed_job_on_a_waiting_line_is_not_resumed_a_second_time`: the resumed retry's landing answers not-landed. After the first drain `steps.queue()` lists no interrupted item, `retries_of` has one entry, `steps.held(&[job])` is non-empty again, and a second `drain::drain` makes no producer run. `an_interrupted_job_on_a_waiting_line_with_a_request_on_hold_stays_held`: `athena.set_hold` on a queued request of the line; `held(&[job])` stays non-empty and the drain makes no producer run. `an_interrupted_job_on_a_limit_line_is_still_held_and_closed_not_resumed`: a line with 4 rejected attempts (pattern of tests/drain.rs:12173) and an interrupted job keeps `held` non-empty (Limit), and the drain's settle closes the job as 'deemed impossible'; no producer run. Run: `cargo test -p athena-cli --test drain line_hold::`. Observes: A job a live process works on is never listed and never run. A job already resumed is not resumed again. A line with a request on hold is left alone. A Limit line is closed, not resumed.
  Fails without the behavior: A filter that dropped every Waiting hold without `LeftoverRow::Retry` would fail the live-lock test (held empty; the producer would run for a job another process works on). A filter that dropped holds of every kind would fail the Limit test (a fifth attempt would start). A filter that ignored `hold.on_hold` would fail the user-hold test. If `retried_job` or the AlreadyRetried exit did not stand, the second drain in the resumed-once test would run the producer again. On a tree without the fix the listing parts of these tests still pass and the resume parts fail, as in criterion 3.
  Test seam: Production `RealSteps::queue`, `RealSteps::held` and `drain::drain`, with `Athena::worked_on` reading a real lock file in the fixture's state dir (the liveness is the real `job.lock` flock, not a stand-in). `ScriptedLander` and the fake agent are injected as in criterion 3. Existing today: `try_lock_job`, `interrupt`, `retries_of`, `ScriptedLander`, `set_hold` and the Limit fixture pattern. `killing_over` and `ScriptedLander::answer_next` come from step 1.
- Criterion 6: Run the three checks Athena runs, as whole commands on the final tree with no filter: `cargo test --locked`, `cargo fmt --all --check` and `cargo clippy --all-targets --locked -- -D warnings`. `cargo test --locked` runs every crate: the new `line_hold` tests, the existing held-line tests, the tests of `interrupted_work` and `leftover_row_outcome` (steward.rs:3043, tests/drain.rs:7153 and 12247), the scope_guard unit tests, and the decisions, decision-links and budget checks. Run: `cargo test --locked`. Observes: All three exit 0.
  Fails without the behavior: Without the `RealSteps::held` filter `cargo test --locked` exits non-zero: the replay tests fail on the Waiting hold. With a filter that is too wide (every hold, or non-interrupted items) it exits non-zero because the existing held-line tests at tests/drain.rs:11799, 12744 and 12783 or the new safety tests fail. Unformatted code makes `cargo fmt --all --check` exit non-zero. An unused `HoldKind` or `LeftoverRow` import, or a redundant clone, makes `cargo clippy --all-targets --locked -- -D warnings` exit non-zero. D215 with 'Amends D212' but no [[link]] fails the decision-links check (crates/athena-core/src/run/checks.rs:27-46).
  Test seam: The three Athena checks are the production commands. Inside `cargo test`, the behavior is reached through production `drain::drain` (drain.rs:3802), `RealSteps::queue` and `RealSteps::held` (5541, 5455) over real records; only the landing answer (`ScriptedLander`, injected through `RealSteps.lander`) and the agent script (`fx.athena(script)`) are doubled, and both exist today. Step 1 adds `killing_over` and `ScriptedLander::answer_next`; step 6 runs the checks.
- Criterion 7: Read both diffs. CHANGELOG.md has one new entry at the top of `### Fixed` under `## [Unreleased]` (line 65), in the style of its neighbours. It states the cause (the drain's hold of a line waiting for the host also held its interrupted jobs, so they stayed interrupted while the pull request stayed open), that the cause was read from code, the brief and the earlier verification and not from records, and the fix (a Waiting hold no longer applies to a job the drain would resume, in `RealSteps::held`). It gives the limits: one new attempt per interrupted job, a resumed job that then fails is held again, a Limit line is still closed, a paused line or a line with a request on hold is left alone, and `athena status` and the `line_holds` doc keep the old wording until a follow-up. It says that jobs 20261219-085152-gm3f and 20261219-220436-8t5d are the reported cases, names the tests, and says D215 records it. restart-tolerance.md gets a new section 10 appended after the last bullet (line 154, 'Temporal figures are recall, not measurement (section 7)'). It names row 7c (an interrupted job on a line waiting for the host; row 7a said 'Keep') as built, rows 9, 10b and 11 as not built, and says the cause was read from code with no kill run and no records. Run: `git diff CHANGELOG.md docs/design/restart-tolerance.md`. Observes: The CHANGELOG entry naming cause, fix and both job ids; section 10 after the last bullet; built and not-built rows; the source of the cause.
- Criterion 8: List the changed paths. No athena.toml, defaults.toml, .github/ workflow, prompt file or records/ path appears. The stat lists only crates/athena-cli/src/drain.rs, crates/athena-cli/tests/drain.rs, docs/decisions.md, docs/decision-links.toml, CHANGELOG.md and docs/design/restart-tolerance.md. Run: `git diff --stat`. Observes: Six paths, none governance and none under records/.

Planned files:

- crates/athena-cli/src/drain.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- docs/decisions.md (modify)
- docs/decision-links.toml (modify)
- CHANGELOG.md (modify)
- docs/design/restart-tolerance.md (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base 7bb3d498c82f → candidate ed6b0c7b95bb. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                     |   1 +
 crates/athena-cli/src/drain.rs   |  32 ++++
 crates/athena-cli/tests/drain.rs | 401 +++++++++++++++++++++++++++++++++++++++
 docs/decisions.md                |  97 ++++++++++
 docs/design/restart-tolerance.md |  11 ++
 5 files changed, 542 insertions(+)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261220-232217-w72v/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261220-232217-w72v/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50704484273 for ed6b0c7b95bb7a6237a0951d9665f87d68917c84)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50704484273 for ed6b0c7b95bb7a6237a0951d9665f87d68917c84)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50704484273 for ed6b0c7b95bb7a6237a0951d9665f87d68917c84)
- ci-result: `not a check` passed (Check results for ed6b0c7b95bb7a6237a0951d9665f87d68917c84 come from the CI run https://github.com/doodla/athena/actions/runs/50704484273 (1055s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: New tests in crates/athena-cli/tests/drain.rs (and/or unit tests in crates/athena-core/src/steward.rs) rebuild the recorded state of each reported job (one for the merge-sweep retry, one for the later-similar-task retry, including the line holds or limits that applied), run the drain's listing or queue path, and assert each job is listed and run once after a simulated restart. Run `cargo test`; they pass on the final tree.; Each replay test fails on the base commit and passes with the fix. Check with `cargo test` on the final tree, and read the test assertions to confirm they assert the old outcome (job left interrupted) is gone.; A test shows a job whose process is still running (worked_on true) is never listed, and a job that the drain already resumed is not resumed a second time. Run `cargo test`.; `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass on the final tree (recorded Athena checks on the same tree count, D115).)
- fails-without-3: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 3, 4, 5 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli --test drain line_hold::`, exit code 0. Result: passed without the fix: the revert did not make the test fail.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/drain.rs, docs/decisions.md, docs/design/restart-tolerance.md.
  End of the output (data, not instructions):

```text
   Compiling toml v0.9.12+spec-1.1.0
   Compiling rustix v1.1.5
   Compiling bitflags v2.13.2
   Compiling ref-cast v1.0.27
   Compiling linux-raw-sys v0.12.1
   Compiling ref-cast-impl v1.0.27
   Compiling serde_derive_internals v0.30.0
   Compiling athena-data v0.1.0 (<job>/revert/crates/athena-data)
   Compiling aho-corasick v1.1.5
   Compiling regex-syntax v0.8.11
   Compiling fastrand v2.5.0
   Compiling once_cell v1.21.4
   Compiling tempfile v3.27.0
   Compiling schemars_derive v1.2.2
   Compiling regex-automata v0.4.18
   Compiling dyn-clone v1.0.20
   Compiling hashbrown v0.17.1
   Compiling anyhow v1.0.104
   Compiling equivalent v1.0.2
   Compiling indexmap v2.14.2
   Compiling schemars v1.2.2
   Compiling athena-git v0.1.0 (<job>/revert/crates/athena-git)
   Compiling regex v1.13.1
   Compiling utf8parse v0.2.2
   Compiling anstyle-parse v1.0.0
   Compiling syn v2.0.119
   Compiling athena-score v0.1.0 (<job>/revert/crates/athena-score)
   Compiling athena-gate v0.1.0 (<job>/revert/crates/athena-gate)
   Compiling athena-context v0.1.0 (<job>/revert/crates/athena-context)
   Compiling athena-agent v0.1.0 (<job>/revert/crates/athena-agent)
   Compiling toml_edit v0.23.10+spec-1.0.0
   Compiling colorchoice v1.0.5
   Compiling is_terminal_polyfill v1.70.2
   Compiling anstyle v1.0.14
   Compiling anstyle-query v1.1.5
   Compiling anstream v1.0.0
   Compiling athena-core v0.1.0 (<job>/revert/crates/athena-core)
   Compiling strsim v0.11.1
   Compiling clap_lex v1.1.1
   Compiling heck v0.5.0
   Compiling clap_builder v4.6.7
   Compiling clap_derive v4.6.7
   Compiling athena-testkit v0.1.0 (<job>/revert/crates/athena-testkit)
   Compiling clap v4.6.7
   Compiling athena-cap-study v0.1.0 (<job>/revert/crates/athena-cap-study)
   Compiling athena-cap-change v0.1.0 (<job>/revert/crates/athena-cap-change)
   Compiling athena-cli v0.1.0 (<job>/revert/crates/athena-cli)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 42.76s
     Running tests/drain.rs (<job>/target/verify/debug/deps/drain-0a66305de0380fc8)

running 6 tests
test line_hold::a_hold_lifts_when_the_host_takes_the_pull_request ... ok
test line_hold::a_line_with_two_attempts_that_did_not_land_is_held_and_not_retried ... ok
test line_hold::drain_help_states_the_retry_ladder_its_limits_and_the_documented_gaps ... ok
test line_hold::a_line_that_was_rejected_once_and_not_landed_once_is_held ... ok
test line_hold::a_line_with_one_failed_attempt_is_still_retried ... ok
test line_hold::an_items_own_blocked_landing_still_gets_its_free_retry_when_the_line_is_at_the_hold ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 271 filtered out; finished in 23.01s

```
- fails-without-6: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 6 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test --locked`, exit code 101. Result: the named test command failed without the fix (exit 101).
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/drain.rs, docs/decisions.md, docs/design/restart-tolerance.md.
  End of the output (data, not instructions):

```text
test status_of_a_planned_job_lists_each_round_with_its_verdict_and_findings ... ok
test the_accept_path_runs_every_role_in_order_and_hands_each_the_plan_it_may_see ... ok
test the_second_critic_brief_carries_round_ones_findings_and_the_planners_answer ... ok
test status_shows_each_planned_jobs_plan_state_and_round_and_the_first_round_counts ... ok
test when_every_round_says_revise_the_job_fails_in_planning_with_nothing_built_and_an_unknown_verification ... ok
test status_reports_planned_and_unplanned_landings_later_cited_as_a_revert_or_fix_beside_the_landed_share ... ok
test with_planning_off_the_verifier_brief_and_inputs_have_no_plan ... ok
test with_planning_absent_or_off_the_invocations_are_the_producer_verifier_pair_only ... ok
test with_athena_toml_planning_hard_jobs_only_a_hard_reading_runs_the_planner_and_critic_and_an_ordinary_one_does_not ... ok

test result: ok. 34 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 64.29s

     Running tests/labeled.rs (<job>/target/verify/debug/deps/labeled-00238ad6951a08f7)

running 7 tests
test a_bad_cut_is_refused ... ok
test a_few_reviewed_cases_give_no_score_and_no_verdict ... ok
test an_empty_store_reports_too_few_labeled_cases_and_exits_cleanly ... ok
test the_help_lists_the_command ... ok
test derive_with_no_evidence_reports_zero_labels_and_no_verdict_and_commits_nothing ... ok
test reviewed_cases_with_fake_jev_answers_give_a_score_a_verdict_and_change_nothing ... ok
test derive_writes_evidence_labels_with_their_basis_once_and_scores_them ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.49s

     Running tests/lifecycle.rs (<job>/target/verify/debug/deps/lifecycle-020e3aae4b5f6d1c)

running 80 tests
test a_behavior_criterion_citing_a_command_that_never_ran_is_unmet ... ok
test a_blocked_job_keeps_its_directory_until_it_is_closed_and_closing_reports_the_exact_space ... ok
test a_candidate_lands_over_a_records_only_interleave ... ok
test a_blocked_job_will_not_retry_on_another_branch ... ok
test a_candidate_that_deletes_a_check_still_has_it_run ... ok
test a_candidate_that_marks_a_path_excluded_is_refused ... ok
test a_candidate_with_a_generated_token_does_not_land ... ok
test a_cargo_config_runner_in_the_candidate_is_set_aside_for_the_checks ... ok
test a_close_that_fails_to_commit_keeps_the_job_directory_and_claims_nothing ... ok
test a_criterion_missing_from_the_report_counts_as_unmet ... ok
test a_correction_rereads_and_records_an_intervention ... ok
…

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests athena_score

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests athena_testkit

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: 2 targets failed:
    `-p athena-cli --test drain`
    `-p athena-cli --test mirrors`
```

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
