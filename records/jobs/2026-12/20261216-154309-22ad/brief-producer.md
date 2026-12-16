# Job 20261216-154309-22ad: Give landing the push permission and pushed heads before it rebuilds

## Request (verbatim)

> Priority: high
> 
> Fix the root cause of a repeated failure: The landing combines two defects that the earlier cases showed separately. It rebuilds or resets the
> 
> The same cause has produced failures in more than one job. Find the cause where it originates and fix it there, so the whole class is prevented; do not work around one instance.
> 
> First ask what information the failing stage lacked, and change the code so that information is given to it: in its brief, in the system facts it is shown, or in the inputs its reader receives. Prefer this over any rule that refuses work.
> 
> A refusal rule is allowed only when giving the stage that information cannot prevent the failure. A request that adds one must state the expected share of past accepted readings the rule would refuse.
> 
> Failure class: landing-push-403-after-branch-rebuild-leaves-local-diverged-from-remote-the person running Athena-merges-by-hand (20261215-153722-ye9n)
> Cause: The landing combines two defects that the earlier cases showed separately. It rebuilds or resets the local branch onto main's merge commit without keeping the pushed history as an ancestor. It also treats the push as a final step with no pr...
> Seen 6 time(s) in 6 jobs. The introspections that record it:
> Introspection 20261215-153708-4ptf (job 20261215-072127-qat6); prevention it proposed: Make landing safe to push in three steps. First, before landing, check that the credential can write to the working branch and delete the CI branch, and stop with a clear permission message if it cannot. Second, when finishing, rebuild the ...
> Introspection 20261215-205351-b1xx (job 20261109-152932-vcpz); prevention it proposed: Change landing so that it (1) checks push permission to the working branch before landing and holds the batch with a clear permission message after a repeated 403; (2) moves the local branch onto the merged commit only after the push succee...
> Introspection 20261216-054159-6nfs (job 20261216-034340-6mrx); prevention it proposed: Make the landing push recoverable, in four parts. (1) Before landing, preflight that the credential can write to the working branch, and stop with a clear permission message if it cannot. (2) Rebuild the local branch only after the push suc...
> Introspection 20261216-074248-acjz (job 20261213-143714-p3ma); prevention it proposed: Make the landing push a checked step. Before landing, preflight that the credential can push to the working branch and refuse to start if it cannot. Keep a pending-push state. Rebuild the local branch only after the push succeeds. If the pu...
> Introspection 20261216-120943-5w12 (job 20261216-095326-fn2z); prevention it proposed: Change landing so the push is checked and sequenced before any local rewrite. Before landing, probe write access to the working branch and hold the landing with a clear permission message if the probe fails. Push first, and rebuild or reset...
> Introspection 20261216-154250-j0wq (job 20261216-124855-1ebq); prevention it proposed: Make landing push-safe in three parts. First, check before landing that the credential can write to the working branch, and refuse early with a clear permission message if it cannot. Second, rebuild or move the local branch only after the p...
> 
> Acceptance:
> - The root cause is named in the change description and fixed where it originates, not at one instance
> - A test fails without the change and passes with it, for the cause and not only for one job
> - fmt, clippy and test pass
> 
> Files: crates/

## Reading (accepted by the user)

Root cause: landing lacked two inputs, whether the credential can write the work branch and what origin holds, and treated the push as the last step. `rebuild_after_merge` already reads origin heads and pushes before it moves the local branch; this job adds the missing permission input, so a 403 is found before the merge and the local branch never diverges. It also covers the earlier jobs 20261215-072127-qat6, 20261109-152932-vcpz and 20261216-034340-6mrx.

Assumptions:
- Goal and audience: the person running Athena, who today merges by hand after a landing push gets a 403 and the local branch has diverged from origin; the checker is the verifier running cargo tests.
- Code survey: read crates/athena-core/src/land.rs (rebuild_after_merge, rebuild, resync_tip_keeping, check_push, published_heads) and grep of crates/athena-core/src/gh/ (landing.rs land_pr; early.rs push_ci_branch). rebuild_after_merge already reads origin heads, pushes first and moves the local branch last; no code probes write permission before the merge (grep for 403, preflight and can_push finds only tests in gh/tests.rs). No record or data file is added, so check_record_file, AnyRecord and the round-trip test are unaffected. Behavior is measured directly by tests that drive rebuild_after_merge and land_pr against a fake Remote (see crates/athena-core/src/test_support.rs) and a local bare origin.
- Environment: the landing runs on the maintainer's machine as the Athena process, using the credential Athena already has for origin. Its existing reach is read of origin work-branch heads, push (write) of work branches, and merging the pull request through the GitHub API. The new probe adds no write beyond what landing already does. It uses a non-destructive check, such as a dry-run push or a read of the branch permission. It reaches only the working branch and the CI branch named for the job, and it never touches records/. Tests use a fake Remote and a local bare repository and make no network call. With no origin the probe is skipped and the rebuild runs as before with nothing pushed. With a non-GitHub origin the probe is skipped, because there is no pull request, and any push refusal is reported by the existing refused() message with the local branch unchanged. With a GitHub origin the probe runs before the merge and a refusal holds the landing with a permission message.
- Information gap: the stage lacked the push permission of the credential and the remote heads. Heads were fixed by the earlier landing change, which D-entries record. This job gives landing the permission fact, as a pre-merge input rather than a refusal rule. A hold applies only when the probe shows the credential cannot write, a case where more information cannot help.
- Job 20261215-072127-qat6 was a design doc (docs/design/restart-tolerance.md) on restart tolerance. It landed with pass; its four minor findings concern that doc's line counts and citations and are unrelated to landing. They are not addressed here, and its five changed files (CHANGELOG.md, docs/decision-links.toml, docs/decisions.md, docs/design/async-drain.md, docs/design/restart-tolerance.md) are kept as they landed. Of these, only CHANGELOG.md and docs/decisions.md are appended to here.
- Job 20261109-152932-vcpz added the producer report to the failed-job introspection event. It landed with pass. Its findings (stale docs/design/defaults-loop.md section 3.3, a reworded doc comment, and config needed when building the event) do not touch landing and are not addressed here. Its changes to crates/athena-core/src/introspect.rs and CHANGELOG.md are kept; introspect.rs is not changed again.
- Job 20261216-034340-6mrx relaxed check_code_survey and check_defined_terms. It landed with pass. Its changes to reading.rs, reading/surveys.rs, reading/terms.rs, tests/refusal_corpus.rs, docs/decisions.md and CHANGELOG.md are kept and not modified. Its minor findings about the loose term definition and a long error line are out of scope.
- No refusal rule that rejects readings is added. The only new hold is in landing, and it applies when the probe shows the credential cannot write. The share of past accepted readings it would refuse is 0%, because it does not look at readings.
- Term ladder is not used by this request, so no structural term needs defining.

## Acceptance criteria

1. [content] A new appended entry in docs/decisions.md, with a Provenance bullet, names the root cause: landing did not know whether the credential could write the working branch, and treated the push as the last step. CHANGELOG.md has a matching entry. No existing entry of docs/decisions.md is edited.
2. [content] The diff to crates/athena-core/src/land.rs and crates/athena-core/src/gh/landing.rs adds a check, run before the pull request is merged, that the credential can write the working branch. A refusal returns a message that names the branch and says permission is missing. The check uses no destructive write.
3. [behavior] Run `cargo test -p athena-core`. A new test drives landing with a fake Remote that answers 403 and shows the merge is not attempted, the local branch head is unchanged, and the message names the permission. The test fails when the new check is reverted (the verifier can confirm with git diff and a revert run). A second test shows a fast-forward push refused after the merge leaves the local branch on its old head, and `athena land <job>` then rebuilds with the pushes already made adopted.
4. [behavior] Run `cargo test -p athena-core`. A test with no origin and a test with a non-GitHub origin show landing proceeds as before: the probe is skipped and nothing is pushed. A test with a writable GitHub-style origin shows the probe passes and the landing completes.
5. [behavior] Run `cargo fmt --check`, `cargo clippy --workspace --all-targets` and `cargo test --locked` (or the Athena-recorded passes of fmt, clippy and test on the same final tree); all pass.
6. [content] No prompt file, athena.toml, defaults.toml or workflow file is changed, and no file under records/ is changed.

## Expected deliverables

- crates/athena-core/src/land.rs (modify)
- crates/athena-core/src/gh/landing.rs (modify)
- crates/athena-core/src/gh/tests.rs (modify)
- crates/athena-core/src/test_support.rs (modify)
- docs/decisions.md (modify)
- CHANGELOG.md (modify)

## Out of scope

- Retrying or redoing the jobs named in the six introspections
- Any refusal rule on readings, and any change to the reader, planner, critic or verifier prompts
- athena.toml, defaults.toml, .github/workflows and files under records/
- Existing entries of docs/decisions.md
- Files changed by jobs 20261215-072127-qat6, 20261109-152932-vcpz and 20261216-034340-6mrx, which stay as they landed (docs/design/restart-tolerance.md, docs/design/async-drain.md, docs/decision-links.toml, crates/athena-core/src/introspect.rs, reading.rs, reading/surveys.rs, reading/terms.rs, tests/refusal_corpus.rs)
- Changing granted permissions or credentials on the host

## User defaults that apply

- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: New tests plus fmt, clippy and test criteria.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The cause is named in a decision and fixed in the landing path.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: Behavior criteria run cargo test and show the effect: the merge is not attempted and the branch is unchanged.
- mechanism: Rules that matter are enforced by mechanism, or explicitly marked prose-only. Here: The check runs in code, before the merge.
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

- path: <state>/jobs/20261216-154309-22ad/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261216-154309-22ad/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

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
Criterion 5: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 6: a named file or diff line: cite the path, and the diff line, that shows it.

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

A new appended entry in docs/decisions.md, with a Provenance bullet, names the root cause: landing did not know whether the credential could write the working branch, and treated the push as the last step. CHANGELOG.md has a matching entry. No existing entry of docs/decisions.md is edited.
The diff to crates/athena-core/src/land.rs and crates/athena-core/src/gh/landing.rs adds a check, run before the pull request is merged, that the credential can write the working branch. A refusal returns a message that names the branch and says permission is missing. The check uses no destructive write.
Run `cargo test -p athena-core`. A new test drives landing with a fake Remote that answers 403 and shows the merge is not attempted, the local branch head is unchanged, and the message names the permission. The test fails when the new check is reverted (the verifier can confirm with git diff and a revert run). A second test shows a fast-forward push refused after the merge leaves the local branch on its old head, and `athena land <job>` then rebuilds with the pushes already made adopted.
Run `cargo test -p athena-core`. A test with no origin and a test with a non-GitHub origin show landing proceeds as before: the probe is skipped and nothing is pushed. A test with a writable GitHub-style origin shows the probe passes and the landing completes.
Run `cargo fmt --check`, `cargo clippy --workspace --all-targets` and `cargo test --locked` (or the Athena-recorded passes of fmt, clippy and test on the same final tree); all pass.
No prompt file, athena.toml, defaults.toml or workflow file is changed, and no file under records/ is changed.

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
