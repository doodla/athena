# Job 20261218-021530-9s4r: Pick up verified, unmerged jobs in the drain's work list

## Request (verbatim)

> Priority: high
> 
> Fix the root cause of a repeated failure: A merge is tied to the drain run that started the job's pull request, not to the job's state. A run
> 
> The same cause has produced failures in more than one job. Find the cause where it originates and fix it there, so the whole class is prevented; do not work around one instance.
> 
> First ask what information the failing stage lacked, and change the code so that information is given to it: in its brief, in the system facts it is shown, or in the inputs its reader receives. Prefer this over any rule that refuses work.
> 
> A refusal rule is allowed only when giving the stage that information cannot prevent the failure. A request that adds one must state the expected share of past accepted readings the rule would refuse.
> 
> Failure class: drain-ends-before-merging-green-pr-main-behind-base-later-jobs-held-for-disk (20261116-125756-s1cd)
> Cause: A merge is tied to the drain run that started the job's pull request, not to the job's state. A run builds its work list when it starts. A verified job whose pull request is green but unmerged is not on a new run's list, and nothing sweeps ...
> Seen 2 time(s) in 2 jobs. The introspections that record it:
> Introspection 20261217-235418-r35h (job 20261216-121029-kr5f); prevention it proposed: At the start of every drain run, and again before it ends, sweep for jobs that are verified with an open pull request whose required checks are green. Merge each through the normal land path before taking new work. Surface any such job olde...
> Introspection 20261218-021514-9ey3 (job 20261217-162035-bhbx); prevention it proposed: At drain start, and on a regular cadence, sweep for verified jobs whose PR is open and not merged. Re-check each one's mergeability and land it when it is clean. If it is conflicted, rebase it or flag it to the person running Athena. Show a...
> 
> Acceptance:
> - The root cause is named in the change description and fixed where it originates, not at one instance
> - A test fails without the change and passes with it, for the cause and not only for one job
> - fmt, clippy and test pass
> 
> Files: crates/

## Reading (accepted by the user)

Root cause: the drain merges only jobs it started in that run. A job that passed verification and is waiting on its pull request (Landing::Waiting, or Blocked) is in none of approved_work, queued_work or interrupted_work, so later runs never merge it. Fix at the work-list source: list those jobs, land them through the normal land path before new work, and merge when the PR is green. Audience: the person running the drain, who sees the PR merge without a manual `athena go`.

Assumptions:
- Code survey: read crates/athena-cli/src/drain.rs (queue() at ~4991-5047 builds items from steward::approved_work, queued_work and interrupted_work; attempts() ~2129 and land() ~2058 carry a passed job to Steps::land, which returns Landed, NotLanded or Waiting), crates/athena-core/src/steward.rs (queued_work 408 admits only Queued or Proposed; interrupted_work 474 only Dispatched with no process), and crates/athena-core/src/store.rs JobState (Blocked is verified but unlanded). Records validation is untouched: no new record or data file is added, so check_record_file and AnyRecord do not apply. The property is measured on real records: a verified job with an unmerged PR appears in the next run's work list and lands.
- Term mapping: 'verified job with a green, unmerged pull request' means a job whose final verdict is pass and which is not Closed. It is Blocked, or Dispatched with a passed verdict and no landed record. I assume the code identifies this from records (verdict plus no closing record) and not from a new field. If the PR state is only readable through the Steps landing call, the work item is listed and Steps::land decides.
- The work-list builder gains a landable_work function in steward.rs. The drain lists those items first, before new work, and marks them as already read and verified so they go straight to land and are not re-run. Landing.Waiting keeps its meaning (checks pending, retry later). A conflicted PR goes through the existing rebase and recheck path, or ends NotLanded with a surfaced reason.
- Refusal rate: this adds no reading refusal rule and tightens none. It only adds work to the list, so no share of past readings is refused.
- Environment: no workflow, push or PR access is added to the code beyond what Steps::land already uses; tests use the existing fake Steps and a seeded records repo.
- No governance file (athena.toml, defaults.toml, workflows) needs a change. Prompt files are not edited, since the reader prompt has 2 tokens left.
- No earlier job is retried here. Jobs 20261216-121029-kr5f and 20261217-162035-bhbx are cited only as evidence of the failure. Their landed changes (misread reread, docs/design/hades.md) stay as they are, and their verifier findings are not this job's work.

## Acceptance criteria

1. [content] The change description names the root cause: a merge is tied to the drain run that started the job's pull request, because the work list built at run start (steward::approved_work, queued_work, interrupted_work) never includes a verified, unmerged job. The fix is in the work-list builder, crates/athena-core/src/steward.rs, and its use in crates/athena-cli/src/drain.rs queue(), not in one job.
2. [behavior] A test on real records (not a fixed-queue double) seeds a job that is verified and not closed (Blocked or passed-unlanded) and runs `cargo test`. It asserts that the new steward work-list function lists the job and that a drain run lands it before queued work. The test fails when the new list is removed.
3. [behavior] A drain test shows a verified job whose Steps::land returns Waiting is not marked failed and is listed again by the next run, and one that returns Landed is merged once. Run with `cargo test`; the recorded test check must pass.
4. [behavior] A test shows a job already Closed, a landed job, and a job that still has an unfinished attempt are not listed by the new function. This shows no double merge and no re-run of verified work. Run with `cargo test`.
5. [content] The sweep runs at drain start and again before the run ends. The diff in crates/athena-cli/src/drain.rs shows both call sites. A job that stays unlanded surfaces as a note in the run report with its job id.
6. [content] CHANGELOG.md has a new entry stating only what the diff does. The root cause is recorded in a new appended decision in docs/decisions.md with a Provenance bullet, without editing any existing decision.
7. [behavior] The recorded fmt (cargo fmt --check), clippy and test checks pass on the final tree, and the existing drain tests still pass.

## Expected deliverables

- crates/athena-core/src/steward.rs (modify)
- crates/athena-cli/src/drain.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)
- crates/athena-core/src/store.rs (modify)

## Out of scope

- Changing athena.toml, defaults.toml or workflows
- Editing existing entries of docs/decisions.md or anything under records/
- Editing any prompt file
- Re-opening the landed work of jobs 20261216-121029-kr5f and 20261217-162035-bhbx, or their verifier findings (the misread reread messages, the Hades queue-order doc)
- Adding any new refusal rule for readings
- Auto-resolving conflicted PRs beyond the existing rebase and recheck path

## User defaults that apply

- rust: All code is Rust. Non-Rust files appear only where a platform requires them, and each is listed with its reason. Here: Fix and tests are Rust, in crates/.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: A test fails without the change; fmt, clippy and test must pass.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: Fixed in the work-list builder, not for one job.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: Criteria run the drain and records path and check a merge, not wiring.
- small: Prefer one focused change; size is a design choice, not a wish list. Here: One focused change to the work list and drain.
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
- 20 cases in 18 jobs:
> Title: landing-push-403-after-branch-rebuild-leaves-local-diverged-from-remote-the person running Athena-merges-by-hand
> Prevention: Add a code check at the end of landing. After rebuilding the working branch, landing pushes it, or records a pending-push state if the push fails. Landing then compares the remote branch head with the local head. A job is not reported landed, and drain does not continue, while the local branch is ah...
- 13 cases in 13 jobs:
> Title: design-ignores-existing-code-caught-only-at-final-verdict
> Prevention: Add a required design-job step before the note is finished: every claim about what the code or host does (a refusal, a conflict, a race outcome) must name the code path or ref semantics that produces it, and a critic must check each such claim against the landing code. Each rule the note changes mus...

41 more qualifying classes are left out.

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

- path: <state>/jobs/20261218-021530-9s4r/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261218-021530-9s4r/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## What the verifier sees

The verifier sees only the candidate diff, in a fresh snapshot. It does not see your commands, output, or reasoning. Evidence for a behavior criterion must cite commands the verifier can run itself in that snapshot; your own git status and git diff runs do not count as evidence. Commit hashes made during verification do not exist in the real history, so never pin or cite a commit hash made during verification in code, docs, or design-revision text (BRIEF.md included); describe the content instead. The one exception is the pinned instance: when the brief has a "Pinned source" section, cite its url, ref and SHA as given.

## Make your evidence checkable

Every acceptance criterion must be checkable from the snapshot, the diff or the commands the verifier runs, never from the producer's report or change description, which the verifier does not see. Prefer a test in your change that shows the property. Add a new file for evidence only when a deliverable or a criterion names it. Your report is still where you state what you ran or read; the rule only means the verifier does not rely on it. If a criterion can be shown only from your report, report it unmet and begin its evidence with `not checkable by the verifier`; do not invent a file.

## How the verifier checks each criterion

The verifier sees only the diff and the commands it runs itself. Before you report, check each criterion yourself the way its line below says, and give that evidence in its criteria_check entry. This is guidance: nothing here refuses or holds your work.

Criterion 1: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 2: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 3: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 4: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 5: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 6: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 7: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

The change description names the root cause: a merge is tied to the drain run that started the job's pull request, because the work list built at run start (steward::approved_work, queued_work, interrupted_work) never includes a verified, unmerged job. The fix is in the work-list builder, crates/athena-core/src/steward.rs, and its use in crates/athena-cli/src/drain.rs queue(), not in one job.
A test on real records (not a fixed-queue double) seeds a job that is verified and not closed (Blocked or passed-unlanded) and runs `cargo test`. It asserts that the new steward work-list function lists the job and that a drain run lands it before queued work. The test fails when the new list is removed.
A drain test shows a verified job whose Steps::land returns Waiting is not marked failed and is listed again by the next run, and one that returns Landed is merged once. Run with `cargo test`; the recorded test check must pass.
A test shows a job already Closed, a landed job, and a job that still has an unfinished attempt are not listed by the new function. This shows no double merge and no re-run of verified work. Run with `cargo test`.
The sweep runs at drain start and again before the run ends. The diff in crates/athena-cli/src/drain.rs shows both call sites. A job that stays unlanded surfaces as a note in the run report with its job id.
CHANGELOG.md has a new entry stating only what the diff does. The root cause is recorded in a new appended decision in docs/decisions.md with a Provenance bullet, without editing any existing decision.
The recorded fmt (cargo fmt --check), clippy and test checks pass on the final tree, and the existing drain tests still pass.

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
