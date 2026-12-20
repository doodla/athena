# Job 20261219-220454-h9d9: verify "Retry OLY-B-S6-01: add critique ledger, parser, test and spec entry"

## Request (verbatim)

> try again on 20261113-073013-c3eb

## Reading (accepted by the user)

Retry of stale job 20261113-073013-c3eb (verified pass, but the branch moved): re-apply its candidate, which adds docs/critique-ledger.toml, a strict parser in athena-core, a test, and the spec mechanism and measure for OLY-B-S6-01. The goal is a machine-readable ledger the spec points to. The audience is whoever reads docs/spec.toml and runs the test.

Assumptions:
- Job 20261113-073013-c3eb: its candidate (9 files) is merged onto the tip and kept; every changed file is a deliverable below. Its findings: (nit) a top-level type error in parse_entries reports `entry 0`, so fix it with an index-free error variant; (minor) check_standard only checks that an Athena entry exists, which is disclosed and accepted, so the measure stays `status: not shown`; (outcome) stale because the branch moved, which a rebase onto the tip addresses.
- Code survey: read docs/spec.toml (OLY-B-S6-01 currently has mechanism "none") and crates/athena-core/src/lib.rs. The candidate adds crates/athena-core/src/critique_ledger.rs and crates/athena-core/tests/critique_ledger.rs. The ledger is a docs/ TOML file, not a record file under crates/, so check_record_file and AnyRecord do not apply. The parser is measured directly by parsing the real ledger and the spec entry in the test.
- The strategy-view test in athena-cli compares docs/design/strategy-view.md with requirements-map.md row S6-1, so the view is regenerated whenever the row changes.
- Term ledger: a TOML file of [[entry]] tables of kind critique, improvement or open_question.
- Consumers: none found for new config; no governance file (athena.toml, defaults.toml, workflows) changes.

## Acceptance criteria

1. [content] docs/spec.toml entry OLY-B-S6-01 has a mechanism naming crates/athena-core/src/critique_ledger.rs and docs/critique-ledger.toml (not "none"), owner "Athena", and a measure ending `status: not shown` that names `cargo test -p athena-core --test critique_ledger`.
2. [content] docs/critique-ledger.toml has [[entry]] tables covering critique, improvement and open_question, each with id, kind, subject, status, text and source, and at least one entry with subject athena.
3. [content] crates/athena-core/src/lib.rs registers the critique_ledger module with a doc line. The parser rejects unknown keys, unknown kinds or statuses, blank text and duplicate ids. A non-array `entry` yields an error without a misleading `entry 0` index.
4. [behavior] Run `cargo test -p athena-core --test critique_ledger`. It parses the real ledger and spec entry and passes. The negative cases (duplicate id, bad kind, no athena entry, missing kind coverage, non-array entry) fail validation, so the test fails if the ledger or validator is removed.
5. [behavior] Run `cargo test -p athena-cli --lib strategy_view_table_matches_the_map`. It passes because docs/design/strategy-view.md matches requirements-map.md row S6-1.
6. [behavior] Run `cargo test`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check`, each as its own command. Each passes on the merged tree, or Athena's recorded same-tree pass (D115) is cited.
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

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criteria run the ledger test and the strategy-view test.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: fmt, clippy and test criteria.
- mechanism: Rules that matter are enforced by mechanism, or explicitly marked prose-only. Here: The validating parser is the mechanism, and the spec measure is `status: not shown`.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base a9a0ea3f7af0 → candidate 760617487939. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                                |   1 +
 crates/athena-core/src/critique_ledger.rs   | 141 ++++++++++++++++++++++++++++
 crates/athena-core/src/lib.rs               |   4 +
 crates/athena-core/tests/critique_ledger.rs | 141 ++++++++++++++++++++++++++++
 docs/critique-ledger.toml                   |  30 ++++++
 docs/design/requirements-map.md             |   2 +-
 docs/design/strategy-view.md                |   9 +-
 docs/spec.toml                              |   4 +-
 xtask/shard-timings.txt                     |   1 +
 9 files changed, 325 insertions(+), 8 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261219-220454-h9d9/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261219-220454-h9d9/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50652281481 for 760617487939f62a0858e2d094a9e3af03f77d9e)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50652281481 for 760617487939f62a0858e2d094a9e3af03f77d9e)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50652281481 for 760617487939f62a0858e2d094a9e3af03f77d9e)
- ci-result: `not a check` passed (Check results for 760617487939f62a0858e2d094a9e3af03f77d9e come from the CI run https://github.com/doodla/athena/actions/runs/50652281481 (1302s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: Run `cargo test`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check`, each as its own command. Each passes on the merged tree, or Athena's recorded same-tree pass (D115) is cited.)

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
