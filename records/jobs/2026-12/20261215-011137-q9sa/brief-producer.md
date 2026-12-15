# Job 20261215-011137-q9sa: Run accepted jobs under a detached, tracked worker that survives callers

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
> Seen 2 time(s) in 2 jobs. The introspections that record it:
> Introspection 20261026-104733-r58t (job 20261026-100656-h9wq); prevention it proposed: Make `athena retry` and `athena run` start the job under an Athena-tracked, detached worker. The worker should survive the end of the calling command, record its state, and be resumable. The command should return at once with the job id and...
> Introspection 20261215-011111-n8cw (job 20261214-225903-mtq2); prevention it proposed: Give running drains and jobs a custody record. Mark the drain and its in-flight job in state as they run. On startup, or from a supervisor, detect a drain whose process is gone. Then mark the job interrupted, resume it from the last finishe...
> 
> Acceptance:
> - The root cause is named in the change description and fixed where it originates, not at one instance
> - A test fails without the change and passes with it, for the cause and not only for one job
> - fmt, clippy and test pass
> 
> Files: crates/

## Reading (accepted by the user)

Root cause: `athena ask --yes`, `athena retry --yes` and `athena go` run a long job inside the calling process (`go_and_report` in crates/athena-cli/src/main.rs), so a command time limit or a reclaimed container kills it with no custody. Fix it at that entry point: these commands start the job through the existing `wiring::spawn_detached` as a worker registered in the process registry, and return at once with the job id and log path. The drain's existing interrupted-job pickup then resumes it if the worker dies. Prior jobs 20261026-100656-h9wq and 20261214-225903-mtq2 are addressed in the assumptions.

Assumptions:
- Goal and audience: the operator, or an agent, who starts a job with `athena ask --yes` or `athena retry --yes` from a time-limited command or a reclaimable container, and the verifier who runs the tests. They want the job to survive the caller and, if its worker dies, to be resumed.
- Root cause: the job runs inside the launching process, so it lives only as long as that process. Athena starts no supervised worker of its own. Both introspections (20261026-104733-r58t, 20261215-011111-n8cw) ask for a detached, tracked worker with resume. The interrupted-job pickup already exists in drain.rs (steward::interrupted_work), so the missing piece is the start path.
- Code survey: I read crates/athena-cli/src/main.rs (`show_proposal` and `go_and_report` run the job in-process; `run` dispatches Command::Retry to commands::retry), crates/athena-cli/src/commands.rs (`retry`, `ask`), crates/athena-cli/src/wiring.rs (`spawn_detached` starts a detached process group; `installed_binary`), and crates/athena-cli/src/drain.rs (Lifecycle::spawn reuses spawn_detached; the module doc says interrupted jobs are retried and the in-flight table is only noted). The drain runs a worker through `Steps::run` and `registry().reap()`. I did not find a records change: no new record or data file is added, so check_record_file and AnyRecord are not touched. The property is measured directly: after the command returns, a process separate from the caller is running the job and the registry holds it.
- Existing code: the change reuses crates/athena-cli/src/wiring.rs `spawn_detached` and `installed_binary`, crates/athena-core/src/steward.rs `interrupted_work`, and the process registry via `state.registry()`. It adds no second supervisor.
- Design choice: a detached start becomes the default for `--yes` runs, with a `--wait` flag keeping the old in-process behavior for tests and attended use. The default JSON output gains `worker_pid` and `log`.
- Prior job 20261026-100656-h9wq (an abandoned retry of the code-health check; its retry 20261026-104801-0pwx landed a3728b4): it has no candidate and its only finding was Superseded. Its deliverables (code_health.rs, status.rs, gh.rs, steward.rs, records.rs, Cargo.lock and the rest) are dropped. None is carried into this change.
- Prior job 20261214-225903-mtq2 (budget drain change to drain.rs, admission.rs, tests/budgets.rs): it was dispatched, has no candidate and has no findings. Its work is unrelated to custody and is dropped. This change touches drain.rs only to add a test and doc lines.
- No config or workflow change is needed: athena.toml, defaults.toml and .github/workflows are not touched. No prompt files change, because the reader prompt has no token headroom.
- This adds no refusal rule, so no refused-share figure applies. It refuses nothing that was accepted before.

## Acceptance criteria

1. [content] The change description names the root cause: jobs started by `athena ask --yes` and `athena retry --yes` run in the launching process, with no supervised worker. The fix is in the shared start path `show_proposal` and `go_and_report` in crates/athena-cli/src/main.rs, which now starts a worker through `wiring::spawn_detached`. `git diff` shows that path changed, not one command only.
2. [content] `ask --yes`, `retry --yes` and `go` share one start function in crates/athena-cli/src, so the whole class is covered. `git diff` shows no copy of the spawn code in individual commands.
3. [behavior] A new test in crates/athena-cli/tests (for example detached_worker.rs) runs the real binary through `retry --yes` with the fake agent driver. The command returns at once with the job id and a live worker pid that is not the caller's pid and is in a different process group. The test then waits until the job closes. It fails on the old code, where the job ran in the caller. Run `cargo test -p athena-cli --test detached_worker`.
4. [behavior] A test kills the worker mid-run. It then checks that `steward::interrupted_work` lists the job and that a drain pass resumes it from the kept candidate with no one running `athena retry`. It fails without the change, because the old in-process run left no worker record to find. Run `cargo test -p athena-cli` and `cargo test -p athena-core`.
5. [behavior] A test for the cause: ending the caller process (SIGKILL to the caller's group) does not stop the detached job. Run `cargo test -p athena-cli --test detached_worker`.
6. [behavior] `--wait` keeps the old attended in-process behavior, and the existing tests in crates/athena-cli/tests/retry.rs and drain.rs still pass. Run `cargo test`.
7. [content] The module docs in crates/athena-cli/src/drain.rs, a new appended entry in docs/decisions.md with a Provenance bullet, and CHANGELOG.md record the new start behavior. No existing decisions entry is edited.
8. [behavior] `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass. Each is run as its own command, or is a recorded Athena check on the final tree.

## Expected deliverables

- crates/athena-cli/src/main.rs (modify)
- crates/athena-cli/src/commands.rs (modify)
- crates/athena-cli/src/wiring.rs (modify)
- crates/athena-cli/tests/detached_worker.rs (create)
- crates/athena-cli/src/drain.rs (modify)
- crates/athena-cli/tests/retry.rs (modify)
- crates/athena-core/src/steward.rs (modify)
- crates/athena-cli/src/display.rs (modify)
- docs/decisions.md (modify)
- CHANGELOG.md (modify)

## Out of scope

- Everything in the abandoned 20261026-100656-h9wq scope: code_health.rs, status.rs, gh.rs, records.rs, Cargo.lock changes, and the design-review role.
- Everything in 20261214-225903-mtq2: the budget drain behavior, admission.rs and tests/budgets.rs.
- A refusal rule or any new gate on readings.
- Supervising the drain process itself across container reclaim. The existing drain-restart and the interrupted-job pickup stay as they are.
- Editing existing docs/decisions.md entries, anything under records/, athena.toml, defaults.toml, workflows and prompt files.

## User defaults that apply

- rust: All code is Rust. Non-Rust files appear only where a platform requires them, and each is listed with its reason. Here: All changes and tests are Rust.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: New tests cover the detach, the survival of the caller and the resume path.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The fix is in the shared start path, not in one command or one job.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: Criteria run the real binary and check that a separate worker survives and is resumed.
- buy-first: Adopt good, maintained tools and crates before building; build only for needs they don't meet, and record the call. Here: It reuses the existing spawn_detached, registry and interrupted_work instead of adding a supervisor.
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

38 more qualifying classes are left out.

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

- path: <state>/jobs/20261215-011137-q9sa/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261215-011137-q9sa/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## What the verifier sees

The verifier sees only the candidate diff, in a fresh snapshot. It does not see your commands, output, or reasoning. Evidence for a behavior criterion must cite commands the verifier can run itself in that snapshot; your own git status and git diff runs do not count as evidence. Commit hashes made during verification do not exist in the real history, so never pin or cite a commit hash made during verification in code, docs, or design-revision text (BRIEF.md included); describe the content instead. The one exception is the pinned instance: when the brief has a "Pinned source" section, cite its url, ref and SHA as given.

## Make your evidence checkable

Every acceptance criterion must be checkable from the snapshot, the diff or the commands the verifier runs, never from the producer's report or change description, which the verifier does not see. Prefer a test in your change that shows the property. Add a new file for evidence only when a deliverable or a criterion names it. Your report is still where you state what you ran or read; the rule only means the verifier does not rely on it. If a criterion can be shown only from your report, report it unmet and begin its evidence with `not checkable by the verifier`; do not invent a file.

## How the verifier checks each criterion

The verifier sees only the diff and the commands it runs itself. Before you report, check each criterion yourself the way its line below says, and give that evidence in its criteria_check entry. This is guidance: nothing here refuses or holds your work.

Criterion 1: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 2: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 3: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 4: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 5: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 6: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 7: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 8: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

The change description names the root cause: jobs started by `athena ask --yes` and `athena retry --yes` run in the launching process, with no supervised worker. The fix is in the shared start path `show_proposal` and `go_and_report` in crates/athena-cli/src/main.rs, which now starts a worker through `wiring::spawn_detached`. `git diff` shows that path changed, not one command only.
`ask --yes`, `retry --yes` and `go` share one start function in crates/athena-cli/src, so the whole class is covered. `git diff` shows no copy of the spawn code in individual commands.
A new test in crates/athena-cli/tests (for example detached_worker.rs) runs the real binary through `retry --yes` with the fake agent driver. The command returns at once with the job id and a live worker pid that is not the caller's pid and is in a different process group. The test then waits until the job closes. It fails on the old code, where the job ran in the caller. Run `cargo test -p athena-cli --test detached_worker`.
A test kills the worker mid-run. It then checks that `steward::interrupted_work` lists the job and that a drain pass resumes it from the kept candidate with no one running `athena retry`. It fails without the change, because the old in-process run left no worker record to find. Run `cargo test -p athena-cli` and `cargo test -p athena-core`.
A test for the cause: ending the caller process (SIGKILL to the caller's group) does not stop the detached job. Run `cargo test -p athena-cli --test detached_worker`.
`--wait` keeps the old attended in-process behavior, and the existing tests in crates/athena-cli/tests/retry.rs and drain.rs still pass. Run `cargo test`.
The module docs in crates/athena-cli/src/drain.rs, a new appended entry in docs/decisions.md with a Provenance bullet, and CHANGELOG.md record the new start behavior. No existing decisions entry is edited.
`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass. Each is run as its own command, or is a recorded Athena check on the final tree.

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
