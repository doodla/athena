# Job 20261222-194513-16t4: verify "Let athena priority change any open request that is not running"

## Request (verbatim)

> Priority: urgent
> 
> Let a person change the priority of a request that has already been read, not only one still waiting to be read.
> 
> Sri on 21 December: "build all five". Earlier: "Isn't it implied that I want things built?"
> 
> What happened on 22 December: Sri's five design changes, filed on 21 December as high priority, sit at places 139 to 144 of about 150 in athena plan, behind 72 older requests also marked high, because equal priority is ordered by age. The person running Athena tried athena priority <job> urgent on each; all five were refused with "job ... is proposed; only a queued request can be given a priority". Once a request is read there is no way to move it forward.
> 
> Wanted: athena priority works on any open request that is not running, read or not, and plan and drain honour it.

## Reading (accepted by the user)

`athena priority <job> <level>` now accepts any open request that is not running: queued, read (proposed) or interrupted/dispatched. The guard in `set_priority` mirrors `set_hold`. Plan and drain already rank by the latest priority record, so Sri's five read high-priority designs can be moved to urgent and run first.

Assumptions:
- Goal and audience: the person running Athena, who needs to move an already-read request ahead in `athena plan` and `athena drain`; Sri's five design changes are the motivating case.
- Code survey: crates/athena-core/src/reading.rs `Athena::set_priority` (line ~1096) bails unless `job.state() == JobState::Queued`; `set_hold` (~1135) already accepts Queued|Proposed|Dispatched and refuses a running job via `self.running(..)`, a model to reuse. crates/athena-core/src/store.rs `JobRecords::priority()` takes the latest priority record regardless of state. crates/athena-core/src/reading/topics.rs `plan_entry` sets `entry.priority = job.priority()` for every job, and crates/athena-cli/src/drain.rs (~5439) uses `proposal_priority` with the record for proposals, so plan/drain order should already honour the record. crates/athena-cli/src/commands.rs `priority` is the CLI entry. No new record type: `athena.priority/1` and the AnyRecord round trip are unchanged, so the records allow-list needs no change.
- Existing code: reuse the open-state check and running check from `set_hold` in crates/athena-core/src/reading.rs; extend `set_priority` rather than add a new command. Docs in docs/records.md (lines 34 and 92) and the help text in crates/athena-cli/src/main.rs (~212) say 'queued request only' and need updating.
- States other than Queued, Proposed and Dispatched (landed, rejected, failed, closed) stay refused; a running job stays refused with a message like the hold one. This loosens a refusal rule, so no readings are newly refused (expected 0% of newly refused readings).
- Field meaning: the existing priority record (`athena.priority/1`, docs/records.md:92) is reused unchanged; only who may write it widens.
- Consumers: none found for config; no athena.toml or defaults.toml change is needed.

## Acceptance criteria

1. [behavior] A new or updated test in crates/athena-cli/tests/drain.rs reads a request (`athena.ask`, state proposed), sets its priority to urgent, and the test asserts `drain::plan` places it ahead of older high-priority items; `cargo test -p athena-cli --test drain` passes (replaces the old assertions at lines ~9028 and ~9105 that expected 'only a queued request').
2. [behavior] A test asserts `set_priority` on a running job is refused with a message saying it is running, and that a landed or closed job is still refused, with HEAD unchanged; run `cargo test -p athena-cli --test drain`.
3. [behavior] A test shows that a priority record set on a read job shows in `status().open` priority and in plan order, and the request record is unchanged; run `cargo test -p athena-core` and `cargo test -p athena-cli`.
4. [content] crates/athena-core/src/reading.rs `set_priority` no longer contains the 'only a queued request can be given a priority' message; it accepts Queued, Proposed and Dispatched and checks `self.running`, and its doc comment says so.
5. [content] docs/records.md (priority rows at lines 34 and 92) and the `priority` help text in crates/athena-cli/src/main.rs say any open request that is not running, not 'queued only'.
6. [content] CHANGELOG.md records the change in a new entry, and docs/decisions.md gets a new appended decision with a Provenance bullet only if an earlier decision on priority scope is amended; no existing entry is edited.
7. [behavior] `cargo fmt --check`, `cargo clippy`, and `cargo test` all pass on the final tree.

## Expected deliverables

- crates/athena-core/src/reading.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- crates/athena-cli/src/main.rs (modify)
- docs/records.md (modify)
- CHANGELOG.md (modify)
- crates/athena-data/src/records.rs (modify)
- docs/decisions.md (modify)
- crates/athena-cli/src/drain.rs (modify)

## Out of scope

- Changing how equal priorities are ordered (age) or the urgent/high tier caps.
- Changing hold or release behavior.
- Reordering Sri's five requests themselves; that is an operator action after the change lands.
- Editing records/ or existing docs/decisions.md entries.

## User defaults that apply

- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: Tests for the widened guard plus fmt, clippy and test criteria.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: Criteria run plan ordering end to end on a read request.
- strangers: Code, commits, docs, and records are written for an outside reader. Here: Docs and help text updated for outside readers.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base 351cfb93daed → candidate 4dfe09dc9918. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                      |  1 +
 crates/athena-cli/src/main.rs     |  7 +++---
 crates/athena-cli/tests/drain.rs  | 46 +++++++++++++++++++++++++++++++++------
 crates/athena-core/src/reading.rs | 19 +++++++++++-----
 docs/records.md                   |  4 ++--
 5 files changed, 59 insertions(+), 18 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261222-194513-16t4/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261222-194513-16t4/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51252444769 for 4dfe09dc9918a43bea64482ddfba5653bae844a7)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51252444769 for 4dfe09dc9918a43bea64482ddfba5653bae844a7)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51252444769 for 4dfe09dc9918a43bea64482ddfba5653bae844a7)
- ci-result: `not a check` passed (Check results for 4dfe09dc9918a43bea64482ddfba5653bae844a7 come from the CI run https://github.com/doodla/athena/actions/runs/51252444769 (921s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: `cargo fmt --check`, `cargo clippy`, and `cargo test` all pass on the final tree.)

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
