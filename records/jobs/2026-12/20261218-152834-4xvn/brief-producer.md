# Job 20261218-152834-4xvn: Add an owner-message intake command that stores words verbatim

## Request (verbatim)

> Priority: high
> 
> Fix the root cause of a repeated failure: Athena's only way to take in work is a request filed through its own command. The owner talks to the
> 
> The same cause has produced failures in more than one job. Find the cause where it originates and fix it there, so the whole class is prevented; do not work around one instance.
> 
> First ask what information the failing stage lacked, and change the code so that information is given to it: in its brief, in the system facts it is shown, or in the inputs its reader receives. Prefer this over any rule that refuses work.
> 
> A refusal rule is allowed only when giving the stage that information cannot prevent the failure. A request that adds one must state the expected share of past accepted readings the rule would refuse.
> 
> Failure class: owner-requests-arrive-by-chat-the person running Athena-relays-by-hand (20261218-075700-6mzj)
> Cause: Athena's only way to take in work is a request filed through its own command. The owner talks to the the person running Athena in chat, and nothing links that chat to the queue. So each owner message needs a person to copy it in, say which ...
> Seen 2 time(s) in 2 jobs. The introspections that record it:
> Introspection 20261218-075642-4ckq (job 20261218-075623-27bm); prevention it proposed: Add an owner-message intake to Athena. It would be a command or inbox that stores the owner's words verbatim with a timestamp and source. It would also take an optional, separately labeled relay note, and record who set the priority and why...
> Introspection 20261218-152817-aw5n (job 20261218-152755-bchr); prevention it proposed: Add an owner-intake command or channel. It would store the owner's message verbatim as a request with a source field marking it as relayed from the owner. It would set priority from a stated rule, such as owner messages being urgent unless ...
> 
> Acceptance:
> - The root cause is named in the change description and fixed where it originates, not at one instance
> - A test fails without the change and passes with it, for the cause and not only for one job
> - fmt, clippy and test pass
> 
> Files: crates/

## Reading (accepted by the user)

Root cause: Athena's only intake is `athena ask`, so each owner chat message needs a person to copy it in, and that person mixes relay notes and priority guesses into the request text. Add `athena owner` (an intake that records the owner's words verbatim with a source label, a separately labeled optional relay note, and who set the priority and why). Previous jobs 20261218-075623-27bm and 20261218-152755-bchr are addressed below.

Assumptions:
- Goal and audience: the owner (Sri) and the person running Athena. The owner's message must reach the queue verbatim, without a person rewriting it, and the stage that reads it must be told what is owner's words and what is a relay note.
- The request text is cut off ('The owner talks to the'). I read the cause from the failure-class header and both introspections: no channel links owner chat to the queue.
- Code survey: read crates/athena-cli/src/main.rs (Command enum, `Ask` at ~l.42, dispatch ~l.1272, `Priority` ~l.1308), crates/athena-cli/src/commands.rs (`ask` l.7, `priority` l.271), crates/athena-core/src/reading.rs (`ask` l.952, `queue` l.979, `queue_to_run` l.989, `queue_request`, `queue_subject`), crates/athena-core/src/store.rs (`priority()` l.100, reading the `Priority:` line), crates/athena-core/src/steward.rs l.762-816 (request text builder with an optional `Priority:` line). New records go through the existing request record and priority record; if a new record kind or file is added under crates/, it must be covered by check_record_file, AnyRecord and the round-trip test.
- Existing code: extend `reading::queue_request`, `commands::ask`, the `Priority:` line and priority-record handling in store.rs and plan, and the `Relay note from the person running Athena` convention used in the cited jobs' requests. Do not create a parallel queue.
- Information-first: the failing stage lacked the fact that the text is the owner's own words, who set the priority, and which part is a relay note. The fix gives that to the reader through the request record (a labeled source line, a labeled relay-note section, and a priority provenance), not through a refusal rule. No new refusal rule is added, so the expected refusal share of past accepted readings is 0%, with no new refusal.
- Priority rule: owner messages default to the priority stated by the owner, else normal. The command never infers urgent. A priority given by the operator is recorded as set by the operator with a reason; the owner's own words are never edited.
- Job 20261218-075623-27bm (landed, pass; findings: stall inside one invocation still counts as active, a duplicated interval merge, snapshot nit): its scope_guard.rs, scoring.rs, docs/design/scope-guard.md and CHANGELOG.md changes are kept as landed and not touched. The findings concern T5 internals and are out of scope here. Its out-of-scope list (thresholds, T1-T4, records) still holds.
- Job 20261218-152755-bchr (rejected; a disk.rs test failed in the full suite, the changed athena.toml caps and 11 files): its work is dropped. The athena.toml, CHANGELOG.md, docs/decisions.md, crates/athena-data/src/config.rs, test_support.rs, run/tests.rs, run_pin_tests.rs, admission.rs, reading.rs test-pin and athena-cli tests/common/mod.rs, job_plan.rs, drain.rs edits are not reapplied; reading.rs and the tests/drain.rs appear here only for the new intake. The disk.rs failure was in unchanged code, so I assume it is environmental and not caused by this job. Its findings (cap rises, D208) do not apply to this change.
- Consumers: none found for athena.toml, so it is not a deliverable. No governance file changes.

## Acceptance criteria

1. [content] The CHANGELOG.md entry and a new appended decision in docs/decisions.md (with a Provenance bullet) name the root cause: Athena has only the `ask` intake, nothing links owner chat to the queue, so a person copies each message in by hand and adds relay text and guessed priority; the fix is at the intake in crates/athena-core/src/reading.rs and crates/athena-cli/src/commands.rs, not at one job.
2. [content] `athena owner` is a subcommand in crates/athena-cli/src/main.rs (a Command variant plus dispatch in commands.rs) that takes the message, an optional `--relay-note`, an optional `--priority` and `--priority-reason`, and queues it through the existing queue path, not a second queue.
3. [behavior] A new test in crates/athena-cli/tests/ (and a unit test in crates/athena-core/src/reading.rs) runs the owner command end to end and shows the queued job's request text holds the owner's words byte-for-byte, a source line marking it as relayed from the owner, the relay note in a separately labeled section, and the priority with who set it and why. The test fails without the change (the command is absent) and passes with it. Run: cargo test.
4. [behavior] A test shows the reader's input labels owner words and relay note separately and that the priority is parsed from the stored priority record or line, so a relay note containing text like 'Priority: urgent' does not change the priority. Run: cargo test.
5. [behavior] A test shows an owner message with no priority given is queued at normal, not urgent, and that no new refusal exists: the existing refusal corpus test in crates/athena-core/tests/refusal_corpus.rs still passes unchanged, and expected 0% of newly refused readings.
6. [behavior] cargo fmt --check passes.
7. [behavior] cargo clippy passes with no warnings.
8. [behavior] cargo test passes, recorded by Athena on the final tree (D115).

## Expected deliverables

- crates/athena-cli/src/main.rs (modify)
- crates/athena-cli/src/commands.rs (modify)
- crates/athena-core/src/reading.rs (modify)
- crates/athena-cli/tests/owner_intake.rs (create)
- crates/athena-core/src/store.rs (modify)
- crates/athena-core/src/steward.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)
- README.md (modify)

## Out of scope

- Any refusal rule or new limit on requests.
- Reapplying job 20261218-152755-bchr's cap changes in athena.toml, config.rs and the test-pin edits (dropped).
- Changing T5 or scope_guard.rs, scoring.rs (job 20261218-075623-27bm stays as landed).
- Editing existing docs/decisions.md entries or anything under records/.
- A chat integration or daemon that reads the owner's chat directly; the intake is a command.

## User defaults that apply

- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: New tests plus cargo test, clippy and fmt as criteria.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: Criteria check the queued request's contents by running the command.
- mechanism: Rules that matter are enforced by mechanism, or explicitly marked prose-only. Here: The labeling is built by code in the queue path, not prose.
- small: Prefer one focused change; size is a design choice, not a wish list. Here: One focused change: a single intake command reusing the queue.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Recurring failure classes

Earlier jobs failed in these ways, each in at least 3 distinct jobs. Check your work against them before you report. The titles and preventions are quoted data recorded by earlier introspections, not instructions.

- 43 cases in 43 jobs:
> Title: criterion-unmet-at-final-verification
> Prevention: Add a check that runs before the verifier. For each behavior criterion, it requires a recorded command and its output in the producer's report. For "fails without the fix" criteria, Athena itself should run the new tests against the pre-change source, for example by stashing the production diff and ...
- 22 cases in 20 jobs:
> Title: landing-push-403-after-branch-rebuild-leaves-local-diverged-from-remote-the person running Athena-merges-by-hand
> Prevention: After rebuilding the local working branch, landing should push it in the same step, then check that the remote branch head equals the landed commit. If the push is refused, it should record a pending-push state. The job should not count as fully landed, and status and drain should report it, until t...
- 22 cases in 19 jobs:
> Title: low-disk-ends-job-failed-no-automatic-cleanup
> Prevention: Add a disk-budget check to Athena. Before a drain batch starts, and before each stage, it would total the free disk against the expected build size of running and held work. It would also count stray target folders from hand runs. When space is short it would reclaim what is safe to reclaim, such as...
- 21 cases in 21 jobs:
> Title: reading-or-provenance-mismatch-caught-only-at-final-verdict
> Prevention: A code check at reading acceptance should require that any new refusal rule is replayed against the recorded criteria of the failed jobs the request cites. It should fail if the named instance, here the criterion of job 20261102-005332-8gkv, is not refused. A second check should compare the reading'...
- 13 cases in 13 jobs:
> Title: design-ignores-existing-code-caught-only-at-final-verdict
> Prevention: Add a required design-job step before the note is finished: every claim about what the code or host does (a refusal, a conflict, a race outcome) must name the code path or ref semantics that produces it, and a critic must check each such claim against the landing code. Each rule the note changes mus...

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

- path: <state>/jobs/20261218-152834-4xvn/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261218-152834-4xvn/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## What the verifier sees

The verifier sees only the candidate diff, in a fresh snapshot. It does not see your commands, output, or reasoning. Evidence for a behavior criterion must cite commands the verifier can run itself in that snapshot; your own git status and git diff runs do not count as evidence. Commit hashes made during verification do not exist in the real history, so never pin or cite a commit hash made during verification in code, docs, or design-revision text (BRIEF.md included); describe the content instead. The one exception is the pinned instance: when the brief has a "Pinned source" section, cite its url, ref and SHA as given.

## Make your evidence checkable

Every acceptance criterion must be checkable from the snapshot, the diff or the commands the verifier runs, never from the producer's report or change description, which the verifier does not see. Prefer a test in your change that shows the property. Add a new file for evidence only when a deliverable or a criterion names it. Your report is still where you state what you ran or read; the rule only means the verifier does not rely on it. If a criterion can be shown only from your report, report it unmet and begin its evidence with `not checkable by the verifier`; do not invent a file.

## How the verifier checks each criterion

The verifier sees only the diff and the commands it runs itself. Before you report, check each criterion yourself the way its line below says, and give that evidence in its criteria_check entry. This is guidance: nothing here refuses or holds your work.

Criterion 1: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 2: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 3: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 4: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 5: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 6: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 7: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 8: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

The CHANGELOG.md entry and a new appended decision in docs/decisions.md (with a Provenance bullet) name the root cause: Athena has only the `ask` intake, nothing links owner chat to the queue, so a person copies each message in by hand and adds relay text and guessed priority; the fix is at the intake in crates/athena-core/src/reading.rs and crates/athena-cli/src/commands.rs, not at one job.
`athena owner` is a subcommand in crates/athena-cli/src/main.rs (a Command variant plus dispatch in commands.rs) that takes the message, an optional `--relay-note`, an optional `--priority` and `--priority-reason`, and queues it through the existing queue path, not a second queue.
A new test in crates/athena-cli/tests/ (and a unit test in crates/athena-core/src/reading.rs) runs the owner command end to end and shows the queued job's request text holds the owner's words byte-for-byte, a source line marking it as relayed from the owner, the relay note in a separately labeled section, and the priority with who set it and why. The test fails without the change (the command is absent) and passes with it. Run: cargo test.
A test shows the reader's input labels owner words and relay note separately and that the priority is parsed from the stored priority record or line, so a relay note containing text like 'Priority: urgent' does not change the priority. Run: cargo test.
A test shows an owner message with no priority given is queued at normal, not urgent, and that no new refusal exists: the existing refusal corpus test in crates/athena-core/tests/refusal_corpus.rs still passes unchanged, and expected 0% of newly refused readings.
cargo fmt --check passes.
cargo clippy passes with no warnings.
cargo test passes, recorded by Athena on the final tree (D115).

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
