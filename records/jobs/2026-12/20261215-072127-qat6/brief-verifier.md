# Job 20261215-072127-qat6: verify "Design restart-tolerant drain and evaluate adopting Temporal"

## Request (verbatim)

> Make Athena not care about restarts. Consider adopting temporal

## Reading (accepted by the user)

Write a design doc making Athena's drain/job pipeline survive process restarts without special handling, comparing adopting Temporal against extending the existing async-drain and records design. Audience: the maintainer deciding whether to adopt Temporal; no code is built in this job.

Assumptions:
- Existing code: docs/design/async-drain.md, docs/architecture.md, docs/records.md and crates/athena-cli/src/drain.rs are the current drain and restart behavior the design builds on.
- Goal: after a kill or restart at any point, the drain resumes each job without duplicate landing or lost work; audience is the maintainer, who judges the Temporal decision.
- Temporal is evaluated, not adopted: the doc compares it with extending the current records-based resume (buy-first default), and recommends one.
- Deliverable is a new design doc plus an appended decision in docs/decisions.md with a Provenance bullet; no Rust code changes, so no code survey is needed.
- Term ladder: not used in this reading; no structural terms from the request need defining.
- Restart means the Athena process stops and starts again mid-job, mid-drain or mid-landing.

## Acceptance criteria

1. [content] A new doc docs/design/restart-tolerance.md lists each drain/job step in crates/athena-cli/src/drain.rs and states, per step, what a restart there does today and what it must do (checked by reading the doc against that file).
2. [content] The design has an Existing code section that reuses or extends docs/design/async-drain.md, docs/records.md and crates/athena-cli/src/drain.rs, naming which parts are kept.
3. [content] The doc compares at least two alternatives (adopt Temporal; extend the existing records-based resume), with cost, operational burden, Rust SDK maturity and a recommendation. Claims cite sources, and unmeasured numbers are labeled estimates.
4. [content] A new appended entry in docs/decisions.md records the Temporal call with a Provenance bullet; no existing entry or records/ file is edited.
5. [content] CHANGELOG.md has an entry for the change, and the diff touches only the deliverables.

## Expected deliverables

- docs/design/restart-tolerance.md (create)
- docs/decisions.md (modify)
- CHANGELOG.md (modify)
- docs/design/async-drain.md (modify)
- docs/decision-links.toml (modify)

## Out of scope

- Implementing the restart-tolerant drain or integrating the Temporal SDK in code
- Editing existing entries in docs/decisions.md or anything under records/

## User defaults that apply

- designed: Significant designs are written down with alternatives and reviewed before they are built. Here: Request is read as a written design with alternatives before any build.
- buy-first: Adopt good, maintained tools and crates before building; build only for needs they don't meet, and record the call. Here: Temporal is compared as an adopt option before building more.
- evidence: Claims cite their sources, and numbers are measured or labeled as estimates. Here: Claims cite sources and estimates are labeled.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base 3e1ee41b2b83 → candidate 90b7b7c28802. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                     |   4 +
 docs/decision-links.toml         |   7 ++
 docs/decisions.md                |  30 ++++++++
 docs/design/async-drain.md       |   4 +
 docs/design/restart-tolerance.md | 154 +++++++++++++++++++++++++++++++++++++++
 5 files changed, 199 insertions(+)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261215-072127-qat6/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261215-072127-qat6/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (not run: every changed path matches skip_when_only (docs/, *.md))
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (not run: every changed path matches skip_when_only (docs/, *.md))
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49549788757 for 90b7b7c28802792300fe8358c9f822a7eb6f70e1)
- ci-result: `not a check` passed (Check results for 90b7b7c28802792300fe8358c9f822a7eb6f70e1 come from the CI run https://github.com/doodla/athena/actions/runs/49549788757 (1023s): fmt success, clippy success, test success.)

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
