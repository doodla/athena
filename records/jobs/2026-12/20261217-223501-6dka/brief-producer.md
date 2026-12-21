# Job 20261217-223501-6dka: Show producers the decisions that mention files they change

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
> Seen 6 time(s) in 6 jobs. The introspections that record it:
> Introspection 20261104-153423-esay (job 20261010-225741-yvk0); prevention it proposed: Add a check that runs before verification. Every decision in docs/decisions.md that a change reverses must either be marked "amended by" or "superseded by" a later decision, or be reworded. The check works from a small machine-readable list...
> Introspection 20261106-012825-ay9k (job 20261105-180339-w5h7); prevention it proposed: Build the help text from the same constant that sets the ceiling, so it cannot go stale. Add a test that runs `athena drain --help` and asserts it shows the current ceiling value. For other limit changes, run a check that greps the repo (co...
> Introspection 20261106-042756-h268 (job 20261102-223344-sqs9); prevention it proposed: Add a pre-verification check that runs when a job changes a behavior named in docs/decisions.md. It would find decisions that mention the changed check, command or file (by identifier, such as the claim check or BRIEF.md) and require the di...
> Introspection 20261106-191104-tvy1 (job 20261106-185252-bhjf); prevention it proposed: Add a check that runs when a job edits code or behavior covered by docs/decisions.md. It would find the existing decisions that mention the changed behavior, for example by searching for the file or check name, and fail unless each is amend...
> Introspection 20261108-010633-1v8s (job 20261108-004822-e16j); prevention it proposed: Add a code check that runs before the verifier on any job whose criteria require a removal log. It lists the removed hunks per file from the diff. It requires that every hunk falls under a bullet in the new decisions.md entry, and that ever...
> Introspection 20261217-223443-dqwx (job 20261215-091445-50y0); prevention it proposed: Add a code check that runs before the verifier. It compares a new decision's text with docs/decision-links.toml. If the entry names an earlier decision and says it amends, supersedes or takes over its duty, a matching link must exist. If th...
> 
> Acceptance:
> - The root cause is named in the change description and fixed where it originates, not at one instance
> - A test fails without the change and passes with it, for the cause and not only for one job
> - fmt, clippy and test pass
> 
> Files: crates/

## Reading (accepted by the user)

Root cause: the decision log is prose, and the producer is told only about decisions linked by path in docs/decision-links.toml [[governs]], so a decision that merely names the changed file, command or check is never shown and the contradiction surfaces at the final verdict (jobs yvk0, w5h7, sqs9 and the others in the class). Fix by giving the producer brief a list of decisions that mention each planned path or its file name, with an instruction to amend or reword them in the same change. No refusal rule is added.

Assumptions:
- Code survey: read crates/athena-context/src/briefs.rs (governing_decisions_section, producer_prompt_with_governing, system_facts_section), crates/athena-data/src/decision_links.rs (governing, unreconciled, link_problems, citing_lines) and crates/athena-core/src/run/checks.rs (decision gate, DECISION_LINKS, a governing helper near line 820). Entry point: the producer brief gets governing decisions from `governing(base_links, planned)`; the new mention search is added alongside it, reading the base decision log and the same planned paths. No new record or data file is added under crates/, so check_record_file and AnyRecord are not touched. The property is measured directly by the brief text the producer receives.
- Goal and audience: producers get the information they lacked; the maintainer judging a job sees fewer final-verdict contradictions with decisions.
- Existing code: crates/athena-data/src/decision_links.rs, crates/athena-context/src/briefs.rs and docs/decision-links.toml exist and are extended, not replaced.
- Planned paths come from the same plan the existing governing lookup uses; no new input to the producer step is needed.
- Briefs-only change: the producer prompt files are not edited, so prompt token budgets are untouched; brief text sits outside the budget sets. docs/system-facts.md is not changed.
- Previous jobs 20261010-225741-yvk0, 20261105-180339-w5h7 and 20261102-223344-sqs9: their candidates were rejected, so their changed files (snapshot.rs, producer.rs history work, drain config, ontology.rs and the others) are not part of this change. Their landed state is whatever is on the base commit; this change does not redo them.
- docs/decision-links.toml changes only if the new decision amends an earlier one; athena.toml, defaults.toml and workflows are not changed. Consumers: none found for a new config key, since none is added.

## Acceptance criteria

1. [content] The change description and a new appended entry in docs/decisions.md (with a Provenance bullet) name the root cause: decisions are prose with no link to the files and behaviors they govern, and the producer was only shown path-linked decisions; the entry cites introspections 20261106-042756-h268, 20261106-191104-tvy1 and 20261217-223443-dqwx and jobs 20261010-225741-yvk0, 20261105-180339-w5h7, 20261102-223344-sqs9.
2. [content] crates/athena-data/src/decision_links.rs has a new pub function that, given the decision log text and the planned paths, returns each decision whose text names a planned path or its file name; the producer brief built in crates/athena-context/src/briefs.rs lists those decisions (id and matched path) under the governing-decisions heading and tells the producer to amend, supersede or reword them in the same change.
3. [behavior] Unit tests in crates/athena-data/src/decision_links.rs and crates/athena-context/src/briefs.rs, run with `cargo test`, show a decision that only mentions a planned file in prose (no [[governs]] entry) appears in the producer brief, and that the same test fails when the new function is removed; a decision naming no planned path is not listed. This covers the class, not one job: the fixtures use main.rs-help-text and decisions.md-style mentions, not a single job's text.
4. [content] The change adds no refusal or gate rule: the existing decision gate in crates/athena-core/src/run/checks.rs refuses the same readings as before (0% of newly refused readings; expected 0% of newly refused readings), and the new information is advisory brief text only.
5. [content] Job 20261010-225741-yvk0 finding (D08 left saying agents lose history) is addressed as the motivating case: the new test fixture reproduces a decision that names a changed file in prose. Job 20261105-180339-w5h7 (stale help text) and 20261102-223344-sqs9 (D152 contradicted) are addressed the same way; their candidate code is not re-applied.
6. [behavior] Recorded Athena checks `cargo fmt --check`, `cargo clippy` and `cargo test` pass on the final tree, including the budgets test crates/athena-cli/tests/budgets.rs.

## Expected deliverables

- crates/athena-data/src/decision_links.rs (modify)
- crates/athena-context/src/briefs.rs (modify)
- crates/athena-core/src/run/checks.rs (modify)
- crates/athena-core/src/run/producer.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)
- docs/decision-links.toml (modify)
- docs/enforcement.md (modify)

## Out of scope

- Any new refusal or gate rule on docs/decisions.md
- Redoing or re-landing the candidates of jobs 20261010-225741-yvk0, 20261105-180339-w5h7 and 20261102-223344-sqs9 (their files stay as on the base commit)
- Editing existing entries in docs/decisions.md
- Changes to athena.toml, defaults.toml, workflows, or prompt files
- Making help text derive from the ceiling constant

## User defaults that apply

- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: Unit tests for the mention search and brief; fmt, clippy and test criterion.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: A test shows a prose-only mention reaches the producer brief and fails without the function.
- strangers: Code, commits, docs, and records are written for an outside reader. Here: Root cause recorded in a new decision with Provenance.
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
- 17 cases in 10 jobs:
> Title: untracked-long-run-killed-by-container-reclaim
> Prevention: Run the drain under a supervised lifecycle that survives container restarts. On startup it would detect an unfinished drain, mark the interrupted job as interrupted, and re-queue it with its original priority. It would compute the remaining daily budget from the spend records, so no one types a figu...

43 more qualifying classes are left out.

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

- path: <state>/jobs/20261217-223501-6dka/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261217-223501-6dka/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## What the verifier sees

The verifier sees only the candidate diff, in a fresh snapshot. It does not see your commands, output, or reasoning. Evidence for a behavior criterion must cite commands the verifier can run itself in that snapshot; your own git status and git diff runs do not count as evidence. Commit hashes made during verification do not exist in the real history, so never pin or cite a commit hash made during verification in code, docs, or design-revision text (BRIEF.md included); describe the content instead. The one exception is the pinned instance: when the brief has a "Pinned source" section, cite its url, ref and SHA as given.

## Make your evidence checkable

Every acceptance criterion must be checkable from the snapshot, the diff or the commands the verifier runs, never from the producer's report or change description, which the verifier does not see. Prefer a test in your change that shows the property. Add a new file for evidence only when a deliverable or a criterion names it. Your report is still where you state what you ran or read; the rule only means the verifier does not rely on it. If a criterion can be shown only from your report, report it unmet and begin its evidence with `not checkable by the verifier`; do not invent a file.

## How the verifier checks each criterion

The verifier sees only the diff and the commands it runs itself. Before you report, check each criterion yourself the way its line below says, and give that evidence in its criteria_check entry. This is guidance: nothing here refuses or holds your work.

Criterion 1: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 2: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 3: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 4: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 5: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 6: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

The change description and a new appended entry in docs/decisions.md (with a Provenance bullet) name the root cause: decisions are prose with no link to the files and behaviors they govern, and the producer was only shown path-linked decisions; the entry cites introspections 20261106-042756-h268, 20261106-191104-tvy1 and 20261217-223443-dqwx and jobs 20261010-225741-yvk0, 20261105-180339-w5h7, 20261102-223344-sqs9.
crates/athena-data/src/decision_links.rs has a new pub function that, given the decision log text and the planned paths, returns each decision whose text names a planned path or its file name; the producer brief built in crates/athena-context/src/briefs.rs lists those decisions (id and matched path) under the governing-decisions heading and tells the producer to amend, supersede or reword them in the same change.
Unit tests in crates/athena-data/src/decision_links.rs and crates/athena-context/src/briefs.rs, run with `cargo test`, show a decision that only mentions a planned file in prose (no [[governs]] entry) appears in the producer brief, and that the same test fails when the new function is removed; a decision naming no planned path is not listed. This covers the class, not one job: the fixtures use main.rs-help-text and decisions.md-style mentions, not a single job's text.
The change adds no refusal or gate rule: the existing decision gate in crates/athena-core/src/run/checks.rs refuses the same readings as before (0% of newly refused readings; expected 0% of newly refused readings), and the new information is advisory brief text only.
Job 20261010-225741-yvk0 finding (D08 left saying agents lose history) is addressed as the motivating case: the new test fixture reproduces a decision that names a changed file in prose. Job 20261105-180339-w5h7 (stale help text) and 20261102-223344-sqs9 (D152 contradicted) are addressed the same way; their candidate code is not re-applied.
Recorded Athena checks `cargo fmt --check`, `cargo clippy` and `cargo test` pass on the final tree, including the budgets test crates/athena-cli/tests/budgets.rs.

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
