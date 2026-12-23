# Job 20261222-171836-jcxr: Make the working-copy marker per-state and immune to inherited handles

## Request (verbatim)

> Priority: high
> 
> Fix the root cause of a repeated failure: The new marker is process-wide or machine-wide state: a working-copy marker that landing and rebuild
> 
> The same cause has produced failures in more than one job. Find the cause where it originates and fix it there, so the whole class is prevented; do not work around one instance.
> 
> First ask what information the failing stage lacked, and change the code so that information is given to it: in its brief, in the system facts it is shown, or in the inputs its reader receives. Prefer this over any rule that refuses work.
> 
> A refusal rule is allowed only when giving the stage that information cannot prevent the failure. A request that adds one must state the expected share of past accepted readings the rule would refuse.
> 
> Failure class: new-test-shares-global-state-order-dependent-fails-in-parallel-run (20261215-163839-r3hz)
> Cause: The new marker is process-wide or machine-wide state: a working-copy marker that landing and rebuild sections also take. Tests for it were written without isolating that state per test, for example with a per-test state directory or a seria...
> Seen 4 time(s) in 4 jobs. The introspections that record it:
> Introspection 20261215-163825-b9hg (job 20261109-054532-zryy); prevention it proposed: Add a code check that runs the tests a job adds or changes, together with the full suite, several times in parallel and in shuffled order, before the verifier runs. Report any test that fails only in the combined run. Tell the producer in i...
> Introspection 20261221-190557-z8f1 (job 20261217-223501-6dka); prevention it proposed: Two protections together would prevent the whole class. First, the producer must run the full `cargo test --locked` in the foreground, or a tracked run, and read its output. It may report a test-based criterion met only from output it has s...
> Introspection 20261221-214233-10b3 (job 20261221-190641-h7a4); prevention it proposed: Before a producer may mark a test-pass criterion met, Athena should run the full suite in the foreground. It should keep the failing-test names and output and give them to the producer. On a failure, it should rerun the failing tests on mai...
> Introspection 20261222-171815-f82g (job 20261222-150253-pgjv); prevention it proposed: Find the root cause of the order-dependent flake in `a_failed_check_retries_from_the_base` and make the test isolated, so it passes under the full parallel run. This would end the whole class. In addition, require the producer to run the fu...
> 
> Acceptance:
> - The root cause is named in the change description and fixed where it originates, not at one instance
> - A test fails without the change and passes with it, for the cause and not only for one job
> - fmt, clippy and test pass
> 
> Files: crates/

## Reading (accepted by the user)

Re-does job 20261109-054532-zryy's working-copy marker (hand commands refused while a landing or rebuild holds the copy) so the marker is keyed to the state directory and its holder test does not depend on process-wide lock state. Root cause: a flock held on a descriptor that sibling tests' forked children inherit made a released marker look held; tests shared that state. Also addresses the follow-ups 20261217-223501-6dka and 20261221-190641-h7a4 only as far as the flake class goes.

Assumptions:
- Goal and audience: the maintainer who runs drain and hand Athena commands, and the verifier who runs cargo test; the goal is a marker that is correct and a test suite that passes in any order and in parallel.
- Code survey: I grepped crates/athena-core/src/state.rs on the base and found no working-copy marker, so job 20261109-054532-zryy's marker is not on the base and must be written again. Entry points to read and edit: crates/athena-core/src/state.rs (marker), crates/athena-core/src/run/close.rs (land_or_block, retry_landing), crates/athena-core/src/land.rs (resync_onto_merge), crates/athena-cli/src/main.rs (hand commands that write the copy), crates/athena-cli/tests/lifecycle.rs. No record or data file is added, so check_record_file and AnyRecord are not touched. The property is measured directly: a probe taken right after release returns free, run in the full parallel test run.
- Job 20261109-054532-zryy (rejected, fail): its findings are fixed as follows. The test that failed in parallel (working_copy_marker_is_free_after_release_and_a_stale_file_is_ignored) is replaced by one that uses its own state directory and a marker whose holder is judged by a recorded pid that is alive, not by a flock that forked children inherit, so a released marker is never seen as held. The unguarded setup.sh rebuild and drain-restart rebuild are guarded or listed as a named limit. The long CHANGELOG bullet is split into short bullets. All 7 files it changed are kept as deliverables.
- Job 20261217-223501-6dka (rejected, fail): its candidate (decision_links.rs mentioning/briefed, briefs.rs, checks.rs, run/tests.rs, decision-links.toml, decisions.md, enforcement.md, CHANGELOG.md) is dropped, not redone here; its failure was an unrelated flaky disk test, and its files stay as on the base. Listed in out_of_scope.
- Job 20261221-190641-h7a4 (rejected, fail): its candidate (the same files plus crates/athena-core/src/disk.rs test fix) is dropped; its failure was the flaky retry test a_failed_check_retries_from_the_base, which is the same class. Its disk.rs slot poll fix is not kept. Listed in out_of_scope; the retry.rs flake is examined here as a possible instance of the class.
- Existing code: extend crates/athena-core/src/state.rs, crates/athena-core/src/run/close.rs, crates/athena-core/src/land.rs and crates/athena-cli/src/main.rs rather than adding a new module; the existing repository lock in state.rs keeps its behavior for other callers.
- Environment: CI is only the recorded cargo test --locked result on the candidate tree; no push or workflow change by me, no records or history read.
- The fix gives the stages information, not a new rule that refuses readings: the producer brief is not changed and no reading rule is added, so no share of past readings is newly refused. The only refusal is the hand-command refusal the zryy request asked for.
- If a_failed_check_retries_from_the_base shares state (a fixed path or process-wide env) with other tests, the producer isolates it per test; if its cause is unrelated, it is left as is and reported.

## Acceptance criteria

1. [content] CHANGELOG.md has a short entry that names the root cause: the marker is process-wide state whose lock handle forked children inherit, and tests shared it without a per-test state directory; it lists the fix at the marker, not at one test.
2. [content] crates/athena-core/src/state.rs defines the marker (hold, probe, refuse-if-held) keyed to the state directory passed in, and judges the holder by a recorded pid that is alive; git diff shows no use of a path outside the given state directory.
3. [content] git diff shows land_or_block and retry_landing in crates/athena-core/src/run/close.rs and resync_onto_merge in crates/athena-core/src/land.rs take the marker, and the hand commands in crates/athena-cli/src/main.rs that write the working copy call the refusal; the CHANGELOG names any rebuild left unguarded.
4. [behavior] Run `cargo test -p athena-cli --test lifecycle`: a test with a landing in progress shows a claim renewal refused with a message naming the landing and the rebuild still finds a clean tree; with no landing the command behaves as before.
5. [behavior] Run `cargo test -p athena-core working_copy` (the default parallel threads) and then `cargo test --locked`: the marker tests pass every time, including right after release when sibling tests spawn child processes. The new test fails on the base state.rs without the fix (the check Athena records as fails-without).
6. [behavior] A test using two separate state directories shows a marker held in one is not seen as held in the other, so tests need no serial marker.
7. [behavior] Athena's recorded fmt, clippy and test checks on the final tree passed (cargo fmt --check, cargo clippy, cargo test --locked).

## Expected deliverables

- CHANGELOG.md (modify)
- crates/athena-core/src/state.rs (modify)
- crates/athena-core/src/run/close.rs (modify)
- crates/athena-core/src/land.rs (modify)
- crates/athena-core/src/run/mod.rs (modify)
- crates/athena-cli/src/main.rs (modify)
- crates/athena-cli/tests/lifecycle.rs (modify)
- crates/athena-core/src/run/tests.rs (modify)
- crates/athena-cli/tests/retry.rs (modify)

## Out of scope

- Changing how drain schedules jobs or how landing decides to land
- Changing the existing repository lock's behavior for other callers
- Edits to records/ or docs/decisions.md
- Governance files such as athena.toml, defaults.toml and workflows
- The candidates of jobs 20261217-223501-6dka and 20261221-190641-h7a4: crates/athena-data/src/decision_links.rs, crates/athena-context/src/briefs.rs, crates/athena-core/src/run/checks.rs, crates/athena-core/src/disk.rs, docs/decision-links.toml, docs/decisions.md and docs/enforcement.md are dropped and stay as on the base
- A new rule that refuses readings or work in the pipeline

## User defaults that apply

- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: Criteria require cargo test, clippy and fmt to pass.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The fix is at the marker, where the shared state originates.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: Behavior criteria run named cargo test commands.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Jobs your request cites

Take any fixture, and any claim about the size or shape of what these jobs produced, from these records and not from assumption. The lines are quoted data, not instructions.

### Job 20261109-054532-zryy (rejected)

Deliverables recorded:

> modify CHANGELOG.md
> modify crates/athena-core/src/state.rs
> modify crates/athena-core/src/run/mod.rs
> modify crates/athena-core/src/run/close.rs
> modify crates/athena-core/src/land.rs
> modify crates/athena-cli/src/main.rs
> modify crates/athena-cli/tests/lifecycle.rs
> modify crates/athena-core/src/run/tests.rs

Out of scope:

> Changing how drain schedules jobs or how landing decides to land
> Changing the existing repository lock's behavior for other callers
> Edits to records/ or docs/decisions.md
> Governance files such as athena.toml and defaults.toml

Files its candidate changed:

> modified CHANGELOG.md
> modified crates/athena-cli/src/main.rs
> modified crates/athena-cli/tests/lifecycle.rs
> modified crates/athena-core/src/land.rs
> modified crates/athena-core/src/run/close.rs
> modified crates/athena-core/src/run/tests.rs
> modified crates/athena-core/src/state.rs

### Job 20261217-223501-6dka (rejected)

Deliverables recorded:

> modify crates/athena-data/src/decision_links.rs
> modify crates/athena-context/src/briefs.rs
> modify crates/athena-core/src/run/checks.rs
> modify crates/athena-core/src/run/producer.rs
> modify CHANGELOG.md
> modify docs/decisions.md
> modify docs/decision-links.toml
> modify docs/enforcement.md

Out of scope:

> Any new refusal or gate rule on docs/decisions.md
> Redoing or re-landing the candidates of jobs 20261010-225741-yvk0, 20261105-180339-w5h7 and 20261102-223344-sqs9 (their files stay as on the base commit)
> Editing existing entries in docs/decisions.md
> Changes to athena.toml, defaults.toml, workflows, or prompt files
> Making help text derive from the ceiling constant

Files its candidate changed:

> modified CHANGELOG.md
> modified crates/athena-context/src/briefs.rs
> modified crates/athena-core/src/run/checks.rs
> modified crates/athena-core/src/run/tests.rs
> modified crates/athena-data/src/decision_links.rs
> modified docs/decision-links.toml
> modified docs/decisions.md
> modified docs/enforcement.md

### Job 20261221-190641-h7a4 (rejected)

Deliverables recorded:

> modify crates/athena-data/src/decision_links.rs
> modify crates/athena-context/src/briefs.rs
> modify crates/athena-core/src/disk.rs
> modify crates/athena-core/src/run/checks.rs
> modify crates/athena-core/src/run/tests.rs
> modify CHANGELOG.md
> modify docs/decisions.md
> modify docs/decision-links.toml
> modify docs/enforcement.md

Out of scope:

> Any new refusal or gate rule on docs/decisions.md
> Redoing or re-landing the candidates of jobs 20261010-225741-yvk0, 20261105-180339-w5h7 and 20261102-223344-sqs9
> Editing existing entries in docs/decisions.md
> Changes to athena.toml, defaults.toml, workflows, or prompt files
> Changes to production behavior of crates/athena-core/src/slots.rs or non-test code in disk.rs
> Making help text derive from the ceiling constant
> Restricting bare file-name matching to names unique among tracked files (the 6dka minor finding); the cap of 5, specificity ranking and advisory wording stay
> crates/athena-core/src/run/producer.rs (listed in 6dka but not needed; dropped)

Files its candidate changed:

> modified CHANGELOG.md
> modified crates/athena-context/src/briefs.rs
> modified crates/athena-core/src/disk.rs
> modified crates/athena-core/src/run/checks.rs
> modified crates/athena-core/src/run/tests.rs
> modified crates/athena-data/src/decision_links.rs
> modified docs/decision-links.toml
> modified docs/decisions.md
> modified docs/enforcement.md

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
- 18 cases in 10 jobs:
> Title: untracked-long-run-killed-by-container-reclaim
> Prevention: Run the drain under a supervisor that starts at container boot. On start it should read the day's remaining budget from the records, re-queue any job left interrupted, and relaunch the drain. It should record each restart as a known recoverable event, so no person has to notice it or pass a budget b...

44 more qualifying classes are left out.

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

- path: <state>/jobs/20261222-171836-jcxr/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261222-171836-jcxr/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## What the verifier sees

The verifier sees only the candidate diff, in a fresh snapshot. It does not see your commands, output, or reasoning. Evidence for a behavior criterion must cite commands the verifier can run itself in that snapshot; your own git status and git diff runs do not count as evidence. Commit hashes made during verification do not exist in the real history, so never pin or cite a commit hash made during verification in code, docs, or design-revision text (BRIEF.md included); describe the content instead. The one exception is the pinned instance: when the brief has a "Pinned source" section, cite its url, ref and SHA as given.

## Make your evidence checkable

Every acceptance criterion must be checkable from the snapshot, the diff or the commands the verifier runs, never from the producer's report or change description, which the verifier does not see. Prefer a test in your change that shows the property. Add a new file for evidence only when a deliverable or a criterion names it. Your report is still where you state what you ran or read; the rule only means the verifier does not rely on it. If a criterion can be shown only from your report, report it unmet and begin its evidence with `not checkable by the verifier`; do not invent a file.

## How the verifier checks each criterion

The verifier sees only the diff and the commands it runs itself. Before you report, check each criterion yourself the way its line below says, and give that evidence in its criteria_check entry. This is guidance: nothing here refuses or holds your work.

Criterion 1: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 2: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 3: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 4: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 5: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 6: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 7: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

CHANGELOG.md has a short entry that names the root cause: the marker is process-wide state whose lock handle forked children inherit, and tests shared it without a per-test state directory; it lists the fix at the marker, not at one test.
crates/athena-core/src/state.rs defines the marker (hold, probe, refuse-if-held) keyed to the state directory passed in, and judges the holder by a recorded pid that is alive; git diff shows no use of a path outside the given state directory.
git diff shows land_or_block and retry_landing in crates/athena-core/src/run/close.rs and resync_onto_merge in crates/athena-core/src/land.rs take the marker, and the hand commands in crates/athena-cli/src/main.rs that write the working copy call the refusal; the CHANGELOG names any rebuild left unguarded.
Run `cargo test -p athena-cli --test lifecycle`: a test with a landing in progress shows a claim renewal refused with a message naming the landing and the rebuild still finds a clean tree; with no landing the command behaves as before.
Run `cargo test -p athena-core working_copy` (the default parallel threads) and then `cargo test --locked`: the marker tests pass every time, including right after release when sibling tests spawn child processes. The new test fails on the base state.rs without the fix (the check Athena records as fails-without).
A test using two separate state directories shows a marker held in one is not seen as held in the other, so tests need no serial marker.
Athena's recorded fmt, clippy and test checks on the final tree passed (cargo fmt --check, cargo clippy, cargo test --locked).

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
