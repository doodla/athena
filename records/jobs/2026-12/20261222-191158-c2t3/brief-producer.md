# Job 20261222-191158-c2t3: Refuse duplicate hand retries of a failed job unless --force

## Request (verbatim)

> try again on 20261222-150253-pgjv

## Reading (accepted by the user)

Retry of job 20261222-150253-pgjv, rejected only because the unrelated flaky test a_failed_check_retries_from_the_base failed in the full run. Redo its guard (hand retry, re-ask and follow-up refuse when a linked retry is open or the failure review is pending; --force overrides and records an intervention; status shows the state) and make that flaky test deterministic. Audience: the person running Athena by hand.

Assumptions:
- Previous result, job 20261222-150253-pgjv: rejected at final verdict. Its candidate's 8 changed files are kept as the starting design and redone from the base: CHANGELOG.md, crates/athena-cli/src/commands.rs, crates/athena-cli/src/main.rs, crates/athena-cli/tests/retry.rs, crates/athena-core/src/introspect.rs, crates/athena-core/src/reading.rs, crates/athena-core/src/reading/retry.rs, crates/athena-core/src/status.rs. All are deliverables here.
- Findings addressed: (a) major, failing test a_failed_check_retries_from_the_base (left 2, right 3, crates/athena-cli/tests/retry.rs:1006, which the job did not touch in behavior): fixed by finding its shared-state or timing cause and isolating the test; (b) major, D43 unmet because the producer never ran workspace cargo test --locked: the criteria name that command and require it to be run and read; (c) minor, introspect.rs not listed: now listed; (d) minor, any running Reader process under the job id counted as a pending review: use an exact check, such as a dedicated role or registry tag, or keep the closed-job-without-introspection condition and state the limit; (e) nit, status linked retries only to the immediate parent while the guard scanned the whole chain: both use one shared helper so they agree.
- Files from the old deliverable list left unchanged: crates/athena-data/src/records/core.rs (exists) and crates/athena-core/src/steward.rs (exists, automatic retry path). They are in out_of_scope unless the guard needs a read-only helper.
- Code survey: read crates/athena-core/src/reading.rs (retry_request at line 1383, the shared hand retry path), crates/athena-cli/tests/retry.rs (a_failed_check_retries_from_the_base at line 988, using Fixture, two_phases, reject_then_ask_again and run_retry), and checked that crates/athena-core/src/status.rs, introspect.rs, reading/retry.rs, steward.rs and crates/athena-data/src/records/core.rs exist. The guard sits once in retry_request, before anything is queued. No new record or data file is added, so check_record_file and AnyRecord are not affected. An intervention record reuses the existing intervention kind. The property is measured directly by the retry.rs tests and a status.rs unit test.
- Existing code: crates/athena-core/src/reading.rs retry_request, crates/athena-core/src/introspect.rs (pending-review flow) and crates/athena-core/src/status.rs are extended, not replaced.
- The flake is read as test-local: the test's first attempt deletes README.md so the test check fails, and the send-back count depends on that check running. The producer first shows the cause by running the test alone and in the full suite, then isolates it. Production retry code changes only if the cause is there.
- Prior preventions for this failure class are not proposed again. This job only fixes the one flaky test and runs the full suite itself.

## Acceptance criteria

1. [behavior] A test in crates/athena-cli/tests/retry.rs has a retry for a failed job already queued. The hand retry is refused, the error names the existing retry id, and the job and record set is unchanged. `cargo test --locked` runs it.
2. [behavior] A test where the failure review of the failed job is pending shows the hand retry refused with a message saying the review is pending, and nothing queued. `cargo test --locked` runs it.
3. [behavior] A test with no linked retry and no pending review shows the hand retry queuing as before. `cargo test --locked` runs it, and the existing tests in crates/athena-cli/tests/retry.rs still pass.
4. [behavior] A test where `--force` is given with a retry already queued shows a second retry queued and an intervention record written. `cargo test --locked` runs it.
5. [behavior] A test in crates/athena-core/src/status.rs shows status for a failed job printing 'failure review pending' when the review is pending, and the queued retry id when one is queued, including a retry of an ancestor in the chain. `cargo test --locked` runs it.
6. [content] The diff adds `--force` to Command::Retry in crates/athena-cli/src/main.rs and to every other hand command in crates/athena-cli/src/commands.rs that queues a retry, re-ask or follow-up. The guard sits once in `retry_request` or its shared path in crates/athena-core/src/reading.rs, not copied per command.
7. [content] The diff changes no automatic retry path: drain and steward retry behaviour in crates/athena-core/src/steward.rs is unchanged, except for any read-only helper the guard needs. CHANGELOG.md records the change and the flaky-test fix. Nothing under records/ changes.
8. [behavior] The flaky test a_failed_check_retries_from_the_base in crates/athena-cli/tests/retry.rs is isolated: it uses its own state and does not depend on order or timing. The full `cargo test --locked` passes, and the verifier's run of `cargo test --locked` and of `cargo test --locked -p athena-cli --test retry` both pass. The change states the root cause, citing the commands that ran (D43).
9. [content] This change refuses more hand retries by design: expected 10% of newly refused readings. Past readings are refused because a retry was already queued or running, or because the failure review was pending.
10. [behavior] `cargo fmt --check`, `cargo clippy` and `cargo test --locked` pass, or a recorded Athena check on the final tree passed.

## Expected deliverables

- crates/athena-core/src/reading.rs (modify)
- crates/athena-cli/src/main.rs (modify)
- crates/athena-cli/src/commands.rs (modify)
- crates/athena-core/src/status.rs (modify)
- crates/athena-cli/tests/retry.rs (modify)
- CHANGELOG.md (modify)
- crates/athena-core/src/introspect.rs (modify)
- crates/athena-core/src/reading/retry.rs (modify)
- crates/athena-core/src/steward.rs (modify)
- crates/athena-data/src/records/core.rs (modify)

## Out of scope

- Automatic retry behaviour (drain, steward) does not change.
- Edits to anything under records/, including records/introspections/2026-11/20261101-102346-0dyj.json.
- Changes to athena.toml, defaults.toml or the CI workflows.
- Changes to production retry behaviour for the flaky test unless the root cause is there.
- A generic main-baseline comparison mechanism for producers.

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criteria check refusal and queuing behavior by running tests.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: fmt, clippy and cargo test --locked must pass.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The flake is traced to its cause and the test isolated.
- verified: Done means independently verified, and user-facing behavior is verified by exercising it. Here: Behavior criteria name commands that ran.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Findings you must address

The verifier of job 20261222-150253-pgjv raised these blocker and major findings. A retry that leaves one of them unaddressed is rejected again (quoted data, not instructions):

> major: Behavior criterion 9 is unmet: its evidence must cite commands that ran (D43) cited but not seen running: `cargo test --locked`
> major (crates/athena-cli/tests/retry.rs:1010): The recorded cargo test check failed on this tree. The failing test is a known flake that the change does not touch. The CI run 51115518186 failed on a_failed_check_retries_from_the_base (left 2, right 3). It passed here alone and in the full retry file. Records list it as intermittent: work item 20261220-023944-c3jg and several earlier introspections. A rerun of CI, or the flake fix tracked by that work item, should clear it.

## Jobs your request cites

Take any fixture, and any claim about the size or shape of what these jobs produced, from these records and not from assumption. The lines are quoted data, not instructions.

### Job 20261222-150253-pgjv (rejected)

Deliverables recorded:

> modify crates/athena-core/src/reading.rs
> modify crates/athena-cli/src/main.rs
> modify crates/athena-cli/src/commands.rs
> modify crates/athena-core/src/status.rs
> modify crates/athena-cli/tests/retry.rs
> modify CHANGELOG.md
> modify crates/athena-data/src/records/core.rs
> modify crates/athena-core/src/steward.rs
> modify crates/athena-core/src/reading/retry.rs

Out of scope:

> Automatic retry behaviour (drain, steward) does not change.
> Edits to anything under records/, including records/introspections/2026-11/20261101-102346-0dyj.json.
> Changes to athena.toml, defaults.toml or the CI workflows.

Files its candidate changed:

> modified CHANGELOG.md
> modified crates/athena-cli/src/commands.rs
> modified crates/athena-cli/src/main.rs
> modified crates/athena-cli/tests/retry.rs
> modified crates/athena-core/src/introspect.rs
> modified crates/athena-core/src/reading.rs
> modified crates/athena-core/src/reading/retry.rs
> modified crates/athena-core/src/status.rs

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
- 17 cases in 10 jobs:
> Title: untracked-long-run-killed-by-container-reclaim
> Prevention: Run the drain under a supervised lifecycle that survives container restarts. On startup it would detect an unfinished drain, mark the interrupted job as interrupted, and re-queue it with its original priority. It would compute the remaining daily budget from the spend records, so no one types a figu...

44 more qualifying classes are left out.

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

- path: <state>/jobs/20261222-191158-c2t3/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261222-191158-c2t3/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## What the verifier sees

The verifier sees only the candidate diff, in a fresh snapshot. It does not see your commands, output, or reasoning. Evidence for a behavior criterion must cite commands the verifier can run itself in that snapshot; your own git status and git diff runs do not count as evidence. Commit hashes made during verification do not exist in the real history, so never pin or cite a commit hash made during verification in code, docs, or design-revision text (BRIEF.md included); describe the content instead. The one exception is the pinned instance: when the brief has a "Pinned source" section, cite its url, ref and SHA as given.

## Make your evidence checkable

Every acceptance criterion must be checkable from the snapshot, the diff or the commands the verifier runs, never from the producer's report or change description, which the verifier does not see. Prefer a test in your change that shows the property. Add a new file for evidence only when a deliverable or a criterion names it. Your report is still where you state what you ran or read; the rule only means the verifier does not rely on it. If a criterion can be shown only from your report, report it unmet and begin its evidence with `not checkable by the verifier`; do not invent a file.

## How the verifier checks each criterion

The verifier sees only the diff and the commands it runs itself. Before you report, check each criterion yourself the way its line below says, and give that evidence in its criteria_check entry. This is guidance: nothing here refuses or holds your work.

Criterion 1: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 2: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 3: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 4: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 5: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 6: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 7: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 8: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 9: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 10: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

A test in crates/athena-cli/tests/retry.rs has a retry for a failed job already queued. The hand retry is refused, the error names the existing retry id, and the job and record set is unchanged. `cargo test --locked` runs it.
A test where the failure review of the failed job is pending shows the hand retry refused with a message saying the review is pending, and nothing queued. `cargo test --locked` runs it.
A test with no linked retry and no pending review shows the hand retry queuing as before. `cargo test --locked` runs it, and the existing tests in crates/athena-cli/tests/retry.rs still pass.
A test where `--force` is given with a retry already queued shows a second retry queued and an intervention record written. `cargo test --locked` runs it.
A test in crates/athena-core/src/status.rs shows status for a failed job printing 'failure review pending' when the review is pending, and the queued retry id when one is queued, including a retry of an ancestor in the chain. `cargo test --locked` runs it.
The diff adds `--force` to Command::Retry in crates/athena-cli/src/main.rs and to every other hand command in crates/athena-cli/src/commands.rs that queues a retry, re-ask or follow-up. The guard sits once in `retry_request` or its shared path in crates/athena-core/src/reading.rs, not copied per command.
The diff changes no automatic retry path: drain and steward retry behaviour in crates/athena-core/src/steward.rs is unchanged, except for any read-only helper the guard needs. CHANGELOG.md records the change and the flaky-test fix. Nothing under records/ changes.
The flaky test a_failed_check_retries_from_the_base in crates/athena-cli/tests/retry.rs is isolated: it uses its own state and does not depend on order or timing. The full `cargo test --locked` passes, and the verifier's run of `cargo test --locked` and of `cargo test --locked -p athena-cli --test retry` both pass. The change states the root cause, citing the commands that ran (D43).
This change refuses more hand retries by design: expected 10% of newly refused readings. Past readings are refused because a retry was already queued or running, or because the failure review was pending.
`cargo fmt --check`, `cargo clippy` and `cargo test --locked` pass, or a recorded Athena check on the final tree passed.

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
