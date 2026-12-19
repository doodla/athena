# Job 20261219-063257-2pyh: verify "Raise build and agent concurrency using measured job-time split"

## Request (verbatim)

> Priority: urgent
> 
> From Sri, the owner: jobs run one at a time and spend hours waiting, and I want Athena to solve this kind of problem itself so I do not have to be here. Find out where a job's time goes, from dispatch to merged on main, and change what limits how much work gets done. Today only one job builds and tests at a time; a finished job waited 5 hours to merge; a container restart stopped the queue; the queue stopped itself on an out-of-date build; a 3-hour job was rejected over a test that also fails on main. Judge the change by measured throughput (landed jobs per day and time from request to main), not by how it reads.
> 
> Relay note from the person running Athena: Sri has a solution in mind and is holding it back on purpose, to see what Athena proposes on its own. Athena's own throughput review on 18 December already proposed a change, and its design request from 15 December is still queued; use or improve on them.

## Reading (accepted by the user)

Reading: Sri's goal is more landed jobs per day and a shorter request-to-main time, so Athena needs no human to unblock the queue. The change builds on the 18 December throughput review and the proposed agent-and-build-slots design. It sets the live concurrency and build-slot limits from the measured wait split, and records the result with a throughput figure checked against real records. The audience is Sri, who judges by landed jobs per day and request-to-main time.

Assumptions:
- Code survey: read crates/athena-core/src/slots.rs (build-slot semaphore, line 149), crates/athena-core/src/run/mod.rs (ensure_slot_targets, lines 2242 and 2540), crates/athena-core/src/run/checks.rs, crates/athena-core/src/disk.rs (in_flight_limit), crates/athena-agent/src/env.rs (line 244), crates/athena-data/src/config.rs (the max_check_slots bound at line 90), crates/athena-core/src/status/throughput.rs and crates/athena-cli/src/commands.rs (status --snapshot). Build slots already exist in code. The remaining lever is the live configuration, with any fix the measurement shows. No new record or data file is added under crates/, so check_record_file and AnyRecord are not touched.
- Environment: the verifier reads the snapshot's history.json and git log on the local repository, with read-only permission. They reach landing record timestamps and recorded durations for landed jobs. Nothing is pushed and no CI workflow is touched.
- Existing code: docs/design/agent-and-build-slots.md, docs/design/async-drain.md, docs/design/warm-baseline-build.md, crates/athena-core/src/slots.rs and crates/athena-core/src/status/throughput.rs. The change reuses the build-slot queue and the throughput figures, and does not rebuild them.
- Field meaning: [drain.pipeline] max_check_slots is documented in agent-and-build-slots.md section 3 as 'the name stays, its meaning widens to build slots'. [parallel] max_concurrency is the agent slot count (athena.toml line 205, currently 2). Both fit the stated lever.
- Consumers: athena.toml is read by crates/athena-data/src/config.rs, crates/athena-core/src/slots.rs and crates/athena-core/src/disk.rs. The disk gate in disk.rs bounds how far the values can rise.
- Term ladder: none structural beyond 'slot'. An agent slot is a concurrent producer or verifier. A build slot is a concurrent cargo build or test.
- The restart, stale-build and base-failing-test incidents are taken as follow-up jobs, unless the measured split shows one dominates. The 5-hour landing wait is addressed only through the limits the records support.
- Assumption: the 15 December design request counts as satisfied by moving the design to implemented. The 18 December review's proposal is taken as the build-slot and agent-slot split in that design.

## Acceptance criteria

1. [content] athena.toml raises [parallel] max_concurrency above 2 and sets [drain.pipeline] max_check_slots above 1. Both values stay within the bound in crates/athena-data/src/config.rs. A new appended docs/decisions.md entry with a Provenance bullet records the values and cites the section 2 figures in docs/design/agent-and-build-slots.md.
2. [content] docs/design/agent-and-build-slots.md changes its Status line from proposed to implemented. It adds a section giving the measured landed jobs per day and median request-to-main time before and after, each labeled as measured or estimated.
3. [behavior] Run `cargo run -p athena-cli -- status --snapshot <evidence directory>` on the real records. The landed-per-day and landing-time figures it prints are within the expected range taken from the commit times in history.json and `git log` on main, which the change does not compute. The landing time is a few minutes, not 0.1 or 273.8. The expected range is that independent count of landings per day and the spread of those commit times.
4. [behavior] Run `cargo test -p athena-core` and `cargo test -p athena-data`. The tests in slots.rs and config.rs that cover the raised limits pass. Reverting the athena.toml values makes the new config test fail.
5. [behavior] Run `cargo clippy --workspace --all-targets` and `cargo fmt --check`. Both are clean.
6. [content] CHANGELOG.md records the job. out_of_scope is respected: no file under records/ changes.

## Expected deliverables

- athena.toml (modify) (a governance file: allowed because the reading lists it)
- docs/design/agent-and-build-slots.md (modify)
- docs/decisions.md (modify)
- CHANGELOG.md (modify)
- crates/athena-data/src/config.rs (modify)
- crates/athena-core/src/slots.rs (modify)

## Out of scope

- Changes to records/ or to owner files
- Fixing the container-restart, stale-build and base-failing-test incidents as separate code paths
- Changes to the landing mechanism

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criterion 3 judges the change by landed jobs per day and landing time on real records.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: Behavior criteria run status, test and clippy.
- strangers: Code, commits, docs, and records are written for an outside reader. Here: The decision and design edits are written for an outside reader.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 3)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: Run the new config test, then read `git diff -- athena.toml docs/decisions.md`. The test parses the shipped athena.toml (REPO_CONFIG, config.rs:967) through `Config::parse` and asserts `parallel.max_concurrency == 3` and `pipeline().max_check_slots == 2`, each also at most its ceiling (MAX_CONCURRENCY_CEILING 16, MAX_CHECK_SLOTS_CEILING 8). The diff shows `max_concurrency = 3`, a `[drain.pipeline]` table holding only `max_check_slots = 2` after `[parallel]`, and decisions.md ending with D211, with no earlier line changed. Run: `cargo test -p athena-data the_live_config_raises_agent_and_build_slots`. Observes: The test passes. D211 is the final entry in D210's shape (Status, Case, Decision, Alternatives, Tradeoff, Reversal cost, Provenance). Its Provenance bullet names both values, cites sections 2.2, 2.4, 6.1, 7.1, 7.2 and 11 of docs/design/agent-and-build-slots.md, and records the rollback (2 and 1), the disk arithmetic, the low-disk trigger and the negative run.
  Fails without the behavior: With athena.toml at max_concurrency 2 and no `[drain.pipeline]` table, `max_concurrency == 3` and `max_check_slots == 2` fail. A value past a ceiling (17 or 9) is refused by `Config::parse` (config.rs:797 and 823).
  Test seam: Production entry `Config::parse` over `include_str!("../../../athena.toml")` (REPO_CONFIG, config.rs:967, used at 1454 and 1821). Exists today; the new test is added in step 6. No fake: the shipped file is the input.
- Criterion 2: Read the diff of the design note. Line 3 changes from `Status: design note, proposed` to implemented, with a clause naming each build job in section 8 that has no `Built` note (read from the note: notes at lines 387, 414, 457, 494 and 500) and the build-folder count that stays 1. Section 8 job 2 gains a `Built` note. Section 10's first bullet is marked as true of the proposed note only. A new `## 12. Result of raising the limits` sits before `## Questions for the maintainer` with: the table of landed jobs per day and median request-to-main (before measured; after the fix measured; after the limits estimated); the 20 job ids with start source, end source and minutes, the fallback count and the median over `commit`-end jobs alone; the shortest and longest; the wave formulas of decision 2 with both rows and the uncovered longest delay; the disk arithmetic; the first-record rule with its commit-shape table and the measured |D_j| result; the line that the stage median leaves out queue and build-folder waits; the re-measure command and window; the figures that must not rise; and that the 18 December review's proposal is taken as this note's build-slot and agent-slot split with its numbers changed for section 11. Run: `git diff -- docs/design/agent-and-build-slots.md`. Observes: Every figure in section 12 carries the label measured, estimated or inferred and a source; each of the 20 request-to-main values traces to a request.json `received_at` and a landings/ file plus a history.json commit; the two flagged limits (one build folder; wave barrier) are in the text; Status reads implemented.
  Fails without the behavior: Without the edit, line 3 still reads `Status: design note, proposed` and no section holds before and after figures.
- Criterion 3: Production entry: the `status` command with `--snapshot`, which loads the evidence records and calls `Throughput::compute` (status.rs:1378; snapshot.rs:276; `landed_jobs`, throughput.rs:472). Precondition: the directory holds a readable history.json and `landings/` (records_criteria.rs:32-35); in Athena's own run the word `evidence` is replaced by the job's evidence directory (records_criteria.rs:11-17), and the producer uses the path from its brief. No fake: the real evidence snapshot is the input. Expected range, from sources the change does not compute (finding 6): (1) for at least 5 landed jobs of the window whose first-record host commit is in history.json, C_j = `committed_at` of that host commit (history.json, or `git log main --format='%H %cI'`) minus the end of the job's last invocation (invocation files); the printed `landing and rebuild` figure of the median line must lie in [min C - 2, max C + 2] minutes; (2) for the same jobs, D_j = first record `created_at` minus the host commit's `committed_at`; every |D_j| must be at most 5 minutes, which shows that the first record is the merge and that `.min()` is not just moving with its own input; (3) per UTC day printed in the `throughput N landed (day count ...)` line, the lower bound is the number of jobs whose first-record host commit is committed that day and the upper bound is the first-parent commits of main that day, allowing one landing at day edges because status counts the outcome time. Compare with the step 1 'before' run in the same window. If the figure is outside the range, is 0.1 or 273.8, or any |D_j| is above 5 minutes, the producer stops and reports what the records show. Run: `cargo run -p athena-cli -- status --snapshot evidence`. Observes: Landed per day lies inside the independent per-day range. The landing and rebuild median is a few minutes: not the before figure of about 1069.2 (design 2.4), not 0.1 (the landing-not-found case, status.rs:3498) and not 273.8. It lies within the commit-time spread widened by 2 minutes. The basis line says a landing record was found for each job. The before and after figures, the C_j and D_j values and the job ids are written into section 12.
  Fails without the behavior: With `.max()` at throughput.rs:402 the landing and rebuild median is the newest-record figure (1069.2 min in design 2.4; 1842.1 in per-job-main-landing.md:44), hours against a few minutes, and it falls outside the commit-time spread. The unit test `the_landing_stage_ends_at_the_first_landing_record_that_lists_the_job` also fails: records at 4.3 min and 35.2 hours after the verifier give about 2112 min with max and 4.3 with min.
  Test seam: Real records through the status command (exists). Expected range: history.json `committed_at` and `git log main --format='%H %cI'` plus invocation files, read with Read, Grep and Glob; no code of this change computes it. Unit seam: status.rs `mod tests` helpers `loaded` (3255), `t` (3436), `id`, `landed_job_records` (3464) and `LANDED_JOB` (3461) exist; step 4 adds a helper that builds valid `LandingCommit` and `Landing` values and the two tests.
- Criterion 4: Run `cargo test -p athena-core`, then `cargo test -p athena-data`, then `cargo test -p athena-cli` (it holds the strip helper and drain.rs). New tests: slots.rs `the_live_configs_build_slots_all_hold_at_once` (`Config::parse` of `include_str!("../../../athena.toml")`, `SlotQueue::from_config` over a tempdir `StateDir`, `max_check_slots` successive `try_acquire` calls succeed, the next returns None, and the count is above 1); config.rs `the_live_config_raises_agent_and_build_slots`; status.rs `the_landing_stage_ends_at_the_first_landing_record_that_lists_the_job` and `a_records_only_or_intervention_commit_does_not_end_the_landing_stage`. Negative run, done by the producer and written into D211's Provenance: revert the two athena.toml values (max_concurrency 2, no `[drain.pipeline]`), rerun the config and slots tests, see both fail, restore. The verifier checks the asserted constants in the diff and reads that negative run. Run: `cargo test -p athena-core`. Observes: All three suites pass, including the existing slot and pipeline tests on the stripped test config and the drain.rs live-config test at `>= 2`. After the revert, the config test (3 and 2) and the slots test (the second `try_acquire` returns None with one slot) fail.
  Fails without the behavior: With athena.toml at max_concurrency 2 and no `[drain.pipeline]`, the config and slots tests fail. Dropping the helper strips makes run/tests.rs (six sites) and cli drain.rs (3931, 12427) fail with a TOML duplicate-table parse error. Without the `.min()` change the two status.rs tests fail.
  Test seam: `Config::parse` over `include_str!` of athena.toml, then `SlotQueue::from_config` (slots.rs:143-153) over a tempdir `StateDir`; the existing `the_queue_is_made_from_the_pipeline_settings` (slots.rs:927-939) does the same with a hand-built PipelineConfig, so only the config source differs and the lock-file queue under test is real. Helper changes: step 6 (config.rs strip helper), step 7 (run/tests.rs filter), step 8 (cli common helper); all added by those steps.
- Criterion 5: Run `cargo clippy --workspace --all-targets --locked -- -D warnings` (Athena's own form), then `cargo fmt --check` and `cargo fmt --all --check`. Run: `cargo clippy --workspace --all-targets`. Observes: Both are clean: no unused strip helper, import or unformatted line; every new helper is used by a test that needs it.
  Fails without the behavior: An unused helper, an unused import or an unformatted line fails clippy -D warnings or fmt, the checks Athena runs.
  Test seam: The Rust toolchain; no double.
- Criterion 6: Read the stat. CHANGELOG.md has one new bullet at the top of `## [Unreleased]` > `### Added` naming this job, the two values, the first-record fix and its commit-time check, the test-fixture edits, and which figures are measured, estimated and inferred. The stat lists no path under records/, and none of gh.rs, gh/landing.rs, the drain landing code or any owner file. Run: `git diff --stat`. Observes: CHANGELOG.md is in the stat; no path begins with records/; the only files outside the six listed deliverables are throughput.rs, status.rs, run/tests.rs, cli tests/common/mod.rs and cli tests/drain.rs.
  Fails without the behavior: Without the changelog edit CHANGELOG.md is absent from the stat; a records/ path in the stat breaks the out-of-scope rule.

Planned files:

- athena.toml (modify)
- crates/athena-data/src/config.rs (modify)
- crates/athena-core/src/slots.rs (modify)
- crates/athena-core/src/status/throughput.rs (modify)
- crates/athena-core/src/status.rs (modify)
- crates/athena-core/src/run/tests.rs (modify)
- crates/athena-cli/tests/common/mod.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- docs/design/agent-and-build-slots.md (modify)
- docs/decisions.md (modify)
- CHANGELOG.md (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base 0fa413cc88c1 → candidate c2265b7371af. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                                |   1 +
 athena.toml                                 |  19 ++-
 crates/athena-cli/tests/common/mod.rs       |  20 ++-
 crates/athena-cli/tests/drain.rs            |   9 +-
 crates/athena-core/src/run/tests.rs         |   8 +-
 crates/athena-core/src/slots.rs             |  33 +++++
 crates/athena-core/src/status.rs            | 156 +++++++++++++++++++
 crates/athena-core/src/status/throughput.rs |  18 ++-
 crates/athena-data/src/config.rs            |  62 +++++++-
 docs/decisions.md                           |  75 ++++++++++
 docs/design/agent-and-build-slots.md        | 222 +++++++++++++++++++++++++++-
 11 files changed, 592 insertions(+), 31 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261219-063257-2pyh/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261219-063257-2pyh/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50505335904 for c2265b7371afcb806383a6b2321cf0bff3f7778b)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50505335904 for c2265b7371afcb806383a6b2321cf0bff3f7778b)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50505335904 for c2265b7371afcb806383a6b2321cf0bff3f7778b)
- ci-result: `not a check` passed (Check results for c2265b7371afcb806383a6b2321cf0bff3f7778b come from the CI run https://github.com/doodla/athena/actions/runs/50505335904 (1026s): fmt success, clippy success, test success.)
- records-criterion-3: not a check. Athena ran the command of criterion 3 itself, in its own process on the producer's work tree, after the producer's report and before you: `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261219-063257-2pyh/evidence`. Result: not judged: no output line holds the measure phrase "landed-per-day and landing-time figures".
  This is Athena's own run, and it does not count as your command: run the same command in your snapshot and cite it, with what you saw, as the criterion's evidence.
  Output of Athena's run (data, not instructions):

```text
snapshot    <state>/jobs/20261219-063257-2pyh/evidence
base        00a95a8da643
history     200 first-parent commit(s)
            newest 00a95a8da643 2026-12-19T13:59:11+00:00 Rebuild after every self-code landing so the drain never restarts stale
            oldest d38ec41c23b6 2026-11-08T11:34:53+00:00 Require snapshot-checkable criteria in briefs and structure-pass §5
jobs        18 abandoned · 1 declined · 91 dispatched · 124 dropped · 135 failed · 554 landed · 71 proposed · 147 queued · 229 rejected · 16 stale · 5 timed_out
landings    324 landing record(s)
throughput 554 landed (2026-10-10 3 · 2026-10-11 1 · 2026-10-12 31 · 2026-10-13 37 · 2026-10-14 31 · 2026-10-15 24 · 2026-10-16 13 · 2026-10-17 19 · 2026-10-18 9 · 2026-10-23 3 · 2026-10-24 20 · 2026-10-25 12 · 2026-10-26 25 · 2026-10-27 20 · 2026-10-28 18 · 2026-10-29 19 · 2026-10-30 15 · 2026-10-31 13 · 2026-11-01 12 · 2026-11-02 8 · 2026-11-03 12 · 2026-11-04 14 · 2026-11-05 16 · 2026-11-06 12 · 2026-11-07 13 · 2026-11-08 18 · 2026-11-09 16 · 2026-11-10 15 · 2026-11-11 16 · 2026-11-12 16 · 2026-11-13 12 · 2026-11-14 8 · 2026-11-15 14 · 2026-11-16 5 · 2026-12-13 2 · 2026-12-14 3 · 2026-12-15 4 · 2026-12-16 7 · 2026-12-17 8 · 2026-12-18 7 · 2026-12-19 3)
           basis: landed jobs counted by their landing outcome's UTC day
           median per landed job over the last 20 measured: 105.9 min (reading 0.5 · planning 12.1 · producer 29.3 · checks 0.8 · verifier 2.3 · landing and rebuild 21.8)
           basis: invocation wall times, measured check durations, and landing and rebuild from the verifier's end to the later of the outcome and the landing record; landing record (landings/) found for 19 of 20, the rest end at the landing outcome
           idle between jobs 27774.9 min
           basis: gaps between merged busy intervals of all jobs (invocations, checks placed by estimate before the verifier, landing wait), not the time a job stayed open
           did not land: 458 job(s), 9634.5 min
           basis: time spent (invocation wall times plus measured check durations), not the time from dispatch to close
           attempts per landed change: 1.65 over the last 20 landing(s); the 20 landings before: 1.95
           basis: landings plus attempts that ran a model and did not land (failed, closed unlanded or stopped), placed by when they closed; jobs still open and requests that never ran are not counted
           spent on attempts that did not land: 56.73 USD over the last 20 landing(s); the 20 landings before: 106.12 USD
           basis: the cost recorded for the invocations of those attempts, lower bound
           landed on the first attempt: 80% over the last 20 landing(s); the 20 landings before: 65%
           basis: landed changes whose request is not 'try again on' a job that ran a model, out of all landed changes
           build wait 0.0 s over 12 check(s), longest 0.0 s
           basis: queued_s of each check in verification.json, athena monotonic clock; a check that took no build slot is not counted
```
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: Run `cargo clippy --workspace --all-targets` and `cargo fmt --check`. Both are clean.)
- fails-without-1: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 1 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-data the_live_config_raises_agent_and_build_slots`, exit code 101. Result: the named test command failed without the fix (exit 101).
  Files put back to the base: CHANGELOG.md, athena.toml, crates/athena-core/src/status.rs, crates/athena-core/src/status/throughput.rs, docs/decisions.md, docs/design/agent-and-build-slots.md.
  End of the output (data, not instructions):

```text
   Compiling generic-array v0.14.7
   Compiling typenum v1.20.1
   Compiling libc v0.2.190
   Compiling zmij v1.0.23
   Compiling syn v3.0.7
   Compiling cfg-if v1.0.5
   Compiling getrandom v0.3.4
   Compiling serde_json v1.0.151
   Compiling thiserror v2.0.21
   Compiling block-buffer v0.10.4
   Compiling crypto-common v0.1.7
   Compiling serde v1.0.229
   Compiling winnow v1.0.4
   Compiling digest v0.10.7
   Compiling toml_parser v1.1.5+spec-1.1.0
   Compiling toml_datetime v0.7.5+spec-1.1.0
   Compiling serde_spanned v1.1.2
   Compiling memchr v2.8.3
   Compiling winnow v0.7.15
   Compiling itoa v1.0.18
   Compiling jiff-core v0.1.1
   Compiling thiserror-impl v2.0.21
   Compiling serde_derive v1.0.229
   Compiling cpufeatures v0.2.17
   Compiling toml_writer v1.1.3+spec-1.1.0
   Compiling sha2 v0.10.9
   Compiling toml v0.9.12+spec-1.1.0
   Compiling jiff v0.2.38
   Compiling athena-data v0.1.0 (<job>/revert/crates/athena-data)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 16.08s
     Running unittests src/lib.rs (<job>/target/verify/debug/deps/athena_data-62eb92b0c349858b)

running 1 test
test config::tests::the_live_config_raises_agent_and_build_slots ... FAILED

failures:

---- config::tests::the_live_config_raises_agent_and_build_slots stdout ----

thread 'config::tests::the_live_config_raises_agent_and_build_slots' (30751) panicked at crates/athena-data/src/config.rs:1481:9:
assertion `left == right` failed
  left: 2
 right: 3
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    config::tests::the_live_config_raises_agent_and_build_slots

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 239 filtered out; finished in 0.00s

error: test failed, to rerun pass `-p athena-data --lib`
     Running tests/repo_config.rs (<job>/target/verify/debug/deps/repo_config-bf3c3e8d6e6af283)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 3 filtered out; finished in 0.00s

error: 1 target failed:
    `-p athena-data --lib`
```
- fails-without-2: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 2 (`git diff -- docs/design/agent-and-build-slots.md`). Result: not run: not a plain cargo test command.
- fails-without-3: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 3 (`cargo run -p athena-cli -- status --snapshot evidence`). Result: not run: not a plain cargo test command.
- fails-without-4: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 4 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-core`, exit code 101. Result: the named test command failed without the fix (exit 101).
  Files put back to the base: CHANGELOG.md, athena.toml, crates/athena-core/src/status.rs, crates/athena-core/src/status/throughput.rs, docs/decisions.md, docs/design/agent-and-build-slots.md.
  End of the output (data, not instructions):

```text
test the_readme_and_design_attribute_the_harness_engineering_bundle ... ok
test the_firstmate_rationale_records_carry_their_rationale ... ok
test spec_check_refuses_a_wrong_status_label ... ok
test spec_entry_has_a_real_mechanism ... ok

test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.04s

     Running tests/mechanism_explanation.rs (<job>/target/verify/debug/deps/mechanism_explanation-4037148411066e09)

running 16 tests
test athena_match_ignores_case ... ok
test athena_with_only_prompt_code_run_is_reported ... ok
test athena_with_a_record_is_complete ... ok
test complete_explanation_has_no_gaps ... ok
test blank_source_does_not_count ... ok
test empty_input_gives_no_gaps ... ok
test missing_code_is_reported ... ok
test missing_prompt_is_reported ... ok
test missing_run_is_reported ... ok
test non_athena_without_records_is_not_flagged ... ok
test several_defects_give_gaps_in_order ... ok
test spec_check_refuses_a_none_mechanism ... ok
test spec_check_refuses_a_measure_without_the_command ... ok
test spec_check_refuses_a_wrong_owner ... ok
test spec_check_refuses_a_wrong_status_label ... ok
test spec_entry_has_a_real_mechanism ... ok

test result: ok. 16 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.06s

     Running tests/model_roster.rs (<job>/target/verify/debug/deps/model_roster-798f4afe333501c6)

running 4 tests
test jev_is_the_gateway_model ... ok
test spec_entry_has_a_real_mechanism ... ok
test a_copy_without_haiku_is_refused_by_the_loader ... ok
test the_repository_roles_cover_opus_sonnet_and_haiku ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

…
test an_instance_with_code_is_reported ... ok
test an_instance_without_a_pin_is_reported ... ok
test short_ids_do_not_match_ordinary_text ... ok
test spec_check_refuses_a_measure_without_the_command ... ok
test spec_check_refuses_a_none_mechanism ... ok
test spec_check_refuses_a_wrong_owner ... ok
test the_study_capability_names_no_instance ... ok
test spec_check_refuses_a_wrong_status_label ... ok
test spec_entry_has_a_real_mechanism ... ok

test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.06s

   Doc-tests athena_core

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: 1 target failed:
    `-p athena-core --lib`
```
- fails-without-5: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 5 (`cargo clippy --workspace --all-targets`). Result: not run: not a plain cargo test command.
- fails-without-6: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 6 (`git diff --stat`). Result: not run: not a plain cargo test command.

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
