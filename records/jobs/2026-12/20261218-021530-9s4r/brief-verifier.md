# Job 20261218-021530-9s4r: verify "Pick up verified, unmerged jobs in the drain's work list"

## Request (verbatim)

> Priority: high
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
> Seen 2 time(s) in 2 jobs. The introspections that record it:
> Introspection 20261217-235418-r35h (job 20261216-121029-kr5f); prevention it proposed: At the start of every drain run, and again before it ends, sweep for jobs that are verified with an open pull request whose required checks are green. Merge each through the normal land path before taking new work. Surface any such job olde...
> Introspection 20261218-021514-9ey3 (job 20261217-162035-bhbx); prevention it proposed: At drain start, and on a regular cadence, sweep for verified jobs whose PR is open and not merged. Re-check each one's mergeability and land it when it is clean. If it is conflicted, rebase it or flag it to the person running Athena. Show a...
> 
> Acceptance:
> - The root cause is named in the change description and fixed where it originates, not at one instance
> - A test fails without the change and passes with it, for the cause and not only for one job
> - fmt, clippy and test pass
> 
> Files: crates/

## Reading (accepted by the user)

Root cause: the drain merges only jobs it started in that run. A job that passed verification and is waiting on its pull request (Landing::Waiting, or Blocked) is in none of approved_work, queued_work or interrupted_work, so later runs never merge it. Fix at the work-list source: list those jobs, land them through the normal land path before new work, and merge when the PR is green. Audience: the person running the drain, who sees the PR merge without a manual `athena go`.

Assumptions:
- Code survey: read crates/athena-cli/src/drain.rs (queue() at ~4991-5047 builds items from steward::approved_work, queued_work and interrupted_work; attempts() ~2129 and land() ~2058 carry a passed job to Steps::land, which returns Landed, NotLanded or Waiting), crates/athena-core/src/steward.rs (queued_work 408 admits only Queued or Proposed; interrupted_work 474 only Dispatched with no process), and crates/athena-core/src/store.rs JobState (Blocked is verified but unlanded). Records validation is untouched: no new record or data file is added, so check_record_file and AnyRecord do not apply. The property is measured on real records: a verified job with an unmerged PR appears in the next run's work list and lands.
- Term mapping: 'verified job with a green, unmerged pull request' means a job whose final verdict is pass and which is not Closed. It is Blocked, or Dispatched with a passed verdict and no landed record. I assume the code identifies this from records (verdict plus no closing record) and not from a new field. If the PR state is only readable through the Steps landing call, the work item is listed and Steps::land decides.
- The work-list builder gains a landable_work function in steward.rs. The drain lists those items first, before new work, and marks them as already read and verified so they go straight to land and are not re-run. Landing.Waiting keeps its meaning (checks pending, retry later). A conflicted PR goes through the existing rebase and recheck path, or ends NotLanded with a surfaced reason.
- Refusal rate: this adds no reading refusal rule and tightens none. It only adds work to the list, so no share of past readings is refused.
- Environment: no workflow, push or PR access is added to the code beyond what Steps::land already uses; tests use the existing fake Steps and a seeded records repo.
- No governance file (athena.toml, defaults.toml, workflows) needs a change. Prompt files are not edited, since the reader prompt has 2 tokens left.
- No earlier job is retried here. Jobs 20261216-121029-kr5f and 20261217-162035-bhbx are cited only as evidence of the failure. Their landed changes (misread reread, docs/design/hades.md) stay as they are, and their verifier findings are not this job's work.

## Acceptance criteria

1. [content] The change description names the root cause: a merge is tied to the drain run that started the job's pull request, because the work list built at run start (steward::approved_work, queued_work, interrupted_work) never includes a verified, unmerged job. The fix is in the work-list builder, crates/athena-core/src/steward.rs, and its use in crates/athena-cli/src/drain.rs queue(), not in one job.
2. [behavior] A test on real records (not a fixed-queue double) seeds a job that is verified and not closed (Blocked or passed-unlanded) and runs `cargo test`. It asserts that the new steward work-list function lists the job and that a drain run lands it before queued work. The test fails when the new list is removed.
3. [behavior] A drain test shows a verified job whose Steps::land returns Waiting is not marked failed and is listed again by the next run, and one that returns Landed is merged once. Run with `cargo test`; the recorded test check must pass.
4. [behavior] A test shows a job already Closed, a landed job, and a job that still has an unfinished attempt are not listed by the new function. This shows no double merge and no re-run of verified work. Run with `cargo test`.
5. [content] The sweep runs at drain start and again before the run ends. The diff in crates/athena-cli/src/drain.rs shows both call sites. A job that stays unlanded surfaces as a note in the run report with its job id.
6. [content] CHANGELOG.md has a new entry stating only what the diff does. The root cause is recorded in a new appended decision in docs/decisions.md with a Provenance bullet, without editing any existing decision.
7. [behavior] The recorded fmt (cargo fmt --check), clippy and test checks pass on the final tree, and the existing drain tests still pass.

## Expected deliverables

- crates/athena-core/src/steward.rs (modify)
- crates/athena-cli/src/drain.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)
- crates/athena-core/src/store.rs (modify)

## Out of scope

- Changing athena.toml, defaults.toml or workflows
- Editing existing entries of docs/decisions.md or anything under records/
- Editing any prompt file
- Re-opening the landed work of jobs 20261216-121029-kr5f and 20261217-162035-bhbx, or their verifier findings (the misread reread messages, the Hades queue-order doc)
- Adding any new refusal rule for readings
- Auto-resolving conflicted PRs beyond the existing rebase and recheck path

## User defaults that apply

- rust: All code is Rust. Non-Rust files appear only where a platform requires them, and each is listed with its reason. Here: Fix and tests are Rust, in crates/.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: A test fails without the change; fmt, clippy and test must pass.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: Fixed in the work-list builder, not for one job.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: Criteria run the drain and records path and check a merge, not wiring.
- small: Prefer one focused change; size is a design choice, not a wish list. Here: One focused change to the work list and drain.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 4)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: Read the diff. The doc comments on `steward::landable_work` and `landable_from`, the module paragraph near drain.rs:179, the rewritten `Landing::Waiting` doc (drain.rs:645-649, which now says 'the end-of-run sweep looks once more and the next run's start sweep lands it'), the CHANGELOG entry and D207 each state the root cause: a merge is tied to the drain run that started the job's pull request, because the work list built at run start (`approved_work`, `queued_work`, `interrupted_work`) never lists a verified, unmerged job. Each also says the new list is used in `RealSteps::unmerged` and `drain_with`, not in `queue()`, and why, and that 'closed' and 'landed' mean taken by the host (scope_guard.rs:1033-1036). Run: `git diff -- crates/athena-core/src/steward.rs crates/athena-cli/src/drain.rs CHANGELOG.md docs/decisions.md`. Observes: The root-cause sentence appears in all four places. The code change is in the work-list builder (store.rs, steward.rs) and the drain's two sweep call sites, with no job id or job-specific path. `queue()` and scope_guard.rs have no diff.
- Criterion 2: Test `unmerged::a_verified_job_with_an_unmerged_pull_request_is_listed_and_landed_before_queued_work` (tests/drain.rs, new `mod unmerged`) uses `Fixture::new()` and a real `Athena`. Drain 1: one queued request A; `SweepLander` answers Waiting, so A is Closed(Landed) with an Open link (the original failure). It asserts `athena.landable_work(&records)` lists A with `blocked == false`. A request B is then queued. Drain 2: the lander answers Landed for A and B. It asserts the lander's call order is A then B, that the producer-run count `SweepLander` read at A's call equals the count before B was queued (A landed before B's work started), `report.jobs[0].job == A`, `report.landed == 2`, and `landable_work` is empty afterwards. Core test `unmerged_work_lists_a_blocked_verified_job_and_an_open_unlanded_one` (steward.rs) covers Blocked on in-memory records through `landable_from`. Inline test `unmerged_sweep::a_blocked_job_is_run_then_landed` covers the sweep's Blocked branch with a fake `Steps`. Finding-2 test `unmerged::a_held_line_whose_retry_ended_waiting_is_landed_by_the_next_drain` uses the `line_hold` fixture shape: the first job is rejected, the retry passes and ends Waiting, so `steps.held` reports the line held; the next drain lands the retry job with one lander call and `steps.held` is then empty. Run: `cargo test --locked unmerged`. Observes: The verified, unmerged job is listed from real records and the drain lands it before new work, including on a line the hold would refuse to read or run. A Blocked verified job is listed, run, then landed.
  Fails without the behavior: With `landable_work` removed, or `Steps::unmerged` left at its default empty list, the job is not listed, the lander is not asked for it first, and the list, order and `report.landed` assertions fail. If the sweep ran after new work, the producer-run count at its call would differ.
  Test seam: Production entry points: `Athena::landable_work`, `RealSteps::unmerged` and `drain::drain` into `drain_with` (exists, drain.rs:3371, 3439; the first two added by steps 3 and 4). Fixture: `Fixture`/`Athena` with `Scenario::default().script()` wrapped by `numbered` (tests/drain.rs:11100, made `pub(super)` by step 7), and `phased` for the rejecting first job (exists, used at 11229). Double: `SweepLander` (step 7), a `Lander` impl injected as `RealSteps { lander }` (field exists, drain.rs:4753). It answers `Landing` values from a queue, records `land` and `land_once` calls in order with the producer-run count read from `scenario.invocations` (an `Arc` that exists, tests/drain.rs:11158), and writes the Open or Landed link as ScriptedLander does (tests/drain.rs:11073-11087). Listing, order, line choice and the Waiting rule are production code. The inline fake `Steps` follows the `World` pattern (drain.rs:7662) and overrides `unmerged`, `run`, `land`, `land_once` (step 6).
- Criterion 3: Test `unmerged::a_waiting_job_is_not_failed_and_is_listed_again_and_a_landed_one_is_merged_once`. Start from one real job A, Closed(Landed) with an Open link (made by a first drain), and no other work. Drain 1 (lander answers Waiting twice): assert `report.landed == 0`, no job line has outcome 'failed', exactly one job line for A, exactly one `Report.notes` entry naming A's id and 'unmerged', `stop == QueueEmpty`, and the lander saw one `land_once` call (start sweep) and one `land_once` call (end sweep, since A's line already waited a full poll in this run's attempts; finding 6) and `land` once from `attempts`. `landable_work` still lists A. Drain 2 (lander answers Landed): `report.landed == 1` and one lander call (`land_once`). Drain 3: zero lander calls and `landable_work` empty. A further case: a job that was never polled in the run gets `land` (full wait) once at the end sweep, and a second such job gets `land_once` after the first ended Waiting. The pinned `land_pr` link behavior (gh/tests.rs:1782, 1953 Landed after a merge; 4595-4606 Open when not merged) is why the double's link write is faithful. The whole `cargo test --locked` run is the recorded test check and must pass. Run: `cargo test --locked unmerged`. Observes: A Waiting answer leaves no failure and no record change, and the job is listed again in the next run. A Landed answer merges it once and it is not listed again. The end sweep makes no second full wait for a job that waited this run.
  Fails without the behavior: Without the sweep the lander is never called and the call-count and note assertions fail. If a Waiting answer counted as a failed attempt, a job line with outcome 'failed' or a second landing call would appear. If `landable_from` ignored a Landed link, drain 3 would call the lander again.
  Test seam: Production entry points: `drain::drain` into `drain_with`'s two sweeps (step 5), `Drain::land` with `once` (step 4), `RealSteps::land` (exists, drain.rs:5274). Double: `SweepLander` (step 7). `Report.notes` and `Report.jobs` exist (drain.rs:1326, 1843). `Lander` exists (drain.rs:3849).
- Criterion 4: Core test `unmerged_work_leaves_out_landed_closed_unfinished_carried_and_other_channel_jobs` (steward.rs; `add_request_job` at steward.rs:2588 extended with an outcome state, a Verification with `final_verdict: Pass` built from the field list at gate_counts.rs:276-292 (that builder gives Fail; its module path and visibility were not checked), and the `open` map) asserts the exact list from `landable_from`. Listed: a Closed(Landed) job with an Open link and a Blocked verified job on `cli`. Not listed: a Closed(Landed) job with a Landed link, one with a MergedUnverified link, one with a JobLanding record, one a Landed link carries (including a chain A under B under C), one whose line has a later accepted attempt, a Dispatched job with a passing verification, Closed(Failed), Closed(Rejected), Closed(Abandoned), a Queued job, a Blocked job on channel `web`, and a Blocked job with no passing verification. An older candidate on a line with a newer one appears only in the newer one's `also`. Drain tests on real records: (a) `unmerged::a_line_taken_by_a_later_landing_is_not_listed_in_the_next_drain`: A and C ask the same words, lander answers [NotLanded, NotLanded, Landed]; drain 1 leaves A unlanded twice and lands C; drain 2 makes no lander call. (b) `unmerged::a_held_line_gets_one_landing_and_a_note_for_each_other_job`: two same-words requests that both end unlanded (the `line_hold` fixture shape, two requests only); `steps.held` reports the line held; drain 2's lander answers [Landed]; exactly one lander call, for the newest job; the older job has one note with its id; `steps.held` is empty afterwards; drain 3 makes no call. (c) `unmerged::a_job_a_landed_pull_request_carries_is_not_swept_again`: the double writes C's Landed link with `base_jobs: [A]`; no call for A. (d) `unmerged::closed_landed_and_unfinished_jobs_are_not_listed_or_landed`: the realistic-branch fixture: a job `go` left Closed(Landed) with a Landed link, a job closed by `athena.close` (intervention commit), a queued request (records-only commit), a job whose link the test sets MergedUnverified, and one Open candidate; `landable_work` lists exactly the candidate and a drain makes one lander call. (e) `unmerged::a_job_not_landed_in_this_run_is_not_swept_again_at_its_end`: a job that ends NotLanded in `attempts` gets no extra call at the end sweep. The existing `line_hold` tests (tests/drain.rs:11155-11338) stay green unchanged. Run: `cargo test --locked unmerged`. Observes: A job taken by the host, a MergedUnverified job, a Closed(Failed, Rejected or Abandoned) job, a job with an unfinished attempt, a carried job and a job on a done line are not listed or landed. A line with several candidates gets one landing. There is no double merge and no re-run of verified work. A job that failed to land in this run is not tried again in it.
  Fails without the behavior: Without the state, link, landing-record, MergedUnverified, carried, done-line and one-per-line filters, the Landed-link, JobLanding, MergedUnverified, Dispatched, Failed, carried, done-line and older-candidate jobs would be listed or landed and the exact-list and call-count assertions fail. Without the same-run skip, `line_hold`'s `lander.calls()` assertions (4, 1, 4) fail.
  Test seam: Production entry points: `steward::landable_from` (pure, called with test maps in the same shape as `interrupted_work`'s inputs, steward.rs:474), `Athena::landable_work` and `RealSteps::unmerged` (steps 3 and 4). Real `Fixture`/`Athena`, `athena.close` (exists, manage.rs:74; used at tests/drain.rs:6262) and `store_link`/`load_link` (exist, used at tests/drain.rs:11087, 11332-11336). The double is `SweepLander`, which only answers and writes links. Line, carried, MergedUnverified and same-run filters are production code. `mod line_hold`'s `numbered`, `Lines` (with its methods) and `WORDS` are made `pub(super)` (step 7) so the sibling module reuses them.
- Criterion 5: Read `git diff -- crates/athena-cli/src/drain.rs` for two call sites of `sweep_unmerged` in `drain_with`: the first after `steps.in_flight()` and before `let view = steps.queue()?` (about drain.rs:3454-3457); the second after the wave loop and before `d.sweep(&view, &plan, &wave)` (about 3578-3579), skipped on the five stops of decision 1. The test of criterion 3 asserts the note: one `Report.notes` entry naming the job id for a job that stays unlanded, and one lander call per sweep. `unmerged::a_concurrent_drain_sweeps_at_both_ends` asserts the same through `drain::drain_concurrent(&steps, limits, &lines, 2)` (exists, drain.rs:3384; used at tests/drain.rs:9971). Inline test `unmerged_sweep::the_end_sweep_waits_once` asserts the first never-polled Waiting job gets `land`, a job that already waited gets `land_once`, and the rest get `land_once`. Inline test `unmerged_sweep::the_end_sweep_does_not_run_after_a_requested_stop` asserts the stop rule. Run: `cargo test --locked unmerged`. Observes: Two call sites are in the diff. A job that stays unlanded appears in the run report's notes with its job id, in `drain` and `drain_concurrent` alike.
  Fails without the behavior: With only the start sweep, the end-sweep call count is 0, not 1, and the test fails. With no note, the notes assertion fails. With the sweep only in `drain`, the concurrent test fails.
  Test seam: Production entry points: `drain_with` via `drain::drain` and `drain::drain_concurrent` (exist). The double is `SweepLander` and the fake `Steps` (steps 6 and 7). Notes are read from `Report.notes` (exists, drain.rs:1326).
- Criterion 6: Read the diff. CHANGELOG.md gets one entry under [Unreleased] / Added, in the style of the entries near CHANGELOG.md:12-22. It states only what the diff does: `landable_work`, `Steps::unmerged` and `land_once`, the two sweeps, one look at the start and at most one full wait at the end, one landing per line, left out are carried, done-line, MergedUnverified and not-Open jobs, the end sweep skips jobs that failed to land in the run, notes with job ids, the root cause, that `queue()` is unchanged, that 'closed' and 'landed' mean taken by the host, and 'no refusal rule added; 0% of past accepted readings newly refused'. docs/decisions.md gets one appended section `## D207 · …` after the last decision (confirm the number with Grep `^## D2` first), modelled on D205 and D206, with a Provenance bullet, the root cause, decisions 1 to 11 in short, the corrected statement that a behind-base pull request ends NotLanded with the host's refusal because `RealSteps` does not override `Steps::rebase` (drain.rs:823), and the `early_run_wait` exception. Run: `git diff -- CHANGELOG.md docs/decisions.md`. Observes: The entry and D207 exist. The decisions.md diff has no removed lines. `cargo test --locked` runs the repository's decision-log checks (xtask).
- Criterion 7: Run the three recorded checks on the final tree (the verifier runs each as its own command). The existing drain tests keep passing because `Steps::unmerged`, `Steps::land_once` and `Lander::land_once` have default bodies, so every `impl Steps` (tests/drain.rs:130, 1910, 7345, 8271, 9351, 9876, 10548; drain.rs:4887, 5578, 5648, 5770, 5857, 5969, 7091, 7662, 8683) and every `impl Lander` (tests/drain.rs:2655, 3735, 11064; tests/focus.rs:134; tests/job_plan.rs:128; drain.rs:3861) compiles unchanged. No `LinkState` variant is added, so display.rs:641 and drain.rs:4935 are untouched. scope_guard.rs, pr.rs and gh/ are not edited. Run: `cargo fmt --all --check && cargo clippy --all-targets --locked -- -D warnings && cargo test --locked`. Observes: `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked` all exit 0, with the `line_hold` tests, the gh tests and the rebuild tests (tests/drain.rs:2110, 2174) unchanged.
  Fails without the behavior: A compile break in an `impl Steps` or `impl Lander`, a changed `lander.calls()` in `line_hold`, or a clippy lint would fail a check.
  Test seam: The checks themselves. The default-method seam exists in the `Steps` trait (drain.rs:695-889) and the `Lander` trait (drain.rs:3849-3851).

Planned files:

- crates/athena-core/src/store.rs (modify)
- crates/athena-core/src/steward.rs (modify)
- crates/athena-cli/src/drain.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base 0677cd408322 → candidate 4eb65eeb806b. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                      |   1 +
 crates/athena-cli/src/drain.rs    | 605 +++++++++++++++++++++++++++++++++++---
 crates/athena-cli/tests/drain.rs  | 501 ++++++++++++++++++++++++++++++-
 crates/athena-core/src/steward.rs | 416 ++++++++++++++++++++++++++
 crates/athena-core/src/store.rs   |   9 +
 docs/decisions.md                 |  65 ++++
 6 files changed, 1553 insertions(+), 44 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261218-021530-9s4r/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261218-021530-9s4r/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50306078695 for 4eb65eeb806be817dd22586e7c8ba13243f3c1d9)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50306078695 for 4eb65eeb806be817dd22586e7c8ba13243f3c1d9)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50306078695 for 4eb65eeb806be817dd22586e7c8ba13243f3c1d9)
- ci-result: `not a check` passed (Check results for 4eb65eeb806be817dd22586e7c8ba13243f3c1d9 come from the CI run https://github.com/doodla/athena/actions/runs/50306078695 (1041s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: A test on real records (not a fixed-queue double) seeds a job that is verified and not closed (Blocked or passed-unlanded) and runs `cargo test`. It asserts that the new steward work-list function lists the job and that a drain run lands it before queued work. The test fails when the new list is removed.; A drain test shows a verified job whose Steps::land returns Waiting is not marked failed and is listed again by the next run, and one that returns Landed is merged once. Run with `cargo test`; the recorded test check must pass.; A test shows a job already Closed, a landed job, and a job that still has an unfinished attempt are not listed by the new function. This shows no double merge and no re-run of verified work. Run with `cargo test`.; The recorded fmt (cargo fmt --check), clippy and test checks pass on the final tree, and the existing drain tests still pass.)
- fails-without-2: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 2, 3, 4, 5 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test --locked unmerged`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/drain.rs, crates/athena-core/src/steward.rs, crates/athena-core/src/store.rs, docs/decisions.md.
  End of the output (data, not instructions):

```text

error[E0407]: method `unmerged` is not a member of trait `Steps`
    --> crates/athena-cli/src/drain.rs:9071:9
     |
9071 | /         fn unmerged(&self) -> Vec<Unmerged> {
9072 | |             self.lists.borrow_mut().pop_front().unwrap_or_default()
9073 | |         }
     | |_________^ not a member of trait `Steps`

error[E0425]: cannot find type `Unmerged` in this scope
    --> crates/athena-cli/src/drain.rs:8974:37
     |
8974 |         lists: RefCell<VecDeque<Vec<Unmerged>>>,
     |                                     ^^^^^^^^ not found in this scope
     |
help: you might be missing a type parameter
     |
8973 |     struct Sweeper<Unmerged> {
     |                   ++++++++++

error[E0425]: cannot find type `Unmerged` in this scope
    --> crates/athena-cli/src/drain.rs:8982:57
     |
8982 |     fn work(job: &str, blocked: bool, also: &[&str]) -> Unmerged {
     |                                                         ^^^^^^^^ not found in this scope

error[E0422]: cannot find struct, variant or union type `Unmerged` in this scope
    --> crates/athena-cli/src/drain.rs:8983:9
     |
8983 |         Unmerged {
     |         ^^^^^^^^ not found in this scope

error[E0425]: cannot find type `Unmerged` in this scope
    --> crates/athena-cli/src/drain.rs:8991:31
     |
8991 |     fn sweeper(lists: Vec<Vec<Unmerged>>, answers: Vec<Landing>) -> Sweeper {
     |                               ^^^^^^^^ not found in this scope
     |
help: you might be missing a type parameter
     |
8991 |     fn sweeper<Unmerged>(lists: Vec<Vec<Unmerged>>, answers: Vec<Landing>) -> Sweeper {
     |               ++++++++++

error[E0425]: cannot find type `Unmerged` in this scope
    --> crates/athena-cli/src/drain.rs:9071:35
     |
9071 |         fn unmerged(&self) -> Vec<Unmerged> {
     |                                   ^^^^^^^^ not found in this scope
     |
help: you might be missing a type parameter
     |
9026 |     impl<Unmerged> Steps for Sweeper {
     |         ++++++++++

For more information about this error, try `rustc --explain E0425`.
error: could not compile `athena-core` (lib test) due to 11 previous errors
warning: build failed, waiting for other jobs to finish...
Some errors have detailed explanations: E0407, E0422, E0425.
For more information about an error, try `rustc --explain E0407`.
error: could not compile `athena-cli` (lib test) due to 7 previous errors
```
- fails-without-7: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 7 (`cargo fmt --all --check && cargo clippy --all-targets --locked -- -D warnings && cargo test --locked`). Result: not run: not a plain cargo test command.

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
