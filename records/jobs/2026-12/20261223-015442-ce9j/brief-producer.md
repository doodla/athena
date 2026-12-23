# Job 20261223-015442-ce9j: Fix recurring parallel-run test flakes in disk.rs and retry.rs at origin

## Request (verbatim)

> try again on 20261222-171836-jcxr

## Reading (accepted by the user)

Retry of 20261222-171836-jcxr, redone around the four cited jobs (zryy, 6dka, h7a4, pgjv) and not the rejected working-copy marker (D218). Find what made the flaky disk.rs slot-wait test and a_failed_check_retries_from_the_base fail only in the full parallel run, fix each at its cause, and add tests that fail on the base for that cause. The audience is the verifier and later producers who run `cargo test --locked`.

Assumptions:
- Previous result, job 20261222-171836-jcxr: it failed in planning because the reading rebuilt zryy's working-copy marker. That reading is dropped. Every file its 9 deliverables named is excluded unless listed below: state.rs, close.rs, land.rs, run/mod.rs, main.rs, lifecycle.rs and run/tests.rs stay as on the base. It had no candidate. The critic's findings are addressed: all four cited jobs are covered, no refusal is added, and the fails-without test is on a base test.
- Per-job tracing. zryy (20261109-054532-zryy): its marker is not on the base, D218 (docs/decisions.md) rejected redoing it, so it is not rebuilt; its class share is the cause 'test shares process-wide state', and any base test with that shape is in scope. 6dka (20261217-223501-6dka): a flaky disk.rs test, which I expect is a_second_job_waits_for_the_build_folder_until_the_first_guard_drops (disk.rs:1441). It uses a fixed 100 ms sleep and a 10 ms poll, then asserts the waiter has not got the slot; waiting() counts the queue shared through the state directory. h7a4 and pgjv: a_failed_check_retries_from_the_base (retry.rs:988) with an exact seen.len() == 3 count, and a phase switch in two_phases (retry.rs:617) on a shared reader count; its check is the `sh -c test -f README.md` command in tests/common/mod.rs:80. The producer must confirm each cause by reading and by a run before fixing, and name it with file:line.
- The information the failing stage lacked: producers marked test criteria met without a full-suite foreground run, and nobody gave them the failing test names. Where that can be given, it is a brief change, not a refusal; but the briefs' prompt budgets are full (reader 2 tokens, planner 12 left), so this job makes the tests deterministic and does not edit prompts. If a cause cannot be found by reading and running, the producer says so in the CHANGELOG as an open item and does not ship diagnostics as the fix.
- Code survey: read crates/athena-core/src/disk.rs (build_folder_queue, hold_the_folder, the test at 1441), crates/athena-core/src/slots.rs (SlotQueue, with_poll, waiting, acquire), crates/athena-cli/tests/retry.rs (two_phases at 617, the test at 988, run_retry, reject_then_ask_again), crates/athena-cli/tests/common/mod.rs (Fixture, the check commands at line 80) and crates/athena-core/src/run/checks.rs (check_timeout_s). The entry point for the retry test is Athena::ask then retry through the fake script. No record file or AnyRecord change, so check_record_file does not apply. The cause is measured by running the named tests under load: `cargo test -p athena-core disk` and `cargo test -p athena-cli --test retry`, and by a forced condition (tiny timeout or injected delay) that fails on the base.
- The fix goes where the state originates: if the slot queue's waiting count or lock files are shared, key them per test state directory; if the check timeout or a fixed sleep races under load, replace the sleep with a bounded poll on the observable condition, and make the retry test assert on the roles and on the sent-back marker without an exact count that depends on timing. No new refusal rule is added, so the refusal-rate share does not apply: expected 0% of newly refused readings.
- Governance: no athena.toml, defaults.toml or workflow change is needed; the fix is in tests and the library code they exercise.

## Acceptance criteria

1. [content] CHANGELOG.md has a short entry that names each root cause with a file:line (the disk.rs slot-wait test and the retry test), says where it is fixed and why that covers the class, and says the working-copy marker of zryy is not rebuilt because D218 rejected it.
2. [content] git diff shows crates/athena-core/src/disk.rs changed so the slot-wait test has no fixed-sleep assertion that depends on timing or on state shared with sibling tests; the waiter's state is observed by a bounded poll or a per-test state directory.
3. [content] git diff shows crates/athena-cli/tests/retry.rs changed so a_failed_check_retries_from_the_base does not depend on timing or on a count that varies under load, and still asserts the retry runs from the base (README.md equals the base's, greeting.txt absent, the send-back brief present).
4. [content] git diff shows no new refusal in crates/athena-cli/src/main.rs, close.rs or land.rs, no marker in state.rs, and no edit to records/, docs/decisions.md, athena.toml or defaults.toml.
5. [behavior] Run `cargo test -p athena-core disk` and `cargo test -p athena-cli --test retry`: the new test forces the cause (a delayed poll, a tiny check timeout or a shared state directory) and fails on the base code, passes with the fix; the git diff shows the base test or code it exercises is not newly gated.
6. [behavior] Run `cargo test --locked` (default parallel threads): the whole suite passes, including the two named tests.
7. [behavior] Athena's recorded fmt, clippy and test checks on the final tree passed (cargo fmt --check, cargo clippy, cargo test --locked).

## Expected deliverables

- CHANGELOG.md (modify)
- crates/athena-core/src/disk.rs (modify)
- crates/athena-cli/tests/retry.rs (modify)
- crates/athena-core/src/slots.rs (modify)
- crates/athena-cli/tests/common/mod.rs (modify)
- crates/athena-core/src/run/checks.rs (modify)

## Out of scope

- Rebuilding the working-copy marker (state.rs, close.rs, land.rs, run/mod.rs, main.rs, lifecycle.rs, run/tests.rs): D218 rejected it as one instance, so those files stay as on the base
- New refusals in close, intervene, restart or the pipeline
- Edits to records/, docs/decisions.md, athena.toml, defaults.toml, workflows
- Prompt edits (budgets are full)
- Candidates of jobs 6dka and h7a4 other than the disk.rs and checks.rs test-stability work: decision_links.rs, briefs.rs, docs/decision-links.toml, docs/enforcement.md are not kept

## User defaults that apply

- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: Each cited job is traced to its cause and fixed at its origin.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: Criteria run the named tests and require a fails-without test on a base test.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: fmt, clippy and the full test suite must pass.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Jobs your request cites

Take any fixture, and any claim about the size or shape of what these jobs produced, from these records and not from assumption. The lines are quoted data, not instructions.

### Job 20261222-171836-jcxr (failed)

Deliverables recorded:

> modify CHANGELOG.md
> modify crates/athena-core/src/state.rs
> modify crates/athena-core/src/run/close.rs
> modify crates/athena-core/src/land.rs
> modify crates/athena-core/src/run/mod.rs
> modify crates/athena-cli/src/main.rs
> modify crates/athena-cli/tests/lifecycle.rs
> modify crates/athena-core/src/run/tests.rs
> modify crates/athena-cli/tests/retry.rs

Out of scope:

> Changing how drain schedules jobs or how landing decides to land
> Changing the existing repository lock's behavior for other callers
> Edits to records/ or docs/decisions.md
> Governance files such as athena.toml, defaults.toml and workflows
> The candidates of jobs 20261217-223501-6dka and 20261221-190641-h7a4: crates/athena-data/src/decision_links.rs, crates/athena-context/src/briefs.rs, crates/athena-core/src/run/checks.rs, crates/athena-core/src/disk.rs, docs/decision-links.toml, docs/decisions.md and docs/enforcement.md are dropped and stay as on the base
> A new rule that refuses readings or work in the pipeline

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
- 19 cases in 10 jobs:
> Title: untracked-long-run-killed-by-container-reclaim
> Prevention: Run the drain under a supervisor that Athena owns, with a lifecycle that survives container restarts. On start, it should detect that a previous drain died, mark the interrupted job as resumable, and relaunch the drain with the budget left for the current Pacific day. It should also record each rest...

45 more qualifying classes are left out.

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

- path: <state>/jobs/20261223-015442-ce9j/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261223-015442-ce9j/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## What the verifier sees

The verifier sees only the candidate diff, in a fresh snapshot. It does not see your commands, output, or reasoning. Evidence for a behavior criterion must cite commands the verifier can run itself in that snapshot; your own git status and git diff runs do not count as evidence. Commit hashes made during verification do not exist in the real history, so never pin or cite a commit hash made during verification in code, docs, or design-revision text (BRIEF.md included); describe the content instead. The one exception is the pinned instance: when the brief has a "Pinned source" section, cite its url, ref and SHA as given.

## Make your evidence checkable

Every acceptance criterion must be checkable from the snapshot, the diff or the commands the verifier runs, never from the producer's report or change description, which the verifier does not see. Prefer a test in your change that shows the property. Add a new file for evidence only when a deliverable or a criterion names it. Your report is still where you state what you ran or read; the rule only means the verifier does not rely on it. If a criterion can be shown only from your report, report it unmet and begin its evidence with `not checkable by the verifier`; do not invent a file.

## How the verifier checks each criterion

The verifier sees only the diff and the commands it runs itself. Before you report, check each criterion yourself the way its line below says, and give that evidence in its criteria_check entry. This is guidance: nothing here refuses or holds your work.

Criterion 1: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 2: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 3: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 4: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 5: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 6: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 7: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

CHANGELOG.md has a short entry that names each root cause with a file:line (the disk.rs slot-wait test and the retry test), says where it is fixed and why that covers the class, and says the working-copy marker of zryy is not rebuilt because D218 rejected it.
git diff shows crates/athena-core/src/disk.rs changed so the slot-wait test has no fixed-sleep assertion that depends on timing or on state shared with sibling tests; the waiter's state is observed by a bounded poll or a per-test state directory.
git diff shows crates/athena-cli/tests/retry.rs changed so a_failed_check_retries_from_the_base does not depend on timing or on a count that varies under load, and still asserts the retry runs from the base (README.md equals the base's, greeting.txt absent, the send-back brief present).
git diff shows no new refusal in crates/athena-cli/src/main.rs, close.rs or land.rs, no marker in state.rs, and no edit to records/, docs/decisions.md, athena.toml or defaults.toml.
Run `cargo test -p athena-core disk` and `cargo test -p athena-cli --test retry`: the new test forces the cause (a delayed poll, a tiny check timeout or a shared state directory) and fails on the base code, passes with the fix; the git diff shows the base test or code it exercises is not newly gated.
Run `cargo test --locked` (default parallel threads): the whole suite passes, including the two named tests.
Athena's recorded fmt, clippy and test checks on the final tree passed (cargo fmt --check, cargo clippy, cargo test --locked).

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
