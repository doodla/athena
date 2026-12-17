# Job 20261216-203231-gkya: Re-verify and land stale jobs whose files don't overlap main's changes

## Request (verbatim)

> try again on 20261216-121048-gg00

## Reading (accepted by the user)

Retry of job 20261216-121048-gg00, redirected to the root cause its critic found. The seven evidence jobs were already read and grouped on their deliverables, but each went stale because a sibling landed disjoint governed content (the landing fingerprint's class: everything except records/ and owner paths). The fix is to carry a verified stale job onto the new main and re-verify it. The audience is the maintainer reading the drain log and tests.

Assumptions:
- Previous result, job 20261216-121048-gg00: it failed in planning with no candidate files, so there is no work to keep. Its critic's findings are addressed as follows. (1) The 'governed' misreading is fixed: governed content means the landing fingerprint class in crates/athena-git/src/attrs.rs:135-139, and admission::is_governance is not used. (2) The unproven root cause is replaced by one the evidence shows. (3) The retry-item finding (use the new job's reading, not the old job's) no longer applies, because no pre-start serialization check is built. (4) The directory-versus-file overlap finding no longer applies, because the is_governance narrowing is dropped.
- Root cause as read: land.rs reports staleness whenever the governed fingerprint on main differs from the job's base, even if the changed files are disjoint from the job's own diff. The evidence jobs were all pre-read retries, so drain.rs paths_disjoint and the topics.rs deliverables grouping already applied to them. Serializing by deliverables would have prevented none. Athena has no path to move verified work onto a new base. The producer must first check this against the cited records or HISTORY and state in the change how many of the seven the new rule would have rescued.
- Code survey: read crates/athena-cli/src/drain.rs (SHARED_APPEND_ONLY at 1083, paths_disjoint at 1107, pick_ahead at 3162) and crates/athena-git/src/attrs.rs (fingerprint at 139). The producer must read crates/athena-core/src/land.rs (plan and the stale outcome), crates/athena-core/src/run/mod.rs (go, landing and verification entry) and crates/athena-core/src/verify.rs. Entry point is the landing step of a verified job. The order is: fingerprint compare, then stale. The change adds: list files changed on main since the job's base, compare them to the job's candidate paths, and if disjoint re-apply the candidate on the new main, re-run the recorded checks and the verifier, then land. Otherwise queue one retry from the new base that keeps the original request. No record or data file is added, so no check_record_file or AnyRecord change is expected.
- Existing code: extend land.rs staleness handling and the landing path in crates/athena-core/src/run/mod.rs and crates/athena-git; reuse the fingerprint and classify code in crates/athena-git/src/attrs.rs and paths_disjoint-style path comparison. Do not add a second governed-path list.
- Term ladder: 'governed content' means the landing fingerprint's class, which is every path except records/ and owner paths. It does not mean the is_governance config-file list in admission.rs.
- Reused field: the stale outcome and 'governed content changed' reason text in land.rs is kept as is for the overlapping case. athena.toml and defaults.toml are not changed; Consumers: none found.
- The rule only widens landing, because it lets a stale job land after re-verification. It adds no refusal rule, so no refusal-rate figure applies.

## Acceptance criteria

1. [behavior] A new test, built from the recorded shape of one evidence job (a verified job with deliverables disjoint from a sibling's landed governed change), shows the job lands after re-running checks and verifier on the new main, with no new producer run. It must fail on the base. Run `cargo test` and the test named in the diff.
2. [behavior] A new test where main's changed files overlap the job's own changed paths shows exactly one retry queued from the new base with the original request kept, and nothing landed. Run `cargo test`.
3. [behavior] Existing parallel and serial landing tests still pass, and a max_concurrency 1 drain gives the same order and outcomes as before. Run `cargo test`.
4. [content] The diff in land.rs, run/mod.rs or drain.rs defines governed content through the attrs.rs fingerprint and classify, and reuses an existing path-overlap rule. It does not use admission::is_governance and adds no second hard-coded governed-path list.
5. [content] A new appended docs/decisions.md entry with a Provenance bullet states the root cause the evidence shows (stale from disjoint sibling landings, not from overlap, with how many of the seven evidence jobs it covers) and the rule. docs/design/parallel-jobs.md is updated to match. No existing decision entry is edited. docs/decision-links.toml changes only if the entry amends an earlier decision.
6. [content] CHANGELOG.md has an entry for an outside reader that names the same evidence-backed root cause and the fix, and claims nothing the data does not show.
7. [behavior] Athena's recorded fmt, clippy and test checks on the final tree pass. Nothing under records/, athena.toml or defaults.toml changes, and only the deliverables change.

## Expected deliverables

- crates/athena-core/src/land.rs (modify)
- crates/athena-core/src/run/mod.rs (modify)
- crates/athena-cli/src/drain.rs (modify)
- docs/design/parallel-jobs.md (modify)
- docs/decisions.md (modify)
- CHANGELOG.md (modify)
- docs/decision-links.toml (modify)
- crates/athena-git/src/lib.rs (modify)

## Out of scope

- Serializing jobs by overlapping deliverables before they start, and any use of admission::is_governance. Plan groups already do the overlap grouping. The prior candidate had no changes, so nothing from it is kept.
- Retrying the seven earlier stale jobs themselves (egnb, qbwe, h7je, k8mh, 0j4b, 042815-ntc7, 030952-0f7a); their changes are dropped.
- Changing athena.toml, defaults.toml, CI workflows or the [parallel] max_concurrency ceiling.
- Splitting drain.rs or any other refactor.
- Editing or annotating any existing entry in docs/decisions.md or anything under records/.

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criteria check a stale job landing after re-verification, not the existence of code.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The fix targets the stale-on-disjoint-change gap shown by the evidence, not the one instance.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: Criteria require cargo test, clippy and fmt to pass.
- strangers: Code, commits, docs, and records are written for an outside reader. Here: The decision and CHANGELOG entries are written for an outside reader.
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

- path: <state>/jobs/20261216-203231-gkya/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261216-203231-gkya/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## What the verifier sees

The verifier sees only the candidate diff, in a fresh snapshot. It does not see your commands, output, or reasoning. Evidence for a behavior criterion must cite commands the verifier can run itself in that snapshot; your own git status and git diff runs do not count as evidence. Commit hashes made during verification do not exist in the real history, so never pin or cite a commit hash made during verification in code, docs, or design-revision text (BRIEF.md included); describe the content instead. The one exception is the pinned instance: when the brief has a "Pinned source" section, cite its url, ref and SHA as given.

## Make your evidence checkable

Every acceptance criterion must be checkable from the snapshot, the diff or the commands the verifier runs, never from the producer's report or change description, which the verifier does not see. Prefer a test in your change that shows the property. Add a new file for evidence only when a deliverable or a criterion names it. Your report is still where you state what you ran or read; the rule only means the verifier does not rely on it. If a criterion can be shown only from your report, report it unmet and begin its evidence with `not checkable by the verifier`; do not invent a file.

## How the verifier checks each criterion

The verifier sees only the diff and the commands it runs itself. Before you report, check each criterion yourself the way its line below says, and give that evidence in its criteria_check entry. This is guidance: nothing here refuses or holds your work.

Criterion 1: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 2: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 3: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 4: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 5: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 6: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 7: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

A new test, built from the recorded shape of one evidence job (a verified job with deliverables disjoint from a sibling's landed governed change), shows the job lands after re-running checks and verifier on the new main, with no new producer run. It must fail on the base. Run `cargo test` and the test named in the diff.
A new test where main's changed files overlap the job's own changed paths shows exactly one retry queued from the new base with the original request kept, and nothing landed. Run `cargo test`.
Existing parallel and serial landing tests still pass, and a max_concurrency 1 drain gives the same order and outcomes as before. Run `cargo test`.
The diff in land.rs, run/mod.rs or drain.rs defines governed content through the attrs.rs fingerprint and classify, and reuses an existing path-overlap rule. It does not use admission::is_governance and adds no second hard-coded governed-path list.
A new appended docs/decisions.md entry with a Provenance bullet states the root cause the evidence shows (stale from disjoint sibling landings, not from overlap, with how many of the seven evidence jobs it covers) and the rule. docs/design/parallel-jobs.md is updated to match. No existing decision entry is edited. docs/decision-links.toml changes only if the entry amends an earlier decision.
CHANGELOG.md has an entry for an outside reader that names the same evidence-backed root cause and the fix, and claims nothing the data does not show.
Athena's recorded fmt, clippy and test checks on the final tree pass. Nothing under records/, athena.toml or defaults.toml changes, and only the deliverables change.

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
