# Job 20261221-162315-mpdr: Make the reading a draft; move reader to claude-fable-5-2 at medium

## Request (verbatim)

> Priority: high
> 
> Let later agents correct the reader's first take, and move the reader to the newest model at medium effort.
> 
> Sri on 21 December: "build all five". On roles and the model, earlier: "always keep the bitter lesson in mind. Models will only get better. Don't let out harness hobble Athena. The roles are kinda just there to make sure we're thinking of stuff", and "Too many questions should be tunable. It is just a prompt after all."
> 
> What we see: the reader writes the job's contract in one pass, including a guess at which files will change, and later agents must keep to it even when evidence shows a guess is wrong; jobs then fail on the guess. On 21 December a fix was rejected because "the reading misread the request". When the contract was designed, a person approved each reading; unattended runs removed that person but kept the contract as binding. In a replay of 30 past requests, the newest model at medium effort with a tuned reader prompt kept Sri's goal on all 30, avoided all 5 recorded misreads, guessed cost right on average and asked one question per three jobs; the current reader scored lower. The tuned prompt: split work only on evidence, treat file lists as guesses, record exceptions, send follow-up questions to Sri.
> 
> Wanted: the reading is a draft. Later agents may revise scope, file lists and checks when they show evidence, and the revision is recorded with its reason. The verifier judges against Sri's words and the final revised reading. The reader runs on the newest model at medium effort with the tuned prompt. Judge it by misread rejections and by readings later revised.

## Reading (accepted by the user)

The reading becomes a draft: planner, producer and verifier may revise scope, deliverables and criteria with evidence, each revision recorded with a reason. The verifier judges against Sri's words and the final revised reading. The reader gets the tuned prompt and moves from claude-sonnet-5-5 to claude-fable-5-2 at medium effort (Sri's reply). The audience is Sri, who judges by misread rejections and readings later revised.

Assumptions:
- Code survey: read crates/athena-core/src/reading.rs (reading build and validation, reader model use at line ~707), crates/athena-core/src/verify.rs and admission.rs (deliverable and unlisted-path checks), crates/athena-core/src/introspect.rs and crates/athena-core/tests/model_roster.rs (reader model and effort read from config.models; roster test), crates/athena-cli/tests/budgets.rs and crates/athena-core/src/run_pin_tests.rs (budget line check). The exact diff-versus-deliverables code is to be found by the producer with Grep. Revision records must pass the records validation allow-list: a new record or field needs the AnyRecord/check_record_file round-trip test to cover it.
- Existing code: crates/athena-core/src/reading.rs, crates/athena-core/src/verify.rs, crates/athena-context/prompts/reader.md, crates/athena-cap-change/prompts/producer.md, crates/athena-cap-change/prompts/verifier.md, docs/decisions.md. The criteria extend these and create no parallel mechanism.
- Field meaning: athena.toml:12 models.reader = reader model; athena.toml:20 reader_effort = "medium" (already medium). producer_allowed (athena.toml:15) limits producers only, so claude-fable-5-2 is not added to it. Live value of reader is claude-sonnet-5-5 and changes to claude-fable-5-2.
- Consumers: models.reader is read in crates/athena-core/src/reading.rs:707, crates/athena-core/src/introspect.rs:2403 and crates/athena-core/tests/model_roster.rs:22; the roster test may need claude-fable-5-2 accepted, so the producer must check it.
- Prompt budgets are tight: reader.md has 2 tokens left, producer.md (change) 157, verifier.md (change) 59, planner 12. The tuned reader prompt must replace text, not add to it. If claude-fable-5-2 cannot be run by the installed Claude Code, the job states that in its output and does not silently keep the old model.
- A revision record has fields: what changed, reason, evidence, agent. Existing readings have none and keep today's rules. The revision refusal (empty reason) is new.
- Term ladder: none used. 'Revision' means a recorded change to the reading's scope, deliverables or criteria by a later agent.

## Acceptance criteria

1. [content] crates/athena-context/prompts/reader.md holds the tuned guidance (split work only on evidence, treat file lists as guesses, record exceptions, send follow-up questions to Sri); the diff shows it, and the reader set stays within 2000 tokens with the 'budget reader' line in the system facts doc updated so system_facts_budgets_match_computed passes.
2. [content] crates/athena-cap-change/prompts/producer.md and crates/athena-cap-change/prompts/verifier.md say the reading is a draft: later agents may revise scope, file lists and checks with evidence and a recorded reason; the verifier judges against Sri's words and the final revised reading. The diff shows these lines and the matching budget lines.
3. [content] A revision record (what changed, reason, evidence, agent) is added to the records types and stored with the reading. The diff-versus-deliverables check in crates/athena-core/src accepts a changed path outside the deliverables only when a revision with a non-empty reason covers it, and still refuses it otherwise. The diff shows the new type and the branch.
4. [behavior] New tests run by cargo test show: a revision round-trips with the final reading; an unlisted changed path passes with a covering revision and fails without one; a revision with an empty reason is refused. The unlisted-path test fails on the base commit. Evidence: cargo test output.
5. [behavior] The change refuses more readings in one case (a revision without a reason) and fewer in another (a covered unlisted path); the higher refusal in the first case is intended. Expected 2% of newly refused readings, because existing readings carry no revisions and keep today's rules. Evidence: cargo test output for the refusal tests.
6. [content] athena.toml models.reader is claude-fable-5-2 and models.reader_effort stays "medium"; producer_allowed is unchanged. A new appended entry in docs/decisions.md with a Provenance bullet records the model call and the draft-reading rule, without editing an existing entry. If the installed Claude Code cannot run the model, the job output says so instead of keeping the old model silently.
7. [behavior] Sri can check the reader model: a test in crates/athena-core/tests (the model_roster test or a new one) run by cargo test asserts the effective config has reader claude-fable-5-2 at effort medium and passes; it fails on the base commit.
8. [content] A doc under docs/ tells Sri how to judge the change by two measures, misread rejections and readings later revised, and names the records fields that count each. Sri can read it in the diff.
9. [behavior] cargo fmt --check, cargo clippy --all-targets and cargo test all pass on the final tree (recorded Athena checks on the same tree count).
10. [content] CHANGELOG.md has an Unreleased entry for the draft reading and the reader prompt and model change; the deliverables are the only changed paths.

## Expected deliverables

- crates/athena-context/prompts/reader.md (modify)
- crates/athena-cap-change/prompts/producer.md (modify)
- crates/athena-cap-change/prompts/verifier.md (modify)
- crates/athena-core/src/reading.rs (modify)
- crates/athena-core/src/verify.rs (modify)
- crates/athena-core/src/run_pin_tests.rs (modify)
- crates/athena-core/tests/model_roster.rs (modify)
- crates/athena-data/src/lib.rs (modify)
- docs/system-facts.md (modify)
- athena.toml (modify) (a governance file: allowed because the reading lists it)
- docs/decisions.md (modify)
- docs/design/draft-reading.md (create)
- CHANGELOG.md (modify)

## Out of scope

- Adding claude-fable-5-2 to producer_allowed or changing the producer or verifier models.
- Editing existing entries in docs/decisions.md or anything under records/.
- Changing reader effort away from medium.
- Building automatic revision by agents beyond the record, the check and the prompt wording.

## User defaults that apply

- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: Added cargo fmt, clippy and test criteria and new tests for revisions.
- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Added a doc criterion for Sri's two measures, misread rejections and readings later revised.
- mechanism: Rules that matter are enforced by mechanism, or explicitly marked prose-only. Here: The revision rule is enforced in the deliverable check with tests, not prose only.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: Behavior criteria name cargo test runs that fail on the base commit.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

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

45 more qualifying classes are left out.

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

- path: <state>/jobs/20261221-162315-mpdr/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261221-162315-mpdr/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## What the verifier sees

The verifier sees only the candidate diff, in a fresh snapshot. It does not see your commands, output, or reasoning. Evidence for a behavior criterion must cite commands the verifier can run itself in that snapshot; your own git status and git diff runs do not count as evidence. Commit hashes made during verification do not exist in the real history, so never pin or cite a commit hash made during verification in code, docs, or design-revision text (BRIEF.md included); describe the content instead. The one exception is the pinned instance: when the brief has a "Pinned source" section, cite its url, ref and SHA as given.

## Make your evidence checkable

Every acceptance criterion must be checkable from the snapshot, the diff or the commands the verifier runs, never from the producer's report or change description, which the verifier does not see. Prefer a test in your change that shows the property. Add a new file for evidence only when a deliverable or a criterion names it. Your report is still where you state what you ran or read; the rule only means the verifier does not rely on it. If a criterion can be shown only from your report, report it unmet and begin its evidence with `not checkable by the verifier`; do not invent a file.

## How the verifier checks each criterion

The verifier sees only the diff and the commands it runs itself. Before you report, check each criterion yourself the way its line below says, and give that evidence in its criteria_check entry. This is guidance: nothing here refuses or holds your work.

Criterion 1: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 2: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 3: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 4: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 5: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 6: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 7: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 8: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 9: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 10: a named file or diff line: cite the path, and the diff line, that shows it.

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

crates/athena-context/prompts/reader.md holds the tuned guidance (split work only on evidence, treat file lists as guesses, record exceptions, send follow-up questions to Sri); the diff shows it, and the reader set stays within 2000 tokens with the 'budget reader' line in the system facts doc updated so system_facts_budgets_match_computed passes.
crates/athena-cap-change/prompts/producer.md and crates/athena-cap-change/prompts/verifier.md say the reading is a draft: later agents may revise scope, file lists and checks with evidence and a recorded reason; the verifier judges against Sri's words and the final revised reading. The diff shows these lines and the matching budget lines.
A revision record (what changed, reason, evidence, agent) is added to the records types and stored with the reading. The diff-versus-deliverables check in crates/athena-core/src accepts a changed path outside the deliverables only when a revision with a non-empty reason covers it, and still refuses it otherwise. The diff shows the new type and the branch.
New tests run by cargo test show: a revision round-trips with the final reading; an unlisted changed path passes with a covering revision and fails without one; a revision with an empty reason is refused. The unlisted-path test fails on the base commit. Evidence: cargo test output.
The change refuses more readings in one case (a revision without a reason) and fewer in another (a covered unlisted path); the higher refusal in the first case is intended. Expected 2% of newly refused readings, because existing readings carry no revisions and keep today's rules. Evidence: cargo test output for the refusal tests.
athena.toml models.reader is claude-fable-5-2 and models.reader_effort stays "medium"; producer_allowed is unchanged. A new appended entry in docs/decisions.md with a Provenance bullet records the model call and the draft-reading rule, without editing an existing entry. If the installed Claude Code cannot run the model, the job output says so instead of keeping the old model silently.
Sri can check the reader model: a test in crates/athena-core/tests (the model_roster test or a new one) run by cargo test asserts the effective config has reader claude-fable-5-2 at effort medium and passes; it fails on the base commit.
A doc under docs/ tells Sri how to judge the change by two measures, misread rejections and readings later revised, and names the records fields that count each. Sri can read it in the diff.
cargo fmt --check, cargo clippy --all-targets and cargo test all pass on the final tree (recorded Athena checks on the same tree count).
CHANGELOG.md has an Unreleased entry for the draft reading and the reader prompt and model change; the deliverables are the only changed paths.

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
