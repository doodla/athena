# Job 20261220-184517-ztc8: verify "Add critique ledger mechanism for OLY-B-S6-01 with non-array test"

## Request (verbatim)

> try again on 20261219-220454-h9d9

## Reading (accepted by the user)

Retry of rejected job 20261219-220454-h9d9 (itself a retry of 20261113-073013-c3eb). Rebuild the candidate (ledger file, strict parser in athena-core, test, spec mechanism and measure) and fix both findings: a non-array `entry` must give an index-free error, and a test must cover it and fail without the fix. Goal: a machine-readable ledger the spec points to; audience: readers of docs/spec.toml who run the test.

Assumptions:
- Code survey: I grepped the repo; crates/athena-core/src/critique_ledger.rs does not exist, so the work is rebuilt from the base. docs/spec.toml:3021-3027 has OLY-B-S6-01 with mechanism "none". crates/athena-core/src/lib.rs registers modules. The ledger is a docs TOML file, not a record under crates/, so check_record_file/AnyRecord are not touched.
- Job 20261219-220454-h9d9 findings addressed: (1) the non-array `entry` error uses an index-free variant (e.g. EntryNotArray, message "`entry` must be an array of tables") and not NotATable{index:0}; (2) a new test feeds `entry = 1` and `[entry]` and asserts an error without 'entry 0'.
- All nine files changed by that candidate are kept as deliverables and re-created: CHANGELOG.md, critique_ledger.rs, lib.rs, tests/critique_ledger.rs, docs/critique-ledger.toml, requirements-map.md, strategy-view.md, spec.toml, shard-timings.txt.
- The producer must show the non-array test fails with the fix reverted, per the earlier prevention for criteria naming a specific case.
- Governance files (athena.toml, defaults.toml, workflows) are not needed and not changed.

## Acceptance criteria

1. [content] docs/spec.toml entry OLY-B-S6-01 has a mechanism naming crates/athena-core/src/critique_ledger.rs and docs/critique-ledger.toml (not "none"), owner "Athena", and a measure ending `status: not shown` that names `cargo test -p athena-core --test critique_ledger`.
2. [content] docs/critique-ledger.toml has [[entry]] tables covering critique, improvement and open_question, each with id, kind, subject, status, text and source, and at least one entry with subject athena.
3. [content] crates/athena-core/src/critique_ledger.rs rejects unknown keys, kinds, statuses, blank text and duplicate ids. A non-array `entry` returns a dedicated variant whose message has no index (grep finds no `entry 0` text and NotATable is not used for it). lib.rs registers the module with a doc line.
4. [behavior] Run `cargo test -p athena-core --test critique_ledger`. It parses the real ledger and spec entry and passes. A named test feeds `entry = 1` and `[entry]` and asserts an error not containing 'entry 0'; negative cases (duplicate id, bad kind, no athena entry, missing kind coverage) also fail validation.
5. [behavior] Run `cargo test -p athena-cli --lib strategy_view_table_matches_the_map`. It passes because docs/design/strategy-view.md matches requirements-map.md row S6-1.
6. [behavior] Run `cargo test`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check`, each as its own command. Each passes on the final tree, or Athena's recorded same-tree pass (D115) is cited.
7. [content] xtask/shard-timings.txt lists the new critique_ledger test. CHANGELOG.md has an entry for this job. No existing entry of docs/decisions.md and nothing under records/ is edited.

## Expected deliverables

- docs/spec.toml (modify)
- docs/critique-ledger.toml (create)
- crates/athena-core/src/critique_ledger.rs (create)
- crates/athena-core/src/lib.rs (modify)
- crates/athena-core/tests/critique_ledger.rs (create)
- CHANGELOG.md (modify)
- docs/design/requirements-map.md (modify)
- docs/design/strategy-view.md (modify)
- xtask/shard-timings.txt (modify)

## Out of scope

- Adding an `athena status` line for the ledger
- Changing athena.toml, defaults.toml or CI workflows
- Editing existing entries of docs/decisions.md or anything under records/
- Automatically generating ledger entries from reviews or runs
- Adding severity, impact or effort fields to the ledger
- Strengthening check_standard beyond an athena-subject entry check

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criteria run the ledger test, including the non-array case, and check the spec entry.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: New test file plus fmt, clippy and test criteria.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: The non-array criterion names a test that must fail without the fix.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base 8c21f72f388b → candidate 3aa53cd9838d. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                                |   1 +
 crates/athena-core/src/critique_ledger.rs   | 137 ++++++++++++++++++++++++++++
 crates/athena-core/src/lib.rs               |   3 +
 crates/athena-core/tests/critique_ledger.rs | 126 +++++++++++++++++++++++++
 docs/critique-ledger.toml                   |  27 ++++++
 docs/design/requirements-map.md             |   2 +-
 docs/design/strategy-view.md                |   8 +-
 docs/spec.toml                              |   4 +-
 xtask/shard-timings.txt                     |   1 +
 9 files changed, 302 insertions(+), 7 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261220-184517-ztc8/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261220-184517-ztc8/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50673577134 for 3aa53cd9838d6989f30c72b92c039ca8de8757e9)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50673577134 for 3aa53cd9838d6989f30c72b92c039ca8de8757e9)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50673577134 for 3aa53cd9838d6989f30c72b92c039ca8de8757e9)
- ci-result: `not a check` passed (Check results for 3aa53cd9838d6989f30c72b92c039ca8de8757e9 come from the CI run https://github.com/doodla/athena/actions/runs/50673577134 (1077s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: Run `cargo test`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check`, each as its own command. Each passes on the final tree, or Athena's recorded same-tree pass (D115) is cited.)

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
