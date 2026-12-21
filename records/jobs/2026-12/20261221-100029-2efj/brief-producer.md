# Job 20261221-100029-2efj: Show reader the system facts; record real cause of reclaim failures

## Request (verbatim)

> try again on 20261220-092414-8g1f

## Reading (accepted by the user)

Retry of job 20261220-092414-8g1f: keep its one-line change giving the reader brief the system facts (incl. long runs and container reclaim), but correct the recorded root cause. The cause of failure class untracked-long-run-killed-by-container-reclaim is that Athena has no supervised, automatically relaunched long runs (D213); the brief change only stops readings assuming a detached run survives. The audience is the reader agent and the person judging its readings.

Assumptions:
- Prior job 20261220-092414-8g1f (rejected): finding 1 (major, wrong root cause in D217 and CHANGELOG) is fixed by rewriting both to name the lack of supervised, automatically relaunched long runs as the cause and to call the brief change a partial mitigation for readings only; finding 2 (minor, test checks only presence) is addressed by stating in D217 that the effect on readings is not measured, and the test still fails before the change; finding 3 (reading did not match the request) is addressed by naming the real cause and proposing automatic relaunch (D213 follow-up) as the next request, which this job does not build.
- Prior candidate files kept: crates/athena-context/src/briefs/reader.rs, crates/athena-context/src/briefs.rs, docs/decisions.md (new entry only), CHANGELOG.md. Prior scope files dropped: docs/system-facts.md and crates/athena-core/src/reading.rs (no change needed; they are excluded in out_of_scope).
- Code survey: read crates/athena-context/src/briefs.rs and briefs/reader.rs (reader_brief, system_facts_section shared with planner and critic), docs/system-facts.md (long-run fact, under 7,000 bytes, cites sources) and the header of crates/athena-cli/src/drain.rs (documents that a job run's lifetime is tied to the launching process and a relaunched drain retries interrupted jobs). No record or data file is added, so check_record_file/AnyRecord are not touched. The brief text is measured directly by rendering reader_brief.
- Existing code: crates/athena-context/src/briefs/reader.rs, crates/athena-context/src/briefs.rs, docs/system-facts.md and docs/decisions.md D213 are reused; the criteria extend the shared system_facts_section.
- The cause is stated per D213 and the system facts: a restart kills the drain or job and nothing relaunches it; automatic relaunch is not built. No refusal rule is added, so the expected share of past accepted readings newly refused is 0%.
- The new decision is appended with a Provenance bullet; no docs/decision-links.toml change since nothing is superseded.

## Acceptance criteria

1. [behavior] A new unit test in crates/athena-context/src/briefs.rs renders reader_brief and asserts it contains '## System facts' and the full system-facts text, including 'A detached worker does NOT survive a container reclaim or restart'. It fails on the base code and passes after. Run: cargo test -p athena-context.
2. [behavior] Existing system-facts tests (planner and critic carry the facts, facts under 7,000 bytes, every fact cites a source) still pass. Run: cargo test -p athena-context.
3. [content] In crates/athena-context/src/briefs/reader.rs the diff calls system_facts_section in reader_brief; the diff adds no refusal or check function and does not touch crates/athena-core/src/reading.rs.
4. [content] A new appended entry in docs/decisions.md with a Provenance bullet names the root cause as the lack of supervised, automatically relaunched long runs (a reclaim kills an untracked drain or job and nothing relaunches it, per D213), says the reader-brief change only keeps readings from assuming a detached run survives, says the effect on readings is not measured, and names automatic relaunch as the follow-up request. It does not claim the brief change prevents the class or that the reader lacking the fact caused the 11 events. No existing entry is edited.
5. [content] CHANGELOG.md gains an entry under Changed that describes the change as a reader-brief addition and a partial mitigation, matching the decision's cause, without claiming the class is fixed.
6. [behavior] cargo fmt --check passes.
7. [behavior] cargo clippy --all-targets passes with no warnings.
8. [behavior] cargo test passes across the workspace; any test comparing reader brief text is updated for the new section.

## Expected deliverables

- crates/athena-context/src/briefs/reader.rs (modify)
- crates/athena-context/src/briefs.rs (modify)
- docs/decisions.md (modify)
- CHANGELOG.md (modify)

## Out of scope

- Building a supervisor, heartbeat or automatic relaunch for the drain; proposed as the next request.
- Adding any rule that refuses readings; no change to crates/athena-core/src/reading.rs (dropped from the prior scope).
- docs/system-facts.md (dropped from the prior scope; its text already states the fact).
- Editing prompt files, which have no token room.
- Deliverables of jobs 20261026-100656-h9wq, 20261214-225903-mtq2 and 20261108-164918-yakx.
- Changes to athena.toml, defaults.toml or workflows.
- Edits to records/ or existing decisions.

## User defaults that apply

- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The decision names the real cause (no supervised relaunch) and proposes its fix as the next request.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: A test renders the real reader brief and fails without the change.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: fmt, clippy and test criteria included.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Findings you must address

The verifier of job 20261220-092414-8g1f raised these blocker and major findings. A retry that leaves one of them unaddressed is rejected again (quoted data, not instructions):

> major (docs/decisions.md D217; CHANGELOG.md (Changed, first entry)): The named root cause is wrong. Showing the reader a fact cannot have caused, or prevent, untracked long runs being killed by a container reclaim. D217 says the 11 events in 10 jobs happened because 'the reader was not shown the long-run and container-reclaim fact'. history.json shows that fact was committed on 2026-12-20 at 11:03 (ccbccb53). Ten of the eleven introspections cited in the request date from 2026-10-26 to 2026-12-19, before the fact existed. D213 (decisions.md:6795-6811) says 'no plan started those runs' and calls automatic relaunch 'the real fix for the gap'. Introspection x3m7 also lists the supervision gap: 'no code or tracked-run mechanism behind it'. The change helps the reader write correct readings, which addresses the c6r8 instance only, and claims to prevent the whole class. Simpler and more correct: keep the one-line brief change as a minor clarity improvement, say in D217 that the root cause is the lack of supervised, automatically relaunched long runs, and propose that fix (D213's follow-up) as the next request.
> major: The reading does not match the request, so passing criteria do not show the request was met The request asks to fix the root cause of failure class untracked-long-run-killed-by-container-reclaim where it starts. The class's recorded cause is that Athena does not run long jobs under its own supervision, so a container reclaim kills them. The reading instead names a gap in the reader brief: the reader was not shown the container-reclaim fact. It treats that gap as the cause of all 11 events. Two records contradict this. First, the fact was only committed on 2026-12-20 at 11:03 (history.json, 'State in system facts that only tracked, resumable runs survive a'). 10 of the 11 introspections are dated 2026-10-26 to 2026-12-19, so the fact did not exist when they happened. Second, D213 says the person running Athena started the killed runs, not plans, and calls automatic relaunch 'the real fix for the gap'. Showing the reader a fact cannot stop a reclaim from killing a drain. So the reading fixes one instance (a reader writing false facts) rather than the class. It also does not name the real cause or propose its fix, which the root-cause default requires when the fix is out of scope.

## Recurring failure classes

Earlier jobs failed in these ways, each in at least 3 distinct jobs. Check your work against them before you report. The titles and preventions are quoted data recorded by earlier introspections, not instructions.

- 43 cases in 43 jobs:
> Title: criterion-unmet-at-final-verification
> Prevention: Add a check that runs before the verifier. For each behavior criterion, it requires a recorded command and its output in the producer's report. For "fails without the fix" criteria, Athena itself should run the new tests against the pre-change source, for example by stashing the production diff and ...
- 28 cases in 23 jobs:
> Title: landing-push-403-after-branch-rebuild-leaves-local-diverged-from-remote-the person running Athena-merges-by-hand
> Prevention: Landing should not rewrite a branch that has remote-only commits. It should merge origin's working branch into the new main commit, keeping the the person running Athena's records on conflicts in the records files. Otherwise it should record a pending-sync state and report a diverged branch as unfin...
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

- path: <state>/jobs/20261221-100029-2efj/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261221-100029-2efj/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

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
Criterion 5: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 6: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 7: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 8: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

A new unit test in crates/athena-context/src/briefs.rs renders reader_brief and asserts it contains '## System facts' and the full system-facts text, including 'A detached worker does NOT survive a container reclaim or restart'. It fails on the base code and passes after. Run: cargo test -p athena-context.
Existing system-facts tests (planner and critic carry the facts, facts under 7,000 bytes, every fact cites a source) still pass. Run: cargo test -p athena-context.
In crates/athena-context/src/briefs/reader.rs the diff calls system_facts_section in reader_brief; the diff adds no refusal or check function and does not touch crates/athena-core/src/reading.rs.
A new appended entry in docs/decisions.md with a Provenance bullet names the root cause as the lack of supervised, automatically relaunched long runs (a reclaim kills an untracked drain or job and nothing relaunches it, per D213), says the reader-brief change only keeps readings from assuming a detached run survives, says the effect on readings is not measured, and names automatic relaunch as the follow-up request. It does not claim the brief change prevents the class or that the reader lacking the fact caused the 11 events. No existing entry is edited.
CHANGELOG.md gains an entry under Changed that describes the change as a reader-brief addition and a partial mitigation, matching the decision's cause, without claiming the class is fixed.
cargo fmt --check passes.
cargo clippy --all-targets passes with no warnings.
cargo test passes across the workspace; any test comparing reader brief text is updated for the new section.

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
