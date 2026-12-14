# Job 20261108-042144-xyt5: Gate pushes and main CI on spec coverage when BRIEF.md or spec.toml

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

37 more qualifying classes are left out.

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

- path: <state>/jobs/20261108-042144-xyt5/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261108-042144-xyt5/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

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
Criterion 5: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 6: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 7: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 8: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 9: a named file or diff line: cite the path, and the diff line, that shows it.

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

Refusal names the section: a new integration test in xtask/tests/spec_gate.rs appends a BRIEF.md heading with body text, and no spec entry for it, to a temporary copy of the repository. It asserts that `spec-gate` exits non-zero and that its output contains the new heading's name. Run `cargo test -p xtask --test spec_gate`.
The same BRIEF.md edit plus a docs/spec.toml requirement that sources that heading, with `mechanism = "none"`, an owner and a measure, makes `spec-gate` exit 0 in the same test file. Run `cargo test -p xtask --test spec_gate`.
A range that touches neither BRIEF.md nor docs/spec.toml skips the check: the test asserts exit 0, a skip message, and that the spec test was not run (the temporary repository is deliberately broken in a way only the spec test would catch). Run `cargo test -p xtask --test spec_gate`.
Setup installs the hook: a test in xtask/tests/ or xtask/src/main.rs unit tests runs `install_hooks` on a temporary repository, asserts that `pre-push` exists, is executable and invokes `spec-gate`, and that a foreign pre-push hook is left alone without `--force`. Run `cargo test -p xtask`.
xtask/src/main.rs `install_hooks` installs `pre-push` alongside `pre-commit` and `commit-msg`. xtask/src/spec_gate.rs holds the changed-path decision as a pure function, and `spec-gate` is registered in the subcommand match.
.github/workflows/ci.yml runs `cargo run -p xtask -- spec-gate` as a step, on pushes to main only, after `./setup.sh --ci`. It keeps the read-only token and the SHA-pinned actions, and it makes no write. xtask/tests/policy.rs and xtask/tests/ci_shards.rs still pass.
No unrelated behavior changes. Run `cargo test` and check that every pre-existing test passes, including xtask/tests/spec.rs, whose real-spec tests still pass on the unchanged BRIEF.md and docs/spec.toml.
Run `cargo fmt --check`, then `cargo clippy --all-targets -- -D warnings`, then `cargo test`: all three pass, per the tested default or a recorded Athena check on the same tree (D115).
CHANGELOG.md has a new entry for the pre-push and CI spec gate. The outcome-check is that a hand edit to BRIEF.md with no spec entry now fails before push with the section named, instead of failing three jobs later.

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
