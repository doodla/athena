# Job 20261217-194045-vtsm: Retest failed tests on candidate and base to classify each failure

## Request (verbatim)

> Priority: high
> 
> Fix the root cause of a repeated failure: Nothing separates a failure the job caused from one already on the base, or from a clash with a conc
> 
> The same cause has produced failures in more than one job. Find the cause where it originates and fix it there, so the whole class is prevented; do not work around one instance.
> 
> First ask what information the failing stage lacked, and change the code so that information is given to it: in its brief, in the system facts it is shown, or in the inputs its reader receives. Prefer this over any rule that refuses work.
> 
> A refusal rule is allowed only when giving the stage that information cannot prevent the failure. A request that adds one must state the expected share of past accepted readings the rule would refuse.
> 
> Failure class: failing-check-blocks-all-criteria-unjudged-no-baseline (20261017-075355-rwrh)
> Cause: Nothing separates a failure the job caused from one already on the base, or from a clash with a concurrent config and test change. The check stage has no baseline run and no mapping from tests to the change. A failing check also ends the jo...
> Seen 7 time(s) in 7 jobs. The introspections that record it:
> Introspection 20261017-075336-m1y1 (job 20261017-044408-wcwy); prevention it proposed: Add a code check at admission and before handover. Admission would run the full test suite on the base commit and record which tests fail. Before handover the producer must run the same suite, and the system would compare the two. A test th...
> Introspection 20261017-184719-0s4h (job 20261017-182453-a5sf); prevention it proposed: Before the producer starts, run the repo's full check suite on the base commit and record which checks already fail. At verification, compare the failures after the job to that baseline. Failures that already existed are reported separately...
> Introspection 20261029-084637-aa8f (job 20261026-232434-6wfq); prevention it proposed: Run the same test command on the base commit when a job is admitted and record which tests fail. When a check fails after the job, compare the two runs and say whether each failing test is new or already failing. Store the names and output ...
> Introspection 20261108-031125-np1m (job 20261108-023653-70wy); prevention it proposed: Before dispatch, run the test suite on the unmodified base and record the failing tests as a baseline. At verification, judge only tests that fail now and passed in the baseline. Report a baseline failure as an environment or main-health pr...
> Introspection 20261108-034239-naz9 (job 20261108-023645-456v); prevention it proposed: Before dispatching a job, run the workspace checks on the base commit and record which tests already fail. Judge the "tests pass" criterion against that baseline: a failure present on the base counts as pre-existing and does not make the cr...
> Introspection 20261113-194925-8bkq (job 20261113-190327-f794); prevention it proposed: When a check fails on a job whose diff touches only docs, Athena should automatically run the same failing test on the base tree. It should record the result: failing on base means pre-existing, and the job is judged on its criteria with th...
> Introspection 20261217-194026-k9fj (job 20261109-152932-6mak); prevention it proposed: When the test check fails, Athena should automatically rerun the failed test on the job's tree and on the base commit before the verdict. It should record whether the test fails on the base, fails only under load, or fails only on the job's...
> 
> Acceptance:
> - The root cause is named in the change description and fixed where it originates, not at one instance
> - A test fails without the change and passes with it, for the cause and not only for one job
> - fmt, clippy and test pass
> 
> Files: crates/

## Reading (accepted by the user)

Root cause: after a failing check, the check stage never reruns the failed tests, so a failure the job caused, one already on the base, a flaky one, and a clash with a concurrent config/test change all read alike. The change reruns each blocking failed test once on the candidate tree and once on the base, records a per-test classification on the CheckRun, and shows it to the verifier in its brief. It adds no refusal rule.

Assumptions:
- Goal and audience: Athena's own verifier and maintainers who read rejected jobs. They need to tell a job-caused failure apart from a base failure, a flaky failure or a concurrent-change clash.
- Code survey: read crates/athena-core/src/verify.rs (is_pre_existing, failure_split, mark_pre_existing, failure_paths, failure_path_finding, judge_with_tree), crates/athena-core/src/run/checks.rs, crates/athena-core/src/run/verification.rs (the verifier always runs, line 192) and crates/athena-data/src/records.rs (CheckRun at 868, Baseline, AnyRecord at 1124, check_record_file at 1455). The records validation accepts record files by schema and path through check_record_file and AnyRecord::parse with deny_unknown_fields. The new optional CheckRun field is accepted because it is a serde-default field on an existing schema, and the round-trip test in records.rs covers it; the schema is not added to an allow-list. The baseline already keeps per-test failed_tests and the verifier already gets a Minor finding listing the failing paths, but nothing reruns a failed test.
- Existing code: crates/athena-core/src/verify.rs, crates/athena-core/src/run/checks.rs, crates/athena-data/src/records.rs and crates/athena-context/src/briefs.rs are extended, not replaced. The per-test baseline and failure_paths mapping are reused.
- Field meaning: the new CheckRun.retest field is new, not reused. The existing CheckRun.failed_tests (records.rs:877, '<binary> <test>' names) is its key.
- Environment: none; the rerun uses local cargo test on a copy of the tree and a base checkout. No push, PR, CI workflow or records-branch read.
- Prior jobs: the introspections name 20261017-044408-wcwy (a config key test clash), 20261017-182453-a5sf (a docs-only job failing on a policy test), 20261026-232434-6wfq (a failing check with output cut off), plus 20261108-023653-70wy, 20261108-023645-456v, 20261113-190327-f794 and 20261109-152932-6mak. Their findings are fixed as a class: a failure on the base, a flaky one or a concurrent clash is now classified and shown, so those verdicts would not be judged on a bare failed check. Their candidate files are neither kept nor reapplied: this job does not redo the auditor, the ontology or the structure-pass work, which are out of scope.
- The retest is bounded: at most one rerun per test per tree, with the existing check timeout and build-slot queue, so wall time rises modestly only on a failing job.

## Acceptance criteria

1. [content] crates/athena-core/src/run/checks.rs has a retest step that, for each blocking failed check with named failed_tests, reruns only those tests once on the candidate tree and once on the base commit. A failed_tests entry '<binary> (did not finish)' is not rerun and is classified unknown.
2. [content] crates/athena-data/src/records.rs adds an optional, skip-if-empty `retest` field on CheckRun holding, per test, one of: new (fails on candidate, passes on base), on-base (fails on both), flaky (passes on rerun), unknown. The field is `#[serde(default)]`, so older records still parse. A round-trip unit test in records.rs covers it, and `check_record_file` accepts a baseline.json and checks record that carries the field.
3. [content] crates/athena-core/src/verify.rs: `is_pre_existing` and `failure_split` use the retest classification. A test classed flaky or on-base does not block the verdict, and a test classed new always blocks. A test with no retest result behaves exactly as before.
4. [content] crates/athena-context/src/briefs.rs: the verifier brief renders the per-test classification beside each failed check, so criteria are judged with the failure's origin shown. The text does not name a cause for an unknown test.
5. [behavior] Run `cargo test --locked -p athena-core`. A new test in crates/athena-core/src/verify.rs or run_pin_tests.rs fails on the old code. It uses a fake runner: one test fails on both base and candidate, one passes on rerun, and one fails only on the candidate. The first two are not blocking and the third is. The test asserts the classes for these three cases, not for one job.
6. [behavior] Run `cargo test --locked -p athena-context`. A brief test shows the classification text for a failed check with a retest and an unchanged brief for one without.
7. [behavior] A regression test replays the shape of the recorded jobs: a docs-only candidate with a test failing on the base, and a concurrent config/test clash where the test fails on the candidate only. The first is classified on-base and the second new. The test fails without the change.
8. [content] CHANGELOG.md has an entry that names the root cause: the check stage had no per-test rerun on base and candidate, so job-caused, already-failing and flaky failures were indistinguishable. A new decision is appended to docs/decisions.md with a Provenance bullet; no existing entry is edited.
9. [behavior] Recorded Athena checks for `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked` pass on the final tree.
10. [content] No refusal rule is added, and the number of newly refused readings is expected to be 0%, because the change only adds information. No file under .github/workflows, athena.toml or defaults.toml changes.

## Expected deliverables

- crates/athena-data/src/records.rs (modify)
- crates/athena-core/src/run/checks.rs (modify)
- crates/athena-core/src/verify.rs (modify)
- crates/athena-context/src/briefs.rs (modify)
- crates/athena-core/src/run_pin_tests.rs (modify)
- crates/athena-core/src/run/verification.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)

## Out of scope

- Re-landing the earlier jobs' candidates: the auditor role (20261017-044408-wcwy), docs/ontology.toml (20261017-182453-a5sf) and the run/producer.rs split (20261026-232434-6wfq) are dropped
- A new admission-time refusal rule, or one that stops a job on a failing check
- Changing athena.toml, defaults.toml or workflows
- Running the full suite on the base at admission: the existing baseline already does this
- Prompt file edits

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criteria check the classification of real failure shapes, not that fields exist.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: fmt, clippy and test criterion on the final tree.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: Fixed at the check stage that lacked the per-test base/candidate comparison.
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
- 15 cases in 13 jobs:
> Title: landing-push-403-after-branch-rebuild-leaves-local-diverged-from-remote-the person running Athena-merges-by-hand
> Prevention: Make the push of the rebuilt working branch part of landing. First merge or fetch the remote branch history. Then push, and confirm that the remote head contains the landed commit. If the push fails, record a visible "landed locally, not pushed" state and report it in athena status. Do not mark the ...
- 13 cases in 13 jobs:
> Title: design-ignores-existing-code-caught-only-at-final-verdict
> Prevention: Add a required design-job step before the note is finished: every claim about what the code or host does (a refusal, a conflict, a race outcome) must name the code path or ref semantics that produces it, and a critic must check each such claim against the landing code. Each rule the note changes mus...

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

- path: <state>/jobs/20261217-194045-vtsm/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261217-194045-vtsm/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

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
Criterion 6: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 7: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 8: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 9: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 10: a named file or diff line: cite the path, and the diff line, that shows it.

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

crates/athena-core/src/run/checks.rs has a retest step that, for each blocking failed check with named failed_tests, reruns only those tests once on the candidate tree and once on the base commit. A failed_tests entry '<binary> (did not finish)' is not rerun and is classified unknown.
crates/athena-data/src/records.rs adds an optional, skip-if-empty `retest` field on CheckRun holding, per test, one of: new (fails on candidate, passes on base), on-base (fails on both), flaky (passes on rerun), unknown. The field is `#[serde(default)]`, so older records still parse. A round-trip unit test in records.rs covers it, and `check_record_file` accepts a baseline.json and checks record that carries the field.
crates/athena-core/src/verify.rs: `is_pre_existing` and `failure_split` use the retest classification. A test classed flaky or on-base does not block the verdict, and a test classed new always blocks. A test with no retest result behaves exactly as before.
crates/athena-context/src/briefs.rs: the verifier brief renders the per-test classification beside each failed check, so criteria are judged with the failure's origin shown. The text does not name a cause for an unknown test.
Run `cargo test --locked -p athena-core`. A new test in crates/athena-core/src/verify.rs or run_pin_tests.rs fails on the old code. It uses a fake runner: one test fails on both base and candidate, one passes on rerun, and one fails only on the candidate. The first two are not blocking and the third is. The test asserts the classes for these three cases, not for one job.
Run `cargo test --locked -p athena-context`. A brief test shows the classification text for a failed check with a retest and an unchanged brief for one without.
A regression test replays the shape of the recorded jobs: a docs-only candidate with a test failing on the base, and a concurrent config/test clash where the test fails on the candidate only. The first is classified on-base and the second new. The test fails without the change.
CHANGELOG.md has an entry that names the root cause: the check stage had no per-test rerun on base and candidate, so job-caused, already-failing and flaky failures were indistinguishable. A new decision is appended to docs/decisions.md with a Provenance bullet; no existing entry is edited.
Recorded Athena checks for `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked` pass on the final tree.
No refusal rule is added, and the number of newly refused readings is expected to be 0%, because the change only adds information. No file under .github/workflows, athena.toml or defaults.toml changes.

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
