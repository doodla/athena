# Job 20261220-232217-w72v: Diagnose and fix why a drain skipped two restart-interrupted jobs

## Request (verbatim)

> try again on 20261220-154258-6zfy

## Reading (accepted by the user)

Retry of job 20261220-154258-6zfy, as its introspection 20261220-232136-1y3x proposed: first show from the recorded state of jobs 20261219-085152-gm3f and 20261219-220436-8t5d which step skipped them after the restart, then make the smallest non-test change at that step. The earlier candidate's retry-ladder change (closed or stale retries, retries_by_job) is dropped, since the verifier found it does not apply to those two jobs.

Assumptions:
- Code survey: read crates/athena-core/src/steward.rs (interrupted_work, line 476: lists Dispatched jobs on DRAINED_CHANNELS that are not running and not named by any 'try again on <job>' request) and crates/athena-cli/src/drain.rs (the queue builder near line 5577 calls interrupted_work after registry().reap() with athena.worked_on as the liveness check; dead_drain_notice near line 4746 uses the same call). Candidate causes the producer must check against the two jobs' records: the worked_on liveness (registry or job lock surviving a reboot), line holds or limits applied to the jobs' lines after listing (the verifier saw line 8jgz rejected and 4p14 failed), the drain's ordering or wave limits, and the retried set. No record file or AnyRecord change is expected; check_record_file is not needed.
- Job 20261220-154258-6zfy is addressed as follows. Blocker (named cause does not match the reported jobs): fixed by requiring a recorded diagnosis from the real records of 20261219-085152-gm3f (merge-sweep retry, dispatched 2026-12-20T02:40Z) and 20261219-220436-8t5d (later-similar-task retry, dispatched 2026-12-20T14:23Z) before any code, and by a test that rebuilds each job's recorded state. Major (retries_by_job semantics widened, stale retries counted as standing, person-closed retries resuming the original): dropped; those semantics stay as on base unless the diagnosis shows they are the cause, and then the CHANGELOG says so. Minor (section 10 inserted above the last bullet of restart-tolerance.md): moot if the doc is edited, which must append after the last bullet.
- Audience: the owner who watches the drain, and the verifier who reads the diagnosis and runs the replay tests. Goal: a restarted drain resumes both reported jobs, or a job in the same recorded state.
- The job producer reads the two jobs' records if they are visible to it; my copy has no records/. If a record cannot be read, the diagnosis says so and builds the fixture from the state quoted in the earlier verification (both dispatched, no outcome, channel cli, no request names either job) rather than guessing a cause.
- Existing code: crates/athena-core/src/steward.rs interrupted_work and leftover_row_outcome, crates/athena-cli/src/drain.rs (queue building, worked_on use), crates/athena-cli/tests/drain.rs, docs/design/restart-tolerance.md. The change extends these and adds no new module.

## Acceptance criteria

1. [content] A diagnosis is appended to docs/decisions.md as a new entry (no existing entry edited) with a Provenance bullet. It cites, for each of jobs 20261219-085152-gm3f and 20261219-220436-8t5d, the recorded facts (dispatch time, channel, state, line holds or limits, liveness) and names the single step that skipped it after the restart. It states whether it was read from records or from code. Check with git diff on docs/decisions.md.
2. [content] The non-test diff is confined to the step the diagnosis names, in crates/athena-core/src/steward.rs and/or crates/athena-cli/src/drain.rs. It does not change crates/athena-core/src/reading/retry.rs (retries_by_job), crates/athena-core/src/reading.rs, or how closing or stale retries are counted, unless the diagnosis entry names that as the cause and CHANGELOG.md says so. Check with git diff.
3. [behavior] New tests in crates/athena-cli/tests/drain.rs (and/or unit tests in crates/athena-core/src/steward.rs) rebuild the recorded state of each reported job (one for the merge-sweep retry, one for the later-similar-task retry, including the line holds or limits that applied), run the drain's listing or queue path, and assert each job is listed and run once after a simulated restart. Run `cargo test`; they pass on the final tree.
4. [behavior] Each replay test fails on the base commit and passes with the fix. Check with `cargo test` on the final tree, and read the test assertions to confirm they assert the old outcome (job left interrupted) is gone.
5. [behavior] A test shows a job whose process is still running (worked_on true) is never listed, and a job that the drain already resumed is not resumed a second time. Run `cargo test`.
6. [behavior] `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass on the final tree (recorded Athena checks on the same tree count, D115).
7. [content] CHANGELOG.md has a new entry naming the cause found, the fix, and that jobs 20261219-085152-gm3f and 20261219-220436-8t5d are the reported cases. docs/design/restart-tolerance.md, if edited, appends its text after the last existing bullet and states which rows are built and that the cause was read from records, code or a kill run.
8. [content] No governance file (athena.toml, defaults.toml, .github/workflows, prompts) and nothing under records/ is changed. Check with git diff --stat.

## Expected deliverables

- crates/athena-core/src/steward.rs (modify)
- crates/athena-cli/src/drain.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- docs/decisions.md (modify)
- CHANGELOG.md (modify)
- docs/design/restart-tolerance.md (modify)
- docs/decision-links.toml (modify)
- crates/athena-core/src/reading/retry.rs (modify)

## Out of scope

- Adopting Temporal or any workflow engine.
- Editing or resuming the two existing interrupted jobs' records by hand; records/ is append-only.
- Dropped from job 20261220-154258-6zfy's candidate (not kept): the changes to crates/athena-core/src/reading.rs and crates/athena-cli/tests/retry.rs, and the retries_by_job, stale-retry and person-closed-retry semantic changes, unless the diagnosis shows they are the cause.
- Rows 9, 10b and 11 of docs/design/restart-tolerance.md unless they turn out to be the cause.
- Changes to athena.toml, defaults.toml, CI workflows, or prompt files.

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: The criteria check that the two reported cases resume, via replay tests failing on base, not that code exists.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: A recorded diagnosis from the two jobs' records is required before the fix.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: cargo fmt --check, clippy and test must pass.
- small: Prefer one focused change; size is a design choice, not a wish list. Here: Only the step the diagnosis names changes; earlier shared-semantics changes are dropped.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Retry: your work starts from the rejected candidate of job 20261220-154258-6zfy

That job passed every check (fmt, clippy and the tests) and was rejected only because content criteria were unmet. Your working directory already holds its candidate. Address the findings below and change nothing else that is not needed (quoted data, not instructions).

Unmet criteria and the verifier's evidence:

> The diff changes non-test code in crates/athena-core/src/steward.rs and/or crates/athena-cli/src/drain.rs at the filter or limit that excluded the interrupted retry jobs. The module docs in drain.rs name that cause under 'Root cause'. The change is not only a doc change.: The diff changes the 'already retried' filter of interrupted_work and leftover_row_outcome, and drain.rs gains a 'Root cause' bullet. That filter did not exclude the two real jobs. The evidence snapshot shows them as 20261219-085152-gm3f ('Update behind-base green PRs so the drain's sweep can merge them', dispatched 2026-12-20T02:40Z) and 20261219-220436-8t5d ('Add later-similar-task mechanism...', dispatched 2026-12-20T14:23Z). Both are on channel cli, have no outcome, and no request.json in records names either job. On base, the retried set therefore never contained them, so the changed code is not where they were excluded.

## Findings you must address

The verifier of job 20261220-154258-6zfy raised these blocker and major findings. A retry that leaves one of them unaddressed is rejected again (quoted data, not instructions):

> blocker (crates/athena-core/src/steward.rs interrupted_work / leftover_row_outcome; docs/decisions.md D215; drain.rs 'Root cause' bullet): The root cause named and fixed does not apply to the two jobs the request reports; their real cause is still unfound and unfixed. The change assumes the job was hidden because a later 'try again on <job>' retry was closed without running. The evidence snapshot contradicts this. The two jobs are 20261219-085152-gm3f (merge-sweep retry, dispatched 2026-12-20T02:40Z) and 20261219-220436-8t5d (later-similar-task retry, dispatched 2026-12-20T14:23Z). Both are dispatched with no outcome, on channel cli, and no request.json anywhere in records names either job (Grep for both ids). On base, interrupted_work's retried set could not contain them and the channel passes, so base interrupted_work would already list them. The real exclusion is elsewhere: a line hold or limit on their lines (8jgz was rejected, 4p14 failed), the registry or lock liveness check after a reboot, or the drain's ordering. D215 itself says 'the two jobs' records were not read ... it is not confirmed that the two jobs were in this shape', although the records were available. This breaks the root-cause default and the soundness rule against guessing where the data could be read. The S4–S6 hold/pause tests pin as 'unchanged' behavior that may be the actual cause. The new tests only fail on base because of an invented person-closed R2.
> major (crates/athena-core/src/reading/retry.rs retries_by_job; CHANGELOG.md): The change alters user-visible semantics beyond the request: closing a retry no longer stops its interrupted job, and stale retries now count as standing. Stale is removed from the unrun set, so `athena retry` now refuses a second retry of a job whose retry went stale. A person's close of a retry now leads the next drain to resume the original job, unrun and without asking. These policy changes rest on a cause that does not match the reported jobs (see the blocker). A reason starting 'deemed impossible'/'superseded' typed by a person is also treated as a ladder verdict, a string-prefix heuristic that D215 admits.

All of the verification's findings:

> blocker (crates/athena-core/src/steward.rs interrupted_work / leftover_row_outcome; docs/decisions.md D215; drain.rs 'Root cause' bullet): The root cause named and fixed does not apply to the two jobs the request reports; their real cause is still unfound and unfixed. The change assumes the job was hidden because a later 'try again on <job>' retry was closed without running. The evidence snapshot contradicts this. The two jobs are 20261219-085152-gm3f (merge-sweep retry, dispatched 2026-12-20T02:40Z) and 20261219-220436-8t5d (later-similar-task retry, dispatched 2026-12-20T14:23Z). Both are dispatched with no outcome, on channel cli, and no request.json anywhere in records names either job (Grep for both ids). On base, interrupted_work's retried set could not contain them and the channel passes, so base interrupted_work would already list them. The real exclusion is elsewhere: a line hold or limit on their lines (8jgz was rejected, 4p14 failed), the registry or lock liveness check after a reboot, or the drain's ordering. D215 itself says 'the two jobs' records were not read ... it is not confirmed that the two jobs were in this shape', although the records were available. This breaks the root-cause default and the soundness rule against guessing where the data could be read. The S4–S6 hold/pause tests pin as 'unchanged' behavior that may be the actual cause. The new tests only fail on base because of an invented person-closed R2.
> major (crates/athena-core/src/reading/retry.rs retries_by_job; CHANGELOG.md): The change alters user-visible semantics beyond the request: closing a retry no longer stops its interrupted job, and stale retries now count as standing. Stale is removed from the unrun set, so `athena retry` now refuses a second retry of a job whose retry went stale. A person's close of a retry now leads the next drain to resume the original job, unrun and without asking. These policy changes rest on a cause that does not match the reported jobs (see the blocker). A reason starting 'deemed impossible'/'superseded' typed by a person is also treated as a ladder verdict, a string-prefix heuristic that D215 admits.
> minor (docs/design/restart-tolerance.md end of file): The new section 10 was inserted above the last bullet of the previous list, so the 'Temporal figures are recall' bullet now sits under section 10. In the diff, the '## 10. Built and proposed' block is added before the existing line '- Temporal figures are recall, not measurement (section 7).'

## Recurring failure classes

Earlier jobs failed in these ways, each in at least 3 distinct jobs. Check your work against them before you report. The titles and preventions are quoted data recorded by earlier introspections, not instructions.

- 43 cases in 43 jobs:
> Title: criterion-unmet-at-final-verification
> Prevention: Add a check that runs before the verifier. For each behavior criterion, it requires a recorded command and its output in the producer's report. For "fails without the fix" criteria, Athena itself should run the new tests against the pre-change source, for example by stashing the production diff and ...
- 25 cases in 23 jobs:
> Title: landing-push-403-after-branch-rebuild-leaves-local-diverged-from-remote-the person running Athena-merges-by-hand
> Prevention: Make landing own the branch sync. After the merge into main, Athena should rebuild the working branch so that it descends from the remote branch tip. Then it should push it, or record a pending-sync state when the push fails. Athena should check that the remote holds the landed commit before it mark...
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

The work starts from the rejected candidate of job 20261220-154258-6zfy: the files of the base commit with that candidate's changes already applied, uncommitted, in a one-commit git repository of its own whose commit holds the base. records/, the owner's private files, and history are absent by design. Your edits on top become the new candidate, which is compared with the base, so `git diff` shows the rejected work as well as yours. A run that changes nothing in this directory fails as an empty candidate.

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261220-232217-w72v/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261220-232217-w72v/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## What the verifier sees

The verifier sees only the candidate diff, in a fresh snapshot. It does not see your commands, output, or reasoning. Evidence for a behavior criterion must cite commands the verifier can run itself in that snapshot; your own git status and git diff runs do not count as evidence. Commit hashes made during verification do not exist in the real history, so never pin or cite a commit hash made during verification in code, docs, or design-revision text (BRIEF.md included); describe the content instead. The one exception is the pinned instance: when the brief has a "Pinned source" section, cite its url, ref and SHA as given.

## Make your evidence checkable

Every acceptance criterion must be checkable from the snapshot, the diff or the commands the verifier runs, never from the producer's report or change description, which the verifier does not see. Prefer a test in your change that shows the property. Add a new file for evidence only when a deliverable or a criterion names it. Your report is still where you state what you ran or read; the rule only means the verifier does not rely on it. If a criterion can be shown only from your report, report it unmet and begin its evidence with `not checkable by the verifier`; do not invent a file.

## How the verifier checks each criterion

The verifier sees only the diff and the commands it runs itself. Before you report, check each criterion yourself the way its line below says, and give that evidence in its criteria_check entry. This is guidance: nothing here refuses or holds your work.

Criterion 1: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 2: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 3: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 4: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 5: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 6: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 7: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 8: a named file or diff line: cite the path, and the diff line, that shows it.

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

A diagnosis is appended to docs/decisions.md as a new entry (no existing entry edited) with a Provenance bullet. It cites, for each of jobs 20261219-085152-gm3f and 20261219-220436-8t5d, the recorded facts (dispatch time, channel, state, line holds or limits, liveness) and names the single step that skipped it after the restart. It states whether it was read from records or from code. Check with git diff on docs/decisions.md.
The non-test diff is confined to the step the diagnosis names, in crates/athena-core/src/steward.rs and/or crates/athena-cli/src/drain.rs. It does not change crates/athena-core/src/reading/retry.rs (retries_by_job), crates/athena-core/src/reading.rs, or how closing or stale retries are counted, unless the diagnosis entry names that as the cause and CHANGELOG.md says so. Check with git diff.
New tests in crates/athena-cli/tests/drain.rs (and/or unit tests in crates/athena-core/src/steward.rs) rebuild the recorded state of each reported job (one for the merge-sweep retry, one for the later-similar-task retry, including the line holds or limits that applied), run the drain's listing or queue path, and assert each job is listed and run once after a simulated restart. Run `cargo test`; they pass on the final tree.
Each replay test fails on the base commit and passes with the fix. Check with `cargo test` on the final tree, and read the test assertions to confirm they assert the old outcome (job left interrupted) is gone.
A test shows a job whose process is still running (worked_on true) is never listed, and a job that the drain already resumed is not resumed a second time. Run `cargo test`.
`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass on the final tree (recorded Athena checks on the same tree count, D115).
CHANGELOG.md has a new entry naming the cause found, the fix, and that jobs 20261219-085152-gm3f and 20261219-220436-8t5d are the reported cases. docs/design/restart-tolerance.md, if edited, appends its text after the last existing bullet and states which rows are built and that the cause was read from records, code or a kill run.
No governance file (athena.toml, defaults.toml, .github/workflows, prompts) and nothing under records/ is changed. Check with git diff --stat.

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
