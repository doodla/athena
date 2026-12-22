# Job 20261109-200532-sans: verify "Allow head, tail, wc and grep filters for producers and verifiers"

## Request (verbatim)

> Add the read-only filters head, tail, wc and grep to producer_commands and verifier_commands in athena.toml, for both the change and the study capability. The existing policy already confines every path argument to the snapshot. Do not add sed, because sed -i writes. Update the 'Commands Bash may run' brief section and add policy tests: a piped cargo test into tail is allowed, and grep on a path outside the snapshot is denied. Evidence: denied filter pipes appear in most producer and verifier invocations on 2026-11-08 and 2026-11-09, even though the brief lists the allowed commands.
> 
> Acceptance:
> - The change is made as described: Producers and verifiers keep piping output to head, tail or grep, which are not on their command lists, so the calls are denied in most jobs
> - No unrelated behavior changes; the existing tests pass
> - fmt, clippy and test pass
> 
> Files: athena.toml

## Reading (accepted by the user)

Add head, tail, wc and grep (each "*") to producer_commands and verifier_commands under both [capabilities.change] and [capabilities.study] in athena.toml, so piped filters stop being denied. Add policy tests: `cargo test | tail` allowed, `grep` on a path outside the snapshot denied. The brief's "Commands Bash may run" section is generated from the config, so it follows. Audience: producer and verifier agents, and the maintainer reviewing the policy.

Assumptions:
- Code survey: read crates/athena-agent/src/policy.rs. check_bash splits on pipe and separator tokens, and check_segment checks each segment against policy.commands. Programs other than cargo, git and gh take the generic branch. There, "*" allows any arguments and every non-dash argument is confined to the snapshot via confine(). describe_commands renders the brief line, so a "*" entry prints as `head (paths inside your working directory)`. crates/athena-core/src/run/planning.rs passes those lines into the brief. No Rust logic change is needed for the allow-list. The existing tests build their own policy() helper, which needs head, tail, wc and grep added.
- Consumers: crates/athena-cap-change/src/lib.rs and crates/athena-cap-study/src/lib.rs read producer_commands and verifier_commands from athena.toml; crates/athena-core/src/run/planning.rs and crates/athena-agent/src/policy.rs use them for the brief and the hook. The records validation allow-list is not affected (no record or data file is added).
- The brief section is generated from config by describe_commands (crates/athena-context/src/briefs.rs lines 767 and 1667 only render the passed lines), so no brief source edit is expected. The new entries show up in the brief on their own.
- The read-only filters take no write flags, so the segment check with writes false is enough. The grep pattern argument is also path-confined by the generic branch, so a pattern with `..` that escapes may be denied. This is accepted.
- sed is deliberately not added, as the request says.
- This loosens the allow-list and refuses nothing new, so the refusal-rate rule does not apply.
- Term ladder: no structural terms are used in the request.

## Acceptance criteria

1. [content] In athena.toml, producer_commands and verifier_commands under both [capabilities.change] and [capabilities.study] each contain head, tail, wc and grep with ["*"]. No sed entry exists anywhere in athena.toml. Check with git diff and Grep for `sed` in athena.toml.
2. [content] Policy unit tests in crates/athena-agent/src/policy.rs (the tests module, with head, tail, wc and grep added to its policy() helper) include one where `cargo test | tail -n 5` is allowed for both producer and verifier roles. They also include one where `grep foo /etc/passwd` or a `..` path is denied.
3. [behavior] Run `cargo test` and check that the new policy tests pass. They fail if the filters are missing from the policy or if path confinement is not applied to grep.
4. [content] The brief's 'Commands Bash may run' section lists head, tail, wc and grep for producer and verifier. This comes from describe_commands applied to the new athena.toml entries. Any test asserting the rendered list is updated, and CHANGELOG.md gets an Unreleased entry.
5. [content] A test shows `sed -i` stays denied for the verifier and producer, because sed is not on either list. This makes the outcome of the exclusion checkable.
6. [behavior] Run `cargo fmt --check`, `cargo clippy` and `cargo test` (or the passing Athena checks recorded on the same tree). All pass, and no existing test is changed to weaken it.

## Expected deliverables

- athena.toml (modify) (a governance file: allowed because the reading lists it)
- crates/athena-agent/src/policy.rs (modify)
- CHANGELOG.md (modify)
- crates/athena-context/src/briefs.rs (modify)
- docs/design/agent-and-build-slots.md (modify)

## Out of scope

- Adding sed or any command that writes.
- Changing path confinement logic in policy.rs.
- Other commands such as cat, find or sort.
- Records and owner files.

## User defaults that apply

- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: Policy tests added; fmt, clippy and test must pass.
- mechanism: Rules that matter are enforced by mechanism, or explicitly marked prose-only. Here: The allow-list is enforced by the policy hook, and the tests check it.
- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criteria check that the piped filter is allowed and the outside path is denied.
- small: Prefer one focused change; size is a design choice, not a wish list. Here: One focused config change plus tests.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 1)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: Run the shipped-config test. It parses athena.toml with Config::parse, reads producer_commands and verifier_commands for capabilities `change` and `study`, and asserts head, tail, wc and grep each equal ["*"] and `sed` is absent in all four lists. The verifier may also read `git diff -- athena.toml` as its own command and Grep for `sed` in athena.toml. Run: `cargo test -p athena-agent shipped_lists_allow_read_only_filters_and_no_sed`. Observes: The test passes. The athena.toml diff changes four lines (84, 86, 117, 118), each gaining the four filters as ["*"] and nothing else, and Grep finds no `sed` entry in athena.toml.
  Fails without the behavior: The shipped-config test fails if any of the four lists (producer and verifier, change and study) lacks head, tail, wc or grep as ["*"], or if any list holds a `sed` key.
  Test seam: `athena_data::Config::parse` (crates/athena-data/src/config.rs:663) on `include_str!("../../../athena.toml")`, the same pattern as crates/athena-cap-change/src/lib.rs:158. No fake. The pattern exists. The test and the `shipped` helper are added by plan steps 2 and 3.
- Criterion 2: Run the new tests whose names hold `read_only_filters`. `read_only_filters_are_allowed_after_a_pipe_for_both_roles` builds with_filters for Role::Producer and Role::Verifier and evaluates `cargo test | tail -n 5`, `cargo test 2>&1 | head -20`, `cargo test | wc -l`, `git log --oneline | grep fix` and `grep -rn foo src`. `read_only_filters_on_a_path_outside_the_snapshot_are_denied` evaluates `grep foo /etc/passwd`, `grep -r foo ..`, `tail -n 3 /etc/hostname`, `head ~/x`, `cargo test | grep foo /etc/passwd` and `grep foo .git/config`. `read_only_filters_cannot_redirect_output_for_the_verifier` evaluates `grep foo src > out` for the verifier. Run: `cargo test -p athena-agent read_only_filters`. Observes: The first test gives Decision::NoObjection for both roles. The second gives Decision::Deny for each command, with a message that contains `resolves outside your working directory`, `paths outside your working directory are not available` or `git directory` (the three messages at policy.rs:423, 456 and 462). The third gives Decision::Deny with `does not write files`. All tests pass.
  Fails without the behavior: The allow test fails if a filter is missing from the list (the denial reads `tail is not on the producer role's list`, policy.rs:597-603). The deny test fails if confine() were not applied to the generic branch's arguments (policy.rs:637-647). The redirect test fails if check_redirect were skipped for filters.
  Test seam: Production entry `evaluate` (policy.rs:90) through the tests module's `bash()` helper (policy.rs:1025). Guards: the tokenizer, the segment check and confine, all real. The Policy comes from the new `with_filters`, which wraps the unchanged `policy()` (policy.rs:992) and inserts the four filters. The `snapshot()` tempdir (policy.rs:1029) is the fixture. `evaluate`, `policy()`, `bash()` and `snapshot()` exist today. `with_filters` is added by plan step 2.
- Criterion 3: Run all policy tests of the agent crate. The new tests call `evaluate` with a Bash tool input. The Policy is built in the test, from with_filters for the allow and deny cases and from the parsed athena.toml for the shipped-config case. The filesystem tempdir, the tokenizer and the confinement are real and nothing is mocked. Run: `cargo test -p athena-agent policy`. Observes: All tests pass, including every existing test beside them. With the filters present, `cargo test | tail -n 5` gives NoObjection for both roles and `grep foo /etc/passwd` gives Deny.
  Fails without the behavior: The allow tests fail if the filters are missing from the policy or from athena.toml (for the shipped-config case). The deny tests fail if path confinement is not applied to grep's arguments.
  Test seam: Production entry `evaluate` (policy.rs:90), the function the hook calls (crates/athena-cli/src/hooks.rs:67), with `Policy { role, root, commands, writes, evidence }` (policy.rs:35-47). The injected fixtures are the tempdir snapshot and the commands map. `evaluate`, `policy()`, `bash()` and `snapshot()` exist today. `with_filters` and `shipped` are added by plan step 2.
- Criterion 4: Run the shipped-config test. It passes the real producer and verifier lists of both capabilities to `describe_commands` (policy.rs:974) and asserts each output holds `head (paths inside your working directory)`, `tail (paths inside your working directory)`, `wc (...)` and `grep (...)`. The brief prints those lines (briefs.rs:767-768, 1667-1668) from the config grant (run/mod.rs:1306, run/verification.rs:83, run/planning.rs:525). The verifier then reads `git diff -- CHANGELOG.md` for the Unreleased entry under `### Changed` and the doc row diff as its own command. The athena-context tests, run as `cargo test -p athena-context`, use literal lists (briefs.rs:4704) and show no brief test depends on the old list. Run: `cargo test -p athena-agent shipped_lists_allow_read_only_filters_and_no_sed`. Observes: The rendered lines hold all four filters for the producer and verifier in both capabilities. The CHANGELOG entry names the four filters, the exclusion of sed, the unchanged confinement and the tests.
  Fails without the behavior: The rendered-list assertions fail if athena.toml lacks any filter in any of the four lists.
  Test seam: Production function `describe_commands` (policy.rs:974) over the commands parsed from the real athena.toml by `Config::parse`. No double. The function exists. The test is added by plan step 3.
- Criterion 5: Run `sed_stays_denied_for_both_roles_and_both_capabilities`. It builds a Policy per role from the shipped lists of `change` and `study` with the new `shipped` helper and evaluates `sed -i s/a/b/ src/lib.rs`, `sed -n 1p src/lib.rs` and `cargo test | sed -i x src/lib.rs`. Run: `cargo test -p athena-agent sed_stays_denied`. Observes: Decision::Deny for each command, for the producer and the verifier in both capabilities, with a message that names `sed` as not on the role's list (policy.rs:597-603).
  Fails without the behavior: The test fails if a `sed` entry is added to any of the four lists, since `sed -i` on a path inside the snapshot would then be allowed by the generic branch (policy.rs:637-648).
  Test seam: Production entry `evaluate` (policy.rs:90) with a Policy built from the parsed athena.toml by the new `shipped` helper. `evaluate` and `Config::parse` exist. `shipped` is added by plan step 2. No double.
- Criterion 6: The verifier runs three whole commands, each on its own and never joined: `cargo test --locked` (this demonstration's command), `cargo fmt --all --check` and `cargo clippy --all-targets --locked -- -D warnings`. It also reads `git diff -- crates/athena-agent/src/policy.rs` as its own command to see that only new items and tests were added, and that `policy()` (line 992) and `unclassifiable_commands_are_denied` (lines 1153-1174) are untouched. Run: `cargo test --locked`. Observes: All three commands exit 0. The unchanged `unclassifiable_commands_are_denied` still passes, because its filter-free `policy()` is unchanged. The cap-change and cap-study grant tests still pass with the new athena.toml entries. The policy.rs diff removes no assertion.
  Fails without the behavior: `cargo test --locked` fails if the filters were added to the shared `policy()` helper (policy.rs:1166 would then see `cargo test | tail -5` allowed), or if a writing program were put on a verifier list (crates/athena-cap-change/src/lib.rs:175-180 fails). The separate fmt and clippy commands fail if the new test code is unformatted or has a lint.
  Test seam: Production entry `evaluate` (policy.rs:90) called through the existing `bash()` helper (policy.rs:1025) over a real Policy from the unchanged `policy()` (policy.rs:992) and the `snapshot()` tempdir (policy.rs:1029). Also `Config::parse(include_str!("../../../athena.toml"))` in the cap-change test (lib.rs:158) and the cap-study tests (crates/athena-cap-study/src/lib.rs:208-215). All exist today. The helpers `with_filters` and `shipped` are added by plan step 2 beside them. No double.

Planned files:

- athena.toml (modify)
- crates/athena-agent/src/policy.rs (modify)
- CHANGELOG.md (modify)
- docs/design/agent-and-build-slots.md (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base cc1c00564ece → candidate bd4b7343de28. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                         |   1 +
 athena.toml                          |   8 +-
 crates/athena-agent/src/policy.rs    | 159 +++++++++++++++++++++++++++++++++++
 docs/design/agent-and-build-slots.md |   2 +-
 4 files changed, 165 insertions(+), 5 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261109-200532-sans/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261109-200532-sans/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50997807572 for bd4b7343de28fbf3405557da761fe5dbd641fc95)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50997807572 for bd4b7343de28fbf3405557da761fe5dbd641fc95)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50997807572 for bd4b7343de28fbf3405557da761fe5dbd641fc95)
- ci-result: `not a check` passed (Check results for bd4b7343de28fbf3405557da761fe5dbd641fc95 come from the CI run https://github.com/doodla/athena/actions/runs/50997807572 (972s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: Run `cargo fmt --check`, `cargo clippy` and `cargo test` (or the passing Athena checks recorded on the same tree). All pass, and no existing test is changed to weaken it.)
- fails-without-1: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 1, 4 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-agent shipped_lists_allow_read_only_filters_and_no_sed`, exit code 101. Result: the named test command failed without the fix (exit 101).
  Files put back to the base: CHANGELOG.md, athena.toml, docs/design/agent-and-build-slots.md.
  End of the output (data, not instructions):

```text
   Compiling libc v0.2.190
   Compiling syn v3.0.7
   Compiling zmij v1.0.23
   Compiling cfg-if v1.0.5
   Compiling getrandom v0.3.4
   Compiling block-buffer v0.10.4
   Compiling crypto-common v0.1.7
   Compiling serde_json v1.0.151
   Compiling rustix v1.1.5
   Compiling serde v1.0.229
   Compiling winnow v1.0.4
   Compiling thiserror v2.0.21
   Compiling toml_parser v1.1.5+spec-1.1.0
   Compiling toml_datetime v0.7.5+spec-1.1.0
   Compiling serde_spanned v1.1.2
   Compiling digest v0.10.7
   Compiling itoa v1.0.18
   Compiling toml_writer v1.1.3+spec-1.1.0
   Compiling memchr v2.8.3
   Compiling winnow v0.7.15
   Compiling serde_derive v1.0.229
   Compiling thiserror-impl v2.0.21
   Compiling linux-raw-sys v0.12.1
   Compiling jiff-core v0.1.1
   Compiling bitflags v2.13.2
   Compiling cpufeatures v0.2.17
   Compiling sha2 v0.10.9
   Compiling toml v0.9.12+spec-1.1.0
   Compiling jiff v0.2.38
   Compiling fastrand v2.5.0
   Compiling once_cell v1.21.4
   Compiling athena-testkit v0.1.0 (<job>/revert/crates/athena-testkit)
   Compiling tempfile v3.27.0
   Compiling athena-data v0.1.0 (<job>/revert/crates/athena-data)
   Compiling athena-agent v0.1.0 (<job>/revert/crates/athena-agent)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 25.45s
     Running unittests src/lib.rs (<job>/target/verify/debug/deps/athena_agent-db1fb5b1b6776ca6)

running 1 test
test policy::tests::shipped_lists_allow_read_only_filters_and_no_sed ... FAILED

failures:

---- policy::tests::shipped_lists_allow_read_only_filters_and_no_sed stdout ----

thread 'policy::tests::shipped_lists_allow_read_only_filters_and_no_sed' (709) panicked at crates/athena-agent/src/policy.rs:1752:21:
assertion `left == right` failed: change producer=true: head
  left: None
 right: Some(["*"])
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    policy::tests::shipped_lists_allow_read_only_filters_and_no_sed

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 82 filtered out; finished in 0.01s

error: test failed, to rerun pass `-p athena-agent --lib`
error: 1 target failed:
    `-p athena-agent --lib`
```
- fails-without-2: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 2 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-agent read_only_filters`, exit code 101. Result: the named test command failed without the fix (exit 101).
  Files put back to the base: CHANGELOG.md, athena.toml, docs/design/agent-and-build-slots.md.
  End of the output (data, not instructions):

```text
    Finished `test` profile [unoptimized + debuginfo] target(s) in 0.06s
     Running unittests src/lib.rs (<job>/target/verify/debug/deps/athena_agent-db1fb5b1b6776ca6)

running 4 tests
test policy::tests::read_only_filters_are_allowed_after_a_pipe_for_both_roles ... ok
test policy::tests::read_only_filters_cannot_redirect_output_for_the_verifier ... ok
test policy::tests::shipped_lists_allow_read_only_filters_and_no_sed ... FAILED
test policy::tests::read_only_filters_on_a_path_outside_the_snapshot_are_denied ... ok

failures:

---- policy::tests::shipped_lists_allow_read_only_filters_and_no_sed stdout ----

thread 'policy::tests::shipped_lists_allow_read_only_filters_and_no_sed' (739) panicked at crates/athena-agent/src/policy.rs:1752:21:
assertion `left == right` failed: change producer=true: head
  left: None
 right: Some(["*"])
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    policy::tests::shipped_lists_allow_read_only_filters_and_no_sed

test result: FAILED. 3 passed; 1 failed; 0 ignored; 0 measured; 79 filtered out; finished in 0.00s

error: test failed, to rerun pass `-p athena-agent --lib`
error: 1 target failed:
    `-p athena-agent --lib`
```
- fails-without-3: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 3 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-agent policy`, exit code 101. Result: the named test command failed without the fix (exit 101).
  Files put back to the base: CHANGELOG.md, athena.toml, docs/design/agent-and-build-slots.md.
  End of the output (data, not instructions):

```text
    Finished `test` profile [unoptimized + debuginfo] target(s) in 0.06s
     Running unittests src/lib.rs (<job>/target/verify/debug/deps/athena_agent-db1fb5b1b6776ca6)

running 24 tests
test policy::tests::a_policy_file_without_an_evidence_field_still_parses ... ok
test policy::tests::denials_are_hook_json_and_no_objection_is_silent ... ok
test policy::tests::gh_is_denied_to_a_role_that_does_not_list_it ... ok
test policy::tests::listed_git_and_cargo_commands_are_allowed ... ok
test policy::tests::escapes_to_the_users_repository_are_denied ... ok
test policy::tests::live_tests_are_denied_to_every_role ... ok
test policy::tests::permission_rules_follow_the_lists ... ok
test policy::tests::other_tools_are_denied ... ok
test policy::tests::read_only_filters_are_allowed_after_a_pipe_for_both_roles ... ok
test policy::tests::read_only_filters_cannot_redirect_output_for_the_verifier ... ok
test policy::tests::read_only_filters_on_a_path_outside_the_snapshot_are_denied ... ok
test policy::tests::symlinks_out_of_the_snapshot_are_resolved ... ok
test policy::tests::the_cargo_subcommand_is_found_after_the_global_options_the_policy_allows ... ok
test policy::tests::shipped_lists_allow_read_only_filters_and_no_sed ... FAILED
test policy::tests::the_policy_and_the_wrapper_agree_on_what_comes_before_the_subcommand ... ok
test policy::tests::the_evidence_exemption_follows_resolved_paths_and_covers_only_that_directory ... ok
test policy::tests::sed_stays_denied_for_both_roles_and_both_capabilities ... ok
test policy::tests::the_producer_may_change_files_inside_its_snapshot_only ... ok
test policy::tests::the_evidence_snapshot_may_be_read_by_the_producer_and_the_verifier_and_never_written ... ok
test policy::tests::the_steward_may_read_github ... ok
test policy::tests::the_steward_cannot_write_to_github_in_any_flag_form ... ok
test policy::tests::the_structured_output_tool_is_never_denied ... ok
test policy::tests::the_verifier_grant_denies_every_write_to_the_snapshot_whoever_runs_it ... ok
test policy::tests::unclassifiable_commands_are_denied ... ok

failures:

---- policy::tests::shipped_lists_allow_read_only_filters_and_no_sed stdout ----

thread 'policy::tests::shipped_lists_allow_read_only_filters_and_no_sed' (769) panicked at crates/athena-agent/src/policy.rs:1752:21:
assertion `left == right` failed: change producer=true: head
  left: None
 right: Some(["*"])
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    policy::tests::shipped_lists_allow_read_only_filters_and_no_sed

test result: FAILED. 23 passed; 1 failed; 0 ignored; 0 measured; 59 filtered out; finished in 0.02s

error: test failed, to rerun pass `-p athena-agent --lib`
error: 1 target failed:
    `-p athena-agent --lib`
```
- fails-without-5: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 5 (`cargo test -p athena-agent sed_stays_denied`). Result: not run: only the first few distinct commands are run.
- fails-without-6: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 6 (`cargo test --locked`). Result: not run: only the first few distinct commands are run.

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
