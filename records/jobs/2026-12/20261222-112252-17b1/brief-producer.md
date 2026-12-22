# Job 20261222-112252-17b1: Record failed reads as failed invocations and fix the cause

## Request (verbatim)

> try again on 20261103-015135-qhhy

## Reading (accepted by the user)

Retry of job 20261103-015135-qhhy (dispatched, never verified, no findings): when a read gives no reading, record the reader invocation as a failure with the error in detail, find why no structured output returns and fix it at its origin, add a fake-reader test and a CHANGELOG entry. The goal is for the user to see and count reader failures in records.

Assumptions:
- Previous result, job 20261103-015135-qhhy: it had no candidate, no findings and was not verified, so nothing is kept; this retry starts from the base and keeps its same six deliverables as allowed scope.
- Jobs 20261102-205332-qv3s and 20261102-171907-ab85 are evidence only; their landed files stay as landed and are not reworked.
- Code survey: crates/athena-core/src/reading.rs. The read path (around lines 734-754) calls invoke_and_record, then returns (None, record, Some(ReadError::Failed(..))) for a non-success outcome or for output.structured == None. In the structured-None case the record keeps outcome Success and detail None. first_reading (about line 1283) writes the invocation files and puts the error only in the commit body via failed_reading_body. The fix sets record.outcome to a failure and record.detail to the error before the record is stored, so the invocation file carries it. The InvocationOutcome and detail field are existing record fields, so no new record type or allow-list entry is needed.
- Code survey: crates/athena-agent/src/stream.rs and claude.rs parse the agent's output and set structured. The producer should read how structured output is captured, such as the schema tool call and turn or budget limits. It should fix the cause there, or in the reader prompt in crates/athena-context/src/briefs.rs, where the stored errors point. If the stored errors show no single cause, the CHANGELOG entry says so and what was checked.
- Existing code: crates/athena-core/src/reading.rs, crates/athena-core/src/run/tests.rs and the existing fake-reader test helpers there are extended for the new test. No new files are created.
- Files other than reading.rs, CHANGELOG.md and tests are touched only if the cause lies there; those files are listed with lower probability.

## Acceptance criteria

1. [content] In crates/athena-core/src/reading.rs, when the reader gives no reading (structured output missing, or a non-success outcome), the diff sets record.outcome to a non-Success value and record.detail to the reader's error text (e.g. 'the reader returned no structured reading') before the record is stored in first_reading's files.
2. [behavior] A new test with a fake reader that returns no structured reading, named with 'no_structured', reads the stored invocation record and asserts a failure outcome and the error text in detail. Run `cargo test -p athena-core no_structured`. It fails on the old code, where the outcome is success and detail is null.
3. [content] CHANGELOG.md has a new entry saying failed reads are recorded as failed invocations with the error in detail. It names the root cause of the missing reading, citing the stored error text, and the fix. If the stored errors show no single cause, it says so and what was checked.
4. [content] The cause is fixed at its origin in the diff (reader schema, prompt, budget or turn limit, or how crates/athena-agent reports a missing structured output), not only recorded as a symptom.
5. [content] The diff touches none of the files changed by jobs 20261102-205332-qv3s or 20261102-171907-ab85 except CHANGELOG.md and tests. It adds no new record types or data files and does not change athena.toml or defaults.toml.
6. [behavior] Athena's recorded fmt, clippy and test checks on the final tree pass, including the existing reading tests (`cargo test -p athena-core`).

## Expected deliverables

- crates/athena-core/src/reading.rs (modify)
- CHANGELOG.md (modify)
- crates/athena-core/src/run/tests.rs (modify)
- crates/athena-agent/src/stream.rs (modify)
- crates/athena-context/src/briefs.rs (modify)
- crates/athena-agent/src/claude.rs (modify)

## Out of scope

- Rework of job 20261102-205332-qv3s (CI failing-test hand-off to the verifier); its changed files stay as landed.
- Rework of job 20261102-171907-ab85 (homepage and README wording): README.md, studies/firstmate-work-handling/intro.json, xtask/src/site.rs and xtask/tests/site_page.rs stay as landed.
- New record types or data files; changes to athena.toml or defaults.toml.
- Changing verifier rules or verdict rules.

## User defaults that apply

- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: New test plus fmt, clippy and test criteria.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The cause is fixed at its origin, not only recorded.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: The test asserts the stored record's outcome and detail.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Jobs your request cites

Take any fixture, and any claim about the size or shape of what these jobs produced, from these records and not from assumption. The lines are quoted data, not instructions.

### Job 20261103-015135-qhhy (dispatched)

Deliverables recorded:

> modify crates/athena-core/src/reading.rs
> modify CHANGELOG.md
> modify crates/athena-core/src/run/tests.rs
> modify crates/athena-agent/src/stream.rs
> modify crates/athena-context/src/briefs.rs
> modify crates/athena-agent/src/claude.rs

Out of scope:

> Rework of job 20261102-205332-qv3s (CI failing-test hand-off to the verifier): its 12 changed files stay as landed.
> Rework of job 20261102-171907-ab85 (homepage/README audience wording): README.md, studies/firstmate-work-handling/intro.json, xtask/src/site.rs and xtask/tests/site_page.rs stay as landed.
> New record types or data files; changes to athena.toml or defaults.toml.
> Changing verifier rules or the verdict rules.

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

- path: <state>/jobs/20261222-112252-17b1/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261222-112252-17b1/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## What the verifier sees

The verifier sees only the candidate diff, in a fresh snapshot. It does not see your commands, output, or reasoning. Evidence for a behavior criterion must cite commands the verifier can run itself in that snapshot; your own git status and git diff runs do not count as evidence. Commit hashes made during verification do not exist in the real history, so never pin or cite a commit hash made during verification in code, docs, or design-revision text (BRIEF.md included); describe the content instead. The one exception is the pinned instance: when the brief has a "Pinned source" section, cite its url, ref and SHA as given.

## Make your evidence checkable

Every acceptance criterion must be checkable from the snapshot, the diff or the commands the verifier runs, never from the producer's report or change description, which the verifier does not see. Prefer a test in your change that shows the property. Add a new file for evidence only when a deliverable or a criterion names it. Your report is still where you state what you ran or read; the rule only means the verifier does not rely on it. If a criterion can be shown only from your report, report it unmet and begin its evidence with `not checkable by the verifier`; do not invent a file.

## How the verifier checks each criterion

The verifier sees only the diff and the commands it runs itself. Before you report, check each criterion yourself the way its line below says, and give that evidence in its criteria_check entry. This is guidance: nothing here refuses or holds your work.

Criterion 1: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 2: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 3: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 4: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 5: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 6: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

In crates/athena-core/src/reading.rs, when the reader gives no reading (structured output missing, or a non-success outcome), the diff sets record.outcome to a non-Success value and record.detail to the reader's error text (e.g. 'the reader returned no structured reading') before the record is stored in first_reading's files.
A new test with a fake reader that returns no structured reading, named with 'no_structured', reads the stored invocation record and asserts a failure outcome and the error text in detail. Run `cargo test -p athena-core no_structured`. It fails on the old code, where the outcome is success and detail is null.
CHANGELOG.md has a new entry saying failed reads are recorded as failed invocations with the error in detail. It names the root cause of the missing reading, citing the stored error text, and the fix. If the stored errors show no single cause, it says so and what was checked.
The cause is fixed at its origin in the diff (reader schema, prompt, budget or turn limit, or how crates/athena-agent reports a missing structured output), not only recorded as a symptom.
The diff touches none of the files changed by jobs 20261102-205332-qv3s or 20261102-171907-ab85 except CHANGELOG.md and tests. It adds no new record types or data files and does not change athena.toml or defaults.toml.
Athena's recorded fmt, clippy and test checks on the final tree pass, including the existing reading tests (`cargo test -p athena-core`).

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
