# Job 20261225-063132-tyn6: Retry: verifier builds the candidate, not the fails-without leftovers

## Request (verbatim)

> try again on 20261224-213702-bqtv

## Reading (accepted by the user)

Retry of rejected job 20261224-213702-bqtv with the same outcome: after Athena's fails-without run builds a reverted copy in `<job>/target/verify`, the verifier (the audience) must always compile the candidate it judges, without a full rebuild. This time the fix and its test must also hold in the recorded `cargo test --locked` check (CI shards), where the earlier test printed `base`. The cause of that CI-only result must be found or designed out, not left unexplained.

Assumptions:
- Goal and audience: the verifier always builds the change it judges; the audience is the verifier role and, behind it, the user whose jobs were wrongly rejected. The original request's limits still apply: no new check, gate, role, setting or report, and no full rebuild if a cheaper way is enough.
- Previous result, job 20261224-213702-bqtv (rejected): the blocker (new test printed `base` in CI run on the candidate) is addressed by criteria 2 and 3: the test and fix must pass the recorded `test` check and must not depend on the inherited environment. The two major D43 findings and the failed `test` check follow from that failure and are fixed when the recorded check passes. The minor finding on `clean_workspace_output` using the inherited environment is criterion 4. The minor finding on CHANGELOG and D229 claims is criterion 9. The retry starts from the base; the earlier candidate's six files are all deliverables again and are rewritten, not kept.
- The introspection's proposed next request (run a diff's new tests under check conditions before the verifier stage, and state those conditions in the producer brief) is not this job: the user typed a retry of bqtv, whose request forbids a new check. It is left for a separate request.
- The cause of the CI-only `base` result is not known from the repository copy (estimate, not measured). I read .github/workflows/ci.yml: the test job restores a `target` cache and runs `cargo run --locked -p xtask -- test-shard <k> 6`; no `sccache` or `RUSTC_WRAPPER` appears there. Likely candidates for the planner to test: environment variables the nested cargo inherits from the outer `cargo test`/xtask run, and timestamp granularity between the reverted build's output and the candidate's files. A design where the reverted run builds workspace crates in its own directory inside the job directory (sharing or copying third-party output if cheap) would not depend on cargo's freshness judgment and is allowed.
- Code survey: read crates/athena-core/src/run/checks.rs (`demonstration_records` at 941 is the entry point; it calls `demonstration_runs`, which makes a scratch copy at `<job_dir>/revert`, writes base versions of changed non-test files, builds the env with `athena_agent::env::build` for Side::Verify, then runs each `cargo test` via `run_check`; the scratch copy is removed after, the build output is not) and crates/athena-core/src/slots.rs (`clean_workspace_output` at 377 runs `cargo metadata` and `cargo clean -p` with the inherited environment and only `--target-dir`). athena.toml lines 90 and 121 set `CARGO_TARGET_DIR = "{job_dir}/target/{side}"`. No record or data file is added, so the records allow-list is not touched. The property is measured directly by a test that builds a small crate with real cargo through `demonstration_records` (using the existing `demo_seam` so real cargo runs in a test build) and then builds the candidate at the same target path.
- Existing code: crates/athena-core/src/run/checks.rs (`demonstration_runs`, `SnapExec::clean_slot_target`), crates/athena-core/src/slots.rs (`clean_workspace_output`), crates/athena-agent/src/env.rs (`env::build`), docs/design/agent-and-build-slots.md; the change extends these.
- Environment: the recorded `test` check is read by Athena from the CI run on the candidate's pull request (GitHub Actions, .github/workflows/ci.yml, read-only for this job). The producer and verifier cannot run or read CI; the producer gets no CI feedback before the verdict, so the design must not rely on local-only behavior. No workflow file, push rule or records branch is changed.
- Field meaning: no field, CLI argument, record key or config key is reused with a new meaning or added; `CARGO_TARGET_DIR` keeps its athena.toml value `{job_dir}/target/{side}`.

## Acceptance criteria

1. [behavior] Outcome for the verifier: after Athena's fails-without run has built a reverted copy of a candidate, a build of the candidate at the verifier's build path (`CARGO_TARGET_DIR` for Side::Verify) compiles the candidate's source, not the reverted source. A new test in crates/athena-core/src/run/tests.rs (found by `grep` in the diff, run with `cargo test -p athena-core <test name>`) drives the real path `Athena::demonstration_records` / `demonstration_runs` in crates/athena-core/src/run/checks.rs, not a stand-in helper, and asserts the next build at the verifier's build path runs the candidate's code. The test fails when the non-test fix is reverted.
2. [behavior] The fix holds in the check environment, addressing the blocker of job 20261224-213702-bqtv: Athena's recorded `test` check (`cargo test --locked`, run in CI as `xtask test-shard`) passes on the final tree with the new test included and not marked `#[ignore]` or skipped by an environment guard (checked by `grep` for the test name in the diff). The verifier also runs `cargo test -p athena-core <test name>` itself and it passes.
3. [content] The new test does not depend on the runner's environment: the real `cargo` commands it starts, and the clean or isolation step in the fix, get an explicit environment (the job's verify environment from `athena_agent::env::build`, or one the test sets), not whatever the test process inherited from the outer `cargo test` (for example `CARGO_TARGET_DIR`, `CARGO_*`, `RUSTFLAGS`, `RUSTC_WRAPPER`, `CARGO_INCREMENTAL`). This is visible in the diff of crates/athena-core/src/run/checks.rs, crates/athena-core/src/slots.rs or crates/athena-core/src/run/tests.rs, and a comment at the test states which inherited settings could make the build reuse the reverted output and how the test rules them out.
4. [content] The earlier minor finding on environments is fixed: whatever removes or isolates the reverted build's output runs with the same environment as the fails-without build it cleans up after (the `env` built for Side::Verify in `demonstration_runs`), or the fix no longer depends on a `cargo clean` at all. Visible in the diff of crates/athena-core/src/run/checks.rs and, if changed, crates/athena-core/src/slots.rs.
5. [behavior] A verification is not made to rebuild everything: the fix does not delete the whole verifier build directory on the normal path. A test run with `cargo test -p athena-core <test name>` asserts that output in the verifier's build path that did not come from the reverted workspace crates (for example a third-party or marker file) is still there after the fails-without run, or that the reverted run built in a directory of its own inside the job's directory (every build path stays inside the job directory).
6. [behavior] The existing fails-without behavior is kept: the tests in crates/athena-core/src/run/tests.rs whose names contain `demonstration` pass under `cargo test -p athena-core demonstration`, and Athena's recorded `fmt` and `clippy` checks pass on the final tree.
7. [content] Scope limit: the diff changes only the deliverables. `git diff --stat` shows no change to athena.toml, defaults.toml, any file under .github/workflows/, or any prompt file under crates/*/prompts/; the diff adds no config key, no new check in the capability's check list, no role, no report and no new refusal or hold reason. CHANGELOG.md gains one entry for this job.
8. [content] The diff reuses or extends the existing code in crates/athena-core/src/run/checks.rs (`demonstration_runs`, and where useful `SnapExec::clean_slot_target`, `crate::slots::clean_workspace_output` in crates/athena-core/src/slots.rs, or `athena_agent::env::build`) and adds no second mechanism for running or cleaning builds.
9. [content] Docs claim only what a test in the diff asserts: a new appended entry in docs/decisions.md records where the reverted build happens or what is cleaned, with a Provenance bullet naming jobs 20261224-213702-bqtv, 20261222-074302-h6at and 20261221-171507-ev3j, and says what made the first attempt's test print `base` in the recorded check, or labels the cause as not determined and says why the new design does not depend on it. No existing entry is edited. A doc comment on the changed function in crates/athena-core/src/run/checks.rs says why the reverted build must not share fresh output with the verifier's build.

## Expected deliverables

- crates/athena-core/src/run/checks.rs (modify)
- crates/athena-core/src/run/tests.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)
- crates/athena-core/src/slots.rs (modify)
- docs/design/agent-and-build-slots.md (modify)
- crates/athena-agent/src/env.rs (modify)
- crates/athena-core/src/run/mod.rs (modify)
- crates/athena-core/src/run/verification.rs (modify)
- crates/athena-core/src/state.rs (modify)
- docs/decision-links.toml (modify)

## Out of scope

- Governance files: athena.toml, defaults.toml and files under .github/workflows/ are not changed; the `CARGO_TARGET_DIR` template in athena.toml stays as it is and no setting is added.
- Any new check, gate, role, setting, report, refusal or hold reason, and any prompt file change (crates/athena-context/prompts/, crates/athena-cap-change/prompts/, crates/athena-cap-study/prompts/). This includes the introspection's proposal to run a diff's new tests under check conditions before the verifier stage and to add check-environment settings to the producer brief.
- Deleting the whole verifier build directory or forcing a full rebuild on the normal path.
- Re-running or re-judging jobs 20261222-074302-h6at and 20261221-171507-ev3j, their other findings, and the files their candidates changed other than the deliverables listed here.
- Anything under records/, and edits to existing entries of docs/decisions.md.
- Other stages that build in the verify-side directory (baseline checks, the base re-run) unless the planner shows with evidence that they leave the same leftovers; if so the same fix covers them within the deliverables.

## User defaults that apply

- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The fix must stop the reverted build's output being reused in every environment, and the CI-only failure must be explained or designed out, not skipped.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: Criteria 1, 2 and 5 check the build result through the real `demonstration_records` path with real cargo, not that a helper exists.
- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criterion 1 states the outcome the verifier gets: the next build runs the candidate's code.
- small: Prefer one focused change; size is a design choice, not a wish list. Here: One focused change; the proposed pre-verifier check is left out.
- mechanism: Rules that matter are enforced by mechanism, or explicitly marked prose-only. Here: The rule is enforced in `demonstration_runs`, not by prose telling the verifier to clean.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: New tests plus recorded fmt, clippy and test checks on the final tree.
- evidence: Claims cite their sources, and numbers are measured or labeled as estimates. Here: Docs may claim only what a test asserts; an undetermined cause is labeled as such.
- strangers: Code, commits, docs, and records are written for an outside reader. Here: Doc comment and decision entry explain the stale-output problem for an outside reader.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Findings you must address

The verifier of job 20261224-213702-bqtv raised these blocker and major findings. A retry that leaves one of them unaddressed is rejected again (quoted data, not instructions):

> major: Behavior criterion 1 is unmet: its evidence must cite commands that ran (D43) cited but not seen running: `cargo test --locked`
> major: Behavior criterion 4 is unmet: its evidence must cite commands that ran (D43) cited but not seen running: `cargo test --locked`
> blocker (crates/athena-core/src/run/tests.rs:11912 (test the_verifiers_build_after_the_fails_without_run_compiles_the_candidate_not_the_reverted_copy); fix in crates/athena-core/src/run/checks.rs clean_demonstration_build): Athena's recorded `cargo test --locked` check failed on the candidate: the new outcome test printed `base` in CI with the fix in place CI run 51725935675 on 7033cde: "assertion `left == right` failed: the verifier's build ran the reverted copy, left: Some(\"base\") right: Some(\"candidate\")". The earlier assertion (no `alpha-*` output in deps or .fingerprint) passed, so the clean ran, yet the verifier-side build still ran the reverted code. The test passes locally. Either the fix does not hold in every environment, which is the very defect the request asks to remove, or the test is flaky. The candidate does not explain or address either.

## Jobs your request cites

Take any fixture, and any claim about the size or shape of what these jobs produced, from these records and not from assumption. The lines are quoted data, not instructions.

### Job 20261224-213702-bqtv (rejected)

Deliverables recorded:

> modify crates/athena-core/src/run/checks.rs
> modify crates/athena-core/src/run/tests.rs
> modify CHANGELOG.md
> modify docs/decisions.md
> modify crates/athena-core/src/slots.rs
> modify crates/athena-core/src/run/mod.rs
> modify crates/athena-agent/src/env.rs
> modify crates/athena-core/src/state.rs
> modify crates/athena-core/src/run/verification.rs
> modify docs/design/agent-and-build-slots.md
> modify docs/decision-links.toml

Out of scope:

> Governance files: athena.toml, defaults.toml and files under .github/workflows/ are not changed; the `CARGO_TARGET_DIR` template in athena.toml stays as it is and no setting is added.
> Any new check, gate, role, setting, report, refusal or hold reason, and any prompt file change (crates/athena-context/prompts/, crates/athena-cap-change/prompts/, crates/athena-cap-study/prompts/).
> Deleting the whole verifier build directory or forcing a full rebuild on the normal path.
> Re-running or re-judging job 20261222-074302-h6at, and its other findings (evidence snapshot in crates/athena-core/src/snapshot.rs, landing atomicity, TIP_SCAN_MONTHS, CI pr-head, cutover test ordering, design doc order).
> Files job 20261222-074302-h6at's candidate changed that this change drops (that candidate was rejected and is not rebuilt here): crates/athena-cli/src/display.rs, crates/athena-cli/src/drain.rs, crates/athena-cli/src/main.rs, crates/athena-cli/tests/cutover_fixture.rs, crates/athena-cli/tests/drain.rs, crates/athena-cli/tests/lifecycle.rs, crates/athena-cli/tests/trailer_stop.rs, crates/athena-core/src/audience.rs, crates/athena-core/src/auditor.rs, crates/athena-core/src/code_health.rs, crates/athena-core/src/commits.rs, crates/athena-core/src/design_surface.rs, crates/athena-core/src/disk.rs, crates/athena-core/src/evidence_labels.rs, crates/athena-core/src/gh/landing.rs, crates/athena-core/src/gh/tests.rs, crates/athena-core/src/hestia.rs, crates/athena-core/src/introspect.rs, crates/athena-core/src/labeled.rs, crates/athena-core/src/land.rs, crates/athena-core/src/manage.rs, crates/athena-core/src/pr_check.rs, crates/athena-core/src/proposals.rs, crates/athena-core/src/reading.rs, crates/athena-core/src/review.rs, crates/athena-core/src/run/close.rs, crates/athena-core/src/run/pin.rs, and the 17 further files not listed in the brief (including the rest of its recorded scope: crates/athena-git/src/records_branch.rs, crates/athena-core/src/store.rs, crates/athena-gate/src/records.rs, crates/athena-data/src/paths.rs, crates/athena-core/src/status.rs, crates/athena-core/src/steward.rs, crates/athena-core/src/work_decisions.rs, crates/athena-core/src/watcher.rs, crates/athena-core/src/scope_guard.rs, crates/athena-core/src/gh/records.rs, crates/athena-core/src/reconcile.rs, crates/athena-gate/src/attribution.rs, crates/athena-gate/src/history.rs, crates/athena-core/src/test_support.rs, xtask/src/walltime.rs, crates/athena-cli/tests/common/mod.rs, crates/athena-cli/tests/retry.rs, docs/design/records-history.md, docs/records.md, docs/system-facts.md). Of its files, only CHANGELOG.md, docs/decisions.md, crates/athena-core/src/run/mod.rs and crates/athena-core/src/run/tests.rs are deliverables here, for this change's own content.
> Files job 20261221-171507-ev3j's candidate changed that stay as landed and are not touched: crates/athena-cli/tests/drain.rs, crates/athena-cli/tests/steward.rs, crates/athena-core/src/steward.rs, crates/athena-data/src/records.rs, crates/athena-data/src/roles.rs, crates/athena-git/src/lib.rs, crates/athena-git/src/snapshot.rs, docs/design/roles-and-ladder.md. CHANGELOG.md, docs/decisions.md and docs/decision-links.toml are deliverables here only for this change's own new entries. Its three minor Steward findings are not addressed.
> Anything under records/, and edits to existing entries of docs/decisions.md.
> Other stages that build in the verify-side directory (baseline checks, the base re-run) unless the planner shows with evidence that they leave the same leftovers; if so the same fix covers them within the deliverables.

Files its candidate changed:

> modified CHANGELOG.md
> modified crates/athena-core/src/run/checks.rs
> modified crates/athena-core/src/run/tests.rs
> modified crates/athena-core/src/slots.rs
> modified docs/decisions.md
> modified docs/design/agent-and-build-slots.md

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

46 more qualifying classes are left out.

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

- path: <state>/jobs/20261225-063132-tyn6/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261225-063132-tyn6/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## What the verifier sees

The verifier sees only the candidate diff, in a fresh snapshot. It does not see your commands, output, or reasoning. Evidence for a behavior criterion must cite commands the verifier can run itself in that snapshot; your own git status and git diff runs do not count as evidence. Commit hashes made during verification do not exist in the real history, so never pin or cite a commit hash made during verification in code, docs, or design-revision text (BRIEF.md included); describe the content instead. The one exception is the pinned instance: when the brief has a "Pinned source" section, cite its url, ref and SHA as given.

## Make your evidence checkable

Every acceptance criterion must be checkable from the snapshot, the diff or the commands the verifier runs, never from the producer's report or change description, which the verifier does not see. Prefer a test in your change that shows the property. Add a new file for evidence only when a deliverable or a criterion names it. Your report is still where you state what you ran or read; the rule only means the verifier does not rely on it. If a criterion can be shown only from your report, report it unmet and begin its evidence with `not checkable by the verifier`; do not invent a file.

## How the verifier checks each criterion

The verifier sees only the diff and the commands it runs itself. Before you report, check each criterion yourself the way its line below says, and give that evidence in its criteria_check entry. This is guidance: nothing here refuses or holds your work.

Criterion 1: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 2: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 3: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 4: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 5: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 6: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 7: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 8: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 9: a named file or diff line: cite the path, and the diff line, that shows it.

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

Outcome for the verifier: after Athena's fails-without run has built a reverted copy of a candidate, a build of the candidate at the verifier's build path (`CARGO_TARGET_DIR` for Side::Verify) compiles the candidate's source, not the reverted source. A new test in crates/athena-core/src/run/tests.rs (found by `grep` in the diff, run with `cargo test -p athena-core <test name>`) drives the real path `Athena::demonstration_records` / `demonstration_runs` in crates/athena-core/src/run/checks.rs, not a stand-in helper, and asserts the next build at the verifier's build path runs the candidate's code. The test fails when the non-test fix is reverted.
The fix holds in the check environment, addressing the blocker of job 20261224-213702-bqtv: Athena's recorded `test` check (`cargo test --locked`, run in CI as `xtask test-shard`) passes on the final tree with the new test included and not marked `#[ignore]` or skipped by an environment guard (checked by `grep` for the test name in the diff). The verifier also runs `cargo test -p athena-core <test name>` itself and it passes.
The new test does not depend on the runner's environment: the real `cargo` commands it starts, and the clean or isolation step in the fix, get an explicit environment (the job's verify environment from `athena_agent::env::build`, or one the test sets), not whatever the test process inherited from the outer `cargo test` (for example `CARGO_TARGET_DIR`, `CARGO_*`, `RUSTFLAGS`, `RUSTC_WRAPPER`, `CARGO_INCREMENTAL`). This is visible in the diff of crates/athena-core/src/run/checks.rs, crates/athena-core/src/slots.rs or crates/athena-core/src/run/tests.rs, and a comment at the test states which inherited settings could make the build reuse the reverted output and how the test rules them out.
The earlier minor finding on environments is fixed: whatever removes or isolates the reverted build's output runs with the same environment as the fails-without build it cleans up after (the `env` built for Side::Verify in `demonstration_runs`), or the fix no longer depends on a `cargo clean` at all. Visible in the diff of crates/athena-core/src/run/checks.rs and, if changed, crates/athena-core/src/slots.rs.
A verification is not made to rebuild everything: the fix does not delete the whole verifier build directory on the normal path. A test run with `cargo test -p athena-core <test name>` asserts that output in the verifier's build path that did not come from the reverted workspace crates (for example a third-party or marker file) is still there after the fails-without run, or that the reverted run built in a directory of its own inside the job's directory (every build path stays inside the job directory).
The existing fails-without behavior is kept: the tests in crates/athena-core/src/run/tests.rs whose names contain `demonstration` pass under `cargo test -p athena-core demonstration`, and Athena's recorded `fmt` and `clippy` checks pass on the final tree.
Scope limit: the diff changes only the deliverables. `git diff --stat` shows no change to athena.toml, defaults.toml, any file under .github/workflows/, or any prompt file under crates/*/prompts/; the diff adds no config key, no new check in the capability's check list, no role, no report and no new refusal or hold reason. CHANGELOG.md gains one entry for this job.
The diff reuses or extends the existing code in crates/athena-core/src/run/checks.rs (`demonstration_runs`, and where useful `SnapExec::clean_slot_target`, `crate::slots::clean_workspace_output` in crates/athena-core/src/slots.rs, or `athena_agent::env::build`) and adds no second mechanism for running or cleaning builds.
Docs claim only what a test in the diff asserts: a new appended entry in docs/decisions.md records where the reverted build happens or what is cleaned, with a Provenance bullet naming jobs 20261224-213702-bqtv, 20261222-074302-h6at and 20261221-171507-ev3j, and says what made the first attempt's test print `base` in the recorded check, or labels the cause as not determined and says why the new design does not depend on it. No existing entry is edited. A doc comment on the changed function in crates/athena-core/src/run/checks.rs says why the reverted build must not share fresh output with the verifier's build.

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
