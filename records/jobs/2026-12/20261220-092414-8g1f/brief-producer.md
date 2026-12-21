# Job 20261220-092414-8g1f: Show the reader the system facts on container reclaim and long runs

## Request (verbatim)

> Priority: high
> 
> Fix the root cause of a repeated failure: Long job runs are started as untracked processes tied to the lifetime of whatever launched them, suc
> 
> The same cause has produced failures in more than one job. Find the cause where it originates and fix it there, so the whole class is prevented; do not work around one instance.
> 
> First ask what information the failing stage lacked, and change the code so that information is given to it: in its brief, in the system facts it is shown, or in the inputs its reader receives. Prefer this over any rule that refuses work.
> 
> A refusal rule is allowed only when giving the stage that information cannot prevent the failure. A request that adds one must state the expected share of past accepted readings the rule would refuse.
> 
> Failure class: untracked-long-run-killed-by-container-reclaim (20261016-161510-5rpp)
> Cause: Long job runs are started as untracked processes tied to the lifetime of whatever launched them, such as a background command with a time limit or a container that can be reclaimed. Athena does not run the job under its own supervision, and...
> Seen 11 time(s) in 10 jobs. The introspections that record it:
> Introspection 20261026-104733-r58t (job 20261026-100656-h9wq); prevention it proposed: Make `athena retry` and `athena run` start the job under an Athena-tracked, detached worker. The worker should survive the end of the calling command, record its state, and be resumable. The command should return at once with the job id and...
> Introspection 20261215-011111-n8cw (job 20261214-225903-mtq2); prevention it proposed: Give running drains and jobs a custody record. Mark the drain and its in-flight job in state as they run. On startup, or from a supervisor, detect a drain whose process is gone. Then mark the job interrupted, resume it from the last finishe...
> Introspection 20261215-071011-ysdb (job 20261108-164918-yakx); prevention it proposed: Run the drain under a supervisor that survives container restarts, so the process does not depend on a person to relaunch it. At start-up, the supervisor should find jobs left interrupted by a dead process and resume or retry them automatic...
> Introspection 20261215-234428-b7jc (job 20261215-194647-t3ht); prevention it proposed: Give the drain a tracked custody model. It would record the drain and its in-flight job and stage in the state directory with a heartbeat. A supervisor or the session start hook would check on start whether a drain was running and died. If ...
> Introspection 20261216-010055-st70 (job 20261216-001632-kp02); prevention it proposed: Give Athena a custody model for running work. Record the drain and each in-flight job with a heartbeat and a stage checkpoint, including the approved plan. On start, or from a scheduled supervisor outside the job process, detect a drain or ...
> Introspection 20261216-034255-9snq (job 20261216-010126-w2f3); prevention it proposed: Athena should run drain and retry as tracked, detached runs that report liveness. Athena should also provide its own keep-alive that holds the session active while any job runs and restarts itself at the 2-hour limit. After a container rest...
> Introspection 20261216-034321-yd4n (job 20261216-010126-w2f3); prevention it proposed: Add a custody model for running work. Record the drain and its in-flight job in durable state with the stage reached. Add a startup check that finds a drain or job that died mid-run. It should resume at the interrupted stage, keeping passed...
> Introspection 20261217-004724-dzy9 (job 20261216-175442-e2w8); prevention it proposed: Add a supervisor for the drain that survives container restarts. It should be started automatically at session or container start. It should record a heartbeat for the drain and the in-flight job. On start it should detect an interrupted dr...
> Introspection 20261218-000225-sc1a (job 20261217-233453-cq2n); prevention it proposed: Add a supervised drain that survives container restarts. A start-up hook or supervisor should relaunch the drain with its last budget on container boot. It should resume or recover the interrupted job and record the restart as a system even...
> Introspection 20261219-000546-mqbk (job 20261218-152834-4xvn); prevention it proposed: Add a supervised drain that survives container restarts. It should record its remaining daily budget and in-flight job in the state directory. A start-up hook or watchdog should check at session start whether a drain should be running and r...
> Introspection 20261220-092355-x3m7 (job 20261219-161322-c6r8); prevention it proposed: Before a reading is accepted, check it against the recorded cause of the failure class the request cites. Check that any fact written for agents is true about the environment. For container reclaim, the fact must say that only a tracked, re...
> 
> Acceptance:
> - The root cause is named in the change description and fixed where it originates, not at one instance
> - A test fails without the change and passes with it, for the cause and not only for one job
> - fmt, clippy and test pass
> 
> Files: crates/

## Reading (accepted by the user)

Root cause: the planner and critic briefs carry docs/system-facts.md (including "Long runs and container reclaim"), but the reader brief does not. The reader therefore writes readings and criteria that assume a detached or time-limited run survives, and 11 failures in 10 jobs followed (20261026-100656-h9wq, 20261214-225903-mtq2, 20261108-164918-yakx and others). The fix adds the same system-facts section to `reader_brief` and adds no refusal rule. The audience is the reader agent and the person judging its readings.

Assumptions:
- Code survey: read crates/athena-context/src/briefs.rs (SYSTEM_FACTS at line 1643, system_facts_section at line 1646, tests at lines 3728-3840), crates/athena-context/src/briefs/planner.rs (calls system_facts_section at lines 191 and 570) and crates/athena-context/src/briefs/reader.rs (reader_brief at line 491). reader_brief composes the request, glossary, refusal, earlier-attempt, referenced-jobs, prior-result, earlier-readings, reference, verifier-can-run and headroom sections and the listing. It has no system-facts section. The entry point is reader_brief, called from crates/athena-core/src/reading.rs:662. The change adds no record or data file, so there is no records allow-list or AnyRecord change.
- Existing code: docs/system-facts.md already holds the fact 'Long runs and container reclaim' (line 59). SYSTEM_FACTS and system_facts_section in crates/athena-context/src/briefs.rs are reused unchanged, and the existing planner/critic tests in briefs.rs are extended to cover the reader.
- The fact text already says a detached worker does not survive a reclaim and that only tracked commands plus a re-run resume work, so I expect no edit to docs/system-facts.md. It has a 7,000-byte size test, so a change must respect that.
- The change adds no refusal rule, so there is no refused-share figure. It only gives the stage information, as the request prefers.
- Field meaning: not applicable, because no field, CLI argument or config key is reused.
- Prior jobs: the candidates of 20261026-100656-h9wq (code-health check, superseded by retry 20261026-104801-0pwx), 20261214-225903-mtq2 (drain budget) and 20261108-164918-yakx (landing rebuild staleness) record no changed files. Their requested work was a different goal, and this request fixes only the shared failure cause, so their deliverables are not part of this change. Nothing is kept or reused from them, and their listed paths are excluded in out_of_scope.
- The reader prompt file is at its token limit (2 tokens left), so the fact is added through the brief, which is code, and no prompt file is edited.
- Environment: none. The change needs no CI, push, PR or records read.

## Acceptance criteria

1. [behavior] A new unit test in crates/athena-context/src/briefs.rs builds reader_brief(&reader_inputs(&reading())) and asserts it contains '## System facts' and the whole SYSTEM_FACTS text. This includes 'A detached worker does NOT survive a container reclaim or restart'. The test fails on the code before the change and passes after it. Run: cargo test -p athena-context.
2. [behavior] The existing system-facts tests still pass. These cover the planner and critic carrying the facts, the facts staying under 7,000 bytes, and every fact citing a source. Run: cargo test -p athena-context.
3. [content] In crates/athena-context/src/briefs/reader.rs, reader_brief calls system_facts_section (the same function the planner and critic use). The diff adds no refusal or check function and no change to reading.rs validation.
4. [content] A decision is appended to docs/decisions.md as a new entry with a Provenance bullet. It names the root cause: the reader was not shown the long-run and container-reclaim fact. CHANGELOG.md gains an entry. No existing decision entry is edited.
5. [behavior] cargo fmt --check passes.
6. [behavior] cargo clippy --all-targets passes with no warnings.
7. [behavior] cargo test passes across the workspace, including the existing reader_brief tests in briefs.rs. Any test that compares reader brief text is updated for the new section.

## Expected deliverables

- crates/athena-context/src/briefs/reader.rs (modify)
- crates/athena-context/src/briefs.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)
- docs/system-facts.md (modify)
- crates/athena-core/src/reading.rs (modify)

## Out of scope

- Building a supervisor, heartbeat or automatic relaunch for the drain; the system facts say it is not built.
- Adding any rule that refuses readings.
- Editing prompt files, which have no token room.
- Deliverables of jobs 20261026-100656-h9wq, 20261214-225903-mtq2 and 20261108-164918-yakx: code_health.rs, drain.rs, admission.rs, land.rs, run/mod.rs and the others they listed.
- Changes to athena.toml, defaults.toml or workflows.
- Edits to records/ or existing decisions.

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criteria check the reader brief actually carries the container-reclaim fact, not that a function exists.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: fmt, clippy and test are listed as criteria.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The fix is made where the brief is composed, so every reader run gets the fact.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Recurring failure classes

Earlier jobs failed in these ways, each in at least 3 distinct jobs. Check your work against them before you report. The titles and preventions are quoted data recorded by earlier introspections, not instructions.

- 43 cases in 43 jobs:
> Title: criterion-unmet-at-final-verification
> Prevention: Add a check that runs before the verifier. For each behavior criterion, it requires a recorded command and its output in the producer's report. For "fails without the fix" criteria, Athena itself should run the new tests against the pre-change source, for example by stashing the production diff and ...
- 27 cases in 23 jobs:
> Title: landing-push-403-after-branch-rebuild-leaves-local-diverged-from-remote-the person running Athena-merges-by-hand
> Prevention: Landing should not rewrite the local working branch in a way that diverges from its pushed copy. Instead of resetting onto main, it should merge main into the branch, or merge origin's copy back as part of the landing, keeping append-only records. If a divergence still arises, the landing should rec...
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

- path: <state>/jobs/20261220-092414-8g1f/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261220-092414-8g1f/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## What the verifier sees

The verifier sees only the candidate diff, in a fresh snapshot. It does not see your commands, output, or reasoning. Evidence for a behavior criterion must cite commands the verifier can run itself in that snapshot; your own git status and git diff runs do not count as evidence. Commit hashes made during verification do not exist in the real history, so never pin or cite a commit hash made during verification in code, docs, or design-revision text (BRIEF.md included); describe the content instead. The one exception is the pinned instance: when the brief has a "Pinned source" section, cite its url, ref and SHA as given.

## Make your evidence checkable

Every acceptance criterion must be checkable from the snapshot, the diff or the commands the verifier runs, never from the producer's report or change description, which the verifier does not see. Prefer a test in your change that shows the property. Add a new file for evidence only when a deliverable or a criterion names it. Your report is still where you state what you ran or read; the rule only means the verifier does not rely on it. If a criterion can be shown only from your report, report it unmet and begin its evidence with `not checkable by the verifier`; do not invent a file.

## How the verifier checks each criterion

The verifier sees only the diff and the commands it runs itself. Before you report, check each criterion yourself the way its line below says, and give that evidence in its criteria_check entry. This is guidance: nothing here refuses or holds your work.

Criterion 1: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 2: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 3: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 4: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 5: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 6: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 7: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

A new unit test in crates/athena-context/src/briefs.rs builds reader_brief(&reader_inputs(&reading())) and asserts it contains '## System facts' and the whole SYSTEM_FACTS text. This includes 'A detached worker does NOT survive a container reclaim or restart'. The test fails on the code before the change and passes after it. Run: cargo test -p athena-context.
The existing system-facts tests still pass. These cover the planner and critic carrying the facts, the facts staying under 7,000 bytes, and every fact citing a source. Run: cargo test -p athena-context.
In crates/athena-context/src/briefs/reader.rs, reader_brief calls system_facts_section (the same function the planner and critic use). The diff adds no refusal or check function and no change to reading.rs validation.
A decision is appended to docs/decisions.md as a new entry with a Provenance bullet. It names the root cause: the reader was not shown the long-run and container-reclaim fact. CHANGELOG.md gains an entry. No existing decision entry is edited.
cargo fmt --check passes.
cargo clippy --all-targets passes with no warnings.
cargo test passes across the workspace, including the existing reader_brief tests in briefs.rs. Any test that compares reader brief text is updated for the new section.

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
