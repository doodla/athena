# Hades: the failure and retirement role that cuts

Status: proposed design. Nothing in this document is built; the role does not run until a later job enables it.
Decision: D203 in [`docs/decisions.md`](../decisions.md). It takes over the cleanup duty that
[`hestia.md`](hestia.md) section 6 folded into Hestia (D129).
Readers: Sri, and the producers who will build the jobs in section 8.

## 1. What this is

`BRIEF.md:606` names Hades: "Failure and retirement: manages rollback, abandonment, cleanup, deprecation, and safe
termination". The request for this design gives Hades one habit: it keeps the bitter lesson in mind (checks,
prompts and rules that people add to patch a failure pile up faster than anyone tests whether they help), and so
it cuts. Hades only removes or ends; it never adds.

In plain terms: Hades is a role that runs as a job. In each run it finds one thing that costs something and
changes nothing, ends it with a reason, and leaves a short note for the role that owned it. A run that finds
nothing cuttable says so and cuts nothing.

Hades does not gate work. It is a sweep like Hestia's: no finding of Hades stops, delays or fails a job in flight
(D127, [`scope-guard.md`](scope-guard.md) section 2).

Out of scope, as the request says: rollback (undoing a landed change) and restart recovery
([`restart-tolerance.md`](restart-tolerance.md)). Neither is designed here, and no section below depends on them.

Terms. **Job** and **Sri** are used as the repository defines them. A **cut** is ending or removing something with
a recorded reason, never silently. The **owner** of a cut thing is the role whose requirement or duty it serves
(section 4). **Evidence** is a figure or record that a person can read again; it is named with where it is read
from.

## 2. The three kinds of cut

Each kind lists what Hades may cut, the evidence that justifies the cut, where the evidence is read from, and
what the cut is. Paths are those of the repository at the base of this design. Every number below that is a
threshold is an estimate, to be reset from the first month of runs.

### 2.1 Checks and sensors

A check or sensor is cut when one of three things holds:

| Reason | Evidence | Read from |
|---|---|---|
| No role owns it | Its name appears in the `mechanism` of no active requirement, and no duty in `DUTIES` names it | `docs/spec.toml` (each requirement has `mechanism` and `owner`, checked by `xtask/tests/spec.rs`); `DUTIES` in `crates/athena-core/src/hestia.rs` |
| It never fires | Zero firings over a window of at least 60 days and at least 30 jobs (estimates) | Gate counters: `gate_counts` in `crates/athena-core/src/gate_counts.rs` (jobs each gate ended); per-rule refusals: `ReadingRuleStats` in `crates/athena-core/src/hestia.rs`; Hestia sweep records (`athena.hestia-sweep/1`, findings per check) |
| It catches nothing the verifier and the tests would not | Every job it ended was later landed with the same change by a later try, or the verifier rejected the same job for the same reason | `gate_counts` (the times a later try landed the same change the gate had ended) and the verification records under `records/` |

The cut is a request for a small change that removes the check (a normal job through the pipeline, verified like
any other change). Hades never edits a file itself. The existing `gate_review` (`crates/athena-core/src/hestia.rs`)
already queues a request when an introspection of kind `relax` or `remove` names an overruled gate; Hades reuses
its request builder and its line `Gate under review: NAME.` so one gate has one open request, and it adds the
reasons above that `gate_review` does not read (unowned, never fires).

A check is **governance** when it protects permissions or personal data (section 5). Hades may find such a check
by the same evidence, but it never cuts it alone; see rule R4.

### 2.2 Context that does not change outcomes

Context here means: prompt text, standing instructions, sections of a role's brief, documents that agents must
read, and the length of a plan.

Evidence that a piece of context changes no outcome is one of:

1. **Ablation result.** The role was run with and without the piece on the same recorded jobs (at least 10, an
   estimate) and the verdicts, the check results and the spend were the same within noise. Read from: an ablation
   record written by build job 4 (a later job; nothing records it today).
2. **No reader.** For a brief section or a required document: no recorded verifier finding, plan or report over
   the window cites it, and a role's run that never opened it still passed. Read from: the briefs and reports under
   `records/` (`brief-*.md`, verification records).

There is no instrument today that measures "changes outcomes". Until build job 4 exists, context cuts are not
possible and Hades reports a context candidate as a work item only, with the bytes it would save. Bytes are read
from the budget computation the prompt test uses (`system_facts_budgets_match_computed`, named in
[`hestia.md`](hestia.md) row 5).

The cut is a request to remove the text, run as a job through the pipeline, and the verifier's checks are the
test that the outcome did not change. [`context-engineer.md`](context-engineer.md) and D130 give Hermes the craft
of context efficiency: Hermes decides how text is written and shortened; Hades decides that text that changes no
outcome goes. Where a cut touches text Hermes keeps, Hermes is the owner who gets the note.

### 2.3 Stuck work

Stuck work is cut by ending it with a reason, or by handing it to Sri when ending it is not Hades's call. Three
cases:

| Case | Evidence | Read from | Cut |
|---|---|---|---|
| A line awaiting diagnosis after two failed attempts | The line is held: no attempt accepted and `HOLD_ATTEMPTS` (2) or more attempts did not land; the attempts, unmet criteria and cause are listed | `Athena::line_holds` and `LineHold` in `crates/athena-core/src/scope_guard.rs` (lines are those of `group_lines`, attempts of `line_attempts`); causes from `cause_key` and `repeated_causes` in `crates/athena-core/src/hestia.rs` | End the line's open request with a reason through `Athena::close_with` (`crates/athena-core/src/manage.rs`), or hand it to Sri (the rules below) |
| A request passed over as needing rewording | Set aside: no stored reading, and the last two reads were refused by the same reading rule; age since the request was received | `set_aside_work` in `crates/athena-core/src/steward.rs` (the reason from `crate::reading::set_aside_reason`) | Close with the reason "needs rewording" plus the refusing rule, the same close `athena status` already suggests; a request at priority high or urgent is handed to Sri instead |
| A pull request never merged | The job closed landed locally and the host did not take it; its link state is `Open` or `MergedUnverified` with an age above 14 days (estimate) | `unlanded_jobs` and `PrLink`/`LinkState` in `crates/athena-core/src/pr.rs` and `scope_guard.rs` | Hades never closes a pull request on the host. If a later job of the same line has landed, it closes the old job's record with that as the reason; otherwise it hands the pull request to Sri |

A line is held by the scope guard's own count of attempts per line of work (`group_lines`), and the cause is
grouped by the error review's `cause_key`. Hades reuses both and adds no counter. The "two failed attempts" of the
request is `HOLD_ATTEMPTS`. Its note text today says the line "is awaiting diagnosis (not built yet)"
(`Athena::hold_note`), so Hades is the role that gives the held line its diagnosis: ended with a reason, or sent
to Sri.

**Ended or handed to Sri.** Hades ends an item itself only when all of these hold: the evidence is read from the
records above; the item is not governance (section 5); no open request or job still cites it as live. Anything else
is handed to Sri as a work item with the evidence and a proposed reason, and stays open.

## 3. The rules

| # | Rule | Enforced by | Status |
|---|---|---|---|
| R1 | One cut per job, each with its evidence | The cut record (section 6) is keyed by the Hades job id; a second record for one job id is refused by the append-only rule on `records/`; a cut record with no evidence field fails to parse | Mechanism, from build job 2. Prose only before it |
| R2 | Each cut leaves a short note on the owning role's record | The cut record carries `owner` and `note`; a record with either blank fails to parse; the note is listed under the owner by `athena hades notes <role>` | Mechanism, from build jobs 2 and 3. Prose only before them |
| R3 | Hades never adds a check or context of its own | The cut job's diff is checked: it may remove lines from check lists, prompt files, brief builders and docs, and a net addition fails the check. Hades's own prompt and budget are fixed in build job 5 and carry no new check | Mechanism for cut jobs, from build job 5. Prose only for Hades's own prompt before it |
| R4 | Governance checks (permissions, personal data) are cut only with Sri's approval | A constant list of governance checks, built from the checks the policy and personal-data scans use; a cut of a listed check is refused unless the record holds Sri's approval (an approval field in the cut record, set only by a command Sri runs, built in job 3) | Mechanism, from build job 3. Prose only before it |
| R5 | Rollback and restart recovery are out of scope | Nothing: no code path exists that Hades could use to roll back; the cut kinds of section 2 are the whole list | Prose only (a boundary, not a behavior) |
| R6 | Hades does not gate work | No cut record is read by `go`, the drain's work list or the landing; Hades's job is not on the work path | Prose only, like the never-gates rule in `hestia.md` section 2 (the same status) |
| R7 | A cut ends or removes with a reason and never silently | The close function (`Athena::close_with`) takes a reason, and the cut record has a `reason` field that must be non-empty | Mechanism for stuck work, existing `manage.rs`; for the other kinds from build job 2 |

Which are enforced: R1, R2, R3, R4 and R7 each name a mechanism, none of them built yet; R5 and R6 are prose
only. No rule is enforced today: this design has no code, and until the named job lands each one is prose only
too. A rule marked mechanism is made true by a test named in its build job (section 8).

Choosing the cut. When several things qualify, Hades takes the one that carries the most recorded spend
(`cost_dollars` summed over its attempts for stuck work; bytes for context; firings expected saved for checks),
ties broken by oldest evidence. This order is a design choice, not a measured one.

## 4. The note on the owning role's record

The repository has no per-role record today (`crates/athena-data/src/records.rs` defines none, and `records/` was
not read for this design; the spec's `owner` field is the only place that names a role against a requirement). So:

- **Where.** A new record kind, `athena.hades-cut/1`, stored at `records/hades-cuts/<YYYY-MM>/<job id>.json`
  like the sweep records at `records/hestia-sweeps/`. Marked a later build job (job 2); it is not built.
- **What it holds.** The Hades job id; the kind (check, context, stuck); the thing cut and its path or id; the
  evidence (the figures and where they were read); the reason; the action taken (ended, handed to Sri, requested);
  the owner role; the note.
- **Who the owner is.** For a check or sensor, the `owner` of the requirement whose `mechanism` names it
  (`docs/spec.toml`); an unowned check has none, and its record names the role that built the duty or says "no
  owner", which is itself the reason. For context, the role whose prompt or brief it is (Hermes for context
  craft, D130). For a stuck line, the role whose stage or check the cause names; when no role can be named the
  note goes to Sri.
- **The note.** One to three lines, saying what kind of fix did not hold: for example "Ended: a line of the
  planner stage, two attempts rejected for the same unmet criterion, no cause class; a reworded request did not
  fix it." The owner learns the pattern from `athena hades notes <role>`, and `athena status` shows a count per
  role. A role's notes are information; no note blocks anything.

## 5. Governance checks

A check is governance when it enforces permissions (what a role may run or write) or protects personal data (the
scans that keep secrets and personal data out of records and files). Hades may find such a check unowned, never
firing or redundant, but a cut of it needs Sri's approval recorded first. The list of governance checks is a
constant in code (build job 3), so a new governance check is not cut by default for lack of listing; it is built
from the policy scan and the personal-data scans, and a check on neither list is not governance. Where Hades finds
a governance candidate it hands it to Sri with its evidence and cuts nothing in that run.

## 6. A worked example: one stuck line

A line has two failed attempts and no diagnosis. Reading this document alone:

1. **Evidence Hades reads.** `Athena::line_holds` returns a `LineHold` for the line: the line named by its first
   request id, `attempts` (2), and any pull requests the host did not take. It reads the line's attempts
   (`line_attempts`: how each ended, the unmet criterion, spend) and the cause (`cause_key`, `repeated_causes`).
2. **The one cut.** It ends the line's open request with `close_with` and the reason "two attempts did not land
   (rejected for <unmet criterion>); cause: <class or text>; not diagnosed". If a pull request of the line is
   still `Open`, or the request is high or urgent, the cut is handed to Sri: a work item with the same
   evidence, the request left open.
3. **Who is told.** Sri, in the work item or the status line; and the owning role of the cause, through the note.
4. **The note written.** In `athena.hades-cut/1` under the owner: "Ended line <first request id>: 2 attempts
   rejected, same unmet criterion, no diagnosis. A retry with a plan did not hold."
5. **No other effect.** Hades adds no check and no instruction, and a second line stuck in the same run waits for
   the next job.

## 7. Boundary with Hestia, Artemis and the error review

- **Hestia** (`hestia.md`) keeps knowledge, documentation, health and tidiness, and reports. Hestia detects;
  Hades cuts. The retire group that section 6 of `hestia.md` folded into Hestia now belongs to Hades. Hestia's
  rows 2 and 3 (leftover branches, worktrees and caches; unpushed checkpoints) remain detection and report: a
  branch that belongs to a pull request never merged is cut by Hades as stuck work (section 2.3). Cache and
  worktree deletion has no home in the three cut kinds; see section 9. Hestia's sweep still queues the work items
  for Sri, and neither role gates.
- **Artemis, the scope guard** (`scope-guard.md`, `crates/athena-core/src/scope_guard.rs`) weighs work before it
  is queued and watches lines, may pause and hold them, and counts attempts per line. Hades reads that count
  (`line_holds`) and does not change it; it never pauses or defers work. The hold says "awaiting diagnosis"; Hades
  is what answers it.
- **The error review** (`hestia.md` section 11, `Athena::error_review`) groups introspections by cause and queues a
  root-cause request for a repeat. Hades reuses its grouping (`cause_key`) and its request builder. The review
  asks for fixes that add or change code; Hades asks for things to be removed. A cause the review has an open
  request for is not cut while the request is open: the review's fix goes first.
- **Hermes** owns the craft of context efficiency (D130); Hades's context cuts leave their note on Hermes or the
  role that owns the text.

## 8. Build plan

Each job is sized for one producer run (a focused change of a few files, with tests). Nothing is queued.

1. **The cut finder for stuck work.** A pure function that returns the one candidate of section 2.3 with its
   evidence, from `line_holds`, `set_aside_work` and `unlanded_jobs`. Check: a fixture with a held line, a set-aside
   request and an unmerged pull request each returns the expected evidence; two held lines return one. No new
   counter (a test counts that `HOLD_ATTEMPTS` is the only threshold).
2. **The cut record and R1, R2, R7.** `athena.hades-cut/1` in `crates/athena-data/src/records.rs`, with a round-trip
   test, and the one-per-job and non-empty fields. Check: a second record for one job id is refused; a blank
   note or reason fails to parse.
3. **Notes and the governance list (R2, R4).** `athena hades notes <role>`, and the governance list with Sri's
   approval entry. Check: a cut of a listed check without approval is refused; a note is listed under its owner.
4. **Ablation record for context.** Runs a role with and without a piece of context on recorded jobs and records
   the verdicts. Check: a piece that changes a verdict is not a candidate. Until this lands, context is report only.
5. **The check cut finder (section 2.1) and R3.** The unowned, never-firing and overruled finders over
   `docs/spec.toml`, `gate_counts` and the duty list, and the check that a cut job's diff adds nothing to checks
   or prompts. Check: a diff that adds a check line fails; one that only removes passes.
6. **The role.** Registry entry, prompt, budget (estimate: $0.30 and 5 minutes per run), and the explicit command
   `athena hades cut`. Disabled by default in `athena.toml`. Check: with the role disabled, nothing runs; enabled
   and given a fixture with no candidate, it writes "no cut" and nothing else.
7. **Cache and worktree deletion, if Sri wants it (section 10).** A fourth kind with its own allow-list, which
   refuses a path outside Athena's own pattern. Check: a path outside the list is refused. Not planned until Sri
   decides.

## 9. Alternatives considered

1. **Keep Hades folded into Hestia.** The earlier design (D129, `hestia.md` section 6). Rejected: it assumed the
   duty was deletion of branches and caches, mostly deterministic. The request makes Hades about judgement of what
   no longer earns its place, which needs its own evidence, owner notes and Sri's approval for governance, none of
   which fit a report-only sweep. Hestia's sweep also must not hold a role that deletes.
2. **Hades gating work.** Hades could hold a job whose checks it finds useless. Rejected: D127 and D129 keep
   continuity roles off the work path; a cut that blocks work turns a wrong cut into a stoppage.
3. **Cut without an owner note.** Rejected: the owner would repeat the fix that did not hold, which is the
   bitter lesson's point.
4. **Cut many things per run.** Rejected: a wrong cut would be hard to trace to its evidence. One cut per job, as
   the request says.
5. **A new counter for "two failed attempts".** Rejected: `HOLD_ATTEMPTS` and `group_lines` already count it.
6. **Hades also adds a replacement check.** Rejected by the request: Hades never adds.

## 10. Open points

- **Caches and worktrees.** Deleting build caches, worktrees and branches that no pull request names is cleanup
  that is not one of the three cut kinds. This design leaves it as report-only detection in Hestia's rows 2 and 3
  and asks Sri whether it should be a fourth kind. It is not decided here.
- **No instrument for "changes outcomes".** Section 2.2 needs the ablation of build job 4; until then context
  cuts are reports only.
- **Figures.** Every threshold in sections 2 and 8 (60 days, 30 jobs, 10 jobs, 14 days, $0.30, 5 minutes) is an
  estimate, not measured.
- **Owner of a stuck line.** Only some causes name a role; the rest go to Sri. How many is not measured.
