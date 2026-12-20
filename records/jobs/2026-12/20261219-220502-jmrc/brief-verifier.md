# Job 20261219-220502-jmrc: verify "Print recorded deliverable count in reader brief, with true CHANGELOG"

## Request (verbatim)

> try again on 20261110-163344-3gaa

## Reading (accepted by the user)

Retry of 20261110-163344-3gaa: keep its small change (reader brief prints the recorded deliverable count, from reading_deliverables.len(), for retried and named jobs), but drop its false cause. Records show zaj2 holds 12 deliverables and 7zqw's reader was right. The change is a plain improvement, and the CHANGELOG names no false instance.

Assumptions:
- Goal and audience: the reader role, which receives the brief, sees each carried job's recorded deliverable count; the verifier judges it.
- Code survey: crates/athena-context/src/briefs/reader.rs prior_result_section (around lines 165-185) prints 'Allowed change scope, deliverables:' followed by the list, or 'none recorded for it' when empty; referenced_jobs_section chains into it; crates/athena-context/src/briefs.rs tests (around line 5733) cover the empty case. No records validation or new record file is involved.
- Previous job 20261110-163344-3gaa: finding 1 (CHANGELOG states 7zqw's reader wrote 12 for 11) is fixed by dropping that claim; the records show zaj2 has 12 deliverables and the reader was right. Finding 2 (no real failure) is fixed by presenting the change as a plain clarity improvement, with no claimed failure instance. Finding 3 (retried job's 'Deliverables it listed' list is uncounted) is fixed by also printing the count there. Finding 4 (reading misread the request) is addressed by dropping the false premise. All three candidate files are kept as deliverables.
- No refusal rule is added, so no refusal-share figure applies.
- The count is printed once per job and comes from the list length, never typed.

## Acceptance criteria

1. [behavior] A new test in crates/athena-context/src/briefs.rs builds a reader brief with carried jobs holding 0, 1 and 11 recorded deliverables. It asserts each count appears once next to 'Allowed change scope, deliverables', and that 0 keeps the 'none recorded for it' line. Run `cargo test -p athena-context brief`; it fails on base, where no count is printed.
2. [behavior] A test asserts the 'Deliverables it listed' block for the retried job (inputs.earlier_attempt, reader.rs near lines 382-388) also shows the count, equal to the list length. Run `cargo test -p athena-context`.
3. [content] CHANGELOG.md Unreleased has a Fixed or Changed entry saying the reader brief now prints each carried job's recorded deliverable count. Grep shows it states no wrong job fact: it does not say 7zqw's reader miscounted, and does not say any job holds 11 deliverables.
4. [content] git diff shows only crates/athena-context/src/briefs/reader.rs, crates/athena-context/src/briefs.rs and CHANGELOG.md changed. crates/athena-core, crates/athena-cli, prompt files, athena.toml and defaults.toml are unchanged, and no refusal check is added.
5. [behavior] `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass, including the existing test a_follow_up_brief_carries_the_result_and_scope_of_each_named_job.

## Expected deliverables

- crates/athena-context/src/briefs/reader.rs (modify)
- crates/athena-context/src/briefs.rs (modify)
- CHANGELOG.md (modify)

## Out of scope

- Resolving ids cited only by a retry's introspection: crates/athena-core/src/reading/topics.rs, reading.rs, crates/athena-cli/tests/retry.rs and crates/athena-core/tests/refusal_corpus.rs stay unchanged.
- Any new refusal rule, replay harness, size check or bullet-coverage check.
- Reader prompts, athena.toml, defaults.toml, .github/workflows.
- Verifying root-cause claims before dispatch; a separate request.

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criteria check the printed count in a rendered brief, not that code exists.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: New tests plus fmt, clippy and test criteria.
- evidence: Claims cite their sources, and numbers are measured or labeled as estimates. Here: The CHANGELOG makes no job claim the records contradict.
- small: Prefer one focused change; size is a design choice, not a wish list. Here: One focused change in three files.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base b82c1999af66 → candidate c76c81fb9a39. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                               |  4 +++
 crates/athena-context/src/briefs.rs        | 49 ++++++++++++++++++++++++++++++
 crates/athena-context/src/briefs/reader.rs | 14 +++++++--
 3 files changed, 64 insertions(+), 3 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261219-220502-jmrc/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261219-220502-jmrc/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50663075398 for c76c81fb9a39dde6ab05b2990355d3e811661fc0)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50663075398 for c76c81fb9a39dde6ab05b2990355d3e811661fc0)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50663075398 for c76c81fb9a39dde6ab05b2990355d3e811661fc0)
- ci-result: `not a check` passed (Check results for c76c81fb9a39dde6ab05b2990355d3e811661fc0 come from the CI run https://github.com/doodla/athena/actions/runs/50663075398 (1022s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass, including the existing test a_follow_up_brief_carries_the_result_and_scope_of_each_named_job.)

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
