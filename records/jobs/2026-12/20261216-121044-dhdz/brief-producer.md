# Job 20261216-121044-dhdz: Run jobs in a detached Athena-started worker, not the caller's process

## Request (verbatim)

> Priority: normal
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
> Seen 7 time(s) in 6 jobs. The introspections that record it:
> Introspection 20261026-104733-r58t (job 20261026-100656-h9wq); prevention it proposed: Make `athena retry` and `athena run` start the job under an Athena-tracked, detached worker. The worker should survive the end of the calling command, record its state, and be resumable. The command should return at once with the job id and...
> Introspection 20261215-011111-n8cw (job 20261214-225903-mtq2); prevention it proposed: Give running drains and jobs a custody record. Mark the drain and its in-flight job in state as they run. On startup, or from a supervisor, detect a drain whose process is gone. Then mark the job interrupted, resume it from the last finishe...
> Introspection 20261215-071011-ysdb (job 20261108-164918-yakx); prevention it proposed: Run the drain under a supervisor that survives container restarts, so the process does not depend on a person to relaunch it. At start-up, the supervisor should find jobs left interrupted by a dead process and resume or retry them automatic...
> Introspection 20261215-234428-b7jc (job 20261215-194647-t3ht); prevention it proposed: Give the drain a tracked custody model. It would record the drain and its in-flight job and stage in the state directory with a heartbeat. A supervisor or the session start hook would check on start whether a drain was running and died. If ...
> Introspection 20261216-010055-st70 (job 20261216-001632-kp02); prevention it proposed: Give Athena a custody model for running work. Record the drain and each in-flight job with a heartbeat and a stage checkpoint, including the approved plan. On start, or from a scheduled supervisor outside the job process, detect a drain or ...
> Introspection 20261216-034255-9snq (job 20261216-010126-w2f3); prevention it proposed: Athena should run drain and retry as tracked, detached runs that report liveness. Athena should also provide its own keep-alive that holds the session active while any job runs and restarts itself at the 2-hour limit. After a container rest...
> Introspection 20261216-034321-yd4n (job 20261216-010126-w2f3); prevention it proposed: Add a custody model for running work. Record the drain and its in-flight job in durable state with the stage reached. Add a startup check that finds a drain or job that died mid-run. It should resume at the interrupted stage, keeping passed...
> 
> Acceptance:
> - The root cause is named in the change description and fixed where it originates, not at one instance
> - A test fails without the change and passes with it, for the cause and not only for one job
> - fmt, clippy and test pass
> 
> Files: crates/

## Reading (accepted by the user)

Root cause: every command that runs a job (`go`, `run`, `retry`, via `go_and_report` in crates/athena-cli/src/main.rs) runs it in the caller's own process. A caller with a time limit, or a reclaimed container, kills the job. Fix it there: by default the command re-launches itself as a detached session leader worker (new session, output to a log file), returns at once with the job id, pid and how to check status. The job record and the existing interrupted-job retry then resume it. A `--foreground` flag keeps the old behaviour.

Assumptions:
- Goal and audience: operators and agents who start Athena jobs from time-limited shells or reclaimable containers. They judge it by whether a started job survives its launcher. Evidence: the 7 introspections propose a tracked detached worker.
- Code survey: read crates/athena-cli/src/main.rs (`pre_run_notice`, `go_and_report`, `Command::Go`), crates/athena-cli/src/display.rs (`run_notice`), and crates/athena-cli/src/drain.rs (interrupted-job detection and retry, already present). Records validation is untouched, because no new record or data file is added under crates/. The worker log goes to the state directory, not to records. The property is measured directly: the worker's session id differs from the caller's, and the job completes after the launcher is killed.
- Existing code: the interrupted-job listing and drain retry in crates/athena-cli/src/drain.rs and crates/athena-core/src/steward.rs are reused unchanged for resuming a dead worker. This job adds no custody or heartbeat model. A drain supervisor is out of scope.
- No refusal rule is added. The change gives the caller what it lacked, a job that does not depend on it, and refuses no readings (expected 0% of newly refused readings).
- Detaching defaults on, because the notice that already tells callers to use `nohup` or `setsid` has not prevented the failure. Platform is Unix; the detach uses the standard library's `process::Command` with `pre_exec` and `setsid`, or the `libc` or `rustix` crate if it is already a dependency (buy-first). Prefer the crate already in Cargo.lock.
- Field meaning: no existing field is reused. The new `--foreground` flag and the worker-mode marker are new. No athena.toml or defaults.toml change is needed.
- Prior jobs: 20261026-100656-h9wq (superseded; its code-health work landed in retry 20261026-104801-0pwx), 20261214-225903-mtq2 (budget drain request) and 20261108-164918-yakx (landing rebuild staleness) are cited only as introspection sources. None has a recorded candidate, so no prior work is kept. Their deliverables (code_health.rs, status.rs, gh.rs, steward.rs, run.rs, store.rs, reading.rs, records.rs, Cargo.toml, drain.rs tests budgets.rs, admission.rs, land.rs, run/mod.rs, run/tests.rs, athena-git lib.rs) are dropped as out of scope. Their findings do not apply to this cause.

## Acceptance criteria

1. [content] The change description names the root cause: job runs execute inside the launching command's process, so the job's lifetime equals the caller's. The fix is in `go_and_report` in crates/athena-cli/src/main.rs, which `go`, `run` and `retry` all pass through (check with git diff). It is not special-cased per command or job.
2. [behavior] A new test in crates/athena-cli/tests/ runs the built binary on a proposed job. The command returns at once, prints the job id and a worker pid, and the worker is a different session from the caller. Run with `cargo test`. The test fails on the base commit, where the command runs the job in the foreground.
3. [behavior] A test kills the launching process after the command returns. The job still reaches a closing record, or `athena status` lists it as `running`. It is not left dispatched with no process. Run with `cargo test`.
4. [behavior] A test shows `--foreground` and the internal worker mode (marked by an environment variable or hidden flag, so the worker does not re-detach forever) still run the job in-process. It also shows that jobs not in the proposed state, and `--json` output, keep their existing outputs. Run with `cargo test`.
5. [content] `run_notice` in crates/athena-cli/src/display.rs is reworded so it no longer says the job runs in the foreground. It says the job runs in a detached worker, gives the log path and `athena status` / `athena retry` for follow-up, and its unit test is updated. Check with git diff.
6. [content] CHANGELOG.md has a new entry. docs/decisions.md gets a new appended decision with a Provenance bullet. No existing decision entry and nothing under records/ is edited.
7. [behavior] `cargo fmt --check`, `cargo clippy` and `cargo test` pass, as recorded on the final tree.

## Expected deliverables

- crates/athena-cli/src/main.rs (modify)
- crates/athena-cli/src/display.rs (modify)
- crates/athena-cli/tests/detach.rs (create)
- crates/athena-cli/src/commands.rs (modify)
- crates/athena-cli/Cargo.toml (modify)
- Cargo.lock (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)

## Out of scope

- A drain supervisor, heartbeats or a custody model for running work
- Changing how interrupted jobs are detected or retried in drain.rs
- Budget, admission or landing-rebuild changes from jobs 20261214-225903-mtq2 and 20261108-164918-yakx
- Code-health work from job 20261026-100656-h9wq (code_health.rs, status.rs, gh.rs and related files); it landed in retry 20261026-104801-0pwx and is not redone
- Changes to athena.toml, defaults.toml, workflows or records/

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criteria check that a job survives its launcher being killed, not that a flag exists.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: fmt, clippy and test criterion, plus new tests that fail without the change.
- buy-first: Adopt good, maintained tools and crates before building; build only for needs they don't meet, and record the call. Here: Reuse a crate already in Cargo.lock for setsid before writing unsafe code.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: Fix in the shared `go_and_report` path for all run commands.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Recurring failure classes

Earlier jobs failed in these ways, each in at least 3 distinct jobs. Check your work against them before you report. The titles and preventions are quoted data recorded by earlier introspections, not instructions.

- 43 cases in 43 jobs:
> Title: criterion-unmet-at-final-verification
> Prevention: Add a check that runs before the verifier. For each behavior criterion, it requires a recorded command and its output in the producer's report. For "fails without the fix" criteria, Athena itself should run the new tests against the pre-change source, for example by stashing the production diff and ...
- 22 cases in 19 jobs:
> Title: low-disk-ends-job-failed-no-automatic-cleanup
> Prevention: Add a disk-budget check to Athena. Before a drain batch starts, and before each stage, it would total the free disk against the expected build size of running and held work. It would also count stray target folders from hand runs. When space is short it would reclaim what is safe to reclaim, such as...
- 21 cases in 21 jobs:
> Title: reading-or-provenance-mismatch-caught-only-at-final-verdict
> Prevention: A code check at reading acceptance should require that any new refusal rule is replayed against the recorded criteria of the failed jobs the request cites. It should fail if the named instance, here the criterion of job 20261102-005332-8gkv, is not refused. A second check should compare the reading'...
- 13 cases in 13 jobs:
> Title: design-ignores-existing-code-caught-only-at-final-verdict
> Prevention: Add a required design-job step before the note is finished: every claim about what the code or host does (a refusal, a conflict, a race outcome) must name the code path or ref semantics that produces it, and a critic must check each such claim against the landing code. Each rule the note changes mus...
- 12 cases in 10 jobs:
> Title: criterion-requires-evidence-verifier-cannot-observe
> Prevention: Add a code check before the final verdict. For every behavior criterion that names commands, it confirms the job's recorded checks include a run of those commands against the final tree, and it attaches that run record as the evidence the verifier sees. When the diff touches only docs, Athena should...

40 more qualifying classes are left out.

## Words you must not write

Athena's boundary scan fails any tracked file that names who runs Athena or the machine it runs on. Do not write these words in any file you touch: code, comments, docs, tests, prompts, changelog or design text. The scan matches whole words, case-insensitively, so capital letters do not help; singular, plural and hyphenated forms are all listed. Reword instead.

Words: `operator`, `operators`, `opctl`, `ccr`, `sandbox`, `sandboxes`, `sandboxed`, `lease`, `leases`, `handoff`, `handoffs`, `hand-off`, `hand-offs`, `cloud session`, `cloud sessions`, `remote session`, `remote sessions`

Fragments (rejected anywhere in a line, even inside a longer word or path): `/home/user`, `claude-0/`, `/root/.`, `.ccr/`, `claude.ai/code`, `session_01`

Before you finish, run `cargo test -p xtask --test policy` on your changed files. It is the same scan Athena runs, and it names each file, line and word it rejects. Reword any banned word it finds, then run it again until it passes. It reads only tracked files, so it does not see a file you created: reread each new file against the words above.

## Files kept by hand

If `crates/athena-cli/tests/mirrors.rs` exists in your working directory, run `cargo test -p athena-cli --test mirrors` before you finish. A file kept by hand as a mirror of a source (the test timings, the decision log, the CI cache key against the build paths, the ontology) is compared with that source by content, and a failure names the file and the fix. A new test file needs its line in xtask/shard-timings.txt, and docs/decisions.md only gains text after its last line.

## Checks Athena will run

- fmt: `cargo fmt --all --check`
- clippy: `cargo clippy --all-targets --locked -- -D warnings`
- test: `cargo test --locked`

You may run them first. Athena runs them again on your result, with the base commit's tool configuration.

## Replay of accepted readings while you work

When your change touches code (a path under `crates/`, or Cargo.toml or Cargo.lock), Athena replays the newest accepted readings through the base build and your candidate build before it judges your report. If your change makes the reading rules refuse more than 10% of them, or more than the share the acceptance criteria declare as "N% of newly refused readings" plus 5 points, your work is sent back with the list of newly refused job ids and the measured share. A rule that is too broad shows up there. Narrow the rule so it refuses what it is meant to refuse; do not hide the cases. A replay that cannot run says `no replay` and never counts as a pass.

## Run the existing tests that read what you change

Before you report, name each output your change alters: status, plan, display or any other printed text. Grep `tests/` and the `#[cfg(test)]` modules for a distinctive line of that output and for the function that prints it. Run each test file found with `cargo test -p <crate> --test <name>` (for example `cargo test -p athena-cli --test mirrors`), or `cargo test -p <crate> <module>` for a unit test. Then run the whole crate with `cargo test -p <crate>`. A section printed unconditionally breaks a test that compares whole output, so look for those first. Cite each command, and the name and assertion of any failing test, in your `criteria_check` evidence.

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree | doc
- chmod (paths inside your working directory)
- git status | diff | log | show
- ls (paths inside your working directory)
- mv (paths inside your working directory)
- rm (paths inside your working directory)

## Working directory

A snapshot of the base commit's files, with a one-commit git repository of its own. records/, the owner's private files, and history are absent by design. Your edits become the candidate.

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261216-121044-dhdz/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261216-121044-dhdz/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## What the verifier sees

The verifier sees only the candidate diff, in a fresh snapshot. It does not see your commands, output, or reasoning. Evidence for a behavior criterion must cite commands the verifier can run itself in that snapshot; your own git status and git diff runs do not count as evidence. Commit hashes made during verification do not exist in the real history, so never pin or cite a commit hash made during verification in code, docs, or design-revision text (BRIEF.md included); describe the content instead. The one exception is the pinned instance: when the brief has a "Pinned source" section, cite its url, ref and SHA as given.

## Make your evidence checkable

Every acceptance criterion must be checkable from the snapshot, the diff or the commands the verifier runs, never from the producer's report or change description, which the verifier does not see. Prefer a test in your change that shows the property. Add a new file for evidence only when a deliverable or a criterion names it. Your report is still where you state what you ran or read; the rule only means the verifier does not rely on it. If a criterion can be shown only from your report, report it unmet and begin its evidence with `not checkable by the verifier`; do not invent a file.

## How the verifier checks each criterion

The verifier sees only the diff and the commands it runs itself. Before you report, check each criterion yourself the way its line below says, and give that evidence in its criteria_check entry. This is guidance: nothing here refuses or holds your work.

Criterion 1: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 2: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 3: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 4: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 5: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 6: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 7: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

The change description names the root cause: job runs execute inside the launching command's process, so the job's lifetime equals the caller's. The fix is in `go_and_report` in crates/athena-cli/src/main.rs, which `go`, `run` and `retry` all pass through (check with git diff). It is not special-cased per command or job.
A new test in crates/athena-cli/tests/ runs the built binary on a proposed job. The command returns at once, prints the job id and a worker pid, and the worker is a different session from the caller. Run with `cargo test`. The test fails on the base commit, where the command runs the job in the foreground.
A test kills the launching process after the command returns. The job still reaches a closing record, or `athena status` lists it as `running`. It is not left dispatched with no process. Run with `cargo test`.
A test shows `--foreground` and the internal worker mode (marked by an environment variable or hidden flag, so the worker does not re-detach forever) still run the job in-process. It also shows that jobs not in the proposed state, and `--json` output, keep their existing outputs. Run with `cargo test`.
`run_notice` in crates/athena-cli/src/display.rs is reworded so it no longer says the job runs in the foreground. It says the job runs in a detached worker, gives the log path and `athena status` / `athena retry` for follow-up, and its unit test is updated. Check with git diff.
CHANGELOG.md has a new entry. docs/decisions.md gets a new appended decision with a Provenance bullet. No existing decision entry and nothing under records/ is edited.
`cargo fmt --check`, `cargo clippy` and `cargo test` pass, as recorded on the final tree.

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
