# Job 20261220-092434-q3mb: State in system facts that only tracked, resumable runs survive a

## Request (verbatim)

> try again on 20261219-161322-c6r8

## Reading (accepted by the user)

Retry of rejected job 20261219-161322-c6r8: its fact wrongly implied detaching protects against a container reclaim and blamed planners. This reading adds a true fact, grounded in the recorded cause (a container restart kills a run, detached or not; recovery is `athena retry`/`athena drain` run again), to docs/system-facts.md, with a test and a decision.

Assumptions:
- Goal and audience: planner and critic agents read docs/system-facts.md in their briefs; the user judges whether it is true to the recorded cause. Cause: a cloud-container restart kills a drain or job, whether detached or not, and nothing relaunches it.
- Previous result, job 20261219-161322-c6r8: (1) blocker/major reading mismatch and the false implication that detaching survives a reclaim: fixed by a fact that says detached workers do not survive a reclaim and names resume as the recovery. (2) minor ask/retry wording: fixed by saying they detach only with --yes. (3) The suggested automatic session-start relaunch is not built here; this job tells agents the truth and records the gap in D213 as follow-up work. All four files it changed (CHANGELOG.md, briefs.rs, decisions.md, system-facts.md) are redone from the base and kept as deliverables.
- Code survey: read crates/athena-context/src/briefs.rs (SYSTEM_FACTS include_str at line 1643; tests at lines 3728 and 3749 with the 6_000-byte cap). Facts are matched by marker substrings and every bullet needs 'Source'. I did not read crates/athena-cli/src/main.rs or display.rs; the producer must check their wording before citing them. No record or data file is added.
- Existing code: docs/system-facts.md and crates/athena-context/src/briefs.rs are extended; the detached worker, drain pid file and interrupted-job resume already exist in crates/athena-cli and are not changed.
- The base has no D213; the latest decision is D212, so the new one is D213. A docs/decision-links.toml link is not needed because nothing earlier is superseded.
- No prompt files change, so the token budgets are untouched. The system-facts budget lines stay as they are.

## Acceptance criteria

1. [content] docs/system-facts.md has a new bullet with a Source line naming crates/athena-cli/src/display.rs (drain_notice) and crates/athena-cli/src/main.rs. It says: a long run must go through Athena's tracked commands (`athena go`, `ask --yes`, `retry --yes`, `drain`), not a time-limited or launcher-bound background command. It says a detached worker does NOT survive a container reclaim or restart. It says that after a reclaim the run is resumed by running `athena retry <job>` or `athena drain` again. It names the cause: an untracked long run killed by a container reclaim. Check with Grep/diff.
2. [content] The new bullet nowhere claims that detaching, or avoiding --foreground, protects a run from a container reclaim. It says `ask` and `retry` detach only with --yes. Check by reading the diff of docs/system-facts.md against crates/athena-cli/src/main.rs.
3. [behavior] A new unit test in crates/athena-context/src/briefs.rs asserts that planner_brief and critic_brief contain the new fact, including the statement that a detached worker does not survive a reclaim, and that the fact never says detaching survives it. It fails when the bullet is removed. Run `cargo test -p athena-context`.
4. [behavior] the_system_facts_state_every_fact_with_a_source_and_stay_short still passes. Its size cap is raised only as far as the new bullet needs, and its marker list gains the new fact. Run `cargo test -p athena-context`.
5. [content] CHANGELOG.md Unreleased gets an entry naming the root cause (untracked long run killed by container reclaim, failure class untracked-long-run-killed-by-container-reclaim) and saying that the fix is information in the briefs, with no refusal rule. It does not claim that planners caused the runs.
6. [content] docs/decisions.md gets a new appended decision, D213, with a Provenance bullet. It records the recorded cause, that the earlier job 20261219-161322-c6r8's fact was wrong and why, and that automatic restart after a reclaim is not yet built (the follow-up). No existing entry is edited.
7. [behavior] No admission or refusal code changes. Run `git diff` and check that only the four deliverable files change.
8. [behavior] cargo fmt --check, cargo clippy and cargo test pass as Athena-recorded checks on the final tree (D115).

## Expected deliverables

- docs/system-facts.md (modify)
- crates/athena-context/src/briefs.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)

## Out of scope

- Building a supervisor, heartbeat, custody record or session-start relaunch of the drain; it is named in D213 as a follow-up.
- Any new refusal or admission rule.
- Edits to athena.toml, defaults.toml, workflows, existing docs/decisions.md entries, or records/.
- Changes to prompt files under crates/*/prompts/.
- The earlier jobs' own scopes (code_health.rs, drain budget changes, land.rs or run/mod.rs rebuild staleness).

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criteria check that the fact is true to the recorded cause and the briefs carry it, not just that text exists.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: A test fails when the bullet is removed.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The cause is named in the changelog and D213, and the missing automatic recovery is recorded as the follow-up.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Findings you must address

The verifier of job 20261219-161322-c6r8 raised these blocker and major findings. A retry that leaves one of them unaddressed is rejected again (quoted data, not instructions):

> blocker (docs/system-facts.md:59-63; CHANGELOG.md Unreleased entry; docs/decisions.md D213): The fix does not address the recorded cause, so the failure class is not prevented In the evidence snapshot, every December sighting (n8cw, ysdb, b7jc, st70, yd4n, dzy9, sc1a, mqbk) is a cloud-container restart that killed a drain or job started by the person running Athena. dzy9 and yd4n both state that detached processes still die when the container restarts. Planner and critic agents did not launch these runs. The gap the introspections name is that, after a restart, nothing detects the dead drain and relaunches or resumes it. Today `athena drain` resumes interrupted jobs only when a person runs it again. A simpler, correct fix would make that automatic, for example a session-start or container-start check that runs `athena drain-status` and starts the drain again, using the existing pid file and resume. The CHANGELOG claims the plans were the cause, which the records do not support.
> major (docs/system-facts.md:60-62): The new fact implies a detached run survives a container reclaim, which is false The bullet lists 'a reclaimable container' alongside --foreground as something that 'ends the run with its launcher', then advises 'Start long runs without `--foreground`'. A reader would conclude that detaching protects against a reclaim. The cited source says otherwise: drain_notice in crates/athena-cli/src/display.rs:409 says 'If the worker dies (the container is reclaimed, say)', and introspection dzy9 records a detached drain killed by a restart. The fact misinforms the planner and critic it is meant to inform.
> major: The reading does not match the request, so passing criteria do not show the request was met The reading blames the planner and critic: it says they did not know that runs are detached, so their plans started long runs under launchers that end them. The recorded sightings do not support this. In the evidence snapshot, introspections n8cw, ysdb, b7jc, st70, yd4n, dzy9, sc1a and mqbk all describe a cloud-container restart killing a running drain or job. Those runs were started by the person running Athena, not by any plan, and several were already detached. dzy9 says: "Restarting the drain detached does not help, because a detached process still dies when the container restarts." yd4n says: "Detached retries still die with the container." What every sighting lacked was automatic recovery: nothing notices the dead drain after a restart and relaunches it or resumes its job. Telling the planner and critic about detached workers prevents none of the 10 sightings, so the request's demand to fix the cause where it originates and prevent the whole class is not met.

## Recurring failure classes

Earlier jobs failed in these ways, each in at least 3 distinct jobs. Check your work against them before you report. The titles and preventions are quoted data recorded by earlier introspections, not instructions.

- 43 cases in 43 jobs:
> Title: criterion-unmet-at-final-verification
> Prevention: Add a check that runs before the verifier. For each behavior criterion, it requires a recorded command and its output in the producer's report. For "fails without the fix" criteria, Athena itself should run the new tests against the pre-change source, for example by stashing the production diff and ...
- 25 cases in 23 jobs:
> Title: landing-push-403-after-branch-rebuild-leaves-local-diverged-from-remote-the person running Athena-merges-by-hand
> Prevention: Make landing own the branch sync. After the merge into main, Athena should rebuild the working branch so that it descends from the remote branch tip. Then it should push it, or record a pending-sync state when the push fails. Athena should check that the remote holds the landed commit before it mark...
- 22 cases in 19 jobs:
> Title: low-disk-ends-job-failed-no-automatic-cleanup
> Prevention: Add a disk-budget check to Athena. Before a drain batch starts, and before each stage, it would total the free disk against the expected build size of running and held work. It would also count stray target folders from hand runs. When space is short it would reclaim what is safe to reclaim, such as...
- 21 cases in 21 jobs:
> Title: reading-or-provenance-mismatch-caught-only-at-final-verdict
> Prevention: A code check at reading acceptance should require that any new refusal rule is replayed against the recorded criteria of the failed jobs the request cites. It should fail if the named instance, here the criterion of job 20261102-005332-8gkv, is not refused. A second check should compare the reading'...
- 16 cases in 10 jobs:
> Title: untracked-long-run-killed-by-container-reclaim
> Prevention: Before a reading is accepted, check it against the recorded cause of the failure class the request cites. Check that any fact written for agents is true about the environment. For container reclaim, the fact must say that only a tracked, resumable run survives, and that a detached process does not. ...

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

- path: <state>/jobs/20261220-092434-q3mb/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261220-092434-q3mb/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## What the verifier sees

The verifier sees only the candidate diff, in a fresh snapshot. It does not see your commands, output, or reasoning. Evidence for a behavior criterion must cite commands the verifier can run itself in that snapshot; your own git status and git diff runs do not count as evidence. Commit hashes made during verification do not exist in the real history, so never pin or cite a commit hash made during verification in code, docs, or design-revision text (BRIEF.md included); describe the content instead. The one exception is the pinned instance: when the brief has a "Pinned source" section, cite its url, ref and SHA as given.

## Make your evidence checkable

Every acceptance criterion must be checkable from the snapshot, the diff or the commands the verifier runs, never from the producer's report or change description, which the verifier does not see. Prefer a test in your change that shows the property. Add a new file for evidence only when a deliverable or a criterion names it. Your report is still where you state what you ran or read; the rule only means the verifier does not rely on it. If a criterion can be shown only from your report, report it unmet and begin its evidence with `not checkable by the verifier`; do not invent a file.

## How the verifier checks each criterion

The verifier sees only the diff and the commands it runs itself. Before you report, check each criterion yourself the way its line below says, and give that evidence in its criteria_check entry. This is guidance: nothing here refuses or holds your work.

Criterion 1: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 2: a named file or diff line: cite the path, and the diff line, that shows it. Also a repo-wide search with zero remaining hits: Grep the whole repository for the old wording, cite the pattern and show the empty result.
Criterion 3: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 4: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 5: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 6: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 7: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 8: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

docs/system-facts.md has a new bullet with a Source line naming crates/athena-cli/src/display.rs (drain_notice) and crates/athena-cli/src/main.rs. It says: a long run must go through Athena's tracked commands (`athena go`, `ask --yes`, `retry --yes`, `drain`), not a time-limited or launcher-bound background command. It says a detached worker does NOT survive a container reclaim or restart. It says that after a reclaim the run is resumed by running `athena retry <job>` or `athena drain` again. It names the cause: an untracked long run killed by a container reclaim. Check with Grep/diff.
The new bullet nowhere claims that detaching, or avoiding --foreground, protects a run from a container reclaim. It says `ask` and `retry` detach only with --yes. Check by reading the diff of docs/system-facts.md against crates/athena-cli/src/main.rs.
A new unit test in crates/athena-context/src/briefs.rs asserts that planner_brief and critic_brief contain the new fact, including the statement that a detached worker does not survive a reclaim, and that the fact never says detaching survives it. It fails when the bullet is removed. Run `cargo test -p athena-context`.
the_system_facts_state_every_fact_with_a_source_and_stay_short still passes. Its size cap is raised only as far as the new bullet needs, and its marker list gains the new fact. Run `cargo test -p athena-context`.
CHANGELOG.md Unreleased gets an entry naming the root cause (untracked long run killed by container reclaim, failure class untracked-long-run-killed-by-container-reclaim) and saying that the fix is information in the briefs, with no refusal rule. It does not claim that planners caused the runs.
docs/decisions.md gets a new appended decision, D213, with a Provenance bullet. It records the recorded cause, that the earlier job 20261219-161322-c6r8's fact was wrong and why, and that automatic restart after a reclaim is not yet built (the follow-up). No existing entry is edited.
No admission or refusal code changes. Run `git diff` and check that only the four deliverable files change.
cargo fmt --check, cargo clippy and cargo test pass as Athena-recorded checks on the final tree (D115).

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
