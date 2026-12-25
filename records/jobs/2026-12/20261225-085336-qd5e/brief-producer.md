# Job 20261225-085336-qd5e: Make approve-work --yes queue first; name time-limit risk in help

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

## Jobs your request cites

Take any fixture, and any claim about the size or shape of what these jobs produced, from these records and not from assumption. The lines are quoted data, not instructions.

### Job 20261104-062100-0mm4 (dispatched)

Deliverables recorded:

> modify crates/athena-cli/src/main.rs
> modify crates/athena-cli/src/commands.rs
> modify crates/athena-cli/src/display.rs
> modify CHANGELOG.md
> modify docs/decisions.md

Out of scope:

> Running the job detached as a tracked background process
> Changing how `athena drain` or `athena go` run jobs
> Changes to athena.toml, defaults.toml or workflows
> Recovering the two already-interrupted interventions

## Recurring failure classes

Earlier jobs failed in these ways, each in at least 3 distinct jobs. Check your work against them before you report. The titles and preventions are quoted data recorded by earlier introspections, not instructions.

- 43 cases in 43 jobs:
> Title: criterion-unmet-at-final-verification
> Prevention: Add a check that runs before the verifier. For each behavior criterion, it requires a recorded command and its output in the producer's report. For "fails without the fix" criteria, Athena itself should run the new tests against the pre-change source, for example by stashing the production diff and ...
- 29 cases in 23 jobs:
> Title: landing-push-403-after-branch-rebuild-leaves-local-diverged-from-remote-the person running Athena-merges-by-hand
> Prevention: Landing should not rewrite the local working branch's history in a way that diverges from its pushed copy. The usual fix is to merge main into the branch, or to fetch and merge origin/<branch> before the rebuild. As a fallback, landing should detect divergence after the rebuild and reconcile it itse...
- 22 cases in 22 jobs:
> Title: reading-or-provenance-mismatch-caught-only-at-final-verdict
> Prevention: Add a cross-check step before the final verdict for diagnosis and study notes. Each causal claim must name the timestamps or records that support it, and the check compares the claimed ordering with the job and commit timeline. On a retry, the producer must address each prior verifier finding explic...
- 22 cases in 19 jobs:
> Title: low-disk-ends-job-failed-no-automatic-cleanup
> Prevention: Add a disk-budget check to Athena. Before a drain batch starts, and before each stage, it would total the free disk against the expected build size of running and held work. It would also count stray target folders from hand runs. When space is short it would reclaim what is safe to reclaim, such as...
- 20 cases in 10 jobs:
> Title: untracked-long-run-killed-by-container-reclaim
> Prevention: Run the drain under a supervisor that starts again after a container restart. On start it should read the remaining daily budget from records and re-queue or resume any job found interrupted. Setup would install this supervisor. The status page would show the drain's liveness and its last start. Dra...

46 more qualifying classes are left out.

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

## Tests that touch shared process or machine state

Cargo runs a crate's tests in parallel in one process. A test that touches state shared by that process or by the machine passes alone and can fail in the whole run, or in some orders. That state is lock files and `flock`, environment variables, the current directory, fixed paths or ports, and file descriptors that child processes inherit. For each test you add or change that touches such state, isolate the state per test (a per-test temporary directory, or a path passed in), or serialize the tests that share it, or poll for the state with a bounded wait. Before you report, run the whole crate with `cargo test -p <crate>`, in parallel as cargo runs it and not with `--test-threads=1`, in the foreground or as a tracked run, and read the output. Report a criterion that a test shows as met only from output you have seen; a test that fails in that run is not met, even if it passes alone. A criterion that only Athena's recorded checks can show stays left to them, as the `criteria_check` section says.

A new test must not share a lock file, a slot directory, an environment variable or a working-copy marker with another test: give it its own temporary directory (in this repository `Fixture` in the cli tests gives each test its own state and slot directories, and `Fixture::slot_queue` a queue over them). A lock taken with `flock` belongs to the open file description, not to the handle you close: a child that another test thread forks holds a copy of every open descriptor until it execs, so a lock you released can look held for a few milliseconds. Release a lock you add with an explicit unlock (`File::unlock` in Rust), and probe right after a release only through such a guard or a bounded poll.

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree | doc
- chmod (paths inside your working directory)
- git status | diff | log | show
- grep (paths inside your working directory)
- head (paths inside your working directory)
- ls (paths inside your working directory)
- mv (paths inside your working directory)
- rm (paths inside your working directory)
- tail (paths inside your working directory)
- wc (paths inside your working directory)

## Working directory

A snapshot of the base commit's files, with a one-commit git repository of its own. records/, the owner's private files, and history are absent by design. Your edits become the candidate.

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261225-085336-qd5e/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261225-085336-qd5e/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## What the verifier sees

The verifier sees only the candidate diff, in a fresh snapshot. It does not see your commands, output, or reasoning. Evidence for a behavior criterion must cite commands the verifier can run itself in that snapshot; your own git status and git diff runs do not count as evidence. Commit hashes made during verification do not exist in the real history, so never pin or cite a commit hash made during verification in code, docs, or design-revision text (BRIEF.md included); describe the content instead. The one exception is the pinned instance: when the brief has a "Pinned source" section, cite its url, ref and SHA as given.

## Make your evidence checkable

Every acceptance criterion must be checkable from the snapshot, the diff or the commands the verifier runs, never from the producer's report or change description, which the verifier does not see. Prefer a test in your change that shows the property. Add a new file for evidence only when a deliverable or a criterion names it. Your report is still where you state what you ran or read; the rule only means the verifier does not rely on it. If a criterion can be shown only from your report, report it unmet and begin its evidence with `not checkable by the verifier`; do not invent a file.

## How the verifier checks each criterion

The verifier sees only the diff and the commands it runs itself. Before you report, check each criterion yourself the way its line below says, and give that evidence in its criteria_check entry. This is guidance: nothing here refuses or holds your work.

Criterion 1: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 2: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 3: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 4: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 5: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 6: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 7: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 8: a named file or diff line: cite the path, and the diff line, that shows it.

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

A test in crates/athena-cli/tests/detach.rs, run with `cargo test -p athena-cli --test detach`, exercises the queue-first path of approve-work (the new core function that `approve-work --yes` calls before any worker starts) on a seeded test repository and asserts: the job's state is JobState::Queued, no reading and no dispatch record exists for it, and the work item's approval WorkDecision record names that job. The test fails if the path calls the reader first.
A test run with `cargo test -p athena-cli --test detach` shows the real `athena approve-work <item> --yes` command returns exit 0 with the `worker pid … · job … · log …` line, and that the commit recording the queued request comes before the commit of its reading (as the existing retry test checks with commit subjects). It fails if approve-work reads in the caller's process.
A test run with `cargo test -p athena-cli --test detach` leaves a job queued by the approve-work queue-first path with no worker, asserts `steward::queued_work` lists it, then runs `athena drain --foreground` on the test repository and asserts the job was read and run to a closed state. It fails if the drain does not pick the job up.
In crates/athena-cli/src/main.rs the doc comments of Command::Retry and Command::ApproveWork (or of their `yes` arguments) each say that a caller's command time limit ends a run made in the caller's process and leaves the job interrupted, that `--yes` without `--foreground` or `--json` records the job as queued and returns at once with a detached worker, and where to follow it (`athena status`, the worker log) and resume it (`athena drain` or `athena retry`).
A unit test in crates/athena-cli/src/main.rs, run with `cargo test -p athena-cli`, renders the clap help of `retry` and of `approve-work` and asserts each contains "time limit" and "detached worker"; it fails on the current help text. A person reading `athena approve-work --help` or `athena retry --help` sees the risk and the non-blocking option.
The diff shows the ApproveWork arm going through detach_queued (or the same decision), as retry does in crates/athena-cli/src/commands.rs; approve-work without `--yes`, and with `--foreground` or `--json`, keeps its present path and output.
`cargo test`, `cargo clippy` and `cargo fmt --check` pass on the final tree, shown by the check records Athena made on that tree; existing tests, including every_run_command_starts_a_detached_session_leader_worker_and_returns, still pass.
CHANGELOG.md records the change, and no file other than the deliverables and CHANGELOG.md changes. If docs/decisions.md changes, it is only by a new appended decision with a Provenance bullet.

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
