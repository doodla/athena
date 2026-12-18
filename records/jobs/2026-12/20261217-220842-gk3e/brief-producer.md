# Job 20261217-220842-gk3e: Add an evidence-first working method to the Hades design

## Request (verbatim)

> I think the main key thing is that everything needs to track against movement in the system. If something is failing you have to understand why things are failing. Really dig through it without any opinion until you have an opinion and then just store it and see if more evidence comes your way. You need to be evidence
> 
> Yeah. Evidence based.
> 
> ---
> Relay note from the person running Athena: Sri's words above, unchanged, sent as guidance for Hades (20261215-091445-50y0) and the five-cuts request (20261217-162035-bhbx). The second line is Sri's reply when asked whether to pass the first on.

## Reading (accepted by the user)

Sri's relayed guidance is that Hades and the five cuts must track against movement in the system, find out why things fail, hold no opinion until the evidence supports one, then store it and revise as evidence arrives. I read this as a docs change that writes this method into docs/design/hades.md and records it in a new appended decision. It also settles the open findings from jobs 20261215-091445-50y0 and 20261217-162035-bhbx.

Assumptions:
- Goal and audience: the goal is that Hades's design and judgments rest on evidence; the audience is Sri, who judges the design, and the roles that read docs/design/hades.md.
- Existing code: docs/design/hades.md (landed by job 20261217-162035-bhbx), docs/design/hestia.md, docs/decisions.md (D203 is the latest entry), docs/decision-links.toml, crates/athena-cli/src/main.rs and crates/athena-cli/src/drain.rs for the priority record. The change extends these and creates none.
- Job 20261217-162035-bhbx landed hades.md, D203, the CHANGELOG item and the docs/spec.toml row. That work is kept and extended, not redone. The files it changed are listed as deliverables here: docs/design/hades.md, docs/decisions.md, CHANGELOG.md and docs/spec.toml.
- Job 20261215-091445-50y0 was rejected, and its Hades design was superseded by the landed design. Its docs/design/hestia.md change is addressed by fixing the row 2 pointer, if hestia.md still carries it, as listed in the criteria. Its docs/decisions.md, CHANGELOG.md and docs/spec.toml changes are not re-applied, because the landed D203 covers them. Its findings are addressed or shown not to apply in the criteria, and docs/decision-links.toml stays untouched unless an amended link is chosen.
- Defaults applied: the standing defaults evidence, outcome-check, behavior-evidence and small apply. Every number carries a source or an 'estimate' label, and the change stays one focused docs change.
- Term 'movement in the system' is read as measurable change in Athena's records: spend, landing rate, refusal counts and queue wait. No new metric or code is built.
- The relay note says this is guidance, not a feature. The docs-only reading is the smallest reading that makes it binding on Hades. Enforcement by mechanism is left to a later job and marked prose-only in the design.

## Acceptance criteria

1. [content] docs/design/hades.md has a new section on the evidence method with four steps: (1) every cut names the measured movement it should change (spend, landing rate, refusals, queue wait) and the records source for it; (2) a failure is diagnosed from the records for why it failed before any cut is proposed; (3) no verdict is held until the evidence supports one, and then the verdict is stored with its evidence; (4) a stored verdict is revisited when new evidence arrives, with the later outcome recorded against the movement it was meant to change. Each of the five cuts names its movement and the records it is checked against.
2. [content] Job 20261217-162035-bhbx finding: the Queue order section of docs/design/hades.md names the existing `athena priority <job> <level>` record as the practical way to put Hades first today. It cites crates/athena-cli/src/main.rs (a later priority record wins over the request's words, and the item is never demoted by tier caps) and drain.rs (priority records in the order). It keeps the conclusion that ordering by who filed an item is prose-only.
3. [content] Job 20261215-091445-50y0 findings: (a) the new decision does not claim to amend D129 in a way that needs an unrecorded link. Either it says D129 stands for Hestia's sweep and only the cleanup duty moves to Hades, or it adds an amended link to docs/decision-links.toml, which is then a deliverable. (b) The hestia.md row 2 pointer to hades.md section 7 is made accurate: it says cache and worktree deletion has no owner yet, or it points to a section that does own it. (c) The hades.md citations are correct: ReadingRuleStats is in crates/athena-core/src/status.rs and unlanded_jobs is private in scope_guard.rs. (d) The 'never fires' evidence names a complete list of gates to count against (the check config and admission rule registry) and does not use gate_counts overruled-gate counts as a measure of overlap with the verifier.
4. [content] docs/decisions.md gains a new appended decision (D204) with a Provenance bullet that cites Sri's relayed words and jobs 20261215-091445-50y0 and 20261217-162035-bhbx. No existing entry of docs/decisions.md is edited.
5. [content] CHANGELOG.md has an item for this change. Checked with `git diff`: no Rust code, athena.toml, defaults.toml, workflow or file under records/ changes.
6. [behavior] Run `cargo test` and then `cargo clippy`, each as its own command, and `cargo fmt --check`. The decisions, decision-links and policy tests pass, including the check on amended-phrase links, and the recorded fmt, clippy and test checks pass on the final tree (D115).

## Expected deliverables

- docs/design/hades.md (modify)
- docs/decisions.md (modify)
- CHANGELOG.md (modify)
- docs/design/hestia.md (modify)
- docs/spec.toml (modify)
- docs/decision-links.toml (modify)

## Out of scope

- Rust code, prompts, the role registry, athena.toml, defaults.toml and workflows: no mechanism is built here.
- Implementing any of the five cuts.
- Editing existing entries of docs/decisions.md or anything under records/.
- Re-measuring the relayed figures from Sri's reviews.
- Rollback and restart recovery.

## User defaults that apply

- evidence: Claims cite their sources, and numbers are measured or labeled as estimates. Here: The new method requires each cut to cite a records source and label estimates.
- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Each cut is tied to the movement it should change.
- small: Prefer one focused change; size is a design choice, not a wish list. Here: One docs-only change.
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
- 16 cases in 14 jobs:
> Title: landing-push-403-after-branch-rebuild-leaves-local-diverged-from-remote-the person running Athena-merges-by-hand
> Prevention: Make the push part of landing. After rebuilding the working branch, Athena merges in any remote history, pushes, and confirms the remote head equals the local head. If that fails, it records the job as landed-not-pushed and shows it in status and drain output, and a retry command finishes the push. ...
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

- path: <state>/jobs/20261217-220842-gk3e/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261217-220842-gk3e/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## What the verifier sees

The verifier sees only the candidate diff, in a fresh snapshot. It does not see your commands, output, or reasoning. Evidence for a behavior criterion must cite commands the verifier can run itself in that snapshot; your own git status and git diff runs do not count as evidence. Commit hashes made during verification do not exist in the real history, so never pin or cite a commit hash made during verification in code, docs, or design-revision text (BRIEF.md included); describe the content instead. The one exception is the pinned instance: when the brief has a "Pinned source" section, cite its url, ref and SHA as given.

## Make your evidence checkable

Every acceptance criterion must be checkable from the snapshot, the diff or the commands the verifier runs, never from the producer's report or change description, which the verifier does not see. Prefer a test in your change that shows the property. Add a new file for evidence only when a deliverable or a criterion names it. Your report is still where you state what you ran or read; the rule only means the verifier does not rely on it. If a criterion can be shown only from your report, report it unmet and begin its evidence with `not checkable by the verifier`; do not invent a file.

## How the verifier checks each criterion

The verifier sees only the diff and the commands it runs itself. Before you report, check each criterion yourself the way its line below says, and give that evidence in its criteria_check entry. This is guidance: nothing here refuses or holds your work.

Criterion 1: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 2: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 3: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 4: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 5: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 6: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

docs/design/hades.md has a new section on the evidence method with four steps: (1) every cut names the measured movement it should change (spend, landing rate, refusals, queue wait) and the records source for it; (2) a failure is diagnosed from the records for why it failed before any cut is proposed; (3) no verdict is held until the evidence supports one, and then the verdict is stored with its evidence; (4) a stored verdict is revisited when new evidence arrives, with the later outcome recorded against the movement it was meant to change. Each of the five cuts names its movement and the records it is checked against.
Job 20261217-162035-bhbx finding: the Queue order section of docs/design/hades.md names the existing `athena priority <job> <level>` record as the practical way to put Hades first today. It cites crates/athena-cli/src/main.rs (a later priority record wins over the request's words, and the item is never demoted by tier caps) and drain.rs (priority records in the order). It keeps the conclusion that ordering by who filed an item is prose-only.
Job 20261215-091445-50y0 findings: (a) the new decision does not claim to amend D129 in a way that needs an unrecorded link. Either it says D129 stands for Hestia's sweep and only the cleanup duty moves to Hades, or it adds an amended link to docs/decision-links.toml, which is then a deliverable. (b) The hestia.md row 2 pointer to hades.md section 7 is made accurate: it says cache and worktree deletion has no owner yet, or it points to a section that does own it. (c) The hades.md citations are correct: ReadingRuleStats is in crates/athena-core/src/status.rs and unlanded_jobs is private in scope_guard.rs. (d) The 'never fires' evidence names a complete list of gates to count against (the check config and admission rule registry) and does not use gate_counts overruled-gate counts as a measure of overlap with the verifier.
docs/decisions.md gains a new appended decision (D204) with a Provenance bullet that cites Sri's relayed words and jobs 20261215-091445-50y0 and 20261217-162035-bhbx. No existing entry of docs/decisions.md is edited.
CHANGELOG.md has an item for this change. Checked with `git diff`: no Rust code, athena.toml, defaults.toml, workflow or file under records/ changes.
Run `cargo test` and then `cargo clippy`, each as its own command, and `cargo fmt --check`. The decisions, decision-links and policy tests pass, including the check on amended-phrase links, and the recorded fmt, clippy and test checks pass on the final tree (D115).

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
