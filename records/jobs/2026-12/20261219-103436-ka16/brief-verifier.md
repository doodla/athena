# Job 20261219-103436-ka16: verify "Retry 20261219-000605-17nx: record drain limits so dead-drain notice"

## Request (verbatim)

> try again on 20261219-000605-17nx

## Reading (accepted by the user)

Retry of job 20261219-000605-17nx (rejected only on a red, unrelated test check plus a missing ran-command citation and two minor findings): keep its fix, which stores the drain's limits in drain.pid and has the dead-drain notice and `athena drain` name interrupted jobs and the exact resume command. It also fixes the notice order in `athena drain` and, if retry.rs:1006 still fails, steadies that test.

Assumptions:
- Goal and audience: a user whose detached drain died in a container reclaim sees, at `athena status`, `athena drain-status` or `athena drain`, which jobs were interrupted and the exact command to resume them. Reviewers judge it by the tests and the notice text.
- Previous job 20261219-000605-17nx: its candidate changed CHANGELOG.md, commands.rs, display.rs, drain.rs, tests/detach.rs, tests/drain.rs and docs/decisions.md. All seven are kept as deliverables; the retry starts from the base and redoes the same design (PidRecord gains budget_usd, target_rating and max_jobs as Option fields with serde defaults).
- Findings of 20261219-000605-17nx addressed: (1) failing test a_failed_check_retries_from_the_base (retry.rs:1006, expected 3 runs, saw 2) is not touched by the drain code and passes alone; the retry runs it and, only if it still fails, steadies the test in retry.rs (deliverable at lower probability). (2) criterion 6 lacked ran-command evidence: criteria below name `cargo test`, `cargo clippy` and `cargo fmt --check` as separate simple commands, backed by recorded checks on the same tree (D115). (3) `athena drain` printed the 'retries them now' notice before refuse_start: the notice is now printed after refuse_start and the stale-build and live-drain checks, still before the pid file is taken. (4) status notice suggests the full original budget: kept and stated openly, since the dead drain's spend is not recorded (D210 tradeoff). (5) fails-without evidence was a compile failure: tests must assert on notice text so they fail on assertion against old behaviour, e.g. a display.rs unit test on the wording.
- Code survey: read crates/athena-cli/src/drain.rs (PidRecord, dead_drain_notice at ~4523, refuse_start ~4663, guarded ~4683, PidGuard::acquire), crates/athena-cli/src/display.rs (dead_drain_notice at ~2100), crates/athena-cli/src/commands.rs (drain command, start_drain_worker ~445) and crates/athena-cli/tests/retry.rs (~988). Entry point is commands::drain, which runs refuse_start, then the notice, then guarded and the pid file. No new record or data file is added under crates/, so no AnyRecord or round-trip change is needed; the pid file is a private state file read through DrainState.
- Existing code: extends PidRecord and PidGuard::acquire in crates/athena-cli/src/drain.rs, display::dead_drain_notice in crates/athena-cli/src/display.rs and commands::drain in crates/athena-cli/src/commands.rs; no new module.
- Field meaning: the new PidRecord fields mirror the existing drain::Limits values passed to start_drain_worker (budget, target rating, max jobs); they are new fields, not reused ones, and are Option with serde default so old four-field pid files still parse.
- No refusal rule is added, so no refused-readings share applies. The change gives the notice information instead of refusing work.
- Does not touch prompts, athena.toml, defaults.toml or workflows, so no prompt token headroom or governance file is affected.

## Acceptance criteria

1. [behavior] A test in crates/athena-cli/tests/detach.rs or tests/drain.rs writes a pid record with limits for a dead pid, leaves a job interrupted, and asserts the notice text names the job and the exact `athena drain --budget <recorded budget> ...` resume command. It fails on an assertion, not on a compile error, against the old notice wording. Run `cargo test`.
2. [behavior] A test starts a drain via PidGuard::acquire and asserts the pid file holds the limits; a second test reads an old pid file without the new fields and gets DrainState::NotRunning(Dead), not Unreadable. Run `cargo test`.
3. [behavior] A test shows `athena drain` started over a dead drain with interrupted jobs prints the notice naming those jobs before resuming them, and that a start refused by refuse_start (outdated build) prints no 'retries them now' line. Run `cargo test`.
4. [content] The root cause (the custody record keeps no limits and the dead-worker notice is shown only by status and drain-status) is named in a CHANGELOG.md entry and in a new appended decision at the end of docs/decisions.md with a Provenance bullet; existing decision entries are unchanged.
5. [content] PidRecord in crates/athena-cli/src/drain.rs carries budget_usd, target_rating and max_jobs as Option fields with #[serde(default)]; the diff touches only the listed deliverables.
6. [behavior] Run `cargo test` and `cargo test -p athena-cli --test retry`: all pass, including a_failed_check_retries_from_the_base, with no flakiness. Also `cargo clippy` and `cargo fmt --check` pass; the verifier cites those commands or the recorded checks on the same final tree (D115).

## Expected deliverables

- crates/athena-cli/src/drain.rs (modify)
- crates/athena-cli/src/display.rs (modify)
- crates/athena-cli/src/commands.rs (modify)
- crates/athena-cli/tests/detach.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)
- crates/athena-cli/tests/retry.rs (modify)

## Out of scope

- A new always-on external supervisor or watchdog process
- Auto-relaunching the drain at container boot
- Changing per-job budget holds or caps in athena.toml
- Editing records/ or existing docs/decisions.md entries
- Prompt files
- Reworking Athena's test check to rerun failures on the base commit (that prevention was tried twice already)

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criteria check the notice names jobs and the resume command, not that fields exist.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: fmt, clippy and cargo test must pass on the final tree.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The fix stores limits in the custody record every reader parses, instead of patching one display path.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base 538bdcfcf0fd → candidate 70a74531e7cf. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                      |  1 +
 crates/athena-cli/src/commands.rs | 12 ++++-
 crates/athena-cli/src/display.rs  | 59 +++++++++++++++++++++--
 crates/athena-cli/src/drain.rs    | 69 +++++++++++++++++++++++++--
 crates/athena-cli/tests/detach.rs |  7 +++
 crates/athena-cli/tests/drain.rs  | 99 +++++++++++++++++++++++++++++++++++++++
 docs/decisions.md                 | 31 ++++++++++++
 7 files changed, 270 insertions(+), 8 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261219-103436-ka16/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261219-103436-ka16/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50482585875 for 70a74531e7cfa4ad5234e4c32c7cbf541da1abef)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50482585875 for 70a74531e7cfa4ad5234e4c32c7cbf541da1abef)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50482585875 for 70a74531e7cfa4ad5234e4c32c7cbf541da1abef)
- ci-result: `not a check` passed (Check results for 70a74531e7cfa4ad5234e4c32c7cbf541da1abef come from the CI run https://github.com/doodla/athena/actions/runs/50482585875 (1129s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: A test in crates/athena-cli/tests/detach.rs or tests/drain.rs writes a pid record with limits for a dead pid, leaves a job interrupted, and asserts the notice text names the job and the exact `athena drain --budget <recorded budget> ...` resume command. It fails on an assertion, not on a compile error, against the old notice wording. Run `cargo test`.; A test starts a drain via PidGuard::acquire and asserts the pid file holds the limits; a second test reads an old pid file without the new fields and gets DrainState::NotRunning(Dead), not Unreadable. Run `cargo test`.; A test shows `athena drain` started over a dead drain with interrupted jobs prints the notice naming those jobs before resuming them, and that a start refused by refuse_start (outdated build) prints no 'retries them now' line. Run `cargo test`.)

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
