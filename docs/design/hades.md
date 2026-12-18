# Hades: one cut per job, over three kinds of cut

Status: proposed, for Sri to approve. Docs only: no code changes with this note. Decision: D204 in
[`docs/decisions.md`](../decisions.md), which amends D129 and, where they conflict, D203.
Readers: Sri, who approves governance cuts, and the producers who will build the jobs in section 9.

## 1. Role

Hades is the pantheon role for failure and retirement (requirement OLY-2-13 in `docs/spec.toml`). Today the
mechanism is small: `crates/athena-core/src/manage.rs` closes a job with a reason and stops work with the kill
switch (`Athena::close`, `stop`), and nothing removes a check, a piece of context or a stuck request once it is
added. Hades fills that gap with one narrow duty: **each Hades job makes exactly one cut and cites the evidence
for it.** A cut removes or relaxes something that exists; it never adds anything.

Hades follows the bitter lesson (Sutton, "The Bitter Lesson", 13 March 2019): rules written by hand after one
failure are built-in human knowledge, and each must keep paying for itself in measured outcomes. Hades is where
that question is asked, one rule at a time, with the records open.

A Hades job is an ordinary job: it goes through the reading, plan, verify and landing path of any other work. It
does not gate other work (section 7). Rollback of a landed change and restart recovery are out of scope
(rule 5 in section 4); `docs/design/restart-tolerance.md` owns restarts.

## 2. Existing code

Hades reuses and extends what is there; it creates no new record kind and no new store.

- **`docs/design/hestia.md` (extended).** Hestia's sweep (`crates/athena-core/src/hestia.rs`, `DUTIES`) is the
  schedule and the findings record. Hades's candidate finder runs as one more duty of that sweep, and Hestia's
  error review (hestia.md section 11, `Athena::error_review`) already groups repeated causes; Hades starts from its
  output and does not repeat it. Hestia's cleanup rows move to Hades (section 6).
- **`docs/decisions.md` (extended).** D129 folded Hades's cleanup into Hestia; D204 amends it. D203 designed five
  cuts; D204 changes its duty to one cut per job. The log is append-only, so D204 is added at the end.
- **`crates/athena-cli/src/decisions.rs` (reused).** It parses the log and `docs/decision-links.toml`, so the
  amendment link (D129 to D204, status `amended`) is checked by the existing tests
  (`the_real_list_and_log_leave_no_link_unresolved`, the log guard). Hades does not change it unless a test needs a
  fix.
- **`docs/spec.toml`.** The OLY-2-13 row names the mechanism; it is updated to point at this design.

The gate and record sources Hades reads, all existing:

| Source | What it gives | Cut kind |
|---|---|---|
| `crates/athena-core/src/gate_counts.rs` (`gate_counts`, `GateCount`), shown as `StatusView::gate_counts` | per gate (a failed check or an admission rule): jobs it ended and how often a later try landed the same change (overruled) | 1 |
| `athena.toml` and `defaults.toml` check tables (`fmt`, `clippy`, `test`, and the rest) and the rule lists in `crates/athena-core/src/admission.rs`, `crates/athena-core/src/reading.rs` (`check_reading_acceptance`) and `crates/athena-context/src/briefs/reader.rs` (`READING_RULES`) | the full gate list: every gate that could fire | 1 |
| `crates/athena-core/src/status.rs` (`ReadingRuleStats`, `RuleRefusals`) | per reading rule: first and second readings it refused | 1 |
| `docs/spec.toml` (`owner`, `mechanism` fields) and the `mechanism` text of each requirement | who owns a check or sensor | 1 |
| `records/jobs/` (briefs and reading records) and `records/introspections/` | which brief sections a job used, and what each introspection cited | 2 |
| `crates/athena-core/src/scope_guard.rs` (`HOLD_ATTEMPTS`, the line count) and `records/jobs/` | attempts per line of work, diagnosis present or not | 3 |
| `records/work-items/`, `records/interventions/` | requests passed over, with the reason | 3 |
| `crates/athena-core/src/pr.rs` (`all_links`, `PrLink`, kept in the state directory) and the landing records | pull requests opened and never merged | 3 |

## 3. The three cut kinds

Each kind names its evidence, its source and the single action a cut takes.

### Kind 1: a check or sensor with no owner, no firing, or no added value

Evidence and source, for each of three cases kept apart:

1. **Unowned.** A check or sensor that no requirement row of `docs/spec.toml` names in `mechanism` or `owner`, and
   no design doc cites.
2. **Never fires.** A gate on the full gate list (the check tables of `athena.toml` and `defaults.toml`, the
   admission rules, the reading rules) that has no entry in `gate_counts` and refuses nothing in `ReadingRuleStats`
   over a stated window of jobs. "Never fires" is claimed only against the full list: `gate_counts` alone lists only
   gates that ended a job, so a gate absent from it is not shown to be idle unless the full list contains it and
   the window is stated (jobs counted, dates).
3. **Redundant.** A gate whose every ending is also an ending of another gate on the same job (the two failed
   together on each job in the window), shown from the job records.

**Overruled gates are not redundant ones.** A gate with `disagreements` near `ends` fires but is wrong: a later try
landed the same change. That is evidence the gate over-refuses, a case for relaxing it, and it is listed apart from
redundant gates in the cut's evidence. The "same change" signal has a known weakness stated in `gate_counts.rs`
(two different edits of equal size to the same files on a moved base read as the same), so an overruled count is
checked against the two jobs' diffs before a cut.

Action: remove the gate, or relax it (a threshold, or a refusal turned into information in a brief).

### Kind 2: context that changes no outcome

Evidence and source: a section of a brief, a prompt line or a document included in a role's input that the records
show was never cited. Read the brief files of `records/jobs/` for the section, and the introspections and
verdicts for any mention; a section is a candidate when, over a stated window of jobs, no job's outcome, critique
or introspection refers to it, and a replay of a few accepted jobs with the section removed gives the same plan or
verdict. Prompt budgets are in hestia.md row 5; a trimmed prompt is a governance-adjacent change, so it follows
rule 4.

Action: remove the section from the brief or prompt.

### Kind 3: stuck work

Three sub-kinds, each with its own evidence:

1. **Two failed attempts awaiting diagnosis.** A line of work with `HOLD_ATTEMPTS` (2) failed attempts in
   `scope_guard.rs`'s line count and no introspection, intervention or request that diagnoses the cause. Source:
   `records/jobs/` and `records/introspections/`.
2. **Requests passed over as needing rewording.** A request whose readings were refused and which sits with no
   accepted reading. Source: the refused reading records in `records/jobs/` and `records/work-items/`.
3. **Pull requests never merged.** A `PrLink` (`crates/athena-core/src/pr.rs`) with no landing record for its job,
   older than a stated number of days. Source: `all_links` and the landing records.

Action: for each, close the line, or send it to the owning role with the evidence (section 5 works through
sub-kind 1). Closing uses the existing `close` (`manage.rs`).

## 4. Rules

Each rule is marked **enforced** (a named mechanism that exists) or **prose-only** (no code checks it yet).

1. **One cut per job, with evidence.** A Hades job's request names one cut, its kind, and the evidence and source
   from section 3. *Prose-only.* It is to be enforced by the request builder (`steward::StewardRequest`, whose
   acceptance bullets are parsed) in build job H3; until then only the plan critic checks it.
2. **A short note on the owning role's record.** After a cut, one short note is written on the record of the role
   that owned the thing cut (for a check, the role named in `docs/spec.toml`; for a brief section, the role whose
   brief it was), so that role learns why. *Prose-only*, until build job H4 adds the note and a test that it exists
   for a landed cut.
3. **Never adds a check or context.** A Hades change only deletes or relaxes. *Prose-only* for now. The check to be
   built in H3 refuses a diff that adds a gate or a brief section (a test on the diff's added lines).
4. **Governance checks are cut only with Sri's approval.** Permissions checks and personal-data checks (the
   boundary scan) are governance. *Enforced in part:* paths marked `athena-readonly` or `athena-exclude` are refused
   to any job by the admission rules (`crates/athena-core/src/admission.rs`), and a changed `athena.toml` or
   `defaults.toml` is governed content. Anything else Hades classes as governance is *prose-only*: the request must
   carry Sri's approval, and no code reads it.
5. **Rollback and restart recovery are out of scope.** Hades does not undo a landed change and does not resume
   work after a restart. *Prose-only*; there is nothing to enforce, since no Hades code does either.

## 5. Worked example: a stuck line with two failed attempts and no diagnosis

Suppose a request R was tried twice. Job A failed at the `test` check; job B ("try again on A") failed at the
verifier. The scope guard holds the line at `HOLD_ATTEMPTS` (2) and nothing diagnoses it.

1. **Evidence read.** `records/jobs/` for A and B: outcome `failed` for both, the failed check name, the verifier's
   reason. `records/introspections/`: none for R's line, or only one per job and no repeated cause (hestia.md
   section 11 requires two distinct jobs for a repeat, and the two attempts are of one line, so the error review
   has queued nothing). `records/interventions/` and open work items: no request cites A or B.
2. **The one cut.** Kind 3, sub-kind 1. Of the possible actions, the cut is to close the held line with the reason
   "two failed attempts, no diagnosis" rather than let it sit in the queue; it removes the line, and adds nothing.
   If the two failures show a gate was wrong (the same change later landed elsewhere), that is a Kind 1 cut and a
   separate Hades job, because the rule is one cut per job.
3. **Who is told.** The role that owns the failing gate (the `test` check, owner from `docs/spec.toml`; or the
   verifier's owner for the verifier verdict) gets the note, and Sri is told in the job's final report, since a
   closed line is a request of his that did not land.
4. **The note written.** On the owning role's record, one line: "Line of R closed by Hades: jobs A and B failed
   (test; verifier), no diagnosis in introspections or interventions; evidence: job records A and B. Reopen with a
   reworded request." It names the evidence and does not propose a new rule.

## 6. Who owns cache and worktree deletion

Hades owns deletion of what Athena itself made and no longer needs: its own branches, worktrees and build caches.
Hestia keeps the finding: row 2 and the finding half of row 3 of hestia.md section 2 still detect and report, but no
Hestia fix job deletes. A Hades cleanup job takes a Hestia finding, deletes only what matches Athena's own allow-list
pattern and is merged or unreferenced, and reports anything else. The allow-list (hestia.md section 2, "Provably
Athena's own") moves with the deletion, to Hades. Cleanup is a duty of Hades but is not a cut: it deletes
artifacts, not rules, so it is not subject to the one-cut-per-job rule. Until build job H5 lands, no code deletes,
and the rule stays prose-only as in hestia.md.

## 7. Boundaries

- **Hestia** keeps knowledge, documentation, health and the sweep. It does not gate work and still does not
  (D127, D129); neither does Hades. Hestia's findings feed Hades; Hades does not edit Hestia's checks except by a
  cut of one.
- **Hestia's error review (hestia.md section 11).** The review groups repeated causes and queues a request to fix
  the cause, which adds or repairs. Hades starts later, from the gate counts, and cuts. They share no trigger: the
  review runs on a recorded introspection; Hades runs as a sweep duty. A cause the review already has open is not
  also cut by Hades, so the two requests do not collide.
- **Artemis** owns the scope guard (D127): it weighs work before it is queued and pauses lines. A Hades cut of a
  scope-guard rule is a Kind 1 cut like any other, approved as a governance cut if the rule protects permissions.
  Hades never defers or pauses work; the line hold stays Artemis's, and Hades only acts on a line the guard has
  already held.
- **Poseidon and Demeter** are unchanged: Poseidon's disk guard (`disk.rs`) stays; Demeter's cost view may inform
  which cut is worth the effort.

## 8. Alternatives considered

1. **Keep Hades folded into Hestia.** Rejected: Hestia's passes add review requests and report; a retirement duty
   needs its own approval rule (governance cuts) and its own measure (cuts that held). D129 deferred a split until
   cleanup exceeded half of findings; the cleanup and the cuts are now different work with different owners, so
   the split trigger of hestia.md section 6 is moved here.
2. **Hades gates work**, blocking a job until stale checks are cut. Rejected: gating belongs to Artemis and Hestia
   does not gate (D127); a gate would block jobs on a clean-up question and make Hades a new rule itself.
3. **Five cuts in one job**, as D203 designed. Rejected: too large to review; one cut per job keeps each
   reviewable and each measured. The five cuts of D203 stay as backlog items (section 10).
4. **Only lower budgets.** Rejected: it cuts spend without asking whether the rule works.

## 9. Build plan

Each job is one producer run, with a check. None is queued by this note.

- **H1. Candidate finder for Kind 1, reporting only.** A pure function over `StatusView::gate_counts`, the full
  gate list and the reading-rule stats, returning unowned, never-firing, redundant and overruled gates in four
  separate lists. Check: a fixture with one gate of each case is listed under its own case, and an overruled gate
  never appears under redundant. Depends on: none.
- **H2. Candidate finder for Kinds 2 and 3.** Stuck lines (two failed attempts, no diagnosis), requests passed
  over, never-merged `PrLink`s, and uncited brief sections, reporting only. Check: fixtures per sub-kind; a line
  with an introspection is not listed. Depends on: none.
- **H3. The Hades request builder.** Builds one request per cut with the evidence and refuses a diff that adds a
  gate or a brief section. Check: a request naming two cuts is refused; a diff adding a check is refused; a pure
  deletion passes. Depends on: H1, H2.
- **H4. The note on the owning role's record**, and the sweep duty that runs the finders. Check: a landed cut has
  its note; the duty appears in `DUTIES` and the test that compares the table with hestia.md section 13 passes.
  Depends on: H3.
- **H5. Cleanup deletion with the allow-list.** A job that deletes Athena's own merged branches, worktrees and
  caches, refusing any path outside the pattern. Check: throwaway repository with merged, unmerged and foreign
  branches; a foreign path is never deleted. Depends on: none (replaces hestia.md job 6's deletion part).
- **H6. Sri's approval for governance cuts.** A request marked governance is not queued without his approval line.
  Check: a governance request without the line is refused. Depends on: H3.

## 10. The five approved cuts and queue order

D203 recorded five cuts Sri approved on 17 December after three reviews: stop turning every failure into a new
refusing rule; relax reading rules that refuse over labels and keywords; shrink the planner and critic loop; stop a
misread verdict ending a whole job (D202 does the first part); put Sri's requests ahead of Athena's own work. Each
is a single cut, so each is one Hades job of the kinds above, in the order Sri sets. The figures in D203 (for
example 651 of 657 error reviews proposing something new, planning at 44% of spend) are relayed from Sri's
reviews and not re-measured here.

Queue order stays as D203 left it: the drain's sort (`crates/athena-cli/src/drain.rs`) has no term for who filed
an item, so putting Sri's requests ahead is **prose-only**, set by the `Priority:` line; the term for the filer is a
later job.

## 11. Not done

No code, prompt, role registry, `athena.toml`, `defaults.toml` or workflow change, and no cut is made by this
job. No figure here is measured; every number in section 10 is relayed.
