# Job 20261223-114608-cxpx: Match governance names only in a request's own words, not copied

## Request (verbatim)

> In check_governance_coverage (crates/athena-core/src/reading/checks.rs), match GOVERNANCE_BY_NAMED_PATH phrases only against the request's own words. Leave out the sections the steward request builder copies in ("## Source", "## Evidence" and quoted records), so a file name that appears only in quoted evidence (here "./setup.sh" in a copied audience rating) no longer refuses the reading. Add a test: a steward-built request whose evidence quotes setup.sh, and whose own text does not name it, passes the check. A request whose own text names setup.sh is still refused. Then make sure the still-queued homepage evidence fix (20261220-171405-hdva) can be read and run. Add a CHANGELOG.md entry.
> 
> Acceptance:
> - The change is made as described: The reading rule check_governance_coverage matches governance file names inside copied evidence, so the queued fix for the live homepage error was dropped as impossible
> - No unrelated behavior changes; the existing tests pass
> - fmt, clippy and test pass
> 
> Files: crates/athena-core/src/reading/checks.rs, ./setup.sh, CHANGELOG.md

## Reading (accepted by the user)

Make check_governance_coverage ignore the "## Source" onward text (Source, Evidence, quoted records) of a steward-built approved-work request, so a file name only in copied evidence (e.g. "./setup.sh") no longer refuses the reading; this unblocks queued job 20261220-171405-hdva. Add tests for both cases and a CHANGELOG entry.

Assumptions:
- Code survey: read crates/athena-core/src/reading/checks.rs (check_governance_coverage, GOVERNANCE_BY_NAMED_PATH, has_phrase use on the lowercased request), crates/athena-core/src/reading/terms.rs (APPROVAL_ANCHOR, plain_request_prose which already stops at the '## Source' line of an approved-work request), crates/athena-core/src/work_decisions.rs (approve_request builds the steward request with '## Source' and '## Evidence'), and tests in crates/athena-core/src/reading.rs near line 5517. Entry point is check_governance_coverage(reading, request); the change narrows only the text matched in the phrase loop, not the deliverable-based checks. No record or data file is added, so no AnyRecord/check_record_file change.
- Goal and audience: the Athena operator and the drain, who need the queued homepage fix to be readable; the reading rule must still refuse requests whose own text names a governance file.
- Own words means: for a request containing APPROVAL_ANCHOR, the text before the '## Source' line; any other request is matched whole, as now. Existing helper in terms.rs is reused or extended rather than a new parser.
- This request's own text names setup.sh (its Files line), so this reading lists setup.sh in out_of_scope as unchanged and names it in a criterion; xtask changes belong to job 20261220-171405-hdva.
- Job 20261220-171405-hdva (queued, never verified, no candidate, 0 changed files, 0 findings) is not retried here: its site/decisions change is kept as separate queued work and is dropped from this change. This change addresses its blocker, that the reading was refused because copied evidence named setup.sh, so it can be read and dispatched afterwards.
- Environment: none reached; no workflow, push or records read. Running the queued job itself is done by Athena's drain after this lands, not by this change.
- Expected 1% of newly refused readings: the change only refuses fewer readings.

## Acceptance criteria

1. [content] In crates/athena-core/src/reading/checks.rs, the phrase loop over GOVERNANCE_BY_NAMED_PATH in check_governance_coverage matches against the request text before the '## Source' heading of a steward-built (APPROVAL_ANCHOR) request, and against the whole request otherwise (visible in git diff).
2. [content] A new test in crates/athena-core/src/reading.rs builds a request in the shape of work_decisions::approve_request whose '## Evidence' quotes './setup.sh' and whose own text does not name it; check_governance_coverage returns Ok for a reading that does not cover setup.sh.
3. [content] A new test shows a steward-built request whose own text (before '## Source') names setup.sh is still refused, with the error naming setup.sh; the existing test a_request_naming_a_governance_path_is_refused_until_it_is_covered is unchanged.
4. [content] CHANGELOG.md has a new entry under Unreleased describing that governance file names are matched only in the request's own words and not in copied evidence, citing job 20261220-171405-hdva.
5. [content] setup.sh is not changed by the diff (out_of_scope); git diff touches only checks.rs, reading.rs (tests) and CHANGELOG.md, with no change to xtask/ and no unrelated behavior change.
6. [behavior] Run cargo test -p athena-core: the two new tests and all existing governance and defined-terms tests pass.
7. [behavior] Run cargo fmt --check and cargo clippy --all-targets (or Athena's recorded checks on the same tree) and cargo test: all pass.

## Expected deliverables

- crates/athena-core/src/reading/checks.rs (modify)
- crates/athena-core/src/reading.rs (modify)
- CHANGELOG.md (modify)
- crates/athena-core/src/reading/terms.rs (modify)

## Out of scope

- setup.sh (named in the request's Files line; not changed)
- xtask/src/site.rs and xtask/src/decisions.rs and the homepage evidence fix itself (job 20261220-171405-hdva, left queued as separate work)
- Other reading checks, athena.toml, defaults.toml and workflows
- Changes to check_defined_terms behavior

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criteria check that evidence-only mentions pass and own-text mentions are still refused, by tests that run.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: New tests plus cargo test, clippy and fmt.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: Fixes the matched text of the rule, not the one request.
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

- path: <state>/jobs/20261223-114608-cxpx/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261223-114608-cxpx/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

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
Criterion 6: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 7: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

In crates/athena-core/src/reading/checks.rs, the phrase loop over GOVERNANCE_BY_NAMED_PATH in check_governance_coverage matches against the request text before the '## Source' heading of a steward-built (APPROVAL_ANCHOR) request, and against the whole request otherwise (visible in git diff).
A new test in crates/athena-core/src/reading.rs builds a request in the shape of work_decisions::approve_request whose '## Evidence' quotes './setup.sh' and whose own text does not name it; check_governance_coverage returns Ok for a reading that does not cover setup.sh.
A new test shows a steward-built request whose own text (before '## Source') names setup.sh is still refused, with the error naming setup.sh; the existing test a_request_naming_a_governance_path_is_refused_until_it_is_covered is unchanged.
CHANGELOG.md has a new entry under Unreleased describing that governance file names are matched only in the request's own words and not in copied evidence, citing job 20261220-171405-hdva.
setup.sh is not changed by the diff (out_of_scope); git diff touches only checks.rs, reading.rs (tests) and CHANGELOG.md, with no change to xtask/ and no unrelated behavior change.
Run cargo test -p athena-core: the two new tests and all existing governance and defined-terms tests pass.
Run cargo fmt --check and cargo clippy --all-targets (or Athena's recorded checks on the same tree) and cargo test: all pass.

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
