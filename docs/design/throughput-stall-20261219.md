# Throughput stall of 19 December: why the review queued nothing and why a passed change sat unmerged

Status: diagnosis note for Sri (job 20261219-194249-w551). Docs only: no code, record, measure or configuration changed. Every fix named here is a follow-up request, not built.

Times: the request quotes local clock times. The review record is stamped 2026-12-19T16:13:41Z and the request itself was received at 2026-12-19T19:42:49Z, so 8:13am is 16:13 UTC and 11:42am is 19:42 UTC (eight hours behind UTC). I use UTC below.

Sources: "records" means the evidence snapshot of this job (`records/`, `landings/`, `history.json`), which is not in the repository. A reader without it can check the `crates/` and `docs/` citations only. What the snapshot does not hold is labelled unverified.

## 1. The 16:13 UTC review proposed a change and queued nothing

What the record says (`records/throughput-reviews/2026-12/20261219-161341-29wg.json`): trigger `wasted`, 555 landings, median 91.6 minutes per landed job, proposal "remove the job-wide build folder", `expected_minutes_saved` 25.0, priority `high`, `request_job` null. Its note reads: "throughput design request 20261215-093549-6yq7 is still open; this review ran anyway; design request: no measure worsened, none queued".

**Cause (read from code, so established): the open design request did not stop the queue. A gate that found no measure worse did.**

- `Athena::throughput_review` (`crates/athena-core/src/hestia.rs`, doc comment above it) says an open design request "does not stop it": the review runs, and the open request is only named in the note.
- Whether a request is queued is decided by `request_gate` in the same file. It queues only when a measure is worse than the noise between recent windows, or on the very first review. Otherwise it returns `queue: false` with "design request: no measure worsened, none queued" or "within noise, none queued". The review code passes `gate.queue` to the queue step, so a false gate means `request_job: None`.
- The same gate verdict appears on the later reviews: `20261219-220207-xhbb.json` (trigger `worsened`, 10.0 minutes expected, `request_job` null) and `20261220-111424-zpa7.json` ("within noise, none queued: ... noise 17.93 USD ... one-job floor 1.98 USD").
- So the sentence in the request, "queued nothing because the 15 December request is still open", has the order of cause reversed. The two facts sit side by side in the note, joined by a semicolon; the open request is context the model was told ("Propose a change that differs from it", `ask_throughput`), and the gate is the reason.

**Why the 15 December request has not run (hypothesis, not shown).** Job 20261215-093549-6yq7 has only `request.json` in the snapshot: no reading, plan, priority record or outcome. Its text carries `Priority: high`. An intervention record (`records/interventions/2026-12/20261219-063301-gv7t.json`) says it was filed as urgent on 19 December, but no `priority-1.json` exists for it, and the request text still says high, so the urgent level the intervention describes is not on record (cause of that mismatch unverified).

Candidate reasons, from `crates/athena-core/src/plan.rs`:

1. `Plan::build_capped` caps the urgent tier at 3 and the high tier at 10 (`TierCaps`), demoting the surplus; the high tier is shared with root-cause requests that carry `Priority: high`. A request that is not set by a person drops to normal when the tier is full.
2. `Plan::build_improving` gives Athena's own improvement requests a guaranteed turn every `IMPROVEMENT_GAP` (2) dispatches, but only for requests that are ready (reading passed, not held). A request that never gets a reading is never ready.
3. The request text is cut mid-sentence ("(measured, T"), which may have made its reading refuse; no reading file exists to confirm.

I did not find which of these applies: that needs the plan and drain logs of 15 to 19 December, which are not in the snapshot.

## 2. The throughput change passed checks at 16:15 UTC and was unmerged at 19:42 UTC

Which change: the job whose content matches "throughput change from that morning" is 20261219-063257-2pyh (D211 in `CHANGELOG.md`: the drain runs three jobs, `landing_record_time` fix). Its outcome is `landed` at 2026-12-19T16:01:05Z, which is the local landing stage, not the host merge. The 16:15 UTC pass of its GitHub checks is not in the snapshot (pull-request check times are not recorded); unverified.

What the records show:

| Event | UTC | Source |
| --- | --- | --- |
| Job 2pyh outcome `landed` (local) | 16:01:05 | `records/jobs/2026-12/20261219-063257-2pyh/outcome.json` |
| Checks passed (as quoted) | 16:15 | request text; unverified |
| Unmerged when the request was written | 19:42 | request `received_at` |
| Last verifier-passed job of the same pull request, 20261219-183740-48gz, outcome `landed` | 21:42:19 | its `outcome.json` |
| Commit on main, "Retry: drain retries stopped requests, then closes as deemed impossible" | 21:54:38 | `history.json` |
| Landing record for pull request 738, listing jobs t1ft, 2pyh and 48gz | 22:00:12 | `landings/20261219-220012-tch9.json` |

The gap quoted in the request, 16:15 to 19:42, is 3 h 27 min of the 5 h 39 min between the passed checks and the commit on main (21:54:38). The previous commit on main before it was 14:12:18 (`Rebuild after every self-code landing so the drain never restarts stale`), so nothing landed between 14:12 and 21:54.

**Cause (supported by records and code, one link inferred): the change was merged in one pull request together with a later job, and that pull request merged only after the later job finished.**

- Landing record `20261219-220012-tch9.json` lists three jobs in one squash of pull request 738: 20261219-041740-t1ft, 20261219-063257-2pyh and 20261219-183740-48gz. The job 48gz is a retry of 20261219-065123-x91d (request text "try again on 20261219-065123-x91d"), which was rejected at 18:36:57Z and re-ran for 11039.6 s (about 3 h 4 min) before its outcome at 21:42:19Z. The pull request could not merge before its last job passed, and that is 2h12m after the request was written.
- `CHANGELOG.md` already records the mechanism in D211: "a job that finishes first waits for its partner in a shared pull request" (marked inferred there).
- Two drain defects widened the wait and were fixed after this window: a merge was tied to the drain run that started the pull request, not to the job's state (`Drain::sweep_unmerged` in `crates/athena-cli/src/drain.rs`, D207), and the end sweep stopped on a low-disk or login stop (`sweep_blocked`, D214, job 20261219-161326-gtjj, landed 2026-12-20T13:02:09Z, `history.json` newest commit). Whether either applied to pull request 738 needs the drain log; unverified.
- "While the queue ran other jobs": the records fit this, since 48gz ran through the wait; the other jobs that ran in the same hours are not listed here.

## What must change so neither recurs

Observation 1 (a review's proposal evaporates when the gate says nothing worsened):

- Alternatives: (a) leave the gate as is, since a proposal without a worse measure is by design not queued (`request_gate` doc comment); (b) queue the proposal when it names a bigger saving than the open request's predicted saving; (c) make the review say, in the first words of its note, that the gate and not the open request decided.
- Recommendation: (c) now, and (b) as a follow-up request, because a 25-minute proposal against a 5-minute open one is exactly the case the gate cannot see. Roles and code: the Hestia throughput review (`throughput_review`, `request_gate`, `throughput_request` in `crates/athena-core/src/hestia.rs`) and the review wording in `docs/design/hestia.md`. Left as a follow-up; nothing is changed here.
- The 15 December request: someone must find out why it never reached a reading (priority records, the drain log). Follow-up; the code path is `Plan::build_capped` / `build_improving` in `crates/athena-core/src/plan.rs`. Recommendation: record a priority for it (`athena priority <job> urgent`, D122) as a person, which the tier cap never demotes, only after the cause is known.

Observation 2 (a passed change waits for an unrelated later job in a shared pull request):

- Alternatives: (a) one pull request per job, so a job never waits for another; (b) keep stacked pull requests but merge each passed job's prefix of the stack when its checks pass; (c) leave it and accept the wait.
- Recommendation: (b), since (a) costs one CI run per job and (b) keeps the single-writer order. Code: the landing and merge steps in `crates/athena-cli/src/drain.rs` and the stack handling in `crates/athena-core/src/pr.rs` (`base_jobs`). Left as a follow-up request; not built here.

## The 25-minute saving

The figure is an estimate, not a measurement. It is `expected_minutes_saved` 25.0 as answered by the model in the review record, against a measured median of 91.6 minutes per landed job. The measured parts are the stage medians the review was given (producer 29.3 minutes in the proposal text; `status` prints producer 26.8 minutes over the last 20 jobs on the later records). Nothing in the code checks the 25.0 against a stage: `priority_for_minutes` only ranks by it. Removing the build-folder hold would, at best, save the wait for the folder (`build wait 0.0 s over 12 check(s)`, printed by `status`, so a measured lower bound of about 0 for that wait in the last 12 checks). That figure suggests 25 minutes is optimistic; I did not trace the whole mechanism of the proposal.

## Real records check

Command (run in the working copy against the evidence directory):

`cargo run -p athena-cli -- status --snapshot <evidence directory>` (the job's read-only evidence snapshot)

Printed: `2026-12-18 7 · 2026-12-19 5 · 2026-12-20 2` landed per day, `median per landed job over the last 20 measured: 91.0 min (... landing and rebuild 22.9)`, and `landings 327 landing record(s)`.

Expected range from `git log` (the independent source, here `history.json`, the newest 200 first-parent commits of main): 7 commits on 18 December and 5 on 19 December (00:11:57, 04:30:57, 08:30:17, 14:12:18, 21:54:38 UTC). The printed daily counts for those days match. The printed 22.9 minutes of landing and rebuild is in line with the 14.6 minute median from verifier end to commit on main that D211 reports, plus the wait for the later landing record; I did not recompute it. The landing record gap between the commit (21:54:38Z) and the record (22:00:12Z) is 5 min 34 s, inside the 0.05 to 7.6 minute lag D211 measured. The gap quoted from the request, 16:15 to 19:42, is 3 h 27 min and matches the request's own `received_at` (19:42:49Z); the 16:15 end is not in the records.
