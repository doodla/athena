# Job 20261218-225245-paxg: verify "Merge green waiting pull requests between drain jobs"

## Request (verbatim)

> A pull request that turns green while the queue is running a job waits until the whole queue run ends before it merges. Pull request 727 had every check green at 18:59 UTC on 18 December and was still unmerged at 22:51 UTC, because the queue only looks at waiting merges when a run starts and when it ends, not between jobs. That delayed the fix it carried (urgent requests picked up at the next job) by hours. Merge a waiting pull request as soon as its checks are green, at least between jobs, so finished work is not held behind unrelated jobs.

## Reading (accepted by the user)

The drain sweeps unmerged verified jobs only at run start and run end (`Sweep::Start`/`Sweep::End` in crates/athena-cli/src/drain.rs). Add a between-waves sweep that looks once at each waiting pull request after every wave, so a green PR merges before the next job starts. The audience is Sri and the urgent requests that sit behind a long run.

Assumptions:
- Code survey: I read crates/athena-cli/src/drain.rs. `drain_with` calls `d.sweep_unmerged(Sweep::Start)` before `steps.queue()`. It then loops: `batches_for`, `run(d, ...)`, `steps.queue()` again, `d.prepare`. It calls `d.sweep_unmerged(Sweep::End)` after the loop. `sweep_unmerged` takes `Steps::unmerged()` and lands each job through `Drain::land`, with `once` set so a pending PR gets one look. The Sweep enum is at about line 1656. I did not read the records validation allow-list. The change adds no record or data file, so `check_record_file` and `AnyRecord` do not apply.
- Existing code: the change extends `Drain::sweep_unmerged`, the `Sweep` enum and the `drain_with` loop in crates/athena-cli/src/drain.rs, and the drain module docs (the 'A verified job's merge belongs to its state' bullet). It reuses `Steps::unmerged` and `Steps::land_once` and builds nothing new.
- Reading: 'between jobs' means after each wave in `drain_with`, which is one job under `drain` and up to `max_concurrency` under `drain_concurrent`. The sweep is a single non-blocking look (`once = true`), so a pending PR never delays the next job. A PR that is not yet green is left for the next sweep.
- Field meaning: no existing field, config key or CLI argument is reused. The new `Sweep` variant is internal. Its name goes in the sweep output line, for example 'drain      sweep (between): ...'.
- 'job' is used in the repository's sense: one attempt at a request, recorded under records/. The incident (PR 727 green at 18:59, unmerged at 22:51) is quoted as motivation only. Nothing in records/ is touched.
- A sweep stays blocked by the same rules as the others (`sweep_blocked`: stop request, a stop that ends the run, spent budget). Only the newest verified job of a line lands, as before.
- Environment: tests use the existing fake `Steps` in crates/athena-cli/tests/drain.rs. They need no network, GitHub access or CI workflow. No change to .github/workflows, athena.toml or defaults.toml is needed.

## Acceptance criteria

1. [behavior] A new test in crates/athena-cli/tests/drain.rs (or a unit test in drain.rs) drives `drain_with` with a fake `Steps`. Job A runs and a verified job B has a PR that turns green while A runs. The test asserts that B lands before the next queued job C starts, and that the output has a 'sweep (between)' line. Run `cargo test -p athena-cli` and check that it passes. The same test must fail with the between-wave sweep call removed.
2. [behavior] A second test shows that a still-pending PR at a between-wave sweep gets one look only and does not delay the next job, is not counted as a failure, and is not polled for a full window. Run `cargo test -p athena-cli`.
3. [behavior] The existing start and end sweep tests still pass unchanged. Run `cargo test` and `cargo clippy --all-targets`, and check `cargo fmt --check`.
4. [content] Grep of crates/athena-cli/src/drain.rs shows a `Sweep::Between` variant and a `d.sweep_unmerged(Sweep::Between)` call inside the `loop` in `drain_with`, after `run(d, ...)` and the stop check. `Sweep::name` covers the new variant, and the `once` computation in `sweep_unmerged` treats it as a single look.
5. [content] The drain module docs in crates/athena-cli/src/drain.rs, and `sweep_unmerged`'s doc comment, say that unmerged jobs are swept between waves as well as at start and end. They name the incident cause: the sweep ran only at run start and run end.
6. [content] CHANGELOG.md has a new entry for this change. A new appended entry in docs/decisions.md records the decision with a Provenance bullet. No existing decisions.md or records/ entry is edited.
7. [content] The change is limited to the deliverables. It does not touch athena.toml, defaults.toml, .github/workflows, or any prompt file.

## Expected deliverables

- crates/athena-cli/src/drain.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)
- docs/design/continuous-landing.md (modify)

## Out of scope

- Making an in-flight job's PR poll longer or shorter.
- Changing how checks are decided to be green.
- Merging in the middle of a job. The sweep runs only between waves.
- Changing landing rules, budgets or the plan order.
- Any change to athena.toml, defaults.toml or workflows.

## User defaults that apply

- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: Tests for the new sweep, with cargo test and clippy named as criteria.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: The criterion runs the drain loop end to end and checks that B lands before C starts.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The fix adds the missing look between jobs, not a one-off merge of PR 727.
- small: Prefer one focused change; size is a design choice, not a wish list. Here: One focused change in the drain.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 2)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: New test in `mod unmerged` of crates/athena-cli/tests/drain.rs, after the test at 11767. Requests, as distinct texts (distinct lines: `group_lines` joins only retry and same-text links, crates/athena-core/src/scope_guard.rs:181-217): B = WORDS, A = 'Add the first greeting to the README.', C = 'Add the second greeting to the README.'. Script the lander: B [Waiting, Waiting, Waiting, Landed], A [Landed], C [Landed]. Run 1 drains B alone (one wave, so no Between): calls [land B, land_once B], two B answers used (the 11553 pattern). Queue A and C and drain again. Expected run 2 calls from `SweepLander::take`: [land_once B (Start, third answer Waiting), land A, land_once B (Between before C's wave, fourth answer Landed), land C]; the End sweep finds nothing and asks no host. Assert `how_and_job` equals that list; assert with the call's third field (producer runs when asked) that call 1 is greater than call 0 and call 2 equals call 1, and call 3 is greater than call 2 (B merged after A's producer ran and before C's producer ran); assert `ui.all()` has a line starting `drain      sweep (between): 1 verified job(s)` that contains B's id; assert `report.landed == 3` and `landable(&fx,&athena)` is empty. The rating after B's landing does not stop the run: `SweepLander` reports no changed paths, so `outcome_landings` is 0 and `rate` returns None (drain.rs:3048-3058), the same path as the Start-sweep landing in the test at 11507. Run: `cargo test -p athena-cli --test drain a_pull_request_that_turns_green_while_a_job_runs_is_merged_before_the_next_job`. Observes: A pull request that is green by the time the first queued job ends is merged before the second queued job starts, and the output carries a 'sweep (between)' line.
  Fails without the behavior: With `d.sweep_unmerged(Sweep::Between)` removed, run 2's calls are [land_once B (start), land A, land C, land_once B (end)] and B lands last. The call-order assertion, the 'B landed before C's producer ran' producer-count assertion (call 3 greater than call 2) and the 'sweep (between)' output line assertion all fail. The two unit tests `a_waiting_pull_request_is_looked_at_once_between_waves_and_not_after_the_last_wave` and `the_between_sweep_leaves_a_blocked_job_a_failed_job_and_the_waves_own_job` (run with `cargo test -p athena-cli --lib unmerged_sweep`) fail too: the first would end with `land j-x` where the Between look should be.
  Test seam: Production entry `drain::drain` (-> `drain_with` -> `Drain::sweep_unmerged`) over `RealSteps` with the fake agent. Fake: the existing `SweepLander` (tests/drain.rs:11380), injected as `RealSteps.lander` by the existing `steps()` helper (11489); it only answers a script and writes the link file, while the sweep, its skip rules and the call order are production code. Guards: the loop reaches Between only when `batches` is not empty and no stop is set. The seam exists today (read); no step adds it.
- Criterion 2: Same fixture and texts as criterion 1, with B scripted [Waiting x5] and A, C [Landed]. Run 1 drains B alone: [land B, land_once B] uses two answers. Run 2 drains A and C: B stays pending. Expected run 2 calls: [land_once B (Start), land A, land_once B (Between, before C), land C, land_once B (End)]: three more answers, five in all. No Between look follows C, the last wave. Assert the exact call list; assert every call about B is `land_once`; assert call 2 (the Between look) has the same producer-run count as call 1 and call 3 (land C) a greater one; assert every `report.jobs` outcome is `passed`, `report.landed == 2` and `report.stop == Stop::QueueEmpty`; assert B's job line landing starts `waiting to merge`; assert exactly one note names B and contains 'still unmerged' (`note_once` text is the same across looks, drain.rs:2292-2295); assert exactly one `ui` line starts `drain      sweep (between)`; assert `landable` still lists B. The two unit tests in `mod unmerged_sweep` (drain.rs:9345) add the call-count checks on the `Sweeper` fake: `cargo test -p athena-cli --lib unmerged_sweep`. Run: `cargo test -p athena-cli --test drain a_pending_pull_request_gets_one_look_between_jobs_and_is_not_a_failure`. Observes: A still-pending pull request costs one non-blocking look per wave. The next job starts right after it, nothing is counted as a failure, and B stays listed for a later run.
  Fails without the behavior: If Between used the waiting `Steps::land`, a B call in run 2 would have kind `land` and the 'every B call is land_once' assertion fails. If a pending look were counted as a failure or ended the run, the 'all outcomes passed', `report.stop == Stop::QueueEmpty` and `report.landed == 2` assertions fail. If the call ran after the last wave, a sixth B look appears and B's script runs out (`SweepLander` answers NotLanded when its script is empty, tests/drain.rs:11435), so the five-call list and the `waiting to merge` assertion fail. If the sweep were removed, the call list has two B looks and no `sweep (between)` line.
  Test seam: Production entry `drain::drain` over `RealSteps` with the existing `SweepLander` and `steps()` helper (tests/drain.rs:11380, 11489); the decision to look once, the notes and the job lines are production code. The `Sweeper` unit tests call `drain` over the fake `Steps` in `mod unmerged_sweep` (drain.rs:9345-9468), which the new tests extend with two `#[test]` functions and no new fake. Both seams exist today (read).
- Criterion 3: Run `cargo test --locked`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo fmt --all --check`; no existing test is edited. Each existing test was traced against the real call position (top of the loop, before a second or later wave only, `unmerged()` read at that moment): (a) `mod unmerged` (tests/drain.rs:11506-11840): all drain one item per run or none (11507, 11553, 11616, 11737, 11791, 11817, 11698's second run), so no second wave and Between never runs; 11767: A is in wave 1, index >= `wave_from`, skipped, calls stay [land A, land C]; 11675 and 11698: before the second wave `unmerged()` lists A, whose line says `not landed` and whose index is >= `wave_from`, so skipped. (b) `mod line_hold` with `ScriptedLander` (11155, 11225, 11280, 11315): the second wave's Between lists A's newest job, whose line is `not landed` and in wave 1, so no call is added and `lander.calls()` stays 4 and 1. (c) Every other lander writes no open link (RecordingLander tests/drain.rs:2655 and tests/job_plan.rs:128, ConfigLander 3735, NoLander tests/focus.rs:134), so `landable_work` (crates/athena-core/src/steward.rs:643-666) lists only a blocked job, which Between skips. (d) The binary tests that run `athena drain` (tests/detach.rs:1045, 1209, 1225, 1236, 1254, 1302) queue one request (detach.rs:1010) and assert exit codes and markers. (e) The eight `Sweeper` tests (drain.rs:9478-9617): see decision 6; none has two queue items. (f) All other `Steps` fakes (drain.rs unit tests at 8131, 8730, 8739, 8765, 9162; `Stub` and the rest in tests/drain.rs) use the default `unmerged` (745), an empty list. The decision-log guard `the_decision_log_is_well_formed_and_only_appended_to` (crates/athena-cli/src/decisions.rs:250) and the CHANGELOG and decisions.md readers in crates/athena-core/tests/refusal_corpus.rs and crates/athena-core/src/reading.rs are part of this run. Run: `cargo test --locked`. Observes: All existing start-sweep and end-sweep tests pass unchanged, clippy is clean and fmt is clean.
  Fails without the behavior: Not a new-behavior check. It would fail if Between looked at the wave's own job: `a_job_a_landed_pull_request_carries_is_not_swept_again` (tests/drain.rs:11767) would gain a `land_once A` call before `land C`. It would fail if Between ran after the last wave: the `Sweeper` lists of the existing tests would be popped one ask early and `the_end_sweep_waits_once_and_a_job_that_waited_this_run_gets_one_look` (drain.rs:9535) would change its call list. It would fail if Between retried a blocked job: the `Sweeper` test (b) and the real-records tests with blocked jobs would show a `run` call.
  Test seam: The existing test targets (`cargo test --locked` runs crates/athena-cli/tests/drain.rs, the `unmerged_sweep` unit tests and the core tests that read CHANGELOG.md and docs/decisions.md) and the three checks Athena runs. They exist today.
- Criterion 4: The diff shows: the `Sweep::Between` variant; `Sweep::Between => "between"` in `Sweep::name`; `d.sweep_unmerged(Sweep::Between)` inside the `loop` in `drain_with`, after the `batches.is_empty() || d.stopped()` break and before `let mut now = batches.remove(0)`, so after the previous `run(d, ...)` and its stop check (3762-3765) and never after the last wave (the criterion's wording 'after run(d, ...)' is met in loop order: the call precedes the next wave and follows the previous `run`); a `once` expression that includes Between (`phase != Sweep::End || waited || ...`). Two new unit tests in `mod unmerged_sweep` drive `drain` with the `Sweeper` fake; run `cargo test -p athena-cli --lib unmerged_sweep`. Run: `git diff -- crates/athena-cli/src/drain.rs`. Observes: The variant, the name, the call site and the single-look rule exist and are the ones exercised; a blocked job is not retried between waves, a failed job and the wave's own job are not looked at again, and no sweep follows the last wave.
- Criterion 5: Read the diff. The module bullet (drain.rs:190-200) must say the drain sweeps three times (start, between waves, end) and name the cause: the sweep ran only at run start and run end, so a pull request that turned green during a long run waited for the run's end (pull request 727, green at 18:59 and unmerged at 22:51 UTC on 18 December). The same facts, shortened, go in the `sweep_unmerged` doc (2193-2207, with the Between rules: one look, blocked, not landed and the wave's own jobs skipped, not after the last wave), the `Landing::Waiting` comment (662-663), the `Steps::unmerged` doc (742-744) and the `Sweeper` fake's doc (9350). Then run `git diff -- crates/athena-cli/src/drain.rs` and confirm no remaining 'twice' or 'at the start and the end of a run' stands in these places. Run: `git diff -- crates/athena-cli/src/drain.rs`. Observes: The text names the cause and all three sweep points, and no stale statement of two sweeps remains.
- Criterion 6: CHANGELOG.md gains one new first bullet under `## [Unreleased]` / `### Fixed` (CHANGELOG.md:55-57) in the Request, Root cause, Fix, Trade-off, Tests shape of its neighbour, without the phrase '3 of the 3 cited jobs'. docs/decisions.md gains only added lines after the end of D207 (line 6488): `## D208 · ...` with Status, Case, Decision, Alternatives, Tradeoff, Reversal cost and a `- **Provenance:**` bullet naming the files read and the tests run, written 'Extends D207 in prose only; no link in docs/decision-links.toml' and with none of the words amends, supersedes, superseded by (grep the diff for them). Run `cargo test -p athena-cli the_decision_log_is_well_formed_and_only_appended_to` (crates/athena-cli/src/decisions.rs:250, the pinned prefix and the Provenance rule) and `cargo test -p athena-core --test refusal_corpus`, which reads CHANGELOG.md and docs/decisions.md; I cite no result from it. No existing entry, no docs/decision-links.toml line and nothing under records/ changes. Run: `git diff -- CHANGELOG.md docs/decisions.md`. Observes: The CHANGELOG entry and D208 exist, D208 has Provenance and no link-needing phrase, and the pinned prefix of the log is unchanged.
- Criterion 7: `git status` and `git diff --stat` list only crates/athena-cli/src/drain.rs, crates/athena-cli/tests/drain.rs, CHANGELOG.md, docs/decisions.md and docs/design/continuous-landing.md. No athena.toml, defaults.toml, .github/workflows, prompt file, docs/decision-links.toml or records/ path appears. The text added to CHANGELOG.md, docs/decisions.md and the design note names no person, machine or address (the boundary scan in xtask/tests/policy.rs fails a tracked file that does). Run: `git diff --stat`. Observes: The change set equals the deliverable list.

Planned files:

- crates/athena-cli/src/drain.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)
- docs/design/continuous-landing.md (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base 4a5cf357d0f7 → candidate 1c0a401e6ba2. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                      |   1 +
 crates/athena-cli/src/drain.rs    | 165 +++++++++++++++++++++++++++++++++-----
 crates/athena-cli/tests/drain.rs  | 140 ++++++++++++++++++++++++++++++++
 docs/decisions.md                 |  46 +++++++++++
 docs/design/continuous-landing.md |  17 +++-
 5 files changed, 344 insertions(+), 25 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261218-225245-paxg/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261218-225245-paxg/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50438993390 for 1c0a401e6ba24f9572c6e10914fb000aaabb69b0)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50438993390 for 1c0a401e6ba24f9572c6e10914fb000aaabb69b0)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50438993390 for 1c0a401e6ba24f9572c6e10914fb000aaabb69b0)
- ci-result: `not a check` passed (Check results for 1c0a401e6ba24f9572c6e10914fb000aaabb69b0 come from the CI run https://github.com/doodla/athena/actions/runs/50438993390 (847s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: The existing start and end sweep tests still pass unchanged. Run `cargo test` and `cargo clippy --all-targets`, and check `cargo fmt --check`.)
- fails-without-1: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 1 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli --test drain a_pull_request_that_turns_green_while_a_job_runs_is_merged_before_the_next_job`, exit code 101. Result: the named test command failed without the fix (exit 101).
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/drain.rs, docs/decisions.md, docs/design/continuous-landing.md.
  End of the output (data, not instructions):

```text
replay     no replay: no accepted readings in the history
verifier   claude-opus-5-5 · 0s · $0.01 · pass
landed     7da5141c7296 "Add a greeting to the README" on main
reclaimed 122.9 KB
code health  1 file(s) measured, 0 structural pass request(s) queued
code health  baseline set at 1 landings; the first design review is due 10 landings later
drain      20261219-035549-seqs → 20261219-035549-seqs (passed)
drain      20261219-035549-seqs waiting to merge: its checks have not finished
plan       20261219-035549-seqs passed over: waiting to merge: its checks have not finished
drain      sweep (end): 1 verified job(s) with an unmerged pull request: 20261219-035549-seqs
drain      20261219-035549-seqs waiting to merge: its checks have not finished
hestia     backfill: 0 repeated cause(s) · queued 0 · re-queued 0 · priority set 0 · skipped 0
hestia     evidence labels: 0 derived · 0 already derived · 0 reviewed by a person · 0 without evidence
hestia     spec: 0 requirement(s) without a mechanism or a valid measure · queued 0 · already open 0 · left for a later pass 0
drain      sweep (start): 1 verified job(s) with an unmerged pull request: 20261219-035549-seqs
drain      20261219-035549-seqs → 20261219-035549-seqs (passed)
drain      20261219-035549-seqs waiting to merge: its checks have not finished
reading    20261219-035555-0yvy · claude-sonnet-5-5 reads the request (reading 1)
dispatched 20261219-035555-0yvy · prediction commit 1756b8117a32
baseline   fmt ok · test ok
producer   claude-haiku-5-5 · 0s · $0.01 · 1 commands run
candidate  CHANGELOG.md (modified), README.md (modified) · fingerprint sha256:9b2f54dc5b6…
ci         CI branch push is skipped because there is no GitHub origin
checks     fmt ok · test ok (1 tests) (0s)
replay     no replay: the driver is a fake, so nothing is built
verifier   claude-opus-5-5 · 0s · $0.01 · pass
landed     185e72eab764 "Add a greeting to the README" on main
reclaimed 225.3 KB
code health  1 file(s) measured, 0 structural pass request(s) queued
drain      20261219-035555-0yvy → 20261219-035555-0yvy (passed)
drain      20261219-035555-0yvy landed but changed nothing the explainer is built from
reading    20261219-035556-1fhw · claude-sonnet-5-5 reads the request (reading 1)
dispatched 20261219-035556-1fhw · prediction commit 2b05820b3cb9
baseline   fmt ok · test ok
producer   claude-haiku-5-5 · 0s · $0.01 · 1 commands run
candidate  CHANGELOG.md (modified), README.md (modified) · fingerprint sha256:202c33db8c9…
ci         CI branch push is skipped because there is no GitHub origin
checks     fmt ok · test ok (1 tests) (0s)
replay     no replay: the driver is a fake, so nothing is built
verifier   claude-opus-5-5 · 0s · $0.01 · pass
landed     39230f037e95 "Add a greeting to the README" on main
reclaimed 331.8 KB
code health  1 file(s) measured, 0 structural pass request(s) queued
drain      20261219-035556-1fhw → 20261219-035556-1fhw (passed)
drain      20261219-035556-1fhw landed but changed nothing the explainer is built from
drain      sweep (end): 1 verified job(s) with an unmerged pull request: 20261219-035549-seqs
drain      20261219-035549-seqs landed but changed nothing the explainer is built from
  left: [("land_once", "20261219-035549-seqs"), ("land", "20261219-035555-0yvy"), ("land", "20261219-035556-1fhw"), ("land_once", "20261219-035549-seqs")]
 right: [("land_once", "20261219-035549-seqs"), ("land", "20261219-035555-0yvy"), ("land_once", "20261219-035549-seqs"), ("land", "20261219-035556-1fhw")]
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    unmerged::a_pull_request_that_turns_green_while_a_job_runs_is_merged_before_the_next_job

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 250 filtered out; finished in 15.02s

error: test failed, to rerun pass `-p athena-cli --test drain`
error: 1 target failed:
    `-p athena-cli --test drain`
```
- fails-without-2: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 2 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli --test drain a_pending_pull_request_gets_one_look_between_jobs_and_is_not_a_failure`, exit code 101. Result: the named test command failed without the fix (exit 101).
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/drain.rs, docs/decisions.md, docs/design/continuous-landing.md.
  End of the output (data, not instructions):

```text
replay     no replay: no accepted readings in the history
verifier   claude-opus-5-5 · 0s · $0.01 · pass
landed     0b93e8cd87a0 "Add a greeting to the README" on main
reclaimed 122.9 KB
code health  1 file(s) measured, 0 structural pass request(s) queued
code health  baseline set at 1 landings; the first design review is due 10 landings later
drain      20261219-035605-e1pb → 20261219-035605-e1pb (passed)
drain      20261219-035605-e1pb waiting to merge: its checks have not finished
plan       20261219-035605-e1pb passed over: waiting to merge: its checks have not finished
drain      sweep (end): 1 verified job(s) with an unmerged pull request: 20261219-035605-e1pb
drain      20261219-035605-e1pb waiting to merge: its checks have not finished
hestia     backfill: 0 repeated cause(s) · queued 0 · re-queued 0 · priority set 0 · skipped 0
hestia     evidence labels: 0 derived · 0 already derived · 0 reviewed by a person · 0 without evidence
hestia     spec: 0 requirement(s) without a mechanism or a valid measure · queued 0 · already open 0 · left for a later pass 0
drain      sweep (start): 1 verified job(s) with an unmerged pull request: 20261219-035605-e1pb
drain      20261219-035605-e1pb → 20261219-035605-e1pb (passed)
drain      20261219-035605-e1pb waiting to merge: its checks have not finished
reading    20261219-035611-ejdf · claude-sonnet-5-5 reads the request (reading 1)
dispatched 20261219-035611-ejdf · prediction commit fb1c72ef210d
baseline   fmt ok · test ok
producer   claude-haiku-5-5 · 0s · $0.01 · 1 commands run
candidate  CHANGELOG.md (modified), README.md (modified) · fingerprint sha256:9b2f54dc5b6…
ci         CI branch push is skipped because there is no GitHub origin
checks     fmt ok · test ok (1 tests) (0s)
replay     no replay: the driver is a fake, so nothing is built
verifier   claude-opus-5-5 · 0s · $0.01 · pass
landed     ed4837f45d65 "Add a greeting to the README" on main
reclaimed 225.3 KB
code health  1 file(s) measured, 0 structural pass request(s) queued
drain      20261219-035611-ejdf → 20261219-035611-ejdf (passed)
drain      20261219-035611-ejdf landed but changed nothing the explainer is built from
reading    20261219-035611-twgz · claude-sonnet-5-5 reads the request (reading 1)
dispatched 20261219-035611-twgz · prediction commit db5297a61312
baseline   fmt ok · test ok
producer   claude-haiku-5-5 · 0s · $0.01 · 1 commands run
candidate  CHANGELOG.md (modified), README.md (modified) · fingerprint sha256:202c33db8c9…
ci         CI branch push is skipped because there is no GitHub origin
checks     fmt ok · test ok (1 tests) (0s)
replay     no replay: the driver is a fake, so nothing is built
verifier   claude-opus-5-5 · 0s · $0.01 · pass
landed     a1a5ed6f8b15 "Add a greeting to the README" on main
reclaimed 331.8 KB
code health  1 file(s) measured, 0 structural pass request(s) queued
drain      20261219-035611-twgz → 20261219-035611-twgz (passed)
drain      20261219-035611-twgz landed but changed nothing the explainer is built from
drain      sweep (end): 1 verified job(s) with an unmerged pull request: 20261219-035605-e1pb
drain      20261219-035605-e1pb waiting to merge: its checks have not finished
  left: [("land_once", "20261219-035605-e1pb"), ("land", "20261219-035611-ejdf"), ("land", "20261219-035611-twgz"), ("land_once", "20261219-035605-e1pb")]
 right: [("land_once", "20261219-035605-e1pb"), ("land", "20261219-035611-ejdf"), ("land_once", "20261219-035605-e1pb"), ("land", "20261219-035611-twgz"), ("land_once", "20261219-035605-e1pb")]
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    unmerged::a_pending_pull_request_gets_one_look_between_jobs_and_is_not_a_failure

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 250 filtered out; finished in 13.84s

error: test failed, to rerun pass `-p athena-cli --test drain`
error: 1 target failed:
    `-p athena-cli --test drain`
```
- fails-without-3: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 3 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test --locked`, exit code 101. Result: the named test command failed without the fix (exit 101).
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/drain.rs, docs/decisions.md, docs/design/continuous-landing.md.
  End of the output (data, not instructions):

```text
test the_reader_headroom_rows_equal_the_budget_figures_and_name_shared_files ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s

     Running tests/code_health_hooks.rs (<job>/target/verify/debug/deps/code_health_hooks-cf2a9ea0ed6e5d1b)

running 3 tests
test status_shows_the_code_health_table_with_the_oversized_file_marked ... ok
test a_rejected_job_queues_nothing ... ok
test a_landed_job_is_followed_by_one_structural_pass_request_for_the_oversized_file ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 8.89s

     Running tests/cutover_fixture.rs (<job>/target/verify/debug/deps/cutover_fixture-30449fe0d3b38348)

running 4 tests
test the_old_way_job_landed_with_its_trailers_and_was_read_dispatched_and_verified ... ok
test the_fixture_has_a_bare_remote_a_bootstrap_commit_and_names_the_cutover_job ... ok
test c0_resolves_from_the_cutover_landing_and_the_import_and_exempt_record_are_on_the_records_branch ... ok
test the_history_and_attribution_checks_pass_on_the_fixtures_main ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 11.88s

     Running tests/design_surface.rs (<job>/target/verify/debug/deps/design_surface-ef079fe46405a26b)

running 2 tests
test the_inventory_at_head_lists_every_command_in_help_and_every_section_athena_toml_uses ... ok
test the_inventory_at_head_is_identical_when_computed_twice ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.36s

     Running tests/detach.rs (<job>/target/verify/debug/deps/detach-dec19af9c895fd74)

running 18 tests
test a_job_survives_the_death_of_its_launcher ... ok
test a_second_drain_is_refused_while_one_is_live ... ok
test a_refusal_before_the_reading_exits_1_at_once_and_starts_no_worker ... ok
test drain_starts_a_detached_session_leader_worker_and_returns ... ok
test a_flag_worker_reads_a_queued_job_and_runs_it_but_a_user_worker_only_reads_it ... ok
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
