# Job 20261218-085718-q11n: Retry Hades design doc: one-cut role, D204, hestia.md cleanup

## Request (verbatim)

> try again on 20261218-000436-q2fw

## Reading (accepted by the user)

Retry of job 20261218-000436-q2fw (rejected: red recorded cargo test on an unrelated flaky disk test, plus doc inconsistencies). Redo the docs-only change: rewrite docs/design/hades.md as the one-cut-per-job role, remove the folded cleanup and split trigger from hestia.md, append D204 amending D129. Audience: Sri and the producers who will build Hades.

Assumptions:
- Retry of job 20261218-000436-q2fw. Finding 'recorded cargo test red on disk::tests::dropping_the_build_folder_... at disk.rs:1405' is addressed by not touching athena-core; the failure is an unrelated flaky test on a docs job, and the retry must run the full check set and cite the recorded results (D43/D115). Finding 'hestia.md build plan still has Hestia deleting and the split trigger' is fixed by editing hestia.md jobs 6 and 10 and the allow-list rule. Finding 'hades.md H5 and alternative 1 claim things hestia.md and hades.md do not state' is fixed by making both documents agree. Finding 'wrong cited path' is fixed by citing crates/athena-core/src/reading/checks.rs for check_reading_acceptance (Grep: line 493). Finding 'Hades closes Sri's request lines without approval' is fixed by making stuck-work closes of requests a proposal to Sri, consistent with hestia.md row 1.
- Prior candidate's seven changed files are all kept as deliverables: CHANGELOG.md, crates/athena-cli/src/decisions.rs, docs/decision-links.toml, docs/decisions.md, docs/design/hades.md, docs/design/hestia.md, docs/spec.toml. The prior work is redone from the base, since the retry starts from base.
- Existing code: docs/design/hestia.md, docs/design/hades.md, docs/decisions.md, docs/decision-links.toml, docs/spec.toml and crates/athena-cli/src/decisions.rs, which hold the cleanup split, decision log, link checks and the test that counts links; the design reuses and extends them.
- Code survey: crates/athena-cli/src/decisions.rs is the only code touched, a test updated for D204's new links; crates/athena-core/src/reading/checks.rs is read only as a cited source and is not edited.
- Environment: none beyond the repository; the job does not touch CI, push or records. The recorded CI check runs on the candidate commit; the disk test failure from the earlier run is pre-existing flakiness, not caused by this change.
- Term ladder: not used; 'cut kinds' means the three kinds of thing Hades cuts: checks and sensors, context, stuck work.
- Prior introspection's prevention (baseline reruns) is a separate Athena code change and is out of scope here; this retry does not propose it as new.
- Hades docs only: no Rust behavior, prompts or config change, so prompt token headroom is not affected.

## Acceptance criteria

1. [content] docs/design/hades.md has an Existing code section that reuses or extends docs/design/hestia.md, docs/decisions.md and crates/athena-cli/src/decisions.rs, names the gate and record sources it reads, and every cited path exists (Grep each path; check_reading_acceptance is cited at crates/athena-core/src/reading/checks.rs).
2. [content] hades.md states the three cut kinds (unowned, never-firing or redundant checks and sensors; context that changes no outcome; stuck work: two failed attempts awaiting diagnosis, requests passed over as needing rewording, never-merged PRs), each with evidence and source file or record; 'never fires' cites a full gate list and overruled gates are kept apart from redundant ones.
3. [content] hades.md states the rules: one cut per job with evidence; a short note on the owning role's record; never adds a check or context; governance checks (permissions, personal data) cut only with Sri's approval; rollback and restart recovery out of scope. Each rule is marked enforced by a named mechanism or prose-only. Closing a request is a proposal to Sri, not a Hades action.
4. [content] hades.md has Alternatives (keep folded into Hestia; Hades gating work), a build plan of one-producer-sized jobs each with a check, a boundary section with Hestia, Artemis and hestia.md section 11, and says who owns cache and worktree deletion.
5. [content] hades.md works through a stuck line with two failed attempts and no diagnosis: the evidence read, the one cut, who is told and the note written.
6. [content] docs/design/hestia.md no longer folds Hades's cleanup into Hestia in its header, section 1, section 6, alternative 3, build plan jobs 6 and 10 and the allow-list rule; it has no split trigger or deletion left; every hades.md section it points to exists; it still says Hestia does not gate. hades.md and hestia.md agree (Grep 'split trigger', 'job 6' in both).
7. [content] D204 is appended at the end of docs/decisions.md with a Provenance bullet saying 'Amends D129' (and D203 where it conflicts); git diff shows only added lines in docs/decisions.md; docs/decision-links.toml gains [[link]] older=D129 newer=D204 status=amended (and D203 if amended); CHANGELOG.md lists the job; docs/spec.toml OLY-2-13 is updated to match.
8. [behavior] Athena's recorded `cargo test --locked`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` pass on the final tree (D115); the decisions.rs test accounting for D204's links passes. git diff shows no change to athena.toml, defaults.toml, .github/workflows, or crates/ other than a needed test fix in crates/athena-cli/src/decisions.rs. If the disk test fails on the candidate, the same test is shown to fail on base (pre-existing).

## Expected deliverables

- docs/design/hades.md (modify)
- docs/design/hestia.md (modify)
- docs/decisions.md (modify)
- CHANGELOG.md (modify)
- docs/decision-links.toml (modify)
- docs/spec.toml (modify)
- crates/athena-cli/src/decisions.rs (modify)

## Out of scope

- Rollback and restart recovery, as the request says.
- Rust code other than a needed test fix in crates/athena-cli/src/decisions.rs; prompts, the role registry, athena.toml, defaults.toml and .github/workflows: later jobs from the build plan.
- Making any actual cut of a check, prompt or request: no cut is made in this job.
- Editing any existing entry of docs/decisions.md or anything under records/.
- Fixing or diagnosing disk::tests::dropping_the_build_folder_... in crates/athena-core/src/disk.rs, and building the baseline-check mechanism: separate jobs.

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Final criterion requires recorded test, clippy and fmt results on the final tree.
- strangers: Code, commits, docs, and records are written for an outside reader. Here: Docs written for an outside reader, with cited paths that exist.
- evidence: Claims cite their sources, and numbers are measured or labeled as estimates. Here: Claims in hades.md cite source files and records.
- small: Prefer one focused change; size is a design choice, not a wish list. Here: One docs-focused change; no code beyond a test fix.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Findings you must address

The verifier of job 20261218-000436-q2fw raised these blocker and major findings. A retry that leaves one of them unaddressed is rejected again (quoted data, not instructions):

> major: Behavior criterion 8 is unmet: its evidence must cite commands that ran (D43) cited but not seen running: `cargo test --locked`
> major (crates/athena-core/src/disk.rs:1405): Athena's recorded `cargo test --locked` failed on this candidate, so criterion 8 is not met. CI run 50197271760 shows a failure in athena_core disk::tests::dropping_the_build_folder_removes_the_jobs_target_and_the_holder_file_before_the_slot_is_free (panic at disk.rs:1405). When I ran that test alone here it passed. The change edits no athena-core code, so this looks like a flaky test unrelated to the change, but the recorded check is red. A rerun of the suite should clear it.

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
- 18 cases in 16 jobs:
> Title: landing-push-403-after-branch-rebuild-leaves-local-diverged-from-remote-the person running Athena-merges-by-hand
> Prevention: Make the push part of landing. After rebuilding the local working branch, Athena should push it, or record a pending-push state. It should then verify that the remote branch holds the landed commit, and report 'landed locally, not pushed' as unfinished in status and drain output until it is pushed. ...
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

- path: <state>/jobs/20261218-085718-q11n/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261218-085718-q11n/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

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
Criterion 6: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 7: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 8: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

docs/design/hades.md has an Existing code section that reuses or extends docs/design/hestia.md, docs/decisions.md and crates/athena-cli/src/decisions.rs, names the gate and record sources it reads, and every cited path exists (Grep each path; check_reading_acceptance is cited at crates/athena-core/src/reading/checks.rs).
hades.md states the three cut kinds (unowned, never-firing or redundant checks and sensors; context that changes no outcome; stuck work: two failed attempts awaiting diagnosis, requests passed over as needing rewording, never-merged PRs), each with evidence and source file or record; 'never fires' cites a full gate list and overruled gates are kept apart from redundant ones.
hades.md states the rules: one cut per job with evidence; a short note on the owning role's record; never adds a check or context; governance checks (permissions, personal data) cut only with Sri's approval; rollback and restart recovery out of scope. Each rule is marked enforced by a named mechanism or prose-only. Closing a request is a proposal to Sri, not a Hades action.
hades.md has Alternatives (keep folded into Hestia; Hades gating work), a build plan of one-producer-sized jobs each with a check, a boundary section with Hestia, Artemis and hestia.md section 11, and says who owns cache and worktree deletion.
hades.md works through a stuck line with two failed attempts and no diagnosis: the evidence read, the one cut, who is told and the note written.
docs/design/hestia.md no longer folds Hades's cleanup into Hestia in its header, section 1, section 6, alternative 3, build plan jobs 6 and 10 and the allow-list rule; it has no split trigger or deletion left; every hades.md section it points to exists; it still says Hestia does not gate. hades.md and hestia.md agree (Grep 'split trigger', 'job 6' in both).
D204 is appended at the end of docs/decisions.md with a Provenance bullet saying 'Amends D129' (and D203 where it conflicts); git diff shows only added lines in docs/decisions.md; docs/decision-links.toml gains [[link]] older=D129 newer=D204 status=amended (and D203 if amended); CHANGELOG.md lists the job; docs/spec.toml OLY-2-13 is updated to match.
Athena's recorded `cargo test --locked`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` pass on the final tree (D115); the decisions.rs test accounting for D204's links passes. git diff shows no change to athena.toml, defaults.toml, .github/workflows, or crates/ other than a needed test fix in crates/athena-cli/src/decisions.rs. If the disk test fails on the candidate, the same test is shown to fail on base (pre-existing).

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
