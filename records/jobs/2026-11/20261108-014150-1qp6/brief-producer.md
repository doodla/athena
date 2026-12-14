# Job 20261108-014150-1qp6: Flag glued '- '/'* ' items after a sentence end before an uppercase

## Request (verbatim)

> Fix prompt_structure_problems in crates/athena-core/src/mirrors.rs. Today glued_item only flags a glued '- ' item when the glued text starts with a lowercase 'word:' head, and joined_head only matches old heads word for word. So the h9ea candidate line in reader.md was not flagged: it was a reworded old bullet ending in 'assumptions.' followed directly by '- For CI caching ...'. Also flag a '- ' or '* ' that follows sentence-ending punctuation and is followed by an uppercase letter. Add a test that uses that exact line shape, and a test showing a hyphen inside ordinary prose is still not flagged. Acceptance: the mirrors test fails on the h9ea line shape; the existing mirrors tests still pass; cargo fmt --check, clippy and the full test suite pass.
> 
> Acceptance:
> - The change is made as described: Prompt-structure check missed a new bullet glued onto an old one in reader.md, so the job was rejected at the final verdict again
> - No unrelated behavior changes; the existing tests pass
> - fmt, clippy and test pass
> 
> Files: crates/athena-core/src/mirrors.rs., reader.md

## Reading (accepted by the user)

Extend glued_item in crates/athena-core/src/mirrors.rs so a '- ' or '* ' that follows sentence-ending punctuation and precedes an uppercase letter is flagged, catching the h9ea line shape (a reworded bullet ending 'assumptions.' then '- For CI caching ...'). Add a regression test with that exact shape and a test that a hyphen in ordinary prose stays unflagged. Audience: Athena's prompt-structure check and its verifier.

Assumptions:
- Code survey: read crates/athena-core/src/mirrors.rs lines 430-541. prompt_structure_problems is the entry point; per added line it runs joined_head first (old heads word for word), then glued_item (numbered '. ' items, then '- ' needing starts_with_head_token, then '* '). The '- ' and '* ' branches require a lowercase 'word:' head, which is the gap. The change adds no record or data file, so no AnyRecord or check_record_file is involved. The property is measured directly by calling prompt_structure_problems in unit tests in the mirrors.rs tests module (line 1132).
- Environment: the CI cache named in the sample line ('For CI caching ...') is only quoted text inside a test string. This job reads, writes and saves no CI cache, artifact or result. Save scope: none. Restore scope: none. Write rights: none. The ref scope is the job's own working tree. Only cargo fmt --check, clippy and test run.
- The h9ea line is reconstructed as: '- Name the assumptions. ... assumptions. - For CI caching ...', a list item whose text ends with a sentence end followed by '- ' and an uppercase word. The test uses a base with the old bullet and a new line with the glued item.
- Do not flag a hyphen inside prose: 'a well-known - style note', 'x-y', or a '- ' after a non-sentence-ending character before a lowercase word. The new rule needs a preceding '.', '!' or '?' (ends_sentence), optionally followed by a space, and an uppercase letter after '- '. The '* ' branch gets the same rule.
- reader.md is not edited: the reader prompt has 2 tokens left and the request only names it as the file where the miss occurred. No governance file changes.
- No previous job result is being retried or followed up on, so there is nothing earlier to keep or exclude.

## Acceptance criteria

1. [content] In crates/athena-core/src/mirrors.rs, glued_item also returns an offset for a '- ' or '* ' preceded by sentence-ending punctuation (optionally plus a space) and followed by an uppercase letter, without needing a lowercase 'word:' head. Check this in git diff.
2. [content] The mirrors.rs tests module has a new test that feeds prompt_structure_problems a line shaped like the h9ea case (a reworded old bullet ending 'assumptions.' directly followed by '- For CI caching ...') and asserts one finding. It has a second new test that asserts a hyphen in ordinary prose, such as 'well-known' or ' - ' before a lowercase word, gives no finding.
3. [behavior] Run cargo test -p athena-core mirrors. The new h9ea-shape test passes and the existing mirrors tests still pass. The h9ea-shape test fails against the old glued_item, because it was not flagged before.
4. [behavior] Run cargo fmt --check as one command. It passes.
5. [behavior] Run cargo clippy --all-targets as one command. It reports no warnings.
6. [behavior] Run cargo test as one command. The full suite passes with no unrelated behavior changes. The diff touches only mirrors.rs and CHANGELOG.md.
7. [content] CHANGELOG.md records the change in a new entry.
8. [behavior] This tightens a refusal rule, so it flags more prompt edits: expected 5% of newly refused readings. The higher flag rate is intended, because a glued bullet was slipping past.

## Expected deliverables

- crates/athena-core/src/mirrors.rs (modify)
- CHANGELOG.md (modify)

## Out of scope

- Editing reader.md or any prompt file
- Changing joined_head's matching of old heads
- Changes to athena.toml, defaults.toml or CI workflows

## User defaults that apply

- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: New unit tests; fmt, clippy and the full test run are criteria.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: Criteria run the real function through tests, including a test that fails on the old code.
- small: Prefer one focused change; size is a design choice, not a wish list. Here: One function and its tests.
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

37 more qualifying classes are left out.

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

- path: <state>/jobs/20261108-014150-1qp6/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261108-014150-1qp6/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## What the verifier sees

The verifier sees only the candidate diff, in a fresh snapshot. It does not see your commands, output, or reasoning. Evidence for a behavior criterion must cite commands the verifier can run itself in that snapshot; your own git status and git diff runs do not count as evidence. Commit hashes made during verification do not exist in the real history, so never pin or cite a commit hash made during verification in code, docs, or design-revision text (BRIEF.md included); describe the content instead. The one exception is the pinned instance: when the brief has a "Pinned source" section, cite its url, ref and SHA as given.

## Make your evidence checkable

Every acceptance criterion must be checkable from the snapshot, the diff or the commands the verifier runs, never from the producer's report or change description, which the verifier does not see. Prefer a test in your change that shows the property. Add a new file for evidence only when a deliverable or a criterion names it. Your report is still where you state what you ran or read; the rule only means the verifier does not rely on it. If a criterion can be shown only from your report, report it unmet and begin its evidence with `not checkable by the verifier`; do not invent a file.

## How the verifier checks each criterion

The verifier sees only the diff and the commands it runs itself. Before you report, check each criterion yourself the way its line below says, and give that evidence in its criteria_check entry. This is guidance: nothing here refuses or holds your work.

Criterion 1: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 2: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 3: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 4: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 5: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 6: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 7: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 8: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

In crates/athena-core/src/mirrors.rs, glued_item also returns an offset for a '- ' or '* ' preceded by sentence-ending punctuation (optionally plus a space) and followed by an uppercase letter, without needing a lowercase 'word:' head. Check this in git diff.
The mirrors.rs tests module has a new test that feeds prompt_structure_problems a line shaped like the h9ea case (a reworded old bullet ending 'assumptions.' directly followed by '- For CI caching ...') and asserts one finding. It has a second new test that asserts a hyphen in ordinary prose, such as 'well-known' or ' - ' before a lowercase word, gives no finding.
Run cargo test -p athena-core mirrors. The new h9ea-shape test passes and the existing mirrors tests still pass. The h9ea-shape test fails against the old glued_item, because it was not flagged before.
Run cargo fmt --check as one command. It passes.
Run cargo clippy --all-targets as one command. It reports no warnings.
Run cargo test as one command. The full suite passes with no unrelated behavior changes. The diff touches only mirrors.rs and CHANGELOG.md.
CHANGELOG.md records the change in a new entry.
This tightens a refusal rule, so it flags more prompt edits: expected 5% of newly refused readings. The higher flag rate is intended, because a glued bullet was slipping past.

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
