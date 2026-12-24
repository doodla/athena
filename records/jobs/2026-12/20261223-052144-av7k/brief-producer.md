# Job 20261223-052144-av7k: Match decisions that cite a changed file by basename, not path only

## Request (verbatim)

> Priority: high
> 
> Fix the root cause of a repeated failure: The decision log is prose, and nothing links a decision to the code or behavior it governs. The prod
> 
> The same cause has produced failures in more than one job. Find the cause where it originates and fix it there, so the whole class is prevented; do not work around one instance.
> 
> First ask what information the failing stage lacked, and change the code so that information is given to it: in its brief, in the system facts it is shown, or in the inputs its reader receives. Prefer this over any rule that refuses work.
> 
> A refusal rule is allowed only when giving the stage that information cannot prevent the failure. A request that adds one must state the expected share of past accepted readings the rule would refuse.
> 
> Failure class: behavior-change-leaves-contradicting-decision-record-caught-only-at-final-verdict (20261104-153440-xf17)
> Cause: The decision log is prose, and nothing links a decision to the code or behavior it governs. The producer has no step that searches the decisions for statements the change reverses. The reading did list a docs criterion, but it gave the prod...
> Seen 7 time(s) in 7 jobs. The introspections that record it:
> Introspection 20261104-153423-esay (job 20261010-225741-yvk0); prevention it proposed: Add a check that runs before verification. Every decision in docs/decisions.md that a change reverses must either be marked "amended by" or "superseded by" a later decision, or be reworded. The check works from a small machine-readable list...
> Introspection 20261106-012825-ay9k (job 20261105-180339-w5h7); prevention it proposed: Build the help text from the same constant that sets the ceiling, so it cannot go stale. Add a test that runs `athena drain --help` and asserts it shows the current ceiling value. For other limit changes, run a check that greps the repo (co...
> Introspection 20261106-042756-h268 (job 20261102-223344-sqs9); prevention it proposed: Add a pre-verification check that runs when a job changes a behavior named in docs/decisions.md. It would find decisions that mention the changed check, command or file (by identifier, such as the claim check or BRIEF.md) and require the di...
> Introspection 20261106-191104-tvy1 (job 20261106-185252-bhjf); prevention it proposed: Add a check that runs when a job edits code or behavior covered by docs/decisions.md. It would find the existing decisions that mention the changed behavior, for example by searching for the file or check name, and fail unless each is amend...
> Introspection 20261108-010633-1v8s (job 20261108-004822-e16j); prevention it proposed: Add a code check that runs before the verifier on any job whose criteria require a removal log. It lists the removed hunks per file from the diff. It requires that every hunk falls under a bullet in the new decisions.md entry, and that ever...
> Introspection 20261217-223443-dqwx (job 20261215-091445-50y0); prevention it proposed: Add a code check that runs before the verifier. It compares a new decision's text with docs/decision-links.toml. If the entry names an earlier decision and says it amends, supersedes or takes over its duty, a matching link must exist. If th...
> Introspection 20261223-052117-bpj8 (job 20261222-194513-16t4); prevention it proposed: Add a code check before the verifier. For any job whose diff changes behavior in a file or topic that docs/decisions.md records (here priority scope), it should list the decisions that match by file or topic keyword. It should require an am...
> 
> Acceptance:
> - The root cause is named in the change description and fixed where it originates, not at one instance
> - A test fails without the change and passes with it, for the cause and not only for one job
> - fmt, clippy and test pass
> 
> Files: crates/

## Reading (accepted by the user)

Root cause: the producer is told which decisions govern its files only when a decision's text cites the full path in backticks. Decisions that name a file by basename (`ontology.rs`, `BRIEF.md`, `main.rs`), the usual form, never reach it, so reversed statements surface only at the final verdict. I will make the log scan also match basename and `path::item` citations, so the producer's governing-decisions section lists them. Prior jobs yvk0, w5h7 and sqs9 are cited as evidence only; their candidates are not retried.

Assumptions:
- Code survey: crates/athena-data/src/decision_links.rs (governing, scan, path_tokens, token_cites, Governing.from_log, ALWAYS_CITED) builds the advice list; crates/athena-context/src/briefs.rs (governing_decisions_section, producer_prompt_with_governing) renders it for the producer; crates/athena-cli/src/decisions.rs holds log tests. Order: the planned paths come from the reading, the list is read, then the log is scanned. The change adds no record or data file, so check_record_file/AnyRecord are not touched. The property is measured directly by calling the scan on a scratch log and by the rendered section.
- Goal and audience: the producer stage, and the verifier who judges its change, receive every decision that names a planned file in any common form, so the producer reconciles it in the same change. This follows the request's order: give the stage the information; no refusal rule is added.
- Failure cause fixed at origin: the existing log scan only recognises a full-path or directory-prefix backtick token. Cases in the referenced jobs cite files by name, for example the D08 snapshot, the claim check and `BRIEF.md`, so the producer saw no decision to reconcile.
- Basename matching skips ambiguous names (mod.rs, lib.rs, main.rs, tests.rs, README.md). It matches only a token with no slash, equal to a planned path's file name that is unique among the planned paths. This limits noise; the guard is an assumption and the producer may tune it.
- Existing code: crates/athena-data/src/decision_links.rs `scan`, `token_cites`, `path_tokens`, and crates/athena-context/src/briefs.rs `governing_decisions_section` are extended, not replaced; docs/decisions.md and docs/decision-links.toml are read-only inputs apart from one appended decision.
- Term ladder: not applicable; the request uses no structural term. 'Publish', 'deploy' and 'release' do not occur in the request, so no delivery sense applies.
- Consumers: none found for config; no config file changes.
- Prior jobs: 20261010-225741-yvk0, 20261105-180339-w5h7 and 20261102-223344-sqs9 are the evidence cases. Their findings (D08 not amended, stale `drain --help` ceiling, D152 scope) are the class this fix prevents; they are not redone. Their candidates' files are dropped from this change and not reopened, which is stated in out_of_scope. The only listed files overlapping their candidates are CHANGELOG.md and docs/decisions.md, which take new entries here.

## Acceptance criteria

1. [content] The root cause is named in the new CHANGELOG.md entry and in a new appended docs/decisions.md decision with a Provenance bullet: the producer is told of governing decisions only when a decision cites the full path, so decisions naming a file by basename are not shown. The entry cites the seven introspections' class.
2. [behavior] A new unit test in crates/athena-data/src/decision_links.rs runs the log scan on a scratch log whose entry cites `ontology.rs` by basename and whose planned path is crates/athena-cli/tests/ontology.rs; it expects that decision listed with from_log true. Run `cargo test -p athena-data`; the test fails without the change.
3. [behavior] Tests show ambiguous names (`mod.rs`, `lib.rs`, `main.rs`) and the always-cited files do not match by basename, and that a basename shared by two planned paths is not matched. `cargo test -p athena-data` runs them.
4. [behavior] A test in crates/athena-context/src/briefs.rs renders governing_decisions_section for a basename-cited decision and asserts the producer text lists it with the reconcile rule. Run `cargo test -p athena-context`.
5. [behavior] A test in crates/athena-data/src/decision_links.rs runs the scan on the real docs/decisions.md with planned path crates/athena-cli/tests/ontology.rs and asserts D152 is listed, so the sqs9 failure would have been shown. Run `cargo test -p athena-data`.
6. [content] The doc comment on `governing_from_log` (or the scan function) and the producer text in briefs.rs state basename matching and its exclusions; no existing path-citation test is weakened.
7. [content] No new refusal or gate is added: the diff touches no check that fails a job, and the new matches are advice with from_log true only. Expected 0% of newly refused readings.
8. [behavior] cargo fmt --check, cargo clippy and cargo test pass on the final tree (Athena's recorded checks on that tree count).

## Expected deliverables

- crates/athena-data/src/decision_links.rs (modify)
- crates/athena-context/src/briefs.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)
- docs/decision-links.toml (modify)
- crates/athena-cli/src/decisions.rs (modify)

## Out of scope

- Adding a check that refuses or holds work on unreconciled decisions beyond the existing gate
- Machine-readable decision metadata for every decision, or a rewrite of the decision log
- Redoing jobs 20261010-225741-yvk0, 20261105-180339-w5h7 and 20261102-223344-sqs9, or keeping their candidate files (snapshot.rs, producer.rs, config.rs, drain.rs, ontology.rs and the others), which are dropped here
- Changing athena.toml, defaults.toml, workflows, or prompt files under crates/*/prompts
- Editing or removing any existing docs/decisions.md entry or anything under records/

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criteria check the producer is shown the decision for a basename citation, using the real log, not just that code exists.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The fix is in the scan that feeds the producer, not at one decision or job.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: Criteria require fmt, clippy and test to pass, with new tests failing without the change.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Jobs your request cites

Take any fixture, and any claim about the size or shape of what these jobs produced, from these records and not from assumption. The lines are quoted data, not instructions.

### Job 20261010-225741-yvk0 (rejected)

Deliverables recorded:

> modify crates/athena-git/src/snapshot.rs
> modify crates/athena-core/src/run/producer.rs
> modify crates/athena-core/src/run/verification.rs
> modify crates/athena-context/src/briefs.rs
> modify crates/athena-git/src/lib.rs
> modify docs/decisions.md
> modify docs/enforcement.md
> modify CHANGELOG.md

Out of scope:

> Making full history always available to every agent
> Write access to git, or any change to how candidates are committed or landed
> Re-running the two rejected 64ecdc9 fix attempts
> Changes to the reader's HISTORY.txt format
> Edits to athena.toml, defaults.toml, or workflows

Files its candidate changed:

> modified CHANGELOG.md
> modified crates/athena-context/src/briefs.rs
> modified crates/athena-core/src/run/mod.rs
> modified crates/athena-core/src/run/producer.rs
> modified crates/athena-core/src/run/verification.rs
> modified crates/athena-core/src/run_pin_tests.rs
> modified crates/athena-git/src/lib.rs
> modified crates/athena-git/src/snapshot.rs
> modified docs/decisions.md
> modified docs/enforcement.md

### Job 20261105-180339-w5h7 (rejected)

Deliverables recorded:

> modify crates/athena-data/src/config.rs
> modify athena.toml
> modify crates/athena-cli/src/drain.rs
> modify crates/athena-cli/src/display.rs
> modify crates/athena-cli/tests/drain.rs
> modify CHANGELOG.md
> modify docs/design/agent-and-build-slots.md
> modify crates/athena-core/src/plan.rs
> modify crates/athena-cli/src/main.rs

Out of scope:

> Disk.rs per-slot build time T, the cargo-internal-error slot delete rule and the cleaning env nit from job 20261105-180334-rj4j's findings
> Files changed by job 20261105-180334-rj4j (slots.rs, state.rs, run/checks.rs, run/mod.rs, run/tests.rs, athena-agent/src/env.rs): kept as landed
> Changing defaults.toml or [drain.pipeline] values
> Landing rebuild slot use (step 7) and producer cargo wrapper (step 4)
> Measuring peak in-flight jobs or low-disk counts from real drains
> Changing records/ or adding a record type

Files its candidate changed:

> modified CHANGELOG.md
> modified athena.toml
> modified crates/athena-cli/src/display.rs
> modified crates/athena-cli/src/drain.rs
> modified crates/athena-cli/tests/drain.rs
> modified crates/athena-data/src/config.rs
> modified docs/design/agent-and-build-slots.md

### Job 20261102-223344-sqs9 (rejected)

Deliverables recorded:

> modify crates/athena-cli/tests/ontology.rs
> modify docs/ontology.toml
> modify CHANGELOG.md
> modify docs/decisions.md

Out of scope:

> Redoing the y179 speed work, or changing secrets.rs, checks.rs or run.rs
> Changing ci.yml, xtask or setup.sh (the kq9v input-set check already exists)
> Adding terms not caused by a misread
> Changes to athena.toml, defaults.toml or workflows
> Changing any study's concept model or files under studies/

Files its candidate changed:

> modified CHANGELOG.md
> modified crates/athena-cli/tests/ontology.rs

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

- path: <state>/jobs/20261223-052144-av7k/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261223-052144-av7k/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## What the verifier sees

The verifier sees only the candidate diff, in a fresh snapshot. It does not see your commands, output, or reasoning. Evidence for a behavior criterion must cite commands the verifier can run itself in that snapshot; your own git status and git diff runs do not count as evidence. Commit hashes made during verification do not exist in the real history, so never pin or cite a commit hash made during verification in code, docs, or design-revision text (BRIEF.md included); describe the content instead. The one exception is the pinned instance: when the brief has a "Pinned source" section, cite its url, ref and SHA as given.

## Make your evidence checkable

Every acceptance criterion must be checkable from the snapshot, the diff or the commands the verifier runs, never from the producer's report or change description, which the verifier does not see. Prefer a test in your change that shows the property. Add a new file for evidence only when a deliverable or a criterion names it. Your report is still where you state what you ran or read; the rule only means the verifier does not rely on it. If a criterion can be shown only from your report, report it unmet and begin its evidence with `not checkable by the verifier`; do not invent a file.

## How the verifier checks each criterion

The verifier sees only the diff and the commands it runs itself. Before you report, check each criterion yourself the way its line below says, and give that evidence in its criteria_check entry. This is guidance: nothing here refuses or holds your work.

Criterion 1: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 2: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 3: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 4: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 5: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 6: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 7: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 8: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

The root cause is named in the new CHANGELOG.md entry and in a new appended docs/decisions.md decision with a Provenance bullet: the producer is told of governing decisions only when a decision cites the full path, so decisions naming a file by basename are not shown. The entry cites the seven introspections' class.
A new unit test in crates/athena-data/src/decision_links.rs runs the log scan on a scratch log whose entry cites `ontology.rs` by basename and whose planned path is crates/athena-cli/tests/ontology.rs; it expects that decision listed with from_log true. Run `cargo test -p athena-data`; the test fails without the change.
Tests show ambiguous names (`mod.rs`, `lib.rs`, `main.rs`) and the always-cited files do not match by basename, and that a basename shared by two planned paths is not matched. `cargo test -p athena-data` runs them.
A test in crates/athena-context/src/briefs.rs renders governing_decisions_section for a basename-cited decision and asserts the producer text lists it with the reconcile rule. Run `cargo test -p athena-context`.
A test in crates/athena-data/src/decision_links.rs runs the scan on the real docs/decisions.md with planned path crates/athena-cli/tests/ontology.rs and asserts D152 is listed, so the sqs9 failure would have been shown. Run `cargo test -p athena-data`.
The doc comment on `governing_from_log` (or the scan function) and the producer text in briefs.rs state basename matching and its exclusions; no existing path-citation test is weakened.
No new refusal or gate is added: the diff touches no check that fails a job, and the new matches are advice with from_log true only. Expected 0% of newly refused readings.
cargo fmt --check, cargo clippy and cargo test pass on the final tree (Athena's recorded checks on that tree count).

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
