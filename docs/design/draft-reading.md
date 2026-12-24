# The reading is a draft

Decision D224. Request 20261221-162315-mpdr.

## What changed

The reader still writes one reading per request: the summary, the acceptance criteria, the expected deliverables
and the forecasts. What changed is how binding it is. The reading is a draft. A later agent that has evidence the
reading was wrong may revise its scope, its file list or its checks, and the revision is recorded with its reason.
The verifier judges against the user's words and the final revised reading.

- **The record.** A `Revision` (`crates/athena-data/src/records.rs`) has `what`, `reason`, `evidence`, `agent` and
  `paths`. It is stored in the candidate's `producer_report.revisions`, next to the producer's other report fields.
  The field is not written when it is empty, so every earlier record reads and writes as before.
- **Who writes one.** Today only the producer: it lists each file the change needs that the reading does not list
  under `revisions` in its structured report, and Athena sets `agent` to `producer`. The planner and the verifier
  have no channel yet; the `agent` field is a `Role`, so one can be added without a new type.
- **The check.** The unlisted-path check (`reading::scope_outside`, called by the producer loop and by the check
  before verification) accepts a changed path outside the deliverables only when a revision with a non-blank reason
  names it, or names a directory (a path ending in `/`) above it. Without a covering revision the path is sent back
  or fails, as before. The check still applies only to a reading with a criterion that limits which files may change.
- **The refusal.** A revision with a blank reason counts for nothing. Athena drops it when it takes the report in
  (the run prints `revision(s) dropped: no reason given`), and the records check refuses a stored candidate that
  holds one.
- **What the verifier sees.** Its brief lists each revision under "Revisions to the reading", with the reason and
  the evidence, and says the deliverables list and the revisions are the one statement of scope. A reading with no
  revisions gives the brief it always gave.
- **The reader.** `models.reader` in `athena.toml` is `claude-fable-5-2`, at `reader_effort` `medium`. The reader
  prompt (`crates/athena-context/prompts/reader.md`) is tuned: split work only on evidence, treat file lists as
  guesses, record exceptions in assumptions, and send follow-up questions to the user. The error review
  (introspection) runs on the same model and effort.

## How to judge it

Two measures, each counted from records. Read them together over the same period, before and after the change
lands. Both are zero or unmeasured until jobs run on the new build; this change measured neither.

### 1. Misread rejections (should fall)

A job that was stopped or rejected because the reading misread the request. Count a job once when any of these
holds:

- `stopped_as_misread` (`crates/athena-core/src/reading/retry.rs`) is true: the job's outcome is failed with the
  planning-stopped reason and one of its critiques stores `request_reading_mismatch` (`records/plan.rs`).
- The job's verification record has a non-null `request_reading_mismatch` (the verifier set `request_misread`; Athena
  rates it a major finding and adds "the reading misread the request" to `reasons`).

Divide by the jobs read in the same period. The new reader and prompt should lower the share. A rise means the
tuned prompt or the model misreads more, and the model change should be reconsidered first.

### 2. Readings later revised (a signal, not a target)

A job whose candidate record (`candidate.json`) has a non-empty `producer_report.revisions`. Split the count by each
revision's `agent` (today always `producer`) and read each `reason` and `evidence`.

- A high count with sound reasons says the file lists are guesses, as the prompt now tells the reader to treat them,
  and the draft rule is saving jobs that would have failed on the guess.
- A high count with weak reasons says producers use revisions to escape a send-back. The verifier sees every
  revision and judges it against the user's words, so a weak one should show as a finding; count those too.
- A count of zero after many jobs says the producer prompt or the channel is not used. Check the producer prompt
  line and that `revisions` appears in the structured output.

Read together: fewer misread rejections with a modest, well-reasoned revision count is the intended result. Fewer
rejections with no revisions may only mean the new reader is better; more revisions with the same rejections means
the guesses did not change.

## Limits

- Only the producer writes revisions. A revision to a criterion or a check is text the verifier reads; only `paths`
  is checked by machine.
- Revisions are stored with the candidate, not on the reading record, because a reading is written before any later
  agent runs. A job that fails before it has a candidate has no revisions to count.
- The check changes nothing for a reading with no limiting criterion; most jobs are in that group.
- The replay of 30 past requests behind the model choice is the request's figure and was not rerun for this change.
  The reader model was not run when the change was built; the first reader invocation record after landing names the
  model and effort it ran with, and is the check that the installed Claude Code accepts the model id.
- This job's own plan revised its criterion 10 ("the deliverables are the only changed paths"): the type, the output
  field, the check wiring, the brief and the compile-only literals needed 12 more paths. The base build had no
  `revisions` channel, so they are recorded in the producer's report and the plan, not as revisions.
