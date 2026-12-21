# Job 20261221-021242-9tde: Show cited jobs' recorded deliverables in the reader's referenced-jobs

## Request (verbatim)

> Priority: normal
> 
> Fix the root cause of a repeated failure: The reading cited past jobs by id but nothing resolved those ids to their recorded deliverables befo
> 
> The same cause has produced failures in more than one job. Find the cause where it originates and fix it there, so the whole class is prevented; do not work around one instance.
> 
> First ask what information the failing stage lacked, and change the code so that information is given to it: in its brief, in the system facts it is shown, or in the inputs its reader receives. Prefer this over any rule that refuses work.
> 
> A refusal rule is allowed only when giving the stage that information cannot prevent the failure. A request that adds one must state the expected share of past accepted readings the rule would refuse.
> 
> Failure class: new-size-rule-fixtures-invented-not-taken-from-recorded-failed-jobs (20261109-090758-mrgx)
> Cause: The reading cited past jobs by id but nothing resolved those ids to their recorded deliverables before the reading was accepted. The thresholds (3 groups, 30 deliverables) and the test fixture were then built from an assumed shape. Nothing ...
> Seen 5 time(s) in 5 jobs. The introspections that record it:
> Introspection 20261109-090744-yxah (job 20261109-075120-7zqw); prevention it proposed: When a request or reading adds a refusal rule that cites past jobs, Athena should resolve each cited job id to its recorded reading and deliverables at reading time. The criteria should then require the rule's test to load those recorded sh...
> Introspection 20261110-124233-20rr (job 20261029-111121-fzx0); prevention it proposed: Add a code check that runs any new reading-refusal or matching rule over the recorded past requests and accepted readings, with the old and new builds, before the producer finishes. It reports newly refused readings that cover all bullets a...
> Introspection 20261110-144807-kchg (job 20261110-124307-bn3c); prevention it proposed: Make a replay over the recorded real requests a required step of any job that adds or changes a refusal or matching rule. The step runs the old and new builds over all recorded requests and writes a record with the measured newly-refused co...
> Introspection 20261214-205158-hn30 (job 20261108-083542-0bkk); prevention it proposed: For any new refusal or splitting rule that cites incidents, the corpus fixtures must be loaded from the recorded request text of those jobs (with job ids), not rewritten. A test must assert that each recorded incident is refused or split, a...
> Introspection 20261215-184528-xh9x (job 20261109-095039-c6ce); prevention it proposed: Add a check that any criterion naming a recorded job must be satisfied by a test that loads that job's real records, copied verbatim as a fixture, and that fails if the fixture is edited. That is the same cause as the earlier case 20261214-...
> 
> Acceptance:
> - The root cause is named in the change description and fixed where it originates, not at one instance
> - A test fails without the change and passes with it, for the cause and not only for one job
> - fmt, clippy and test pass
> 
> Files: crates/

## Reading (accepted by the user)

Root cause: the reader's "Referenced jobs" section prints only each cited job's request and findings, though EarlierAttempt already carries its recorded reading summary, criteria, deliverables, out-of-scope and changed files, so a new rule cited to past jobs is built on an assumed shape. Fix it where the brief is built (athena-context reader.rs) by rendering those recorded fields for every cited job, with a note to take fixtures from them; no new refusal rule. Retried jobs 20261109-075120-7zqw, 20261029-111121-fzx0 and 20261110-124307-bn3c had refusal-rule candidates, which are dropped as a different approach.

Assumptions:
- Goal: the reader (and so the producer and verifier who judge its reading) sees what cited past jobs actually changed before it writes criteria or fixtures. Audience: Athena's readers and the maintainers judging rules built from past incidents.
- Code survey: read crates/athena-context/src/briefs/reader.rs (referenced_jobs_section at ~615 prints only job, request and findings; EarlierAttempt at ~40 already holds reading_summary, reading_criteria, reading_deliverables, reading_out_of_scope, changed_files), crates/athena-core/src/reading/topics.rs (referenced_jobs at ~533 fills EarlierAttempt through carry() for jobs cited by full id; entry is reading.rs ~656), and crates/athena-context/src/briefs.rs tests at ~5816-6005. No record or data file is added, so check_record_file, AnyRecord and round-trip tests are not touched; the property is measured directly on the rendered brief string.
- Existing code: extends crates/athena-context/src/briefs/reader.rs referenced_jobs_section and reuses the retry section's rendering of EarlierAttempt fields in the same file; no new data is carried because carry() already fills these fields.
- Prefer-information default applies: no refusal rule is added, so no share of refused past readings is estimated; the reader prompt (2 tokens left) is not edited, the guidance lives in the brief text built in code.
- The three listed jobs' rejected candidates are not kept: their changed files crates/athena-core/src/reading.rs, reading/checks.rs, reading/coverage.rs, tests/refusal_corpus.rs, crates/athena-agent/src/fake.rs and crates/athena-cli/tests/drain.rs are excluded.

## Acceptance criteria

1. [content] In crates/athena-context/src/briefs/reader.rs, referenced_jobs_section renders, for each cited job, its recorded reading summary, criteria, deliverables (reading_deliverables), out-of-scope items and changed files, in addition to request and findings, and tells the reader to take fixtures and size or shape claims from them rather than assume them.
2. [behavior] Run `cargo test -p athena-context`: a new test builds ReaderInputs whose request only cites a job by id (not a retry) with recorded deliverables, and asserts the reader brief contains each of those deliverable paths and its criteria; the test fails on the code before the change (no deliverables printed) and passes after, and it covers any cited job, not one id.
3. [behavior] Run `cargo test -p athena-context` and `cargo test -p athena-cli --test lifecycle`: the existing referenced-jobs tests still pass, and a job with no recorded reading still renders without the new subsections (no empty headings).
4. [content] The change description in CHANGELOG.md (Unreleased) names the root cause: cited job ids reached the reader without their recorded deliverables, so new rules and fixtures were built from an assumed shape; and the fix is information given to the reader, with no new refusal rule.
5. [content] Jobs 20261109-075120-7zqw, 20261029-111121-fzx0 and 20261110-124307-bn3c are addressed by dropping their refusal-rule candidates (check_job_size, check_request_coverage, check_reading_coverage and their fixtures, fake.rs and drain.rs edits) in favour of this input-side fix; their findings of invented fixtures no longer apply because the reader now sees recorded shapes. CHANGELOG.md is kept as a deliverable.
6. [behavior] Run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test`; Athena's recorded checks on the final tree pass.

## Expected deliverables

- crates/athena-context/src/briefs/reader.rs (modify)
- crates/athena-context/src/briefs.rs (modify)
- CHANGELOG.md (modify)
- crates/athena-cli/tests/lifecycle.rs (modify)

## Out of scope

- Any new refusal or matching rule, replay harness or size/coverage check: dropped candidates of jobs 20261109-075120-7zqw, 20261029-111121-fzx0 and 20261110-124307-bn3c, including crates/athena-core/src/reading.rs, crates/athena-core/src/reading/checks.rs, crates/athena-core/src/reading/coverage.rs and crates/athena-core/tests/refusal_corpus.rs
- crates/athena-agent/src/fake.rs and crates/athena-cli/tests/drain.rs edits from job 20261029-111121-fzx0 and 20261110-124307-bn3c
- Reader prompt files (2 tokens headroom), athena.toml, defaults.toml and .github/workflows
- Changing which jobs are carried (MAX_REFERENCED_JOBS, referenced_jobs selection)

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: A behavior criterion checks the rendered brief contains cited jobs' recorded deliverables, failing without the change.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: fmt, clippy and test criterion included.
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
- 17 cases in 10 jobs:
> Title: untracked-long-run-killed-by-container-reclaim
> Prevention: Run the drain under a supervised lifecycle that survives container restarts. On startup it would detect an unfinished drain, mark the interrupted job as interrupted, and re-queue it with its original priority. It would compute the remaining daily budget from the spend records, so no one types a figu...

43 more qualifying classes are left out.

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

- path: <state>/jobs/20261221-021242-9tde/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261221-021242-9tde/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## What the verifier sees

The verifier sees only the candidate diff, in a fresh snapshot. It does not see your commands, output, or reasoning. Evidence for a behavior criterion must cite commands the verifier can run itself in that snapshot; your own git status and git diff runs do not count as evidence. Commit hashes made during verification do not exist in the real history, so never pin or cite a commit hash made during verification in code, docs, or design-revision text (BRIEF.md included); describe the content instead. The one exception is the pinned instance: when the brief has a "Pinned source" section, cite its url, ref and SHA as given.

## Make your evidence checkable

Every acceptance criterion must be checkable from the snapshot, the diff or the commands the verifier runs, never from the producer's report or change description, which the verifier does not see. Prefer a test in your change that shows the property. Add a new file for evidence only when a deliverable or a criterion names it. Your report is still where you state what you ran or read; the rule only means the verifier does not rely on it. If a criterion can be shown only from your report, report it unmet and begin its evidence with `not checkable by the verifier`; do not invent a file.

## How the verifier checks each criterion

The verifier sees only the diff and the commands it runs itself. Before you report, check each criterion yourself the way its line below says, and give that evidence in its criteria_check entry. This is guidance: nothing here refuses or holds your work.

Criterion 1: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 2: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 3: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 4: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 5: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 6: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

In crates/athena-context/src/briefs/reader.rs, referenced_jobs_section renders, for each cited job, its recorded reading summary, criteria, deliverables (reading_deliverables), out-of-scope items and changed files, in addition to request and findings, and tells the reader to take fixtures and size or shape claims from them rather than assume them.
Run `cargo test -p athena-context`: a new test builds ReaderInputs whose request only cites a job by id (not a retry) with recorded deliverables, and asserts the reader brief contains each of those deliverable paths and its criteria; the test fails on the code before the change (no deliverables printed) and passes after, and it covers any cited job, not one id.
Run `cargo test -p athena-context` and `cargo test -p athena-cli --test lifecycle`: the existing referenced-jobs tests still pass, and a job with no recorded reading still renders without the new subsections (no empty headings).
The change description in CHANGELOG.md (Unreleased) names the root cause: cited job ids reached the reader without their recorded deliverables, so new rules and fixtures were built from an assumed shape; and the fix is information given to the reader, with no new refusal rule.
Jobs 20261109-075120-7zqw, 20261029-111121-fzx0 and 20261110-124307-bn3c are addressed by dropping their refusal-rule candidates (check_job_size, check_request_coverage, check_reading_coverage and their fixtures, fake.rs and drain.rs edits) in favour of this input-side fix; their findings of invented fixtures no longer apply because the reader now sees recorded shapes. CHANGELOG.md is kept as a deliverable.
Run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test`; Athena's recorded checks on the final tree pass.

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
