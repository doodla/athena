# Job 20261215-234447-rgrd: Stop refusing readings over phrasing-only checks (retry of t3ht)

## Request (verbatim)

> try again on 20261215-194647-t3ht

## Reading (accepted by the user)

Retry of job 20261215-194647-t3ht (rejected, never verified, no findings, no candidate files). I read the request as: the reading checks that refuse only for missing phrasing (`check_code_survey`, `check_defined_terms`) should stop blocking work, while checks on real invariants stay. Audience: the owner, who sees readings refused for wording.

Assumptions:
- Job 20261215-194647-t3ht addressed: it recorded no findings and no changed files, so nothing is kept from its candidate. Its work is redone from the base, with a narrower scope. Its listed deliverable crates/athena-context/prompts/reader.md is dropped because the reader prompt has 2 tokens of headroom. Its other deliverables are kept, with refusal_corpus.rs and docs/decisions.md as before.
- Goal and audience: the owner, and anyone whose job is refused by a reading check, want work to land unless a check guards a real invariant. 'Arbitrary' means a check that tests only the phrasing of a reading, such as a required `Code survey:` or `Term ladder:` assumption prefix.
- Code survey: I read crates/athena-core/src/reading/surveys.rs (`check_code_survey` at line 199 and `check_criteria_evidence`), crates/athena-core/src/reading/terms.rs (`check_defined_terms` at line 272), crates/athena-core/src/reading/checks.rs, crates/athena-core/src/reading/replay.rs (`check_reading_text`, the entry point that runs the checks in order) and crates/athena-core/src/reading.rs (the checks and their source-text tests). The change is direct: a reading that fails only these two checks must now pass `check_reading_text`. The records allow-list is not touched, because no record or data file is added under crates/.
- The two phrasing-only checks are downgraded to non-blocking: they pass the reading and produce a warning or nothing. Checks on a real invariant stay refusing: `check_prior_result_and_scope`, `check_governance_coverage`, `check_criteria_evidence`, `check_scope_limit`, `check_records_measure`, `check_environment_reach` and the secret and personal-data checks.
- Several source-text tests in reading.rs read the source of these checks (for example `.split("pub fn check_code_survey")`). They must be updated with the change.
- Existing code: crates/athena-core/src/reading/surveys.rs, crates/athena-core/src/reading/terms.rs and crates/athena-core/tests/refusal_corpus.rs are extended, not replaced.
- Consumers: none found outside crates/athena-core and docs/. No athena.toml or defaults.toml change is needed, because the checks are code-only.
- This loosens refusal. The refusal rate is expected to fall, so the newly refused readings are expected at 0%.

## Acceptance criteria

1. [behavior] Run `cargo test`. It passes, including the new tests in crates/athena-core/tests/refusal_corpus.rs. Those tests show that a code reading with a behavior criterion and no `Code survey:` assumption, and a reading that uses a structural term without a `Term ladder:` assumption, are no longer refused by `check_reading_text`.
2. [behavior] Run `cargo test`. A new test shows that a reading refused for a real invariant still fails. Examples: a missing prior-job scope under `check_prior_result_and_scope`, and an unlisted governance file under `check_governance_coverage`.
3. [behavior] Run `cargo clippy`. It is clean.
4. [behavior] Run `cargo fmt --check`. It is clean.
5. [content] The diff of crates/athena-core/src/reading/surveys.rs and crates/athena-core/src/reading/terms.rs shows `check_code_survey` and `check_defined_terms` no longer returning an error for a missing phrasing prefix. The diff does not touch the secret and personal-data checks or crates/athena-gate.
6. [content] The diff of crates/athena-core/src/reading.rs updates the source-text tests so they match the relaxed checks, and removes no test of a real-invariant check.
7. [content] docs/decisions.md has a new appended entry with a Provenance bullet. It names the relaxed checks and why, and no existing entry is edited. Any docs that state these checks as enforced are updated to say they no longer refuse.
8. [content] CHANGELOG.md records the job. The deliverables are the only files changed, and athena.toml, defaults.toml and records/ are untouched.
9. [content] Expected 0% of newly refused readings, because the change only loosens refusal.

## Expected deliverables

- crates/athena-core/src/reading/surveys.rs (modify)
- crates/athena-core/src/reading/terms.rs (modify)
- crates/athena-core/src/reading.rs (modify)
- crates/athena-core/tests/refusal_corpus.rs (modify)
- docs/decisions.md (modify)
- CHANGELOG.md (modify)
- crates/athena-core/src/reading/replay.rs (modify)

## Out of scope

- Landing and history checks in crates/athena-gate (history, attribution, invariant)
- Secret and personal-data checks
- athena.toml and defaults.toml changes
- Edits to records/ or existing entries of docs/decisions.md
- crates/athena-context/prompts/reader.md, which has no token headroom (dropped from the earlier attempt's deliverables)
- Relaxing check_prior_result_and_scope, check_governance_coverage, check_criteria_evidence, check_scope_limit, check_records_measure or check_environment_reach

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: The criteria run tests that show a formally deficient reading is accepted and a real-invariant failure is still refused.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: Criteria require cargo test to pass and clippy and fmt --check to be clean.
- verified: Done means independently verified, and user-facing behavior is verified by exercising it. Here: Behavior criteria name commands the verifier can run.
- small: Prefer one focused change; size is a design choice, not a wish list. Here: Scoped to two phrasing-only checks, not all checks.
- strangers: Code, commits, docs, and records are written for an outside reader. Here: A new appended decision with a Provenance bullet records the reason.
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

38 more qualifying classes are left out.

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

- path: <state>/jobs/20261215-234447-rgrd/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261215-234447-rgrd/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## What the verifier sees

The verifier sees only the candidate diff, in a fresh snapshot. It does not see your commands, output, or reasoning. Evidence for a behavior criterion must cite commands the verifier can run itself in that snapshot; your own git status and git diff runs do not count as evidence. Commit hashes made during verification do not exist in the real history, so never pin or cite a commit hash made during verification in code, docs, or design-revision text (BRIEF.md included); describe the content instead. The one exception is the pinned instance: when the brief has a "Pinned source" section, cite its url, ref and SHA as given.

## Make your evidence checkable

Every acceptance criterion must be checkable from the snapshot, the diff or the commands the verifier runs, never from the producer's report or change description, which the verifier does not see. Prefer a test in your change that shows the property. Add a new file for evidence only when a deliverable or a criterion names it. Your report is still where you state what you ran or read; the rule only means the verifier does not rely on it. If a criterion can be shown only from your report, report it unmet and begin its evidence with `not checkable by the verifier`; do not invent a file.

## How the verifier checks each criterion

The verifier sees only the diff and the commands it runs itself. Before you report, check each criterion yourself the way its line below says, and give that evidence in its criteria_check entry. This is guidance: nothing here refuses or holds your work.

Criterion 1: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 2: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 3: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 4: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 5: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 6: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 7: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 8: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 9: a named file or diff line: cite the path, and the diff line, that shows it.

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

Run `cargo test`. It passes, including the new tests in crates/athena-core/tests/refusal_corpus.rs. Those tests show that a code reading with a behavior criterion and no `Code survey:` assumption, and a reading that uses a structural term without a `Term ladder:` assumption, are no longer refused by `check_reading_text`.
Run `cargo test`. A new test shows that a reading refused for a real invariant still fails. Examples: a missing prior-job scope under `check_prior_result_and_scope`, and an unlisted governance file under `check_governance_coverage`.
Run `cargo clippy`. It is clean.
Run `cargo fmt --check`. It is clean.
The diff of crates/athena-core/src/reading/surveys.rs and crates/athena-core/src/reading/terms.rs shows `check_code_survey` and `check_defined_terms` no longer returning an error for a missing phrasing prefix. The diff does not touch the secret and personal-data checks or crates/athena-gate.
The diff of crates/athena-core/src/reading.rs updates the source-text tests so they match the relaxed checks, and removes no test of a real-invariant check.
docs/decisions.md has a new appended entry with a Provenance bullet. It names the relaxed checks and why, and no existing entry is edited. Any docs that state these checks as enforced are updated to say they no longer refuse.
CHANGELOG.md records the job. The deliverables are the only files changed, and athena.toml, defaults.toml and records/ are untouched.
Expected 0% of newly refused readings, because the change only loosens refusal.

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
