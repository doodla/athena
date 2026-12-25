# Job 20261225-063132-tyn6: verify "Retry: verifier builds the candidate, not the fails-without leftovers"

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

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 2)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: Run the new test. It runs the real job path over a repository with a real cargo package `alpha` (base prints `base`, the producer's edit prints `candidate`). The mapper turns the planned demonstration command into a `sh -c` script; production code reverts `src/main.rs` in `<job>/revert`, builds the env for Side::Verify, redirects its build directory and runs the script, which builds and runs the reverted `alpha`. At the verifier turn the fake verifier runs `cargo run --locked --offline --quiet` in its own snapshot with `.env_clear().envs(&spec.env)`. Run: `cargo test -p athena-core the_verifier_builds_the_candidate_after_a_fails_without_run_built_the_reverted_copy`. Observes: At the verifier's `CARGO_TARGET_DIR` (ending in `target/verify`) no path containing `alpha` exists before the build; `cargo run` exits 0 and prints `candidate`; `spec.workdir/src/main.rs` holds the candidate text; the reverted run printed `base` from `<job>/target/revert`; the job lands (a demonstration never fails a job).
  Fails without the behavior: Take out the `revert_build_dirs` call in `demonstration_runs`: the demonstration's `CARGO_TARGET_DIR` is `target/verify`, so the assertion on `obs/demo-target-dir` fails, the walk finds `alpha-*` paths in the verifier's directory before its build, and the verifier's build reuses the reverted output and prints `base` (the state recorded in jobs 20261222-074302-h6at and 20261221-171507-ev3j). The producer shows this by temporarily removing the call and restoring it.
  Test seam: Production entry: `Athena::go` via `finished_job` (tests.rs:4105) -> check_and_verify -> `verification_stage` (verification.rs:166) -> `Athena::demonstration_records` (checks.rs:941) -> `demonstration_runs`. Fixture: a repository from `repo_with_planning(3)` (tests.rs:303) plus `commit_file` (tests.rs:370) for `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml` and `src/main.rs`; plan from `demonstration_plan` (tests.rs:11558). Injection: `demo_seam::install` with a mapper returning `sh -c <script>` (exists, tests.rs:11609-11614) and a Role::Verifier `Script` closure (pattern exists, tests.rs:13170-13210; `AgentInvocation.workdir` and `.env` are public, athena-agent/src/lib.rs:72-74). The double returns an argv and a turn only; the revert, env, build directory, removal and run are production code. Plan step 4 adds the verifier hook parameter and the `job_dir` field to the `run_demonstration_job` helper and step 5 adds the test.
- Criterion 2: Run the new test by name, then the recorded check command whole; grep the diff for the test name and for `#[ignore]` and environment guards. The producer and verifier cannot run or read CI; Athena reads the recorded `test` check from the pull request's CI run (GitHub Actions, `xtask test-shard`, ci.yml), so the demonstration is built to not depend on the process environment. Run: `cargo test --locked`. Observes: The whole workspace passes including the new test and the unit test; `grep -n -B2 "fn the_verifier_builds_the_candidate_after_a_fails_without_run_built_the_reverted_copy" crates/athena-core/src/run/tests.rs` shows a plain `#[test]`, with no `#[ignore]` and no `std::env::var` skip. The things that differed between a local run and the shard are removed: both cargo commands get an explicit env, the lock is committed and used with `--locked`, the toolchain file is committed, and every assertion message names its cause (stderr of `cargo run`, the demonstration's output in the verifier's brief, the listing of the verifier's build directory), so a CI failure would not be silent.
  Fails without the behavior: A test that read the outer process environment would pass for the producer and fail in a shard; here the verifier's cargo gets `.env_clear().envs(&spec.env)`, so that input is gone. With the redirect removed the test fails in any environment.
  Test seam: The same test as criterion 1 inside the full run; it exists after plan step 5. Its observations are made in the verifier's `spec.env`, the demonstration's own env and the files cargo wrote, not the outer environment.
- Criterion 3: Read the diff. In tests.rs the verifier's `cargo run` uses `.env_clear().envs(&spec.env)` (the job's Side::Verify env from `env::build` via `agent_spec`); the demonstration's cargo runs through `run_check`, which does `env_clear().envs(ctx.env)` (crates/athena-core/src/checks.rs:624-628) with the env built at checks.rs:1045. A comment at the test names the inherited settings that could make a build reuse the reverted output (list in the third decision) and says how the test rules them out; the producer's rust-toolchain file replaces a machine default. In checks.rs the fix starts no process: `revert_build_dirs` only edits the map `env::build` returned. Run: `grep -n "env_clear\|RUSTUP_TOOLCHAIN\|RUSTC_WRAPPER\|CARGO_INCREMENTAL" crates/athena-core/src/run/tests.rs crates/athena-core/src/run/checks.rs`. Observes: Hits for `env_clear` and for the setting names in the test and its comment; none for a new `Command::new("cargo")` in checks.rs.
- Criterion 4: Read the diff of checks.rs and slots.rs. The fix removes or isolates the reverted output by building in `target/revert` with the env built for Side::Verify in `demonstration_runs`; it adds no `cargo clean` and no `clean_workspace_output` call for the demonstration path, so the earlier minor finding on the inherited environment of the clean no longer applies to this path. Run: `git diff -- crates/athena-core/src/run/checks.rs crates/athena-core/src/slots.rs`. Observes: The slots.rs diff is empty; the checks.rs diff has no new call to `clean_workspace_output` (its callers remain checks.rs:324 and run/mod.rs:2673) and no new cargo process; the only environment edit is on the map returned by `env::build`.
- Criterion 5: In the same test the demonstration script first writes the stand-in third-party file `libserde-0123abcd.rlib` under `$(dirname "$CARGO_TARGET_DIR")/verify/debug/deps`, then builds. The verifier closure records whether the marker is still there before its own build. The script also writes `$CARGO_TARGET_DIR` and a listing of it to `obs`, and the closure records whether `<job>/target/revert` still exists. Run: `cargo test -p athena-core the_verifier_builds_the_candidate_after_a_fails_without_run_built_the_reverted_copy`. Observes: The marker is present at verifier time (the verifier's directory was not deleted whole); the demonstration's `CARGO_TARGET_DIR` equals `<job_dir>/target/revert`, inside the job directory, and its listing holds an `alpha-` entry, so cargo wrote there; `target/revert` is gone at verifier time.
  Fails without the behavior: With the redirect removed the demonstration's `CARGO_TARGET_DIR` is `target/verify` and the path assertion fails; a fix that deleted `target/verify` whole would remove the marker and fail the marker assertion. The unit test `the_fails_without_run_redirects_every_build_directory_variable_it_holds` fails if CARGO_BUILD_TARGET_DIR is left pointing at the verifier's path.
  Test seam: Same as criterion 1: production `demonstration_runs` with real cargo in the mapper's script and the verifier closure for observation (added by plan steps 4 and 5). The unit test calls `revert_build_dirs` directly (new, pub(super) in checks.rs, plan step 2); it holds no logic in a double.
- Criterion 6: Run the existing demonstration tests (the 15 recorded in bqtv, tests.rs:11641 onward) unchanged apart from the helper's new optional parameter, then the recorded fmt and clippy commands. Run: `cargo test -p athena-core demonstration`. Observes: All tests with `demonstration` in the name pass, including the two new ones (the unit test name does not contain it; it runs by name); `cargo fmt --all --check` and `cargo clippy --all-targets --locked -- -D warnings` pass.
  Fails without the behavior: A redirect that returned an error for an env with no build directory would turn the existing records into `not run` and break `a_planned_fails_without_demonstration_is_run_on_a_reverted_copy_and_shown_to_the_verifier` (tests.rs:11641); `revert_build_dirs` only edits variables the env already holds. The scratch copy removal assertion at tests.rs:11668 keeps passing.
  Test seam: The existing tests through `run_demonstration_job` (exists, tests.rs:11582); their repositories have no Cargo.toml and their scripts ignore CARGO_TARGET_DIR. The helper keeps its signature and delegates to the new hook variant.
- Criterion 7: Read the stat of the diff against the base. Run: `git diff --stat`. Observes: Only CHANGELOG.md, docs/decisions.md, docs/design/agent-and-build-slots.md, crates/athena-core/src/run/checks.rs and crates/athena-core/src/run/tests.rs; nothing under .github/workflows/ or crates/*/prompts/, no athena.toml or defaults.toml; `git diff -- CHANGELOG.md` shows one added entry under Unreleased; no config key, check, role, report, refusal or hold reason is added.
- Criterion 8: Read the checks.rs diff: the change is inside `demonstration_runs` and `demonstration_records` plus the one helper `revert_build_dirs`; it reuses `athena_agent::env::{BUILD_DIR_VARS, check_build_dirs}` and `crate::pin::remove_tree`. Run: `grep -n "Command::new(\"cargo\")\|clean_workspace_output\|BUILD_DIR_VARS\|check_build_dirs\|remove_tree" crates/athena-core/src/run/checks.rs`. Observes: `BUILD_DIR_VARS`, `check_build_dirs` and `remove_tree` appear in the changed code; `clean_workspace_output` only at its two existing call sites; no new `Command::new("cargo")` outside tests.
- Criterion 9: Read the diff of docs/decisions.md: one new entry D229 after D228 (heading at docs/decisions.md:7680) and no change before it, in D228's bullet shape (Status, Case, Root cause, Decision, Alternatives, Provenance). The Provenance bullet names the three jobs. The entry says where the reverted build runs (`<job_dir>/target/revert`, removed after the run), what the new tests assert, the three vectors the old assertion left open, and that which one made the old test print `base` in the recorded check is not determined and why the design does not depend on it; the cold-build cost is labelled as not asserted by any test. It contains no `Amends` or `Supersedes` word in any case (decision_links.rs:393-399, :506-507 treat them as phrases), so no `[[link]]` is needed; it states that D46 (build directories inside the job directory) was checked and stands. The doc comment on `demonstration_runs` says why the reverted build must not share fresh output with the verifier's build: the verifier's snapshot is made before the reverted run so its sources are older than the reverted output, and a shared directory lets a build reuse it. The CHANGELOG entry and the one sentence at docs/design/agent-and-build-slots.md:413 say only what the tests assert. Run: `grep -n "D229\|20261224-213702-bqtv\|20261222-074302-h6at\|20261221-171507-ev3j\|not determined" docs/decisions.md CHANGELOG.md crates/athena-core/src/run/checks.rs`. Observes: The three job ids in D229's Provenance; the `not determined` sentence; the doc comment before `demonstration_runs`; `git diff -- docs/decisions.md` shows additions only, at the end.

Planned files:

- crates/athena-core/src/run/checks.rs (modify)
- crates/athena-core/src/run/tests.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)
- docs/design/agent-and-build-slots.md (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base 0ff46f8cf394 → candidate 1c57963e0f57. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                         |   4 +
 crates/athena-core/src/run/checks.rs |  37 ++++-
 crates/athena-core/src/run/tests.rs  | 270 ++++++++++++++++++++++++++++++++++-
 docs/decisions.md                    |  64 +++++++++
 docs/design/agent-and-build-slots.md |   4 +-
 5 files changed, 376 insertions(+), 3 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261225-063132-tyn6/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261225-063132-tyn6/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51750874716 for 1c57963e0f57e2bc19824d57ed39aa41220d8767)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51750874716 for 1c57963e0f57e2bc19824d57ed39aa41220d8767)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51750874716 for 1c57963e0f57e2bc19824d57ed39aa41220d8767)
- ci-result: `not a check` passed (Check results for 1c57963e0f57e2bc19824d57ed39aa41220d8767 come from the CI run https://github.com/doodla/athena/actions/runs/51750874716 (1299s): fmt success, clippy success, test success.)
- fails-without-1: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 1, 5 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-core the_verifier_builds_the_candidate_after_a_fails_without_run_built_the_reverted_copy`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-core/src/run/checks.rs, docs/decisions.md, docs/design/agent-and-build-slots.md.
  End of the output (data, not instructions):

```text
   Compiling zmij v1.0.23
   Compiling crypto-common v0.1.7
   Compiling block-buffer v0.10.4
   Compiling winnow v1.0.4
   Compiling serde_json v1.0.151
   Compiling serde v1.0.229
   Compiling thiserror v2.0.21
   Compiling toml_datetime v0.7.5+spec-1.1.0
   Compiling toml_parser v1.1.5+spec-1.1.0
   Compiling digest v0.10.7
   Compiling toml_writer v1.1.3+spec-1.1.0
   Compiling itoa v1.0.18
   Compiling cpufeatures v0.2.17
   Compiling winnow v0.7.15
   Compiling sha2 v0.10.9
   Compiling serde_spanned v1.1.2
   Compiling jiff-core v0.1.1
   Compiling serde_derive v1.0.229
   Compiling thiserror-impl v2.0.21
   Compiling toml v0.9.12+spec-1.1.0
   Compiling jiff v0.2.38
   Compiling rustix v1.1.5
   Compiling ref-cast v1.0.27
   Compiling bitflags v2.13.2
   Compiling linux-raw-sys v0.12.1
   Compiling ref-cast-impl v1.0.27
   Compiling serde_derive_internals v0.30.0
   Compiling aho-corasick v1.1.5
   Compiling athena-data v0.1.0 (<job>/revert/crates/athena-data)
   Compiling regex-syntax v0.8.11
   Compiling once_cell v1.21.4
   Compiling fastrand v2.5.0
   Compiling tempfile v3.27.0
   Compiling schemars_derive v1.2.2
   Compiling regex-automata v0.4.18
   Compiling equivalent v1.0.2
   Compiling hashbrown v0.17.1
   Compiling dyn-clone v1.0.20
   Compiling anyhow v1.0.104
   Compiling schemars v1.2.2
   Compiling indexmap v2.14.2
   Compiling athena-git v0.1.0 (<job>/revert/crates/athena-git)
   Compiling regex v1.13.1
   Compiling syn v2.0.119
   Compiling toml_edit v0.23.10+spec-1.0.0
   Compiling athena-score v0.1.0 (<job>/revert/crates/athena-score)
   Compiling athena-gate v0.1.0 (<job>/revert/crates/athena-gate)
   Compiling athena-context v0.1.0 (<job>/revert/crates/athena-context)
   Compiling athena-agent v0.1.0 (<job>/revert/crates/athena-agent)
   Compiling athena-testkit v0.1.0 (<job>/revert/crates/athena-testkit)
   Compiling athena-core v0.1.0 (<job>/revert/crates/athena-core)
error[E0432]: unresolved import `crate::run::checks::revert_build_dirs`
     --> crates/athena-core/src/run/tests.rs:12006:13
      |
12006 |         use crate::run::checks::revert_build_dirs;
      |             ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ no `revert_build_dirs` in `run::checks`

For more information about this error, try `rustc --explain E0432`.
error: could not compile `athena-core` (lib test) due to 1 previous error
warning: build failed, waiting for other jobs to finish...
```
- fails-without-2: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 2 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test --locked`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-core/src/run/checks.rs, docs/decisions.md, docs/design/agent-and-build-slots.md.
  End of the output (data, not instructions):

```text
   Compiling syn v3.0.7
   Compiling rustix v1.1.5
   Compiling linux-raw-sys v0.12.1
   Compiling utf8parse v0.2.2
   Compiling anstyle-parse v1.0.0
   Compiling is_terminal_polyfill v1.70.2
   Compiling anstyle-query v1.1.5
   Compiling anstyle v1.0.14
   Compiling colorchoice v1.0.5
   Compiling strsim v0.11.1
   Compiling anstream v1.0.0
   Compiling heck v0.5.0
   Compiling clap_lex v1.1.1
   Compiling clap_builder v4.6.7
   Compiling crc32fast v1.5.2
   Compiling simd-adler32 v0.3.10
   Compiling adler2 v2.0.1
   Compiling miniz_oxide v0.9.1
   Compiling filetime v0.2.29
   Compiling flate2 v1.1.10
   Compiling tempfile v3.27.0
   Compiling serde_derive_internals v0.30.0
   Compiling xattr v1.6.1
   Compiling tar v0.4.46
   Compiling thiserror-impl v2.0.21
   Compiling serde_derive v1.0.229
   Compiling ref-cast-impl v1.0.27
   Compiling thiserror v2.0.21
   Compiling ref-cast v1.0.27
   Compiling athena-git v0.1.0 (<job>/revert/crates/athena-git)
   Compiling schemars_derive v1.2.2
   Compiling clap_derive v4.6.7
   Compiling clap v4.6.7
   Compiling athena-testkit v0.1.0 (<job>/revert/crates/athena-testkit)
   Compiling serde v1.0.229
   Compiling athena-data v0.1.0 (<job>/revert/crates/athena-data)
   Compiling schemars v1.2.2
   Compiling athena-context v0.1.0 (<job>/revert/crates/athena-context)
   Compiling athena-score v0.1.0 (<job>/revert/crates/athena-score)
   Compiling athena-gate v0.1.0 (<job>/revert/crates/athena-gate)
   Compiling athena-agent v0.1.0 (<job>/revert/crates/athena-agent)
   Compiling athena-core v0.1.0 (<job>/revert/crates/athena-core)
   Compiling xtask v0.1.0 (<job>/revert/xtask)
error[E0432]: unresolved import `crate::run::checks::revert_build_dirs`
     --> crates/athena-core/src/run/tests.rs:12006:13
      |
12006 |         use crate::run::checks::revert_build_dirs;
      |             ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ no `revert_build_dirs` in `run::checks`

   Compiling athena-cap-study v0.1.0 (<job>/revert/crates/athena-cap-study)
   Compiling athena-cap-change v0.1.0 (<job>/revert/crates/athena-cap-change)
   Compiling athena-cli v0.1.0 (<job>/revert/crates/athena-cli)
For more information about this error, try `rustc --explain E0432`.
error: could not compile `athena-core` (lib test) due to 1 previous error
warning: build failed, waiting for other jobs to finish...
```
- fails-without-6: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 6 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-core demonstration`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-core/src/run/checks.rs, docs/decisions.md, docs/design/agent-and-build-slots.md.
  End of the output (data, not instructions):

```text
   Compiling athena-core v0.1.0 (<job>/revert/crates/athena-core)
error[E0432]: unresolved import `crate::run::checks::revert_build_dirs`
     --> crates/athena-core/src/run/tests.rs:12006:13
      |
12006 |         use crate::run::checks::revert_build_dirs;
      |             ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ no `revert_build_dirs` in `run::checks`

For more information about this error, try `rustc --explain E0432`.
error: could not compile `athena-core` (lib test) due to 1 previous error
```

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
