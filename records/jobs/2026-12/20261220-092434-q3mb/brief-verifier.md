# Job 20261220-092434-q3mb: verify "State in system facts that only tracked, resumable runs survive a"

## Request (verbatim)

> try again on 20261219-161322-c6r8

## Reading (accepted by the user)

Retry of rejected job 20261219-161322-c6r8: its fact wrongly implied detaching protects against a container reclaim and blamed planners. This reading adds a true fact, grounded in the recorded cause (a container restart kills a run, detached or not; recovery is `athena retry`/`athena drain` run again), to docs/system-facts.md, with a test and a decision.

Assumptions:
- Goal and audience: planner and critic agents read docs/system-facts.md in their briefs; the user judges whether it is true to the recorded cause. Cause: a cloud-container restart kills a drain or job, whether detached or not, and nothing relaunches it.
- Previous result, job 20261219-161322-c6r8: (1) blocker/major reading mismatch and the false implication that detaching survives a reclaim: fixed by a fact that says detached workers do not survive a reclaim and names resume as the recovery. (2) minor ask/retry wording: fixed by saying they detach only with --yes. (3) The suggested automatic session-start relaunch is not built here; this job tells agents the truth and records the gap in D213 as follow-up work. All four files it changed (CHANGELOG.md, briefs.rs, decisions.md, system-facts.md) are redone from the base and kept as deliverables.
- Code survey: read crates/athena-context/src/briefs.rs (SYSTEM_FACTS include_str at line 1643; tests at lines 3728 and 3749 with the 6_000-byte cap). Facts are matched by marker substrings and every bullet needs 'Source'. I did not read crates/athena-cli/src/main.rs or display.rs; the producer must check their wording before citing them. No record or data file is added.
- Existing code: docs/system-facts.md and crates/athena-context/src/briefs.rs are extended; the detached worker, drain pid file and interrupted-job resume already exist in crates/athena-cli and are not changed.
- The base has no D213; the latest decision is D212, so the new one is D213. A docs/decision-links.toml link is not needed because nothing earlier is superseded.
- No prompt files change, so the token budgets are untouched. The system-facts budget lines stay as they are.

## Acceptance criteria

1. [content] docs/system-facts.md has a new bullet with a Source line naming crates/athena-cli/src/display.rs (drain_notice) and crates/athena-cli/src/main.rs. It says: a long run must go through Athena's tracked commands (`athena go`, `ask --yes`, `retry --yes`, `drain`), not a time-limited or launcher-bound background command. It says a detached worker does NOT survive a container reclaim or restart. It says that after a reclaim the run is resumed by running `athena retry <job>` or `athena drain` again. It names the cause: an untracked long run killed by a container reclaim. Check with Grep/diff.
2. [content] The new bullet nowhere claims that detaching, or avoiding --foreground, protects a run from a container reclaim. It says `ask` and `retry` detach only with --yes. Check by reading the diff of docs/system-facts.md against crates/athena-cli/src/main.rs.
3. [behavior] A new unit test in crates/athena-context/src/briefs.rs asserts that planner_brief and critic_brief contain the new fact, including the statement that a detached worker does not survive a reclaim, and that the fact never says detaching survives it. It fails when the bullet is removed. Run `cargo test -p athena-context`.
4. [behavior] the_system_facts_state_every_fact_with_a_source_and_stay_short still passes. Its size cap is raised only as far as the new bullet needs, and its marker list gains the new fact. Run `cargo test -p athena-context`.
5. [content] CHANGELOG.md Unreleased gets an entry naming the root cause (untracked long run killed by container reclaim, failure class untracked-long-run-killed-by-container-reclaim) and saying that the fix is information in the briefs, with no refusal rule. It does not claim that planners caused the runs.
6. [content] docs/decisions.md gets a new appended decision, D213, with a Provenance bullet. It records the recorded cause, that the earlier job 20261219-161322-c6r8's fact was wrong and why, and that automatic restart after a reclaim is not yet built (the follow-up). No existing entry is edited.
7. [behavior] No admission or refusal code changes. Run `git diff` and check that only the four deliverable files change.
8. [behavior] cargo fmt --check, cargo clippy and cargo test pass as Athena-recorded checks on the final tree (D115).

## Expected deliverables

- docs/system-facts.md (modify)
- crates/athena-context/src/briefs.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)

## Out of scope

- Building a supervisor, heartbeat, custody record or session-start relaunch of the drain; it is named in D213 as a follow-up.
- Any new refusal or admission rule.
- Edits to athena.toml, defaults.toml, workflows, existing docs/decisions.md entries, or records/.
- Changes to prompt files under crates/*/prompts/.
- The earlier jobs' own scopes (code_health.rs, drain budget changes, land.rs or run/mod.rs rebuild staleness).

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criteria check that the fact is true to the recorded cause and the briefs carry it, not just that text exists.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: A test fails when the bullet is removed.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The cause is named in the changelog and D213, and the missing automatic recovery is recorded as the follow-up.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base 597ac79c555c → candidate 86c71df14515. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                        |  1 +
 crates/athena-context/src/briefs.rs | 39 ++++++++++++++++++++++++++++++++++++-
 docs/decisions.md                   | 26 +++++++++++++++++++++++++
 docs/system-facts.md                |  8 ++++++++
 4 files changed, 73 insertions(+), 1 deletion(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261220-092434-q3mb/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261220-092434-q3mb/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50613055421 for 86c71df14515d46dd20c6330724191a26c1ee286)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50613055421 for 86c71df14515d46dd20c6330724191a26c1ee286)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50613055421 for 86c71df14515d46dd20c6330724191a26c1ee286)
- ci-result: `not a check` passed (Check results for 86c71df14515d46dd20c6330724191a26c1ee286 come from the CI run https://github.com/doodla/athena/actions/runs/50613055421 (1277s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: cargo fmt --check, cargo clippy and cargo test pass as Athena-recorded checks on the final tree (D115).)

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
