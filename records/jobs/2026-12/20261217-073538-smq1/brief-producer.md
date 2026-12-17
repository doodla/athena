# Job 20261217-073538-smq1: Show delivery-verb outcome meaning to the reader via the ontology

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

Root cause: the reader brief's glossary (repository_glossary, from docs/ontology.toml) has no entry for delivery verbs (publish, deploy, share, release), so the reader turned "publish" into a narrow file deliverable and missed the user-visible state and the .github/workflows governance file (jobs g6vy, 7bf8, 0wtc). Fix by adding an ontology term, grown from the g6vy misread, that the brief already loads; no new refusal rule.

Assumptions:
- Code survey: read crates/athena-core/src/reading/terms.rs (repository_glossary reads docs/ontology.toml through mirrors::ontology_definitions into athena_context::briefs::GlossaryTerm; AMBIGUOUS_NAMES and the test-only UNGATED_TERMS must together cover every ontology term), crates/athena-core/src/reading/outcome.rs (DELIVERY_VERBS, check_outcome_state, an existing refusal that stays unchanged) and crates/athena-context/src/briefs/reader.rs (GLOSSARY_HEADING renders the terms in the reader brief). The ontology test is crates/athena-cli/tests/ontology.rs; the cover test is ambiguous_and_ungated_terms_cover_the_ontology.
- Existing code: crates/athena-core/src/reading/terms.rs, crates/athena-core/src/reading/outcome.rs, crates/athena-context/src/briefs/reader.rs, docs/ontology.toml are extended, not replaced; the glossary path already puts defined terms in the reader brief.
- Earlier job 20261014-082328-g6vy (Pages explainer, refused because .github/workflows/pages.yml was unlisted): its code was never landed and its candidate files (pages.yml, xtask/src/site.rs, docs/design/explainer-site.md, README, .gitignore, xtask tests) are dropped from this change; a re-request of the explainer is a separate job. Its failure is addressed by the glossary term telling the reader a publish to a URL needs the workflow file listed and named.
- Earlier job 20261014-174815-7bf8 (steward and ladder) landed and passed; its minor findings (extra files, A10-1 marked Covered, one blind-spot source) are not this root cause. Its landed files are kept untouched and excluded here. The reader term for 'ladder' stays covered by STRUCTURAL_TERMS.
- Earlier job 20261017-173508-0wtc (ontology) was rejected for the Hermes definition and the product-versus-system relations. Its candidate files (docs/ontology.toml, crates/athena-cli/tests/ontology.rs, docs/decisions.md, CHANGELOG.md) exist in the repository now; this change keeps them and only appends a term. The Hermes and relation findings are out of scope here.
- Audience: Athena's reader stage, which gets the glossary, and the verifier and Sri, who judge readings of delivery requests. The new term uses the ontology rule that a term is added when it caused a misread; the sources are the three introspections above.
- Term ladder: a structural word in the request. It is quoted data in the request, and it needs no definition in this reading.
- No new refusal rule is added, so no refused-share figure applies; the existing check_outcome_state and check_governance_coverage are untouched.
- Environment: none. No CI workflow, push or PR is changed; the change reads and writes only files in the repository.

## Acceptance criteria

1. [content] docs/ontology.toml has a new [[term]] for delivery verbs (name 'publish', aliases deploy, share, release) with a definition that says the goal is a state the user can observe, such as a reachable URL, names the misread that added it, and cites the jobs and introspections as sources; it also says a workflow file under .github/workflows that does the delivery is a governance file the reading must list and name in a criterion.
2. [content] crates/athena-core/src/reading/terms.rs lists the new term in exactly one of AMBIGUOUS_NAMES or UNGATED_TERMS with a reason, and the test ambiguous_and_ungated_terms_cover_the_ontology passes, so the term list cannot drift.
3. [behavior] A new unit test in crates/athena-core/src/reading/terms.rs builds the reader brief for the request 'Publish a first explainer page on how firstmate handles work.' against the real repository root. It asserts the brief contains the Defined terms heading and the delivery-verb definition, and the test fails when the new ontology term is removed. Run: cargo test -p athena-core terms.
4. [behavior] The ontology validity test still passes with the new term (each term has definition, misread and sources; relation targets exist). Run: cargo test -p athena-cli --test ontology.
5. [content] The change adds no refusal: git diff shows no new check_ function and no change to check_outcome_state or check_governance_coverage logic.
6. [content] The root cause is named in a new appended entry in docs/decisions.md with a Provenance bullet, and in a CHANGELOG.md entry. No existing decision entry is edited.
7. [behavior] fmt, clippy and test pass: cargo fmt --check, cargo clippy, and cargo test, as recorded by Athena on the final tree.

## Expected deliverables

- docs/ontology.toml (modify)
- crates/athena-core/src/reading/terms.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)
- crates/athena-cli/tests/ontology.rs (modify)
- crates/athena-context/src/briefs/reader.rs (modify)
- docs/decision-links.toml (modify)

## Out of scope

- Re-requesting or building the Pages explainer site, and files from job 20261014-082328-g6vy (.github/workflows/pages.yml, xtask/src/site.rs, docs/design/explainer-site.md, README.md, .gitignore, xtask/tests/policy.rs, xtask/Cargo.toml)
- Changes to the landed steward and ladder work of job 20261014-174815-7bf8, and to its files
- Fixing the Hermes definition and relations from job 20261017-173508-0wtc
- New refusal rules or changes to check_outcome_state and check_governance_coverage
- Edits to athena.toml, defaults.toml, workflows or prompt files

## User defaults that apply

- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: fixes the missing information in the reader's glossary, not one job's instance
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: a test fails without the term and passes with it; fmt, clippy and test pass
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: the criterion checks the term reaches the reader brief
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
- 14 cases in 12 jobs:
> Title: landing-push-403-after-branch-rebuild-leaves-local-diverged-from-remote-the person running Athena-merges-by-hand
> Prevention: Change the landing so it does not finish with a diverged or unpushed local branch. Before it rebuilds the branch, it should fetch and merge the remote working branch, and it should keep append-only docs by union. It should then push the result and confirm that the remote head contains the landed com...
- 13 cases in 13 jobs:
> Title: design-ignores-existing-code-caught-only-at-final-verdict
> Prevention: Add a required design-job step before the note is finished: every claim about what the code or host does (a refusal, a conflict, a race outcome) must name the code path or ref semantics that produces it, and a critic must check each such claim against the landing code. Each rule the note changes mus...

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

- path: <state>/jobs/20261217-073538-smq1/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261217-073538-smq1/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## What the verifier sees

The verifier sees only the candidate diff, in a fresh snapshot. It does not see your commands, output, or reasoning. Evidence for a behavior criterion must cite commands the verifier can run itself in that snapshot; your own git status and git diff runs do not count as evidence. Commit hashes made during verification do not exist in the real history, so never pin or cite a commit hash made during verification in code, docs, or design-revision text (BRIEF.md included); describe the content instead. The one exception is the pinned instance: when the brief has a "Pinned source" section, cite its url, ref and SHA as given.

## Make your evidence checkable

Every acceptance criterion must be checkable from the snapshot, the diff or the commands the verifier runs, never from the producer's report or change description, which the verifier does not see. Prefer a test in your change that shows the property. Add a new file for evidence only when a deliverable or a criterion names it. Your report is still where you state what you ran or read; the rule only means the verifier does not rely on it. If a criterion can be shown only from your report, report it unmet and begin its evidence with `not checkable by the verifier`; do not invent a file.

## How the verifier checks each criterion

The verifier sees only the diff and the commands it runs itself. Before you report, check each criterion yourself the way its line below says, and give that evidence in its criteria_check entry. This is guidance: nothing here refuses or holds your work.

Criterion 1: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 2: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 3: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 4: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 5: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 6: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 7: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

docs/ontology.toml has a new [[term]] for delivery verbs (name 'publish', aliases deploy, share, release) with a definition that says the goal is a state the user can observe, such as a reachable URL, names the misread that added it, and cites the jobs and introspections as sources; it also says a workflow file under .github/workflows that does the delivery is a governance file the reading must list and name in a criterion.
crates/athena-core/src/reading/terms.rs lists the new term in exactly one of AMBIGUOUS_NAMES or UNGATED_TERMS with a reason, and the test ambiguous_and_ungated_terms_cover_the_ontology passes, so the term list cannot drift.
A new unit test in crates/athena-core/src/reading/terms.rs builds the reader brief for the request 'Publish a first explainer page on how firstmate handles work.' against the real repository root. It asserts the brief contains the Defined terms heading and the delivery-verb definition, and the test fails when the new ontology term is removed. Run: cargo test -p athena-core terms.
The ontology validity test still passes with the new term (each term has definition, misread and sources; relation targets exist). Run: cargo test -p athena-cli --test ontology.
The change adds no refusal: git diff shows no new check_ function and no change to check_outcome_state or check_governance_coverage logic.
The root cause is named in a new appended entry in docs/decisions.md with a Provenance bullet, and in a CHANGELOG.md entry. No existing decision entry is edited.
fmt, clippy and test pass: cargo fmt --check, cargo clippy, and cargo test, as recorded by Athena on the final tree.

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
