# Job 20261218-153423-v6g5: verify "Add Hades gate list report (cut 1 evidence) to gate_counts"

## Request (verbatim)

> Build Hades as a working role, starting with cut 1.
> 
> ---
> Relay note from the person running Athena: Sri approved this wording ("yes, file the Hades build"). The design is already on main in the Hades design doc: five cuts, the evidence-first method, the one-cut role and D204. Earlier tries landed only the design; no Hades code exists yet. This request is for the working role itself, beginning with cut 1.

## Reading (accepted by the user)

Reads "cut 1" as the first buildable piece of the Hades design, build plan job 1: a gate list report that names every check, admission rule and reading rule with its ends and disagreements, grouped into never-fired, overruled and redundant. It extends gate_counts.rs and changes no refusal rule, queue order or prompt.

Assumptions:
- Goal and audience: give Hades its first working piece of evidence tooling; the audience is Sri and the later producers who build jobs 2 to 8 of docs/design/hades.md section 11.
- Ambiguity: 'cut 1' is read as build plan job 1 of docs/design/hades.md section 11 (gate list report), not D203's cut 1 (error review, job 6) and not the whole role. The design says each job is one producer run, so the full role is built over later jobs.
- Existing code: extends crates/athena-core/src/gate_counts.rs (GateCount, gate_counts, gates_of, same_change) and reuses the printed counts in crates/athena-core/src/status.rs; reads docs/design/hades.md sections 5.1, 11 and 12 and the D203, D204 and D206 entries in docs/decisions.md.
- Code survey: read crates/athena-core/src/gate_counts.rs. gate_counts(records) walks request_jobs, takes gates from failed checks (else the verifier) plus candidate violation rules, and counts a gate overruled when a landed 'try again on' retry has the same change. It lists only gates that ended at least one job, so a never-fired gate is absent today. The producer must read crates/athena-core/src/admission.rs, crates/athena-core/src/reading/checks.rs and the check config in athena.toml and defaults.toml to enumerate the full gate list by name. No record or data file is added under crates/, so check_record_file and AnyRecord are not touched. The property is measured directly by a unit test over fixture Records.
- Redundant means another gate also ended the same jobs; overruled means disagreements above 0. The two stay in separate groups, as design section 5.1 requires. This is a new report function over existing records, so no new metric or record type is built.
- Not a refusal change: nothing refuses more readings; expected 0% of newly refused readings.
- Consumers: none found for any new config key; no config file is expected to change. The report is a pure function, optionally shown by athena status.
- Environment: none; no CI workflow, push, PR or records-branch read is needed.

## Acceptance criteria

1. [behavior] A new unit test in crates/athena-core/src/gate_counts.rs builds fixture Records with one gate that never ended a job, one that ended jobs and was overruled, and one that ended the same jobs as another gate. `cargo test -p athena-core gate_counts` passes, and the test asserts each gate appears in its own group (never fired, overruled, redundant).
2. [content] The diff to crates/athena-core/src/gate_counts.rs adds a public report function that takes the full list of gate names (checks, admission rules, reading rules) and returns every one with ends and disagreements, including gates with 0 ends. A Grep of the diff finds it.
3. [content] The gate-name enumeration reuses the existing sources: the check config, the admission rules in admission.rs and the reading rules in reading/checks.rs. A Grep of the diff shows no hard-coded copy of rule names that could drift, or a test fails when a rule is added without being listed.
4. [content] The 'overruled' group is kept apart from 'redundant' in the code and its doc comment, and the doc comment says gate_counts is not a measure of overlap with the verifier.
5. [behavior] `cargo test`, `cargo clippy` and `cargo fmt --check` pass on the final tree, per the recorded Athena checks (D115).
6. [content] CHANGELOG.md has an entry for the job. docs/design/hades.md has its status or build plan note updated to say job 1 is built. The change is recorded in a new appended decision in docs/decisions.md with a Provenance bullet, and no existing entry is edited. The remaining deliverables stay within the files listed.
7. [content] The diff adds no new check, rule, prompt line or queue-order change, as the design's R3 requires of Hades work. The diff touches no file in records/, athena.toml or defaults.toml.

## Expected deliverables

- crates/athena-core/src/gate_counts.rs (modify)
- CHANGELOG.md (modify)
- docs/design/hades.md (modify)
- docs/decisions.md (modify)
- crates/athena-core/src/status.rs (modify)
- crates/athena-core/src/admission.rs (modify)
- crates/athena-core/src/reading/checks.rs (modify)
- docs/decision-links.toml (modify)

## Out of scope

- Build plan jobs 2 to 8 (unowned check finder, stuck-work finder, cut-adds-nothing check, cut note check, error review cut, filer in queue order, role registration)
- Making any actual cut or removing any gate
- New refusal rules, queue-order changes or prompt changes
- Rollback and restart recovery
- Deleting caches or worktrees

## User defaults that apply

- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: Criterion requires a passing unit test plus clippy and fmt.
- strangers: Code, commits, docs, and records are written for an outside reader. Here: Doc comments and the design note are written for outside readers.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: The criteria check the grouping behavior with a fixture test, not wiring.
- mechanism: Rules that matter are enforced by mechanism, or explicitly marked prose-only. Here: The report is code, and the design's prose-only rules remain marked as such.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base 4606a677bdd5 → candidate d88eff2e3d05. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                             |   1 +
 crates/athena-core/src/admission.rs      |  17 ++
 crates/athena-core/src/gate_counts.rs    | 273 +++++++++++++++++++++++++++++++
 crates/athena-core/src/reading/checks.rs |  20 +++
 docs/decision-links.toml                 |   6 +
 docs/decisions.md                        |  36 ++++
 docs/design/hades.md                     |   9 +-
 7 files changed, 359 insertions(+), 3 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261218-153423-v6g5/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261218-153423-v6g5/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50426376237 for d88eff2e3d0527ec9f84535814b83660d745e900)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50426376237 for d88eff2e3d0527ec9f84535814b83660d745e900)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50426376237 for d88eff2e3d0527ec9f84535814b83660d745e900)
- ci-result: `not a check` passed (Check results for d88eff2e3d0527ec9f84535814b83660d745e900 come from the CI run https://github.com/doodla/athena/actions/runs/50426376237 (1491s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: `cargo test`, `cargo clippy` and `cargo fmt --check` pass on the final tree, per the recorded Athena checks (D115).)

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
