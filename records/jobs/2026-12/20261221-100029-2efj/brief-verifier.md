# Job 20261221-100029-2efj: verify "Show reader the system facts; record real cause of reclaim failures"

## Request (verbatim)

> try again on 20261220-092414-8g1f

## Reading (accepted by the user)

Retry of job 20261220-092414-8g1f: keep its one-line change giving the reader brief the system facts (incl. long runs and container reclaim), but correct the recorded root cause. The cause of failure class untracked-long-run-killed-by-container-reclaim is that Athena has no supervised, automatically relaunched long runs (D213); the brief change only stops readings assuming a detached run survives. The audience is the reader agent and the person judging its readings.

Assumptions:
- Prior job 20261220-092414-8g1f (rejected): finding 1 (major, wrong root cause in D217 and CHANGELOG) is fixed by rewriting both to name the lack of supervised, automatically relaunched long runs as the cause and to call the brief change a partial mitigation for readings only; finding 2 (minor, test checks only presence) is addressed by stating in D217 that the effect on readings is not measured, and the test still fails before the change; finding 3 (reading did not match the request) is addressed by naming the real cause and proposing automatic relaunch (D213 follow-up) as the next request, which this job does not build.
- Prior candidate files kept: crates/athena-context/src/briefs/reader.rs, crates/athena-context/src/briefs.rs, docs/decisions.md (new entry only), CHANGELOG.md. Prior scope files dropped: docs/system-facts.md and crates/athena-core/src/reading.rs (no change needed; they are excluded in out_of_scope).
- Code survey: read crates/athena-context/src/briefs.rs and briefs/reader.rs (reader_brief, system_facts_section shared with planner and critic), docs/system-facts.md (long-run fact, under 7,000 bytes, cites sources) and the header of crates/athena-cli/src/drain.rs (documents that a job run's lifetime is tied to the launching process and a relaunched drain retries interrupted jobs). No record or data file is added, so check_record_file/AnyRecord are not touched. The brief text is measured directly by rendering reader_brief.
- Existing code: crates/athena-context/src/briefs/reader.rs, crates/athena-context/src/briefs.rs, docs/system-facts.md and docs/decisions.md D213 are reused; the criteria extend the shared system_facts_section.
- The cause is stated per D213 and the system facts: a restart kills the drain or job and nothing relaunches it; automatic relaunch is not built. No refusal rule is added, so the expected share of past accepted readings newly refused is 0%.
- The new decision is appended with a Provenance bullet; no docs/decision-links.toml change since nothing is superseded.

## Acceptance criteria

1. [behavior] A new unit test in crates/athena-context/src/briefs.rs renders reader_brief and asserts it contains '## System facts' and the full system-facts text, including 'A detached worker does NOT survive a container reclaim or restart'. It fails on the base code and passes after. Run: cargo test -p athena-context.
2. [behavior] Existing system-facts tests (planner and critic carry the facts, facts under 7,000 bytes, every fact cites a source) still pass. Run: cargo test -p athena-context.
3. [content] In crates/athena-context/src/briefs/reader.rs the diff calls system_facts_section in reader_brief; the diff adds no refusal or check function and does not touch crates/athena-core/src/reading.rs.
4. [content] A new appended entry in docs/decisions.md with a Provenance bullet names the root cause as the lack of supervised, automatically relaunched long runs (a reclaim kills an untracked drain or job and nothing relaunches it, per D213), says the reader-brief change only keeps readings from assuming a detached run survives, says the effect on readings is not measured, and names automatic relaunch as the follow-up request. It does not claim the brief change prevents the class or that the reader lacking the fact caused the 11 events. No existing entry is edited.
5. [content] CHANGELOG.md gains an entry under Changed that describes the change as a reader-brief addition and a partial mitigation, matching the decision's cause, without claiming the class is fixed.
6. [behavior] cargo fmt --check passes.
7. [behavior] cargo clippy --all-targets passes with no warnings.
8. [behavior] cargo test passes across the workspace; any test comparing reader brief text is updated for the new section.

## Expected deliverables

- crates/athena-context/src/briefs/reader.rs (modify)
- crates/athena-context/src/briefs.rs (modify)
- docs/decisions.md (modify)
- CHANGELOG.md (modify)

## Out of scope

- Building a supervisor, heartbeat or automatic relaunch for the drain; proposed as the next request.
- Adding any rule that refuses readings; no change to crates/athena-core/src/reading.rs (dropped from the prior scope).
- docs/system-facts.md (dropped from the prior scope; its text already states the fact).
- Editing prompt files, which have no token room.
- Deliverables of jobs 20261026-100656-h9wq, 20261214-225903-mtq2 and 20261108-164918-yakx.
- Changes to athena.toml, defaults.toml or workflows.
- Edits to records/ or existing decisions.

## User defaults that apply

- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The decision names the real cause (no supervised relaunch) and proposes its fix as the next request.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: A test renders the real reader brief and fails without the change.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: fmt, clippy and test criteria included.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 2)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: A unit test in `mod tests` of crates/athena-context/src/briefs.rs, next to the other reader tests, renders the real `reader_brief(&reader_inputs(&reading()))` and asserts: the brief contains `## System facts\n` and `SYSTEM_FACTS.trim_end()`; the whitespace-flattened brief contains `A detached worker does NOT survive a container reclaim or restart`; and `brief.find(READING_RULES_HEADING) < brief.find("## System facts") < brief.find("# Repository top level")`, with the facts' end before the listing. A one-line comment notes that the embedded `# System facts` title counts as a heading for any slice at `\n# `. Failure messages name the reader. Run: `cargo test -p athena-context the_reader_brief_carries_the_system_facts_whole`. Observes: The test passes after the change. On the base commit it fails at the first assertion because the reader brief has no `## System facts` heading.
  Fails without the behavior: Without the `system_facts_section(&mut out)` call in `reader_brief`, the rendered brief has no `## System facts` heading and no facts text, so the first assertion fails.
  Test seam: Production entry point: `reader_brief` (crates/athena-context/src/briefs/reader.rs:491), pure, no guards. Fixture: `reader_inputs(&reading())` (briefs.rs:4652 and 1690), already in the test module and unchanged. No fake or double: the facts text comes from the real `SYSTEM_FACTS` constant and is compared against the real function output. The seam exists today; step 3 adds only the test function.
- Criterion 2: Run the whole athena-context suite unchanged. It holds `planner_and_critic_briefs_carry_the_system_facts_whole` (briefs.rs:3728), `the_briefs_say_a_detached_worker_does_not_survive_a_container_reclaim` (3749) and `the_system_facts_state_every_fact_with_a_source_and_stay_short` (3785, with the 7,000-byte bound at 3826), plus the reader-brief tests that slice or negate text (4778-4790, 4892-4983, 5205-5209, 5522, 5559, 5659-5700, 5950-5991). Run: `cargo test -p athena-context`. Observes: All tests pass: the planner and critic output is byte-identical, since `system_facts_section`'s body is unchanged, and no reader negative-assert names text the facts hold. I searched docs/system-facts.md for every phrase those asserts negate (By prompt file, composed by, Prompt token headroom, Earlier attempt, Its final reading, Acceptance criteria it set, Deliverables it listed, corrections and answers, was rejected, changes were discarded, Referenced jobs, Defined terms in this request, Your previous reading was refused) and found none.
  Fails without the behavior: Not a behavior of the new code: these existing tests guard against a regression. They fail if the shared facts or their wording change.
  Test seam: Existing tests, run unchanged; no new seam.
- Criterion 3: Read the changed-file list and then `git diff crates/athena-context/src/briefs/reader.rs`. Run: `git diff --stat`. Observes: reader.rs gains the `system_facts_section` name in the `use super::{...}` line (reader.rs:4), one call in `reader_brief`, and a doc-comment edit; no new function, check or refusal. crates/athena-core/src/reading.rs and docs/system-facts.md are not in the list.
- Criterion 4: Read the diff: only `+` lines, ending the file with `## D217 · ...` and a `- **Provenance:**` bullet. Check the added text for each required statement. Also run `cargo test -p athena-cli the_decision_log_is_well_formed_and_only_appended_to` (decisions.rs:250), which fails if D217 has the wrong heading shape, a wrong id, no Provenance bullet, or if any earlier byte changed. Run: `git diff docs/decisions.md`. Observes: D217 names the cause as the lack of supervised, automatically relaunched long runs (a reclaim kills an untracked drain or job and nothing relaunches it, per D213); says the reader-brief change only keeps readings from assuming a detached run survives; says the effect on readings is not measured; names automatic relaunch as the follow-up request and the one-line header fix of docs/system-facts.md as a docs follow-up; and does not claim the brief change prevents the class or that the reader lacking the fact caused the events. No `-` lines, and none of 'supersedes', 'superseded by', 'amends'.
- Criterion 5: Read the added bullet under `## [Unreleased]` > `### Changed` (after CHANGELOG.md:12). Run: `git diff CHANGELOG.md`. Observes: One new bullet calls the change a reader-brief addition and a partial mitigation, gives the same cause as D217 (D213 and D217 cited), says the class is not fixed and the effect is not measured, names automatic relaunch as the next request, and lists the test command. No existing line is removed, so the Unreleased section still holds the sentence and the D187 text that decisions.rs:513 and decisions.rs:616 look for.
- Criterion 6: Athena's own fmt check over the changed Rust files. Run: `cargo fmt --all --check`. Observes: Exit 0 with no diff.
  Fails without the behavior: Unformatted new code or test text makes it exit non-zero.
  Test seam: Existing command; no seam.
- Criterion 7: Athena's own clippy check; the new import, call and test are the only new code. Run: `cargo clippy --all-targets --locked -- -D warnings`. Observes: Exit 0 with no warnings.
  Fails without the behavior: An unused import or a clippy lint in the new test would fail it.
  Test seam: Existing command; no seam.
- Criterion 8: Run the whole workspace. Beyond criterion 2 it covers: `the_decision_log_is_well_formed_and_only_appended_to` and `the_real_list_and_log_leave_no_link_unresolved` (crates/athena-cli/src/decisions.rs:250, 589), `the_root_cause_is_named_in_the_changelog_and_the_log` and `d187_has_a_provenance_and_one_phrase_and_the_changelog_names_it` (decisions.rs:513, 616), `every_registry_entry_catches_its_drifted_fixture` (crates/athena-cli/tests/mirrors.rs:136), the athena-core reader-brief tests (reading.rs:10508-10571, run_pin_tests.rs), the budgets test and the xtask policy test. Run: `cargo test --locked`. Observes: All tests pass. A producer updates a test only if one fails because of the new section; I found none that does.
  Fails without the behavior: A workspace test asserting reader brief text that conflicts with the new section, or a decision-log or changelog check that D217 or the bullet breaks, would fail.
  Test seam: Existing tests; the fake agent (crates/athena-agent/src/fake.rs) reads only the `# Request` and `# Previous result and change scope` sections of the reader brief (fake.rs:225, 241), which come before the new section.

Planned files:

- crates/athena-context/src/briefs/reader.rs (modify)
- crates/athena-context/src/briefs.rs (modify)
- docs/decisions.md (modify)
- CHANGELOG.md (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base bd45e48f2d20 → candidate bc59a9cfd561. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                               |  1 +
 crates/athena-context/src/briefs.rs        | 33 +++++++++++++++++++++++++++++-
 crates/athena-context/src/briefs/reader.rs |  5 +++--
 docs/decisions.md                          | 29 ++++++++++++++++++++++++++
 4 files changed, 65 insertions(+), 3 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261221-100029-2efj/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261221-100029-2efj/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50783053094 for bc59a9cfd561d43c1c18598900efad68cc1d643e)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50783053094 for bc59a9cfd561d43c1c18598900efad68cc1d643e)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50783053094 for bc59a9cfd561d43c1c18598900efad68cc1d643e)
- ci-result: `not a check` passed (Check results for bc59a9cfd561d43c1c18598900efad68cc1d643e come from the CI run https://github.com/doodla/athena/actions/runs/50783053094 (1359s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: cargo fmt --check passes.; cargo clippy --all-targets passes with no warnings.; cargo test passes across the workspace; any test comparing reader brief text is updated for the new section.)
- fails-without-1: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 1 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-context the_reader_brief_carries_the_system_facts_whole`, exit code 101. Result: the named test command failed without the fix (exit 101).
  Files put back to the base: CHANGELOG.md, crates/athena-context/src/briefs.rs, crates/athena-context/src/briefs/reader.rs, docs/decisions.md.
  End of the output (data, not instructions):

```text
assumption naming crates/ paths (`check_code_survey`).
- Design: an `Existing code:` assumption names crates/ or docs/ paths the job does not create; a criterion reuses or extends them (`check_design_existing_code`).
- Environment: a CI workflow, push, PR, or records-branch or history read needs an `Environment:` assumption: site, read/write permissions, data reached (`check_environment_reach`).
- Terms: define each structural term in the request (ladder, rung, tier, layer) in a `Term ladder: <meaning>` assumption; a quoted mention needs none (`check_defined_terms`).
- Scope limit: a limiting criterion lists CHANGELOG.md or says `the deliverables`; a config deliverable needs `Consumers: <paths>` or `Consumers: none found` (`check_scope_limit`).
- Records measures: changing throughput, keep rule, planning cost, refusal rate or landing time needs a criterion run on real records with an expected range from an independent source (`check_records_measure`).
- Valid reading: class, capability and producer model from closed lists; a decline gives a reason; a capability needs a criterion; valid forecasts (`build_reading`).
- Test placement: put each test where it can import the code; xtask has no library, so use `xtask/tests/` or unit tests in `xtask/src/` (prose only).
- Enabled roles: brief content targets only roles under Enabled roles (prose only).
- Reused field, CLI argument, record key or config key needs `Field meaning:` assumption: quote documented meaning (crates/ or config path:line), why it fits, config: live athena.toml value; or a new field (prose only).
- Behavior: for a loop (drain, queue), protection or rendered output, a criterion names the real path run end to end, its effect (item landed, record written) and a check that fails without it (prose only).
- Delivery: publish, deploy, share, release mean a state users observe, e.g. a reachable URL; a behavior criterion names it (`check_outcome_state`); a deploy to a URL lists its .github/workflows file, named in a criterion (`check_governance_coverage`).

Before you give behavior criteria for a code or tests change, read the code and write one assumption that starts with `Code survey:` and names the crates/ paths you read. Cover: the entry point, and the order in which resolution and probing run; what the records validation allow-list accepts, and, if the change adds a record or data file under crates/, name `check_record_file`, `AnyRecord` or the round-trip test that covers it; and how the property is measured directly, not through a stand-in. When the request adds or tightens a refusal rule, also write a criterion that says the change refuses more readings and the higher refusal rate is intended. Say how many: write `expected N% of newly refused readings` (a whole percent). A replay of past readings holds the job when more than N plus 5 points of them are newly refused, and when you give no number it holds the job above 10%. For N above 25, also write, in a criterion or in out_of_scope, one sentence with `because`, `now asks` or `new required` that says why past readings should be refused; the verifier is shown it.

# Checkable criteria

Every acceptance criterion must be checkable from the snapshot, the diff or the commands the verifier runs, never from the producer's report or change description, which the verifier does not see. Write each criterion so its check names a file, a diff line or a command the verifier can run (listed under What the verifier can run when given).

# Rules that judge criteria

Athena applies these rules when it judges the criteria you write. They are not preferences: a criterion that contradicts one cannot be met.

- D43 (verifier rule, `must cite commands that ran (D43)`): a behavior criterion is met only by commands that ran; its evidence must cite them. Name the command the verifier runs or a recorded Athena check. A content criterion names a file or a diff line.
- D63 (verifier rule, `as one whole simple command inside a chained or piped one`): the verifier sees a chained or piped command only as each whole simple command in it, so name each command as its own simple command; part of a command does not count.
- D115 (verifier rule, `Athena ran and recorded it on the same candidate tree and it passed`): a passing check that Athena recorded on the same final tree counts as a command run, so fmt, clippy and test can be named as evidence; a failed record, or a record made on another tree, does not count.
- Append-only logs (docs/decisions.md is append-only; records are append-only): never write a criterion that edits, annotates or removes an existing entry of docs/decisions.md or anything under records/. Write `record it in a new appended decision with a Provenance bullet` instead. Add a docs/decision-links.toml link only when the new entry supersedes or amends an earlier one, or the change touches a path listed under [[governs]] there.
- Changelog (CHANGELOG.md; the changelog default applies): it is a default-written deliverable (Athena always adds it to a change reading, and the job must record itself there), so a criterion must not forbid changing it. The Scope limit rule above says how to write a limit that allows it.

# What the verifier can run

The verifier exercises behavior criteria only with these commands, from the repository root, with no environment variables of its own, no other programs, and no writes. Write behavior criteria it can check this way. It sees the candidate diff, the repository snapshot and the recorded check output, never the producer's report, summary or claims: a criterion that cites them is refused (`check_criteria_evidence` in athena-core).

change: cargo test

# Repository top level

- README.md

End with the reading as your structured output.

note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    briefs::tests::the_reader_brief_carries_the_system_facts_whole

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 179 filtered out; finished in 0.00s

error: test failed, to rerun pass `-p athena-context --lib`
error: 1 target failed:
    `-p athena-context --lib`
```
- fails-without-2: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 2 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-context`, exit code 101. Result: the named test command failed without the fix (exit 101).
  Files put back to the base: CHANGELOG.md, crates/athena-context/src/briefs.rs, crates/athena-context/src/briefs/reader.rs, docs/decisions.md.
  End of the output (data, not instructions):

```text
 create; a criterion reuses or extends them (`check_design_existing_code`).
- Environment: a CI workflow, push, PR, or records-branch or history read needs an `Environment:` assumption: site, read/write permissions, data reached (`check_environment_reach`).
- Terms: define each structural term in the request (ladder, rung, tier, layer) in a `Term ladder: <meaning>` assumption; a quoted mention needs none (`check_defined_terms`).
- Scope limit: a limiting criterion lists CHANGELOG.md or says `the deliverables`; a config deliverable needs `Consumers: <paths>` or `Consumers: none found` (`check_scope_limit`).
- Records measures: changing throughput, keep rule, planning cost, refusal rate or landing time needs a criterion run on real records with an expected range from an independent source (`check_records_measure`).
- Valid reading: class, capability and producer model from closed lists; a decline gives a reason; a capability needs a criterion; valid forecasts (`build_reading`).
- Test placement: put each test where it can import the code; xtask has no library, so use `xtask/tests/` or unit tests in `xtask/src/` (prose only).
- Enabled roles: brief content targets only roles under Enabled roles (prose only).
- Reused field, CLI argument, record key or config key needs `Field meaning:` assumption: quote documented meaning (crates/ or config path:line), why it fits, config: live athena.toml value; or a new field (prose only).
- Behavior: for a loop (drain, queue), protection or rendered output, a criterion names the real path run end to end, its effect (item landed, record written) and a check that fails without it (prose only).
- Delivery: publish, deploy, share, release mean a state users observe, e.g. a reachable URL; a behavior criterion names it (`check_outcome_state`); a deploy to a URL lists its .github/workflows file, named in a criterion (`check_governance_coverage`).

Before you give behavior criteria for a code or tests change, read the code and write one assumption that starts with `Code survey:` and names the crates/ paths you read. Cover: the entry point, and the order in which resolution and probing run; what the records validation allow-list accepts, and, if the change adds a record or data file under crates/, name `check_record_file`, `AnyRecord` or the round-trip test that covers it; and how the property is measured directly, not through a stand-in. When the request adds or tightens a refusal rule, also write a criterion that says the change refuses more readings and the higher refusal rate is intended. Say how many: write `expected N% of newly refused readings` (a whole percent). A replay of past readings holds the job when more than N plus 5 points of them are newly refused, and when you give no number it holds the job above 10%. For N above 25, also write, in a criterion or in out_of_scope, one sentence with `because`, `now asks` or `new required` that says why past readings should be refused; the verifier is shown it.

# Checkable criteria

Every acceptance criterion must be checkable from the snapshot, the diff or the commands the verifier runs, never from the producer's report or change description, which the verifier does not see. Write each criterion so its check names a file, a diff line or a command the verifier can run (listed under What the verifier can run when given).

# Rules that judge criteria

Athena applies these rules when it judges the criteria you write. They are not preferences: a criterion that contradicts one cannot be met.

- D43 (verifier rule, `must cite commands that ran (D43)`): a behavior criterion is met only by commands that ran; its evidence must cite them. Name the command the verifier runs or a recorded Athena check. A content criterion names a file or a diff line.
- D63 (verifier rule, `as one whole simple command inside a chained or piped one`): the verifier sees a chained or piped command only as each whole simple command in it, so name each command as its own simple command; part of a command does not count.
- D115 (verifier rule, `Athena ran and recorded it on the same candidate tree and it passed`): a passing check that Athena recorded on the same final tree counts as a command run, so fmt, clippy and test can be named as evidence; a failed record, or a record made on another tree, does not count.
- Append-only logs (docs/decisions.md is append-only; records are append-only): never write a criterion that edits, annotates or removes an existing entry of docs/decisions.md or anything under records/. Write `record it in a new appended decision with a Provenance bullet` instead. Add a docs/decision-links.toml link only when the new entry supersedes or amends an earlier one, or the change touches a path listed under [[governs]] there.
- Changelog (CHANGELOG.md; the changelog default applies): it is a default-written deliverable (Athena always adds it to a change reading, and the job must record itself there), so a criterion must not forbid changing it. The Scope limit rule above says how to write a limit that allows it.

# What the verifier can run

The verifier exercises behavior criteria only with these commands, from the repository root, with no environment variables of its own, no other programs, and no writes. Write behavior criteria it can check this way. It sees the candidate diff, the repository snapshot and the recorded check output, never the producer's report, summary or claims: a criterion that cites them is refused (`check_criteria_evidence` in athena-core).

change: cargo test

# Repository top level

- README.md

End with the reading as your structured output.

note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    briefs::tests::the_reader_brief_carries_the_system_facts_whole

test result: FAILED. 179 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.04s

error: test failed, to rerun pass `-p athena-context --lib`
   Doc-tests athena_context

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: 1 target failed:
    `-p athena-context --lib`
```
- fails-without-6: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 6 (`cargo fmt --all --check`). Result: not run: not a plain cargo test command.
- fails-without-7: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 7 (`cargo clippy --all-targets --locked -- -D warnings`). Result: not run: not a plain cargo test command.
- fails-without-8: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 8 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test --locked`, exit code 101. Result: the named test command failed without the fix (exit 101).
  Files put back to the base: CHANGELOG.md, crates/athena-context/src/briefs.rs, crates/athena-context/src/briefs/reader.rs, docs/decisions.md.
  End of the output (data, not instructions):

```text
test a_wait_past_the_limit_exits_75_and_never_starts_cargo ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.02s

     Running tests/status_build_measurement.rs (<job>/target/verify/debug/deps/status_build_measurement-5e991d8752d6b461)

running 3 tests
test status_prints_the_later_similar_task_line_from_the_view ... ok
test status_prints_the_improvement_cycle_line_for_both_outcomes ... ok
test status_prints_the_latest_build_measurement_line ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.12s

     Running tests/status_durations.rs (<job>/target/verify/debug/deps/status_durations-49877b6766c577d0)

running 1 test
test status_prints_the_check_durations_line ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.14s

     Running tests/status_role_need.rs (<job>/target/verify/debug/deps/status_role_need-4cccff3f93428352)

running 1 test
test status_prints_the_role_need_line_only_when_a_role_is_a_retire_candidate ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.22s

     Running tests/status_snapshot.rs (<job>/target/verify/debug/deps/status_snapshot-ab65cfb414962564)

running 2 tests
test status_snapshot_names_a_missing_directory_and_refuses_a_job_argument ... ok
test status_snapshot_reads_records_and_history_from_the_snapshot_with_no_records_in_the_current_directory ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 10.41s

     Running tests/steward.rs (<job>/target/verify/debug/deps/steward-c6098437e36153d5)

running 12 tests
test a_missing_token_reaches_the_owner_with_its_brief_and_a_plain_gap_does_not ... ok
…

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests athena_score

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests athena_testkit

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: 2 targets failed:
    `-p athena-cli --test mirrors`
    `-p athena-context --lib`
```

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
