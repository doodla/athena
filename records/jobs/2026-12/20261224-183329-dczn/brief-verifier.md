# Job 20261224-183329-dczn: verify "Put the bitter lesson in the contract every agent role shares"

## Request (verbatim)

> Sri: "Put Sutton's lesson with all agents". Earlier, Sri: "always keep the bitter lesson in mind. Models will only get better. Don't let out harness hobble Athena. The roles are kinda just there to make sure we're thinking of stuff", and "You're here to simplify till things are moving along properly".
> 
> What Sri wants: every agent Athena runs, in every role, works with this in mind. One or two plain sentences in the words all roles share, saying what it means for their work: general methods that improve as models improve beat hand-written rules; give an agent the facts and the goal rather than another check; prefer removing to adding. If the shared text has no room, cut something weaker rather than raise a limit. If some roles do not get the shared words, they get the same sentences. No new check, gate, role, setting or report comes with it.

## Reading (accepted by the user)

Add one or two plain sentences to crates/athena-context/prompts/contract.md, the text every role composes, stating Sutton's bitter lesson as it applies to an agent's work. Make room by cutting weaker words from the prompts, not by raising any token budget. The audience is Sri, who judges it by reading the contract, and every agent Athena runs, which acts on it.

Assumptions:
- Goal and audience: every agent in every role works with the bitter lesson in mind; Sri judges the result by reading the shared contract text, and the agents are its readers.
- 'The words all roles share' is crates/athena-context/prompts/contract.md. I read (Grep) that reader, planner, critic, producer, verifier, and the auditor, audience and steward system prompts in crates/athena-context/src/lib.rs, and a prompt in crates/athena-core/src/hestia.rs, all compose CONTRACT, so no role should need a separate copy.
- The brief's headroom table says contract.md's tightest room is 3 tokens (verifier, change) and the contract set has 40 of 350 left. Two sentences cost roughly 40-60 tokens (estimate), so the producer must cut about as much: inside contract.md, and/or in crates/athena-context/prompts/verifier.md, planner.md and reader.md, whose sets have 3, 12 and 13 tokens left. Which weaker words to cut is the producer's judgment; rule meanings stay.
- The sentences may be an unnumbered paragraph or a numbered rule; the wording is the producer's as long as it carries the three points in the request and stays plain.
- docs/system-facts.md budget lines must be updated to the new computed sizes, since the test `system_facts_budgets_match_computed` compares them.
- Tests that pin contract text or composed prompt hashes (for example in crates/athena-core/src/run_pin_tests.rs or crates/athena-context/src/briefs.rs) may need their expected values updated; that is part of the deliverables, not a new check.
- Existing code: crates/athena-context/prompts/contract.md and crates/athena-context/src/lib.rs (CONTRACT, BudgetSet) exist and are reused; nothing new is created.
- Athena is used in the program sense: the agents the program runs.

## Acceptance criteria

1. [content] crates/athena-context/prompts/contract.md holds one or two plain sentences that an outside reader (and Sri) can read as the bitter lesson applied to the agent's own work: general methods that improve as models improve beat hand-written rules; give an agent the facts and the goal in place of another check; prefer removing to adding. Checked by reading the file or by `grep -n -i 'model' crates/athena-context/prompts/contract.md`.
2. [content] Every role gets the sentences: either they are in contract.md only (read: every system prompt composes CONTRACT, per crates/athena-context/src/lib.rs and crates/athena-core/src/hestia.rs), or, if the diff shows a role composed without CONTRACT, that role's prompt in the diff carries the same sentences.
3. [content] No token budget is raised: `git diff` shows no change to a budget value in `BudgetSet::budget` in crates/athena-context/src/lib.rs, and the `- budget <set>: <size> of <budget>` lines in docs/system-facts.md keep the limits 350, 2000, 1200, 1300, 1200, 1300 with each size at or under its limit. Room is made by removing or shortening existing prompt text, visible as removed lines in the diff of the files under crates/*/prompts/.
4. [behavior] Every composed prompt set stays within its budget and docs/system-facts.md matches the computed sizes: `cargo test -p athena-cli --test budgets` passes (it includes `system_facts_budgets_match_computed`), by the verifier's run or Athena's recorded test check on the same tree.
5. [behavior] `cargo test` passes for the workspace, including any test that pins contract wording, and `cargo clippy` and `cargo fmt --check` are clean, by Athena's recorded checks on the same tree or the verifier's run.
6. [content] Nothing new comes with it: `git diff --stat` shows changes only in the deliverables; no new check, gate, role, setting or report is added; athena.toml, defaults.toml and .github/workflows/ are unchanged; the eight existing contract rules keep their meaning (shortened wording allowed).
7. [content] If a decision is recorded, it is a new appended entry in docs/decisions.md with a Provenance bullet citing Sri's request; no existing entry is edited.

## Expected deliverables

- crates/athena-context/prompts/contract.md (modify)
- docs/system-facts.md (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)
- crates/athena-context/prompts/verifier.md (modify)
- crates/athena-context/prompts/planner.md (modify)
- crates/athena-context/prompts/reader.md (modify)
- crates/athena-cap-change/prompts/verifier.md (modify)
- crates/athena-core/src/run_pin_tests.rs (modify)
- crates/athena-context/src/briefs.rs (modify)
- crates/athena-context/src/lib.rs (modify)
- docs/design/athena-v0.md (modify)

## Revisions to the reading (each recorded with its reason)

- producer: Dropped the planned cuts in the planner, reader and verifier prompts.. Reason: All room had to come from the contract itself, so the listed prompt files need no change.. Evidence: The steward prompt set measured 626 tokens against 600 when the contract grew by 26; tests pin the reader and verifier phrases.. Paths: crates/athena-context/prompts/planner.md, crates/athena-context/prompts/reader.md, crates/athena-context/prompts/verifier.md.

## Out of scope

- Raising any prompt token budget.
- Any new check, gate, role, setting, report or test rule.
- Changes to athena.toml, defaults.toml or .github/workflows/.
- Removing existing checks or rules from code to apply the lesson; this job only states it to agents.
- Editing existing entries of docs/decisions.md or anything under records/.

## User defaults that apply

- small: Prefer one focused change; size is a design choice, not a wish list. Here: One focused prompt edit; cuts instead of a raised limit.
- strangers: Code, commits, docs, and records are written for an outside reader. Here: The sentences are plain and readable by an outside reader.
- mechanism: Rules that matter are enforced by mechanism, or explicitly marked prose-only. Here: The rule is prose-only by the request's own terms; existing budget tests enforce the size limit.
- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criteria check that the sentences are in the text every role composes and that budgets hold, not that an edit was made.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: cargo test, clippy and fmt must pass on the final tree.
- lazy-requests: Requests are short; recover hidden requirements from the repository before asking. Here: The shared file and budget room were recovered from the repository; no question asked.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list and the revisions above are the one statement of scope. A changed file that is on neither is the scope finding, judged against them and not against the wording of a criterion. Judge each revision against the user's words: a revision whose evidence does not support its reason is a finding.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base 3acfe3530e0c → candidate f5a253bde62b. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                              |  1 +
 crates/athena-context/prompts/contract.md | 18 ++++++++++--------
 crates/athena-context/src/lib.rs          |  2 +-
 docs/system-facts.md                      | 12 ++++++------
 4 files changed, 18 insertions(+), 15 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261224-183329-dczn/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261224-183329-dczn/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51708509227 for f5a253bde62b349bcbde845e867d92a18ce5ecde)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51708509227 for f5a253bde62b349bcbde845e867d92a18ce5ecde)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51708509227 for f5a253bde62b349bcbde845e867d92a18ce5ecde)
- ci-result: `not a check` passed (Check results for f5a253bde62b349bcbde845e867d92a18ce5ecde come from the CI run https://github.com/doodla/athena/actions/runs/51708509227 (1044s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: `cargo test` passes for the workspace, including any test that pins contract wording, and `cargo clippy` and `cargo fmt --check` are clean, by Athena's recorded checks on the same tree or the verifier's run.)

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- grep (paths inside your working directory)
- head (paths inside your working directory)
- ls (paths inside your working directory)
- tail (paths inside your working directory)
- wc (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
