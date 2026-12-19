# Hades: one cut per job

Status: proposed, for Sri to approve. Docs only: no code changes with this note. Each part is built as a later job
(section 11). Decision: D206 in [`docs/decisions.md`](../decisions.md), which amends D129 and D203.
Readers: Sri, and the producers who will build the jobs in section 11.

## 1. Request

Sri's request of 15 December: add Hades, the role for failure and retirement, that keeps the bitter lesson in mind
and cuts. On 17 December Sri approved five cuts after three independent reviews of Athena's records, decisions and
code (D203). This note turns that into a role with one job: make one cut per run, with evidence.

## 2. Role

Hades is the pantheon role for failure and retirement (requirement OLY-2-13 in `docs/spec.toml`). Today the
mechanism is small: `crates/athena-core/src/manage.rs` closes a job with a reason (`Athena::close`) and stops work
with the kill switch. Nothing removes a check, a piece of context or a stuck line once it is added.

Hades runs as an ordinary job and makes **one cut per job**. A cut is the removal or relaxation of one existing
thing, with the evidence for it. Hades never adds a rule, a check or context. A cut goes through the same reading,
plan, verify and landing path as any other change.

Rollback and restart recovery are out of scope for this note. Restart recovery has its own design
(`docs/design/restart-tolerance.md`), and no rollback workload exists yet.

The three kinds of thing Hades cuts are in section 5. Who deletes caches and worktrees is in section 8.

## 3. Existing code

This design reuses and extends what is there; no new record type or metric is built.

- `docs/design/hestia.md`: Hestia's sweep reports what has gone stale and gates nothing (D127). Its section 6 and
  build plan now point here, and its section 11 (error review) is the nearest neighbour (section 8 below).
- `docs/decisions.md`: the decision log. D129 (Hestia), D203 (Hades designed with five cuts) and D204 (evidence
  first) are read; D206 amends D129 and D203, and D204 stands.
- `crates/athena-cli/src/decisions.rs` and `docs/decision-links.toml`: the link checks that require each
  amendment to have a `[[link]]` with a status. D206's new links are listed there and read by the test of the
  confirmed list.
- `crates/athena-core/src/manage.rs`: `close` and `stop`, the only retirement mechanism today.

The gate and record sources Hades reads:

- `crates/athena-core/src/gate_counts.rs`: per gate, how many jobs it ended and how often a later try overruled it
  (`ends`, `disagreements`), printed by `athena status` (`crates/athena-core/src/status.rs`, `gate_counts`).
- Checks in the check config: `[[capabilities.change.checks]]` and `[[capabilities.study.checks]]` in
  `athena.toml`, with `defaults.toml` for defaults.
- Admission rules: `crates/athena-core/src/admission.rs` (its header lists them) and the rule names stored on
  candidate violations in job records.
- Reading rules: `check_reading_acceptance` in `crates/athena-core/src/reading/checks.rs` and the one-line
  rules in `READING_RULES` in `crates/athena-context/src/briefs/reader.rs`. Hestia's duty `reading-rule-refusals`
  (`crates/athena-core/src/hestia.rs`) already counts refusals.
- Records: job records, landing records and pull request records under `records/`, and the landing records in
  Athena's records snapshot.
- Stuck work: `crates/athena-cli/src/drain.rs` (an item that fails twice is passed over),
  `crates/athena-core/src/steward.rs` (`set_aside_work`, requests set aside as needing rewording),
  `crates/athena-core/src/scope_guard.rs` (lines paused or flagged) and `crates/athena-core/src/gh/landing.rs`
  (pull requests and landings).
- Owners: the `owner` field of each requirement in `docs/spec.toml`.

## 4. Method: evidence first

Sri's guidance (D204, relayed): everything tracks against movement in the system; when something fails, find out
why, digging through it without an opinion until the evidence supports one; then store the opinion and watch for
more evidence. "Movement" is a measurable change in Athena's records: spend, landing rate, refusal counts, queue
wait. No new metric is built.

1. **Name the movement.** A cut names the movement it should change and the records it reads. A cut with no named
   movement is not made.
2. **Diagnose before cutting.** The cut states why the thing exists and what the records show about it.
3. **Hold no verdict early.** Until the evidence supports one, Hades states findings. The verdict is stored with
   its evidence: the records read, the counts, and what was not measured.
4. **Revisit.** A stored verdict is reopened on new evidence; the outcome is recorded against the movement.

This method is prose-only: no code enforces it yet (build plan job 5 adds a check on the cut's note).

## 5. The three cut kinds

Each kind names its evidence and where it is read from. Every figure in the examples is relayed or labelled; this
job did not re-measure any of them.

### 5.1 Checks and sensors that are unowned, never fire, or are redundant

A check or sensor is a candidate when one of these holds, each with its own evidence:

- **Unowned.** No requirement in `docs/spec.toml` names the check in its `mechanism`, or the named `owner` role no
  longer exists. Evidence: the spec file and the check config.
- **Never fires.** The check ended no job and rejected nothing. A "never fires" claim counts against the **full
  gate list**: every check in the check config (`athena.toml`), every admission rule in
  `crates/athena-core/src/admission.rs` and every reading rule in `check_reading_acceptance`
  (`crates/athena-core/src/reading/checks.rs`), listed by name in the cut's note, with its `ends` count from
  `gate_counts` and the number of job records read. A gate missing from that list cannot be called silent.
- **Redundant.** Another gate ended the same jobs, so removing it changes no outcome. Evidence: for each job the
  gate ended, the other gate that also failed.
- **Overruled is a different finding.** A gate whose `disagreements` is high was overruled: a later try landed the
  same change it ended. That says the gate may be wrong, not that it overlaps another gate, and it is kept apart
  from "redundant" in every note. `gate_counts` is not a measure of overlap with the verifier and is not used as one.

Examples relayed from Sri's reviews (not re-measured): of 657 error reviews, 651 proposed something new and none
proposed a cut; a reading rule on a "Code survey:" line refused 89-93 readings and one on a "Timeline:" line refused
33-37.

### 5.2 Context that changes no outcome

Prompt text, brief sections or record fields that agents receive but whose removal would not change an outcome.
Evidence: the section's byte size against its prompt budget (`system_facts_budgets_match_computed`, the test named
in `hestia.md` row 5), and a replay of recent jobs with and without the section showing the same verdicts. Source:
`crates/athena-context/src/briefs/` and `docs/design/context-engineer.md`. Without a replay the cut is not made, as
the figure would be a guess; a figure not from records is labelled an estimate.

### 5.3 Stuck work

Work that sits with no one acting on it:

- **Two failed attempts awaiting diagnosis.** A line of work whose last two jobs failed and has no diagnosis
  (no introspection cause, no request to fix the cause). Source: job and introspection records and the retry chain
  the drain reads (`crates/athena-cli/src/drain.rs`, "an item that fails twice is passed over").
- **Requests passed over as needing rewording.** A queued request the reader refused twice by the same rule. Source:
  `set_aside_work` in `crates/athena-core/src/steward.rs`.
- **Never-merged pull requests.** A pull request opened for a landing that has no merge after a stated age. Source:
  the pull request and landing records (`crates/athena-core/src/gh/landing.rs` writes them).

The cut for stuck work is to diagnose or retire the item, never to loosen a gate to let it through.

### 5.4 The five cuts of D203

The five cuts Sri approved on 17 December stay as the first candidates, with figures relayed from the three
reviews and not re-measured: (1) error reviews that only add rules, which is kind 5.1; (2) reading rules that refuse
over labels and keywords, kind 5.1 (89-93 and 33-37 refusals, and a setup bug that sat refused 2.5 days); (3) the
planner and critic loop (44% of spend against about 20% for the producer), where the cut is a check with no
measured outcome, kind 5.1; (4) a misread verdict ending a whole job, which D202 already partly covers; (5) Sri's
requests behind Athena's own work, which is not a cut but a queue order (section 9). Each is cut one per job, by
the rules below.

## 6. Rules

Each rule says what enforces it. "Prose-only" means no code checks it yet.

| # | Rule | Enforced by |
|---|---|---|
| R1 | One cut per job, with the evidence of section 4 and the kind of section 5. | Prose-only until build plan job 5 adds a check that the cut job's diff touches one cut and its note names evidence. |
| R2 | A short note of at most 5 lines on the **owning role's record**: what was cut, the gate list or records read, the movement to watch. The owner is the `owner` of the requirement in `docs/spec.toml`; for stuck work it is the role of the line's capability, or Hestia when none. The note goes in that role's design doc under a "Cuts" heading. | Prose-only until build plan job 5. |
| R3 | Hades never adds a check, a rule or context. A diff of a cut job may only delete or relax. | Prose-only until build plan job 4 adds a check that a cut job adds no check or rule entry. |
| R4 | Governance checks (permissions, personal data, the files `admission.rs` lists as governance) are cut only with Sri's approval, named in the request. | Partly enforced: `admission.rs` already refuses a governance change not listed in the reading and named in a criterion (`governance_change_is_listed`). Whether Sri approved is prose-only. |
| R5 | Closing a request is a **proposal to Sri**, not a Hades action. Hades writes the proposal with its evidence; Sri or the brain closes the request, as `hestia.md` row 1 says. | Prose-only; `athena close` (`manage.rs`) is the only close and Hades's job does not call it. |
| R6 | Rollback and restart recovery are out of scope. | Prose-only. |
| R7 | The cut names a check on the outcome (the movement of section 4) to read after landing. | Prose-only until build plan job 5. |

A cut that fails a rule is not landed. Nothing in this table is built today.

## 7. Worked example: a stuck line with two failed attempts

Illustrative: the job ids and the rule name are placeholders, not real records.

A line of work has two jobs, A and B ("try again on A"). Both ended failed. No introspection of either holds a
cause, and no request to fix a cause exists.

1. **Evidence read.** The job records of A and B (outcome, reason, cost), the retry link from B to A, the
   introspection records for both (none with a cause), the drain's pass-over entry for the line
   (`crates/athena-cli/src/drain.rs`), and the scope guard's flag on the line (`scope_guard.rs`). Hades also reads the
   gate list: which gate ended A and B, and whether the same gate ended other jobs and was overruled.
2. **Finding, no verdict.** Both failed at the same gate with no diagnosis; two attempts cost $X in total (read from
   the cost entries). Nothing says the request is wrong or the gate is wrong.
3. **The one cut.** Retire this line: the cut job proposes that its request be closed as stuck, with the evidence
   above. It does not close the request (R5), adds no rule, and changes nothing else. If the diagnosis shows the
   gate is the cause, that is a second cut in a second job.
4. **Who is told.** Sri, in the proposal, with the two job ids, the gate and the cost. The owning role (the
   capability's role, else Hestia) gets the note. Sri decides whether the request is closed.
5. **The note written.** In the owning role's design doc, under "Cuts": "line A/B: two failed attempts at gate G, no
   diagnosis; proposed to Sri to close; watch: failures at G, next review." Five lines at most (R2).

## 8. Boundary

- **Hestia** (`hestia.md`, D127): Hestia's sweep reports what has gone stale and gates nothing. Hades cuts what
  does not earn its cost, one per job. Hestia row 1 reports done or superseded requests and leaves closing to Sri
  or the brain; Hades does the same for requests (R5). Hestia no longer folds in Hades's cleanup, and `hestia.md`
  has no deletion left (D206).
- **Artemis** (`scope-guard.md`, D127): the scope guard weighs work before it is queued and pauses lines. Hades does
  not gate or pause. A line Artemis paused is an input to the stuck-work kind (5.3); Hades reads the guard's flags
  and never changes them.
- **Hestia section 11, the error review** (`hestia.md`, built in `crates/athena-core/src/hestia.rs`): it queues a
  fix request when a cause repeats in two or more jobs. It only adds. Cut 1 of D203 asks it to also consider a cut;
  that change is build plan job 6. Until then the error review is unchanged, and Hades reads its requests as
  evidence only.
- **Cache and worktree deletion.** Hades does not delete caches or worktrees, and neither does Hestia. Deletion of a
  job's build folder when the job is interrupted is already done by `crates/athena-core/src/disk.rs`
  (`reclaim_interrupted_targets`). Any other deletion (a leftover branch, a stale cache) is an ordinary request
  that Sri approves, after Hestia's row 2 report lists it. So deletion is owned by the disk code and, beyond it, by
  a request through the normal pipeline.

## 9. Queue order

Decision (D203): this Hades request goes ahead of Athena's self-filed items. Today nothing enforces it. The drain
orders work in `crates/athena-cli/src/drain.rs`: dependency, then a `Priority:` line in the request, then higher
ladder rung, then age. The `Priority:` line is read in `crates/athena-core/src/plan.rs`. No term in that order says
who filed an item, so a self-filed item can outrank a request from Sri. Until a later job adds that term, the
ordering is **prose-only**.

The practical way today is `athena priority <job> <level>` (`crates/athena-cli/src/main.rs`): a later priority
record wins over a `Priority:` line, and an item whose priority a person set is not demoted by `[priority_caps]`.
One record of level urgent on the Hades job orders it ahead.

## 10. Alternatives considered

1. **Keep Hades folded into Hestia** (the choice of D129, with a split trigger). Rejected by D206: a sweep that
   reports and a role that removes need different rules (one cut per job, Sri's approval for governance checks)
   and different budgets; folding hides retirement inside a report that never gates, so nothing would cut.
2. **Hades gates work.** Rejected: a gate that blocks jobs is Artemis's role (D127), and a cutter that can also
   block would add a rule while removing one. Hades acts only through jobs that land like any other change.
3. **Build Hades and all five cuts in one job.** Rejected: too large to review; each cut has its own tests.
4. **Add more rules to guard against over-ruling.** Rejected: the pattern cut 1 names; it adds a rule to remove
   rules.
5. **Only stop spending by lowering budgets.** Rejected: cuts cost without asking whether the rule works.

## 11. Build plan

Each job is one producer run: a focused change of a few files with a test. All are not queued. Order is by
dependency.

1. **Gate list report. Built** (D209). A function, `gate_list` in `crates/athena-core/src/gate_counts.rs`, that
   lists every check, admission rule and reading rule by name with its `ends` and `disagreements`, and for a reading
   rule its refusals counted from `reading_attempt.refusal` over all recorded reader invocations. A gate whose records
   are not read is `not measured`, never `never fired`. Check: a test over a fixture where one gate never ended a job,
   one ended jobs and was overruled, and one ended the same jobs as another; the report names each in its own group.
2. **Unowned check finder.** Compares the check config with the `mechanism` and `owner` fields of
   `docs/spec.toml`. Check: a fixture check named in no requirement is listed; a named one is not.
3. **Stuck-work finder.** Lists lines with two failed attempts and no introspection cause, requests from
   `set_aside_work`, and pull requests unmerged after an age. Check: a fixture of each is listed once; a diagnosed
   line is not.
4. **Cut-adds-nothing check.** Fails a cut job whose diff adds a check, a rule entry or a prompt line (R3). Check: a
   diff that only deletes passes; one that adds a check fails.
5. **Cut note check.** Fails a cut job with no note on the owning role's record, more than 5 lines, or no named
   movement (R1, R2, R7). Check: a fixture with each defect fails and a good one passes.
6. **Error review considers a cut.** Extends `Athena::error_review` (`hestia.md` section 11) so a request also asks
   whether to cut the rule the failure is about. Check: a repeat-cause request names a candidate cut.
7. **Filer in the queue order.** The sort key in `crates/athena-cli/src/drain.rs` gets the filer ahead of rung and
   age (section 9). Check: a request from Sri outranks a self-filed item of the same priority and a higher rung.
8. **Hades role registration.** Registers the role and its prompt, with a token-headroom check. Check: the role
   appears in the registry and its prompt stays within budget.

Jobs 1 to 3 give Hades its evidence; jobs 4 and 5 enforce the rules; 6 and 7 are the D203 follow-ups; 8 adds the
role last. Hestia's own build plan (`hestia.md` section 9) has no job for Hades: its job 6 only opens fix jobs and
deletes nothing, and job 10 is budget enforcement only.

## 12. Not done

Only build plan job 1 is built (the gate list report, which reads records and changes none); no refusal rule, no queue change, and no cut is made. Expected 0% of newly refused readings. Whether each
cut will work is not measured; the checks above are what a later job measures. The disk-test flakiness seen in an
earlier run of this change is out of scope, and so is any baseline-rerun mechanism.
