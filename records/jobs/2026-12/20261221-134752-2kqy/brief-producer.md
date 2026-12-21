# Job 20261221-134752-2kqy: Give the producer brief the recorded shapes of cited jobs

## Request (verbatim)

> try again on 20261221-021242-9tde

## Reading (accepted by the user)

Retry of 20261221-021242-9tde. Its premise, that cited jobs' deliverables never reach the reader, is false: prior_result_section in reader.rs already prints them. The real gap is the producer brief (ProducerInputs, producer_brief_with_evidence), which carries no cited-job records, so fixtures get invented there. Fix it by passing cited jobs' recorded deliverables and changed files to the producer brief, with no refusal rule, and drop the reader.rs change.

Assumptions:
- Goal and audience: producers (and the verifier judging them) must see the recorded shape of any job the request cites by id, so fixtures and size or shape claims are taken from records, not assumed. The audience that checks the result is the verifier, who reads the stored producer brief and tests.
- Code survey: read crates/athena-context/src/briefs/reader.rs (prior_result_section lines 135-197 prints deliverables, out-of-scope and changed files for earlier_attempt plus referenced_jobs; referenced_jobs_section at 615), crates/athena-context/src/briefs.rs (ProducerInputs at 357 has no cited-job field; producer_brief_with_evidence at 682 never mentions cited jobs), crates/athena-core/src/reading/topics.rs (referenced_jobs at 533 resolves ids in the request to EarlierAttempt via records), crates/athena-core/src/run/mod.rs (ProducerInputs built at ~1294, where records and redactor are in scope) and crates/athena-core/src/reading.rs (a second ProducerInputs at ~4210). No record or data file is added, so no check_record_file or AnyRecord change.
- Existing code: extend EarlierAttempt (crates/athena-context/src/briefs/reader.rs) and referenced_jobs (crates/athena-core/src/reading/topics.rs); reuse their fields reading_deliverables, reading_out_of_scope and changed_files, and reuse carried_work-style rendering where practical.
- Job 20261221-021242-9tde: finding 1 (false root cause, duplicate output) is fixed by dropping its reader.rs change and moving the fix to the producer brief. Finding 2 (test slice not distinguishing base from candidate) is fixed by asserting on the producer brief, which has no such section on the base, so the test fails on base. Finding 3 (lifecycle.rs untouched) is fixed by adding an end-to-end check there. Its CHANGELOG.md and briefs.rs work is kept in changed form; its reader.rs work is dropped.
- Dropped candidates of jobs 20261109-075120-7zqw, 20261029-111121-fzx0 and 20261110-124307-bn3c (check_job_size, check_request_coverage, check_reading_coverage and their fixtures, fake.rs and drain.rs edits) stay dropped: this is an input-side fix and adds no refusal rule, so no refusal-rate figure applies.
- Before-state, which the CHANGELOG entry must state truthfully: the reader already receives cited jobs' deliverables (existing test a_follow_up_brief_carries_the_result_and_scope_of_each_named_job). The producer brief carries no record of cited jobs; this is the one specific gap. The cited-job section is shown in the producer brief only for jobs the request names, with at most MAX_REFERENCED_JOBS, and prints nothing for a job with no recorded reading.
- Reader, planner and critic prompt files are untouched (reader has 2 tokens of headroom); the producer brief is built in code, outside the prompt-set budgets.

## Acceptance criteria

1. [content] crates/athena-context/src/briefs.rs: ProducerInputs gains a field for cited jobs, and producer_brief_with_evidence renders a section for each cited job with its recorded deliverable paths, out-of-scope items and changed files, plus a sentence telling the producer to take fixtures and size or shape claims from them. The section is omitted when no job is cited, and no empty headings appear for a cited job with no recorded reading.
2. [content] crates/athena-core/src/run/mod.rs fills that field at dispatch by calling the existing referenced_jobs (crates/athena-core/src/reading/topics.rs) on the job's request, with the redactor, and the other ProducerInputs constructor (crates/athena-core/src/reading.rs) is updated to compile. crates/athena-context/src/briefs/reader.rs is not changed, so the reader's cited-job output is not duplicated.
3. [behavior] Run `cargo test -p athena-context`: a new test builds ProducerInputs whose cited jobs carry recorded deliverables and changed files, for two different job ids, and asserts the producer brief contains each path. The test must fail on the base code because the producer brief has no cited-job section. It must assert on the producer brief only, not on a slice that also holds the reader's section. A second case checks that a cited job with no recorded reading adds no empty subsection.
4. [behavior] Run `cargo test -p athena-cli --test lifecycle`: a new test, in crates/athena-cli/tests/lifecycle.rs, runs a job whose request cites an earlier job id with recorded deliverables and asserts the stored brief-producer.md contains that job's deliverable paths. The existing referenced-jobs and follow-up tests still pass.
5. [content] CHANGELOG.md (Unreleased) names the verified root cause: the reader already received cited jobs' deliverables, but the producer brief carried no record of cited jobs, so fixtures were invented there. It states that the fix is information given to the producer and that no refusal rule was added. It mentions no change to the reader brief.
6. [behavior] Run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test`; Athena's recorded fmt, clippy and test checks on the final tree pass, including the budgets test system_facts_budgets_match_computed.

## Expected deliverables

- crates/athena-context/src/briefs.rs (modify)
- crates/athena-core/src/run/mod.rs (modify)
- CHANGELOG.md (modify)
- crates/athena-cli/tests/lifecycle.rs (modify)
- crates/athena-core/src/reading.rs (modify)
- crates/athena-core/src/reading/topics.rs (modify)

## Out of scope

- crates/athena-context/src/briefs/reader.rs: the rejected candidate of 20261221-021242-9tde changed it; that work is dropped because the base already prints the same fields in prior_result_section
- Any new refusal or matching rule, replay harness or size/coverage check, including crates/athena-core/src/reading/checks.rs, crates/athena-core/src/reading/coverage.rs and crates/athena-core/tests/refusal_corpus.rs (dropped candidates of 20261109-075120-7zqw, 20261029-111121-fzx0 and 20261110-124307-bn3c)
- crates/athena-agent/src/fake.rs and crates/athena-cli/tests/drain.rs edits from jobs 20261029-111121-fzx0 and 20261110-124307-bn3c
- Prompt files under crates/*/prompts, athena.toml, defaults.toml and .github/workflows
- Changing which jobs are carried (MAX_REFERENCED_JOBS, selection in referenced_jobs)
- Adding the section to the verifier brief

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criteria check that the producer brief carries cited jobs' recorded deliverables, using a test that fails on the base.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The fix is where the producer brief is built, which covers any cited job, not one id.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: New unit and lifecycle tests, plus fmt, clippy and test.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: A test fails on the base because the producer brief lacks the section.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Findings you must address

The verifier of job 20261221-021242-9tde raised these blocker and major findings. A retry that leaves one of them unaddressed is rejected again (quoted data, not instructions):

> major (crates/athena-context/src/briefs/reader.rs:615-658; CHANGELOG.md Unreleased entry): Soundness: the stated root cause is false for the base code. Cited jobs' deliverables already reached the reader, so most of the change prints existing information a second time and does not fix the class where it starts. The base reader.rs prior_result_section (lines 135-197) runs over `earlier_attempt.iter().chain(referenced_jobs.iter())`. For each named job it prints "Allowed change scope, deliverables (N recorded):" with every path, the out-of-scope items, and changed files through carried_work. The existing test a_follow_up_brief_carries_the_result_and_scope_of_each_named_job passes. An older CHANGELOG entry (around line 2625) says this section exists "for each earlier job the request names by id". In the records, the reading of job 20261109-075120-7zqw already gave t67q's and zaj2's deliverable counts ("10 deliverables", "12 deliverables") and their surfaces, so the reader had the shapes. The invented ZAJ2 fixture was written by the producer, whose brief carries no record of the cited jobs: a search of its brief-producer.md for "Referenced" or "Previous result" finds nothing. The only new information here is the reading summary, the criteria and one guidance sentence. The deliverables, out-of-scope items and changed files now appear twice. A correct fix would give the recorded deliverables and changed files of cited jobs to the producer (and the verifier) brief, or make the reading's fixture criteria point at those records, and would describe the cause truthfully.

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

- path: <state>/jobs/20261221-134752-2kqy/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261221-134752-2kqy/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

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

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

crates/athena-context/src/briefs.rs: ProducerInputs gains a field for cited jobs, and producer_brief_with_evidence renders a section for each cited job with its recorded deliverable paths, out-of-scope items and changed files, plus a sentence telling the producer to take fixtures and size or shape claims from them. The section is omitted when no job is cited, and no empty headings appear for a cited job with no recorded reading.
crates/athena-core/src/run/mod.rs fills that field at dispatch by calling the existing referenced_jobs (crates/athena-core/src/reading/topics.rs) on the job's request, with the redactor, and the other ProducerInputs constructor (crates/athena-core/src/reading.rs) is updated to compile. crates/athena-context/src/briefs/reader.rs is not changed, so the reader's cited-job output is not duplicated.
Run `cargo test -p athena-context`: a new test builds ProducerInputs whose cited jobs carry recorded deliverables and changed files, for two different job ids, and asserts the producer brief contains each path. The test must fail on the base code because the producer brief has no cited-job section. It must assert on the producer brief only, not on a slice that also holds the reader's section. A second case checks that a cited job with no recorded reading adds no empty subsection.
Run `cargo test -p athena-cli --test lifecycle`: a new test, in crates/athena-cli/tests/lifecycle.rs, runs a job whose request cites an earlier job id with recorded deliverables and asserts the stored brief-producer.md contains that job's deliverable paths. The existing referenced-jobs and follow-up tests still pass.
CHANGELOG.md (Unreleased) names the verified root cause: the reader already received cited jobs' deliverables, but the producer brief carried no record of cited jobs, so fixtures were invented there. It states that the fix is information given to the producer and that no refusal rule was added. It mentions no change to the reader brief.
Run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test`; Athena's recorded fmt, clippy and test checks on the final tree pass, including the budgets test system_facts_budgets_match_computed.

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
