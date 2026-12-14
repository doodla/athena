# Job 20261108-042144-xyt5: verify "Gate pushes and main CI on spec coverage when BRIEF.md or spec.toml"

## Request (verbatim)

> Run the xtask spec coverage tests automatically on any commit that changes BRIEF.md or docs/spec.toml, including direct the person running Athena commits made outside a job. Do this as a pre-push hook installed by setup.sh and as a CI check on main. When it refuses a commit, name each BRIEF.md heading or addendum that has no docs/spec.toml entry. Acceptance: (1) a test commit that adds a BRIEF.md section with no spec entry is refused, and the refusal names that section; (2) the same commit with a spec entry (mechanism none is allowed) passes; (3) a commit that touches neither file skips the check; (4) cargo test, clippy and fmt pass.
> 
> Acceptance:
> - The change is made as described: A hand edit to BRIEF.md with no matching docs/spec.toml entries broke the spec coverage tests and got three jobs rejected
> - No unrelated behavior changes; the existing tests pass
> - fmt, clippy and test pass
> 
> Files: BRIEF.md, docs/spec.toml

## Reading (accepted by the user)

Add an `xtask spec-gate` command that runs the xtask spec coverage test only when a pushed commit range touches BRIEF.md or docs/spec.toml, and name each uncovered BRIEF.md heading or addendum on refusal. `setup.sh` (via `xtask setup`) installs it as a git pre-push hook, and CI on main runs the same command. The audience is the person running Athena, who commits outside jobs and wants a hand edit to BRIEF.md caught before it breaks a job.

Assumptions:
- Code survey: I read xtask/src/main.rs (the subcommand match at line 38, `setup`, and `install_hooks` at line 619, which symlinks only pre-commit and commit-msg to the athena binary), xtask/tests/spec.rs (`check`, `coverage_gaps`, and the test `the_real_spec_covers_every_heading_and_addendum_of_the_brief`, whose failure message is `no requirement for: ["heading ...", "addendum ..."]`), setup.sh (it execs `cargo run -p xtask -- setup`), .github/workflows/ci.yml, and crates/athena-cli/src/hooks.rs and crates/athena-gate/src/lib.rs (the existing hooks). The change adds no record or data file under crates/, so check_record_file and AnyRecord are not touched. The property is measured directly: the real spec test is run against a temporary copy of the repository with BRIEF.md and docs/spec.toml edited.
- Environment: The pre-push hook runs on the developer's machine, inside their local working copy, as the person running Athena. It reads the local git object database and the refs git passes on stdin, and it writes nothing. With no origin the hook never fires, because nothing is pushed. With a non-GitHub origin the hook still fires, since it depends only on git. The CI job runs on GitHub-hosted runners for pushes to main, in the workflow's existing read-only token (`contents: read`). It checks out the repository, reads BRIEF.md and docs/spec.toml, and makes no GitHub API call, no CI write and no push. Verification here runs only local cargo and git commands against temporary repositories and never contacts a remote.
- Design: the hook is a small script, not a symlink to the athena binary. It is written by `install_hooks` as `pre-push`, and it calls `cargo run --quiet --locked -p xtask -- spec-gate`. `spec-gate` takes the old and new commit of each pushed ref (the hook passes git's stdin through, and CI passes the base and head of the push), lists the changed paths with `git diff --name-only`, and exits 0 with a one-line skip message unless BRIEF.md or docs/spec.toml is among them. When one is, it runs `cargo test -p xtask --test spec`, which is the existing coverage test. On failure it prints the test's `no requirement for: [...]` list of each uncovered heading or addendum. The hook stays inside the existing rule about not overwriting a foreign hook without `--force`. A new ref (zero old commit) is diffed against the empty tree, and a deleted ref is skipped.
- Existing code: the coverage logic stays in xtask/tests/spec.rs (`coverage_gaps`, `check`) and is reused, not copied. The existing hook installer in xtask/src/main.rs is extended, and the changed-path decision is a pure function in a new xtask/src/spec_gate.rs so it can be unit tested.
- Defaults applied: the xtask crate has no library, so the tests are unit tests in xtask/src/spec_gate.rs plus an integration test in xtask/tests/spec_gate.rs that builds a temporary git repository.
- Consumers: xtask/tests/policy.rs and xtask/tests/ci_shards.rs read .github/workflows/ci.yml, and the producer must keep both passing when the CI job or its shard matrix changes. The spec-gate step is added to an existing job, or to a new job that `ci` needs, and the producer must keep the policy rules about cache restores and setup order. xtask/tests/setup_one_command.rs and setup_repeatable.rs cover setup and must still pass.
- BRIEF.md and docs/spec.toml are named under Files in the request as the subject of the check, not as files to edit. The mechanism needs no new BRIEF.md section, so neither file changes unless the producer decides a new spec requirement must be recorded.
- Not a refusal-rule change for readings: it refuses pushes, not Athena readings, so the readings replay does not apply.

## Acceptance criteria

1. [behavior] Refusal names the section: a new integration test in xtask/tests/spec_gate.rs appends a BRIEF.md heading with body text, and no spec entry for it, to a temporary copy of the repository. It asserts that `spec-gate` exits non-zero and that its output contains the new heading's name. Run `cargo test -p xtask --test spec_gate`.
2. [behavior] The same BRIEF.md edit plus a docs/spec.toml requirement that sources that heading, with `mechanism = "none"`, an owner and a measure, makes `spec-gate` exit 0 in the same test file. Run `cargo test -p xtask --test spec_gate`.
3. [behavior] A range that touches neither BRIEF.md nor docs/spec.toml skips the check: the test asserts exit 0, a skip message, and that the spec test was not run (the temporary repository is deliberately broken in a way only the spec test would catch). Run `cargo test -p xtask --test spec_gate`.
4. [behavior] Setup installs the hook: a test in xtask/tests/ or xtask/src/main.rs unit tests runs `install_hooks` on a temporary repository, asserts that `pre-push` exists, is executable and invokes `spec-gate`, and that a foreign pre-push hook is left alone without `--force`. Run `cargo test -p xtask`.
5. [content] xtask/src/main.rs `install_hooks` installs `pre-push` alongside `pre-commit` and `commit-msg`. xtask/src/spec_gate.rs holds the changed-path decision as a pure function, and `spec-gate` is registered in the subcommand match.
6. [content] .github/workflows/ci.yml runs `cargo run -p xtask -- spec-gate` as a step, on pushes to main only, after `./setup.sh --ci`. It keeps the read-only token and the SHA-pinned actions, and it makes no write. xtask/tests/policy.rs and xtask/tests/ci_shards.rs still pass.
7. [behavior] No unrelated behavior changes. Run `cargo test` and check that every pre-existing test passes, including xtask/tests/spec.rs, whose real-spec tests still pass on the unchanged BRIEF.md and docs/spec.toml.
8. [behavior] Run `cargo fmt --check`, then `cargo clippy --all-targets -- -D warnings`, then `cargo test`: all three pass, per the tested default or a recorded Athena check on the same tree (D115).
9. [content] CHANGELOG.md has a new entry for the pre-push and CI spec gate. The outcome-check is that a hand edit to BRIEF.md with no spec entry now fails before push with the section named, instead of failing three jobs later.

## Expected deliverables

- xtask/src/main.rs (modify)
- xtask/src/spec_gate.rs (create)
- xtask/tests/spec_gate.rs (create)
- .github/workflows/ci.yml (modify) (a governance file: allowed because the reading lists it)
- CHANGELOG.md (modify)
- setup.sh (modify) (a governance file: allowed because the reading lists it)
- xtask/tests/spec.rs (modify)
- xtask/tests/policy.rs (modify)
- xtask/tests/setup_one_command.rs (modify)
- docs/spec.toml (modify)
- BRIEF.md (modify)

## Out of scope

- Editing BRIEF.md content or adding spec entries for it, apart from test fixtures in temporary copies.
- Changing the coverage rules in xtask/tests/spec.rs, or the exempt-heading list.
- Server-side enforcement such as GitHub branch protection or required-check settings.
- Hooks for commits made inside Athena jobs, which the existing pre-commit and commit-msg gates already cover.

## User defaults that apply

- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: New spec-gate code has unit and integration tests, and cargo test and clippy are acceptance criteria.
- verified: Done means independently verified, and user-facing behavior is verified by exercising it. Here: The hook, the skip and the refusal are each exercised by a test on a temporary git repository.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: Criteria check the refusal naming the section, the passing case and the skip case by running them, not by file existence.
- mechanism: Rules that matter are enforced by mechanism, or explicitly marked prose-only. Here: The rule is enforced by a git hook and a CI step, not by prose.
- small: Prefer one focused change; size is a design choice, not a wish list. Here: One focused change that reuses the existing spec test.
- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: The last criterion states the outcome: an uncovered BRIEF.md edit is caught before push.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 2)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: Integration tests `refuses_a_new_brief_heading_with_no_spec_entry`, `refuses_a_new_dated_addendum_with_no_spec_entry` and `the_refusal_names_only_the_uncovered_sections`. Each builds a temporary git repository (tempfile) that holds copies of the real BRIEF.md and docs/spec.toml and commits them as the base. The head commit appends `## Zeta pre-push probe` with body text (or the dated addendum `## 2026-12-14: Zeta probe addendum` with body text) to BRIEF.md. The test runs the xtask binary (`env!("CARGO_BIN_EXE_xtask")`) as `spec-gate <base> <head>` with the temp repo as cwd, and a variant of the same case through `spec-gate --pre-push origin url` with git's stdin line. Run: `cargo test -p xtask --test spec_gate`. Observes: Exit status 1 and output containing `uncovered: heading Zeta pre-push probe` (and `uncovered: addendum 2026-12-14: Zeta probe addendum`), and no real BRIEF.md heading in the `uncovered:` lines. The same output comes from the nested real coverage test, not from a double.
  Fails without the behavior: Without the gate, `spec-gate` does not exist or exits 0 on a range that adds an uncovered heading. If `ATHENA_SPEC_ROOT` were ignored, the nested test would read the real, unchanged files and pass, so the exit would be 0. If the `uncovered:` lines were missing, the output would not name the heading.
  Test seam: Production entry point: `xtask spec-gate <old> <new>` and `spec-gate --pre-push <remote> <url>` (`spec_gate::command`, registered in the main.rs match), run as a child process of the test. Preconditions: git and cargo on PATH; the nested `cargo test --locked -p xtask --test spec` runs in the real workspace (`repo_root()`, main.rs:105-110) and finds its registry and target cache. Fixture: a temp git repo with identity from GIT_AUTHOR_NAME, GIT_AUTHOR_EMAIL and the GIT_COMMITTER pair set to `tester`, and GIT_CONFIG_GLOBAL=/dev/null. It reaches the spec tests only through the `ATHENA_SPEC_ROOT` override that spec-gate sets, added by plan steps 1 and 2. There is no double: the logic under test is the real spec test. The xtask binary, the fixture and the override do not exist today.
- Criterion 2: Integration test `passes_when_the_new_section_has_a_spec_entry_with_mechanism_none`. It uses the same fixture and BRIEF.md edit as criterion 1. A negative control comes first: `spec-gate <base> <head-without-entry>` is refused. The head commit then also appends to docs/spec.toml a `[[requirement]]` with a new id, kind `requirement`, status `active`, `mechanism = "none"`, an owner of `Athena` and a measure ending `status: not shown`, plus a `[[requirement.source]]` whose heading is the new heading and whose quote is verbatim from its body text. The test runs `spec-gate <base> <head>`. The producer copies the field names and the kind and status values from an existing requirement in docs/spec.toml. Run: `cargo test -p xtask --test spec_gate`. Observes: The control is refused with the heading named. The same BRIEF.md edit plus the entry exits 0 with a line starting `spec-gate: ok`.
  Fails without the behavior: If spec-gate read the base commit's or the working tree's docs/spec.toml instead of the pushed commit's blob, the second run would still be refused. If the nested spec test rejected `mechanism = "none"`, the run would exit 1.
  Test seam: Same entry point, fixture and `ATHENA_SPEC_ROOT` override as criterion 1. The spec.toml text is appended by the test code from a literal. No double; the entry is checked by the real `check` of spec.rs.
- Criterion 3: Integration test `skips_a_range_that_touches_neither_file`. The temp repo holds a BRIEF.md and a deliberately invalid docs/spec.toml (it does not parse), committed as the base. The head commit changes only README.md. The test runs `spec-gate <base> <head>`. A control in the same test makes a head that changes one byte of BRIEF.md instead, and shows it is refused. The path decision is also unit-tested in xtask/src/spec_gate.rs (`touches_spec`) for `BRIEF.md`, `docs/spec.toml`, `docs/spec.toml.bak`, `x/BRIEF.md`, `brief.md` and an empty list. The test also runs the CI-form case `spec-gate <zero sha> <README-only head>`, which must run the check and be refused (finding 5), and an old sha that does not exist, which must run the check. Run: `cargo test -p xtask --test spec_gate`. Observes: Exit 0 and a `spec-gate: skipped` line naming the two files for the README-only range. The invalid spec was never parsed, so the nested spec test did not run: its failure would have given exit 1. The control, the zero-sha CI form and the unknown-sha case exit 1.
  Fails without the behavior: Without the skip decision, spec-gate would run the nested test on the invalid docs/spec.toml, fail, and exit 1 with no skip line.
  Test seam: Same production entry point and fixture. `touches_spec` and `parse_pushed_refs` are pure functions added by plan step 1 with unit tests. No double: the skip is proved by an input only the real spec test would reject.
- Criterion 4: Unit tests in the `tests` module of xtask/src/main.rs, on a `git init` repo in a tempdir. (1) `install_hooks(root, stand_in_binary, false)`: `hooks/pre-push` exists, is a regular file, `.mode() & 0o111 != 0`, its text names `spec-gate --pre-push`, and pre-commit and commit-msg are still symlinks to the stand-in binary. (2) A second call prints `pre-push: already installed` and leaves the bytes unchanged. (3) A foreign pre-push (written with `athena_testkit::write_executable`): `install_hooks(.., false)` returns an Err naming the file and the bytes are unchanged; with `force = true` it is replaced. (4) A pre-push that carries the marker line but another workspace path is rewritten without `--force`. (5) End to end: `install_pre_push(&hooks, &repo_root(), false)` in a temp repo whose remote is a local bare repository (a path, no network). The base commit, with the real BRIEF.md and docs/spec.toml, is pushed with `--no-verify`. A commit that appends an uncovered section is then pushed with the hermetic environment of decision 7. After that a commit adds a mechanism-none spec entry, and then a commit changes only README.md. Run: `cargo test -p xtask --bin xtask`. Observes: The file, its executable mode and its content. Re-running is a no-op. A foreign hook is kept. The refused push exits non-zero, its output holds `uncovered: heading ...` and a `spec-gate:` line, and the bare remote's ref is still the base sha. The next push succeeds and moves the ref, and the README-only push succeeds with the skip line.
  Fails without the behavior: If `install_hooks` did not write pre-push, the file would not exist. If it ignored `force`, the foreign hook would be overwritten, or the re-run would error. If the script did not call spec-gate, the push test would not be refused, and its `spec-gate:` assertion fails when the hook never fired (for example under an inherited core.hooksPath).
  Test seam: Production entry points: `install_hooks(root, binary, force)` (main.rs:619, exists, one caller at main.rs:237) and the new `install_pre_push` and `spec_gate::hook_script` (plan steps 1 and 3). Fixture: a tempdir git repository and a bare repository path passed to `git push`; git config comes from env vars on the test's `Command`s (decision 7). The real script runs the real `cargo run`, so the nested build is real. There is no double. The `tests` module and `athena_testkit::write_executable` exist today (main.rs:855-863); the hook-writing code is added by plan step 3.
- Criterion 5: Inspect the diff of xtask/src/main.rs for `mod spec_gate;`, the `Some("spec-gate") => spec_gate::command(&args[1..], &repo_root())` arm in the match at main.rs:40-60, the usage line, and the `install_pre_push` call after the symlink loop in `install_hooks`. Inspect the new xtask/src/spec_gate.rs for the pure `touches_spec(&[String]) -> bool` and `parse_pushed_refs`, each with unit tests. Run `cargo test -p xtask --bin xtask` to see the unit tests pass. The criteria 1 and 4 tests prove the wiring by behavior. Run: `git diff xtask/src/main.rs`. Observes: The match arm, the `pre-push` install next to `pre-commit` and `commit-msg`, and the pure function with its tests.
- Criterion 6: Inspect the diff: one added step, the last step of the `history` job, after 'Save the target cache (default branch only)', with `if: github.event_name == 'push' && github.ref == 'refs/heads/main' && !cancelled()`, `env` BEFORE and AFTER, and `run: cargo run -p xtask -- spec-gate "$BEFORE" "$AFTER"`. It is after the `./setup.sh --ci` step (ci.yml:604-605). There is no `uses:`, no `permissions` change (ci.yml:74-75 stays `contents: read`) and no write command. Then run `cargo test -p xtask --test policy` and `cargo test -p xtask --test ci_shards`. The CI run itself is not triggered here, and no GitHub API is called. Run: `git diff .github/workflows/ci.yml`. Observes: The diff, and both test targets passing: every action is still pinned by SHA (policy.rs:1168), the restores precede setup (policy.rs:849), the athena-bin key still covers `xtask/**` (ci.yml:583), and the job layout and required name are unchanged (ci_shards.rs:462-533).
- Criterion 7: Run the whole suite. The non-additive edits are the `root()` override (default unchanged when ATHENA_SPEC_ROOT is unset), the coverage failure message, the new D192 entry, the link and the doc sentences, and shard-timings.txt. Also run `cargo test -p athena-testkit --test no_in_process_exec_writes`, `cargo test -p athena-cli --test backtest` and `cargo test -p athena-core --test refusal_corpus` (these three are inside `cargo test --locked`; the names are listed so the verifier can run them alone). Run: `cargo test --locked`. Observes: Everything passes, including xtask/tests/spec.rs on the unchanged BRIEF.md and docs/spec.toml, ci_shards.rs `checked_in_timings_cover_every_workspace_test_unit`, policy.rs, setup_one_command.rs and setup_repeatable.rs, the backtest's condition (a) on the new D18 to D192 link, and the exec-write scan.
  Fails without the behavior: If the spec.rs edits changed the coverage rule or the real-spec tests, `the_real_spec_passes`, `the_real_spec_covers_every_heading_and_addendum_of_the_brief` or `the_exempt_headings_are_only_structural` would fail on the unchanged files. A missing shard-timings line fails ci_shards.rs:411. A missing link fails `the_real_log_has_no_condition_a_finding_against_the_confirmed_list` (crates/athena-cli/tests/backtest.rs:114). A test that calls `set_executable` fails the exec-write scan.
  Test seam: The existing tests; no new seam. They exist today (read in xtask/tests/ci_shards.rs, policy.rs, crates/athena-cli/tests/backtest.rs and crates/athena-testkit/tests/no_in_process_exec_writes.rs).
- Criterion 8: Run the three Athena checks in order, each its own command: `cargo fmt --all --check`, then `cargo clippy --all-targets --locked -- -D warnings`, then `cargo test --locked`. Or rely on a recorded Athena check on the same tree (D115). Run: `cargo fmt --all --check`. Observes: All three exit 0.
  Fails without the behavior: Lint or format errors in the new code, or a failing test, fail one of the three commands.
  Test seam: The checks named in the brief (fmt, clippy, test); no new seam, they exist today.
- Criterion 9: Inspect the diff: a new entry under the first `### Added` heading of `[Unreleased]`. It states the failure (a hand edit of BRIEF.md with no spec entry broke the spec coverage tests and got three jobs rejected), the root cause (nothing ran the spec coverage tests on a commit made outside a job), and the fix (`xtask spec-gate`, the pre-push hook written by `xtask setup`, the CI step on main). It states the limits: the check judges the pushed commit, not every commit in the range; `--no-verify` skips it; the first run builds xtask; the gate builds and runs the working tree's xtask and spec.rs, not the pushed commit's, so a push that changes spec.rs is judged by the local rules and a working tree that does not build, a stale Cargo.lock or a moved workspace refuses every push; the other tests of spec.rs are not run; CI on main cannot block a merge by itself (a host setting); no reading or refusal rule changes. It also says that D192 amends D18, and names the tests. It avoids the phrase `expected N% of newly refused readings`, which crates/athena-core/src/reading.rs:7946-7950 matches in the Unreleased section. The outcome shown by criteria 1 and 4 is that a hand edit to BRIEF.md with no spec entry now fails before push with the section named, instead of failing three jobs later. Run: `git diff CHANGELOG.md`. Observes: The entry in the diff. The outcome is shown by the criterion 1 and 4 tests: the refusal names the section at push.

Planned files:

- xtask/src/spec_gate.rs (create)
- xtask/src/main.rs (modify)
- xtask/tests/spec.rs (modify)
- xtask/tests/spec_gate.rs (create)
- .github/workflows/ci.yml (modify)
- CHANGELOG.md (modify)
- xtask/shard-timings.txt (modify)
- docs/decisions.md (modify)
- docs/decision-links.toml (modify)
- docs/non-rust-files.md (modify)
- docs/design/athena-v0.md (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base ddcd1414203e → candidate 8e64f1af5b98. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 .github/workflows/ci.yml |  11 ++
 CHANGELOG.md             |   1 +
 docs/decision-links.toml |   7 +
 docs/decisions.md        |  39 +++++
 docs/design/athena-v0.md |  15 +-
 docs/non-rust-files.md   |   4 +-
 xtask/shard-timings.txt  |   3 +-
 xtask/src/main.rs        | 245 ++++++++++++++++++++++++++-
 xtask/src/spec_gate.rs   | 422 +++++++++++++++++++++++++++++++++++++++++++++++
 xtask/tests/spec.rs      |  42 ++++-
 xtask/tests/spec_gate.rs | 357 +++++++++++++++++++++++++++++++++++++++
 11 files changed, 1132 insertions(+), 14 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261108-042144-xyt5/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261108-042144-xyt5/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed
- test: `cargo test --locked` passed (3442 tests ran)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: No unrelated behavior changes. Run `cargo test` and check that every pre-existing test passes, including xtask/tests/spec.rs, whose real-spec tests still pass on the unchanged BRIEF.md and docs/spec.toml.; Run `cargo fmt --check`, then `cargo clippy --all-targets -- -D warnings`, then `cargo test`: all three pass, per the tested default or a recorded Athena check on the same tree (D115).)
- fails-without-1: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 1, 2, 3 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p xtask --test spec_gate`, exit code 101. Result: the named test command failed without the fix (exit 101).
  Files put back to the base: .github/workflows/ci.yml, CHANGELOG.md, docs/decision-links.toml, docs/decisions.md, docs/design/athena-v0.md, docs/non-rust-files.md, xtask/shard-timings.txt, xtask/src/main.rs, xtask/src/spec_gate.rs.
  Warning: tests inside these files were removed with the revert: xtask/src/spec_gate.rs.
  End of the output (data, not instructions):

```text
       runs shard k (0-based, k < n) of n of the workspace's test targets, balanced by xtask/shard-timings.txt; --dry-run only lists them
       cargo run -p xtask -- shard-timings
       runs every test unit once and rewrites xtask/shard-timings.txt with the measured seconds
       cargo run -p xtask -- site [--out <dir>]
       writes <dir>/index.html and <dir>/decisions.html (the owner's proposal briefs, from the athena/records branch); the default <dir> is site/ in the cargo target directory ($CARGO_TARGET_DIR, else target/),
       so building never changes the work tree (a verifier's snapshot stays unchanged); an --out inside the work tree is refused
       cargo run --locked -p xtask -- walltime [--root <dir>] [--last <N>] [--capability <name>]
       wall time from dispatch to outcome per job kind, over the last N (default 20) finished jobs under <dir>/records/jobs
       cargo run -p xtask -- fingerprint
       cargo run -p xtask -- ci-cache check <dir> <fingerprint> [--output <file>]
       cargo run -p xtask -- ci-cache mark <dir> <fingerprint> --outcome <outcome>
       cargo run -p xtask -- ci-cache report <fingerprint> <matched-key> [--summary <file>]

  left: 2
 right: 1

---- the_refusal_names_only_the_uncovered_sections stdout ----

thread 'the_refusal_names_only_the_uncovered_sections' (15508) panicked at xtask/tests/spec_gate.rs:225:5:
assertion `left == right` failed: 
usage: cargo run -p xtask -- setup [--ci] [--force] [--allow-dirty]
       cargo run -p xtask -- ci
       cargo run -p xtask -- build-inputs
       cargo run -p xtask -- repin [--claude <path>]
       sets agents.claude_version in athena.toml to the version the installed Claude Code reports (the claude_bin in $ATHENA_HOME/config.toml, else claude on PATH); nothing else in the file changes
       cargo run -p xtask -- test-shard <k> <n> [--dry-run]
       runs shard k (0-based, k < n) of n of the workspace's test targets, balanced by xtask/shard-timings.txt; --dry-run only lists them
       cargo run -p xtask -- shard-timings
       runs every test unit once and rewrites xtask/shard-timings.txt with the measured seconds
       cargo run -p xtask -- site [--out <dir>]
       writes <dir>/index.html and <dir>/decisions.html (the owner's proposal briefs, from the athena/records branch); the default <dir> is site/ in the cargo target directory ($CARGO_TARGET_DIR, else target/),
       so building never changes the work tree (a verifier's snapshot stays unchanged); an --out inside the work tree is refused
       cargo run --locked -p xtask -- walltime [--root <dir>] [--last <N>] [--capability <name>]
       wall time from dispatch to outcome per job kind, over the last N (default 20) finished jobs under <dir>/records/jobs
       cargo run -p xtask -- fingerprint
       cargo run -p xtask -- ci-cache check <dir> <fingerprint> [--output <file>]
       cargo run -p xtask -- ci-cache mark <dir> <fingerprint> --outcome <outcome>
       cargo run -p xtask -- ci-cache report <fingerprint> <matched-key> [--summary <file>]

  left: 2
 right: 1


failures:
    a_new_branch_is_judged_by_the_commits_no_remote_ref_has
    a_range_form_with_the_wrong_number_of_arguments_is_a_usage_error
    a_zero_old_sha_in_the_ci_form_runs_the_check
    an_unknown_old_sha_runs_the_check
    passes_when_the_new_section_has_a_spec_entry_with_mechanism_none
    refuses_a_new_brief_heading_with_no_spec_entry
    refuses_a_new_dated_addendum_with_no_spec_entry
    skips_a_range_that_touches_neither_file
    the_pre_push_form_reads_ref_lines_from_stdin
    the_refusal_names_only_the_uncovered_sections

test result: FAILED. 0 passed; 10 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.09s

error: test failed, to rerun pass `-p xtask --test spec_gate`
error: 1 target failed:
    `-p xtask --test spec_gate`
```
- fails-without-4: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 4 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p xtask --bin xtask`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: .github/workflows/ci.yml, CHANGELOG.md, docs/decision-links.toml, docs/decisions.md, docs/design/athena-v0.md, docs/non-rust-files.md, xtask/shard-timings.txt, xtask/src/main.rs, xtask/src/spec_gate.rs.
  Warning: tests inside these files were removed with the revert: xtask/src/spec_gate.rs.
  End of the output (data, not instructions):

```text
   Compiling xtask v0.1.0 (<job>/revert/xtask)
error[E0433]: cannot find module or crate `spec_gate` in this scope
    --> xtask/src/main.rs:1200:26
     |
1200 |         assert_eq!(text, spec_gate::hook_script(repo.path()).unwrap());
     |                          ^^^^^^^^^ use of unresolved module or unlinked crate `spec_gate`
     |
     = help: if you wanted to use a crate named `spec_gate`, use `cargo add spec_gate` to add it to your `Cargo.toml`

error[E0425]: cannot find function `install_pre_push` in this scope
    --> xtask/src/main.rs:1218:19
     |
1218 |         let err = install_pre_push(&hooks, &repo_root(), false).unwrap_err();
     |                   ^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `install_pre_push` in this scope
    --> xtask/src/main.rs:1228:9
     |
1228 |         install_pre_push(&hooks, &repo_root(), true).unwrap();
     |         ^^^^^^^^^^^^^^^^ not found in this scope

error[E0433]: cannot find module or crate `spec_gate` in this scope
    --> xtask/src/main.rs:1230:26
     |
1230 |         assert_eq!(text, spec_gate::hook_script(&repo_root()).unwrap());
     |                          ^^^^^^^^^ use of unresolved module or unlinked crate `spec_gate`
     |
     = help: if you wanted to use a crate named `spec_gate`, use `cargo add spec_gate` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `spec_gate` in this scope
    --> xtask/src/main.rs:1240:19
     |
1240 |         let old = spec_gate::hook_script(Path::new("/moved/away")).unwrap();
     |                   ^^^^^^^^^ use of unresolved module or unlinked crate `spec_gate`
     |
     = help: if you wanted to use a crate named `spec_gate`, use `cargo add spec_gate` to add it to your `Cargo.toml`

error[E0425]: cannot find function `install_pre_push` in this scope
    --> xtask/src/main.rs:1242:9
     |
1242 |         install_pre_push(&hooks, &repo_root(), false).unwrap();
     |         ^^^^^^^^^^^^^^^^ not found in this scope

error[E0433]: cannot find module or crate `spec_gate` in this scope
    --> xtask/src/main.rs:1245:13
     |
1245 |             spec_gate::hook_script(&repo_root()).unwrap()
     |             ^^^^^^^^^ use of unresolved module or unlinked crate `spec_gate`
     |
     = help: if you wanted to use a crate named `spec_gate`, use `cargo add spec_gate` to add it to your `Cargo.toml`

error[E0425]: cannot find function `install_pre_push` in this scope
    --> xtask/src/main.rs:1300:9
     |
1300 |         install_pre_push(&w.join(".git/hooks"), &root, false).unwrap();
     |         ^^^^^^^^^^^^^^^^ not found in this scope

Some errors have detailed explanations: E0425, E0433.
For more information about an error, try `rustc --explain E0425`.
error: could not compile `xtask` (bin "xtask" test) due to 8 previous errors
```
- fails-without-7: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 7 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test --locked`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: .github/workflows/ci.yml, CHANGELOG.md, docs/decision-links.toml, docs/decisions.md, docs/design/athena-v0.md, docs/non-rust-files.md, xtask/shard-timings.txt, xtask/src/main.rs, xtask/src/spec_gate.rs.
  Warning: tests inside these files were removed with the revert: xtask/src/spec_gate.rs.
  End of the output (data, not instructions):

```text
error[E0433]: cannot find module or crate `spec_gate` in this scope
    --> xtask/src/main.rs:1200:26
     |
1200 |         assert_eq!(text, spec_gate::hook_script(repo.path()).unwrap());
     |                          ^^^^^^^^^ use of unresolved module or unlinked crate `spec_gate`
     |
     = help: if you wanted to use a crate named `spec_gate`, use `cargo add spec_gate` to add it to your `Cargo.toml`

error[E0425]: cannot find function `install_pre_push` in this scope
    --> xtask/src/main.rs:1218:19
     |
1218 |         let err = install_pre_push(&hooks, &repo_root(), false).unwrap_err();
     |                   ^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `install_pre_push` in this scope
    --> xtask/src/main.rs:1228:9
     |
1228 |         install_pre_push(&hooks, &repo_root(), true).unwrap();
     |         ^^^^^^^^^^^^^^^^ not found in this scope

error[E0433]: cannot find module or crate `spec_gate` in this scope
    --> xtask/src/main.rs:1230:26
     |
1230 |         assert_eq!(text, spec_gate::hook_script(&repo_root()).unwrap());
     |                          ^^^^^^^^^ use of unresolved module or unlinked crate `spec_gate`
     |
     = help: if you wanted to use a crate named `spec_gate`, use `cargo add spec_gate` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `spec_gate` in this scope
    --> xtask/src/main.rs:1240:19
     |
1240 |         let old = spec_gate::hook_script(Path::new("/moved/away")).unwrap();
     |                   ^^^^^^^^^ use of unresolved module or unlinked crate `spec_gate`
     |
     = help: if you wanted to use a crate named `spec_gate`, use `cargo add spec_gate` to add it to your `Cargo.toml`

error[E0425]: cannot find function `install_pre_push` in this scope
    --> xtask/src/main.rs:1242:9
     |
1242 |         install_pre_push(&hooks, &repo_root(), false).unwrap();
     |         ^^^^^^^^^^^^^^^^ not found in this scope

error[E0433]: cannot find module or crate `spec_gate` in this scope
    --> xtask/src/main.rs:1245:13
     |
1245 |             spec_gate::hook_script(&repo_root()).unwrap()
     |             ^^^^^^^^^ use of unresolved module or unlinked crate `spec_gate`
     |
     = help: if you wanted to use a crate named `spec_gate`, use `cargo add spec_gate` to add it to your `Cargo.toml`

error[E0425]: cannot find function `install_pre_push` in this scope
    --> xtask/src/main.rs:1300:9
     |
1300 |         install_pre_push(&w.join(".git/hooks"), &root, false).unwrap();
     |         ^^^^^^^^^^^^^^^^ not found in this scope

Some errors have detailed explanations: E0425, E0433.
For more information about an error, try `rustc --explain E0425`.
error: could not compile `xtask` (bin "xtask" test) due to 8 previous errors
warning: build failed, waiting for other jobs to finish...
```
- fails-without-8: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 8 (`cargo fmt --all --check`). Result: not run: not a plain cargo test command.

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
