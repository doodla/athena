# Job 20261215-011144-342q: Let drain start calls until actual spend reaches the budget

## Request (verbatim)

> try again on 20261214-225903-mtq2

## Reading (accepted by the user)

Retry of job 20261214-225903-mtq2 (rejected, never verified, no findings, no candidate kept). I read "the budget" as the `athena drain --budget` limit: a call is refused today when spend plus its cap exceeds the budget, so drain stops with money left. Change it so a call may start while spend is below the budget, and drain stops as "budget spent" only once spend reaches it. The audience is the person running drain.

Assumptions:
- Previous job 20261214-225903-mtq2: no findings and no changed files were recorded, so nothing is carried over. This retry starts from the base and keeps that job's deliverables. Its out_of_scope items stay: the per-job [budget] job_usd 'budget short' hold and the per-role caps in athena.toml, edits to existing docs/decisions.md entries or records/, and prompt files.
- Code survey: read crates/athena-cli/src/drain.rs. `Budget::fits` (line ~386) is spent+held+cap<=total. `Budget::room` (~392) returns Fits, Wait (spent+cap<=total but held beside it), or Short (spent+cap>total). Short ends the run as Stop::BudgetSpent at the call sites around lines 1721, 2707, 2749, 2922, 3036 and 3493. Existing tests are near lines 5231, 5745, 5765 and 7498. crates/athena-core/src/admission.rs mentions budget 12 times, so I checked it for the same rule. No record or data file is added, so there is no record-validation concern.
- Design: new rule. A call may start if spent+held+cap<=total, or if nothing is in flight (held==0) and spent<total. When spent<total but caps are held beside it and the sum would exceed total, the result is Room::Wait. Room::Short applies only when spent>=total. So concurrent workers never start past the total beside in-flight calls. The cap still bounds a single call's overshoot.
- Field meaning: Budget.total is the --budget value in USD and `spent` is the actual cost added by Budget::add. Neither is reused for a new purpose.
- The change makes drain refuse fewer calls, not more, so no refusal-rate criterion is needed. Config: athena.toml and defaults.toml are not changed.
- admission.rs is kept as a possible deliverable in case it holds a matching pre-check of spend+cap against the budget. If it does not, it stays unchanged.

## Acceptance criteria

1. [content] In crates/athena-cli/src/drain.rs, Budget::fits and Budget::room let a call start when spent < total and nothing is in flight, even if spent+cap > total. Room::Short applies only once spent >= total. The module docs, the Room docs and the Stop::BudgetSpent notes describe the new rule. Check with git diff.
2. [behavior] A test in drain.rs or crates/athena-cli/tests/budgets.rs shows a drain with budget 1.00 and spent 0.60 starts a call capped at 0.80, and then ends as 'budget spent' once spend reaches 1.00. It fails on the old Budget::room. Run `cargo test -p athena-cli`.
3. [behavior] A test shows that with spent < total and held caps in flight, a call whose cap would pass the total beside them gets Room::Wait. It starts only after the in-flight calls end, and never beside them past the total. Run `cargo test -p athena-cli`.
4. [behavior] Existing budget and drain tests that asserted the old stop (spend+cap>budget) are updated to the new rule. `cargo test` passes, `cargo clippy --all-targets` is clean and `cargo fmt --check` passes.
5. [content] A new appended entry in docs/decisions.md records the change with a Provenance bullet, and existing entries are not edited. CHANGELOG.md lists the change.

## Expected deliverables

- crates/athena-cli/src/drain.rs (modify)
- crates/athena-cli/tests/budgets.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- docs/decisions.md (modify)
- CHANGELOG.md (modify)
- crates/athena-core/src/admission.rs (modify)

## Out of scope

- The per-job [budget] job_usd 'budget short' hold and the per-role caps in athena.toml.
- Editing existing entries in docs/decisions.md or anything under records/.
- Prompt files.
- athena.toml, defaults.toml and workflow files.

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criteria check drain starting a call and then stopping at the budget, run with cargo test.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: cargo test, clippy and fmt --check must pass.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The fix changes the admission rule in Budget::fits and Budget::room, not one call site.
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

- path: <state>/jobs/20261215-011144-342q/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261215-011144-342q/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## What the verifier sees

The verifier sees only the candidate diff, in a fresh snapshot. It does not see your commands, output, or reasoning. Evidence for a behavior criterion must cite commands the verifier can run itself in that snapshot; your own git status and git diff runs do not count as evidence. Commit hashes made during verification do not exist in the real history, so never pin or cite a commit hash made during verification in code, docs, or design-revision text (BRIEF.md included); describe the content instead. The one exception is the pinned instance: when the brief has a "Pinned source" section, cite its url, ref and SHA as given.

## Make your evidence checkable

Every acceptance criterion must be checkable from the snapshot, the diff or the commands the verifier runs, never from the producer's report or change description, which the verifier does not see. Prefer a test in your change that shows the property. Add a new file for evidence only when a deliverable or a criterion names it. Your report is still where you state what you ran or read; the rule only means the verifier does not rely on it. If a criterion can be shown only from your report, report it unmet and begin its evidence with `not checkable by the verifier`; do not invent a file.

## How the verifier checks each criterion

The verifier sees only the diff and the commands it runs itself. Before you report, check each criterion yourself the way its line below says, and give that evidence in its criteria_check entry. This is guidance: nothing here refuses or holds your work.

Criterion 1: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 2: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 3: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 4: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 5: a named file or diff line: cite the path, and the diff line, that shows it.

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

In crates/athena-cli/src/drain.rs, Budget::fits and Budget::room let a call start when spent < total and nothing is in flight, even if spent+cap > total. Room::Short applies only once spent >= total. The module docs, the Room docs and the Stop::BudgetSpent notes describe the new rule. Check with git diff.
A test in drain.rs or crates/athena-cli/tests/budgets.rs shows a drain with budget 1.00 and spent 0.60 starts a call capped at 0.80, and then ends as 'budget spent' once spend reaches 1.00. It fails on the old Budget::room. Run `cargo test -p athena-cli`.
A test shows that with spent < total and held caps in flight, a call whose cap would pass the total beside them gets Room::Wait. It starts only after the in-flight calls end, and never beside them past the total. Run `cargo test -p athena-cli`.
Existing budget and drain tests that asserted the old stop (spend+cap>budget) are updated to the new rule. `cargo test` passes, `cargo clippy --all-targets` is clean and `cargo fmt --check` passes.
A new appended entry in docs/decisions.md records the change with a Provenance bullet, and existing entries are not edited. CHANGELOG.md lists the change.

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
