# Job 20261216-121059-c5xf: Tell the reader to check delivery requests against the observable

## Request (verbatim)

> Priority: normal
> 
> Fix the root cause of a repeated failure: Athena turns request wording into a reading without checking it against the outcome the user will ob
> 
> The same cause has produced failures in more than one job. Find the cause where it originates and fix it there, so the whole class is prevented; do not work around one instance.
> 
> First ask what information the failing stage lacked, and change the code so that information is given to it: in its brief, in the system facts it is shown, or in the inputs its reader receives. Prefer this over any rule that refuses work.
> 
> A refusal rule is allowed only when giving the stage that information cannot prevent the failure. A request that adds one must state the expected share of past accepted readings the rule would refuse.
> 
> Failure class: ambiguous-term-misread-as-narrow-deliverable (20261014-082433-5rw0)
> Cause: Athena turns request wording into a reading without checking it against the outcome the user will observe. For verbs like publish, deploy or share, the real goal is a user-visible state, such as being reachable at a URL. Nothing requires a ...
> Seen 3 time(s) in 3 jobs. The introspections that record it:
> Introspection 20261014-082423-9m1q (job 20261014-082328-g6vy); prevention it proposed: Change reading generation so that every reading of a request is written as an observable outcome: what the user can do or see when the work is done. For delivery verbs such as publish, deploy, share or release, the reading must name the acc...
> Introspection 20261014-174922-2n9v (job 20261014-174815-7bf8); prevention it proposed: Add a step to reading acceptance. For any request that uses a figurative or structural term (ladder, layer, tier, publish, and similar), the reading must define the term in terms of what it ranks or does, and give an observable acceptance c...
> Introspection 20261017-174855-d7s1 (job 20261017-173508-0wtc); prevention it proposed: Keep a glossary of project terms and owner conventions in the repo. It would hold the terms above, each with its meaning and source, plus the rule to refer to Sri by name or as "they". Load it into every reading step. Add a check that flags...
> 
> Acceptance:
> - The root cause is named in the change description and fixed where it originates, not at one instance
> - A test fails without the change and passes with it, for the cause and not only for one job
> - fmt, clippy and test pass
> 
> Files: crates/

## Reading (accepted by the user)

Root cause: the reader's brief never told it that a delivery verb (publish, deploy, share, release) means a user-visible state, so readings aimed at a file and were refused only after the fact (job 20261014-082328-g6vy; 20261014-174815-7bf8 and 20261017-173508-0wtc are the same class via structural terms). Fix by giving the reader that information as a new line in READING_RULES in the reader brief, with tests, adding no new refusal.

Assumptions:
- Goal and audience: readers of the reader brief (the reading agent) and the verifier who checks readings. Request wording must become an observable outcome before the producer starts.
- Code survey: crates/athena-context/src/briefs/reader.rs holds READING_RULES (14 lines, entry point reader_brief, section printed at READING_RULES_HEADING); crates/athena-context/src/briefs.rs has the tests that pin the count (14 at about lines 4722 and 5162), the byte baseline READING_RULES_BASELINE_BYTES and the line-for-line check; crates/athena-core/src/reading/outcome.rs check_outcome_state and checks.rs check_governance_coverage already refuse a delivery reading without a state criterion. The gap: neither rule is listed in READING_RULES, so the reader learns of it only from a refusal. No record or data file is added, so check_record_file and AnyRecord are not affected.
- Existing code: crates/athena-context/src/briefs/reader.rs, crates/athena-context/src/briefs.rs, crates/athena-core/src/reading/outcome.rs; the change extends READING_RULES and its tests and reuses the wording of check_outcome_state.
- Job 20261014-082328-g6vy: its finding (pages.yml is a governance file not listed as a deliverable) is addressed by telling the reader up front that a delivery to a URL needs the workflow and its criterion; its candidate files (xtask site, pages.yml, docs, README) are dropped, not kept, because this job fixes the cause, not that page.
- Job 20261014-174815-7bf8: landed and passed; its steward, roles and ladder files are kept as landed and not touched here. Its minor findings concern its own scope and do not apply to this root cause.
- Job 20261017-173508-0wtc: rejected; its ontology.toml, test, decisions and changelog files are dropped, not kept. The Hermes and relations findings do not apply here because no ontology file is built. The structural-term part stays covered by check_defined_terms.
- Information over refusal: no new refusal rule is added, so no refusal share applies. The existing check_outcome_state keeps its 5% estimate.
- Term ladder: not defined by this change; the word appears only in quoted job requests.
- The reader prompt file has 2 tokens of headroom, so the information goes into the brief rule list built in code, not into prompt files.

## Acceptance criteria

1. [content] crates/athena-context/src/briefs/reader.rs READING_RULES has a new line (array length 15) that says a request with a delivery verb (publish, deploy, share, release) must be read as a state the user can observe, such as a reachable URL, with a behavior criterion naming it, and that a deployment to a URL implies a .github/workflows file listed as a deliverable and named in a criterion; it names check_outcome_state and check_governance_coverage, with a comment naming the root cause and job 20261014-082328-g6vy.
2. [behavior] A test in crates/athena-context/src/briefs.rs builds reader_brief for the g6vy request 'Publish a first explainer page on how firstmate handles work.' and asserts the Reading rules section contains the delivery-outcome line; it fails when the new line is removed. Run cargo test for athena-context.
3. [behavior] The existing count and line-for-line tests in crates/athena-context/src/briefs.rs now expect 15 rules and the updated byte baseline, and pass: cargo test.
4. [behavior] cargo fmt --check passes, cargo clippy passes, and cargo test passes, as recorded by Athena on the final tree.
5. [content] CHANGELOG.md has a new entry naming the root cause (the reader was not told that delivery verbs mean an observable outcome) and the three cited jobs.
6. [content] The change adds no new refusal check: the diff does not touch crates/athena-core/src/reading/checks.rs or outcome.rs logic, so the expected refusal share is 0% of newly refused readings.

## Expected deliverables

- crates/athena-context/src/briefs/reader.rs (modify)
- crates/athena-context/src/briefs.rs (modify)
- CHANGELOG.md (modify)
- crates/athena-core/src/reading.rs (modify)

## Out of scope

- Any new refusal rule or change to check_outcome_state, check_governance_coverage or check_defined_terms logic
- Job 20261014-082328-g6vy candidate files: xtask/src/main.rs, xtask/src/site.rs, xtask/tests/policy.rs, .github/workflows/pages.yml, .gitignore, README.md, docs/design/explainer-site.md, docs/design/requirements-map.md (dropped)
- Job 20261014-174815-7bf8 landed files (steward, roles, work items, ladder): kept as landed, untouched
- Job 20261017-173508-0wtc candidate files: docs/ontology.toml, crates/athena-cli/tests/ontology.rs, docs/decisions.md (dropped); building an ontology or glossary
- Changes to athena.toml, defaults.toml, workflows, and prompt files
- Publishing any site or enabling GitHub Pages

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: A criterion checks the reader brief shows the delivery-outcome rule for the g6vy request.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: fmt, clippy and test criterion; a test that fails without the new line.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The fix is at the brief that all readings read, not one job.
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

40 more qualifying classes are left out.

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

- path: <state>/jobs/20261216-121059-c5xf/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261216-121059-c5xf/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## What the verifier sees

The verifier sees only the candidate diff, in a fresh snapshot. It does not see your commands, output, or reasoning. Evidence for a behavior criterion must cite commands the verifier can run itself in that snapshot; your own git status and git diff runs do not count as evidence. Commit hashes made during verification do not exist in the real history, so never pin or cite a commit hash made during verification in code, docs, or design-revision text (BRIEF.md included); describe the content instead. The one exception is the pinned instance: when the brief has a "Pinned source" section, cite its url, ref and SHA as given.

## Make your evidence checkable

Every acceptance criterion must be checkable from the snapshot, the diff or the commands the verifier runs, never from the producer's report or change description, which the verifier does not see. Prefer a test in your change that shows the property. Add a new file for evidence only when a deliverable or a criterion names it. Your report is still where you state what you ran or read; the rule only means the verifier does not rely on it. If a criterion can be shown only from your report, report it unmet and begin its evidence with `not checkable by the verifier`; do not invent a file.

## How the verifier checks each criterion

The verifier sees only the diff and the commands it runs itself. Before you report, check each criterion yourself the way its line below says, and give that evidence in its criteria_check entry. This is guidance: nothing here refuses or holds your work.

Criterion 1: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 2: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 3: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 4: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 5: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 6: a named file or diff line: cite the path, and the diff line, that shows it.

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

crates/athena-context/src/briefs/reader.rs READING_RULES has a new line (array length 15) that says a request with a delivery verb (publish, deploy, share, release) must be read as a state the user can observe, such as a reachable URL, with a behavior criterion naming it, and that a deployment to a URL implies a .github/workflows file listed as a deliverable and named in a criterion; it names check_outcome_state and check_governance_coverage, with a comment naming the root cause and job 20261014-082328-g6vy.
A test in crates/athena-context/src/briefs.rs builds reader_brief for the g6vy request 'Publish a first explainer page on how firstmate handles work.' and asserts the Reading rules section contains the delivery-outcome line; it fails when the new line is removed. Run cargo test for athena-context.
The existing count and line-for-line tests in crates/athena-context/src/briefs.rs now expect 15 rules and the updated byte baseline, and pass: cargo test.
cargo fmt --check passes, cargo clippy passes, and cargo test passes, as recorded by Athena on the final tree.
CHANGELOG.md has a new entry naming the root cause (the reader was not told that delivery verbs mean an observable outcome) and the three cited jobs.
The change adds no new refusal check: the diff does not touch crates/athena-core/src/reading/checks.rs or outcome.rs logic, so the expected refusal share is 0% of newly refused readings.

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
