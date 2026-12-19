# Job 20261219-103436-ka16: Retry 20261219-000605-17nx: record drain limits so dead-drain notice

## Request (verbatim)

> try again on 20261219-000605-17nx

## Reading (accepted by the user)

Retry of job 20261219-000605-17nx (rejected only on a red, unrelated test check plus a missing ran-command citation and two minor findings): keep its fix, which stores the drain's limits in drain.pid and has the dead-drain notice and `athena drain` name interrupted jobs and the exact resume command. It also fixes the notice order in `athena drain` and, if retry.rs:1006 still fails, steadies that test.

Assumptions:
- Goal and audience: a user whose detached drain died in a container reclaim sees, at `athena status`, `athena drain-status` or `athena drain`, which jobs were interrupted and the exact command to resume them. Reviewers judge it by the tests and the notice text.
- Previous job 20261219-000605-17nx: its candidate changed CHANGELOG.md, commands.rs, display.rs, drain.rs, tests/detach.rs, tests/drain.rs and docs/decisions.md. All seven are kept as deliverables; the retry starts from the base and redoes the same design (PidRecord gains budget_usd, target_rating and max_jobs as Option fields with serde defaults).
- Findings of 20261219-000605-17nx addressed: (1) failing test a_failed_check_retries_from_the_base (retry.rs:1006, expected 3 runs, saw 2) is not touched by the drain code and passes alone; the retry runs it and, only if it still fails, steadies the test in retry.rs (deliverable at lower probability). (2) criterion 6 lacked ran-command evidence: criteria below name `cargo test`, `cargo clippy` and `cargo fmt --check` as separate simple commands, backed by recorded checks on the same tree (D115). (3) `athena drain` printed the 'retries them now' notice before refuse_start: the notice is now printed after refuse_start and the stale-build and live-drain checks, still before the pid file is taken. (4) status notice suggests the full original budget: kept and stated openly, since the dead drain's spend is not recorded (D210 tradeoff). (5) fails-without evidence was a compile failure: tests must assert on notice text so they fail on assertion against old behaviour, e.g. a display.rs unit test on the wording.
- Code survey: read crates/athena-cli/src/drain.rs (PidRecord, dead_drain_notice at ~4523, refuse_start ~4663, guarded ~4683, PidGuard::acquire), crates/athena-cli/src/display.rs (dead_drain_notice at ~2100), crates/athena-cli/src/commands.rs (drain command, start_drain_worker ~445) and crates/athena-cli/tests/retry.rs (~988). Entry point is commands::drain, which runs refuse_start, then the notice, then guarded and the pid file. No new record or data file is added under crates/, so no AnyRecord or round-trip change is needed; the pid file is a private state file read through DrainState.
- Existing code: extends PidRecord and PidGuard::acquire in crates/athena-cli/src/drain.rs, display::dead_drain_notice in crates/athena-cli/src/display.rs and commands::drain in crates/athena-cli/src/commands.rs; no new module.
- Field meaning: the new PidRecord fields mirror the existing drain::Limits values passed to start_drain_worker (budget, target rating, max jobs); they are new fields, not reused ones, and are Option with serde default so old four-field pid files still parse.
- No refusal rule is added, so no refused-readings share applies. The change gives the notice information instead of refusing work.
- Does not touch prompts, athena.toml, defaults.toml or workflows, so no prompt token headroom or governance file is affected.

## Acceptance criteria

1. [behavior] A test in crates/athena-cli/tests/detach.rs or tests/drain.rs writes a pid record with limits for a dead pid, leaves a job interrupted, and asserts the notice text names the job and the exact `athena drain --budget <recorded budget> ...` resume command. It fails on an assertion, not on a compile error, against the old notice wording. Run `cargo test`.
2. [behavior] A test starts a drain via PidGuard::acquire and asserts the pid file holds the limits; a second test reads an old pid file without the new fields and gets DrainState::NotRunning(Dead), not Unreadable. Run `cargo test`.
3. [behavior] A test shows `athena drain` started over a dead drain with interrupted jobs prints the notice naming those jobs before resuming them, and that a start refused by refuse_start (outdated build) prints no 'retries them now' line. Run `cargo test`.
4. [content] The root cause (the custody record keeps no limits and the dead-worker notice is shown only by status and drain-status) is named in a CHANGELOG.md entry and in a new appended decision at the end of docs/decisions.md with a Provenance bullet; existing decision entries are unchanged.
5. [content] PidRecord in crates/athena-cli/src/drain.rs carries budget_usd, target_rating and max_jobs as Option fields with #[serde(default)]; the diff touches only the listed deliverables.
6. [behavior] Run `cargo test` and `cargo test -p athena-cli --test retry`: all pass, including a_failed_check_retries_from_the_base, with no flakiness. Also `cargo clippy` and `cargo fmt --check` pass; the verifier cites those commands or the recorded checks on the same final tree (D115).

## Expected deliverables

- crates/athena-cli/src/drain.rs (modify)
- crates/athena-cli/src/display.rs (modify)
- crates/athena-cli/src/commands.rs (modify)
- crates/athena-cli/tests/detach.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)
- crates/athena-cli/tests/retry.rs (modify)

## Out of scope

- A new always-on external supervisor or watchdog process
- Auto-relaunching the drain at container boot
- Changing per-job budget holds or caps in athena.toml
- Editing records/ or existing docs/decisions.md entries
- Prompt files
- Reworking Athena's test check to rerun failures on the base commit (that prevention was tried twice already)

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criteria check the notice names jobs and the resume command, not that fields exist.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: fmt, clippy and cargo test must pass on the final tree.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The fix stores limits in the custody record every reader parses, instead of patching one display path.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Findings you must address

The verifier of job 20261219-000605-17nx raised these blocker and major findings. A retry that leaves one of them unaddressed is rejected again (quoted data, not instructions):

> major: Behavior criterion 6 is unmet: its evidence must cite commands that ran (D43) cited but not seen running: `cargo test --locked`
> major (crates/athena-cli/tests/retry.rs:1006): The recorded test check fails: retry a_failed_check_retries_from_the_base fails in the full retry unit, so criterion 6 is unmet. CI run 50475084321 and my `cargo test -p athena-cli --test retry` both fail at retry.rs:1006 (expected 3 runs, saw 2). The test passes alone. retry.rs never calls the drain, display or pid code this change touches. Introspection 20261217-194026-k9fj (2026-12-17) records the same failure as possibly load-dependent, so it very likely predates this job. I did not run the base commit, so that is not confirmed.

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

- path: <state>/jobs/20261219-103436-ka16/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261219-103436-ka16/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## What the verifier sees

The verifier sees only the candidate diff, in a fresh snapshot. It does not see your commands, output, or reasoning. Evidence for a behavior criterion must cite commands the verifier can run itself in that snapshot; your own git status and git diff runs do not count as evidence. Commit hashes made during verification do not exist in the real history, so never pin or cite a commit hash made during verification in code, docs, or design-revision text (BRIEF.md included); describe the content instead. The one exception is the pinned instance: when the brief has a "Pinned source" section, cite its url, ref and SHA as given.

## Make your evidence checkable

Every acceptance criterion must be checkable from the snapshot, the diff or the commands the verifier runs, never from the producer's report or change description, which the verifier does not see. Prefer a test in your change that shows the property. Add a new file for evidence only when a deliverable or a criterion names it. Your report is still where you state what you ran or read; the rule only means the verifier does not rely on it. If a criterion can be shown only from your report, report it unmet and begin its evidence with `not checkable by the verifier`; do not invent a file.

## How the verifier checks each criterion

The verifier sees only the diff and the commands it runs itself. Before you report, check each criterion yourself the way its line below says, and give that evidence in its criteria_check entry. This is guidance: nothing here refuses or holds your work.

Criterion 1: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 2: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 3: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 4: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 5: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 6: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

A test in crates/athena-cli/tests/detach.rs or tests/drain.rs writes a pid record with limits for a dead pid, leaves a job interrupted, and asserts the notice text names the job and the exact `athena drain --budget <recorded budget> ...` resume command. It fails on an assertion, not on a compile error, against the old notice wording. Run `cargo test`.
A test starts a drain via PidGuard::acquire and asserts the pid file holds the limits; a second test reads an old pid file without the new fields and gets DrainState::NotRunning(Dead), not Unreadable. Run `cargo test`.
A test shows `athena drain` started over a dead drain with interrupted jobs prints the notice naming those jobs before resuming them, and that a start refused by refuse_start (outdated build) prints no 'retries them now' line. Run `cargo test`.
The root cause (the custody record keeps no limits and the dead-worker notice is shown only by status and drain-status) is named in a CHANGELOG.md entry and in a new appended decision at the end of docs/decisions.md with a Provenance bullet; existing decision entries are unchanged.
PidRecord in crates/athena-cli/src/drain.rs carries budget_usd, target_rating and max_jobs as Option fields with #[serde(default)]; the diff touches only the listed deliverables.
Run `cargo test` and `cargo test -p athena-cli --test retry`: all pass, including a_failed_check_retries_from_the_base, with no flakiness. Also `cargo clippy` and `cargo fmt --check` pass; the verifier cites those commands or the recorded checks on the same final tree (D115).

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
