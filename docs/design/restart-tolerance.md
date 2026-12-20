# Restart tolerance: the drain resumes every job after a kill, and whether to adopt Temporal

Status: proposed (D194), with one part built (section 10: an interrupted job, including a job that is itself a
retry, is listed and resumed by the next drain). The rest is not built. Written for Sri, who decides whether Athena
adopts Temporal.
Request: "Make Athena not care about restarts. Consider adopting temporal".

Restart means the Athena process stops and starts again in the middle of a job, a drain or a landing, by a kill,
a crash, a power loss or the drain's own rebuild. The goal: after a restart at any point, the next drain resumes each
job with no duplicate landing and no lost work, and nobody has to run a special command first.

Recommendation (section 7): extend the records-based resume that exists. Do not adopt Temporal now. Section 8 names
what would change that.

## 1. Existing code

This design builds on three things and keeps almost all of them.

| Part | Kept | Extended or changed |
| --- | --- | --- |
| `docs/design/async-drain.md` section 7 ("Crash mid-flight") and build job 9 | The in-flight table (`in-flight.json`, `InFlight` in `drain.rs`) as the local file of job id, stage and worktree; the rule that a producer-stage job resumes through the retry path; the rule that a landing-stage job first asks whether it already landed. | Section 7 says the drain "only reads and reports" leftover rows (build job 3) and that acting on them is build job 9, not built. This design is that act: section 5 below turns the rows into a resume plan. A pointer is added at the top of `async-drain.md`; none of its sections changes. |
| `docs/records.md` | Principle 1 (one fact, one file, written once), principle 3 (state is derived from which records exist), principle 5 (committed before the process exits). A job with `job.json` and no outcome is `dispatched`, shown as `interrupted` when no process owns it (`store.rs`, `status.rs`). `pr-link.json` stays state, not a record. | One new record kind is proposed in section 5 (the step marker, `athena.step/1`); no existing record is edited. The landing-intent record it leans on already exists on the remote records branch (`records.intent` in `landing.rs`). |
| `crates/athena-cli/src/drain.rs` | The `Drain` loop, `Steps` trait seam, `LandingQueue`, `PidGuard`, `follow_restart` and the carry file, `reclaim_interrupted`. | `Steps::in_flight` stops being report-only and returns what to do per row; `Drain::attempts` gains a first step that settles a leftover job before reading it; `RealSteps::land` gets the "did it already land" check first. No new module is needed. |

Already in place and relied on, read for this design:

- `land_pr` in `crates/athena-core/src/gh/landing.rs` is written to be re-entered. It loads the stored `pr-link.json`
  (`load_link_or_adopt_early`), calls `observe_merge` before it does anything else, and only merges a link that is
  still `Open`. A landing intent record is pushed to the records branch before the host is asked to merge, and a missing
  landing record is written later by reconciliation from that intent (the comments at lines 320 to 345).
- `go` resumes a job that was interrupted after its candidate was built: `resume_seed` in
  `crates/athena-core/src/run/mod.rs` (about line 1158) starts from the kept candidate with no planner or producer run.
- `reclaim_interrupted` frees the build directory of a job whose process died and keeps its work tree, candidate and
  records (`crates/athena-core/src/disk.rs`).

## 2. Today, per step of `drain.rs`

Each row names the code, what a restart there does today, and what it must do. "Today" is from reading the code
named; a row marked *not traced* was not followed down in this job.

| # | Step (code) | A restart here today | It must |
| --- | --- | --- | --- |
| 1 | Take the pid file: `guarded`, `PidGuard::acquire` | The old pid file names a dead process or a recycled pid; `drain_state` and the start marker judge it stale and `acquire` replaces it. Safe. | Keep. |
| 2 | Drain start: `reclaim_interrupted`, `review_passes`, `steps.in_flight()` (`drain_with`) | Build directories of dead jobs are freed. Leftover `in-flight.json` rows are printed as "not acted on". A row for a job at the landing stage is left; nothing asks whether it landed. An interrupted job is listed and retried by the drain (built, section 10). | Act on each row (section 5), before the queue is read. |
| 3 | Queue, approval, plan: `steps.queue()`, `approve_all`, `prepare` | Rebuilt from records and config each wave, so nothing is lost. An approved item the old process held only in `carry.approved` memory is re-derived from records. Not traced beyond that. | Keep; the plan is derived state. |
| 4 | Wave loop: `tried`, `begun`, `started`, `Budget` (all in `State`) | Memory only. A restart resets `max_jobs`, the budget tally and the `tried` set. Across the planned self-restart the carry file keeps them; after a kill it does not, so a killed drain with `--budget 20` can spend 20 again. | Keep the budget as a per-invocation limit, and say so in the report (section 5, row 4). |
| 5 | `run_job` budget room and hold (`Budget::room`, `hold`) | Memory only. Nothing durable is written, so nothing is stale. | Keep. |
| 6 | Read: `Steps::read`, `reread` | A killed reader leaves `request.json` and maybe an invocation record with no reading. The item is read again on the next drain. A reading paid for and not stored is lost money, not lost work. A read-ahead reading is memory only (`Drain::ahead`) and is paid for again. | Keep; count the lost read as spend in the report. |
| 7a | Run, producer stage: `Steps::run` into `go_with_stages` | `job.json` exists, no outcome: the job reads as `interrupted`. The in-flight row says producer. Next drain: `item.interrupted` makes the first attempt a retry (`ReadOf::Retry`), which creates a new job that resumes from the kept candidate if one exists, else starts over (`resume_seed`). Work is not lost; the producer's cost is paid again when there is no candidate. | Keep. Make the new job's link to the old one visible in `status`. |
| 7b | Run, checks and verifier stages | Same record state as 7a, but a candidate exists. `resume_seed` resumes from it with no planner or producer run. | Keep; test it (section 6). |
| 8 | Enter the landing queue, `await_head` (`LandingQueue`) | Memory only. `RunStep::Passed` is made when `go` returns the `Landed` outcome, before the pull request is touched; `go` does not land a verified job (the comment in `RealSteps::land`). A kill here leaves a job with an outcome and no landing. The queue lists only queued, proposed and dispatched jobs (`store.rs`, the comment at line 128), so the next drain does not list it, and I found nothing in `drain.rs` that lands it; `athena land <job>` by hand does (`reinstall_note` names that command family). **Likely the gap that loses work; not confirmed by a kill test.** | Find passed jobs with no landing, and land them (section 5, row 8). |
| 9 | `recheck_after_rebase`: `Steps::rebase`, `rerun_checks`, the `owing` set | The rebase is done on the local branch and is not undone. The `owing` set (a re-check that failed and is owed on the retry) is memory only; after a restart a moved branch answers `Unchanged` and the debt is forgotten, so a job whose re-check had failed can land unchecked. The merged-content check in `land_pr` is the remaining net. | Make the debt durable: a step marker (section 5, row 9). |
| 10a | `RealSteps::land`: row set to landing, `off_branch` | The row says landing. The branch is checked again at the next landing. Safe. | Keep. |
| 10b | `land_pr`: push, `open_pr`, `store_link` (`publish`) | A kill after the push and before `store_link` leaves the branch on the remote and a pull request possibly open, with no `pr-link.json`. The next `publish` finds the remote head equals the local commit, pushes again, and calls `open_pr`; whether the host refuses a second pull request for the same head was not read. A duplicate pull request or a hard error is possible. | Look for an open pull request of this head and adopt it before opening one (section 5, row 10b). |
| 10c | `land_pr`: wait for checks | Nothing is changed while waiting. A restart re-enters with the stored link. Safe. | Keep. |
| 10d | `land_pr`: landing intent, `host.merge`, `observe_merge`, landing record | Intent is on the remote before the merge. A kill after the merge and before `store_link` leaves the link `Open`; the next call runs `observe_merge` first, sees the merge, and goes to `Landed`. A kill between merge and the landing record is repaired by reconciliation from the intent. No duplicate merge, because the link is `Open` only while unmerged. | Keep. Add the test of this exact kill point (section 6). |
| 11 | After landing: `config_after_landing`, `st.landed`, `rebuild_due`, `outcome_landings` | Memory only. A kill after the merge and before `rebuild_due` is acted on leaves a landed change to Athena's own code with no rebuild; the next drain starts on the old build. `guarded` refuses to start the drain on a build older than the landed code (`stale`), so this is caught, with an error and no automatic rebuild. | Make the start rebuild instead of refusing (section 5, row 11). |
| 12 | Rebuild and carry: `rebuild_if_due`, `Stop::Rebuilt`, `follow_restart`, `store_carry` | The process is replaced by `exec` with the carry file; a kill between the rebuild and the `exec` leaves the carry file for a drain that never starts. `guarded` removes a stale carry for a fresh drain. Safe, but the carried tallies are lost. | Keep. |
| 13 | End of item: `finish`, `item_over` (row removal), rating | The row is removed after the landing; a kill before removal leaves a row that row 2 now settles by finding the job landed. Not traced: the rating step, `Steps::rate`; a kill there loses the rating, which a later drain recomputes. | Keep, with row 2's check. |
| 14 | Exit: `PidGuard` drop | A kill skips the drop; row 1 covers it. | Keep. |

Summary of the faults: rows 8, 9, 10b and 11 are the ones where a restart today loses work, forgets a debt, or can
duplicate. The rest already survive, by design of the records and of `land_pr`.

## 3. The principle

A restart is safe at a point when two things hold: (1) everything the next process needs to continue is on disk, in a
record or in state that the next process reads before it acts, and (2) every step that changes the outside world
(push, open a pull request, merge) first asks the world whether it already happened. Nothing in memory is needed.
This is what `land_pr` already does for the merge, and what the other rows lack.

## 4. Alternatives

| Option | What it is |
| --- | --- |
| A. Extend the records-based resume | Close the four faults in section 2 with a settle step at drain start and idempotent steps. No new dependency. |
| B. Adopt Temporal | Run each job, or each drain, as a Temporal workflow whose steps (read, produce, check, verify, land) are activities; the Temporal service keeps the event history and replays it after a restart. |
| C. Do nothing more | Rows 8, 9, 10b and 11 stay. Kept as the base case. |

Option B has two sub-shapes: one workflow per job with the drain loop staying in `drain.rs` and dispatching workflows,
or the drain loop itself as a workflow. The first replaces `go` and the landing; the second replaces the whole of
`drain.rs`. Both need a server.

## 5. Option A in detail

One new first step in `Drain::attempts`, run once per item before the read, and one change to each of four steps.

- Settle rows (row 2): `Steps::in_flight` returns, for each leftover row, `Settle { job, action }`. The action is
  decided from records and the host, never from the row alone: a job whose `outcome.json` says landed and whose
  landing commit is on the host's default branch is `Done` (remove the row); a passed job whose landing commit is not
  on main is `Land`; a job with no outcome is `Resume` (the existing retry path, rows 7a and 7b); anything else is
  reported and left. Each decision is printed in the drain's notes.
- Row 4: print, at drain start, that the budget and job limit are per invocation. No code beyond the note.
- Row 8: the `Land` action. A job that passed has `candidate.json` and `verification.json` and no landing. The drain
  queues it for `enter_queue` before it reads new work. The merged-content check in `land_pr` is unchanged.
- Row 9: write a step marker record when a re-check is owed, `athena.step/1` with job id, step name
  (`recheck-owed`) and the rebase result. It is a new record, written once; "owed" is derived (a marker with no later
  `recheck-passed` marker). This keeps records principle 1: nothing is edited.
- Row 10b: before `open_pr`, ask the host for an open pull request with this head; if there is one, store it as the
  link. This is the same host query `observe_merge` already makes for merge state.
- Row 11: at start, if `stale` says the build is behind the landed code, rebuild with `run_setup` and `exec` as
  `follow_restart` does, instead of refusing. The refusal stays as the fallback if the rebuild fails.

Estimated size (estimate, not measured): about 300 to 500 production lines in `drain.rs` and `landing.rs` and the
tests of section 6, in three or four build jobs of the size `async-drain.md` section 12 uses (one producer run each).

## 6. Tests that would show it

A fault-injection test per row, in `crates/athena-cli/tests/drain.rs` with the `Steps` seam (the existing tests use
it): run a drain, stop it at the named point by making that step return an error and dropping the drain, then run a
second drain on the same state and assert (a) the job lands exactly once (count of `host.merge` calls and of landing
records is 1), and (b) no model call is repeated that the first run's records already paid for. Rows 8, 9, 10b, 10d
and 11 each get one; each fails on the base because the fault is as described in section 2. The producer must
confirm row 10b against the host's real answer to a second `open_pr`; the test host double must be made to answer as
the host does.

## 7. Comparison and recommendation

Sources: the Temporal documentation (docs.temporal.io: concepts of workflows, activities, event history and
determinism; self-hosted deployment; Temporal Cloud pricing page) and the `temporalio/sdk-core` repository README
and `temporalio/sdk-rust` pages. These were **not fetched in this job** (no network tool); what is written about
Temporal below is from the writer's recall of those pages as of mid-2026 and is labelled so. The maintainer should
open the three pages above before relying on any line marked *recall*.

| Criterion | A. Extend records-based resume | B. Adopt Temporal |
| --- | --- | --- |
| Fixes the four faults | Yes, each by its own step (section 5). | Yes in principle: event history replay resumes a workflow where it stopped; activities that change the world (merge) still need to be idempotent, so row 10b and 10d need the same host check (*recall*: Temporal gives at-least-once activity execution). |
| Cost, money | None beyond model calls. | Self-hosted: a Temporal server plus a database (*recall*: PostgreSQL, MySQL or Cassandra), one more machine or container. Cloud: usage-priced per action (*recall*; the price was not read; no figure is given here). |
| Cost, engineering | About 300 to 500 lines, three or four jobs (estimate). | Estimate, not measured: a rewrite of `go`, `drain.rs` and the landing into workflow and activity code, plus worker, server and tests; `drain.rs` (about 6,600 lines including its tests, counted by its last function line) and the `Steps` trait would be re-shaped. Weeks, not jobs (estimate). |
| Operational burden | None new: the pid file, state directory and records. | A server to run, upgrade, back up and monitor, with a database; workers to deploy; workflow versioning (code changes must not break replay of running workflows, *recall*: the determinism rule). Athena's design is a single binary on one machine with local state (D03, D08), so this is the largest change of its operating model. |
| Rust SDK maturity | Not applicable. | *Recall:* the Temporal Rust SDK is built on `sdk-core`, the Rust library that the Go, TypeScript, Python and .NET SDKs share; a user-facing Rust SDK crate existed as prerelease or alpha, with its API not stable. If that is still so, Athena would code against a moving API in a core flow. Check the sdk-core README for its stated status before deciding. |
| Interaction with records | Records stay the single history (principles 1 and 3). | Two histories: Temporal's event history and the records. They would have to agree, and records need to be committed to git by the code, not by Temporal. A workflow's state is not a record under `docs/records.md`. |
| Reversal | Delete the settle step. | Hard: the job lifecycle would live in workflow code. |
| What it adds that A lacks | Nothing. | Timers, retries with backoff, visibility UI, and many workers across machines. None is asked for today: Athena runs one drain at a time on one machine. |

Recommendation: **A, extend the records-based resume.** Reasons, in order: (1) the faults are four and are local, and
Temporal does not remove the need for the host check on the merge (row 10b and 10d); (2) Temporal's gains (many
workers, long timers, a UI) are not needs of a one-machine drain; (3) it adds a server and a second history to a
design whose records are the history; (4) the Rust SDK status is unverified and, if prerelease, is a poor base for the
flow that lands code. The buy-first default asks that the adopt option be costed before building more; it is costed
above, and it fails on the operational and maturity rows.

## 8. What would change the recommendation

- The drain moves to several machines or to long waits (hours) that need durable timers: Temporal's strengths.
- The Rust SDK is stated stable and the maintainer accepts running a server.
- Section 5's settle step is built and a restart still loses work in a way the tests of section 6 did not predict.
  That would show that the fault list in section 2 is incomplete.

## 9. Not covered, and limits

- Rows marked *not traced* in section 2 (the queue and plan rebuild, the rating) were not followed to the end.
- The host's answer to a second `open_pr` for one head (row 10b) was not read; the row is a risk, not a measured
  failure.
- No restart was run. The "today" column is from reading code, not from a kill test; section 6 is how to measure it.

## 10. Built and proposed (job 20261220-154258-6zfy)

Two restarts on 20 December left two jobs 'interrupted' that no later drain resumed: a retry after planning and a
retry after its code was written. This part is built, with fault-injection tests over the real listing and the real
drain (`crates/athena-cli/tests/drain.rs`, `crates/athena-core/src/steward.rs`).

The cause was read from code and tests, not from a kill run. The tests cut the history back after a killed producer
(`interrupt`) or panic as the checks start (`DiesAtChecks`); no process is killed. The two jobs' own records were not
read. The cause in the code: the drain's listing of interrupted jobs (`interrupted_work`) and its note
(`leftover_row_outcome`) hid a job when any request said "try again on <job>", in any state, even one a person had
closed without running. `athena retry` and `athena status` asked `retries_by_job`, which treats a retry closed without
running as not standing. A job whose retry was closed unrun was therefore offered by status and allowed by
`athena retry` but skipped by every drain. Both now ask `retries_by_job`.

| Row | State |
| --- | --- |
| 2, leftover rows of an interrupted job (the listing, the note, the status line) | Built for the interrupted job: it is listed and resumed from its kept candidate when it has one (no planner or producer call); a retry that stands hides it, so it is retried once; a retry closed unrun by a person frees it; a retry the ladder closed with its own verdict (`closed: deemed impossible`, `closed: superseded`) keeps it hidden, with a note. Held and paused lines are unchanged and pinned by tests (`hold_replay_*`). A row for a job at the landing stage is not settled by asking the host: still proposed. |
| 7a, 7b, resume of an interrupted job | Built and tested, including for a job that is itself a retry. |
| 4, 8, 9, 10b, 11 | Proposed, not built: the per-invocation note, landing a passed job with no landing, the durable re-check debt, the duplicate pull request check, the rebuild on a stale start. |
| Automatic relaunch of a drain after a restart | Proposed, not built: a person still starts `athena drain`. |

Two limits remain. A retry closed by the ladder's own verdict leaves its job interrupted: status still offers
`athena retry <job>`; closing the interrupted job as well is not built. And a person who closes only a retry no longer
stops its interrupted job: the next drain resumes it, and the way to stop the work is `athena close <job>` on the
interrupted job itself.
- Temporal figures are recall, not measurement (section 7).
