# Athena's records

Everything Athena learns is a JSON file under `records/`, written once and never changed. The records are
plain JSON, so they can be read without the `athena` binary; `athena status` and `athena status <job>`
are views over them. The Rust types in `crates/athena-data/src/records.rs` are the authority: every record
parses into exactly one of them, with unknown fields refused, and must sit at the one path its content
names.

## Principles

1. **One fact, one file, written once.** New knowledge about an old fact is a new record that references
   it: a re-score, a later outcome, or a resolution. The commit gate refuses any change to, deletion of, or
   rename of a committed record.
2. **Per-job directories, sharded by month.** A job writes only under `records/jobs/<YYYY-MM>/<job id>/`.
3. **State is derived.** No record holds a mutable status; a job's state follows from which records exist:
   only `request.json` is a queued request (`athena ask --later`); a reading makes it proposed; `job.json`
   dispatched; an outcome closed, or blocked.
4. **Every number carries its provenance.** Tokens, time, and money are quantities:
   `{"value", "unit", "provenance", "basis"}` with optional `"lower"` and `"upper"`; `unit` is `usd`,
   `tokens`, `seconds`, or `minutes`. `provenance` is
   `measured` (counted or timed), `reported` (computed by a tool, such as Claude Code's cost at list price),
   `estimated` (a judgment or a bound), or `pending` (not known yet; `value` is null).
5. **Committed before the process exits.** Every command that creates records commits them before it
   exits; a job that dies mid-run is closed with `athena close`, which commits what it left.

## Layout

After the cutover (`[history] cutover_job`, D111) this tree is on the branch `athena/records`, not on the work
branch: Athena writes every record there, readers read the branch tip (or the records worktree at
`<state>/records-worktree`, kept at the tip), and `records/` on main is frozen at C0 (D227). The paths below are
the same on the branch.

```text
records/
  jobs/<YYYY-MM>/<job id>/
    request.json                 athena.request/1       the request, verbatim (redacted)
    reading-<n>.json             athena.reading/1       a reading with both forecasters' forecasts
    correction-<n>.json          athena.correction/1    a one-line correction of reading n, or an answer
    priority-<n>.json            athena.priority/1      the user's priority for an open request that is not running; the latest wins
    job.json                     athena.job/1           the dispatched job: accepted reading, owner, models, caps
    brief-producer.md            the producer brief, verbatim
    baseline.json                athena.baseline/1      the configured checks run on the base commit before the producer; recorded only
    replay.json                  athena.replay/1        the newest accepted readings run through the base and candidate reading rules: the newly refused list, the hold, or why no replay ran
    invocations/<seq>-<role>.json athena.invocation/1   one model invocation
    candidate.json               athena.candidate/2     the change list, fingerprint, admission, producer report, chain links (/1 for older jobs)
    brief-verifier.md            the verifier brief, with the diff elided
    verification.json            athena.verification/1  checks, criteria, findings, the final verdict
    outcome.json                 athena.outcome/1       where the job ended, and its totals
    outcome-landed.json          athena.outcome/1       a blocked job that landed on retry
    outcome-abandoned.json       athena.outcome/1       a blocked job closed instead
    job-plan-<round>.json        athena.job-plan/1      the planner's plan for one round (not written yet)
    critique-<round>.json        athena.critique/1      the critic's review of that plan (not written yet)
    score.json                   athena.score/1         every forecast scored
    score-<intervention id>.json athena.score/1         a re-score after a late intervention
  jobs/bootstrap/                the one job done outside Athena: brief.md, brief-update-<n>.md, job.json
  interventions/<YYYY-MM>/<id>.json  athena.intervention/1
  restarts/<YYYY-MM>/<id>.json       athena.restart/1
  resolutions/<YYYY-MM>/<id>.json    athena.resolution/1
  host-errors/<YYYY-MM>/<id>.json    athena.host-error/1
  decision-states/<YYYY-MM>/<id>.json  athena.decision-state/1
  default-expectations/<YYYY-MM>/<id>.json  athena.default-expectations/1
  defaults-proposals/<YYYY-MM>/<record>.json  athena.defaults-proposal/1
  roles/<name>-<version>.json        athena.role/1
  work-items/<YYYY-MM>/<id>.json     athena.work-item/1
  audience-ratings/<YYYY-MM>/<id>.json  athena.audience-rating/1
  audits/<YYYY-MM>/<id>.json         athena.audit/1
  hestia-sweeps/<YYYY-MM>/<id>.json  athena.hestia-sweep/1
  code-health/<YYYY-MM>/<id>.json    athena.code-health-baseline/1
  design-surface/<YYYY-MM>/<id>.json athena.design-surface/1
```

Ids are `YYYYMMDD-HHMMSS-xxxx`: UTC time, then four Crockford base32 characters. They sort by time and give
their month shard. `bootstrap` is reserved.

### When the steward's `decisions` source is empty

The steward's `decisions` source is `records/decision-states` and `records/default-expectations`
(`crates/athena-core/src/steward.rs`, `SOURCES`). `GitView::workspace` there writes every file that
`RecordSet::load` (`crates/athena-gate/src/records.rs`) finds under `records/` at the head commit, then creates
any source directory still missing as an empty one. So an empty `decisions` source means no file is committed
under those two paths at the head; it is not a copy fault. A decision-state record is written only when the
watcher sees a landing signal for a decision (`Athena::watch_landing`), and a default-expectations record only by
`Athena::record_default_expectations`; neither is written for a decision just because it was made. A decision
such as D84 is design text in `docs/decisions.md`, and the steward does not read that file as the `decisions`
source (it is in the `code` source). What would change this: a committed decision-state or default-expectations
record. A test in `steward.rs` shows both cases.

## The record types

Every record has a `schema` field naming its type and version.

| Schema | What it holds |
|---|---|
| `athena.request/1` | `job`, `text` (verbatim, with private addresses and secrets redacted), `received_at`, `channel` |
| `athena.reading/1` | `n`; the reader's `invocation_seq`; the `base_commit` and the hashes of `athena.toml` and `defaults.toml` it was read under; `title`, `summary`, `class_of_work`, `capability` or `decline_reason`, `producer_model`, `verifier_model`, `defaults_applied`, `assumptions`, `question`, `acceptance_criteria` (each `content` or `behavior`), `deliverables` (path, action, probability), `out_of_scope`; `forecasts` by the `reader` and the `reference`; `departures`; `urgent_reason` (why the reader marked the request urgent because it makes Athena faster or cuts wasted time; absent when it did not, and absent from older readings) |
| `athena.correction/1` | `n` (the reading it corrects), `kind` (`correction` or `answer`), `text`, and the `intervention` recorded for it |
| `athena.priority/1` | `n` (from 1, counting up per job), `at`, and `priority` (`urgent`, `high`, `normal` or `low`). Written by `athena priority <job> <level>` for an open request that is not running (queued, read or interrupted). The request record is never rewritten: the latest priority record wins over a `Priority:` line in the request's words, and plan and status both read the result. Without one, a reading with an `urgent_reason` makes the job urgent |
| `athena.job/1` | `accepted_reading`, `accepted_by` (`user`, or `flag` for `--yes`), `owner` (role, capability, model), `verifier_model`, `caps`, `base_commit`, configuration hashes, the `athena` build and `driver` that ran it, `brief_sha256`, `dispatched_at`; optional `allowed_paths`, the reading's deliverable paths, present only when an accepted criterion limits which files may change; for the bootstrap, `request_path` and its pending `cost` and `tokens` |
| `athena.invocation/1` | `seq`, `role` (`reader`, `producer`, `verifier`, `steward`, `audience`, `auditor`, `planner` or `critic`), `driver`, `athena` build, `model`; `context` (components with ids, versions, hashes, and estimated tokens, plus the host's baseline); `caps`; `started_at`, `ended_at`, `wall_time`; `tokens` (input, output, cache read, cache write); `models_used` (per model, with cost); `cost`; `outcome` (`success`, `error`, `killed`, `missing`); `turns`; `commands_run` and `policy_denials` (redacted) |
| `athena.candidate/1` | `base_commit` (the prediction commit), `candidate_commit` and `candidate_tree`, `changes` (path, status, mode, bytes), `fingerprint`, `violations` from admission, and the redacted `producer_report`. Records written before chain links existed stay `/1` and are still read |
| `athena.candidate/2` | everything in `/1`, plus two fields that link the job to the one before it. `base_fingerprint` (required): the content fingerprint of the base commit's tree, computed under the base commit's own classification rules. `previous_job` (optional, absent rather than null): the id of the latest job that had landed in the base commit's history, found by the core and never supplied by the user; absent when no job had landed. Hand changes and records-only commits add no landed outcome, so they do not break the link. A `/1` record may not carry either field. The core writes `/2` for every new candidate. The gate reads the two fields only when one commit lands several jobs (a squashed chain): every such job needs `/2`, and `previous_job` gives the order |
| `athena.verification/1` | `verified_fingerprint`; `tool_config_from_base`; `checks` (command, exit code, tests run, duration, a redacted output tail of at most 4 KiB; and `excused_tests`, the failing tests the check does not count against the job, each as `test` and `reason`: "also failed in the baseline run on the base commit", or "failed when re-run on the base commit (re-run N of 2)" for a test that failed again in the bounded re-run of the newly failing tests on the base; absent when none and in records written before it, D222; `athena status` lists the tests excused in the most jobs, so a test that is always excused is seen); `check_cleanup`; the `verifier_invocation`; `criteria` with evidence, cited commands, and whether every cited command was seen running; `findings` by severity and source (`verifier`, `athena` or `critic`); `request_reading_mismatch` (set only when the verifier's `request_misread` was true, with its `request_misread_reason` or "no explanation given"; `judge()` then adds a major finding and a reason, so the final verdict is not pass); `agent_verdict`; `final_verdict`; `reasons` (a verifier that hit its deadline is rerun once; a second timeout records "the verifier timed out, so the criteria are unjudged: ..." with no `agent_verdict`, and the final verdict is never pass); the `inputs` the verifier was given, by name |
| `athena.job-plan/1` | One round of a job's plan (`docs/design/job-planning.md`), at `job-plan-<round>.json`. `round` (from 1; round 0 is refused), `at`, `invocation_seq` (the planner's invocation), `approach`, `decisions` (each a `choice`, a `reason` and the `rejected` options, each with an `option` and `why`), `files` (each a `path`, an `action` of `create`, `modify` or `delete`, a `purpose`, and `governance` and `exists`, which Athena sets), `steps`, `risks` (each a `risk` and a `mitigation`), `demonstrations` (one per acceptance criterion: `criterion` by number from 1, `method`, `command`, `observes`, and `fails_without`, which may be null), `open_questions`, and `producer_section_sha256` (the SHA-256 of the section of the producer's prompt that code renders from the plan; 64 hexadecimal characters). The file sits at its own round's path, and a file at any other path is refused as misplaced. Nothing writes this record yet |
| `athena.critique/1` | The critic's review of the plan of the same round, at `critique-<round>.json`. `round` (from 1; round 0 is refused), `at`, `invocation_seq` (the critic's invocation, or null when Athena's own checks ended the round before any critic call), `agent_verdict` (`accept`, `revise` or `reject`, or null), `final_verdict` (the same three values, decided by Athena), `findings` (the same `Finding` shape as a verification, with `source` of `critic` or `athena`), `request_reading_mismatch` (set only when the critic's `request_misread` was true, with its `request_misread_reason` or "no explanation given"), `summary`. A critique whose `final_verdict` is `accept` while it holds a blocker or major finding is invalid. Nothing writes this record yet |
| `athena.outcome/1` | `state` (`landed`, `blocked`, `rejected`, `failed`, `timed_out`, `stale`, `dropped`, `declined`, `abandoned`, or `closed` for the bootstrap), `reason`, `at`, `totals` (all-in cost, execution cost, execution wall time, tokens by model, invocation count; required for every job but the bootstrap), the branch, base, and candidate; `after_blocked`; for the bootstrap, `through_commit` |
| `athena.score/1` | the `rules` string, which ends in the rules version (`v1`, or `v2` once a cost known only as a bound scores `provisional`); a score is recomputed under the version it records, so older scores keep verifying after the rules change, and a version this Athena does not have is refused; per event (`reading_accepted` for every reading, `verification_passes`, `user_intervenes`), each forecaster's probability, the outcome, each Brier score, and whether it is provisional; `deliverables` (the scoring set, each term, the sum); per quantity (`cost_usd`, `wall_time_s`), each forecaster's quantiles, the actual, the WIS, and whether it fell inside the 80% interval; the unscored `models` check; `cause` for a re-score. A score is derived data: the gate recomputes every score a commit adds from the job's records in that commit and refuses one that differs, and a re-score must come in the commit that adds its intervention (D56) |
| `athena.intervention/1` | `what`, `why`, `class_of_work`, `category`, `job`, `source` (`user` or `observed`), `with_staged_changes`, `staged_tree` (optional: the git tree of the staged hand commit, written after the cutover so the commit is found by its tree; D227) |
| `athena.restart/1` | `cost` (free text), `minutes` and `tokens` (estimated unless measured), `lost`, `via` |
| `athena.resolution/1` | `target_path`, `target_field`, `value`, `note`: supplies a pending quantity |
| `athena.host-error/1` | A call to the code host was refused. `id`, `at`, `status_code` (an integer from 100 to 599, or absent when the call failed before an HTTP answer), `operation` (`merge`, `create-pr`, `read-repo`, `read-pr`, `read-checks`), `job` (the job the call was made for), `phase` (`reading`, `producing`, `verifying`, `landing`), `message_class` (`server-error`, `method-not-allowed`, `unprocessable`, `not-found`, `not-authorized`, `rate-limited`, `other-status`, `no-answer`; it follows from `status_code` and the gate refuses one that does not). The client's own text is **not** a field and is never stored. The host client writes one for every refused call, including each repeat of a transient failure (500, 502, 503, 504, repeated up to three calls in all); `athena land --pr` commits them under an `Athena-Record` trailer |
| `athena.decision-state/1` | Append-only: one change of a decision's state. `id`, `at`, `decision` (such as `D87`), `state` (`under-review`, or `cleared`, which nothing writes yet), `signal` (the name of the signal that fired), `firing_records` (the ids that fired it; required for `under-review`), `decision_job` (for `cleared`). The current state is the fold of all of them: the latest by `(at, id)` per decision. The watcher writes `under-review` when a signal fires; `docs/decisions.md` is never edited |
| `athena.default-expectations/1` | What a default in `defaults.toml` assumes and how to tell it failed, keyed by the default's id (`default_id`), so `defaults.toml` itself stays as it is (D26). `id`, `at`, `assumptions`, `signals` (each with `source`, `strength` `hard` or `soft`, `text`, `threshold_jobs`: at least 1 for hard and at least 2 for soft), `defaults_version` (the `defaults.toml` version it was written against), `proposal` (the defaults proposal it came from, if any). A newer record for the same default replaces an older one for readers; neither is edited. Only the type, a writer and a reader exist; no migration of the 12 defaults has been done |
| `athena.class-label/1` | The failure class for one introspection. `id`, `at`, `introspection`, `class` (a registry class id, or `null` for "none"), `labeled_by` (`person`, `stronger-model` or `evidence`), `is_repeat` (optional), `note` (optional one line; absent when not given), `basis` (absent unless `labeled_by` is `evidence`, where it is required: a list of `{kind, records, detail}`, where `kind` is `retry-outcome`, `recurrence-after-prevention` or `same-cause-findings`, `records` are the ids of the jobs, introspections and proposals it rests on, and `detail` is one line; a label without `basis` written before evidence labels existed still reads). `athena review` writes one for a person, in the same commit as an `athena.failure-class/1` record when the class is new, and never edits the introspection. `athena score-jev --derive` appends the evidence-derived ones. The counting label per introspection is the newest by `at`, then `id`, except that a label from a person or a stronger model beats an evidence label whichever is newer; an introspection with none is unreviewed, and `athena status` counts those |
| `athena.role/1` | A role, as recorded (`docs/design/roles-and-ladder.md`). `name` (lowercase letters, digits, hyphens), `version` (starts at 1; a change is a new record with the next version, and the file is `<name>-<version>.json`), `at`, `goal` (one line), `prompt` (short and stable), `cadence_tasks` (the role runs after this many finished tasks since its last run), `highest_rung` (the highest rung of the requirements ladder it may change itself: `defaults-conventions` for the steward). The steward writes its own definition the first time it runs |
| `athena.work-item/1` | Work a role queued. `id`, `at`, `role`, `kind` (`blind-spot`, `repeated-failure`, or `proposal`), `key` (stable for the same finding, so it is not queued twice), `title`, `rung` (the ladder rung it concerns: `owner-goals`, `brief-requirements`, `design-decisions`, `defaults-conventions`, or `implementation`), `source` and `evidence`. Both are references, each a `kind` (`job`, `path`, or `commit`) and a `value`; no data is copied. A blind spot's `source` is the data the role could not read. Every kind but a blind spot cites at least one piece of evidence |
| `athena.audience-rating/1` | How a reader of one kind rated a shipped page (`docs/design/audience-role.md`). `id`, `at`, `target` (the page's URL), `audience` (such as `newcomer`), `rating` (a whole number from 1 to 5; anything else is refused), `findings` (each `text` and `source`, the passage or heading that is its evidence; a finding with no source is refused). Ratings are never edited; the latest by `(at, id)` is current. A rating of 2 or lower also queues a `proposal` work item that cites the rating's path. `athena audience` writes one, with the role's `athena.role/1` record and its invocation record, in one records commit |
| `athena.design-surface/1` | The inventory of Athena's design surface at one commit, kept so a later review can compare against it. `id`, `at`, `commit` (the full 40-character commit the inventory was computed at), `inventory`. See "The design-surface record" below |
| `athena.defaults-proposal/1` | Append-only: a proposed change to `defaults.toml`, which is a record and never an edit. `record` (this record's id, which names the file), `at`, `id` (the default's id), `kind` (`add` or `amend`), `statement`, `applies_to`, `version` (`from`, and `to` = `from + 1`), `sources` (each an `introspection` id with its `intervention`, `job` and `at`; at least three distinct jobs when code writes it), `failure_class`, `status` (`pending`, `accepted` with the `job` that applies it, `rejected` with a `reason`, or `withdrawn`), `candidate_sha256` (the hash of the full candidate `defaults.toml` that passed `DefaultsModel::parse`), `notes`. A status change is a new record with the same `id`; the latest by `(at, record)` is current. Assumptions, signals and evidence probabilities need Jev and are not fields yet |

An abridged invocation record:

```json
{
  "schema": "athena.invocation/1",
  "job": "20261010-153012-k7q2",
  "seq": 2,
  "role": "producer",
  "driver": { "name": "claude-code", "version": "2.1.299" },
  "model": "claude-sonnet-5-5",
  "effort": "medium",
  "wall_time": { "value": 192.4, "unit": "seconds", "provenance": "measured", "basis": "athena monotonic clock" },
  "tokens": {
    "output": { "value": 5120, "unit": "tokens", "provenance": "measured", "basis": "Claude Code result.usage" }
  },
  "cost": { "value": 0.41, "unit": "usd", "provenance": "reported", "basis": "Claude Code total_cost_usd, at list price" },
  "outcome": "success"
}
```

`effort` is the level the agent ran at (`low`, `medium`, `high`, `xhigh` or `max`); a record written before it
was kept has none. A reading of a job judged hard also carries `hard_reason` and `producer_effort`, which an
ordinary reading leaves out.

A reader invocation whose output reached the reading rules also carries `reading_attempt`:
`{ "attempt": 1 }` for the first reading of a run and `{ "attempt": 2 }` for the reading made again with a
refusal as its correction, with `"refusal": { "rule": "<check function>", "text": "..." }` when a rule refused it
(`other` for output that was not a valid reading). The text is redacted. `athena status` counts these per rule over
the last 50 first readings, and the Hestia sweep flags a rule that refused more than 30% of them. Other roles, a
reader that did not finish, and records written before the field have none.

A killed invocation records bounds instead: tokens `estimated` with the basis "lower bound: usage before
termination", and a cost with `value` null, `lower` 0, and `upper` the invocation's cap.

A producer stopped by the kill switch (`athena stop`) is recorded as `killed`, with a detail naming the
kill switch, not as `error`: the driver attributes any child that ends with no result while the switch is
on to it, even when the child died between two of the driver's own checks.

A producer that reaches its own deadline is recorded as `timed_out` (a bounded record, as for `killed`), with
the detail "deadline of <n>s reached". Its job closes with the outcome state `timed_out`, not `failed`, and the
outcome `reason` carries the same text. The closing commit adds `progress-note.md` beside the job's briefs: the
changed files against the base. The work tree itself is kept outside the records, in the state directory under
`kept/<job>/work`, so `athena retry <job>` can start the next producer from it; the retry's brief carries the
note in a "Resume" section. Records written before `timed_out` existed are read unchanged.

Each entry of a score's `quantities` (`cost_usd`, `wall_time_s`) has a `provisional` field. It is `true`
when the actual is only a bound, as when an execution invocation has a cost with no single value (a killed
or lost producer). A provisional quantity still records its forecasts and their interval scores, but it
does not count in aggregates and is not part of the history the reference forecast learns from. The field
is omitted when false, and a score written before the field existed reads as not provisional.

An introspection record has two post-mortem additions, both read as absent on older records:

- `planning_stopped` is `true` when the job failed in planning, before any code was written (its outcome
  reason starts with "planning stopped before any code was written:"). It is omitted when false. The record's
  `category` stays `failed`.
- `jev.context_prevention` holds Jev's answer to "What one piece of context, if the agent had read it, would
  have prevented this?": an `outcome` from the fixed list `system-facts-line`, `failure-class`,
  `brief-assembly`, `vocabulary-term`, `spec-fix`, `structure`, `none`, or an `error` when the answer was not a
  choice on that list. It is omitted when Jev gave no answer to this question or the whole call failed. Like
  the rest of `jev`, it is recorded in shadow and decides nothing. The question is optional in the Jev reply
  parser, so a reply without it still returns the failure-class and is-repeat answers.

A retry brief carries every blocker and major finding of the retried job's final verification, in a "Findings
you must address" block: in the seeded retry (which also lists all findings) and in a retry that starts from
the base. Findings have no resolved state, so none is left out for having been fixed in a later round; the
producer sees all of them and checks each against the code.

### The design-surface record

`athena.design-surface/1` answers one question: is Athena's design settling? It holds a deterministic
inventory of the surface Athena offers, computed by code with no model call, at one commit. The file is
`records/design-surface/<YYYY-MM>/<id>.json`, written once and never edited; the newest by `(at, id)` is the
latest.

Fields: `id`, `at`, `commit` (40 hexadecimal characters; the inventory was read from that commit's tree, never
from a working tree), and `inventory`, an object with six kinds. Each kind maps an item's name to a short
detail, and every kind is sorted by name, so the same commit always gives the same bytes:

| Kind | Name | Detail | Read from |
|---|---|---|---|
| `commands` | `ask`, `hestia sweep` | `visible` or `hidden` | the clap definitions in `crates/athena-cli/src/main.rs` |
| `flags` | `ask --yes`, `go <job>` | the field's type, plus `required` | the same definitions: each `#[arg(long)]` flag, and each positional argument |
| `config_keys` | `budget`, `budget.job_usd` | `section`, or the key's type | the config structs in `crates/athena-data/src/config.rs`, from `Config` down |
| `record_schemas` | `athena.candidate` | the versions, such as `1,2` | the `AnyRecord` serde renames in `crates/athena-data/src/records.rs` |
| `roles` | `steward` | the version | the `RoleDefinition` values in `crates/athena-data/src/roles.rs` |
| `crates` | `athena-core` | the directory | the workspace `Cargo.toml` members |

To compare across commits, read the latest recorded inventory and compute the inventory at the commit to judge,
then call `athena_core::design_surface::diff(&recorded.inventory, &now)`. A name on one side only is added or
removed; a name on both with a different detail is changed (a record schema that moves from version 1 to 2 is
one changed item, its detail going from `1` to `2`). The result lists added, removed and changed items for each
kind and totals them (`added`, `removed`, `changed`, `total`). When a whole `athena.toml` section is added or
removed it is one item: its keys are folded into it, and its detail says how many (`section (2 keys)`).
`Athena::record_design_surface(commit, now)` computes and commits the record. There is no command for it yet,
because a new command would itself change the surface being measured.

## Following a job from a commit

Every commit Athena makes carries an `Athena-Job` trailer. A landing commit also carries:

```text
Athena-Job: <job id>                       → records/jobs/<YYYY-MM>/<job id>/
Athena-Prediction: <commit>                the commit that added the accepted reading and its forecasts
Athena-Class: docs
Athena-Capability: change
Athena-Producer: <model>
Athena-Verifier: <model> pass
Athena-Cost-USD: <all-in cost> reported
Athena-Verified-Content: sha256:…          recomputable: the fingerprint of the landed tree
Co-Authored-By: <producer's name> <noreply@anthropic.com>
```

The trace runs: `request.json` → `reading-<n>.json` (the prediction) → `job.json` (the owner and models)
→ `invocations/` (tokens, cost, time) → `verification.json` → `outcome.json` → `score.json`.

A commit that changes governed content passes the gate as a landing only with its whole job behind it: the
job's `job.json` and its accepted reading in the landed tree, the reading recorded before the dispatch and
the producer and verifier invocations, and, in the commit itself, the candidate, the verification, a
successful verifier invocation that reconciles, and the landed outcome (D55). The gate reads these records,
not the trailers, so a merge, squash, or rebase merge lands the same way. A squash may carry the whole jobs of
a chain: the gate then also requires that their candidates link, from the parent's content to the landed
content (D69).
`git log --grep "Athena-Job: <id>"` lists a job's commits; `athena status <id>` shows the same trace.

## Resolving a pending quantity

The bootstrap's own token cost and dollar cost are `pending` in `records/jobs/bootstrap/job.json`. To
resolve one, add `records/resolutions/<YYYY-MM>/<id>.json`:

```json
{
  "schema": "athena.resolution/1",
  "id": "20261011-090000-abcd",
  "at": "2026-10-11T09:00:00Z",
  "target_path": "records/jobs/bootstrap/job.json",
  "target_field": "tokens",
  "value": { "value": 12345678, "unit": "tokens", "provenance": "measured", "basis": "how it was measured" },
  "note": null
}
```

and commit it with the trailer `Athena-Record: records/resolutions/<YYYY-MM>/<id>.json`. `athena check`
verifies that the target exists, that the field is pending, and that only one resolution targets it.
`athena status` lists pending quantities and the resolutions that settle them.

## Following up an intervention

`athena status` lists each intervention recorded by the user (`source` `user`) as open work, with its id,
category and a next command, until it is cited. An intervention is cited when a request job received at or
after the intervention was recorded has request text that names the intervention's record id, for example
`athena ask "fix the greeting left by intervention <id>"`. Interventions Athena observed itself (a correction
of a reading) are not listed. The list is the `open_interventions` field of `athena status --json`.

## Closing the bootstrap

Until `records/jobs/bootstrap/outcome.json` exists, a commit labeled `Athena-Job: bootstrap` may change
governed content without verification, and `athena status` says the range is open. The bootstrap closes it
as the last step of accepting v0, with a records-only commit that adds:

```json
{
  "schema": "athena.outcome/1",
  "job": "bootstrap",
  "state": "closed",
  "reason": "v0 accepted",
  "at": "<time>",
  "totals": null,
  "branch": "<branch>",
  "base_commit": null,
  "candidate_commit": null,
  "after_blocked": false,
  "through_commit": "<the last bootstrap commit>"
}
```

From then on, governed content changes only through verified landings and declared interventions, and a
later commit labeled `Athena-Job: bootstrap` that changes governed content is refused.

## Known inaccuracies in earlier records

Records are never edited, so an error in one is corrected here, not in the file.

- `tests_ran` in the `test` checks of jobs `20261010-131714-adcd`, `20261010-132713-ezm8`, and
  `20261010-135737-y9gg` undercounts the tests that ran, and their `output_tail` may have lost lines. The
  check's standard output and standard error were written through two separate opens of one file, which
  overwrote each other. Checks recorded from the fix round after acceptance verification 1 on share one open
  file.

## The pull request link is state, not a record

The link between a job and its pull request (`pr-link.json` in the state directory) is not a record and is not
on the records branch. Besides the pull request number, host, repository, pushed head, job and merge outcome,
it holds `base_jobs`: the earlier jobs whose unmerged pull requests the job was built on, found when the job
lands. After the job's pull request merges, Athena closes each of those earlier pull requests whose commits the
merge carries. A link written before `base_jobs` existed has none and still loads.

## What is never recorded

No transcripts. Claude Code runs with `--no-session-persistence`, and the driver keeps only usage figures,
tool names, Bash command lines, denials, and structured outputs. Agent free text, commands, and check output
are redacted before they are recorded: private email addresses become `[email]`, gitleaks findings become
`[secret:<rule>]`, and this machine's paths become placeholders (`<job>`, `<state>`, and `~` for the home
directory).
