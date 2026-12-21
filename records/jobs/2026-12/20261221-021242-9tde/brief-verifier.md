# Job 20261221-021242-9tde: verify "Show cited jobs' recorded deliverables in the reader's referenced-jobs"

## Request (verbatim)

> Priority: normal
> 
> Fix the root cause of a repeated failure: The reading cited past jobs by id but nothing resolved those ids to their recorded deliverables befo
> 
> The same cause has produced failures in more than one job. Find the cause where it originates and fix it there, so the whole class is prevented; do not work around one instance.
> 
> First ask what information the failing stage lacked, and change the code so that information is given to it: in its brief, in the system facts it is shown, or in the inputs its reader receives. Prefer this over any rule that refuses work.
> 
> A refusal rule is allowed only when giving the stage that information cannot prevent the failure. A request that adds one must state the expected share of past accepted readings the rule would refuse.
> 
> Failure class: new-size-rule-fixtures-invented-not-taken-from-recorded-failed-jobs (20261109-090758-mrgx)
> Cause: The reading cited past jobs by id but nothing resolved those ids to their recorded deliverables before the reading was accepted. The thresholds (3 groups, 30 deliverables) and the test fixture were then built from an assumed shape. Nothing ...
> Seen 5 time(s) in 5 jobs. The introspections that record it:
> Introspection 20261109-090744-yxah (job 20261109-075120-7zqw); prevention it proposed: When a request or reading adds a refusal rule that cites past jobs, Athena should resolve each cited job id to its recorded reading and deliverables at reading time. The criteria should then require the rule's test to load those recorded sh...
> Introspection 20261110-124233-20rr (job 20261029-111121-fzx0); prevention it proposed: Add a code check that runs any new reading-refusal or matching rule over the recorded past requests and accepted readings, with the old and new builds, before the producer finishes. It reports newly refused readings that cover all bullets a...
> Introspection 20261110-144807-kchg (job 20261110-124307-bn3c); prevention it proposed: Make a replay over the recorded real requests a required step of any job that adds or changes a refusal or matching rule. The step runs the old and new builds over all recorded requests and writes a record with the measured newly-refused co...
> Introspection 20261214-205158-hn30 (job 20261108-083542-0bkk); prevention it proposed: For any new refusal or splitting rule that cites incidents, the corpus fixtures must be loaded from the recorded request text of those jobs (with job ids), not rewritten. A test must assert that each recorded incident is refused or split, a...
> Introspection 20261215-184528-xh9x (job 20261109-095039-c6ce); prevention it proposed: Add a check that any criterion naming a recorded job must be satisfied by a test that loads that job's real records, copied verbatim as a fixture, and that fails if the fixture is edited. That is the same cause as the earlier case 20261214-...
> 
> Acceptance:
> - The root cause is named in the change description and fixed where it originates, not at one instance
> - A test fails without the change and passes with it, for the cause and not only for one job
> - fmt, clippy and test pass
> 
> Files: crates/

## Reading (accepted by the user)

Root cause: the reader's "Referenced jobs" section prints only each cited job's request and findings, though EarlierAttempt already carries its recorded reading summary, criteria, deliverables, out-of-scope and changed files, so a new rule cited to past jobs is built on an assumed shape. Fix it where the brief is built (athena-context reader.rs) by rendering those recorded fields for every cited job, with a note to take fixtures from them; no new refusal rule. Retried jobs 20261109-075120-7zqw, 20261029-111121-fzx0 and 20261110-124307-bn3c had refusal-rule candidates, which are dropped as a different approach.

Assumptions:
- Goal: the reader (and so the producer and verifier who judge its reading) sees what cited past jobs actually changed before it writes criteria or fixtures. Audience: Athena's readers and the maintainers judging rules built from past incidents.
- Code survey: read crates/athena-context/src/briefs/reader.rs (referenced_jobs_section at ~615 prints only job, request and findings; EarlierAttempt at ~40 already holds reading_summary, reading_criteria, reading_deliverables, reading_out_of_scope, changed_files), crates/athena-core/src/reading/topics.rs (referenced_jobs at ~533 fills EarlierAttempt through carry() for jobs cited by full id; entry is reading.rs ~656), and crates/athena-context/src/briefs.rs tests at ~5816-6005. No record or data file is added, so check_record_file, AnyRecord and round-trip tests are not touched; the property is measured directly on the rendered brief string.
- Existing code: extends crates/athena-context/src/briefs/reader.rs referenced_jobs_section and reuses the retry section's rendering of EarlierAttempt fields in the same file; no new data is carried because carry() already fills these fields.
- Prefer-information default applies: no refusal rule is added, so no share of refused past readings is estimated; the reader prompt (2 tokens left) is not edited, the guidance lives in the brief text built in code.
- The three listed jobs' rejected candidates are not kept: their changed files crates/athena-core/src/reading.rs, reading/checks.rs, reading/coverage.rs, tests/refusal_corpus.rs, crates/athena-agent/src/fake.rs and crates/athena-cli/tests/drain.rs are excluded.

## Acceptance criteria

1. [content] In crates/athena-context/src/briefs/reader.rs, referenced_jobs_section renders, for each cited job, its recorded reading summary, criteria, deliverables (reading_deliverables), out-of-scope items and changed files, in addition to request and findings, and tells the reader to take fixtures and size or shape claims from them rather than assume them.
2. [behavior] Run `cargo test -p athena-context`: a new test builds ReaderInputs whose request only cites a job by id (not a retry) with recorded deliverables, and asserts the reader brief contains each of those deliverable paths and its criteria; the test fails on the code before the change (no deliverables printed) and passes after, and it covers any cited job, not one id.
3. [behavior] Run `cargo test -p athena-context` and `cargo test -p athena-cli --test lifecycle`: the existing referenced-jobs tests still pass, and a job with no recorded reading still renders without the new subsections (no empty headings).
4. [content] The change description in CHANGELOG.md (Unreleased) names the root cause: cited job ids reached the reader without their recorded deliverables, so new rules and fixtures were built from an assumed shape; and the fix is information given to the reader, with no new refusal rule.
5. [content] Jobs 20261109-075120-7zqw, 20261029-111121-fzx0 and 20261110-124307-bn3c are addressed by dropping their refusal-rule candidates (check_job_size, check_request_coverage, check_reading_coverage and their fixtures, fake.rs and drain.rs edits) in favour of this input-side fix; their findings of invented fixtures no longer apply because the reader now sees recorded shapes. CHANGELOG.md is kept as a deliverable.
6. [behavior] Run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test`; Athena's recorded checks on the final tree pass.

## Expected deliverables

- crates/athena-context/src/briefs/reader.rs (modify)
- crates/athena-context/src/briefs.rs (modify)
- CHANGELOG.md (modify)
- crates/athena-cli/tests/lifecycle.rs (modify)

## Out of scope

- Any new refusal or matching rule, replay harness or size/coverage check: dropped candidates of jobs 20261109-075120-7zqw, 20261029-111121-fzx0 and 20261110-124307-bn3c, including crates/athena-core/src/reading.rs, crates/athena-core/src/reading/checks.rs, crates/athena-core/src/reading/coverage.rs and crates/athena-core/tests/refusal_corpus.rs
- crates/athena-agent/src/fake.rs and crates/athena-cli/tests/drain.rs edits from job 20261029-111121-fzx0 and 20261110-124307-bn3c
- Reader prompt files (2 tokens headroom), athena.toml, defaults.toml and .github/workflows
- Changing which jobs are carried (MAX_REFERENCED_JOBS, referenced_jobs selection)

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: A behavior criterion checks the rendered brief contains cited jobs' recorded deliverables, failing without the change.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: fmt, clippy and test criterion included.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base 79f556aecbcb → candidate 1ae6a1336f63. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                               |  1 +
 crates/athena-context/src/briefs.rs        | 42 ++++++++++++++++++++++++++++++
 crates/athena-context/src/briefs/reader.rs | 31 ++++++++++++++++++++++
 3 files changed, 74 insertions(+)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261221-021242-9tde/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261221-021242-9tde/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50809535587 for 1ae6a1336f63529a39f163aa85fce3f121019c03)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50809535587 for 1ae6a1336f63529a39f163aa85fce3f121019c03)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50809535587 for 1ae6a1336f63529a39f163aa85fce3f121019c03)
- ci-result: `not a check` passed (Check results for 1ae6a1336f63529a39f163aa85fce3f121019c03 come from the CI run https://github.com/doodla/athena/actions/runs/50809535587 (1347s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: Run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test`; Athena's recorded checks on the final tree pass.)

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
