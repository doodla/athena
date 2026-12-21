# Job 20261220-092414-8g1f: verify "Show the reader the system facts on container reclaim and long runs"

## Request (verbatim)

> Priority: high
> 
> Fix the root cause of a repeated failure: Long job runs are started as untracked processes tied to the lifetime of whatever launched them, suc
> 
> The same cause has produced failures in more than one job. Find the cause where it originates and fix it there, so the whole class is prevented; do not work around one instance.
> 
> First ask what information the failing stage lacked, and change the code so that information is given to it: in its brief, in the system facts it is shown, or in the inputs its reader receives. Prefer this over any rule that refuses work.
> 
> A refusal rule is allowed only when giving the stage that information cannot prevent the failure. A request that adds one must state the expected share of past accepted readings the rule would refuse.
> 
> Failure class: untracked-long-run-killed-by-container-reclaim (20261016-161510-5rpp)
> Cause: Long job runs are started as untracked processes tied to the lifetime of whatever launched them, such as a background command with a time limit or a container that can be reclaimed. Athena does not run the job under its own supervision, and...
> Seen 11 time(s) in 10 jobs. The introspections that record it:
> Introspection 20261026-104733-r58t (job 20261026-100656-h9wq); prevention it proposed: Make `athena retry` and `athena run` start the job under an Athena-tracked, detached worker. The worker should survive the end of the calling command, record its state, and be resumable. The command should return at once with the job id and...
> Introspection 20261215-011111-n8cw (job 20261214-225903-mtq2); prevention it proposed: Give running drains and jobs a custody record. Mark the drain and its in-flight job in state as they run. On startup, or from a supervisor, detect a drain whose process is gone. Then mark the job interrupted, resume it from the last finishe...
> Introspection 20261215-071011-ysdb (job 20261108-164918-yakx); prevention it proposed: Run the drain under a supervisor that survives container restarts, so the process does not depend on a person to relaunch it. At start-up, the supervisor should find jobs left interrupted by a dead process and resume or retry them automatic...
> Introspection 20261215-234428-b7jc (job 20261215-194647-t3ht); prevention it proposed: Give the drain a tracked custody model. It would record the drain and its in-flight job and stage in the state directory with a heartbeat. A supervisor or the session start hook would check on start whether a drain was running and died. If ...
> Introspection 20261216-010055-st70 (job 20261216-001632-kp02); prevention it proposed: Give Athena a custody model for running work. Record the drain and each in-flight job with a heartbeat and a stage checkpoint, including the approved plan. On start, or from a scheduled supervisor outside the job process, detect a drain or ...
> Introspection 20261216-034255-9snq (job 20261216-010126-w2f3); prevention it proposed: Athena should run drain and retry as tracked, detached runs that report liveness. Athena should also provide its own keep-alive that holds the session active while any job runs and restarts itself at the 2-hour limit. After a container rest...
> Introspection 20261216-034321-yd4n (job 20261216-010126-w2f3); prevention it proposed: Add a custody model for running work. Record the drain and its in-flight job in durable state with the stage reached. Add a startup check that finds a drain or job that died mid-run. It should resume at the interrupted stage, keeping passed...
> Introspection 20261217-004724-dzy9 (job 20261216-175442-e2w8); prevention it proposed: Add a supervisor for the drain that survives container restarts. It should be started automatically at session or container start. It should record a heartbeat for the drain and the in-flight job. On start it should detect an interrupted dr...
> Introspection 20261218-000225-sc1a (job 20261217-233453-cq2n); prevention it proposed: Add a supervised drain that survives container restarts. A start-up hook or supervisor should relaunch the drain with its last budget on container boot. It should resume or recover the interrupted job and record the restart as a system even...
> Introspection 20261219-000546-mqbk (job 20261218-152834-4xvn); prevention it proposed: Add a supervised drain that survives container restarts. It should record its remaining daily budget and in-flight job in the state directory. A start-up hook or watchdog should check at session start whether a drain should be running and r...
> Introspection 20261220-092355-x3m7 (job 20261219-161322-c6r8); prevention it proposed: Before a reading is accepted, check it against the recorded cause of the failure class the request cites. Check that any fact written for agents is true about the environment. For container reclaim, the fact must say that only a tracked, re...
> 
> Acceptance:
> - The root cause is named in the change description and fixed where it originates, not at one instance
> - A test fails without the change and passes with it, for the cause and not only for one job
> - fmt, clippy and test pass
> 
> Files: crates/

## Reading (accepted by the user)

Root cause: the planner and critic briefs carry docs/system-facts.md (including "Long runs and container reclaim"), but the reader brief does not. The reader therefore writes readings and criteria that assume a detached or time-limited run survives, and 11 failures in 10 jobs followed (20261026-100656-h9wq, 20261214-225903-mtq2, 20261108-164918-yakx and others). The fix adds the same system-facts section to `reader_brief` and adds no refusal rule. The audience is the reader agent and the person judging its readings.

Assumptions:
- Code survey: read crates/athena-context/src/briefs.rs (SYSTEM_FACTS at line 1643, system_facts_section at line 1646, tests at lines 3728-3840), crates/athena-context/src/briefs/planner.rs (calls system_facts_section at lines 191 and 570) and crates/athena-context/src/briefs/reader.rs (reader_brief at line 491). reader_brief composes the request, glossary, refusal, earlier-attempt, referenced-jobs, prior-result, earlier-readings, reference, verifier-can-run and headroom sections and the listing. It has no system-facts section. The entry point is reader_brief, called from crates/athena-core/src/reading.rs:662. The change adds no record or data file, so there is no records allow-list or AnyRecord change.
- Existing code: docs/system-facts.md already holds the fact 'Long runs and container reclaim' (line 59). SYSTEM_FACTS and system_facts_section in crates/athena-context/src/briefs.rs are reused unchanged, and the existing planner/critic tests in briefs.rs are extended to cover the reader.
- The fact text already says a detached worker does not survive a reclaim and that only tracked commands plus a re-run resume work, so I expect no edit to docs/system-facts.md. It has a 7,000-byte size test, so a change must respect that.
- The change adds no refusal rule, so there is no refused-share figure. It only gives the stage information, as the request prefers.
- Field meaning: not applicable, because no field, CLI argument or config key is reused.
- Prior jobs: the candidates of 20261026-100656-h9wq (code-health check, superseded by retry 20261026-104801-0pwx), 20261214-225903-mtq2 (drain budget) and 20261108-164918-yakx (landing rebuild staleness) record no changed files. Their requested work was a different goal, and this request fixes only the shared failure cause, so their deliverables are not part of this change. Nothing is kept or reused from them, and their listed paths are excluded in out_of_scope.
- The reader prompt file is at its token limit (2 tokens left), so the fact is added through the brief, which is code, and no prompt file is edited.
- Environment: none. The change needs no CI, push, PR or records read.

## Acceptance criteria

1. [behavior] A new unit test in crates/athena-context/src/briefs.rs builds reader_brief(&reader_inputs(&reading())) and asserts it contains '## System facts' and the whole SYSTEM_FACTS text. This includes 'A detached worker does NOT survive a container reclaim or restart'. The test fails on the code before the change and passes after it. Run: cargo test -p athena-context.
2. [behavior] The existing system-facts tests still pass. These cover the planner and critic carrying the facts, the facts staying under 7,000 bytes, and every fact citing a source. Run: cargo test -p athena-context.
3. [content] In crates/athena-context/src/briefs/reader.rs, reader_brief calls system_facts_section (the same function the planner and critic use). The diff adds no refusal or check function and no change to reading.rs validation.
4. [content] A decision is appended to docs/decisions.md as a new entry with a Provenance bullet. It names the root cause: the reader was not shown the long-run and container-reclaim fact. CHANGELOG.md gains an entry. No existing decision entry is edited.
5. [behavior] cargo fmt --check passes.
6. [behavior] cargo clippy --all-targets passes with no warnings.
7. [behavior] cargo test passes across the workspace, including the existing reader_brief tests in briefs.rs. Any test that compares reader brief text is updated for the new section.

## Expected deliverables

- crates/athena-context/src/briefs/reader.rs (modify)
- crates/athena-context/src/briefs.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)
- docs/system-facts.md (modify)
- crates/athena-core/src/reading.rs (modify)

## Out of scope

- Building a supervisor, heartbeat or automatic relaunch for the drain; the system facts say it is not built.
- Adding any rule that refuses readings.
- Editing prompt files, which have no token room.
- Deliverables of jobs 20261026-100656-h9wq, 20261214-225903-mtq2 and 20261108-164918-yakx: code_health.rs, drain.rs, admission.rs, land.rs, run/mod.rs and the others they listed.
- Changes to athena.toml, defaults.toml or workflows.
- Edits to records/ or existing decisions.

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criteria check the reader brief actually carries the container-reclaim fact, not that a function exists.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: fmt, clippy and test are listed as criteria.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The fix is made where the brief is composed, so every reader run gets the fact.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base e12ff9b4c9da → candidate b5ca2ec9d426. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                               |  1 +
 crates/athena-context/src/briefs.rs        | 10 ++++++++++
 crates/athena-context/src/briefs/reader.rs |  3 ++-
 docs/decisions.md                          | 16 ++++++++++++++++
 4 files changed, 29 insertions(+), 1 deletion(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261220-092414-8g1f/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261220-092414-8g1f/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50772354942 for b5ca2ec9d426e9a547629cdd0ae2b3c10e21a44b)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50772354942 for b5ca2ec9d426e9a547629cdd0ae2b3c10e21a44b)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50772354942 for b5ca2ec9d426e9a547629cdd0ae2b3c10e21a44b)
- ci-result: `not a check` passed (Check results for b5ca2ec9d426e9a547629cdd0ae2b3c10e21a44b come from the CI run https://github.com/doodla/athena/actions/runs/50772354942 (983s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: cargo fmt --check passes.; cargo clippy --all-targets passes with no warnings.; cargo test passes across the workspace, including the existing reader_brief tests in briefs.rs. Any test that compares reader brief text is updated for the new section.)

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
