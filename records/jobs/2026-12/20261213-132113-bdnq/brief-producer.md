# Job 20261213-132113-bdnq: Fix drain stopping 'budget spent' after a reading is refused twice

## Request (verbatim)

> The drain counts each request's full possible cost against the run's budget, so refused readings leave too little headroom. I'm retrying with a $100 cap for this run, though actual spend today is only about $3.
> 
> File it.
> 
> Source: Sri, 2026-12-13, quoting a status message (BRIEF.md addendum 2026-12-13, 'The drain's budget stop'). The quoted cause is a guess the $100 run disproved: that run also stopped as 'budget spent' with $0.39 of $100 spent, right after one request's reading was refused twice. Related: introspection 20261213-114854-1x7n and job 20261213-123530-7zzm.

## Reading (accepted by the user)

File the root-cause fix for the drain stopping as "budget spent" with $0.39 of a $100 budget spent right after one item's reading was refused twice (retrying job 20261213-123530-7zzm, which had no candidate). The drain must stop for budget only when spend plus the next call's cap really exceeds the budget; a refused reading must not leave a held cap or end the run.

Assumptions:
- Goal and audience: the operator (Sri) who starts drain runs with --budget and reads the stop reason; the drain must stop 'budget spent' only when the budget truly cannot cover the next call. The $100 cap is a command-line choice, not a change.
- Code survey: read crates/athena-cli/src/drain.rs: the entry point is drain / drain_concurrent; run_job (about lines 1610-1720) holds caps.read + caps.run, releases them after the read, adds the read cost, then checks fits(caps.run) and returns RunStep::Budget; ItemEnd::Budget (about line 2736) passes the item over and calls set_stop(Stop::BudgetSpent); read_ahead_pump (about line 2928) holds caps.read around Steps::read, and a refused reading goes through RunStep::Unread/ItemEnd handling. The quoted cause (full possible cost counted against the budget) is a guess the $100 run disproved, so the producer must find the path that ends in BudgetSpent after two refused readings by a test that reproduces it (crates/athena-cli/tests/drain.rs, and the unit tests in drain.rs using Stub/World), not assume it. The change adds no record or data file, so check_record_file and AnyRecord are not touched. Spend is measured directly through the budget's spent() value in the Report, not a stand-in.
- The previous job 20261213-123530-7zzm ended dispatched, with no candidate, no verification and no findings, so there is no prior work to keep or drop: no file it changed is kept, and this job starts again from the repository. Its allowed scope (drain.rs, reading.rs, surveys.rs, status.rs, display.rs, tests/drain.rs, CHANGELOG.md) is narrowed here to the files listed as deliverables; reading.rs, surveys.rs and status.rs are excluded below because the fault is in the drain's budget accounting, not in a measure.
- Field meaning: no field, record key or config key is reused or added; Stop::BudgetSpent keeps its documented meaning at crates/athena-cli/src/drain.rs:1124 ('spend plus the next model call's cap would exceed the budget; the rest stays queued').
- No governance file (athena.toml, defaults.toml, workflows) needs to change: the budget is the --budget argument.
- The refused-twice item should be passed over like other items that fail twice, as the drain already documents, and the batch should go on.

## Acceptance criteria

1. [behavior] Run `cargo test -p athena-cli --test drain`: a new test builds a drain with a $100 budget in which one item's reading is refused twice and a second item is queued. It asserts the report's stop is not Stop::BudgetSpent, spent stays far below the budget, the refused item is passed over, and the second item is read and run. The test fails on the code before the change.
2. [behavior] Run `cargo test -p athena-cli`: the existing budget tests still pass, including read_ahead_must_fit_the_budget and the tests at about drain.rs lines 5245-5273 that expect Stop::BudgetSpent when spend plus the next cap really exceeds the budget, so a true budget stop still happens.
3. [behavior] Run `cargo test -p athena-cli` on the concurrent path (drain_concurrent with read-ahead): a test with two refused readings of one item under a large budget leaves no cap held, shown by the budget's held amount returning to zero and a later item still starting.
4. [content] The diff to crates/athena-cli/src/drain.rs removes the cause that ended the run as BudgetSpent after a refused reading, and its doc comment on Stop::BudgetSpent and the 'budget spent' line in crates/athena-cli/src/main.rs, if reworded, still match the behavior.
5. [content] CHANGELOG.md has an entry naming the drain's budget stop after a refused reading and citing job 20261213-123530-7zzm as the retried job.
6. [behavior] Run `cargo clippy --all-targets` and `cargo fmt --check`; Athena's recorded passing checks on the final tree are accepted as evidence (D115).
7. [content] The change adds no reading rule or refusal rule, so it does not refuse more readings: expected 0% of newly refused readings. It changes no file under records/ and no entry of docs/decisions.md.

## Expected deliverables

- crates/athena-cli/src/drain.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- CHANGELOG.md (modify)
- crates/athena-cli/src/display.rs (modify)
- crates/athena-cli/src/main.rs (modify)

## Out of scope

- Adding or tightening any reading rule
- Changing how items that fail twice for other reasons are handled
- Editing records/ or docs/decisions.md entries
- Changing reader prompt files (no token headroom)
- Changes to athena.toml, defaults.toml or workflows
- crates/athena-core/src/reading.rs, crates/athena-core/src/reading/surveys.rs and crates/athena-core/src/status.rs: job 20261213-123530-7zzm's allowed scope listed them, but it left no candidate and the fault is in the drain
- Changing the cost caps themselves or counting a request's possible cost differently

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: The criteria check that the drain keeps going after two refused readings and still stops when the budget really is short.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The producer reproduces the stop and fixes its cause, not the quoted guess.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: New drain tests plus cargo test, clippy and fmt checks.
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

- path: <state>/jobs/20261213-132113-bdnq/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261213-132113-bdnq/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## What the verifier sees

The verifier sees only the candidate diff, in a fresh snapshot. It does not see your commands, output, or reasoning. Evidence for a behavior criterion must cite commands the verifier can run itself in that snapshot; your own git status and git diff runs do not count as evidence. Commit hashes made during verification do not exist in the real history, so never pin or cite a commit hash made during verification in code, docs, or design-revision text (BRIEF.md included); describe the content instead. The one exception is the pinned instance: when the brief has a "Pinned source" section, cite its url, ref and SHA as given.

## Make your evidence checkable

Every acceptance criterion must be checkable from the snapshot, the diff or the commands the verifier runs, never from the producer's report or change description, which the verifier does not see. Prefer a test in your change that shows the property. Add a new file for evidence only when a deliverable or a criterion names it. Your report is still where you state what you ran or read; the rule only means the verifier does not rely on it. If a criterion can be shown only from your report, report it unmet and begin its evidence with `not checkable by the verifier`; do not invent a file.

## How the verifier checks each criterion

The verifier sees only the diff and the commands it runs itself. Before you report, check each criterion yourself the way its line below says, and give that evidence in its criteria_check entry. This is guidance: nothing here refuses or holds your work.

Criterion 1: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 2: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 3: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 4: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 5: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 6: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 7: a named file or diff line: cite the path, and the diff line, that shows it.

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

Run `cargo test -p athena-cli --test drain`: a new test builds a drain with a $100 budget in which one item's reading is refused twice and a second item is queued. It asserts the report's stop is not Stop::BudgetSpent, spent stays far below the budget, the refused item is passed over, and the second item is read and run. The test fails on the code before the change.
Run `cargo test -p athena-cli`: the existing budget tests still pass, including read_ahead_must_fit_the_budget and the tests at about drain.rs lines 5245-5273 that expect Stop::BudgetSpent when spend plus the next cap really exceeds the budget, so a true budget stop still happens.
Run `cargo test -p athena-cli` on the concurrent path (drain_concurrent with read-ahead): a test with two refused readings of one item under a large budget leaves no cap held, shown by the budget's held amount returning to zero and a later item still starting.
The diff to crates/athena-cli/src/drain.rs removes the cause that ended the run as BudgetSpent after a refused reading, and its doc comment on Stop::BudgetSpent and the 'budget spent' line in crates/athena-cli/src/main.rs, if reworded, still match the behavior.
CHANGELOG.md has an entry naming the drain's budget stop after a refused reading and citing job 20261213-123530-7zzm as the retried job.
Run `cargo clippy --all-targets` and `cargo fmt --check`; Athena's recorded passing checks on the final tree are accepted as evidence (D115).
The change adds no reading rule or refusal rule, so it does not refuse more readings: expected 0% of newly refused readings. It changes no file under records/ and no entry of docs/decisions.md.

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
