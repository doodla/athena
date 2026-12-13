# Job 20261213-143611-n4t5: Hold items whose reading is refused twice and move on

## Request (verbatim)

> try again on 20261213-123530-7zzm

## Reading (accepted by the user)

Retry of job 20261213-123530-7zzm (dispatched, never verified, no findings or candidate recorded, so nothing is kept and the full scope is redone). When a reading rule such as Timeline refuses an item's reading twice, the drain holds the item with the refusal reason and continues. It never stops with "budget spent" for this, `athena status` shows the held item and reason, and the reader's brief carries the full text of every refusing rule. Audience: the operator of `athena drain` and `athena status`, and the reader agent.

Assumptions:
- Job 20261213-123530-7zzm: no findings and no candidate were recorded, so there is nothing to fix or keep. The earlier reading's scope is redone in full, with the same deliverables and out_of_scope as that job. No file is kept from it and none is excluded, since its candidate changed none.
- Code survey: read crates/athena-cli/src/drain.rs. Its module docs have the 'two attempts that did not land is held' bullet (around line 54). Steps::held and held_reason (around lines 769 and 2059) feed the drain, and the planning pass collects refusals in plan.refused (around line 2404). Stop::BudgetSpent is defined around line 1057. A test at about line 6896 shows a refused reading is read twice. crates/athena-core/src/reading.rs and reading/surveys.rs hold the Timeline rule and the other refusing rules. status.rs and crates/athena-cli/src/display.rs render status. No record or data file is added, so check_record_file and AnyRecord are not involved. The stop reason is measured directly from the Report's stop field.
- Environment: none. The work is local code and tests, with no CI workflow, push or records read.
- Field meaning: no existing field, record key or config key is reused with a new meaning. The held reason reuses the documented Steps::held (item, reason) pair.
- The refused-twice hold reuses the existing held-item path and display, so the status line is the same shape as for an item that failed twice.
- Reader prompt files are untouched because the reader prompt has 2 tokens of headroom. The rule text goes into the brief from Rust code in reading.rs and surveys.rs.
- No reading rule is added or tightened, so no refusal-rate figure applies.

## Acceptance criteria

1. [behavior] A new test in crates/athena-cli/tests/drain.rs (or the drain.rs unit tests) has a queue whose first item's reading is refused twice by the Timeline rule. It shows the later items are read and run, and it fails on the unchanged drain. Run `cargo test -p athena-cli`.
2. [behavior] A drain test for the refused-twice case with spend below the budget asserts the report's stop reason is not Stop::BudgetSpent ('budget spent') and the run is not ended early. Run `cargo test -p athena-cli`.
3. [behavior] A test shows the held item and its recorded refusal reason appear in the `athena status` output and the drain report line, and fails if the reason is dropped. Run `cargo test`.
4. [behavior] A test in crates/athena-core shows the reader's brief contains the full Timeline rule text and the text of every other rule that can refuse a reading. Run `cargo test -p athena-core`.
5. [behavior] Items that fail twice, or whose reader gives no reading twice, behave as before: the existing drain tests pass under `cargo test`. Run `cargo clippy --all-targets` (clean) and `cargo fmt --check`.
6. [content] The drain module docs in crates/athena-cli/src/drain.rs describe the new held-on-refusal rule next to the 'two attempts that did not land is held' bullet.
7. [content] CHANGELOG.md has a new entry describing the hold-on-twice-refused behavior, the status display and the brief change.

## Expected deliverables

- crates/athena-cli/src/drain.rs (modify)
- crates/athena-core/src/reading.rs (modify)
- crates/athena-core/src/reading/surveys.rs (modify)
- crates/athena-core/src/status.rs (modify)
- crates/athena-cli/src/display.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- CHANGELOG.md (modify)

## Out of scope

- Adding or tightening any reading rule
- Changing how items that fail twice for other reasons are handled
- Editing records/ or docs/decisions.md entries
- Changing reader prompt files (no token headroom)
- Changes to athena.toml, defaults.toml or workflows

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criteria check the drain processing later items, the stop reason and the status output, not that code exists.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: Tests added; cargo test, clippy and fmt --check are criteria.
- small: Prefer one focused change; size is a design choice, not a wish list. Here: One focused change reusing the existing held path.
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

- path: <state>/jobs/20261213-143611-n4t5/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261213-143611-n4t5/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## What the verifier sees

The verifier sees only the candidate diff, in a fresh snapshot. It does not see your commands, output, or reasoning. Evidence for a behavior criterion must cite commands the verifier can run itself in that snapshot; your own git status and git diff runs do not count as evidence. Commit hashes made during verification do not exist in the real history, so never pin or cite a commit hash made during verification in code, docs, or design-revision text (BRIEF.md included); describe the content instead. The one exception is the pinned instance: when the brief has a "Pinned source" section, cite its url, ref and SHA as given.

## Make your evidence checkable

Every acceptance criterion must be checkable from the snapshot, the diff or the commands the verifier runs, never from the producer's report or change description, which the verifier does not see. Prefer a test in your change that shows the property. Add a new file for evidence only when a deliverable or a criterion names it. Your report is still where you state what you ran or read; the rule only means the verifier does not rely on it. If a criterion can be shown only from your report, report it unmet and begin its evidence with `not checkable by the verifier`; do not invent a file.

## How the verifier checks each criterion

The verifier sees only the diff and the commands it runs itself. Before you report, check each criterion yourself the way its line below says, and give that evidence in its criteria_check entry. This is guidance: nothing here refuses or holds your work.

Criterion 1: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 2: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 3: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 4: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 5: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 6: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 7: a named file or diff line: cite the path, and the diff line, that shows it.

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

A new test in crates/athena-cli/tests/drain.rs (or the drain.rs unit tests) has a queue whose first item's reading is refused twice by the Timeline rule. It shows the later items are read and run, and it fails on the unchanged drain. Run `cargo test -p athena-cli`.
A drain test for the refused-twice case with spend below the budget asserts the report's stop reason is not Stop::BudgetSpent ('budget spent') and the run is not ended early. Run `cargo test -p athena-cli`.
A test shows the held item and its recorded refusal reason appear in the `athena status` output and the drain report line, and fails if the reason is dropped. Run `cargo test`.
A test in crates/athena-core shows the reader's brief contains the full Timeline rule text and the text of every other rule that can refuse a reading. Run `cargo test -p athena-core`.
Items that fail twice, or whose reader gives no reading twice, behave as before: the existing drain tests pass under `cargo test`. Run `cargo clippy --all-targets` (clean) and `cargo fmt --check`.
The drain module docs in crates/athena-cli/src/drain.rs describe the new held-on-refusal rule next to the 'two attempts that did not land is held' bullet.
CHANGELOG.md has a new entry describing the hold-on-twice-refused behavior, the status display and the brief change.

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
