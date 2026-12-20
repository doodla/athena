# Job 20261219-161322-c6r8: verify "Tell agents long Athena runs must be detached, not launcher-bound"

## Request (verbatim)

> Priority: normal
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
> Seen 10 time(s) in 9 jobs. The introspections that record it:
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
> 
> Acceptance:
> - The root cause is named in the change description and fixed where it originates, not at one instance
> - A test fails without the change and passes with it, for the cause and not only for one job
> - fmt, clippy and test pass
> 
> Files: crates/

## Reading (accepted by the user)

Root cause: the code already starts jobs and drains detached by default (main.rs, display.rs notices), but the system facts shown to planner and critic say nothing about it. Agents therefore launch long runs under time-limited or reclaimable launchers (10 times in 9 jobs, including 20261026-100656-h9wq, 20261214-225903-mtq2 and 20261108-164918-yakx). I add that fact, with its source, to docs/system-facts.md and test that both briefs carry it. No refusal rule is added.

Assumptions:
- Code survey: I read crates/athena-cli/src/main.rs, crates/athena-cli/src/display.rs (run_notice, drain_notice, foreground_notice, interrupted listing), crates/athena-cli/src/drain.rs (interrupted jobs are retried) and crates/athena-context/src/briefs.rs (SYSTEM_FACTS is include_str of docs/system-facts.md, system_facts_section is used by the planner and critic briefs; the test the_system_facts_state_every_fact_with_a_source_and_stay_short checks a marker list, source per bullet, and size). No record or data file is added, so check_record_file and AnyRecord do not apply.
- Existing code: crates/athena-cli/src/main.rs, crates/athena-cli/src/display.rs, crates/athena-cli/src/drain.rs and crates/athena-context/src/briefs.rs already give detached workers, interrupted-job listing and drain resume. The change extends SYSTEM_FACTS and its marker test and builds no custody model.
- Field meaning: no field, record key or config key is reused or added.
- The custody and supervisor ideas in the introspections are largely built already (detached worker, pid file, interrupted listing, drain resume). What the failing stages lacked is the knowledge in the planner/critic system facts, so I give them that information instead of adding a refusal rule; no refusal rule is added, so no refusal-rate share applies.
- Previous jobs: 20261026-100656-h9wq, 20261214-225903-mtq2 and 20261108-164918-yakx are cited only as sightings and none was verified. Their candidates changed no recorded files, so their scopes (code_health.rs, drain budgets, land.rs rebuild) are dropped as unrelated to this cause. Each finding is addressed by the new fact, or no longer applies because detached workers already exist.
- Goal and audience: the planner and critic agents who read the system facts, and the maintainer who judges whether long runs stop dying with their launcher.
- Environment: none; the change is local to the repository and touches no CI workflow, push or PR.

## Acceptance criteria

1. [content] docs/system-facts.md has a new bullet, with a source path, saying that athena go, ask, retry and drain start a detached worker by default; that a time-limited background command, a --foreground run or a reclaimable container ends the run with its launcher; and that `athena retry <job>` or `athena drain` resumes interrupted jobs. The bullet names the root cause (untracked long run tied to its launcher).
2. [behavior] A new or extended unit test in crates/athena-context/src/briefs.rs asserts that the planner and critic briefs contain the detached-worker fact. Run `cargo test -p athena-context`. The test fails when the bullet is removed from docs/system-facts.md.
3. [behavior] The existing size and source-per-bullet test the_system_facts_state_every_fact_with_a_source_and_stay_short still passes with the new bullet. Run `cargo test -p athena-context`.
4. [behavior] No refusal rule is added; the diff changes no admission or refusal code. Check with `git diff`.
5. [behavior] cargo fmt --check, cargo clippy and cargo test pass, as an Athena-recorded check on the final tree (D115).
6. [content] CHANGELOG.md gets an entry that names the root cause. docs/decisions.md changes only by a new appended decision with a Provenance bullet, and no existing entry is edited.

## Expected deliverables

- docs/system-facts.md (modify)
- crates/athena-context/src/briefs.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)

## Out of scope

- Building a new supervisor, heartbeat or custody record: detached workers, the drain pid file and the interrupted listing already exist.
- The earlier jobs' own scopes: code_health.rs, drain budget changes, and land.rs or run/mod.rs rebuild staleness.
- Any new refusal or admission rule.
- Edits to athena.toml, defaults.toml or workflows, and edits to existing docs/decisions.md entries or records/.

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: One criterion runs the briefs test, which fails when the fact is removed.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: fmt, clippy and test must pass.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The fix goes in the system facts both planning roles receive, not at one job.
- small: Prefer one focused change; size is a design choice, not a wish list. Here: One focused documentation fact and its test.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base 14603b80ce93 → candidate 6509f68d512b. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                        |  1 +
 crates/athena-context/src/briefs.rs | 20 +++++++++++++++++++-
 docs/decisions.md                   | 15 +++++++++++++++
 docs/system-facts.md                |  5 +++++
 4 files changed, 40 insertions(+), 1 deletion(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261219-161322-c6r8/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261219-161322-c6r8/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50605481285 for 6509f68d512ba6192202bf14baeb825455c580ee)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50605481285 for 6509f68d512ba6192202bf14baeb825455c580ee)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50605481285 for 6509f68d512ba6192202bf14baeb825455c580ee)
- ci-result: `not a check` passed (Check results for 6509f68d512ba6192202bf14baeb825455c580ee come from the CI run https://github.com/doodla/athena/actions/runs/50605481285 (947s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: cargo fmt --check, cargo clippy and cargo test pass, as an Athena-recorded check on the final tree (D115).)

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
