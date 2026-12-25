# Job 20261225-085336-qd5e: verify "Make approve-work --yes queue first; name time-limit risk in help"

## Request (verbatim)

> try again on 20261104-062100-0mm4

## Reading (accepted by the user)

Retry of job 20261104-062100-0mm4, whose goal is that a caller's command time limit cannot kill a job partway. The base has since gained detached workers (`retry --yes` already records a queued job and returns), so this job closes what is left: `approve-work --yes` still reads in the caller's process before it detaches, and neither command's help names the time-limit risk. The audience is people and agents who start these commands from a shell with a command time limit.

Assumptions:
- Previous result: job 20261104-062100-0mm4 ended dispatched, was never verified, and recorded no findings and no candidate, so there is nothing to fix or keep from it; this job starts from the base. Its plan of a new `--queue` flag no longer applies, because the base now returns at once through detached workers.
- Code survey: read crates/athena-cli/src/main.rs (Cli::foreground help lines 28-34; Command::Retry 56-70; Command::ApproveWork 138-148; detach_queued 1104; go_and_report 1150; show_proposal 1247; the ApproveWork arm 1308-1312), crates/athena-cli/src/commands.rs (retry 34-53; detach_wanted 884), crates/athena-core/src/work_decisions.rs (approve_work 340-368), crates/athena-core/src/reading.rs (ask 1116; queue_to_run 1153; queue_retry 1504), crates/athena-core/src/steward.rs (queued_work 697) and crates/athena-cli/tests/detach.rs. Entry point and order: `retry --yes` calls detach_queued first, which records a queued job with queue_retry (no model call) and then starts a worker. The ApproveWork arm instead calls Athena::approve_work, which runs the reader through `ask` in the caller's process and only then reaches go_and_report, which detaches. So a time limit can still end approve-work during its reading. No new record type or data file is needed: the queued job uses the existing request record and the approval uses the existing WorkDecision record, so the records allow-list is unchanged. The property is measured directly: the job's state read from records (JobState::Queued) and the absence of a reading or dispatch record after the command returns.
- Existing code: detach_queued and start_queued_worker in crates/athena-cli/src/main.rs, queue_to_run and queue_retry in crates/athena-core/src/reading.rs, approve_work in crates/athena-core/src/work_decisions.rs, and the test helpers in crates/athena-cli/tests/detach.rs are reused or extended; no parallel mechanism is built.
- Field meaning: the `--yes` argument of approve-work is reused. Its documented meaning (crates/athena-cli/src/main.rs:143) is "Run without waiting at the prompt (the reading is printed, but its acceptance stays unresolved)." The same argument of retry (main.rs:64-65) already means "the retry is recorded as a queued job, and a detached worker reads and runs it". Giving approve-work the retry meaning fits because both run without a prompt; the reading moves from the caller's output to the worker's log. No athena.toml key is involved.
- The non-blocking option the request asks for is the existing default (`--yes` without `--foreground` or `--json`), not a new flag. `--foreground` and `--json` keep running in the caller's process, as detach_wanted decides today; the help says so.
- The approval WorkDecision record is written right after the job is queued, since the job id is known then, so the work item no longer shows as open while the worker reads.
- Tests go in crates/athena-cli/tests/detach.rs (the cli crate reaches core and testkit) and in the unit tests of crates/athena-cli/src/main.rs for help text.

## Acceptance criteria

1. [behavior] A test in crates/athena-cli/tests/detach.rs, run with `cargo test -p athena-cli --test detach`, exercises the queue-first path of approve-work (the new core function that `approve-work --yes` calls before any worker starts) on a seeded test repository and asserts: the job's state is JobState::Queued, no reading and no dispatch record exists for it, and the work item's approval WorkDecision record names that job. The test fails if the path calls the reader first.
2. [behavior] A test run with `cargo test -p athena-cli --test detach` shows the real `athena approve-work <item> --yes` command returns exit 0 with the `worker pid … · job … · log …` line, and that the commit recording the queued request comes before the commit of its reading (as the existing retry test checks with commit subjects). It fails if approve-work reads in the caller's process.
3. [behavior] A test run with `cargo test -p athena-cli --test detach` leaves a job queued by the approve-work queue-first path with no worker, asserts `steward::queued_work` lists it, then runs `athena drain --foreground` on the test repository and asserts the job was read and run to a closed state. It fails if the drain does not pick the job up.
4. [content] In crates/athena-cli/src/main.rs the doc comments of Command::Retry and Command::ApproveWork (or of their `yes` arguments) each say that a caller's command time limit ends a run made in the caller's process and leaves the job interrupted, that `--yes` without `--foreground` or `--json` records the job as queued and returns at once with a detached worker, and where to follow it (`athena status`, the worker log) and resume it (`athena drain` or `athena retry`).
5. [behavior] A unit test in crates/athena-cli/src/main.rs, run with `cargo test -p athena-cli`, renders the clap help of `retry` and of `approve-work` and asserts each contains "time limit" and "detached worker"; it fails on the current help text. A person reading `athena approve-work --help` or `athena retry --help` sees the risk and the non-blocking option.
6. [content] The diff shows the ApproveWork arm going through detach_queued (or the same decision), as retry does in crates/athena-cli/src/commands.rs; approve-work without `--yes`, and with `--foreground` or `--json`, keeps its present path and output.
7. [behavior] `cargo test`, `cargo clippy` and `cargo fmt --check` pass on the final tree, shown by the check records Athena made on that tree; existing tests, including every_run_command_starts_a_detached_session_leader_worker_and_returns, still pass.
8. [content] CHANGELOG.md records the change, and no file other than the deliverables and CHANGELOG.md changes. If docs/decisions.md changes, it is only by a new appended decision with a Provenance bullet.

## Expected deliverables

- crates/athena-cli/src/main.rs (modify)
- crates/athena-core/src/work_decisions.rs (modify)
- crates/athena-cli/tests/detach.rs (modify)
- CHANGELOG.md (modify)
- crates/athena-cli/src/commands.rs (modify)
- crates/athena-core/src/reading.rs (modify)
- crates/athena-cli/src/display.rs (modify)
- docs/decisions.md (modify)
- docs/system-facts.md (modify)

## Out of scope

- A new `--queue` flag: the detached worker default already returns at once
- Changing `accept-proposal --yes`, which has the same read-then-detach order
- Changing how `athena drain` or `athena go` run jobs, or the `--foreground` and `--json` paths
- Relaunching a worker after a container reclaim
- Changes to athena.toml, defaults.toml or workflows
- Recovering the two already-interrupted interventions

## User defaults that apply

- lazy-requests: Requests are short; recover hidden requirements from the repository before asking. Here: Read the current code and found detached workers already cover retry; narrowed the job to the remaining gap instead of asking.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: Moves approve-work's reading out of the caller's process, the cause of the remaining exposure, not only the help text.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: Criteria check the queued state, the commit order and a drain run, not that a function exists.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: New tests in detach.rs and main.rs; fmt, clippy and test must pass.
- small: Prefer one focused change; size is a design choice, not a wish list. Here: No new flag; accept-proposal is left out.
- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: The outcome criterion is that the command returns with the job queued and a drain runs it.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 1)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: New test `approve_work_queue_first_records_a_queued_job_and_its_approval_and_reads_nothing` in crates/athena-cli/tests/detach.rs. Build `let fx = seeded(); let athena = fx.athena(Scenario::default().script());`, call `let (job, _) = athena.queue_approved_work(ITEM, &Quiet).unwrap();`, then `Records::load(&fx.git, &fx.head())`. Run: `cargo test -p athena-cli --test detach approve_work_queue_first`. Observes: The job's `state()` is JobState::Queued. Its `readings`, `invocations`, `job`, `candidate` and `outcome` are empty or None, so nothing was read and nothing dispatched. Exactly one WorkDecision exists, with `work_item == ITEM` and `decision == WorkDecisionState::Approved { job }` naming that job. `athena.status().unwrap().work_proposals` is empty. A second `queue_approved_work(ITEM, &Quiet)` fails with `already approved`, and `reject_work` is refused too.
  Fails without the behavior: If the path called the reader first, as `approve_work` does through `ask`, the job would be JobState::Proposed with a reading and invocations, and the state assertion fails. If the approval record were missing or named another job, the WorkDecision assertion fails. If no approval were written, `work_proposals` would still list the item.
  Test seam: Production entry point: `Athena::queue_approved_work` (added by plan step 1, in work_decisions.rs). Guards: kill switch, `find_open`, `approve_request`, `queue_request` admission. Fixture: `seeded()` (detach.rs:46, exists) and `fx.athena(Scenario::default().script())` (tests/common/mod.rs:197, exists). `Quiet` is `athena_core::Quiet` (lib.rs:190, exists; the test file adds the import). Nothing is mocked. The fake agent driver is the one every test uses, and the test shows it was never asked: no reading, no invocation.
- Criterion 2: New test `approve_work_yes_records_the_request_first_and_reads_in_a_detached_worker` in detach.rs, modelled on `retry_yes_records_the_request_first_and_reads_in_a_detached_worker` (detach.rs:638-716). It runs the built binary `athena approve-work ITEM --yes` through `nested(seeded().root(), scratch, ..)` with a `Workers` guard. The nested marker plus a persistent scratch directory make `detach_wanted` true (commands.rs:884-892). The scratch copy holds the seeded work item because `nested::prepare` copies the committed tree (nested.rs:23-75). Run: `cargo test -p athena-cli --test detach approve_work_yes_records_the_request_first`. Observes: Exit 0. Stdout has the `worker pid N · job J · log L` line (`worker_line`, detach.rs:172) and no line starting `athena · job ` (nothing was read in the caller). Stderr says `in a detached worker` once and names `athena status`, `athena go J`, `athena drain` and `athena retry J`. The request record exists when the command returns, with text starting `Make readers see the cited records`. The worker log orders start line, reading, end line, and the job reaches `JobState::Closed(_)` with `accepted_by == Some(AcceptedBy::Flag)`. `commit_subjects` (newest first, detach.rs:624) has `Read a request` before `Approve work item <ITEM>` before `Queue a request: Make readers see the cited records`: the queue commit comes first, then the approval, then the reading. The test asserts `Closed(_)`, not `Landed`, because the property is the order and the detach; the deterministic fake reader (fake.rs:224-324) reads any request text.
  Fails without the behavior: If approve-work read in the caller, stdout would hold the reading (`athena · job J`), no `Queue a request` commit would exist and the `position("Queue a request")` lookup would panic, and there would be no `worker pid` line before the reading.
  Test seam: Production entry point: the real binary `athena approve-work ITEM --yes` (`env!("CARGO_BIN_EXE_athena")`) through `nested`/`nested_command` (detach.rs:106-121, exists). Guards: `--yes` set, no `--foreground` or `--json`, no worker marker, and a scratch directory under the nested marker (`detach_wanted`, commands.rs:884). Fixture: `seeded()` (detach.rs:46, exists), the `Workers` guard and the `position` closure pattern (detach.rs:706-715, exist). The deterministic fake agents come from the nested marker (wiring.rs:251-271), so nothing is injected by hand. The code under test is `commands::approve_work` (plan step 2) and `queue_approved_work` (step 1); neither is inside a double.
- Criterion 3: New test in detach.rs. First create the scratch repository with `queue(fx.root(), scratch.path(), "write down a note")` (the existing helper, detach.rs:1010-1013: `ask --later` opens with `open(true)`, which runs `nested::prepare`; this adds a second queued request that the drain also works). Build `scratch_athena(scratch.path())` (detach.rs:452). Call `athena.queue_approved_work(ITEM, &Quiet)`; no worker is started by the core function. Load `scratch_records`. Then run `nested(fx.root(), scratch.path(), &["drain","--budget","1000","--foreground"])`, the pattern of detach.rs:1206-1210. Run: `cargo test -p athena-cli --test detach a_queued_approval_is_found_and_run_by_a_foreground_drain`. Observes: Before the drain, `steward::queued_work(&records)` lists the approved job with `read == false` (its request channel is `cli`, in DRAINED_CHANNELS, steward.rs:628) and its state is Queued, with no worker log. The drain exits 0 or 2. After it, `job_state(scratch, job)` is `JobState::Closed(_)`, a `Read a request` commit exists for it, and the work item still has exactly one decision (the drain lists an approved job once, drain.rs:5641-5646).
  Fails without the behavior: If the queued job carried no Request on a drained channel, `queued_work` would not list it and the first assertion fails. If the drain skipped or double-ran it, the closed-state or the one-decision assertion fails.
  Test seam: Production entry points: `Athena::queue_approved_work` (plan step 1) and the real `athena drain --foreground` binary. `scratch_athena`, `nested`, `queue` and `job_state` exist in detach.rs (lines 452, 119, 1010, 153). `athena_core::steward` is `pub mod` (lib.rs:165) and the test adds the import. Nothing is faked besides the deterministic agents the nested marker selects. The scratch repository is made by the `queue` helper, which the existing foreground-drain test uses the same way (detach.rs:1199).
- Criterion 4: Read the diff of the doc comments of `Command::Retry`, its `yes` argument, `Command::ApproveWork` and its `yes` argument (plan step 3). Run: `grep -n -E "time limit|detached worker|athena drain|athena retry|worker log" crates/athena-cli/src/main.rs`. Observes: Each says: a caller's command time limit ends a run made in the caller's process (`--foreground`, `--json`, or no `--yes`) and leaves the job interrupted; `--yes` without `--foreground` or `--json` records the job as queued and returns at once with a detached worker; follow it with `athena status` or the worker log; resume it with `athena drain` or `athena retry <job>`. Content criterion, checked by reading; criterion 5's test pins the key phrases.
- Criterion 5: New unit test `retry_and_approve_work_help_name_the_time_limit_and_the_detached_worker` in the tests module of crates/athena-cli/src/main.rs, next to `retry_help_names_stale_jobs_the_merge_and_the_base_fallback` (main.rs:1703-1723). For each of `retry` and `approve-work` it takes `Cli::command().find_subcommand_mut(name).expect(..).render_long_help()`, flattens whitespace as main.rs:1712 does, and asserts each needle. Run: `cargo test -p athena-cli --bin athena help_names_the_time_limit`. Observes: Each help contains `time limit`, `detached worker`, `athena status`, `worker log`, `athena drain` and `athena retry`. The existing retry help test (needles at main.rs:1713-1722) still passes. The test fails on the base text, which has neither `time limit` nor `detached worker` in these two helps (main.rs:56-70, 138-148).
  Fails without the behavior: With the doc comments left as in the base, the help lacks `time limit` and `detached worker`, so the assertion fails for both subcommands.
  Test seam: Production entry point: the clap definition `Cli::command()` (`CommandFactory` is imported, main.rs:17; main.rs:1705-1710 and 1799-1804 use the same call, so the seam exists). No fake or fixture: the rendered help is the thing a person reads.
- Criterion 6: Read the diff. `Command::ApproveWork` in `run` (main.rs:1308-1312) now calls `commands::approve_work(id, yes, json)`. That function calls `detach_queued(&athena, yes, json, || athena.queue_approved_work(&id, &Terminal).map(|(job, _)| job))`, and otherwise `athena.approve_work` + `show_proposal`, as `commands::retry` does (commands.rs:34-53). Regression runs of the unchanged paths: `cargo test -p athena-cli --test work_decisions`, `--test run_notice`, `--test detach` (`json_closed_and_unknown_jobs_keep_their_outputs`, `foreground_runs_the_job_in_this_process`). Run: `git diff -- crates/athena-cli/src/main.rs crates/athena-cli/src/commands.rs`. Observes: Without `--yes`, `detach_queued` returns `None` at once (main.rs:1110-1112) and the old path runs. With `--foreground` or `--json`, `detach_wanted` is false (commands.rs:891) and the old path runs with the same stdout and exit code. Stderr gains `reading_foreground_notice` for `--yes --foreground` and `--yes --json` (decision 2); the run_notice tests stay green.
- Criterion 7: The three checks Athena runs on the final tree, whole: `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`. The producer and the verifier also run the existing tests that touch every changed path: `cargo test -p athena-cli --test detach every_run_command_starts_a_detached_session_leader_worker_and_returns`, `cargo test -p athena-cli --test work_decisions`, `cargo test -p athena-cli --test run_notice`, `cargo test -p athena-cli --test drain approved`, `cargo test -p athena-core --lib work_decisions`, `cargo test -p athena-core --test refusal_corpus` and `cargo test -p athena-context the_briefs_say_a_detached_worker`. Run: `cargo test --locked`. Observes: All three checks pass with no new warning. `every_run_command_starts_a_detached_session_leader_worker_and_returns` (detach.rs:339-371) still passes. Its approve-work leg runs the real binary `athena approve-work ITEM --yes` through `assert_detached_start` (detach.rs:287-336), which needs exit 0, one `worker pid N · job J · log L` line, the detached-worker notice once, a worker that leads its own session, and a worker end line. The `approve_work` tests that call the core function directly (tests/work_decisions.rs:107-145; tests/drain.rs:7529, 8459, 8526) still pass with the extracted approval helper.
  Fails without the behavior: Each way the change could break an existing behavior fails a named check. An unformatted file fails `cargo fmt --all --check`. An unused import or a needless clone in the new code fails clippy with `-D warnings`. If the new `commands::approve_work` stopped starting a worker for `--yes`, the approve-work leg of `every_run_command_starts_a_detached_session_leader_worker_and_returns` fails on the missing `worker pid` line or the missing notice. If the `--foreground` or `--json` path changed, `approve_work_yes_prints_the_notice_before_the_run` or `json_stdout_stays_one_value_and_the_notice_goes_to_stderr` (run_notice.rs:152, 196) fails. If the approval commit were lost in the extracted helper, `approving_queues_a_job_whose_request_carries_the_cited_content` (tests/work_decisions.rs:104) and the three drain tests that call `approve_work` fail on the missing WorkDecision. A doc comment that made clap's debug assertions fail makes every `athena` binary test fail.
  Test seam: Production entry points: the three check commands exactly as Athena runs them on the final tree, and, for the detach behavior, the real binary `athena approve-work ITEM --yes` through the existing `assert_detached_start` (detach.rs:287), `nested` (detach.rs:119) and `seeded()` (detach.rs:46). All of these exist today (read in detach.rs). The deterministic fake agents come from the nested marker (wiring.rs:251-271), and nothing is injected by this plan. This demonstration adds no seam; it relies on those that exist and on the new tests from criteria 1-3 and 5, which plan steps 4 and 5 add.
- Criterion 8: Read the stat and the CHANGELOG and decisions hunks. Run: `git diff --stat`. Observes: Only crates/athena-cli/src/main.rs, crates/athena-cli/src/commands.rs, crates/athena-core/src/work_decisions.rs, crates/athena-cli/tests/detach.rs, CHANGELOG.md and docs/decisions.md change. CHANGELOG.md has a new first bullet under Unreleased/Changed. docs/decisions.md only gains an appended D230 after D229 (decisions.md:7758), with a Provenance bullet, and no earlier entry is edited.

Planned files:

- crates/athena-core/src/work_decisions.rs (modify)
- crates/athena-cli/src/commands.rs (modify)
- crates/athena-cli/src/main.rs (modify)
- crates/athena-cli/tests/detach.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base 280fe4f0a56d → candidate be2ce1296e46. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                             |   5 +
 crates/athena-cli/src/commands.rs        |  15 +++
 crates/athena-cli/src/main.rs            |  61 ++++++++--
 crates/athena-cli/tests/detach.rs        | 193 ++++++++++++++++++++++++++++++-
 crates/athena-core/src/work_decisions.rs |  40 ++++++-
 docs/decisions.md                        |  40 +++++++
 6 files changed, 334 insertions(+), 20 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261225-085336-qd5e/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261225-085336-qd5e/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51772522173 for be2ce1296e46fa8ff9f2e415876d25fcf15e53b4)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51772522173 for be2ce1296e46fa8ff9f2e415876d25fcf15e53b4)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51772522173 for be2ce1296e46fa8ff9f2e415876d25fcf15e53b4)
- ci-result: `not a check` passed (Check results for be2ce1296e46fa8ff9f2e415876d25fcf15e53b4 come from the CI run https://github.com/doodla/athena/actions/runs/51772522173 (975s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: `cargo test`, `cargo clippy` and `cargo fmt --check` pass on the final tree, shown by the check records Athena made on that tree; existing tests, including every_run_command_starts_a_detached_session_leader_worker_and_returns, still pass.)
- fails-without-1: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 1 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli --test detach approve_work_queue_first`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/commands.rs, crates/athena-cli/src/main.rs, crates/athena-core/src/work_decisions.rs, docs/decisions.md.
  End of the output (data, not instructions):

```text
   Compiling toml_edit v0.23.10+spec-1.0.0
   Compiling athena-score v0.1.0 (<job>/revert/crates/athena-score)
   Compiling athena-gate v0.1.0 (<job>/revert/crates/athena-gate)
   Compiling athena-agent v0.1.0 (<job>/revert/crates/athena-agent)
   Compiling athena-context v0.1.0 (<job>/revert/crates/athena-context)
   Compiling colorchoice v1.0.5
   Compiling is_terminal_polyfill v1.70.2
   Compiling anstyle v1.0.14
   Compiling anstyle-query v1.1.5
   Compiling anstream v1.0.0
   Compiling clap_lex v1.1.1
   Compiling strsim v0.11.1
   Compiling heck v0.5.0
   Compiling athena-core v0.1.0 (<job>/revert/crates/athena-core)
   Compiling clap_derive v4.6.7
   Compiling clap_builder v4.6.7
   Compiling athena-testkit v0.1.0 (<job>/revert/crates/athena-testkit)
   Compiling clap v4.6.7
   Compiling athena-cap-change v0.1.0 (<job>/revert/crates/athena-cap-change)
   Compiling athena-cap-study v0.1.0 (<job>/revert/crates/athena-cap-study)
   Compiling athena-cli v0.1.0 (<job>/revert/crates/athena-cli)
error[E0599]: no method named `queue_approved_work` found for struct `athena_core::Athena` in the current scope
   --> crates/athena-cli/tests/detach.rs:726:27
    |
726 |     let (job, _) = athena.queue_approved_work(ITEM, &Quiet).unwrap();
    |                           ^^^^^^^^^^^^^^^^^^^
    |
help: there is a method `approve_work` with a similar name
    |
726 -     let (job, _) = athena.queue_approved_work(ITEM, &Quiet).unwrap();
726 +     let (job, _) = athena.approve_work(ITEM, &Quiet).unwrap();
    |

error[E0599]: no method named `queue_approved_work` found for struct `athena_core::Athena` in the current scope
   --> crates/athena-cli/tests/detach.rs:759:24
    |
759 |     let again = athena.queue_approved_work(ITEM, &Quiet).unwrap_err();
    |                        ^^^^^^^^^^^^^^^^^^^
    |
help: there is a method `approve_work` with a similar name
    |
759 -     let again = athena.queue_approved_work(ITEM, &Quiet).unwrap_err();
759 +     let again = athena.approve_work(ITEM, &Quiet).unwrap_err();
    |

error[E0599]: no method named `queue_approved_work` found for struct `athena_core::Athena` in the current scope
   --> crates/athena-cli/tests/detach.rs:866:27
    |
866 |     let (job, _) = athena.queue_approved_work(ITEM, &Quiet).unwrap();
    |                           ^^^^^^^^^^^^^^^^^^^
    |
help: there is a method `approve_work` with a similar name
    |
866 -     let (job, _) = athena.queue_approved_work(ITEM, &Quiet).unwrap();
866 +     let (job, _) = athena.approve_work(ITEM, &Quiet).unwrap();
    |

For more information about this error, try `rustc --explain E0599`.
error: could not compile `athena-cli` (test "detach") due to 3 previous errors
warning: build failed, waiting for other jobs to finish...
```
- fails-without-2: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 2 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli --test detach approve_work_yes_records_the_request_first`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/commands.rs, crates/athena-cli/src/main.rs, crates/athena-core/src/work_decisions.rs, docs/decisions.md.
  End of the output (data, not instructions):

```text
   Compiling athena-cli v0.1.0 (<job>/revert/crates/athena-cli)
error[E0599]: no method named `queue_approved_work` found for struct `athena_core::Athena` in the current scope
   --> crates/athena-cli/tests/detach.rs:726:27
    |
726 |     let (job, _) = athena.queue_approved_work(ITEM, &Quiet).unwrap();
    |                           ^^^^^^^^^^^^^^^^^^^
    |
help: there is a method `approve_work` with a similar name
    |
726 -     let (job, _) = athena.queue_approved_work(ITEM, &Quiet).unwrap();
726 +     let (job, _) = athena.approve_work(ITEM, &Quiet).unwrap();
    |

error[E0599]: no method named `queue_approved_work` found for struct `athena_core::Athena` in the current scope
   --> crates/athena-cli/tests/detach.rs:759:24
    |
759 |     let again = athena.queue_approved_work(ITEM, &Quiet).unwrap_err();
    |                        ^^^^^^^^^^^^^^^^^^^
    |
help: there is a method `approve_work` with a similar name
    |
759 -     let again = athena.queue_approved_work(ITEM, &Quiet).unwrap_err();
759 +     let again = athena.approve_work(ITEM, &Quiet).unwrap_err();
    |

error[E0599]: no method named `queue_approved_work` found for struct `athena_core::Athena` in the current scope
   --> crates/athena-cli/tests/detach.rs:866:27
    |
866 |     let (job, _) = athena.queue_approved_work(ITEM, &Quiet).unwrap();
    |                           ^^^^^^^^^^^^^^^^^^^
    |
help: there is a method `approve_work` with a similar name
    |
866 -     let (job, _) = athena.queue_approved_work(ITEM, &Quiet).unwrap();
866 +     let (job, _) = athena.approve_work(ITEM, &Quiet).unwrap();
    |

For more information about this error, try `rustc --explain E0599`.
error: could not compile `athena-cli` (test "detach") due to 3 previous errors
```
- fails-without-3: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 3 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli --test detach a_queued_approval_is_found_and_run_by_a_foreground_drain`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/commands.rs, crates/athena-cli/src/main.rs, crates/athena-core/src/work_decisions.rs, docs/decisions.md.
  End of the output (data, not instructions):

```text
   Compiling athena-cli v0.1.0 (<job>/revert/crates/athena-cli)
error[E0599]: no method named `queue_approved_work` found for struct `athena_core::Athena` in the current scope
   --> crates/athena-cli/tests/detach.rs:726:27
    |
726 |     let (job, _) = athena.queue_approved_work(ITEM, &Quiet).unwrap();
    |                           ^^^^^^^^^^^^^^^^^^^
    |
help: there is a method `approve_work` with a similar name
    |
726 -     let (job, _) = athena.queue_approved_work(ITEM, &Quiet).unwrap();
726 +     let (job, _) = athena.approve_work(ITEM, &Quiet).unwrap();
    |

error[E0599]: no method named `queue_approved_work` found for struct `athena_core::Athena` in the current scope
   --> crates/athena-cli/tests/detach.rs:759:24
    |
759 |     let again = athena.queue_approved_work(ITEM, &Quiet).unwrap_err();
    |                        ^^^^^^^^^^^^^^^^^^^
    |
help: there is a method `approve_work` with a similar name
    |
759 -     let again = athena.queue_approved_work(ITEM, &Quiet).unwrap_err();
759 +     let again = athena.approve_work(ITEM, &Quiet).unwrap_err();
    |

error[E0599]: no method named `queue_approved_work` found for struct `athena_core::Athena` in the current scope
   --> crates/athena-cli/tests/detach.rs:866:27
    |
866 |     let (job, _) = athena.queue_approved_work(ITEM, &Quiet).unwrap();
    |                           ^^^^^^^^^^^^^^^^^^^
    |
help: there is a method `approve_work` with a similar name
    |
866 -     let (job, _) = athena.queue_approved_work(ITEM, &Quiet).unwrap();
866 +     let (job, _) = athena.approve_work(ITEM, &Quiet).unwrap();
    |

For more information about this error, try `rustc --explain E0599`.
error: could not compile `athena-cli` (test "detach") due to 3 previous errors
```
- fails-without-5: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 5 (`cargo test -p athena-cli --bin athena help_names_the_time_limit`). Result: not run: only the first few distinct commands are run.
- fails-without-7: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 7 (`cargo test --locked`). Result: not run: only the first few distinct commands are run.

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
