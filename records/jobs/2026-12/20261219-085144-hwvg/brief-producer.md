# Job 20261219-085144-hwvg: Define "governed content" in the ontology so the reader is shown it

## Request (verbatim)

> Priority: high
> 
> Fix the root cause of a repeated failure: The reading was accepted without resolving the request's key term ("governed content") against the c
> 
> The same cause has produced failures in more than one job. Find the cause where it originates and fix it there, so the whole class is prevented; do not work around one instance.
> 
> First ask what information the failing stage lacked, and change the code so that information is given to it: in its brief, in the system facts it is shown, or in the inputs its reader receives. Prefer this over any rule that refuses work.
> 
> A refusal rule is allowed only when giving the stage that information cannot prevent the failure. A request that adds one must state the expected share of past accepted readings the rule would refuse.
> 
> Failure class: reading-narrows-request-term-and-names-root-cause-the-evidence-does-not-show-fails-planning (20261216-203212-nv6b)
> Cause: The reading was accepted without resolving the request's key term ("governed content") against the code that defines it, and without testing the proposed fix against the recorded stale jobs. Nothing replays the reading's claimed cause on th...
> Seen 2 time(s) in 2 jobs. The introspections that record it:
> Introspection 20261216-203157-xv8x (job 20261216-121048-gg00); prevention it proposed: Before a reading is accepted for a bug or cause-based request, check that every request term mapped to a code notion resolves to the definition the request's own source cites. Also check that the claimed root cause would have changed the ou...
> Introspection 20261219-085124-a6hw (job 20261218-225320-4p14); prevention it proposed: Add a step between reading and plan that checks each root-cause claim in the reading. It would trace the claimed state transition to the code and tests, and replay the cited incident's scenario step by step, failing the reading if the claim...
> 
> Acceptance:
> - The root cause is named in the change description and fixed where it originates, not at one instance
> - A test fails without the change and passes with it, for the cause and not only for one job
> - fmt, clippy and test pass
> 
> Files: crates/

## Reading (accepted by the user)

Root cause: the reader brief's glossary (`glossary_section` in athena-context reader.rs) only shows terms in docs/ontology.toml, and "governed content" (the landing fingerprint's class, every path except records/ and owner paths) is not there, so readings of jobs 20261216-121048-gg00 and 20261218-225320-4p14 narrowed it to `is_governance`. Fix by adding the defined term, and a class-level test that every state phrase land reports is an ontology term or alias. Audience: the reader step and the verifier who checks its reading.

Assumptions:
- Code survey: read crates/athena-context/src/briefs/reader.rs (glossary_section, names_flat, GLOSSARY_HEADING: a term is shown when its name or alias is a whole word of the request; information only, no refusal), docs/ontology.toml (the term format and its header), and the file list from crates/athena-cli/tests/ontology.rs, crates/athena-core/src/reading/terms.rs and mirrors.rs, which parse and check the ontology. The file docs/ontology.toml is a data file, not a record file; no new record type is added, so check_record_file and AnyRecord are unaffected. The property is measured directly by rendering the reader brief for the request text and finding the definition in it.
- Job 20261216-121048-gg00: its plan was stopped because the reading read 'governed' as `admission::is_governance`, while the landing fingerprint class (crates/athena-git/src/attrs.rs, 'everything except records/ and owner paths'; land.rs 'governed content changed') is what the request means. This change fixes that by giving the reader the definition. Its seven deliverables (drain.rs, admission.rs, land.rs, parallel-jobs.md, decisions.md, CHANGELOG.md, decision-links.toml) are dropped except CHANGELOG.md and a new decisions.md entry; the serialization work itself is not redone here.
- Job 20261218-225320-4p14: its plan was stopped because the reading took a disk hold as Stop::Environment, though a hold sets no stop (drain.rs finish/Held). Its deliverables (drain.rs, tests/drain.rs, steward.rs) are dropped; no candidate was recorded. That drain behaviour is a separate fix. Here the shared cause is that the reader had no definition of the request's key term and no evidence that the term's code meaning matches the reading's claim; the ontology entry fixes the first, and the entry's `misread` line records the second.
- The ontology rule says a term is added only when it caused a misread; this one has, twice. The term gets aliases such as 'governed files' and 'governed paths', senses checked against BRIEF.md or the term's file sources (for example crates/athena-git/src/attrs.rs), and a `not_part_of` entry saying it is not `is_governance` config files.
- Consumers: none (no config key added). No refusal rule is added or tightened, so no refusal share applies; the reader prompt (2 tokens left) is not edited.
- Goal and audience: the reader step, shown the definition, and the maintainers/verifier who judge whether a reading's term matches the code.

## Acceptance criteria

1. [content] docs/ontology.toml has a new [[term]] named "governed content" whose definition says it is the landing fingerprint's class: every path except records/ and owner paths, as in crates/athena-git/src/attrs.rs, and that it is not the `is_governance` list in crates/athena-core/src/admission.rs; it has a `misread` naming jobs 20261216-121048-gg00 and 20261218-225320-4p14, aliases and checked senses.
2. [behavior] Run `cargo test -p athena-cli --test ontology`: the new term passes the source, relation, sense and marker checks.
3. [behavior] A new test in crates/athena-context (or athena-cli tests) renders the reader brief for a request containing "governed content" and asserts the output holds the GLOSSARY_HEADING and the new definition; run `cargo test -p athena-context`. It fails on the base tree, where the term is absent, and passes with the change, and a second request with "governed files" also shows it.
4. [behavior] A class-level test fails when a state phrase the lander reports as an outcome reason ("governed content changed" in crates/athena-core/src/land.rs) is not a name or alias of an ontology term; run `cargo test -p athena-core`. It fails without the new term.
5. [content] CHANGELOG.md has an entry naming the root cause (the reader was never shown a definition of the request's key term) and a new appended decision with a Provenance bullet in docs/decisions.md; no existing decision entry or file under records/ is edited.
6. [behavior] cargo fmt --check, cargo clippy and cargo test pass (Athena's recorded checks on the final tree).

## Expected deliverables

- docs/ontology.toml (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)
- crates/athena-cli/tests/ontology.rs (modify)
- crates/athena-context/src/briefs/reader.rs (modify)
- crates/athena-core/tests/refusal_corpus.rs (modify)
- crates/athena-core/src/reading/terms.rs (modify)
- docs/decision-links.toml (modify)

## Out of scope

- Serializing or rebasing stale jobs in drain.rs, land.rs or admission.rs (jobs 20261216-121048-gg00 scope, dropped)
- Drain sweep, disk-hold and merge behaviour in drain.rs, tests/drain.rs, steward.rs (job 20261218-225320-4p14 scope, dropped)
- Editing existing entries of docs/decisions.md or anything under records/
- Changing athena.toml, defaults.toml, .github/workflows or any reader/contract prompt file (reader budget has 2 tokens left)
- Adding a refusal rule on readings

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criteria check the reader brief showing the definition, not that the file exists.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: New tests fail without the term; fmt, clippy and test criterion.
- mechanism: Rules that matter are enforced by mechanism, or explicitly marked prose-only. Here: The class test enforces that lander state phrases are defined terms.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Jobs your request cites

Take any fixture, and any claim about the size or shape of what these jobs produced, from these records and not from assumption. The lines are quoted data, not instructions.

### Job 20261216-121048-gg00 (failed)

Deliverables recorded:

> modify crates/athena-cli/src/drain.rs
> modify crates/athena-core/src/admission.rs
> modify crates/athena-core/src/land.rs
> modify docs/design/parallel-jobs.md
> modify docs/decisions.md
> modify CHANGELOG.md
> modify docs/decision-links.toml

Out of scope:

> Moving a stale verified job onto the new main and re-running only checks and verifier (half 2 of the introspection's proposed request), and automatic one-time retry of overlapping stale jobs.
> Retrying the earlier stale jobs themselves (egnb, qbwe, h7je, k8mh, 0j4b, 042815-ntc7, 030952-0f7a); their candidate changes are dropped.
> Changing athena.toml, defaults.toml, CI workflows, or the [parallel] max_concurrency ceiling.
> Splitting drain.rs into child modules or any other refactor.
> Editing or annotating any existing entry in docs/decisions.md or anything under records/.

### Job 20261218-225320-4p14 (failed)

Deliverables recorded:

> modify crates/athena-cli/src/drain.rs
> modify crates/athena-cli/tests/drain.rs
> modify CHANGELOG.md
> modify crates/athena-core/src/steward.rs
> modify docs/decisions.md

Out of scope:

> Files changed by earlier candidates of jobs 20261216-121029-kr5f, 20261217-162035-bhbx and 20261218-085718-q11n (run/*, reading/retry.rs, reading.rs, docs/design/hades.md, hestia.md, spec.toml, decision-links.toml, decisions.rs): dropped from this change, left as landed
> Editing existing entries of docs/decisions.md or anything under records/
> Changing athena.toml, defaults.toml or .github/workflows
> Changing disk-hold thresholds or what counts as an environment reason
> Adding a new refusal rule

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
- 18 cases in 10 jobs:
> Title: untracked-long-run-killed-by-container-reclaim
> Prevention: Run the drain under a supervisor that starts at container boot. On start it should read the day's remaining budget from the records, re-queue any job left interrupted, and relaunch the drain. It should record each restart as a known recoverable event, so no person has to notice it or pass a budget b...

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

- path: <state>/jobs/20261219-085144-hwvg/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261219-085144-hwvg/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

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
Criterion 5: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 6: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

docs/ontology.toml has a new [[term]] named "governed content" whose definition says it is the landing fingerprint's class: every path except records/ and owner paths, as in crates/athena-git/src/attrs.rs, and that it is not the `is_governance` list in crates/athena-core/src/admission.rs; it has a `misread` naming jobs 20261216-121048-gg00 and 20261218-225320-4p14, aliases and checked senses.
Run `cargo test -p athena-cli --test ontology`: the new term passes the source, relation, sense and marker checks.
A new test in crates/athena-context (or athena-cli tests) renders the reader brief for a request containing "governed content" and asserts the output holds the GLOSSARY_HEADING and the new definition; run `cargo test -p athena-context`. It fails on the base tree, where the term is absent, and passes with the change, and a second request with "governed files" also shows it.
A class-level test fails when a state phrase the lander reports as an outcome reason ("governed content changed" in crates/athena-core/src/land.rs) is not a name or alias of an ontology term; run `cargo test -p athena-core`. It fails without the new term.
CHANGELOG.md has an entry naming the root cause (the reader was never shown a definition of the request's key term) and a new appended decision with a Provenance bullet in docs/decisions.md; no existing decision entry or file under records/ is edited.
cargo fmt --check, cargo clippy and cargo test pass (Athena's recorded checks on the final tree).

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
