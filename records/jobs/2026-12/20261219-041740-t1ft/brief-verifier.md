# Job 20261219-041740-t1ft: verify "Build Hades cut 1 gate list report that counts reading-rule refusals"

## Request (verbatim)

> try again on 20261218-153423-v6g5

## Reading (accepted by the user)

Retry of job 20261218-153423-v6g5 (rejected for its gate list marking reading rules 'never fired'). It builds the cut-1 gate list report in gate_counts.rs from the base, counting each reading rule's refusals from the recorded reading_attempt.refusal, with 'not measured' where a gate's records are not read. The audience is Sri and the Hades design, which needs a true list of silent gates before any cut.

Assumptions:
- Job 20261218-153423-v6g5 addressed: its candidate is discarded and this retry starts from base, so it rebuilds job 1 of docs/design/hades.md section 11 with every finding fixed. Major (reading rules always 'never fired'): fixed by counting refusals from reading_attempt.refusal.rule. Minor 1 (known_gate_names omitted 'build-output', 'study-outside-directory', 'study-one-directory', 'check_reading_size'): fixed by listing them. Minor 2 (drift tests read source text): fixed by a compiler-checked single source of names where feasible, otherwise the limit is recorded in the decision's Tradeoff.
- Files that candidate changed, all kept as deliverables: CHANGELOG.md, crates/athena-core/src/admission.rs, crates/athena-core/src/gate_counts.rs, crates/athena-core/src/reading/checks.rs, docs/decision-links.toml, docs/decisions.md, docs/design/hades.md. crates/athena-core/src/status.rs was in the old scope and is kept as a possible deliverable.
- Code survey: read crates/athena-core/src/gate_counts.rs (gate_counts and gates_of count ends only from job verification checks and candidate.violations; GateCount has gate, ends and disagreements) and crates/athena-core/src/status.rs (ReadingRuleStats::compute reads Invocation.reading_attempt.refusal.rule for reader invocations but only over the newest READING_WINDOW=50 first readings). The report needs all-time refusal counts, so it adds a reader that is not windowed, or it reuses a shared helper in status.rs. No new record or data file is added, so no records allow-list change is needed. The entry point is a new public function in gate_counts.rs taking &Records.
- Existing code: extends crates/athena-core/src/gate_counts.rs and reuses the rule names in crates/athena-core/src/admission.rs, crates/athena-core/src/reading/checks.rs and crates/athena-core/src/status.rs (RuleRefusals, ReadingRuleStats); docs/design/hades.md section 5.1 defines 'never fires' as 'ended no job and rejected nothing'.
- Records measure: this is a read-only report over records, so no refusal rule changes. The expected output is checked against the records by reading counts back from the fixture shapes.
- Report groups: never_fired (0 ends and 0 refusals, measured), overruled (disagreements > 0), redundant (ended exactly the same jobs as another gate), and not_measured (a gate whose firings come from a source the report does not read). A gate with recorded firings is never in never_fired.
- Decision numbering: the new decision is appended after the highest existing number in docs/decisions.md. It has a Provenance bullet, and amends the earlier Hades design decision, with a link in docs/decision-links.toml only if it amends or supersedes.
- Out of scope in effect: no new refusal rule, no queue-order change and no prompt change, so prompt headroom is untouched.

## Acceptance criteria

1. [behavior] A unit test in crates/athena-core/src/gate_counts.rs builds fixture Records in the recorded shape of real reader refusals (reader Invocation with reading_attempt.refusal.rule set): one reading rule that refused several readings, and one rule that refused none. `cargo test -p athena-core gate_counts` passes. The test asserts the refusing rule shows its real count and is not in never_fired, and the other rule is in never_fired.
2. [behavior] A unit test in the same module builds fixtures with one gate that ended no job, one that ended jobs and was overruled, and one that ended the same jobs as another gate. `cargo test -p athena-core gate_counts` passes and asserts each lands in its own group (never fired, overruled, redundant).
3. [content] The diff to crates/athena-core/src/gate_counts.rs adds a public report function that takes &Records and returns every gate from the full list, including gates with 0 ends. Each row has ends, disagreements and, for reading rules, refusals counted over all recorded reader invocations (not the 50-reading window). A Grep of the diff finds it.
4. [content] A gate whose firings the report cannot read is printed as 'not measured', never 'never fired'. The full list includes 'build-output', 'study-outside-directory', 'study-one-directory' and 'check_reading_size' as well as the admission rules, the reading rules and the checks. A test fails when a rule is added without being listed. The diff shows the names are reused from admission.rs and reading/checks.rs, not copied.
5. [content] The code and doc comment keep 'overruled' apart from 'redundant', and say gate_counts is not a measure of overlap with the verifier.
6. [behavior] `cargo test`, `cargo clippy` and `cargo fmt --check` pass on the final tree, per the recorded Athena checks (D115).
7. [content] CHANGELOG.md has an entry for the job. docs/design/hades.md says build plan job 1 is built. docs/decisions.md has a new appended decision with a Provenance bullet that records the reading-rule source and the 'not measured' rule, with no existing entry edited. docs/decision-links.toml changes only if the decision amends or supersedes an earlier one.
8. [content] The diff adds no new check, refusal rule, prompt line or queue-order change (design R3), and touches no file in records/, athena.toml or defaults.toml.

## Expected deliverables

- crates/athena-core/src/gate_counts.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)
- docs/design/hades.md (modify)
- crates/athena-core/src/admission.rs (modify)
- crates/athena-core/src/reading/checks.rs (modify)
- crates/athena-core/src/status.rs (modify)
- docs/decision-links.toml (modify)

## Out of scope

- Build plan jobs 2 to 8 (unowned check finder, stuck-work finder, cut-adds-nothing check, cut note check, error review cut, filer in queue order, role registration)
- Making any actual cut or removing any gate
- New refusal rules, queue-order changes or prompt changes
- Rollback and restart recovery
- Deleting caches or worktrees
- Edits to records/, athena.toml or defaults.toml

## User defaults that apply

- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: Unit tests plus cargo test, clippy and fmt criteria.
- verified: Done means independently verified, and user-facing behavior is verified by exercising it. Here: Behavior criteria name cargo test runs on fixtures in the recorded shape.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: Tests assert a refusing rule shows a non-zero count, not that fields exist.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: Counts reading refusals from their real record source, not a patch for one rule.
- strangers: Code, commits, docs, and records are written for an outside reader. Here: Doc comments and decision written for an outside reader.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base b0ba4ea22d57 → candidate 30530a777769. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                             |   1 +
 crates/athena-cap-change/src/lib.rs      |   2 +-
 crates/athena-cap-study/src/lib.rs       |   6 +-
 crates/athena-core/src/admission.rs      |  68 ++++-
 crates/athena-core/src/gate_counts.rs    | 437 ++++++++++++++++++++++++++++++-
 crates/athena-core/src/reading.rs        |   2 +-
 crates/athena-core/src/reading/checks.rs |  25 ++
 docs/decisions.md                        |  41 +++
 docs/design/hades.md                     |  11 +-
 9 files changed, 569 insertions(+), 24 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261219-041740-t1ft/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261219-041740-t1ft/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50446270020 for 30530a777769b24e10bc3b1b953c13b580a403dd)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50446270020 for 30530a777769b24e10bc3b1b953c13b580a403dd)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50446270020 for 30530a777769b24e10bc3b1b953c13b580a403dd)
- ci-result: `not a check` passed (Check results for 30530a777769b24e10bc3b1b953c13b580a403dd come from the CI run https://github.com/doodla/athena/actions/runs/50446270020 (1149s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: `cargo test`, `cargo clippy` and `cargo fmt --check` pass on the final tree, per the recorded Athena checks (D115).)

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
