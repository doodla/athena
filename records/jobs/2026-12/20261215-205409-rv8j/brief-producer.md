# Job 20261215-205409-rv8j: Keep pushed history an ancestor when landing resyncs the local branch

## Request (verbatim)

> Priority: high
> 
> Fix the root cause of a repeated failure: The landing combines two defects that the earlier cases showed separately. It rebuilds or resets the
> 
> The same cause has produced failures in more than one job. Find the cause where it originates and fix it there, so the whole class is prevented; do not work around one instance.
> 
> First ask what information the failing stage lacked, and change the code so that information is given to it: in its brief, in the system facts it is shown, or in the inputs its reader receives. Prefer this over any rule that refuses work.
> 
> A refusal rule is allowed only when giving the stage that information cannot prevent the failure. A request that adds one must state the expected share of past accepted readings the rule would refuse.
> 
> Failure class: landing-push-403-after-branch-rebuild-leaves-local-diverged-from-remote-the person running Athena-merges-by-hand (20261215-153722-ye9n)
> Cause: The landing combines two defects that the earlier cases showed separately. It rebuilds or resets the local branch onto main's merge commit without keeping the pushed history as an ancestor. It also treats the push as a final step with no pr...
> Seen 2 time(s) in 2 jobs. The introspections that record it:
> Introspection 20261215-153708-4ptf (job 20261215-072127-qat6); prevention it proposed: Make landing safe to push in three steps. First, before landing, check that the credential can write to the working branch and delete the CI branch, and stop with a clear permission message if it cannot. Second, when finishing, rebuild the ...
> Introspection 20261215-205351-b1xx (job 20261109-152932-vcpz); prevention it proposed: Change landing so that it (1) checks push permission to the working branch before landing and holds the batch with a clear permission message after a repeated 403; (2) moves the local branch onto the merged commit only after the push succee...
> 
> Acceptance:
> - The root cause is named in the change description and fixed where it originates, not at one instance
> - A test fails without the change and passes with it, for the cause and not only for one job
> - fmt, clippy and test pass
> 
> Files: crates/

## Reading (accepted by the user)

Root cause: resync_tip in crates/athena-core/src/land.rs replays the branch onto the host's merge commit with reset_keep, so the previously pushed head stops being an ancestor of the local branch. A later push then fails or diverges, and the person running Athena has to merge by hand. Fix: give the resync the pushed head as history it must keep, so the rebuilt tip descends from both the merge commit and the pushed head. This adds no refusal rule. It is a follow-up to jobs 20261215-072127-qat6 and 20261109-152932-vcpz, which are cited only as evidence.

Assumptions:
- Goal and audience: the person running Athena, who today must merge by hand after a landing push fails with HTTP 403 and leaves the local branch diverged from the remote. They should never need that. The two introspections (20261215-153708-4ptf, 20261215-205351-b1xx) propose the same prevention.
- Information the stage lacked: the landing step in land.rs resync_onto_merge/resync_tip knew only `landed`, `merged` and `head`. It did not know which commit was already pushed, so it rebuilt the branch with reset_keep onto a replay on `merged` and dropped the pushed head from the ancestry. The fix passes that pushed head (the remote head of the work branch) into the resync and keeps it as an ancestor.
- Code survey: read crates/athena-core/src/land.rs (resync_onto_merge at 340-368, resync_tip at 247-258), crates/athena-git/src/lib.rs (reset_keep 858, merge_ff_only 844), crates/athena-core/src/gh/landing.rs (land_pr 180, publish 548 with check_push and remote.push, reset_keep caller near 814), crates/athena-core/src/gh/remote.rs (Remote::push, remote_head) and crates/athena-core/src/gh/early.rs (publish_ci_branch, delete_ci_branch). Entry point is gh::landing::land_pr, which publishes the branch and then merges, followed by resync_onto_merge. No record or data file is added under crates/, so check_record_file and AnyRecord are not touched. Not verified: the exact call site of resync_onto_merge and whether the gh/landing.rs reset_keep at about line 814 is the same step. The producer must confirm both.
- Existing code: extend crates/athena-core/src/land.rs resync_tip/resync_onto_merge and crates/athena-git/src/lib.rs (replay, reset_keep). The existing tests in crates/athena-core/src/land.rs (for example a_job_lands_after_a_squash_rebuild_leaves_its_base_with_an_equal_tree) and crates/athena-core/src/gh/tests.rs must keep passing.
- Environment: the landing pushes to a GitHub origin with a token. The push can be refused with HTTP 403 for a missing scope, and the CI branch delete needs write permission as well. Reads and writes: the work branch and CI branch on the remote, and the local checkout. The change is exercised in tests only, with a fake Remote and local temporary git repositories. It makes no network call.
- Where the 403 itself comes from is outside the code: it is the credential's scope. The change fixes the local divergence. It also makes the landing report the push refusal clearly and leaves the local branch untouched until the push has succeeded, so the failure cannot strand the branch.
- No refusal rule is added. The expected share of newly refused past accepted readings is 0%, because the change gives the landing information and does not refuse any work.
- Previous job 20261215-072127-qat6 (a docs-only restart-tolerance design, landed, pass). Its minor findings are about docs/design/restart-tolerance.md. They do not touch landing code, so they do not apply here. Its five changed files are all dropped from this change and named in out_of_scope.
- Previous job 20261109-152932-vcpz (introspect.rs producer-report block, landed, pass). Its nits concern docs/design/defaults-loop.md staleness and a comment reword. They do not apply to landing, so they are not addressed here. Its two changed files, introspect.rs and CHANGELOG.md, are not kept as deliverables of this change; the CHANGELOG entry for this job is new, not a continuation.

## Acceptance criteria

1. [content] The change description names the root cause: the resync after a merge rebuilds the local branch onto the host's merge commit without keeping the already pushed head as an ancestor. A new CHANGELOG.md entry says so.
2. [content] In crates/athena-core/src/land.rs, resync_tip or resync_onto_merge takes the pushed head into account. Check the diff: the rebuilt tip is built so that both `merged` and the pushed head are ancestors of it.
3. [behavior] A new test in crates/athena-core/src/land.rs (or gh/tests.rs) sets up a local branch that has pushed a head, then a squash merge on the remote. After the resync it asserts the pushed head is an ancestor of the local tip, `merged` is an ancestor too, and the tree equals the replayed tree. Run `cargo test -p athena-core`. The test fails when the change is reverted. It covers the whole class (any squash or rebase merge), not one job's fixture.
4. [behavior] A new test using the fake Remote in crates/athena-core/src/gh/tests.rs makes the push return a 403-style error. It asserts the landing returns an error that names the permission problem and that the local branch tip is unchanged. Run `cargo test -p athena-core`. It fails without the change.
5. [behavior] After the resync, a plain fast-forward push of the local branch to the remote work branch is accepted. The test asserts remote_head is an ancestor of the new local tip. This is the outcome the person running Athena checks: no manual merge is needed.
6. [content] No new check or gate refuses a landing: the diff adds no path that refuses a reading that was accepted before. The expected share of newly refused past accepted readings is 0%.
7. [behavior] fmt, clippy and test pass. Evidence: the recorded Athena checks on the final tree, or `cargo fmt --check`, `cargo clippy`, `cargo test`.

## Expected deliverables

- crates/athena-core/src/land.rs (modify)
- crates/athena-core/src/gh/landing.rs (modify)
- crates/athena-core/src/gh/tests.rs (modify)
- crates/athena-git/src/lib.rs (modify)
- CHANGELOG.md (modify)

## Out of scope

- docs/design/restart-tolerance.md, docs/decisions.md, docs/design/async-drain.md and docs/decision-links.toml from job 20261215-072127-qat6: that docs work is dropped here, and its landed result is not reopened.
- crates/athena-core/src/introspect.rs from job 20261109-152932-vcpz: that work is dropped here and not reopened. docs/design/defaults-loop.md staleness is also left alone.
- A pre-landing permission probe or a new refusal rule that holds batches after a repeated 403. Giving the stage the pushed-history information is enough, so none is added.
- Changing the credential's scopes, athena.toml, defaults.toml, workflows or prompt files.
- Edits to existing entries of docs/decisions.md or anything under records/.

## User defaults that apply

- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The fix goes in resync_tip/resync_onto_merge, where the history is dropped, and not in a per-job workaround.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: New tests that fail without the change; fmt, clippy and test are required.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: Criteria check ancestry and unchanged branch state by running tests.
- mechanism: Rules that matter are enforced by mechanism, or explicitly marked prose-only. Here: The rule is enforced by the code path and the tests, not by prose.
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
- 13 cases in 13 jobs:
> Title: design-ignores-existing-code-caught-only-at-final-verdict
> Prevention: Add a required design-job step before the note is finished: every claim about what the code or host does (a refusal, a conflict, a race outcome) must name the code path or ref semantics that produces it, and a critic must check each such claim against the landing code. Each rule the note changes mus...
- 12 cases in 10 jobs:
> Title: criterion-requires-evidence-verifier-cannot-observe
> Prevention: Add a code check before the final verdict. For every behavior criterion that names commands, it confirms the job's recorded checks include a run of those commands against the final tree, and it attaches that run record as the evidence the verifier sees. When the diff touches only docs, Athena should...

40 more qualifying classes are left out.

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

- path: <state>/jobs/20261215-205409-rv8j/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261215-205409-rv8j/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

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
Criterion 5: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 6: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 7: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

The change description names the root cause: the resync after a merge rebuilds the local branch onto the host's merge commit without keeping the already pushed head as an ancestor. A new CHANGELOG.md entry says so.
In crates/athena-core/src/land.rs, resync_tip or resync_onto_merge takes the pushed head into account. Check the diff: the rebuilt tip is built so that both `merged` and the pushed head are ancestors of it.
A new test in crates/athena-core/src/land.rs (or gh/tests.rs) sets up a local branch that has pushed a head, then a squash merge on the remote. After the resync it asserts the pushed head is an ancestor of the local tip, `merged` is an ancestor too, and the tree equals the replayed tree. Run `cargo test -p athena-core`. The test fails when the change is reverted. It covers the whole class (any squash or rebase merge), not one job's fixture.
A new test using the fake Remote in crates/athena-core/src/gh/tests.rs makes the push return a 403-style error. It asserts the landing returns an error that names the permission problem and that the local branch tip is unchanged. Run `cargo test -p athena-core`. It fails without the change.
After the resync, a plain fast-forward push of the local branch to the remote work branch is accepted. The test asserts remote_head is an ancestor of the new local tip. This is the outcome the person running Athena checks: no manual merge is needed.
No new check or gate refuses a landing: the diff adds no path that refuses a reading that was accepted before. The expected share of newly refused past accepted readings is 0%.
fmt, clippy and test pass. Evidence: the recorded Athena checks on the final tree, or `cargo fmt --check`, `cargo clippy`, `cargo test`.

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
