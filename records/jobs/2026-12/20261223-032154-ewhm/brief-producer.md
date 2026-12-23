# Job 20261223-032154-ewhm: Isolate global state in tests so new tests pass in parallel runs

## Request (verbatim)

> Priority: normal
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
> Seen 5 time(s) in 5 jobs. The introspections that record it:
> Introspection 20261215-163825-b9hg (job 20261109-054532-zryy); prevention it proposed: Add a code check that runs the tests a job adds or changes, together with the full suite, several times in parallel and in shuffled order, before the verifier runs. Report any test that fails only in the combined run. Tell the producer in i...
> Introspection 20261221-190557-z8f1 (job 20261217-223501-6dka); prevention it proposed: Two protections together would prevent the whole class. First, the producer must run the full `cargo test --locked` in the foreground, or a tracked run, and read its output. It may report a test-based criterion met only from output it has s...
> Introspection 20261221-214233-10b3 (job 20261221-190641-h7a4); prevention it proposed: Before a producer may mark a test-pass criterion met, Athena should run the full suite in the foreground. It should keep the failing-test names and output and give them to the producer. On a failure, it should rerun the failing tests on mai...
> Introspection 20261222-171815-f82g (job 20261222-150253-pgjv); prevention it proposed: Find the root cause of the order-dependent flake in `a_failed_check_retries_from_the_base` and make the test isolated, so it passes under the full parallel run. This would end the whole class. In addition, require the producer to run the fu...
> Introspection 20261223-010934-dd8v (job 20261222-191158-c2t3); prevention it proposed: Make the known flake its own diagnosis job, separate from feature jobs. Give that job a stress step that runs the retry test repeatedly under the full parallel run, keeps the failing output and requires the root cause to be named from that ...
> 
> Acceptance:
> - The root cause is named in the change description and fixed where it originates, not at one instance
> - A test fails without the change and passes with it, for the cause and not only for one job
> - fmt, clippy and test pass
> 
> Files: crates/

## Reading (accepted by the user)

Retry of jobs 20261109-054532-zryy, 20261217-223501-6dka and 20261221-190641-h7a4. Those candidates were rejected for order-dependent test failures that depend on process-wide or machine-wide state (the working-copy marker's flock, the build-folder slot, and the `a_failed_check_retries_from_the_base` count of 2 instead of 3). This job finds what the shared state is, isolates it where it originates, and gives producers a test helper and brief fact so new tests are isolated by default.

Assumptions:
- Goal and audience: producers and verifiers of future jobs, and the Athena maintainer who reads the CI. A job that adds a test must not fail in the full parallel run because of state the test shares with another test.
- Code survey: I read crates/athena-cli/tests/retry.rs (a_failed_check_retries_from_the_base, failing_check_first_attempt, assert_retried_from_the_base), crates/athena-core/src/run/checks.rs (in-loop check, SlotQueue::from_config, slots_dir), crates/athena-core/src/state.rs (slots_dir, build_folder_dir, build_slots_dir under the per-repository root), crates/athena-core/src/disk.rs (build_folder_queue, BuildFolder), crates/athena-core/src/slots.rs (try_acquire, ATHENA_SLOTS_TEST_DIR) and crates/athena-cli/tests/common/mod.rs (Fixture). Grep for hold_working_copy, working_copy_holder and working-copy.lock found nothing in the repository, so zryy's marker was never landed. The state directories under test are per-fixture, so the shared state of the retry flake is not found by reading and must be found by running.
- Existing code: the per-test Fixture in crates/athena-cli/tests/common/mod.rs, StateDir in crates/athena-core/src/state.rs and SlotQueue in crates/athena-core/src/slots.rs are extended or reused, not replaced.
- Root cause to establish first, from a measured stress run of the retry test under the full parallel run: what the failing stage lacked. Working hypothesis, not measured: the in-loop check, the build-folder or slot queue, or a flock with an inherited file descriptor (zryy's 'released marker still looks held' finding) is shared across tests or children, and the test's send-back count depends on whether that state is free. If the stress run shows a different cause, the producer names that one.
- Information first, as the request asks: the fix gives the producer the missing fact, namely test state must be per-test, through a shared test helper plus a short fact in the producer brief (crates/athena-context/src/briefs.rs). It adds no refusal rule, so no refused-readings share applies. Prompt files are not changed; the producer prompt has 157 tokens of room if the producer must touch them, but briefs.rs is preferred.
- Previous job 20261109-054532-zryy (rejected): its marker and CLI guard are dropped, not re-landed here. Its finding that an inherited flock descriptor makes a released lock look held is addressed by making any lock probe in tests or helpers poll or close-on-exec; the guard itself is a separate request. Its changed files (CHANGELOG.md, athena-cli main.rs and tests/lifecycle.rs, land.rs, run/close.rs, run/tests.rs, state.rs) are kept only where listed as deliverables; the rest are excluded.
- Previous job 20261217-223501-6dka (rejected): the decision-log brief change (decision_links.rs, briefs.rs, checks.rs, docs/decisions.md, docs/decision-links.toml, docs/enforcement.md) is out of scope and dropped. Its failure, disk::tests::dropping_the_build_folder_removes_the_jobs_target_and_the_holder_file_before_the_slot_is_free, is in scope as another instance of the same shared-state class: disk.rs is a deliverable.
- Previous job 20261221-190641-h7a4 (rejected): its decision-log work is dropped. Its disk.rs test fix (polling for the slot) is considered and kept only if the stress run shows it is the cause; its flaky failure, retry.rs a_failed_check_retries_from_the_base, is the main target here. Its out-of-scope items (slots.rs and disk.rs production code) are lifted only if the measured root cause lies there.
- Environment: CI is not read or pushed by the job. Athena runs the checks, and the recorded CI results of the earlier jobs are only evidence in the request. The producer works in a snapshot with no records/ or history.

## Acceptance criteria

1. [content] CHANGELOG.md has a new entry that names the root cause, meaning the exact state that was shared (found by a stress run of a_failed_check_retries_from_the_base under the full parallel run), and states that it was fixed where it originates and not in one test.
2. [content] A test helper in crates/athena-cli/tests/common/mod.rs and/or crates/athena-core/src (test-only) gives each test its own state directory and slot directory, or closes the inherited lock descriptor on spawn. `git diff` shows the retry.rs and disk.rs tests using it, and `grep` finds no test in the changed files that uses a fixed machine-wide path.
3. [content] crates/athena-context/src/briefs.rs adds to the producer brief a short fact that a new test must not share process-wide or machine-wide state (a lock file, a slot directory, an environment variable, a working-copy marker) with another test, and must use the per-test helper. `grep` in briefs.rs finds the sentence, and a briefs.rs unit test asserts it appears in the rendered producer brief.
4. [behavior] A new test, which fails on the base and passes with the change, reproduces the shared-state interference deterministically (for example two fixtures or two holders in one process, one holding the lock while the other probes) and asserts the isolated outcome. Run: `cargo test -p athena-cli --test retry` and `cargo test -p athena-core`. Athena's fails-without run on the reverted source must show it failing for the cause.
5. [behavior] a_failed_check_retries_from_the_base and a_failed_check_retries_from_the_base_when_the_in_loop_check_is_skipped pass when the whole of `cargo test -p athena-cli --test retry` runs in parallel, and the disk.rs build-folder drop test passes under `cargo test -p athena-core --lib`. The verifier cites Athena's recorded test check on the final tree (D115).
6. [behavior] fmt, clippy and test pass: `cargo fmt --check`, `cargo clippy --all-targets`, and `cargo test --locked`, each as its own command or as a recorded Athena check on the same final tree.
7. [content] The new CHANGELOG.md entry is short and readable (a few bullets, not one paragraph of hundreds of words), and no existing entry of docs/decisions.md or records/ is edited. A new decision is appended with a Provenance bullet only if the change adds a rule.

## Expected deliverables

- CHANGELOG.md (modify)
- crates/athena-cli/tests/retry.rs (modify)
- crates/athena-cli/tests/common/mod.rs (modify)
- crates/athena-core/src/disk.rs (modify)
- crates/athena-core/src/slots.rs (modify)
- crates/athena-core/src/run/checks.rs (modify)
- crates/athena-core/src/run/tests.rs (modify)
- crates/athena-context/src/briefs.rs (modify)
- crates/athena-core/src/state.rs (modify)

## Out of scope

- Re-landing zryy's working-copy marker and hand-command guard (crates/athena-cli/src/main.rs, tests/lifecycle.rs, land.rs, run/close.rs): dropped; a separate request.
- Re-landing the decision-log brief work of 6dka and h7a4 (crates/athena-data/src/decision_links.rs, docs/decisions.md, docs/decision-links.toml, docs/enforcement.md): dropped; those files stay as on the base commit.
- Any new refusal, gate or admission rule: the fix is information and test isolation only.
- Changes to athena.toml, defaults.toml, workflows, or prompt files under crates/*/prompts.
- Edits to existing entries of docs/decisions.md or anything under records/.
- Changing how landing decides to land or how drain schedules jobs.

## User defaults that apply

- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: Criteria require cargo test --locked, clippy and fmt to pass, plus a new test that fails without the change.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The reading requires naming and fixing the shared state at its origin, with a helper and a brief fact, and not patching one test.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: The behavior criteria name the commands that run and a test that fails without the change.
- small: Prefer one focused change; size is a design choice, not a wish list. Here: One focused change on test isolation. The jobs' decision-log and marker work is dropped.
- strangers: Code, commits, docs, and records are written for an outside reader. Here: The CHANGELOG entry is short and written for an outside reader.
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

- path: <state>/jobs/20261223-032154-ewhm/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261223-032154-ewhm/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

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
Criterion 6: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 7: a named file or diff line: cite the path, and the diff line, that shows it.

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

CHANGELOG.md has a new entry that names the root cause, meaning the exact state that was shared (found by a stress run of a_failed_check_retries_from_the_base under the full parallel run), and states that it was fixed where it originates and not in one test.
A test helper in crates/athena-cli/tests/common/mod.rs and/or crates/athena-core/src (test-only) gives each test its own state directory and slot directory, or closes the inherited lock descriptor on spawn. `git diff` shows the retry.rs and disk.rs tests using it, and `grep` finds no test in the changed files that uses a fixed machine-wide path.
crates/athena-context/src/briefs.rs adds to the producer brief a short fact that a new test must not share process-wide or machine-wide state (a lock file, a slot directory, an environment variable, a working-copy marker) with another test, and must use the per-test helper. `grep` in briefs.rs finds the sentence, and a briefs.rs unit test asserts it appears in the rendered producer brief.
A new test, which fails on the base and passes with the change, reproduces the shared-state interference deterministically (for example two fixtures or two holders in one process, one holding the lock while the other probes) and asserts the isolated outcome. Run: `cargo test -p athena-cli --test retry` and `cargo test -p athena-core`. Athena's fails-without run on the reverted source must show it failing for the cause.
a_failed_check_retries_from_the_base and a_failed_check_retries_from_the_base_when_the_in_loop_check_is_skipped pass when the whole of `cargo test -p athena-cli --test retry` runs in parallel, and the disk.rs build-folder drop test passes under `cargo test -p athena-core --lib`. The verifier cites Athena's recorded test check on the final tree (D115).
fmt, clippy and test pass: `cargo fmt --check`, `cargo clippy --all-targets`, and `cargo test --locked`, each as its own command or as a recorded Athena check on the same final tree.
The new CHANGELOG.md entry is short and readable (a few bullets, not one paragraph of hundreds of words), and no existing entry of docs/decisions.md or records/ is edited. A new decision is appended with a Provenance bullet only if the change adds a rule.

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
