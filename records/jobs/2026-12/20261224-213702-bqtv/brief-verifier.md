# Job 20261224-213702-bqtv: verify "Keep fails-without build leftovers out of the verifier's build"

## Request (verbatim)

> The final reviewer (the verifier) builds and tests in a build folder that still holds leftovers from Athena's own earlier run of the tests against the old code. Seen twice on 24 December 2026: in the verification of job 20261222-074302-h6at the leftovers stopped it exercising four criteria, and a $26.60 job was rejected with those four counted as unmet; in the verification of job 20261221-171507-ev3j the debug build failed for the same reason and it had to work around it with a release build. In both, CI had passed on the same change. The outcome wanted: the verifier always builds the change it is judging, never leftovers from another version of the code. Keep it to that: no new check, gate, role, setting or report, and don't make a verification rebuild everything if a cheaper way is enough.

## Reading (accepted by the user)

Athena's own "fails without the fix" run builds a reverted copy of the candidate into the same build directory (`<job>/target/verify`) the verifier then builds in, so cargo treats the reverted output as fresh. Change that run so the verifier, the audience here, always compiles the candidate it is judging, without deleting the whole build directory. This follows up jobs 20261222-074302-h6at and 20261221-171507-ev3j, fixing only the stale-build finding each recorded.

Assumptions:
- Goal and audience: the verifier role (and through it Sri, who pays for wrongly rejected jobs) always builds the candidate it judges. The request's 'build folder' is the verify-side `CARGO_TARGET_DIR`; 'Athena's own earlier run of the tests against the old code' is the fails-without demonstration run (recorded as `fails-without-N` checks in both jobs).
- Code survey: read crates/athena-core/src/run/checks.rs (`SnapExec::exec` lines 170-231 links a build slot's warm directory at the job's build path for one check and cleans workspace output after; `demonstration_records`/`demonstration_runs` lines 941-1088 make the scratch copy `<job_dir>/revert`, write base versions of changed non-test files, build the env with `Side::Verify` and call `run_check` directly with no slot link and no clean), crates/athena-core/src/slots.rs (`clean_workspace_output` lines 369-428 runs `cargo clean -p <member>` and keeps third-party output), crates/athena-agent/src/env.rs (`BuildLink::create`, `BUILD_DIR_VARS`, `check_build_dirs`), crates/athena-core/src/state.rs (build directory helpers), crates/athena-core/src/run/mod.rs (verifier snapshot at `<job_dir>/verify`, env with `Side::Verify`), and the demonstration tests in crates/athena-core/src/run/tests.rs (from line 11558; they use `demo_seam`). Entry point and order: checks run first (or a CI result stands in), then the fails-without run, then the verifier. No record or data file is added, so the records allow-list (`check_record_file`, `AnyRecord`) is not touched. The property is measured directly by building twice with real cargo and checking which source was compiled.
- Likely root cause, inferred from the code read and the two findings, not reproduced: the reverted copy and the verifier's snapshot are seen by cargo as the same packages (the findings show cargo did not recompile athena-data / athena-git), the reverted build is newer than the candidate's source files, and both use `<job>/target/verify`, so cargo's mtime fingerprints call the reverted output fresh. The planner should confirm this before choosing the fix.
- Cheaper ways that would satisfy the request, for the planner to choose between: run the fails-without demonstrations in a build directory of their own inside the job directory; or remove only the workspace crates' output from the verify directory after them, as `clean_slot_target` already does for checks. Deleting the whole directory is only a fallback when cleaning fails.
- Existing code: crates/athena-core/src/run/checks.rs, crates/athena-core/src/slots.rs and crates/athena-agent/src/env.rs already hold the demonstration run, the workspace-output clean and the build-path rules; the job extends them and creates none of them. docs/design/agent-and-build-slots.md section 5.3 describes the slot clean.
- Field meaning: `CARGO_TARGET_DIR` is reused as documented: athena.toml:90 and :121 set `CARGO_TARGET_DIR = "{job_dir}/target/{side}"` (live value), and crates/athena-core/src/state.rs:370 calls it the build directory of a job side. The fix keeps every build path inside the job directory (D46, `check_build_dirs`) and does not change the athena.toml value.
- Environment: the job needs no CI workflow change, push, pull request, records-branch read or history read; tests run locally with cargo offline and write only under temporary directories.
- Job 20261222-074302-h6at (rejected): its second major finding (criteria 1, 2, 5 and part of 3 not exercised because the shared target dir held stale artifacts from the fails-without run) is the defect fixed here. Its other findings (evidence snapshot reading `records/` from the work head, non-atomic landing, the three-month tip scan, the CI `pr-head` job, the rebuild test's ordering, the design doc section order) are about moving records to their own branch; they do not apply to this change and stay with that request's own retry. Its candidate did not land, and none of its work is rebuilt here.
- Job 20261221-171507-ev3j (landed, verdict pass): its nit (stale athena-git library in the shared debug build directory, worked around with a release build) is the same defect and is fixed here. Its three minor findings (area trigger threshold, the cap binding only `review:` keys, the last-review time written before the model runs) are Steward tuning and are not addressed here; its landed work is kept unchanged.
- No prompt changes: the verifier prompt set has 14 tokens left and the request forbids a new rule or report, so the verifier is not told to work around stale builds; the mechanism removes the cause.

## Acceptance criteria

1. [behavior] Outcome for the verifier: after Athena's fails-without run has built a reverted copy of a candidate, a build of the candidate at the verifier's build path (`CARGO_TARGET_DIR` for Side::Verify) compiles the candidate's source, not the reverted source. A new test in crates/athena-core (found by `grep` in the diff, run with `cargo test -p athena-core <test name>`) drives the real path `Athena::demonstration_records` / `demonstration_runs` in crates/athena-core/src/run/checks.rs, not a stand-in helper, and asserts that what the reverted run built is not seen by the next build at the verifier's build path. The test fails when the fix in the non-test code is reverted.
2. [behavior] The property is measured directly at least once: a test builds a small crate with real `cargo` twice over the same source path (first a reverted version, then the candidate version whose files are not newer than the first build's output, as in the two reported cases) and asserts the second build uses the candidate's code. Run it with `cargo test -p athena-core <test name>`; if the producer shows a real cargo build in a unit test is not workable, the diff says why in a comment at the test and the first criterion's test stands alone.
3. [behavior] A verification is not made to rebuild everything: the fix does not delete the whole verifier build directory on the normal path. A test run with `cargo test -p athena-core <test name>` asserts that output in the verifier's build path that did not come from the reverted workspace crates (for example a third-party or marker file) is still there after the fails-without run, or that the reverted run built in a directory of its own inside the job's directory (D46: every build path stays inside the job directory).
4. [behavior] The existing fails-without behavior is kept: the tests in crates/athena-core/src/run/tests.rs whose names contain `demonstration` still pass under `cargo test -p athena-core demonstration`, and Athena's recorded `fmt`, `clippy` and `test` checks pass on the final tree.
5. [content] Scope limit: the diff changes only the deliverables. `git diff --stat` shows no change to athena.toml, defaults.toml, any file under .github/workflows/, or any prompt file under crates/*/prompts/; the diff adds no config key, no new check in the capability's check list, no role, no report and no new refusal or hold reason. CHANGELOG.md gains one entry for this job.
6. [content] The diff reuses or extends the existing code in crates/athena-core/src/run/checks.rs (`demonstration_runs`, and where useful `SnapExec::clean_slot_target`, `crate::slots::clean_workspace_output` in crates/athena-core/src/slots.rs, or `athena_agent::env::build`) and adds no second mechanism for running or cleaning builds.
7. [content] If the fix changes where a build happens or what is cleaned, a new appended entry in docs/decisions.md records it with a Provenance bullet naming jobs 20261222-074302-h6at and 20261221-171507-ev3j; no existing entry is edited. A doc comment on the changed function in crates/athena-core/src/run/checks.rs states, for an outside reader, why the reverted build must not share fresh output with the verifier's build.

## Expected deliverables

- crates/athena-core/src/run/checks.rs (modify)
- crates/athena-core/src/run/tests.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)
- crates/athena-core/src/slots.rs (modify)
- crates/athena-core/src/run/mod.rs (modify)
- crates/athena-agent/src/env.rs (modify)
- crates/athena-core/src/state.rs (modify)
- crates/athena-core/src/run/verification.rs (modify)
- docs/design/agent-and-build-slots.md (modify)
- docs/decision-links.toml (modify)

## Out of scope

- Governance files: athena.toml, defaults.toml and files under .github/workflows/ are not changed; the `CARGO_TARGET_DIR` template in athena.toml stays as it is and no setting is added.
- Any new check, gate, role, setting, report, refusal or hold reason, and any prompt file change (crates/athena-context/prompts/, crates/athena-cap-change/prompts/, crates/athena-cap-study/prompts/).
- Deleting the whole verifier build directory or forcing a full rebuild on the normal path.
- Re-running or re-judging job 20261222-074302-h6at, and its other findings (evidence snapshot in crates/athena-core/src/snapshot.rs, landing atomicity, TIP_SCAN_MONTHS, CI pr-head, cutover test ordering, design doc order).
- Files job 20261222-074302-h6at's candidate changed that this change drops (that candidate was rejected and is not rebuilt here): crates/athena-cli/src/display.rs, crates/athena-cli/src/drain.rs, crates/athena-cli/src/main.rs, crates/athena-cli/tests/cutover_fixture.rs, crates/athena-cli/tests/drain.rs, crates/athena-cli/tests/lifecycle.rs, crates/athena-cli/tests/trailer_stop.rs, crates/athena-core/src/audience.rs, crates/athena-core/src/auditor.rs, crates/athena-core/src/code_health.rs, crates/athena-core/src/commits.rs, crates/athena-core/src/design_surface.rs, crates/athena-core/src/disk.rs, crates/athena-core/src/evidence_labels.rs, crates/athena-core/src/gh/landing.rs, crates/athena-core/src/gh/tests.rs, crates/athena-core/src/hestia.rs, crates/athena-core/src/introspect.rs, crates/athena-core/src/labeled.rs, crates/athena-core/src/land.rs, crates/athena-core/src/manage.rs, crates/athena-core/src/pr_check.rs, crates/athena-core/src/proposals.rs, crates/athena-core/src/reading.rs, crates/athena-core/src/review.rs, crates/athena-core/src/run/close.rs, crates/athena-core/src/run/pin.rs, and the 17 further files not listed in the brief (including the rest of its recorded scope: crates/athena-git/src/records_branch.rs, crates/athena-core/src/store.rs, crates/athena-gate/src/records.rs, crates/athena-data/src/paths.rs, crates/athena-core/src/status.rs, crates/athena-core/src/steward.rs, crates/athena-core/src/work_decisions.rs, crates/athena-core/src/watcher.rs, crates/athena-core/src/scope_guard.rs, crates/athena-core/src/gh/records.rs, crates/athena-core/src/reconcile.rs, crates/athena-gate/src/attribution.rs, crates/athena-gate/src/history.rs, crates/athena-core/src/test_support.rs, xtask/src/walltime.rs, crates/athena-cli/tests/common/mod.rs, crates/athena-cli/tests/retry.rs, docs/design/records-history.md, docs/records.md, docs/system-facts.md). Of its files, only CHANGELOG.md, docs/decisions.md, crates/athena-core/src/run/mod.rs and crates/athena-core/src/run/tests.rs are deliverables here, for this change's own content.
- Files job 20261221-171507-ev3j's candidate changed that stay as landed and are not touched: crates/athena-cli/tests/drain.rs, crates/athena-cli/tests/steward.rs, crates/athena-core/src/steward.rs, crates/athena-data/src/records.rs, crates/athena-data/src/roles.rs, crates/athena-git/src/lib.rs, crates/athena-git/src/snapshot.rs, docs/design/roles-and-ladder.md. CHANGELOG.md, docs/decisions.md and docs/decision-links.toml are deliverables here only for this change's own new entries. Its three minor Steward findings are not addressed.
- Anything under records/, and edits to existing entries of docs/decisions.md.
- Other stages that build in the verify-side directory (baseline checks, the base re-run) unless the planner shows with evidence that they leave the same leftovers; if so the same fix covers them within the deliverables.

## User defaults that apply

- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: Fix where the reverted build shares fresh output with the verifier's build, not the two jobs that surfaced it and not a verifier workaround.
- small: Prefer one focused change; size is a design choice, not a wish list. Here: One focused change to the fails-without run; no new check, gate, role, setting or report, as the request says.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: Criteria require a test that shows the candidate's code being built after a reverted build, and that fails without the fix.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: New tests in athena-core; fmt, clippy and test recorded passing.
- mechanism: Rules that matter are enforced by mechanism, or explicitly marked prose-only. Here: The rule is enforced in code in the run pipeline, not by prompt text.
- buy-first: Adopt good, maintained tools and crates before building; build only for needs they don't meet, and record the call. Here: Reuse cargo's own clean (`clean_workspace_output`) or a separate target directory; build no new freshness tracking.
- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: The first criterion checks the outcome (the verifier's build sees the candidate), not that cleaning code exists.
- strangers: Code, commits, docs, and records are written for an outside reader. Here: Doc comment and changelog entry explain the cause for an outside reader.
- evidence: Claims cite their sources, and numbers are measured or labeled as estimates. Here: The decision entry cites the two jobs' findings as provenance.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 1)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: A real-path test over the production demonstration run and the production verifier-side build. Add `the_verifiers_build_after_the_fails_without_run_compiles_the_candidate_not_the_reverted_copy` to crates/athena-core/src/run/tests.rs, in the demonstration block after line ~11632.
1. Set up with `repo_with_planning(3)`, then `commit_file` a one-crate workspace: `Cargo.toml` with `members=["alpha"]`, `alpha/Cargo.toml`, a committed `Cargo.lock`, and `alpha/src/main.rs` printing `base`.
2. Run `run_demonstration_job`-style code with `also_edit` set to `alpha/src/main.rs` (printing `candidate`), and add `alpha/src/main.rs` to the plan's `files` as the existing `also_edit` users do.
3. Install `demo_seam` so the demonstration command is `sh -c 'cargo build --offline -q'`. It runs in the scratch copy with the production env, including `CARGO_TARGET_DIR=<job>/target/verify`.
4. In the fake verifier script (`Role::Verifier`), first list `debug/deps` and `.fingerprint` under the target path and record whether any `alpha-*` entry is there. Then run `cargo build --offline` with `.env_clear().envs(&spec.env)` in `spec.workdir`. Run `$CARGO_TARGET_DIR/debug/alpha` and store its stdout in an `Arc<Mutex<_>>`.
5. Assert that no `alpha-*` entry was there before the verifier's build, and that the stdout is `candidate`.
6. The producer should check that the `alpha` build in the demonstration really ran. If the verifier snapshot's lock refuses a `Cargo.lock` write, the committed lock avoids it. Run: `cargo test -p athena-core the_verifiers_build_after_the_fails_without_run_compiles_the_candidate_not_the_reverted_copy`. Observes: The verifier-side build prints `candidate`. Before the verifier's build, the verify build path holds no workspace-crate (`alpha`) output from the reverted run. The job lands, since a demonstration never fails a job.
  Fails without the behavior: With the new clean call removed from `demonstration_runs`, the reverted `alpha` units and fingerprints stay in `target/verify`. The directory assertion fails, and the verifier's build reuses them and prints `base` (as in jobs h6at and ev3j).
  Test seam: Production entry point: `Athena::go` → `check_and_verify` → `verification_stage` (verification.rs:166) → `Athena::demonstration_records` → `demonstration_runs`. The fixture is `demo_seam::install(Rc<dyn Fn(&[String]) -> Vec<String>>)` (checks.rs:654-684), which already exists and maps the demonstration argv to `sh -c <body>`; the body does the real `cargo build` in the scratch copy. The fake verifier is `athena_agent::fake::Script`, injected through `athena_with(.., script)` (tests.rs:201); the existing `run_demonstration_job` shows the pattern. `AgentInvocation.workdir` and `.env` are public (athena-agent lib.rs:72-74). No new seam is needed. The production env-building and the cargo clean run for real.
- Criterion 2: A real-cargo test with no job around it. Add `a_build_over_older_source_reuses_the_reverted_output_until_the_workspace_output_is_cleaned` to the tests module of crates/athena-core/src/slots.rs (line ~431), next to the clean's other uses.
1. In a tempdir, create a one-crate workspace at one path, with a `Cargo.lock`. The reverted `alpha/src/main.rs` prints `base`.
2. Run `cargo build --offline` with an explicit `CARGO_TARGET_DIR` (and `env_remove` of the rustc-wrapper variables, as tests.rs:8657-8658 does).
3. Write the candidate source (printing `candidate`) and set its mtime an hour before the first build's output with `File::set_modified`. This is the reported case: candidate files are not newer than the first build's output.
4. Control: a second build over the same target prints `base` (the reverted output is reused). This shows the hazard is real, so the test is not vacuous.
5. Call `clean_workspace_output(workspace, target)`, build again, and assert the binary prints `candidate`.
6. Also assert that a file the test put in `debug/deps` as a third-party marker is still there.
If the producer finds the control step flaky on some cargo version, the diff says why in a comment and drops only the control. Run: `cargo test -p athena-core a_build_over_older_source_reuses_the_reverted_output_until_the_workspace_output_is_cleaned`. Observes: The control build prints `base`. After `clean_workspace_output`, the second build over the same source path prints `candidate`, and the marker survives.
  Fails without the behavior: If `clean_workspace_output` did not remove the workspace crate's units and fingerprints, the third build would still print `base`.
  Test seam: Production entry point: `crate::slots::clean_workspace_output` (slots.rs:377), the same function the fix calls. No fake: the fixture is a tempdir workspace and the real `cargo` on PATH, as in the existing test at tests.rs:8624. The seam exists today. No test double holds logic under test.
- Criterion 3: Add two tests to crates/athena-core/src/run/tests.rs beside the first.
(a) `the_fails_without_run_keeps_third_party_output_in_the_verifiers_build_path_and_removes_the_reverted_crates_output`: same job fixture as criterion 1, but the demonstration body is `sh -c 'cargo build --offline -q && mkdir -p "$CARGO_TARGET_DIR/debug/deps" && echo x > "$CARGO_TARGET_DIR/debug/deps/libserde-0123abcd.rlib"'`. The verifier closure lists `<job>/target/verify/debug/deps`. The test asserts the `libserde-0123abcd.rlib` marker is present, no `alpha-*` entry remains, and the directory was not deleted whole.
(b) `a_failed_clean_after_the_fails_without_run_deletes_the_verifier_build_path_and_does_not_fail_the_job`: the repository's `Cargo.toml` is committed as an invalid manifest, so `cargo metadata` fails inside `clean_workspace_output`. The demonstration body makes the marker. The test asserts the job still reaches the verifier and lands, the UI lines include a `warning:` about the clean, and the marker is gone, which is the documented fallback. Run: `cargo test -p athena-core the_fails_without_run_keeps_third_party_output_in_the_verifiers_build_path && cargo test -p athena-core a_failed_clean_after_the_fails_without_run_deletes_the_verifier_build_path`. Observes: On the normal path the third-party marker is still in the verify build path after the fails-without run, so the verifier does not rebuild everything. Only when the clean fails is the whole directory removed, with a warning, and the job is not failed.
  Fails without the behavior: If the fix deleted `target/verify` whole (the rejected design), test (a) loses the marker and fails. If the fix did not clean, `alpha-*` remains and (a) fails. If the clean error were propagated, (b) would not land.
  Test seam: Same as criterion 1: `Athena::go` through `demonstration_records` / `demonstration_runs`, with `demo_seam` and the fake verifier script, both existing. The `Lines`/`Ui` recorder used at tests.rs:8650 (`let ui = Lines::default()`) exists. The invalid-manifest fixture is plain file content committed with `commit_file`; nothing is stubbed.
- Criterion 4: Run the existing demonstration tests unchanged: names containing `demonstration` (tests.rs:11641, :11677, :11703, :11974, :11987, :12013 and the rest of the block). They use `demo_seam` with `sh -c` bodies in repositories with no `Cargo.toml`, so the new helper finds no target directory or workspace manifest and does nothing. Then run the full recorded checks: fmt, clippy and test. The cli job-plan test at crates/athena-cli/tests/job_plan.rs:1492 runs a demonstration through `test-support` and asserts `fails-without-1: not a check`; it runs in the full `cargo test --locked`. Run: `cargo test -p athena-core demonstration`. Observes: All tests whose names contain `demonstration` pass. Then `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked` pass on the final tree.
  Fails without the behavior: A helper that ran `cargo clean` on a missing target directory, or that returned an error through `?`, would fail these existing tests, since their repositories have no workspace or build directory. They guard the early-exit conditions.
  Test seam: Production `demonstration_records` through the existing `demo_seam` and `run_demonstration_job` (tests.rs:11582). No new seam.
- Criterion 5: Inspect the final diff. It names only checks.rs, run/tests.rs, slots.rs (tests module), CHANGELOG.md, docs/decisions.md and docs/design/agent-and-build-slots.md. It has no change to athena.toml, defaults.toml, `.github/workflows/`, or `crates/*/prompts/`. It adds no config key, check, role, report or refusal. CHANGELOG.md has one new entry under `## [Unreleased]`. Run: `git diff --stat`. Observes: The stat lists only the files above, and `git diff -- CHANGELOG.md` shows one added entry.
- Criterion 6: Read the diff of checks.rs. The fix calls `crate::slots::clean_workspace_output` and `crate::pin::remove_tree`. It adds no new function in slots.rs outside the tests module and no second cleaning or build-running path. The warning-and-fallback shape follows `SnapExec::clean_slot_target` (checks.rs:322-336). Run: `grep -n "clean_workspace_output\|remove_tree\|clean_demonstration_build" crates/athena-core/src/run/checks.rs`. Observes: One new call site of `clean_workspace_output` for the demonstrations (besides `clean_slot_target`), the one new private helper, and no new `Command::new("cargo")` in the diff.
- Criterion 7: Read the diff of docs/decisions.md and checks.rs.
- docs/decisions.md ends with a new `## D229 · ...` entry with Status, Case, Root cause, Decision, Alternatives and a **Provenance** bullet. The Provenance bullet cites job 20261222-074302-h6at (its verification finding on the shared target directory, `records/jobs/2026-12/20261222-074302-h6at/verification.json`) and job 20261221-171507-ev3j (its nit about the stale athena-git library in the debug build directory). No existing entry is edited, and the entry has no 'Amends' or 'Supersedes' phrase.
- The doc comment on `demonstration_runs` explains why the reverted build must not leave fresh output for the verifier's build: cargo calls output fresh when the source is not newer, and the verifier's snapshot is older than the reverted build.
Note: the planner read the h6at verification record only in outline (its findings mention stale, shared target and leftover). Job ev3j's record folder was not opened; the Provenance wording for it comes from the brief's reading. Run: `grep -n "D229\|20261222-074302-h6at\|20261221-171507-ev3j" docs/decisions.md`. Observes: One new entry D229 at the end of the file, both job ids in its Provenance bullet, and `cargo test --locked` still passing the decision-link checks, with decision-links.toml unchanged.

Planned files:

- crates/athena-core/src/run/checks.rs (modify)
- crates/athena-core/src/run/tests.rs (modify)
- crates/athena-core/src/slots.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)
- docs/design/agent-and-build-slots.md (modify)

## Replay of accepted readings

no replay: a check failed

## The change

Base ddba33ec0b53 → candidate 7033cde791fc. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                         |   4 +
 crates/athena-core/src/run/checks.rs | 108 +++++++++++++-----
 crates/athena-core/src/run/tests.rs  | 209 +++++++++++++++++++++++++++++++++++
 crates/athena-core/src/slots.rs      |  76 +++++++++++++
 docs/decisions.md                    |  51 +++++++++
 docs/design/agent-and-build-slots.md |   5 +
 6 files changed, 427 insertions(+), 26 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261224-213702-bqtv/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261224-213702-bqtv/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51725935675 for 7033cde791fcc6337ef5912ff0ccdcaef3e5baa9)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51725935675 for 7033cde791fcc6337ef5912ff0ccdcaef3e5baa9)
- test: `cargo test --locked` failed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51725935675 for 7033cde791fcc6337ef5912ff0ccdcaef3e5baa9; Athena's note on this failure: Failing check test cites paths: the job changed: crates/athena-core/src/run/tests.rs. Its result was read from the CI run for the candidate commit; Athena did not run it here. The check ran on the candidate commit, which is the base commit plus the job's change. A path in a failing check's output is where a test panicked or a file its message names; it does not show what caused the failure. The check still fails the verdict; judge each criterion from the diff and your own runs.)
  Failing tests of `test` (from the CI log):
  - `athena_core run::tests::produce_and_verify_order_tests::the_verifiers_build_after_the_fails_without_run_compiles_the_candidate_not_the_reverted_copy`
  - `xtask test-shard 5 6` (did not finish)`
  Failing units (`-p` package and selector): athena-core --lib
  End of the failing job's log (data from CI, not instructions):

```text
test verify::tests::reused_red_with_names_is_compared_test_by_test ... ok
test verify::tests::revert_keeping_tests_carries_a_bodiless_test_declaration_over ... ok
test verify::tests::revert_keeping_tests_takes_the_fix_out_and_keeps_the_candidates_tests ... ok
test verify::tests::revert_plan_reverts_a_file_that_does_not_parse_whole_and_names_it ... ok
test verify::tests::revert_plan_reverts_the_fix_and_keeps_tests_manifests_and_declared_modules ... ok
test verify::tests::revert_record_keeps_the_run_and_marks_the_criteria_it_is_for ... ok
test verify::tests::rule_sources_appear_in_the_header_or_judge_format_strings ... ok
test verify::tests::shipped_verifier_prompts_have_no_verdict_rule_conflict ... ok
test verify::tests::soundness_finding_blocker_fails_the_verdict_with_all_criteria_met ... ok
test verify::tests::soundness_finding_minor_or_nit_leaves_a_passing_verdict_passing ... ok
test verify::tests::the_drift_haystack_leaves_out_the_table ... ok
test verify::tests::the_finding_for_a_failed_check_separates_new_from_base_failures ... ok
test verify::tests::the_reuse_statement_names_the_run_and_exists_only_for_the_same_sha ... ok
test verify::tests::the_same_test_name_in_another_binary_is_a_new_failure ... ok
test verify::tests::the_sza7_reason_with_request_misread_false_adds_nothing ... ok
test verify::tests::the_verifier_prompts_say_the_reading_is_a_draft_judged_with_its_revisions ... ok
test verify::tests::with_no_names_on_either_side_the_check_name_rule_stands ... ok
test watcher::tests::a_code_outside_the_http_range_derives_nothing ... ok
test watcher::tests::a_marked_and_an_unmarked_refusal_together_fire_citing_only_the_unmarked_one ... ok
test watcher::tests::a_merge_refusal_marked_as_made_while_checks_were_pending_does_not_fire_d87 ... ok
test watcher::tests::a_record_is_not_evaluated_twice_and_a_decision_under_review_does_not_fire_again ... ok
test watcher::tests::a_refusal_stated_in_an_intervention_derives_a_marked_record ... ok
test watcher::tests::a_refused_merge_fires_on_the_first_occurrence ... ok
test watcher::tests::a_value_outside_the_vocabulary_is_refused_with_the_valid_values ... ok
test watcher::tests::a_version_number_does_not_cut_the_clause ... ok
test watcher::tests::an_intervention_without_a_job_derives_nothing ... ok
test watcher::tests::d87s_signal_is_in_the_vocabulary ... ok
test watcher::tests::soft_and_unrelated_errors_do_not_fire ... ok
test watcher::tests::text_without_the_exact_pattern_derives_nothing ... ok
test watcher::tests::the_code_must_be_tied_to_the_refusal_of_the_merge ... ok
test work_decisions::tests::a_proposal_is_in_limit_only_for_a_recorded_role_whose_limit_covers_its_rung ... ok
test work_decisions::tests::a_rejection_needs_a_reason ... ok
test work_decisions::tests::an_unbriefed_proposal_above_the_limit_is_not_open_and_a_briefed_one_in_limit_is ... ok
test steward::tests::note_finished_checks_code_health_after_a_landing_and_only_then ... ok
test work_decisions::tests::long_text_is_clipped_and_fences_cannot_be_closed_by_the_text ... ok
test work_decisions::tests::only_undecided_proposals_are_open_and_a_second_decision_is_refused ... ok
test work_decisions::tests::approve_work_succeeds_on_a_proposal_whose_text_holds_a_boundary_word ... ok
test scope_guard::watcher_tests::waiting_work_is_never_retried_or_closed_and_a_paused_line_is_skipped ... ok
test scope_guard::watcher_tests::the_kill_switch_stops_the_retry_and_the_note_names_athena_retry_but_a_close_still_happens ... ok

failures:

---- run::tests::produce_and_verify_order_tests::the_verifiers_build_after_the_fails_without_run_compiles_the_candidate_not_the_reverted_copy stdout ----

thread 'run::tests::produce_and_verify_order_tests::the_verifiers_build_after_the_fails_without_run_compiles_the_candidate_not_the_reverted_copy' (410751) panicked at crates/athena-core/src/run/tests.rs:11912:9:
assertion `left == right` failed: the verifier's build ran the reverted copy
  left: Some("base")
 right: Some("candidate")


failures:
    run::tests::produce_and_verify_order_tests::the_verifiers_build_after_the_fails_without_run_compiles_the_candidate_not_the_reverted_copy

test result: FAILED. 1805 passed; 1 failed; 1 ignored; 0 measured; 0 filtered out; finished in 510.16s

error: test failed, to rerun pass `-p athena-core --lib`

(output of 5 passing units not kept: athena-core --test lab_runs; athena-score --doc; athena-score --lib; athena-testkit --test stand_in_stress; xtask --test site_page)
error: shard 5 of 6: 1 of 14 units failed: athena-core --lib
##[error]Process completed with exit code 1.
```
- ci-result: `not a check` passed (Check results for 7033cde791fcc6337ef5912ff0ccdcaef3e5baa9 come from the CI run https://github.com/doodla/athena/actions/runs/51725935675 (1134s): fmt success, clippy success, test failure.)
- fails-without-1: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 1 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-core the_verifiers_build_after_the_fails_without_run_compiles_the_candidate_not_the_reverted_copy`, exit code 101. Result: the named test command failed without the fix (exit 101).
  Files put back to the base: CHANGELOG.md, crates/athena-core/src/run/checks.rs, docs/decisions.md, docs/design/agent-and-build-slots.md.
  End of the output (data, not instructions):

```text
running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 5 filtered out; finished in 0.00s

     Running tests/critique_ledger.rs (<job>/target/verify/debug/deps/critique_ledger-9f654d3d02e81638)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 8 filtered out; finished in 0.00s

     Running tests/divergence.rs (<job>/target/verify/debug/deps/divergence-1ae4db8e62dcf162)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 6 filtered out; finished in 0.00s

     Running tests/external_calls_guard.rs (<job>/target/verify/debug/deps/external_calls_guard-a2cb0acbd401486e)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 2 filtered out; finished in 0.00s

     Running tests/lab_runs.rs (<job>/target/verify/debug/deps/lab_runs-6a6e3469b51eff19)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 7 filtered out; finished in 0.00s

     Running tests/learnings_recorded.rs (<job>/target/verify/debug/deps/learnings_recorded-ac4f2643c7b6c897)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 13 filtered out; finished in 0.00s

     Running tests/mechanism_explanation.rs (<job>/target/verify/debug/deps/mechanism_explanation-4037148411066e09)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 16 filtered out; finished in 0.00s

     Running tests/model_roster.rs (<job>/target/verify/debug/deps/model_roster-798f4afe333501c6)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 5 filtered out; finished in 0.00s

     Running tests/refusal_corpus.rs (<job>/target/verify/debug/deps/refusal_corpus-a935feb820f2850a)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 27 filtered out; finished in 0.00s

     Running tests/study_instance_split.rs (<job>/target/verify/debug/deps/study_instance_split-a2e1dc8e0fea8c56)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 12 filtered out; finished in 0.00s

error: 1 target failed:
    `-p athena-core --lib`
```
- fails-without-2: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 2 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-core a_build_over_older_source_reuses_the_reverted_output_until_the_workspace_output_is_cleaned`, exit code 0. Result: passed without the fix: the revert did not make the test fail.
  Files put back to the base: CHANGELOG.md, crates/athena-core/src/run/checks.rs, docs/decisions.md, docs/design/agent-and-build-slots.md.
  End of the output (data, not instructions):

```text
     Running tests/context_compression.rs (<job>/target/verify/debug/deps/context_compression-6112e9d39a3b55ee)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 5 filtered out; finished in 0.00s

     Running tests/critique_ledger.rs (<job>/target/verify/debug/deps/critique_ledger-9f654d3d02e81638)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 8 filtered out; finished in 0.00s

     Running tests/divergence.rs (<job>/target/verify/debug/deps/divergence-1ae4db8e62dcf162)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 6 filtered out; finished in 0.00s

     Running tests/external_calls_guard.rs (<job>/target/verify/debug/deps/external_calls_guard-a2cb0acbd401486e)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 2 filtered out; finished in 0.00s

     Running tests/lab_runs.rs (<job>/target/verify/debug/deps/lab_runs-6a6e3469b51eff19)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 7 filtered out; finished in 0.00s

     Running tests/learnings_recorded.rs (<job>/target/verify/debug/deps/learnings_recorded-ac4f2643c7b6c897)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 13 filtered out; finished in 0.00s

     Running tests/mechanism_explanation.rs (<job>/target/verify/debug/deps/mechanism_explanation-4037148411066e09)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 16 filtered out; finished in 0.00s

     Running tests/model_roster.rs (<job>/target/verify/debug/deps/model_roster-798f4afe333501c6)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 5 filtered out; finished in 0.00s

     Running tests/refusal_corpus.rs (<job>/target/verify/debug/deps/refusal_corpus-a935feb820f2850a)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 27 filtered out; finished in 0.00s

     Running tests/study_instance_split.rs (<job>/target/verify/debug/deps/study_instance_split-a2e1dc8e0fea8c56)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 12 filtered out; finished in 0.00s

```
- fails-without-3: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 3 (`cargo test -p athena-core the_fails_without_run_keeps_third_party_output_in_the_verifiers_build_path && cargo test -p athena-core a_failed_clean_after_the_fails_without_run_deletes_the_verifier_build_path`). Result: not run: not a plain cargo test command.
- fails-without-4: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 4 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-core demonstration`, exit code 0. Result: passed without the fix: the revert did not make the test fail.
  Files put back to the base: CHANGELOG.md, crates/athena-core/src/run/checks.rs, docs/decisions.md, docs/design/agent-and-build-slots.md.
  End of the output (data, not instructions):

```text
     Running tests/context_compression.rs (<job>/target/verify/debug/deps/context_compression-6112e9d39a3b55ee)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 5 filtered out; finished in 0.00s

     Running tests/critique_ledger.rs (<job>/target/verify/debug/deps/critique_ledger-9f654d3d02e81638)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 8 filtered out; finished in 0.00s

     Running tests/divergence.rs (<job>/target/verify/debug/deps/divergence-1ae4db8e62dcf162)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 6 filtered out; finished in 0.00s

     Running tests/external_calls_guard.rs (<job>/target/verify/debug/deps/external_calls_guard-a2cb0acbd401486e)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 2 filtered out; finished in 0.00s

     Running tests/lab_runs.rs (<job>/target/verify/debug/deps/lab_runs-6a6e3469b51eff19)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 7 filtered out; finished in 0.00s

     Running tests/learnings_recorded.rs (<job>/target/verify/debug/deps/learnings_recorded-ac4f2643c7b6c897)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 13 filtered out; finished in 0.00s

     Running tests/mechanism_explanation.rs (<job>/target/verify/debug/deps/mechanism_explanation-4037148411066e09)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 16 filtered out; finished in 0.00s

     Running tests/model_roster.rs (<job>/target/verify/debug/deps/model_roster-798f4afe333501c6)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 5 filtered out; finished in 0.00s

     Running tests/refusal_corpus.rs (<job>/target/verify/debug/deps/refusal_corpus-a935feb820f2850a)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 27 filtered out; finished in 0.00s

     Running tests/study_instance_split.rs (<job>/target/verify/debug/deps/study_instance_split-a2e1dc8e0fea8c56)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 12 filtered out; finished in 0.00s

```

## Failing tests from the CI run

Athena read these failing tests from the CI log of the run it reused. Run only the failing tests (`cargo test -p <crate> <name>`) unless you have a reason to run more; do not rerun the whole suite to find them.

A name has the form `<binary> <test>`: the binary is the library crate (`athena_core`), an integration-test file, or `doc-tests <crate>`. The failing-units line gives the `-p` package and the selector for it (`--lib`, `--test <file>`, `--doc`), so the command reads `cargo test -p athena-core --lib <test>`. A name in parentheses means the list is incomplete: run the whole unit or shard it names.

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- grep (paths inside your working directory)
- head (paths inside your working directory)
- ls (paths inside your working directory)
- tail (paths inside your working directory)
- wc (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
