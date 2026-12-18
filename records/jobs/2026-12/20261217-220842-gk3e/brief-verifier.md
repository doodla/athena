# Job 20261217-220842-gk3e: verify "Add an evidence-first working method to the Hades design"

## Request (verbatim)

> I think the main key thing is that everything needs to track against movement in the system. If something is failing you have to understand why things are failing. Really dig through it without any opinion until you have an opinion and then just store it and see if more evidence comes your way. You need to be evidence
> 
> Yeah. Evidence based.
> 
> ---
> Relay note from the person running Athena: Sri's words above, unchanged, sent as guidance for Hades (20261215-091445-50y0) and the five-cuts request (20261217-162035-bhbx). The second line is Sri's reply when asked whether to pass the first on.

## Reading (accepted by the user)

Sri's relayed guidance is that Hades and the five cuts must track against movement in the system, find out why things fail, hold no opinion until the evidence supports one, then store it and revise as evidence arrives. I read this as a docs change that writes this method into docs/design/hades.md and records it in a new appended decision. It also settles the open findings from jobs 20261215-091445-50y0 and 20261217-162035-bhbx.

Assumptions:
- Goal and audience: the goal is that Hades's design and judgments rest on evidence; the audience is Sri, who judges the design, and the roles that read docs/design/hades.md.
- Existing code: docs/design/hades.md (landed by job 20261217-162035-bhbx), docs/design/hestia.md, docs/decisions.md (D203 is the latest entry), docs/decision-links.toml, crates/athena-cli/src/main.rs and crates/athena-cli/src/drain.rs for the priority record. The change extends these and creates none.
- Job 20261217-162035-bhbx landed hades.md, D203, the CHANGELOG item and the docs/spec.toml row. That work is kept and extended, not redone. The files it changed are listed as deliverables here: docs/design/hades.md, docs/decisions.md, CHANGELOG.md and docs/spec.toml.
- Job 20261215-091445-50y0 was rejected, and its Hades design was superseded by the landed design. Its docs/design/hestia.md change is addressed by fixing the row 2 pointer, if hestia.md still carries it, as listed in the criteria. Its docs/decisions.md, CHANGELOG.md and docs/spec.toml changes are not re-applied, because the landed D203 covers them. Its findings are addressed or shown not to apply in the criteria, and docs/decision-links.toml stays untouched unless an amended link is chosen.
- Defaults applied: the standing defaults evidence, outcome-check, behavior-evidence and small apply. Every number carries a source or an 'estimate' label, and the change stays one focused docs change.
- Term 'movement in the system' is read as measurable change in Athena's records: spend, landing rate, refusal counts and queue wait. No new metric or code is built.
- The relay note says this is guidance, not a feature. The docs-only reading is the smallest reading that makes it binding on Hades. Enforcement by mechanism is left to a later job and marked prose-only in the design.

## Acceptance criteria

1. [content] docs/design/hades.md has a new section on the evidence method with four steps: (1) every cut names the measured movement it should change (spend, landing rate, refusals, queue wait) and the records source for it; (2) a failure is diagnosed from the records for why it failed before any cut is proposed; (3) no verdict is held until the evidence supports one, and then the verdict is stored with its evidence; (4) a stored verdict is revisited when new evidence arrives, with the later outcome recorded against the movement it was meant to change. Each of the five cuts names its movement and the records it is checked against.
2. [content] Job 20261217-162035-bhbx finding: the Queue order section of docs/design/hades.md names the existing `athena priority <job> <level>` record as the practical way to put Hades first today. It cites crates/athena-cli/src/main.rs (a later priority record wins over the request's words, and the item is never demoted by tier caps) and drain.rs (priority records in the order). It keeps the conclusion that ordering by who filed an item is prose-only.
3. [content] Job 20261215-091445-50y0 findings: (a) the new decision does not claim to amend D129 in a way that needs an unrecorded link. Either it says D129 stands for Hestia's sweep and only the cleanup duty moves to Hades, or it adds an amended link to docs/decision-links.toml, which is then a deliverable. (b) The hestia.md row 2 pointer to hades.md section 7 is made accurate: it says cache and worktree deletion has no owner yet, or it points to a section that does own it. (c) The hades.md citations are correct: ReadingRuleStats is in crates/athena-core/src/status.rs and unlanded_jobs is private in scope_guard.rs. (d) The 'never fires' evidence names a complete list of gates to count against (the check config and admission rule registry) and does not use gate_counts overruled-gate counts as a measure of overlap with the verifier.
4. [content] docs/decisions.md gains a new appended decision (D204) with a Provenance bullet that cites Sri's relayed words and jobs 20261215-091445-50y0 and 20261217-162035-bhbx. No existing entry of docs/decisions.md is edited.
5. [content] CHANGELOG.md has an item for this change. Checked with `git diff`: no Rust code, athena.toml, defaults.toml, workflow or file under records/ changes.
6. [behavior] Run `cargo test` and then `cargo clippy`, each as its own command, and `cargo fmt --check`. The decisions, decision-links and policy tests pass, including the check on amended-phrase links, and the recorded fmt, clippy and test checks pass on the final tree (D115).

## Expected deliverables

- docs/design/hades.md (modify)
- docs/decisions.md (modify)
- CHANGELOG.md (modify)
- docs/design/hestia.md (modify)
- docs/spec.toml (modify)
- docs/decision-links.toml (modify)

## Out of scope

- Rust code, prompts, the role registry, athena.toml, defaults.toml and workflows: no mechanism is built here.
- Implementing any of the five cuts.
- Editing existing entries of docs/decisions.md or anything under records/.
- Re-measuring the relayed figures from Sri's reviews.
- Rollback and restart recovery.

## User defaults that apply

- evidence: Claims cite their sources, and numbers are measured or labeled as estimates. Here: The new method requires each cut to cite a records source and label estimates.
- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Each cut is tied to the movement it should change.
- small: Prefer one focused change; size is a design choice, not a wish list. Here: One docs-only change.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base 27924febd7b4 → candidate bd2e51a6bfc6. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md         |  1 +
 docs/decisions.md    | 21 +++++++++++++++++++++
 docs/design/hades.md | 38 ++++++++++++++++++++++++++++++++++++++
 3 files changed, 60 insertions(+)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261217-220842-gk3e/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261217-220842-gk3e/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (not run: every changed path matches skip_when_only (docs/, *.md))
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (not run: every changed path matches skip_when_only (docs/, *.md))
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50217380197 for bd2e51a6bfc63f64b333820d1978ef290d65efd5)
- ci-result: `not a check` passed (Check results for bd2e51a6bfc63f64b333820d1978ef290d65efd5 come from the CI run https://github.com/doodla/athena/actions/runs/50217380197 (781s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: Run `cargo test` and then `cargo clippy`, each as its own command, and `cargo fmt --check`. The decisions, decision-links and policy tests pass, including the check on amended-phrase links, and the recorded fmt, clippy and test checks pass on the final tree (D115).)

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
