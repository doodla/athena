# Job 20261221-051743-t74w: verify "Give requirement OLY-10-03 a mechanism"

## Request (verbatim)

> try again on 20261219-220436-8t5d

## Reading (accepted by the user)

Retry of job 20261219-220436-8t5d (never verified, no findings): add later_similar_task in introspection.rs, which counts later landed jobs of the same class_of_work as an accepted proposal. Print it as a `later similar task:` line in athena status and record it as OLY-10-03's mechanism and measure in docs/spec.toml.

Assumptions:
- Retry of job 20261219-220436-8t5d, which was dispatched, never verified, and recorded no findings or candidate changes. So nothing is to fix; the same reading is rebuilt from the base and all six of its deliverables are kept.
- Goal and audience: Apollo and the verifier need OLY-10-03 backed by a mechanism that shows in athena status whether an accepted improvement prevented or earlier-detected a recurrence.
- Code survey: read crates/athena-core/src/proposals.rs (REPEAT_THRESHOLD = 3 at line 36), docs/spec.toml line 1546 (OLY-10-03) and crates/athena-cli/tests/drain.rs. The producer must read crates/athena-data/src/records/introspection.rs, crates/athena-core/src/status.rs and crates/athena-cli/src/display.rs. No new record file is added, so check_record_file and AnyRecord are untouched. The measure counts stored class_of_work of landed jobs directly.
- Existing code: crates/athena-data/src/records/introspection.rs, crates/athena-core/src/status.rs, crates/athena-core/src/proposals.rs, crates/athena-cli/src/display.rs, docs/spec.toml are extended and reused, not created.
- No refusal rule is added; no governance file changes (athena.toml, defaults.toml, workflows untouched).
- Term stage ranking: the order of pipeline stages at which a defect recurrence is caught; an earlier stage than the original means detected earlier.

## Acceptance criteria

1. [behavior] Tests in crates/athena-data/src/records/introspection.rs: an accepted proposal plus at least 3 later landed jobs of the same stored class_of_work with no recurrence gives prevented. A later job of a different class or no class, no later job, and a pending, rejected or pre-acceptance proposal each give not shown. Tests fail if class is ignored. Run `cargo test -p athena-data introspection`.
2. [behavior] Tests: a same-class recurrence at an earlier stage gives detected earlier; a recurrence at the same or later stage gives not shown; a recurrence on any accepted proposal blocks prevented. Run `cargo test -p athena-data introspection`.
3. [behavior] A test in crates/athena-core/src/status.rs runs the measure over fixture records with a same-class and a different-class later job and requires different lines, and asserts MIN_LATER_SAME_CLASS_JOBS equals REPEAT_THRESHOLD. A test in crates/athena-cli asserts the printed athena status `later similar task:` line equals the StatusView field. Run `cargo test -p athena-core status` and `cargo test -p athena-cli status`.
4. [behavior] Existing tests still pass: run `cargo test -p athena-cli --test drain`, `cargo test -p athena-cli --test status_build_measurement` and `cargo test -p athena-cli --test introspection`, each as its own command.
5. [behavior] `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` each pass, run as separate commands.
6. [content] The doc comment on later_similar_task in crates/athena-data/src/records/introspection.rs states the class match, the minimum count, the stage ranking, and that one accepted proposal with the minimum count of quiet later same-class jobs suffices provided no accepted proposal has a recurrence.
7. [content] docs/spec.toml OLY-10-03 names the later_similar_task function path and the status line function as its mechanism, keeps owner Apollo, and its measure ends in `status: not shown` or a printed athena status label. Grep shows it.
8. [content] CHANGELOG.md has an entry giving the measure's output over the real records (no accepted proposal, so `not shown`) and one example each of prevented, not shown because the class differs, and no later job. Grep shows it.

## Expected deliverables

- docs/spec.toml (modify)
- crates/athena-data/src/records/introspection.rs (modify)
- crates/athena-core/src/status.rs (modify)
- crates/athena-cli/src/display.rs (modify)
- crates/athena-cli/tests/status_build_measurement.rs (modify)
- CHANGELOG.md (modify)

## Out of scope

- Changing OLY-10-01, OLY-10-02 or other requirements
- Changing proposal, evaluation, introspection or job record schemas; crates/athena-data/src/records.rs is not changed
- Changing athena.toml, defaults.toml or CI workflows
- Writing real records or running a live demonstration job
- Investigating or fixing the drain test flake beyond running it and reporting the result
- Comparing recurrence rate before and after acceptance against the class base rate
- The generic standing code-check for all status measures (separate job)

## User defaults that apply

- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: Criteria run named tests and commands.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: fmt, clippy and test criteria.
- mechanism: Rules that matter are enforced by mechanism, or explicitly marked prose-only. Here: Spec entry names the code mechanism.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base a42f244b2a42 → candidate 606023f9e8e2. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                                       |   1 +
 crates/athena-cli/src/display.rs                   |   1 +
 .../athena-cli/tests/status_build_measurement.rs   |  31 ++
 crates/athena-core/src/status.rs                   | 173 +++++++++++
 crates/athena-data/src/records/introspection.rs    | 333 +++++++++++++++++++++
 docs/spec.toml                                     |   4 +-
 6 files changed, 541 insertions(+), 2 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261221-051743-t74w/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261221-051743-t74w/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50742717590 for 606023f9e8e262bc850931e622b45718f8fcf5a4)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50742717590 for 606023f9e8e262bc850931e622b45718f8fcf5a4)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50742717590 for 606023f9e8e262bc850931e622b45718f8fcf5a4)
- ci-result: `not a check` passed (Check results for 606023f9e8e262bc850931e622b45718f8fcf5a4 come from the CI run https://github.com/doodla/athena/actions/runs/50742717590 (1344s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` each pass, run as separate commands.)

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
