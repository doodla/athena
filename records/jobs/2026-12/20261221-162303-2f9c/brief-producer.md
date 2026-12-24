# Job 20261221-162303-2f9c: Link repeated causes to their fixing change; count only later sightings

## Request (verbatim)

> Priority: high
> 
> Link each failure cause to the change that fixed it, and count only sightings after that change.
> 
> Sri on 21 December: "build all five" and, about repeat filings: "What's the underlying issue there. If something was fixed, why is it getting pointed to again".
> 
> What we see: Athena counts sightings of a cause forever and never records which change fixed it; a cause counts as addressed when a request for it lands, not when the failure stops. On 21 December Hestia filed a repeated failure ("the reading cited past jobs by id but nothing resolved those ids to their deliverables") from 5 sightings, all between 29 October and 10 November. The checker showed in 2 minutes that today's code already handles it, with an existing test, and the job was rejected ($1.37). In the same week one cause had been filed 9 times and another 6.
> 
> Wanted: each cause records the change that fixed it; only sightings after that change count; a sighting after a fix is reported as "the fix did not work", which is the useful signal. Before filing, Hestia checks whether the failure still happens on today's code.

## Reading (accepted by the user)

Hestia's repeated-cause review records the landed request that fixed each cause, counts only sightings recorded after that landing, and reports a later sighting as "the fix did not work". Before filing, error_review skips causes with no sighting after the fix. Goal: stop repeat filings like the rejected 21 December one ($1.37). Audience: Sri and `athena status` readers.

Assumptions:
- Code survey: read crates/athena-core/src/hestia.rs: REPEAT_JOBS, RepeatedCause, cause_key, addressing_request, repeated_causes (about lines 740-950), improvement_of, and error_review (line 2995). Entry is error_review, which uses repeated_causes. Today count() is introspections.len(), which counts every sighting. addressing_request already stops treating a landed request as addressing once a newer introspection exists, but it keeps no fix link. The display is repeated_causes_section in crates/athena-cli/src/display.rs line 1211. I did not read the records validation allow-list. The change adds fields to an in-memory struct and no record file, so no check_record_file or AnyRecord change is expected.
- Existing code: extend RepeatedCause and repeated_causes in crates/athena-core/src/hestia.rs, addressing_request, and repeated_causes_section in crates/athena-cli/src/display.rs. Update docs/design/hestia.md and add to docs/decisions.md. Nothing new is created apart from tests.
- Field meaning: RepeatedCause.introspections is documented as 'The introspections of the group, oldest first'. It stays the full list. A new field carries the fixing change (landed request job id and landing time), and a new field carries the sightings after it. count() and jobs use only the later sightings. The meaning of existing fields is not changed.
- The fixing change is the landed request job that cites one of the cause's introspections. Its landing time (outcome.at) is the cut-off. A sighting is an introspection recorded after that time. This reuses the data addressing_request already reads and needs no new records.
- 'Failure still happens on today's code' is decided from records only: sightings recorded after the fix landed. No live test is run. This answers the earlier open question as records-only, which is what the earlier reading assumed.
- Governance: athena.toml, defaults.toml and the workflows are not changed. No prompt files are changed, since prompt budgets are almost full.
- Term: 'sighting' means one recorded introspection that is a case of the cause (cause_key gives it a key).

## Acceptance criteria

1. [behavior] A unit test in crates/athena-core/src/hestia.rs builds 5 sightings of one cause (the 21 December case) all recorded before a landed request that cites them, and none after. `cargo test -p athena-core hestia` passes. The test shows repeated_causes reports 0 current sightings, so the cause is not repeated and error_review queues no new request.
2. [behavior] A unit test builds sightings of one cause in 2 distinct jobs recorded after the fixing request landed. `cargo test -p athena-core hestia` passes. The test shows the cause is flagged as 'the fix did not work', names the fixing job, counts only the later sightings, and queues one new request that cites the fix job. The test fails if post-fix counting is removed.
3. [content] RepeatedCause in crates/athena-core/src/hestia.rs has new fields for the fixing job and for the sightings after the fix. repeated_causes sets them. count(), jobs, and the REPEAT_JOBS test use only the sightings after the fix. A grep of hestia.rs for the new field names shows this.
4. [behavior] The `athena status` repeated-cause section (repeated_causes_section in crates/athena-cli/src/display.rs) prints the fixing job and the text 'the fix did not work' for a recurrence. A display test run with `cargo test -p athena-cli display` checks the printed line. The test fails if the wording is removed.
5. [behavior] error_review does not queue a request for a cause that has a landed fix and no sighting after it, and tells the user so in a line. A test run with `cargo test -p athena-core hestia` covers this. The test fails without the check.
6. [content] docs/design/hestia.md describes the fix link, post-fix counting, the 'fix did not work' report and the pre-filing check. CHANGELOG.md has an entry under Unreleased.
7. [content] The change is recorded in a new appended decision in docs/decisions.md, with a Provenance bullet citing Sri's 21 December request ('build all five' and the repeat-filings question). No existing entry is edited.
8. [behavior] `cargo test`, `cargo clippy --all-targets` and `cargo fmt --check` pass on the final tree. Recorded Athena checks on the same tree count as evidence. Existing Hestia tests change only where they relied on counting every sighting.

## Expected deliverables

- crates/athena-core/src/hestia.rs (modify)
- crates/athena-cli/src/display.rs (modify)
- docs/design/hestia.md (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)
- crates/athena-core/src/plan.rs (modify)
- docs/decision-links.toml (modify)

## Out of scope

- Running live tests or a build on current code from Hestia before filing.
- Changing prompt files, athena.toml or defaults.toml.
- Editing existing entries in docs/decisions.md or anything under records/.
- The other items in Sri's 'build all five' list.

## User defaults that apply

- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: The criteria require tests, and cargo test, clippy and fmt passing.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: The criteria check the 21 December and recurrence cases by running tests.
- strangers: Code, commits, docs, and records are written for an outside reader. Here: The design doc, changelog and decision entry are written for an outside reader.
- small: Prefer one focused change; size is a design choice, not a wish list. Here: The change stays within the repeated-cause review and its display.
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
- 20 cases in 10 jobs:
> Title: untracked-long-run-killed-by-container-reclaim
> Prevention: Run the drain under a supervisor that starts again after a container restart. On start it should read the remaining daily budget from records and re-queue or resume any job found interrupted. Setup would install this supervisor. The status page would show the drain's liveness and its last start. Dra...

45 more qualifying classes are left out.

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

## Tests that touch shared process or machine state

Cargo runs a crate's tests in parallel in one process. A test that touches state shared by that process or by the machine passes alone and can fail in the whole run, or in some orders. That state is lock files and `flock`, environment variables, the current directory, fixed paths or ports, and file descriptors that child processes inherit. For each test you add or change that touches such state, isolate the state per test (a per-test temporary directory, or a path passed in), or serialize the tests that share it, or poll for the state with a bounded wait. Before you report, run the whole crate with `cargo test -p <crate>`, in parallel as cargo runs it and not with `--test-threads=1`, in the foreground or as a tracked run, and read the output. Report a criterion that a test shows as met only from output you have seen; a test that fails in that run is not met, even if it passes alone. A criterion that only Athena's recorded checks can show stays left to them, as the `criteria_check` section says.

A new test must not share a lock file, a slot directory, an environment variable or a working-copy marker with another test: give it its own temporary directory (in this repository `Fixture` in the cli tests gives each test its own state and slot directories, and `Fixture::slot_queue` a queue over them). A lock taken with `flock` belongs to the open file description, not to the handle you close: a child that another test thread forks holds a copy of every open descriptor until it execs, so a lock you released can look held for a few milliseconds. Release a lock you add with an explicit unlock (`File::unlock` in Rust), and probe right after a release only through such a guard or a bounded poll.

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree | doc
- chmod (paths inside your working directory)
- git status | diff | log | show
- grep (paths inside your working directory)
- head (paths inside your working directory)
- ls (paths inside your working directory)
- mv (paths inside your working directory)
- rm (paths inside your working directory)
- tail (paths inside your working directory)
- wc (paths inside your working directory)

## Working directory

A snapshot of the base commit's files, with a one-commit git repository of its own. records/, the owner's private files, and history are absent by design. Your edits become the candidate.

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261221-162303-2f9c/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261221-162303-2f9c/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## What the verifier sees

The verifier sees only the candidate diff, in a fresh snapshot. It does not see your commands, output, or reasoning. Evidence for a behavior criterion must cite commands the verifier can run itself in that snapshot; your own git status and git diff runs do not count as evidence. Commit hashes made during verification do not exist in the real history, so never pin or cite a commit hash made during verification in code, docs, or design-revision text (BRIEF.md included); describe the content instead. The one exception is the pinned instance: when the brief has a "Pinned source" section, cite its url, ref and SHA as given.

## Make your evidence checkable

Every acceptance criterion must be checkable from the snapshot, the diff or the commands the verifier runs, never from the producer's report or change description, which the verifier does not see. Prefer a test in your change that shows the property. Add a new file for evidence only when a deliverable or a criterion names it. Your report is still where you state what you ran or read; the rule only means the verifier does not rely on it. If a criterion can be shown only from your report, report it unmet and begin its evidence with `not checkable by the verifier`; do not invent a file.

## How the verifier checks each criterion

The verifier sees only the diff and the commands it runs itself. Before you report, check each criterion yourself the way its line below says, and give that evidence in its criteria_check entry. This is guidance: nothing here refuses or holds your work.

Criterion 1: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 2: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 3: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 4: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 5: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 6: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 7: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 8: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

A unit test in crates/athena-core/src/hestia.rs builds 5 sightings of one cause (the 21 December case) all recorded before a landed request that cites them, and none after. `cargo test -p athena-core hestia` passes. The test shows repeated_causes reports 0 current sightings, so the cause is not repeated and error_review queues no new request.
A unit test builds sightings of one cause in 2 distinct jobs recorded after the fixing request landed. `cargo test -p athena-core hestia` passes. The test shows the cause is flagged as 'the fix did not work', names the fixing job, counts only the later sightings, and queues one new request that cites the fix job. The test fails if post-fix counting is removed.
RepeatedCause in crates/athena-core/src/hestia.rs has new fields for the fixing job and for the sightings after the fix. repeated_causes sets them. count(), jobs, and the REPEAT_JOBS test use only the sightings after the fix. A grep of hestia.rs for the new field names shows this.
The `athena status` repeated-cause section (repeated_causes_section in crates/athena-cli/src/display.rs) prints the fixing job and the text 'the fix did not work' for a recurrence. A display test run with `cargo test -p athena-cli display` checks the printed line. The test fails if the wording is removed.
error_review does not queue a request for a cause that has a landed fix and no sighting after it, and tells the user so in a line. A test run with `cargo test -p athena-core hestia` covers this. The test fails without the check.
docs/design/hestia.md describes the fix link, post-fix counting, the 'fix did not work' report and the pre-filing check. CHANGELOG.md has an entry under Unreleased.
The change is recorded in a new appended decision in docs/decisions.md, with a Provenance bullet citing Sri's 21 December request ('build all five' and the repeat-filings question). No existing entry is edited.
`cargo test`, `cargo clippy --all-targets` and `cargo fmt --check` pass on the final tree. Recorded Athena checks on the same tree count as evidence. Existing Hestia tests change only where they relied on counting every sighting.

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
