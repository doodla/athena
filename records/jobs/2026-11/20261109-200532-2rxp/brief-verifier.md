# Job 20261109-200532-2rxp: verify "Show policy denials to the error review for failed or rejected jobs"

## Request (verbatim)

> When building the error review's input for a failed or rejected job, include each producer and verifier invocation's policy_denials (tool and detail, clipped) next to its report. Add a test: when a producer invocation has a denial, the denial text appears in the input the error review receives. Evidence: the review of job 20261031-043143-vbee said the producer gave no explanation and blamed job size, but the producer's report said the hook blocked its output file. crates/athena-core/src/introspect.rs never reads policy_denials.
> 
> Acceptance:
> - The change is made as described: The error review never sees an invocation's policy denials, so it blames job size or scope when a denied command stopped the work
> - No unrelated behavior changes; the existing tests pass
> - fmt, clippy and test pass
> 
> Files: crates/athena-core/src/introspect.rs

## Reading (accepted by the user)

When the error review's event is built for a failed or rejected job (event_of_job in introspect.rs), add each producer and verifier invocation's policy_denials (tool and detail, redacted then clipped) beside its report, plus a test. Retry of job 20261031-043143-vbee's evidence: that job's own request is not redone; only the review input change is made.

Assumptions:
- Code survey: read crates/athena-core/src/introspect.rs (event_of_job builds `what` from failure_details and producer_report_block; producer_report_block redacts all strings in one pass via make_redactor, then clips with clip/TEXT_CAP; the file never mentions invocations or policy_denials) and crates/athena-data/src/records.rs (Denial {tool, detail}; InvocationRecord.policy_denials: Vec<Denial>). No new record or data file is added, so no record allow-list or AnyRecord change is needed. No refusal rule is added.
- Existing code: the change extends event_of_job and reuses clip, TEXT_CAP, DETAIL_CAP, more() and the redactor path used by producer_report_block in crates/athena-core/src/introspect.rs; job records already hold invocations (JobRecords::invocations in crates/athena-core/src/store.rs).
- Goal and audience: the error review (a model given the event text) should see denied commands so it names them as the cause; the maintainer judges this by reading the review input and the test.
- Job 20261031-043143-vbee is cited only as evidence. Its candidate changed no files (its four recorded deliverables CHANGELOG.md, crates/athena-cli/tests/drain.rs, crates/athena-cli/tests/status_durations.rs and crates/athena-core/src/run/tests.rs were never changed), so no work is kept; those files are dropped and out of scope here, and its findings (no CHANGELOG entry or timings) do not apply to this request.
- Denials are added for both Failed and Rejected jobs, for producer and verifier invocations, only when an invocation has at least one denial; the count shown is capped by DETAIL_CAP with a more-line.
- Denial text is passed through the same redactor pass and clip as the producer report block in the same file, so a secret in a denial detail does not reach the review.
- CHANGELOG.md gets an entry as the default-written deliverable.

## Acceptance criteria

1. [behavior] A new test in crates/athena-core/src/introspect.rs builds a job with a producer invocation holding a policy_denials entry (tool and detail) and a failed or rejected outcome, and asserts the denial tool and detail text appear in the event's `what`; run `cargo test -p athena-core introspect` and see it pass.
2. [content] Grep of crates/athena-core/src/introspect.rs for `policy_denials` shows the non-test code reads it for producer and verifier invocations, and the diff shows the tool and detail passed through the redactor and then clip(…, TEXT_CAP), the same order as producer_report_block.
3. [behavior] The new test fails if the denial code is removed: the assertion on the denial text is on the output of event_of_job (or the helper it calls), not on a constant; verifier checks by reading the diff and running `cargo test -p athena-core introspect`.
4. [content] The diff touches only crates/athena-core/src/introspect.rs and CHANGELOG.md; no other behavior changes, and `git diff` shows no edits to athena.toml, defaults.toml or records/.
5. [behavior] Recorded Athena checks for `cargo fmt --check`, `cargo clippy` and `cargo test` pass on the final tree, and existing tests still pass.
6. [content] CHANGELOG.md has a new entry under Unreleased describing that the error review now receives policy denials.

## Expected deliverables

- crates/athena-core/src/introspect.rs (modify)
- CHANGELOG.md (modify)

## Out of scope

- Any work from job 20261031-043143-vbee: CHANGELOG timings entry, crates/athena-cli/tests/drain.rs, crates/athena-cli/tests/status_durations.rs, crates/athena-core/src/run/tests.rs (dropped)
- Changing how denials are recorded or the Denial record type
- Changing the introspection prompt, schema or prompt files
- Changing athena.toml or defaults.toml
- Adding denials to other roles' invocations or to non-job events

## User defaults that apply

- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: Adds a unit test and requires fmt, clippy and test to pass.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: Fixes the review input at the point it is built, not for the one job.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: The criterion runs a test that fails without the change.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base e6cf545cf1d5 → candidate c336f2c2e39a. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                         |   4 +
 crates/athena-core/src/introspect.rs | 158 +++++++++++++++++++++++++++++++++++
 2 files changed, 162 insertions(+)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261109-200532-2rxp/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261109-200532-2rxp/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51407198604 for c336f2c2e39a9d49c5b71a6b5f4feb15ed122546)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51407198604 for c336f2c2e39a9d49c5b71a6b5f4feb15ed122546)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51407198604 for c336f2c2e39a9d49c5b71a6b5f4feb15ed122546)
- ci-result: `not a check` passed (Check results for c336f2c2e39a9d49c5b71a6b5f4feb15ed122546 come from the CI run https://github.com/doodla/athena/actions/runs/51407198604 (972s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: Recorded Athena checks for `cargo fmt --check`, `cargo clippy` and `cargo test` pass on the final tree, and existing tests still pass.)

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- grep (paths inside your working directory)
- head (paths inside your working directory)
- ls (paths inside your working directory)
- tail (paths inside your working directory)
- wc (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
