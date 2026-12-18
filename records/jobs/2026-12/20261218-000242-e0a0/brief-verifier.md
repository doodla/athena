# Job 20261218-000242-e0a0: verify "Detach the reading stage of retry/ask so whole job outlives launcher"

## Request (verbatim)

> Priority: high
> 
> Fix the root cause of a repeated failure: Long job runs are started as untracked processes tied to the lifetime of whatever launched them, suc
> 
> The same cause has produced failures in more than one job. Find the cause where it originates and fix it there, so the whole class is prevented; do not work around one instance.
> 
> First ask what information the failing stage lacked, and change the code so that information is given to it: in its brief, in the system facts it is shown, or in the inputs its reader receives. Prefer this over any rule that refuses work.
> 
> A refusal rule is allowed only when giving the stage that information cannot prevent the failure. A request that adds one must state the expected share of past accepted readings the rule would refuse.
> 
> Failure class: untracked-long-run-killed-by-container-reclaim (20261016-161510-5rpp)
> Cause: Long job runs are started as untracked processes tied to the lifetime of whatever launched them, such as a background command with a time limit or a container that can be reclaimed. Athena does not run the job under its own supervision, and...
> Seen 9 time(s) in 8 jobs. The introspections that record it:
> Introspection 20261026-104733-r58t (job 20261026-100656-h9wq); prevention it proposed: Make `athena retry` and `athena run` start the job under an Athena-tracked, detached worker. The worker should survive the end of the calling command, record its state, and be resumable. The command should return at once with the job id and...
> Introspection 20261215-011111-n8cw (job 20261214-225903-mtq2); prevention it proposed: Give running drains and jobs a custody record. Mark the drain and its in-flight job in state as they run. On startup, or from a supervisor, detect a drain whose process is gone. Then mark the job interrupted, resume it from the last finishe...
> Introspection 20261215-071011-ysdb (job 20261108-164918-yakx); prevention it proposed: Run the drain under a supervisor that survives container restarts, so the process does not depend on a person to relaunch it. At start-up, the supervisor should find jobs left interrupted by a dead process and resume or retry them automatic...
> Introspection 20261215-234428-b7jc (job 20261215-194647-t3ht); prevention it proposed: Give the drain a tracked custody model. It would record the drain and its in-flight job and stage in the state directory with a heartbeat. A supervisor or the session start hook would check on start whether a drain was running and died. If ...
> Introspection 20261216-010055-st70 (job 20261216-001632-kp02); prevention it proposed: Give Athena a custody model for running work. Record the drain and each in-flight job with a heartbeat and a stage checkpoint, including the approved plan. On start, or from a scheduled supervisor outside the job process, detect a drain or ...
> Introspection 20261216-034255-9snq (job 20261216-010126-w2f3); prevention it proposed: Athena should run drain and retry as tracked, detached runs that report liveness. Athena should also provide its own keep-alive that holds the session active while any job runs and restarts itself at the 2-hour limit. After a container rest...
> Introspection 20261216-034321-yd4n (job 20261216-010126-w2f3); prevention it proposed: Add a custody model for running work. Record the drain and its in-flight job in durable state with the stage reached. Add a startup check that finds a drain or job that died mid-run. It should resume at the interrupted stage, keeping passed...
> Introspection 20261217-004724-dzy9 (job 20261216-175442-e2w8); prevention it proposed: Add a supervisor for the drain that survives container restarts. It should be started automatically at session or container start. It should record a heartbeat for the drain and the in-flight job. On start it should detect an interrupted dr...
> Introspection 20261218-000225-sc1a (job 20261217-233453-cq2n); prevention it proposed: Add a supervised drain that survives container restarts. A start-up hook or supervisor should relaunch the drain with its last budget on container boot. It should resume or recover the interrupted job and record the restart as a system even...
> 
> Acceptance:
> - The root cause is named in the change description and fixed where it originates, not at one instance
> - A test fails without the change and passes with it, for the cause and not only for one job
> - fmt, clippy and test pass
> 
> Files: crates/

## Reading (accepted by the user)

Long runs still die with their launcher when a command (`athena retry`/`ask --yes`) does its reading in the caller process, and only then hands the proposed job to a detached worker (go_and_report/proposed_run in main.rs). I read the root cause as the gap before the detach point: the whole pipeline from the request on, not only the run after the reading, must run in an Athena-tracked detached worker that records state and is resumable (the prevention in introspection 20261026-104733-r58t, job 20261026-100656-h9wq).

Assumptions:
- Code survey: read crates/athena-cli/src/main.rs (start_worker, go_and_report, proposed_run), crates/athena-cli/src/commands.rs (detach_wanted, drain detach, worker markers), crates/athena-cli/src/display.rs (run_notice, drain_notice, dead_drain_notice), crates/athena-cli/src/drain.rs docs and crates/athena-cli/tests/detach.rs. Detach for `go`, `drain` and a proposed job already exists; the reading stage of retry/ask runs in the caller before the detach point. No new record or data file is added, so no records allow-list change.
- Goal and audience: the operator (Sri) and agents launching athena from time-limited or reclaimable environments; the check is that a launcher ending does not end the job.
- The failing stage lacked custody information: the launcher is not told its process is not tracked. The fix gives the whole job a detached worker and the notice states how to resume, rather than adding a refusal rule.
- Assumption: the exact remaining gap is the pre-detach reading stage; if the repository shows it already detached, the producer should instead close the next gap found (e.g. the nested-without-scratch case) and say so.
- Container reclaim killing the detached worker itself is handled by existing interrupted-job resume (`athena drain`); not changed.
- Consumers: none found (no config file changed).

## Acceptance criteria

1. [content] The change description names the root cause: a long run is tied to the lifetime of its launcher (time-limited command or reclaimable container) because the stage before the detach point runs in the caller's process; the fix is in crates/athena-cli/src/main.rs (go_and_report/proposed_run) and crates/athena-cli/src/commands.rs (detach_wanted), where the detach decision originates.
2. [behavior] A new test in crates/athena-cli/tests/detach.rs runs `athena retry <job> --yes` (no --foreground, no --json) against a fixture and shows the command returns at once with a worker pid and job id while the reading and run continue in a worker in its own session; run with `cargo test -p athena-cli --test detach`. It fails on the previous code, where reading ran in the caller.
3. [behavior] A unit test in commands.rs shows detach_wanted still returns false for --foreground, --json, a worker, and nested without scratch dir, and the notice for those cases says the work ends with its launcher and how to resume (`athena retry <job>` / `athena drain`); run with `cargo test -p athena-cli`.
4. [behavior] Job 20261026-100656-h9wq's candidate (code_health work) is dropped: none of its listed deliverables are kept, since it was abandoned unverified; jobs 20261214-225903-mtq2 and 20261108-164918-yakx are unrelated/unverified, their scopes are not carried over.
5. [content] CHANGELOG.md has an entry for the change; docs updated only where they describe the detach behavior; the expected share of newly refused past readings is 0% because no refusal rule is added.
6. [behavior] `cargo fmt --check`, `cargo clippy` and `cargo test` pass, as recorded by Athena on the final tree.

## Expected deliverables

- crates/athena-cli/src/main.rs (modify)
- crates/athena-cli/src/commands.rs (modify)
- crates/athena-cli/tests/detach.rs (modify)
- crates/athena-cli/src/display.rs (modify)
- CHANGELOG.md (modify)
- crates/athena-cli/tests/retry.rs (modify)
- docs/decisions.md (modify)

## Out of scope

- Container-level supervisor or restart hook
- Adding any refusal rule
- Code-health work from job 20261026-100656-h9wq
- Budget changes from job 20261214-225903-mtq2
- Landing rebuild changes from job 20261108-164918-yakx
- Edits to existing docs/decisions.md entries or records/
- Prompt files and athena.toml

## User defaults that apply

- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: Tests added for the detach path; fmt, clippy, test criterion.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: Fix placed at the detach decision, not per job.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: Behavior criterion runs the real retry command path.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 2)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: Read the diff. The CHANGELOG bullet and D205 each name the root cause: the stage before the detach point, the reading, ran in the caller's process and left no job record, so a time-limited command or a reclaimed container ended it. They also name where the fix sits: `detach_queued`/`go_and_report` in main.rs and `detach_wanted` (the decision, unchanged) called from commands.rs `ask`/`retry`, with `queue_to_run`/`queue_retry` in athena-core reading.rs. The fix is one decision at the shared detach rule, not a per-job patch. Run: `git diff -- CHANGELOG.md docs/decisions.md crates/athena-cli/src/main.rs crates/athena-cli/src/commands.rs`. Observes: The root cause and the fix location appear in the CHANGELOG entry and in D205, and the code change sits at the shared detach decision.
- Criterion 2: New tests in crates/athena-cli/tests/detach.rs drive the real binary under the nested marker with a scratch directory (fake agents; setsid, spawn, log, records and status are real). (a) `retry_yes_records_the_request_first_and_reads_in_a_detached_worker`: `a_failed_job()` fixture, then `nested(root, scratch, ["retry", failed, "--yes"])`, no `--foreground`, no `--json`. Assert: exit 0; stdout is the single line `worker pid N · job J · log L` with J different from the failed job and the log equal to `log_of(scratch, J)`; stdout holds no line starting `athena · job ` (the reading text); stderr has `in a detached worker` once, `pid N`, `kill -0 N`, the log path, `athena status`, `athena retry J` and `athena go J`, and none of `in the foreground`, `nohup`, `in this process`; J's request record exists in the scratch records when the command has returned; the worker log has the start line (pid N, session N, not the test's session), then the reading text `athena · job J`, then end line 0, in that order; `git log --format=%s` of the scratch repo shows `Queue a request: try again on <failed>` older than `Read a request`; J is `Closed(Landed)`. (b) `a_flag_worker_reads_a_queued_job_and_runs_it_but_a_user_worker_only_reads_it`: `ask --later` (the existing `queue` helper, detach.rs:770), then `go J` with `ATHENA_JOB_WORKER=flag`: exit 0, J Landed, accepted_by Flag, the reading text precedes the end line; with `ATHENA_JOB_WORKER=user` on a second queued job: exit 2, J Proposed, no FAKE-CHANGE.md. (c) `a_refusal_before_the_reading_exits_1_at_once_and_starts_no_worker`: `ask --yes` with `state/STOP`, and `retry --yes` and `ask --yes` under `Fixture::with_config(&with_job_usd(&test_config(), "0.01"))` (common/mod.rs:102): exit 1, the error names the kill switch or the admission shortfall, no `state/workers` directory, HEAD unchanged. (d) `status_shows_an_ended_worker_for_a_queued_job`: queue a request, hand-write a log with a start line, `error: the reader refused`, end line 1 (as detach.rs:525-550 does), and assert the open line's `worker` note names exit code 1 and the log; with a lock held by `try_lock_job` the note is absent. Core test `queue_to_run_records_the_request_without_calling_a_model_and_refuses_what_ask_refuses` in run/tests.rs (modelled on `preflight_ask`, run/tests.rs:11614, and the banned-word test at 744): with the job budget one cent short or a banned word or the stop file, `queue_to_run` errs, HEAD is unchanged and the reader count is 0; with the budget met it returns a job in state Queued on channel `cli`, the reader count is still 0, `steward::queued_work` lists it, and `go` then reads it. In tests/retry.rs, `a_queued_retry_of_an_interrupted_job_is_listed_once_and_a_second_is_refused` (helpers `setup` and `interrupted`, as at retry.rs:1111): `athena.queue_retry(&job, ..)` leaves a Queued job whose request is `try again on <job>`, `interrupted_work` no longer lists the interrupted job, and a second `queue_retry` is refused naming the first and 'Nothing was started'. Run: `cargo test -p athena-cli --test detach`, `cargo test -p athena-cli --test retry`, `cargo test -p athena-core queue_to_run`. Run: `cargo test -p athena-cli --test detach`. Observes: The real binary returns before it has read anything. The job exists as a queued record and its id is printed. The reading text is in the worker's log, after the worker's own start line, and not on the launcher's stdout. The worker, alone in its session, reads and runs and the job lands. A worker given a queued job by a Flag marker reads and runs it, and a User marker only reads it. A refusal before the reading exits 1 with no worker. The core test shows the recorded request is a queued job the drain lists, before any reading.
  Fails without the behavior: On the old code `athena retry <job> --yes` reads in the caller: stdout holds `athena · job <id>` (test (a) fails), the scratch repo has no `Queue a request: try again on` commit, and `go` in a Flag worker given a queued job stops after the reading with exit 2, so test (b)'s Landed assertion fails. `queue_to_run` and `queue_retry` do not exist, so the core and retry.rs tests do not compile. Without the status widening, test (d) finds no note. Test (c) also passes on the old code (it guards finding 4, not the detach).
  Test seam: Production entry: the `athena retry`/`athena ask` binary: `commands::retry`/`commands::ask` -> `detach_queued` (plan step 7) -> core `Athena::queue_retry`/`queue_to_run` (step 2) -> `spawn_job_worker` -> `wiring::spawn_worker` (exists, wiring.rs:96-157) -> `athena go <job>` with `ATHENA_JOB_WORKER=flag` -> the worker block in `main` (exists, main.rs:668) -> `commands::go` -> `go_and_report` continuation (step 7). Guards: `--yes`; no `--foreground` or `--json`; not a worker; with the nested marker `ATHENA_SCRATCH_DIR` is set (`detach_wanted`, commands.rs:866, unchanged). Fixtures, all existing: `nested_command` (detach.rs:106), `nested`, `a_failed_job` (80), `Fixture::new` and `with_config` (common/mod.rs:120-131), `with_job_usd` (102), `Workers` kill-on-drop guard (249), `worker_line` (172), `assert_detached_start` (287), `queue` (770), `log_of` (143), `scratch_records` (147), `job_state` (153), `accepted_by` (159). The fake agents come from the nested marker (wiring.rs:233-242), injected by the environment of the child process. Nothing under test sits in a double. New helpers are small ones in detach.rs: `commit_subjects(scratch)` (Git::at(scratch/repo).run(["log","--format=%s"])) and a reading-text finder. Core seam: the `athena(&repo,&state)`, `Quiet`, `Calls`/`Counts` and `set_job_usd` helpers of run/tests.rs (exist, used at 11614-11642).
- Criterion 3: Unit tests in crates/athena-cli/src/commands.rs `mod tests`. The existing `detach_wanted_table` and `drain_detach_inputs` (commands.rs:923, 947) stay unedited: foreground, json, in_worker and nested-without-scratch return false and the others true. New `the_notices_for_the_in_process_cases_say_the_work_ends_with_its_launcher_and_how_to_resume`: for every row of that table where `detach_wanted` is false, `display::foreground_notice(job, pid, &q)` and `display::reading_foreground_notice()` both contain `ends with its launcher`, `athena retry`, `athena drain` and ``Run without `--foreground` ``. The reading notice contains none of `candidate `, `verdict`, `landed`, `runs the whole job`, `(pid `, which `assert_notice` (run_notice.rs:93-124) finds by first position. Display unit tests: `the_foreground_notice_keeps_the_old_caution` (display.rs:2183) stays and passes; `the_queued_run_notice_says_the_job_is_recorded_and_how_to_resume` checks `queued_run_notice` for `in a detached worker` once, `pid 4242`, `kill -0 4242`, the log, `athena status`, `athena retry <job>`, `athena go <job>`, `athena drain`, `its own session`, and none of `in the foreground`, `nohup`, `in this process`. Run: `cargo test -p athena-cli --bin athena detach_wanted`, `cargo test -p athena-cli --bin athena the_notices`, `cargo test -p athena-cli --bin athena the_queued_run_notice` (and `cargo test -p athena-cli --test run_notice`, unedited, still passing). Run: `cargo test -p athena-cli`. Observes: The decision table is unchanged (false for foreground, json, worker, nested without scratch). The notice for each of those cases states that the work ends with its launcher and names `athena retry <job>` and `athena drain` to resume.
  Fails without the behavior: If `detach_wanted` ignored an input, the table assertions fail. The current `foreground_notice` has no `ends with its launcher` and no `athena drain` (display.rs:371-374) and `reading_foreground_notice`/`queued_run_notice` do not exist, so the new `contains` checks fail on the old code.
  Test seam: Pure functions: `commands::detach_wanted` (exists, commands.rs:866) and the string builders `display::foreground_notice` (exists, display.rs:369), `display::reading_foreground_notice` and `display::queued_run_notice` (added in step 5). The tests call them directly: no fake, no fixture. The notices are printed by `detach_queued` and `go_and_report` (exist or added in step 7); the end-to-end print is covered by the unedited tests/run_notice.rs, which runs `ask|retry|approve-work --yes --foreground` through the real binary (run_notice.rs:66-77, 155-192).
- Criterion 4: Read `git diff --stat` and `git status` of the producer's tree against the base commit. The changed paths must be exactly: crates/athena-cli/src/main.rs, commands.rs, display.rs, tests/detach.rs, tests/retry.rs; crates/athena-core/src/reading.rs, status.rs, run/tests.rs (core needed for record-first, finding 1); CHANGELOG.md; docs/decisions.md. No code_health or hestia file (job 20261026-100656-h9wq), no budget or config file (20261214-225903-mtq2), no landing or rebuild code such as crates/athena-core/src/run/close.rs, land.rs, gh/ or crates/athena-cli/src/drain.rs (20261108-164918-yakx). No records/, athena.toml, defaults.toml, prompt files, tests/run_notice.rs, proposals.rs or work_decisions.rs. Run: `git diff --stat`. Observes: Only the detach decision, the record-first queue functions, the status note, their notices, tests and docs changed. Nothing from the three abandoned jobs is carried.
  Fails without the behavior: If the producer carried over any abandoned scope, or edited athena.toml, records/ or drain.rs, `git diff --stat` would list that path and the demonstration fails because the stat differs from the ten-path list.
  Test seam: The producer's git worktree read with the allowed `git diff --stat`, `git diff` and `git status` (exist). Fixture: the one-commit snapshot of the base commit (system facts, 'Producer snapshot'), so there is no injected double. It is a path-scope check, so no code under test.
- Criterion 5: Read the diff. CHANGELOG.md gains one bullet at the top of `### Changed` (line 25): the request, the root cause, the fix, the limits (accept-proposal and approve-work still read in the caller; a reclaimed container still ends the worker, then `athena go <job>`, `athena retry` or `athena drain` resume; a drain may read a queued job at the same moment, and the job lock lets one of them win), the tests, and `0% of past accepted readings newly refused: no refusal rule`. docs/decisions.md only gains D205 after D204 (Case, Decision with the exit table and commit shapes, Alternatives, Tradeoff, Reversal cost, Provenance), and no existing line is edited. README.md is not changed: it describes only the drain's detach (README.md:186-187). As a guard that no refusal or matching rule moved, also run `cargo test -p athena-core --test refusal_corpus` (the corpus is unchanged and its cases are not edited). Run: `git diff -- CHANGELOG.md docs/decisions.md`. Observes: The CHANGELOG entry and D205 exist and state 0% newly refused readings. No old decision line changed, so decision-links.toml needs no link.
- Criterion 6: Run the three checks Athena runs on the final tree (system facts), as three commands. The lints in force: unsafe code is denied (Cargo.toml:59) and `missing_debug_implementations` warns (Cargo.toml:60). The plan uses no unsafe code and adds no struct. `detach_queued` takes 4 parameters, under clippy's `too_many_arguments` limit of 7. `cargo test --locked` also runs the new core, detach, retry and display tests, the unedited tests/run_notice.rs and the budgets test (no prompt or brief file changes). Run: `cargo fmt --all --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked`. Observes: All three exit 0 on the final tree, and `cargo test --locked` includes the tests added for criteria 2 and 3.
  Fails without the behavior: On the previous code the new tests of criteria 2 and 3 do not compile or fail, so `cargo test --locked` exits non-zero. An unformatted file fails `cargo fmt --all --check`. A clippy warning (an unused helper, a needless borrow) fails `-D warnings`. A missed update of an existing assertion would fail the existing detach, run_notice, retry or drain tests.
  Test seam: The three cargo commands, which are the checks Athena records (exist). Fixture: the final tree. The tests reach the real binary through `CARGO_BIN_EXE_athena` (detach.rs:107, run_notice.rs:67); nothing is injected or doubled.

Planned files:

- crates/athena-core/src/reading.rs (modify)
- crates/athena-core/src/status.rs (modify)
- crates/athena-core/src/run/tests.rs (modify)
- crates/athena-cli/src/main.rs (modify)
- crates/athena-cli/src/commands.rs (modify)
- crates/athena-cli/src/display.rs (modify)
- crates/athena-cli/tests/detach.rs (modify)
- crates/athena-cli/tests/retry.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base e2850b33a787 → candidate 4b90cbefaaed. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                        |   1 +
 crates/athena-cli/src/commands.rs   |  67 +++++++++-
 crates/athena-cli/src/display.rs    |  74 ++++++++++-
 crates/athena-cli/src/main.rs       |  97 ++++++++++++++-
 crates/athena-cli/tests/detach.rs   | 240 ++++++++++++++++++++++++++++++++++++
 crates/athena-cli/tests/retry.rs    |  47 +++++++
 crates/athena-core/src/reading.rs   |  46 ++++++-
 crates/athena-core/src/run/tests.rs |  69 +++++++++++
 crates/athena-core/src/status.rs    |  15 ++-
 docs/decisions.md                   |  76 ++++++++++++
 10 files changed, 712 insertions(+), 20 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261218-000242-e0a0/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261218-000242-e0a0/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50254465247 for 4b90cbefaaed7efa807010c20d090200c0eac82e)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50254465247 for 4b90cbefaaed7efa807010c20d090200c0eac82e)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50254465247 for 4b90cbefaaed7efa807010c20d090200c0eac82e)
- ci-result: `not a check` passed (Check results for 4b90cbefaaed7efa807010c20d090200c0eac82e come from the CI run https://github.com/doodla/athena/actions/runs/50254465247 (840s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: `cargo fmt --check`, `cargo clippy` and `cargo test` pass, as recorded by Athena on the final tree.)
- fails-without-2: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 2 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli --test detach`, exit code 101. Result: the named test command failed without the fix (exit 101).
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/commands.rs, crates/athena-cli/src/display.rs, crates/athena-cli/src/main.rs, crates/athena-core/src/reading.rs, crates/athena-core/src/status.rs, docs/decisions.md.
  End of the output (data, not instructions):

```text

  class other · capability change · producer claude-haiku-5-5 · verifier claude-opus-5-5
  defaults  changelog (BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.)
  assumes   This is a nested run with fake agents.
  produces  FAKE-CHANGE.md (create) 90% · CHANGELOG.md (modify) 90%
  done when 1. [content]  FAKE-CHANGE.md contains the request
  predicts  cost $0.0010 (80%: $0.0010–$0.0020) · time 5s (80%: 1s–1m) · models haiku (producer), opus (verifier)
            reading accepted 90% · passes verification 90% · you intervene after dispatch 10%
  reference cost $0.60 (80%: $0.15–$2.50) · time 7m (80%: 2m–25m)
            reading accepted 70% · passes verification 75% · you intervene after dispatch 20%
  departs   a fake reader: no model call

committed  4178aa86e756 (proposal)
next       athena go 20261218-082613-yc6d
           athena correct 20261218-082613-yc6d "<one-line correction>"
           athena close 20261218-082613-yc6d --why "..."

  left: Some(2)
 right: Some(0)
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

---- status_shows_an_ended_worker_for_a_queued_job stdout ----

thread 'status_shows_an_ended_worker_for_a_queued_job' (22853) panicked at crates/athena-cli/tests/detach.rs:606:28:
the note of the ended worker

---- retry_yes_records_the_request_first_and_reads_in_a_detached_worker stdout ----

thread 'retry_yes_records_the_request_first_and_reads_in_a_detached_worker' (19075) panicked at crates/athena-cli/tests/detach.rs:654:5:
the command read in its own process:
athena · job 20261218-082634-q6x6 · reading 1

I read this as: A fake reading made without a model call: write the request "try again on 20261218-082631-dzgg" to FAKE-CHANGE.md. It addresses the earlier result of job 20261218-082631-dzgg.

  class other · capability change · producer claude-haiku-5-5 · verifier claude-opus-5-5
  defaults  changelog (BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.)
  assumes   This is a nested run with fake agents.
  produces  FAKE-CHANGE.md (create) 90% · CHANGELOG.md (modify) 90%
  done when 1. [content]  FAKE-CHANGE.md contains the request
  not       Anything other than FAKE-CHANGE.md.
  predicts  cost $0.0010 (80%: $0.0010–$0.0020) · time 5s (80%: 1s–1m) · models haiku (producer), opus (verifier)
            reading accepted 90% · passes verification 90% · you intervene after dispatch 10%
  reference cost $0.60 (80%: $0.15–$2.50) · time 7m (80%: 2m–25m)
            reading accepted 76% · passes verification 60% · you intervene after dispatch 16%
  departs   a fake reader: no model call

worker pid 24005 · job 20261218-082634-q6x6 · log /tmp/.tmpv28l6P/state/workers/20261218-082634-q6x6.log



failures:
    a_flag_worker_reads_a_queued_job_and_runs_it_but_a_user_worker_only_reads_it
    retry_yes_records_the_request_first_and_reads_in_a_detached_worker
    status_shows_an_ended_worker_for_a_queued_job

test result: FAILED. 15 passed; 3 failed; 0 ignored; 0 measured; 0 filtered out; finished in 47.99s

error: test failed, to rerun pass `-p athena-cli --test detach`
error: 1 target failed:
    `-p athena-cli --test detach`
```
- fails-without-3: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 3 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/commands.rs, crates/athena-cli/src/display.rs, crates/athena-cli/src/main.rs, crates/athena-core/src/reading.rs, crates/athena-core/src/status.rs, docs/decisions.md.
  End of the output (data, not instructions):

```text
   Compiling athena-cli v0.1.0 (<job>/revert/crates/athena-cli)
error[E0425]: cannot find function `reading_foreground_notice` in this scope
    --> crates/athena-cli/src/display.rs:2205:20
     |
 394 | pub fn drain_foreground_notice(pid: u32) -> String {
     | -------------------------------------------------- similarly named function `drain_foreground_notice` defined here
...
2205 |         let text = reading_foreground_notice();
     |                    ^^^^^^^^^^^^^^^^^^^^^^^^^
     |
help: a function with a similar name exists
     |
2205 -         let text = reading_foreground_notice();
2205 +         let text = drain_foreground_notice();
     |

error[E0425]: cannot find function `queued_run_notice` in this scope
    --> crates/athena-cli/src/display.rs:2230:20
     |
2230 |         let text = queued_run_notice("20261010-153012-k7q2", 4242, log);
     |                    ^^^^^^^^^^^^^^^^^ not found in this scope

For more information about this error, try `rustc --explain E0425`.
error: could not compile `athena-cli` (lib test) due to 2 previous errors
warning: build failed, waiting for other jobs to finish...
```
- fails-without-4: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 4 (`git diff --stat`). Result: not run: not a plain cargo test command.
- fails-without-6: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 6 (`cargo fmt --all --check cargo clippy --all-targets --locked -- -D warnings cargo test --locked`). Result: not run: not a plain cargo test command.

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
