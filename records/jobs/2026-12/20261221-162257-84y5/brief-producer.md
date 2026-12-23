# Job 20261221-162257-84y5: Excuse tests that also fail on the base; record why

## Request (verbatim)

> Priority: high
> 
> Don't blame a job for a test that was already failing before its change.
> 
> Sri on 21 December: "build all five". Earlier, about checks that stop work landing: "Fix this shit. I can't believe we have arbitrary checks which prevent work from landing".
> 
> What we see: any failing test fails the job, even a test that also fails on the base code without the change. In the week to 21 December about five otherwise sound jobs were rejected this way (an intermittent build-folder test among them), and their verifiers said the failure was unrelated to the change. Baseline runs and per-test comparisons already record that a test also fails on the base, but nothing acts on that. Today's run logged "baseline: test FAILED" on the base itself.
> 
> Wanted: a test that also fails on the base code (or fails intermittently there) does not count against the job; the job is judged on what its change made worse. Record which tests were excused and why, so a test that is always excused becomes visible as its own problem.

## Reading (accepted by the user)

A failing test that also fails on the base commit, or fails intermittently there (shown by re-running the newly failing tests on the base), stops blocking the verdict; the job is judged on tests its change made worse. Each excused test is recorded with its reason on the check record and listed in the verdict, with a cross-job count so an always-excused test shows up. Audience: Sri and the verdict logic.

Assumptions:
- Goal and audience: Sri (who said 'build all five') and the verdict logic; the goal is that a job is judged only on tests its change made worse.
- Code survey: read crates/athena-core/src/verify.rs: `is_pre_existing` (excuses a failed check only when every failing test also failed in the baseline, via `Baseline::failed_tests_before`), `failure_split` (new vs already failing), `mark_pre_existing`, and the blocking filter near line 448 (`blocking_checks`) that the verdict uses. Entry point is the verdict build from `VerifyInputs` (baseline: Option<&Baseline>). Baseline is measured by the checks stage (crates/athena-core/src/run/checks.rs, crates/athena-core/src/checks.rs); the change adds a base re-run of only the newly failing tests, run after the candidate checks and before the verdict, so flakiness on base is measured directly, not inferred from the one baseline run. Records validation: crates/athena-data/src/records.rs `check_record_file(path, bytes)` accepts only known paths/schemas via the `AnyRecord` enum; CheckRun (records.rs ~line 870) already has defaulted optional fields (`failed_tests`, `reused`) with serde default and skip_serializing_if. The change adds one more optional defaulted field on CheckRun, so no new record file or schema is added and `check_record_file`/`AnyRecord` accept it unchanged; the existing round-trip test `records_round_trip_through_the_envelope` in records.rs is extended to cover the field and an old record without it.
- Field meaning: new field `excused_tests` (name, reason) on CheckRun, next to `failed_tests`; it is new, not a reuse. Config: a new bound on the base re-run is only added to athena.toml if needed; none expected, so no governance file is listed.
- The re-run is bounded (a small number of repeats and only for newly failing tests of plain cargo test checks); a check that times out or names no tests keeps the existing check-name rule.
- Consumers: none found for any new config key; none added.
- The change narrows refusals (fewer jobs rejected); it adds no reading rule and no refusal rule.

## Acceptance criteria

1. [behavior] A new unit test in crates/athena-core/src/verify.rs tests, run by `cargo test`, shows a check whose only failing tests also failed in the baseline does not block the verdict, and a check with one extra test that fails neither in the baseline nor on the base re-run still blocks; the new-failure case fails if the excusal logic is removed.
2. [behavior] A new test run by `cargo test` shows a test absent from the baseline failure list but failing on the base re-run (flaky on base) is excused with a reason naming the re-run, while a test that passes on the base re-run still blocks the verdict.
3. [content] Each excused test is recorded with test name and reason in an optional field of CheckRun in crates/athena-data/src/records.rs, with `#[serde(default, skip_serializing_if ...)]` so old records load; the test `records_round_trip_through_the_envelope` (or a new sibling round-trip test) in that file covers the field and an old record without it, and `check_record_file` accepts the record.
4. [behavior] The verdict's findings or check note name each excused test and its reason; a test in crates/athena-core exercised by `cargo test` asserts the rendered text.
5. [content] A cross-job view (status or introspection output in crates/athena-core, or a documented query in docs/records.md) lists the tests excused most often across jobs, so an always-excused test becomes visible; the diff shows the code and a test covering it.
6. [content] The change refuses fewer jobs, not more; no reading rule is added. CHANGELOG.md has an Unreleased entry and docs/records.md documents the new field.
7. [content] A new appended entry in docs/decisions.md records the call (base re-run, bounded) with a Provenance bullet; no existing entry is edited.
8. [behavior] `cargo fmt --check`, `cargo clippy` and `cargo test` pass, as recorded by Athena on the final tree.

## Expected deliverables

- crates/athena-core/src/verify.rs (modify)
- crates/athena-data/src/records.rs (modify)
- crates/athena-core/src/run/checks.rs (modify)
- crates/athena-core/src/checks.rs (modify)
- crates/athena-core/src/introspect.rs (modify)
- crates/athena-core/src/status.rs (modify)
- crates/athena-core/src/run/tests.rs (modify)
- docs/records.md (modify)
- docs/decisions.md (modify)
- CHANGELOG.md (modify)

## Out of scope

- Fixing the intermittent build-folder test itself
- Changing athena.toml, defaults.toml or CI workflows
- Editing existing decisions or anything under records/
- Adding or changing reading rules

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criteria check a failing-on-base test no longer blocking, not that fields exist.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: New tests plus fmt, clippy and test criterion.
- mechanism: Rules that matter are enforced by mechanism, or explicitly marked prose-only. Here: Excusal is enforced in verdict code, with a test that fails without it.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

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

- path: <state>/jobs/20261221-162257-84y5/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261221-162257-84y5/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## What the verifier sees

The verifier sees only the candidate diff, in a fresh snapshot. It does not see your commands, output, or reasoning. Evidence for a behavior criterion must cite commands the verifier can run itself in that snapshot; your own git status and git diff runs do not count as evidence. Commit hashes made during verification do not exist in the real history, so never pin or cite a commit hash made during verification in code, docs, or design-revision text (BRIEF.md included); describe the content instead. The one exception is the pinned instance: when the brief has a "Pinned source" section, cite its url, ref and SHA as given.

## Make your evidence checkable

Every acceptance criterion must be checkable from the snapshot, the diff or the commands the verifier runs, never from the producer's report or change description, which the verifier does not see. Prefer a test in your change that shows the property. Add a new file for evidence only when a deliverable or a criterion names it. Your report is still where you state what you ran or read; the rule only means the verifier does not rely on it. If a criterion can be shown only from your report, report it unmet and begin its evidence with `not checkable by the verifier`; do not invent a file.

## How the verifier checks each criterion

The verifier sees only the diff and the commands it runs itself. Before you report, check each criterion yourself the way its line below says, and give that evidence in its criteria_check entry. This is guidance: nothing here refuses or holds your work.

Criterion 1: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 2: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 3: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 4: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 5: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 6: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 7: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 8: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

A new unit test in crates/athena-core/src/verify.rs tests, run by `cargo test`, shows a check whose only failing tests also failed in the baseline does not block the verdict, and a check with one extra test that fails neither in the baseline nor on the base re-run still blocks; the new-failure case fails if the excusal logic is removed.
A new test run by `cargo test` shows a test absent from the baseline failure list but failing on the base re-run (flaky on base) is excused with a reason naming the re-run, while a test that passes on the base re-run still blocks the verdict.
Each excused test is recorded with test name and reason in an optional field of CheckRun in crates/athena-data/src/records.rs, with `#[serde(default, skip_serializing_if ...)]` so old records load; the test `records_round_trip_through_the_envelope` (or a new sibling round-trip test) in that file covers the field and an old record without it, and `check_record_file` accepts the record.
The verdict's findings or check note name each excused test and its reason; a test in crates/athena-core exercised by `cargo test` asserts the rendered text.
A cross-job view (status or introspection output in crates/athena-core, or a documented query in docs/records.md) lists the tests excused most often across jobs, so an always-excused test becomes visible; the diff shows the code and a test covering it.
The change refuses fewer jobs, not more; no reading rule is added. CHANGELOG.md has an Unreleased entry and docs/records.md documents the new field.
A new appended entry in docs/decisions.md records the call (base re-run, bounded) with a Provenance bullet; no existing entry is edited.
`cargo fmt --check`, `cargo clippy` and `cargo test` pass, as recorded by Athena on the final tree.

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
