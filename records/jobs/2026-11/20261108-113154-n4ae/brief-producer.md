# Job 20261108-113154-n4ae: Re-measure structural-pass files at read and dispatch; retire if clean

## Request (verbatim)

> When a 'Structural pass: <path>' request is read or dispatched, re-measure the named file on the current snapshot with the code-health measure. Put the fresh production-line count, longest function and the limit breached into the reading and its acceptance criteria, replacing the numbers from when it was queued. If the file is no longer over any limit, retire the request with that reason instead of dispatching it. Acceptance: (1) a test queues a structural pass, grows the file past a second limit, and shows the reading's criteria name the new count and the limit that now applies; (2) a test shows a file back under its limits makes the request retire, not dispatch; (3) fmt, clippy and test pass.
> 
> Acceptance:
> - The change is made as described: Code-health structural-pass requests keep their queue-time line counts; files grow before dispatch and the split jobs are rejected or go stale
> - No unrelated behavior changes; the existing tests pass
> - fmt, clippy and test pass
> 
> Files: crates/athena-core/src/code_health.rs

## Reading (accepted by the user)

When a "Structural pass: <path>" request is read or dispatched, code health re-measures that file on the current snapshot. The fresh production-line count, longest function and breached limit replace the queue-time numbers in the reading and its criteria. If the file is under every limit, the request is retired with that reason and not dispatched. The audience is the Athena operator and verifier, who see accurate criteria instead of stale ones.

Assumptions:
- Code survey: read crates/athena-core/src/code_health.rs (STRUCTURAL_MARKER, measure_source, breaches, compute, structural_text, structural_pass_open, code_health_check) and crates/athena-core/src/run/mod.rs (dispatch). Existing structural_text renders the numbers at queue time from FileHealth. compute re-measures all files at a head and git snapshot. No record or data file is added, so the records allow-list and AnyRecord are untouched. The property is measured directly by compute or measure_source on the current head.
- Which hook point to use is uncertain: the request says 'read or dispatched', and I read only the top of run/mod.rs dispatch and not the reading path in reading.rs. I assume the new logic lives in code_health.rs as a pure function over (request text, Git, head, records, now), and run/mod.rs calls it before the reader brief and before dispatch.
- Retiring a request reuses the existing close/abandon outcome mechanism, so no new record type is added. I did not locate the exact close function; the producer must find it.
- This is not a new refusal rule on readings. It retires stale requests. No replay-refusal percentage applies.
- Requests whose path is not measured, or that cannot be measured, are left as queued and dispatch as before. The request's numbers are not trusted when the file is still over a limit.
- Field meaning: no reused field or config key. The thresholds come from existing MAX_FILE_LINES, BUSY_FILE_LINES and MAX_FN_LINES constants.
- Consumers: none found, since no config is changed.

## Acceptance criteria

1. [content] crates/athena-core/src/code_health.rs adds a public function that takes a structural-pass request (first line starting with STRUCTURAL_MARKER) and the current git snapshot. It re-measures the named path with measure_source and breaches, and returns either a refreshed request text built by structural_text or a retirement carrying a reason. Check by reading the diff.
2. [content] The refreshed text carries the fresh line count, longest function name and length, and the limit actually breached now. It does not reuse the queue-time numbers. Check in the diff that it is built from a fresh FileHealth, not parsed from the old request.
3. [behavior] A new unit test in code_health.rs queues a structural pass for a file over one limit, then grows the file past a second limit (for example a long line count and a long function) and commits it. It asserts the refreshed criteria name the new line count and the newly applicable limit and do not contain the old count. Run: cargo test -p athena-core code_health.
4. [behavior] A new unit test shows a queued structural pass whose file has been reduced under all limits is retired and not dispatched. The retirement reason names the file as no longer over any limit, and a closed outcome or retire result is produced. Run: cargo test -p athena-core code_health.
5. [content] The read/dispatch path in crates/athena-core/src/run/mod.rs, and the reading path if needed, calls the new function for requests with the Structural pass marker. Other requests are untouched. Check by reading the diff and Grep for the call site.
6. [behavior] No unrelated behavior changes. Existing structural-pass tests such as structural_text_lists_acceptance_naming_the_breached_limits and the steward and cli code_health_hooks tests still pass. Run: cargo test.
7. [behavior] fmt, clippy and test pass. Run: cargo fmt --check, cargo clippy, cargo test.
8. [content] CHANGELOG.md records the change, as the changelog default requires.

## Expected deliverables

- crates/athena-core/src/code_health.rs (modify)
- crates/athena-core/src/run/mod.rs (modify)
- CHANGELOG.md (modify)
- crates/athena-core/src/reading.rs (modify)
- crates/athena-core/src/run/tests.rs (modify)

## Out of scope

- Changing the code-health thresholds or what counts as a measured file
- Changing how design-review requests are queued
- Editing records/ or docs/decisions.md entries

## User defaults that apply

- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: New unit tests for the refresh and retire paths, plus fmt, clippy and test criteria.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: Criteria run the real tests that exercise a growing file and a shrunk file.
- mechanism: Rules that matter are enforced by mechanism, or explicitly marked prose-only. Here: The re-measure is enforced in the dispatch path, not in prose.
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

37 more qualifying classes are left out.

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

- path: <state>/jobs/20261108-113154-n4ae/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261108-113154-n4ae/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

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
Criterion 5: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 6: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 7: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 8: a named file or diff line: cite the path, and the diff line, that shows it.

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

crates/athena-core/src/code_health.rs adds a public function that takes a structural-pass request (first line starting with STRUCTURAL_MARKER) and the current git snapshot. It re-measures the named path with measure_source and breaches, and returns either a refreshed request text built by structural_text or a retirement carrying a reason. Check by reading the diff.
The refreshed text carries the fresh line count, longest function name and length, and the limit actually breached now. It does not reuse the queue-time numbers. Check in the diff that it is built from a fresh FileHealth, not parsed from the old request.
A new unit test in code_health.rs queues a structural pass for a file over one limit, then grows the file past a second limit (for example a long line count and a long function) and commits it. It asserts the refreshed criteria name the new line count and the newly applicable limit and do not contain the old count. Run: cargo test -p athena-core code_health.
A new unit test shows a queued structural pass whose file has been reduced under all limits is retired and not dispatched. The retirement reason names the file as no longer over any limit, and a closed outcome or retire result is produced. Run: cargo test -p athena-core code_health.
The read/dispatch path in crates/athena-core/src/run/mod.rs, and the reading path if needed, calls the new function for requests with the Structural pass marker. Other requests are untouched. Check by reading the diff and Grep for the call site.
No unrelated behavior changes. Existing structural-pass tests such as structural_text_lists_acceptance_naming_the_breached_limits and the steward and cli code_health_hooks tests still pass. Run: cargo test.
fmt, clippy and test pass. Run: cargo fmt --check, cargo clippy, cargo test.
CHANGELOG.md records the change, as the changelog default requires.

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
