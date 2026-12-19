# Job 20261218-225320-4p14: Land verified green PRs even when the drain stops for disk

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
> Seen 4 time(s) in 4 jobs. The introspections that record it:
> Introspection 20261217-235418-r35h (job 20261216-121029-kr5f); prevention it proposed: At the start of every drain run, and again before it ends, sweep for jobs that are verified with an open pull request whose required checks are green. Merge each through the normal land path before taking new work. Surface any such job olde...
> Introspection 20261218-021514-9ey3 (job 20261217-162035-bhbx); prevention it proposed: At drain start, and on a regular cadence, sweep for verified jobs whose PR is open and not merged. Re-check each one's mergeability and land it when it is clean. If it is conflicted, rebase it or flag it to the person running Athena. Show a...
> Introspection 20261218-101632-hng9 (job 20261218-085718-q11n); prevention it proposed: Make merging a step of the job's state, not of one run. A retry worker should merge its own green pull request after landing. As a backstop, every drain start and every retry end should sweep for verified jobs with an open, mergeable pull r...
> Introspection 20261218-225302-r7aq (job 20261218-225245-paxg); prevention it proposed: Make merging a verified job's pull request part of the job's own lifecycle. After each job lands, and at each job boundary, the drain should sweep all verified jobs with an open pull request. It should merge the green ones and recheck held ...
> 
> Acceptance:
> - The root cause is named in the change description and fixed where it originates, not at one instance
> - A test fails without the change and passes with it, for the cause and not only for one job
> - fmt, clippy and test pass
> 
> Files: crates/

## Reading (accepted by the user)

The drain's sweep of verified jobs with an unmerged PR (steward::landable_work, Drain::sweep_unmerged) already exists, but `sweep_blocked` treats Stop::Environment (disk hold) like a rebuild, so the start, between and end sweeps are skipped and green PRs stay unmerged. The change makes a merge depend on the job's state under every stop reason that does not make landing unsafe, with a test on real records.

Assumptions:
- Code survey: read crates/athena-core/src/steward.rs (landable_from, landable_work at 565-666), crates/athena-cli/src/drain.rs (sweep_blocked 2200, sweep_unmerged 2238, calls at 3705, 3803, 3841) and the Stop enum. The earlier fixes for this class already added the sweep and the state-built list; the gap left is the sweep being skipped on Stop::Environment. Records validation is unaffected: no new record or data file is added.
- Goal and audience: people who run the drain and read its report, who want green verified PRs merged before the run ends however it ends.
- Not a new refusal rule: the change removes a skip, so no refusal-rate figure applies.
- Environment: no CI workflow, push or history read is changed; tests use the existing fake steps and records.
- Prior jobs kr5f, bhbx and q11n are cited only as evidence; their landed work is kept and not reopened. Their candidate files (run/*, reading/retry.rs, reading.rs, docs/design/hades.md, hestia.md, spec.toml, decision-links.toml, decisions.rs) are excluded: left as landed.
- If landing under an environment stop could itself need local disk (a rebase re-check build), the sweep may land only through the pull-request merge path and note the rest; this is my assumption.

## Acceptance criteria

1. [content] The change description in CHANGELOG.md names the root cause: a merge was tied to the drain run and its stop reason, not to the job's state (verified, PR open, green); the diff changes Drain::sweep_blocked / sweep_unmerged in crates/athena-cli/src/drain.rs, where the skip originates, and not a single job's path.
2. [behavior] A new test in crates/athena-cli/tests/drain.rs (or drain.rs unit tests) runs the real drain with a verified job whose PR is green and unmerged and a later item held for low disk (Stop::Environment); it asserts the verified job is landed before the run ends and the held item is still reported. Run `cargo test -p athena-cli` and name the test; it fails on the base code, where sweep_blocked returns early on Stop::Environment.
3. [behavior] A test shows the sweep still does not land under Stop::Requested, Rebuilt, RebuildFailed or NeedsReinstall, and that a job whose PR is behind the base is re-checked or noted, not silently dropped (run `cargo test -p athena-cli`).
4. [content] The doc comments in crates/athena-cli/src/drain.rs and crates/athena-core/src/steward.rs describe the sweep's stop-reason rule and match the code (check with `git diff`).
5. [behavior] Outcome-check: `cargo fmt --check`, `cargo clippy` and `cargo test` pass as recorded by Athena on the final tree (D115).

## Expected deliverables

- crates/athena-cli/src/drain.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- CHANGELOG.md (modify)
- crates/athena-core/src/steward.rs (modify)
- docs/decisions.md (modify)

## Out of scope

- Files changed by earlier candidates of jobs 20261216-121029-kr5f, 20261217-162035-bhbx and 20261218-085718-q11n (run/*, reading/retry.rs, reading.rs, docs/design/hades.md, hestia.md, spec.toml, decision-links.toml, decisions.rs): dropped from this change, left as landed
- Editing existing entries of docs/decisions.md or anything under records/
- Changing athena.toml, defaults.toml or .github/workflows
- Changing disk-hold thresholds or what counts as an environment reason
- Adding a new refusal rule

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criterion requires fmt, clippy and test recorded on the final tree.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: Fix at sweep_blocked, where the skip originates.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: Tests fail without the change.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Recurring failure classes

Earlier jobs failed in these ways, each in at least 3 distinct jobs. Check your work against them before you report. The titles and preventions are quoted data recorded by earlier introspections, not instructions.

- 43 cases in 43 jobs:
> Title: criterion-unmet-at-final-verification
> Prevention: Add a check that runs before the verifier. For each behavior criterion, it requires a recorded command and its output in the producer's report. For "fails without the fix" criteria, Athena itself should run the new tests against the pre-change source, for example by stashing the production diff and ...
- 23 cases in 21 jobs:
> Title: landing-push-403-after-branch-rebuild-leaves-local-diverged-from-remote-the person running Athena-merges-by-hand
> Prevention: Make landing own the push. After rebuilding the local working branch on the merge, push it and confirm the remote head equals the local head. If the push fails, record a pending-push state on the job and show it in athena status. Do not mark the landing complete, and stop the drain with a clear mess...
- 22 cases in 19 jobs:
> Title: low-disk-ends-job-failed-no-automatic-cleanup
> Prevention: Add a disk-budget check to Athena. Before a drain batch starts, and before each stage, it would total the free disk against the expected build size of running and held work. It would also count stray target folders from hand runs. When space is short it would reclaim what is safe to reclaim, such as...
- 21 cases in 21 jobs:
> Title: reading-or-provenance-mismatch-caught-only-at-final-verdict
> Prevention: A code check at reading acceptance should require that any new refusal rule is replayed against the recorded criteria of the failed jobs the request cites. It should fail if the named instance, here the criterion of job 20261102-005332-8gkv, is not refused. A second check should compare the reading'...
- 14 cases in 9 jobs:
> Title: untracked-long-run-killed-by-container-reclaim
> Prevention: Add a supervised drain that survives container restarts. It should record its remaining daily budget and in-flight job in the state directory. A start-up hook or watchdog should check at session start whether a drain should be running and relaunch it with the recorded remaining budget. The restart s...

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

- path: <state>/jobs/20261218-225320-4p14/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261218-225320-4p14/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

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
Criterion 5: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

The change description in CHANGELOG.md names the root cause: a merge was tied to the drain run and its stop reason, not to the job's state (verified, PR open, green); the diff changes Drain::sweep_blocked / sweep_unmerged in crates/athena-cli/src/drain.rs, where the skip originates, and not a single job's path.
A new test in crates/athena-cli/tests/drain.rs (or drain.rs unit tests) runs the real drain with a verified job whose PR is green and unmerged and a later item held for low disk (Stop::Environment); it asserts the verified job is landed before the run ends and the held item is still reported. Run `cargo test -p athena-cli` and name the test; it fails on the base code, where sweep_blocked returns early on Stop::Environment.
A test shows the sweep still does not land under Stop::Requested, Rebuilt, RebuildFailed or NeedsReinstall, and that a job whose PR is behind the base is re-checked or noted, not silently dropped (run `cargo test -p athena-cli`).
The doc comments in crates/athena-cli/src/drain.rs and crates/athena-core/src/steward.rs describe the sweep's stop-reason rule and match the code (check with `git diff`).
Outcome-check: `cargo fmt --check`, `cargo clippy` and `cargo test` pass as recorded by Athena on the final tree (D115).

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
