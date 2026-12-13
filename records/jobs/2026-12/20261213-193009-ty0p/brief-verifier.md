# Job 20261213-193009-ty0p: verify "Add spec requirements for the pause, Resume and budget-stop headings"

## Request (verbatim)

> try again on 20261213-190318-aw78

## Reading (accepted by the user)

Retry of job 20261213-190318-aw78, which failed because the producer's structured output was invalid, so no candidate exists. Add OLY-A-61..63 to docs/spec.toml, each sourced to one of the three BRIEF.md headings the xtask spec test reports as having no requirement, plus a CHANGELOG.md entry. The audience is the verifier and CI.

Assumptions:
- Job 20261213-190318-aw78 produced no candidate (no changed files), so nothing is kept or dropped; this job redoes its docs/spec.toml and CHANGELOG.md work from the base. Its structured-output failure is handled by keeping the change small and the report simple.
- The earlier proposal to change how Athena handles structured-output retry exhaustion (drain/pipeline code) is out of scope here; it is a separate job. Dropped here, not redone.
- Goal: make the xtask spec test pass by giving the three BRIEF.md headings (lines 1124, 1131, 1136) requirements. Audience: verifier and CI.
- Format follows existing entries in docs/spec.toml (last is OLY-A-60 at line 3886): [[requirement]] with id, mechanism, owner, measure, statement, kind, status and [[requirement.source]] with heading and verbatim quote. Quotes come from BRIEF.md lines 1126-1139 and are single lines without the bullet.
- Defaults applied: mechanism "none", owner chosen from existing owners, measure 'The spec gap list; status: requirement', kind "requirement", status "active", as in OLY-A-58..60.

## Acceptance criteria

1. [content] docs/spec.toml gains requirements OLY-A-61, OLY-A-62 and OLY-A-63 whose [[requirement.source]] headings are exactly '2026-11-16 to 2026-12-13: Pause; the records fix; a new session', '2026-12-13: Resume' and '2026-12-13: The drain's budget stop'. Each quote is copied verbatim from BRIEF.md lines 1126-1139, and each requirement has mechanism, owner, measure, statement, kind and status.
2. [behavior] Running `cargo test -p xtask --test spec` passes, including the_real_spec_covers_every_heading_and_addendum_of_the_brief; the output no longer says 'no requirement for'.
3. [behavior] Running `cargo test --locked` passes, or Athena's recorded test check on the final tree passes (D115), so the base no longer fails every job's check.
4. [content] The diff touches only docs/spec.toml and CHANGELOG.md; the CHANGELOG.md entry records this change. BRIEF.md, xtask/, crates/, records/ and docs/decisions.md are unchanged.
5. [behavior] Athena's recorded fmt and clippy checks on the final tree pass (D115).

## Expected deliverables

- docs/spec.toml (modify)
- CHANGELOG.md (modify)

## Out of scope

- Structured-output retry handling and the drain/pipeline code (crates/athena-cli/src/drain.rs, crates/athena-core/**), dropped from the earlier attempt and not redone
- Editing BRIEF.md, xtask/, records/ or docs/decisions.md
- Changes to athena.toml, defaults.toml or workflows
- Reader prompt files

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criteria check that the spec test passes, not that entries exist.
- small: Prefer one focused change; size is a design choice, not a wish list. Here: Only docs/spec.toml and CHANGELOG.md change.
- strangers: Code, commits, docs, and records are written for an outside reader. Here: Statements are plain and sourced to BRIEF.md quotes.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base 398cb701063d → candidate f4a19fa6385d. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md   |  1 +
 docs/spec.toml | 42 ++++++++++++++++++++++++++++++++++++++++++
 2 files changed, 43 insertions(+)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261213-193009-ty0p/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261213-193009-ty0p/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (not run: every changed path matches skip_when_only (docs/, *.md))
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (not run: every changed path matches skip_when_only (docs/, *.md))
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49158793512 for f4a19fa6385d78291e1938827232e767e018b17b)
- ci-result: `not a check` passed (Check results for f4a19fa6385d78291e1938827232e767e018b17b come from the CI run https://github.com/doodla/athena/actions/runs/49158793512 (800s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: Running `cargo test --locked` passes, or Athena's recorded test check on the final tree passes (D115), so the base no longer fails every job's check.)

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
