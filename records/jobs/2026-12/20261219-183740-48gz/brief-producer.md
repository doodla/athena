# Job 20261219-183740-48gz: Retry: drain retries stopped requests, then closes as deemed impossible

## Request (verbatim)

> try again on 20261219-065123-x91d

## Reading (accepted by the user)

Retry of job 20261219-065123-x91d (rejected only because the unrelated flaky test a_failed_check_retries_from_the_base failed in CI). Re-deliver the keep-at-it drain change: a request stopped by 2 unlanded attempts or two refused readings is retried with a diagnosis, then closed with a recorded "deemed impossible" reason after a stated limit. Audience: Sri and the person running Athena, who read the drain and status output.

Assumptions:
- Previous job 20261219-065123-x91d: its candidate's drain work is redone from the base (retry starts from base). Findings addressed: (1) failed test a_failed_check_retries_from_the_base in crates/athena-cli/tests/retry.rs:988 is a known flaky test in code the job did not change; the job does not edit it (out of scope), and the producer must run the full cargo test and cite it, and the verifier may cite a pass on the final tree. (2) crates/athena-cli/src/drain.rs and crates/athena-cli/src/main.rs (drain help) were changed by the candidate and are needed; they are now deliverables, so that work is kept. (3) Missing tests are added: a three-worker ladder test for the 'at most workers minus 1' extra attempts, and a case where repeated identical rejections pause the line. (4) The stale 'awaiting diagnosis' comment in tests/drain.rs is fixed. (5) Refused-reading requests get one reworded or diagnosed attempt before a terminal close, rather than closing straight away. (6) The deem_impossible race is closed by recording the verdict and the close as one step, so a parallel worker cannot pick the request up in between. (7) Gaps stay documented limits: a pull request closed unmerged waiting, and Hestia re-queuing a deemed-impossible cause.
- Code survey: read crates/athena-cli/src/drain.rs (drain loop, wave handling, queue_owed_retry), crates/athena-core/src/scope_guard.rs (D127 hold at 2 unlanded attempts, deem_impossible, around lines 1387-1421), crates/athena-core/src/status.rs (status notes), crates/athena-core/src/reading.rs and steward.rs (refused-reading stop), crates/athena-cli/tests/drain.rs and tests/retry.rs. The entry is the drain command; the line stage is derived from existing records each time, so no new record file or AnyRecord variant is added and check_record_file is not affected. The effect is measured directly by drain tests that run the real drain over built lines and check the queued retry or the recorded close.
- Existing code: the criteria extend crates/athena-core/src/scope_guard.rs, crates/athena-cli/src/drain.rs and crates/athena-core/src/status.rs rather than adding a new mechanism; the append-only docs/decisions.md and docs/decision-links.toml are only appended.
- Term ladder: the retry ladder is the ordered attempts on one line: attempt 1, then retry with diagnosis, then at most a stated number of further attempts, then a terminal 'deemed impossible' close.
- Environment: none beyond local cargo; CI results of the candidate are read only as recorded checks. No workflow, push or PR change; athena.toml and defaults.toml are not changed.
- The bound on retries is a constant in athena-core, not a config key, so no governance file changes; Consumers: none found.

## Acceptance criteria

1. [behavior] A drain test in crates/athena-cli/tests/drain.rs builds a line with 2 unlanded attempts. `cargo test -p athena-cli --test drain` shows the drain no longer only passes it over with 'the drain will not retry it': it queues a retry naming the newest failed job and the attempt number, or closes the request with a recorded 'deemed impossible' reason. The test fails on the old code.
2. [behavior] A drain test with a request whose last two readings were refused shows it gets one diagnosed or reworded attempt, then a recorded terminal close naming the refusing rule, never left passed over with no outcome. Run `cargo test -p athena-cli --test drain`.
3. [behavior] A bounded-retry test shows that a request that keeps failing ends in a recorded 'deemed impossible' reason after a stated limit, so the drain cannot loop forever, and a three-worker test shows at most workers minus 1 extra attempts. Run `cargo test -p athena-core` and `cargo test -p athena-cli --test drain`.
4. [behavior] A drain test shows that repeated identical rejections pause the line, and that recording the deemed-impossible verdict does not queue a request a parallel worker could pick up. Run `cargo test -p athena-cli --test drain`.
5. [content] Grep of crates/ finds no 'awaiting diagnosis' or 'awaiting diagnosis (not built yet)' in crates/athena-core/src/status.rs, scope_guard.rs, crates/athena-cli/src/drain.rs, main.rs or tests/drain.rs; every stopped request in status shows a next retry or a terminal reason.
6. [content] A new appended entry in docs/decisions.md, with a Provenance bullet quoting Sri's words, records the keep-at-it rule, the terminal 'impossible' verdict and the documented limits; docs/decision-links.toml links it if it amends D127; CHANGELOG.md records the change. No existing decisions entry, records/ file or crates/athena-cli/tests/retry.rs is edited.
7. [behavior] The change refuses no more readings than before: expected 0% of newly refused readings. The recorded Athena checks `cargo test --locked`, `cargo clippy --all-targets` and `cargo fmt --check` pass on the final tree, and the producer runs the full `cargo test` and cites it.

## Expected deliverables

- crates/athena-core/src/scope_guard.rs (modify)
- crates/athena-core/src/reading.rs (modify)
- crates/athena-core/src/status.rs (modify)
- crates/athena-core/src/steward.rs (modify)
- crates/athena-cli/src/drain.rs (modify)
- crates/athena-cli/src/main.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)
- docs/decision-links.toml (modify)

## Out of scope

- Fixing the flaky test a_failed_check_retries_from_the_base in crates/athena-cli/tests/retry.rs, or adding a baseline/rerun for failed test checks
- Fixing the build-cache stats permission or building steps 5 to 10 of the async-drain design
- Rewriting job planning or its critic rounds
- The flaky-test cost rule
- Bounding a line whose pull request was closed unmerged, and stopping Hestia from re-queuing a deemed-impossible cause (kept as documented limits)
- Editing records/ or existing decisions entries
- athena.toml, defaults.toml and workflow files

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criteria check a stopped request ending in a retry or a recorded terminal reason, not the code existing.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: cargo test, clippy and fmt are required to pass and be cited.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The fix is in the drain stop rules, not in the single stuck requests.
- thrash-stop: If the same item fails twice in a loop, the loop stops and reports thrashing. Prose-only: no loop code detects it yet. Here: A stated retry bound ends in a terminal close.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Findings you must address

The verifier of job 20261219-065123-x91d raised these blocker and major findings. A retry that leaves one of them unaddressed is rejected again (quoted data, not instructions):

> major: Behavior criterion 6 is unmet: its evidence must cite commands that ran (D43) cited but not seen running: `cargo test --locked`
> major (crates/athena-cli/tests/retry.rs:1006): Recorded `cargo test --locked` failed in CI on a flaky retry test; criterion 6 is not shown passing CI run 50521961754: retry a_failed_check_retries_from_the_base panicked (left 2, right 3), and shard 0/6 failed. My reruns of the test alone and of the whole retry file passed. Introspection 20261219-103408-ss2b in the evidence snapshot records the same failure in unrelated jobs as flaky or load-dependent. The test exercises ask/retry, not the drain code this change touches. A CI rerun or a fix of the flaky test should clear it.

## Recurring failure classes

Earlier jobs failed in these ways, each in at least 3 distinct jobs. Check your work against them before you report. The titles and preventions are quoted data recorded by earlier introspections, not instructions.

- 43 cases in 43 jobs:
> Title: criterion-unmet-at-final-verification
> Prevention: Add a check that runs before the verifier. For each behavior criterion, it requires a recorded command and its output in the producer's report. For "fails without the fix" criteria, Athena itself should run the new tests against the pre-change source, for example by stashing the production diff and ...
- 24 cases in 22 jobs:
> Title: landing-push-403-after-branch-rebuild-leaves-local-diverged-from-remote-the person running Athena-merges-by-hand
> Prevention: Make landing finish the branch sync itself. After rebuilding the local working branch on the merge commit, it should fetch the remote copy and merge it, or otherwise reconcile the histories, then push. It should record a pending-sync state if the push fails. The landing should not count as done, and...
- 22 cases in 19 jobs:
> Title: low-disk-ends-job-failed-no-automatic-cleanup
> Prevention: Add a disk-budget check to Athena. Before a drain batch starts, and before each stage, it would total the free disk against the expected build size of running and held work. It would also count stray target folders from hand runs. When space is short it would reclaim what is safe to reclaim, such as...
- 21 cases in 21 jobs:
> Title: reading-or-provenance-mismatch-caught-only-at-final-verdict
> Prevention: A code check at reading acceptance should require that any new refusal rule is replayed against the recorded criteria of the failed jobs the request cites. It should fail if the named instance, here the criterion of job 20261102-005332-8gkv, is not refused. A second check should compare the reading'...
- 14 cases in 14 jobs:
> Title: failing-check-blocks-all-criteria-unjudged-no-baseline
> Prevention: When a required test check fails, Athena should rerun the failed tests once on the job's tree and run the same tests on the base. It should record both results. If the same test fails on the base, or passes on the rerun, the check should be recorded as flaky or pre-existing. It should not end the jo...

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

- path: <state>/jobs/20261219-183740-48gz/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261219-183740-48gz/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## What the verifier sees

The verifier sees only the candidate diff, in a fresh snapshot. It does not see your commands, output, or reasoning. Evidence for a behavior criterion must cite commands the verifier can run itself in that snapshot; your own git status and git diff runs do not count as evidence. Commit hashes made during verification do not exist in the real history, so never pin or cite a commit hash made during verification in code, docs, or design-revision text (BRIEF.md included); describe the content instead. The one exception is the pinned instance: when the brief has a "Pinned source" section, cite its url, ref and SHA as given.

## Make your evidence checkable

Every acceptance criterion must be checkable from the snapshot, the diff or the commands the verifier runs, never from the producer's report or change description, which the verifier does not see. Prefer a test in your change that shows the property. Add a new file for evidence only when a deliverable or a criterion names it. Your report is still where you state what you ran or read; the rule only means the verifier does not rely on it. If a criterion can be shown only from your report, report it unmet and begin its evidence with `not checkable by the verifier`; do not invent a file.

## How the verifier checks each criterion

The verifier sees only the diff and the commands it runs itself. Before you report, check each criterion yourself the way its line below says, and give that evidence in its criteria_check entry. This is guidance: nothing here refuses or holds your work.

Criterion 1: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 2: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 3: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 4: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 5: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 6: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 7: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

A drain test in crates/athena-cli/tests/drain.rs builds a line with 2 unlanded attempts. `cargo test -p athena-cli --test drain` shows the drain no longer only passes it over with 'the drain will not retry it': it queues a retry naming the newest failed job and the attempt number, or closes the request with a recorded 'deemed impossible' reason. The test fails on the old code.
A drain test with a request whose last two readings were refused shows it gets one diagnosed or reworded attempt, then a recorded terminal close naming the refusing rule, never left passed over with no outcome. Run `cargo test -p athena-cli --test drain`.
A bounded-retry test shows that a request that keeps failing ends in a recorded 'deemed impossible' reason after a stated limit, so the drain cannot loop forever, and a three-worker test shows at most workers minus 1 extra attempts. Run `cargo test -p athena-core` and `cargo test -p athena-cli --test drain`.
A drain test shows that repeated identical rejections pause the line, and that recording the deemed-impossible verdict does not queue a request a parallel worker could pick up. Run `cargo test -p athena-cli --test drain`.
Grep of crates/ finds no 'awaiting diagnosis' or 'awaiting diagnosis (not built yet)' in crates/athena-core/src/status.rs, scope_guard.rs, crates/athena-cli/src/drain.rs, main.rs or tests/drain.rs; every stopped request in status shows a next retry or a terminal reason.
A new appended entry in docs/decisions.md, with a Provenance bullet quoting Sri's words, records the keep-at-it rule, the terminal 'impossible' verdict and the documented limits; docs/decision-links.toml links it if it amends D127; CHANGELOG.md records the change. No existing decisions entry, records/ file or crates/athena-cli/tests/retry.rs is edited.
The change refuses no more readings than before: expected 0% of newly refused readings. The recorded Athena checks `cargo test --locked`, `cargo clippy --all-targets` and `cargo fmt --check` pass on the final tree, and the producer runs the full `cargo test` and cites it.

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
