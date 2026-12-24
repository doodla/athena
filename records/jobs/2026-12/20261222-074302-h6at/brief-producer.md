# Job 20261222-074302-h6at: Write job records to athena/records so landings stop resetting them

## Request (verbatim)

> Priority: high
> 
> Keep job records apart from the code, so landings stop resetting them.
> 
> Sri on 21 December: "build all five".
> 
> What we see: job records are committed on the same branch as code. Each landing resets that branch onto main, and the person running Athena merges the records back by hand: 35 times in the week to 21 December, each logged as a carried-state intervention. A merge left half-done by one such reset made a push fail. A move of records to their own branch was designed in November, paused for speed, and five more designs on this followed without being built.
> 
> Wanted: records live where a landing cannot reset them, written by Athena without hand merging, and still readable by every role that reads them today. Judge it by carried-state interventions falling to zero.
> 
> Sri on 18 December: "keep at it. No arbitrary job failures. If something fails, keep at it till it works, or is deemed impossible."
> 
> What happened to the first filing of this request: it was closed as deemed impossible before any work ran. Three readings were refused by the same reading rule (it asked for a test on a realistic-branch fixture), and the queue counted three refused readings as impossible.

## Reading (accepted by the user)

Finish the records move of docs/design/records-history.md (job 7 and step 7b): Athena writes every job record and intervention to the `athena/records` branch with the existing `RecordsWriter`, keeps the records worktree at the branch tip, and every reader reads it. A landing then rebuilds only code, so nobody merges records back by hand. Audience: Sri and the person running Athena, who judge it by carried-state interventions falling to zero.

Assumptions:
- Goal and audience: records live where a landing cannot reset them, are written by Athena without hand merging, and stay readable by every role. Sri and the person running Athena judge it by carried-state interventions falling to zero.
- Previous result: the first filing of this request was closed as deemed impossible before any work ran (three readings refused by the realistic-branch fixture rule, `check_history_fixture`). Its job id is not in the brief. It changed no file, so there is nothing to keep or exclude. This reading addresses it by naming the realistic-branch fixture, with an intervention commit, a records-only commit and the job landing, in the first behavior criterion. Reading 1 of this job is kept in substance and narrowed to checkable wording.
- 'Build all five' is read as: build the records move in full now, not another design. The five later designs are not identifiable in the copy I read (docs/design holds only records-history.md on this subject); the one design followed is docs/design/records-history.md, job 7 and step 7b. If the five designs differ from it, the planner should say so.
- Code survey: read crates/athena-core/src/commits.rs (`Committer::commit_records`, `commit_records_with`, `commit_records_in` commit records on the current work branch: the writer seam and entry point; `message_for_parent` already strips trailers after C0), crates/athena-git/src/records_branch.rs (`RecordsWriter::append`, `sync_from`, `append_to_remote`, compare-and-swap with retry), crates/athena-core/src/store.rs and crates/athena-gate/src/records.rs (`load_current` reads the worktree when the directory exists, else the treeish; resolution order is worktree first, then tree), crates/athena-data/src/paths.rs (`records_worktree`), crates/athena-core/src/land.rs (work-branch rebuild, `published_heads`, `cutover_state`), crates/athena-core/src/reading/surveys.rs (`check_history_fixture`), crates/athena-cli/tests/cutover_fixture.rs. Records validation: no new record type is added; existing types keep their `check_record_file` / `AnyRecord` coverage. The property is measured directly: tests inspect the tip of `athena/records` and the work branch's commits in a local bare remote, and the outcome by counting `carried-state` intervention records.
- Existing code: crates/athena-git/src/records_branch.rs (`RecordsWriter`), crates/athena-core/src/store.rs (`Records::load_current`), crates/athena-gate/src/records.rs (`RecordSet::load_current`), crates/athena-data/src/paths.rs (`records_worktree`), crates/athena-core/src/test_support.rs (the cutover fixture, D120), docs/design/records-history.md. The job extends these and creates no parallel writer, loader or fixture.
- Environment: tests run on the local machine against a temporary repository and a local bare remote, with no network; they read and write only that fixture's `athena/records` branch. In production Athena pushes to `athena/records` on origin with the push permission it already uses for landing records (D119); the verifier has read-only access to the snapshot and reaches no real records branch or history, so the outcome count on real records is checked later.
- Field meaning: `[history] cutover_job` (athena.toml:159-163: 'the id of the job whose landing is the cutover ... Commits up to and including C0 are judged by the old rules; later commits only by the attribution check'). It is reused unchanged as the switch for writing records to the branch, which fits because the trailer stop already keys on it (`message_for_parent`). Live value: "20261025-001232-vesh". The worktree path is the existing `records_worktree(state_dir)` = `<state>/records-worktree`; no new config key is expected.
- The cutover (C0) has already happened: athena.toml names the cutover job, landings and the import are on `athena/records`, and trailers are no longer written. What is left is the writer for per-job records and interventions, creation and refresh of the worktree, and the readers of section 14.2.
- `records/` stays on main, frozen; removing it is job 8 of the design, two weeks after this lands.
- The job is large for one producer run. The design allows a split inside job 7 (writer and worktree first, then readers); the planner may propose that split with evidence, but writing without the readers moved would hide new records from roles, so the two belong in one landing.

## Acceptance criteria

1. [behavior] Run `cargo test -p athena-cli --test cutover_fixture`. On the realistic-branch fixture (main with the legacy-exempt commits and C0, then at least one intervention commit, one records-only commit and the job landing, plus a retry-after-block landing of a job blocked once and retried), the history check and the attribution check classify each commit as intended: pre-cutover commits by the legacy rule, the intervention commit without a finding, the job landing and the retry-after-block landing attributed from records on `athena/records`. The fixture is the shared one in `crates/athena-core/src/test_support.rs`, extended, not a new one.
2. [behavior] Run `cargo test -p athena-cli --test lifecycle`. A job run end to end through the real `athena` binary against a local bare remote writes its reading, verification and outcome records to `athena/records`; after `land`, `git diff` of the code commit on main shows no path under `records/`, the work branch holds no commit that adds a file under `records/`, and `athena status` still lists the job with its verdict. The test fails if a job record is committed on the work branch.
3. [behavior] Run `cargo test -p athena-core`. A landing that rebuilds the work branch onto an advanced main, while a second job's records are written meanwhile, loses no record: every record written before the rebuild is at the tip of `athena/records` afterwards. A second writer whose push is rejected retries and both records land. A records branch left ahead of or behind the worktree by an interrupted write is repaired by the next write, which then pushes without error.
4. [behavior] Run `cargo test -p athena-core` and `cargo test -p athena-gate`. With the records worktree present, each reader listed in docs/design/records-history.md sections 13 and 14.2 (status, mistakes and trace, review, retry carry and the reference forecast, audit, audience, introspection, proposals, the steward workspace, hestia reviews, the drain's own load) returns the same result from the worktree as from `records/` at C0 for the same records, and sees a record written after C0 that is absent from `records/` on the work branch. The worktree is brought to the branch tip before a read. Reuses `Records::load_current` and `RecordSet::load_current`.
5. [behavior] Run `cargo test -p athena-cli --test drain`. A drain of two queued jobs through the real binary lands both; each job's landing record is on `athena/records`, and no step merges or re-commits records onto the work branch. The test fails when a landing leaves any job record only on the work branch.
6. [behavior] Run `cargo fmt --check`, `cargo clippy --all-targets` and `cargo test` as separate commands, or cite Athena's recorded passing checks on the same final tree. All pass, including `system_facts_budgets_match_computed`.
7. [content] `git diff` shows no change to any prompt file under `crates/*/prompts/`, to `athena.toml`, `defaults.toml` or `.github/workflows/`; changes are limited to the deliverables and CHANGELOG.md. If the producer finds the required check or `[history]` keys must change, it revises the deliverables with a recorded reason instead of editing them silently.
8. [content] docs/design/records-history.md section 14 says which writers and readers moved and lists none of the section 14.2 readers as still on `records/` (or names each one left with its reason). A new appended entry in docs/decisions.md records the move with a Provenance bullet citing Sri's 21 December words 'build all five' and 18 December words 'keep at it'; no existing entry is edited. CHANGELOG.md says job records are written to `athena/records` and a landing no longer resets them.
9. [content] Outcome check, written in the new docs/decisions.md entry: the records measure is the count of intervention records of category `carried-state` (`InterventionCategory::CarriedState`) dated after this job lands, read from real records on `athena/records`; expected range 0 per week, against the baseline of 35 in the week to 21 December that the request reports (independent source: the request, not this job's tests). The entry says this is checked by a later review of real records, not by the fixture tests.

## Expected deliverables

- crates/athena-core/src/commits.rs (modify)
- crates/athena-git/src/records_branch.rs (modify)
- crates/athena-core/src/store.rs (modify)
- crates/athena-gate/src/records.rs (modify)
- crates/athena-data/src/paths.rs (modify)
- crates/athena-core/src/land.rs (modify)
- crates/athena-core/src/reading.rs (modify)
- crates/athena-core/src/manage.rs (modify)
- crates/athena-core/src/status.rs (modify)
- crates/athena-core/src/run/mod.rs (modify)
- crates/athena-core/src/run/close.rs (modify)
- crates/athena-core/src/review.rs (modify)
- crates/athena-core/src/auditor.rs (modify)
- crates/athena-core/src/audience.rs (modify)
- crates/athena-core/src/steward.rs (modify)
- crates/athena-core/src/introspect.rs (modify)
- crates/athena-core/src/proposals.rs (modify)
- crates/athena-core/src/hestia.rs (modify)
- crates/athena-core/src/work_decisions.rs (modify)
- crates/athena-core/src/watcher.rs (modify)
- crates/athena-core/src/disk.rs (modify)
- crates/athena-core/src/evidence_labels.rs (modify)
- crates/athena-core/src/code_health.rs (modify)
- crates/athena-core/src/design_surface.rs (modify)
- crates/athena-core/src/scope_guard.rs (modify)
- crates/athena-core/src/gh/landing.rs (modify)
- crates/athena-core/src/gh/records.rs (modify)
- crates/athena-core/src/reconcile.rs (modify)
- crates/athena-core/src/pr_check.rs (modify)
- crates/athena-gate/src/attribution.rs (modify)
- crates/athena-gate/src/history.rs (modify)
- crates/athena-core/src/test_support.rs (modify)
- crates/athena-cli/src/main.rs (modify)
- crates/athena-cli/src/drain.rs (modify)
- xtask/src/walltime.rs (modify)
- crates/athena-cli/tests/cutover_fixture.rs (modify)
- crates/athena-cli/tests/lifecycle.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- crates/athena-cli/tests/common/mod.rs (modify)
- crates/athena-cli/tests/trailer_stop.rs (modify)
- crates/athena-cli/tests/retry.rs (modify)
- docs/design/records-history.md (modify)
- docs/decisions.md (modify)
- docs/records.md (modify)
- docs/system-facts.md (modify)
- CHANGELOG.md (modify)

## Out of scope

- Removing `records/` from main's tree and emptying `[history] exempt` (job 8 of the design, two weeks later).
- Governance files: athena.toml, defaults.toml and .github/workflows/ are not changed; `[history] cutover_job` is read as it is.
- Host branch rules on `athena/records` and on main (set by the user on the host).
- Changing the reading rule `check_history_fixture` or the keep-at-it ladder that closed the first filing as deemed impossible.
- Prompt files: no prompt grows (reader and verifier sets have 13 and 3 tokens left).
- Rewriting or moving existing records, or editing past entries of docs/decisions.md.

## User defaults that apply

- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The records writer seam (`Committer::commit_records*`) moves to the records branch, instead of automating the hand merge after each reset.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: Criteria check records at the tip of `athena/records` and their absence on the work branch after a real run, not that functions exist.
- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: The outcome is the count of `carried-state` interventions on real records after landing: expected 0 against 35.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: fmt, clippy and the full test suite are a criterion.
- designed: Significant designs are written down with alternatives and reviewed before they are built. Here: The existing reviewed design docs/design/records-history.md is followed and its section 14 updated; a new decision records the move.
- buy-first: Adopt good, maintained tools and crates before building; build only for needs they don't meet, and record the call. Here: Reuses the existing `RecordsWriter` and git worktrees; no new crate.
- small: Prefer one focused change; size is a design choice, not a wish list. Here: One seam for writes and one for reads; removal of `records/` from main and config changes are left out.
- thrash-stop: If the same item fails twice in a loop, the loop stops and reports thrashing. Prose-only: no loop code detects it yet. Here: The writer's push retry stays bounded (`with_max_attempts`) and reports failure instead of looping.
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

- path: <state>/jobs/20261222-074302-h6at/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261222-074302-h6at/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## What the verifier sees

The verifier sees only the candidate diff, in a fresh snapshot. It does not see your commands, output, or reasoning. Evidence for a behavior criterion must cite commands the verifier can run itself in that snapshot; your own git status and git diff runs do not count as evidence. Commit hashes made during verification do not exist in the real history, so never pin or cite a commit hash made during verification in code, docs, or design-revision text (BRIEF.md included); describe the content instead. The one exception is the pinned instance: when the brief has a "Pinned source" section, cite its url, ref and SHA as given.

## Make your evidence checkable

Every acceptance criterion must be checkable from the snapshot, the diff or the commands the verifier runs, never from the producer's report or change description, which the verifier does not see. Prefer a test in your change that shows the property. Add a new file for evidence only when a deliverable or a criterion names it. Your report is still where you state what you ran or read; the rule only means the verifier does not rely on it. If a criterion can be shown only from your report, report it unmet and begin its evidence with `not checkable by the verifier`; do not invent a file.

## How the verifier checks each criterion

The verifier sees only the diff and the commands it runs itself. Before you report, check each criterion yourself the way its line below says, and give that evidence in its criteria_check entry. This is guidance: nothing here refuses or holds your work.

Criterion 1: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 2: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 3: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 4: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 5: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 6: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 7: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 8: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 9: a named file or diff line: cite the path, and the diff line, that shows it.

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

Run `cargo test -p athena-cli --test cutover_fixture`. On the realistic-branch fixture (main with the legacy-exempt commits and C0, then at least one intervention commit, one records-only commit and the job landing, plus a retry-after-block landing of a job blocked once and retried), the history check and the attribution check classify each commit as intended: pre-cutover commits by the legacy rule, the intervention commit without a finding, the job landing and the retry-after-block landing attributed from records on `athena/records`. The fixture is the shared one in `crates/athena-core/src/test_support.rs`, extended, not a new one.
Run `cargo test -p athena-cli --test lifecycle`. A job run end to end through the real `athena` binary against a local bare remote writes its reading, verification and outcome records to `athena/records`; after `land`, `git diff` of the code commit on main shows no path under `records/`, the work branch holds no commit that adds a file under `records/`, and `athena status` still lists the job with its verdict. The test fails if a job record is committed on the work branch.
Run `cargo test -p athena-core`. A landing that rebuilds the work branch onto an advanced main, while a second job's records are written meanwhile, loses no record: every record written before the rebuild is at the tip of `athena/records` afterwards. A second writer whose push is rejected retries and both records land. A records branch left ahead of or behind the worktree by an interrupted write is repaired by the next write, which then pushes without error.
Run `cargo test -p athena-core` and `cargo test -p athena-gate`. With the records worktree present, each reader listed in docs/design/records-history.md sections 13 and 14.2 (status, mistakes and trace, review, retry carry and the reference forecast, audit, audience, introspection, proposals, the steward workspace, hestia reviews, the drain's own load) returns the same result from the worktree as from `records/` at C0 for the same records, and sees a record written after C0 that is absent from `records/` on the work branch. The worktree is brought to the branch tip before a read. Reuses `Records::load_current` and `RecordSet::load_current`.
Run `cargo test -p athena-cli --test drain`. A drain of two queued jobs through the real binary lands both; each job's landing record is on `athena/records`, and no step merges or re-commits records onto the work branch. The test fails when a landing leaves any job record only on the work branch.
Run `cargo fmt --check`, `cargo clippy --all-targets` and `cargo test` as separate commands, or cite Athena's recorded passing checks on the same final tree. All pass, including `system_facts_budgets_match_computed`.
`git diff` shows no change to any prompt file under `crates/*/prompts/`, to `athena.toml`, `defaults.toml` or `.github/workflows/`; changes are limited to the deliverables and CHANGELOG.md. If the producer finds the required check or `[history]` keys must change, it revises the deliverables with a recorded reason instead of editing them silently.
docs/design/records-history.md section 14 says which writers and readers moved and lists none of the section 14.2 readers as still on `records/` (or names each one left with its reason). A new appended entry in docs/decisions.md records the move with a Provenance bullet citing Sri's 21 December words 'build all five' and 18 December words 'keep at it'; no existing entry is edited. CHANGELOG.md says job records are written to `athena/records` and a landing no longer resets them.
Outcome check, written in the new docs/decisions.md entry: the records measure is the count of intervention records of category `carried-state` (`InterventionCategory::CarriedState`) dated after this job lands, read from real records on `athena/records`; expected range 0 per week, against the baseline of 35 in the week to 21 December that the request reports (independent source: the request, not this job's tests). The entry says this is checked by a later review of real records, not by the fixture tests.

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
