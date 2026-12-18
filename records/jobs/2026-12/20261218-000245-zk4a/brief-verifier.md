# Job 20261218-000245-zk4a: verify "Tell users a dead drain left jobs interrupted and how to resume"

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
> Seen 9 time(s) in 8 jobs. The introspections that record it:
> Introspection 20261026-104733-r58t (job 20261026-100656-h9wq); prevention it proposed: Make `athena retry` and `athena run` start the job under an Athena-tracked, detached worker. The worker should survive the end of the calling command, record its state, and be resumable. The command should return at once with the job id and...
> Introspection 20261215-011111-n8cw (job 20261214-225903-mtq2); prevention it proposed: Give running drains and jobs a custody record. Mark the drain and its in-flight job in state as they run. On startup, or from a supervisor, detect a drain whose process is gone. Then mark the job interrupted, resume it from the last finishe...
> Introspection 20261215-071011-ysdb (job 20261108-164918-yakx); prevention it proposed: Run the drain under a supervisor that survives container restarts, so the process does not depend on a person to relaunch it. At start-up, the supervisor should find jobs left interrupted by a dead process and resume or retry them automatic...
> Introspection 20261215-234428-b7jc (job 20261215-194647-t3ht); prevention it proposed: Give the drain a tracked custody model. It would record the drain and its in-flight job and stage in the state directory with a heartbeat. A supervisor or the session start hook would check on start whether a drain was running and died. If ...
> Introspection 20261216-010055-st70 (job 20261216-001632-kp02); prevention it proposed: Give Athena a custody model for running work. Record the drain and each in-flight job with a heartbeat and a stage checkpoint, including the approved plan. On start, or from a scheduled supervisor outside the job process, detect a drain or ...
> Introspection 20261216-034255-9snq (job 20261216-010126-w2f3); prevention it proposed: Athena should run drain and retry as tracked, detached runs that report liveness. Athena should also provide its own keep-alive that holds the session active while any job runs and restarts itself at the 2-hour limit. After a container rest...
> Introspection 20261216-034321-yd4n (job 20261216-010126-w2f3); prevention it proposed: Add a custody model for running work. Record the drain and its in-flight job in durable state with the stage reached. Add a startup check that finds a drain or job that died mid-run. It should resume at the interrupted stage, keeping passed...
> Introspection 20261217-004724-dzy9 (job 20261216-175442-e2w8); prevention it proposed: Add a supervisor for the drain that survives container restarts. It should be started automatically at session or container start. It should record a heartbeat for the drain and the in-flight job. On start it should detect an interrupted dr...
> Introspection 20261218-000225-sc1a (job 20261217-233453-cq2n); prevention it proposed: Add a supervised drain that survives container restarts. A start-up hook or supervisor should relaunch the drain with its last budget on container boot. It should resume or recover the interrupted job and record the restart as a system even...
> 
> Acceptance:
> - The root cause is named in the change description and fixed where it originates, not at one instance
> - A test fails without the change and passes with it, for the cause and not only for one job
> - fmt, clippy and test pass
> 
> Files: crates/

## Reading (accepted by the user)

Root cause as read: a reclaimed container or timed-out caller ends the detached drain or job worker, and nothing tells the next user or agent that work was cut off. I read the repository's own fix as already present: detached workers exist, and `athena drain` resumes interrupted jobs. So the job adds that missing information to the next command's output: when the drain's pid file is dead and interrupted jobs exist, `athena status`, `drain-status`, `go`, `ask` and `retry` say so and name `athena drain`. It also puts the "never run long Athena commands as time-limited foreground or background processes" guidance into the detached-worker notices. Jobs 20261026-100656-h9wq, 20261214-225903-mtq2 and 20261108-164918-yakx are named only as sources of the failure class; their scopes are not reused.

Assumptions:
- Code survey: I read crates/athena-cli/src/drain.rs (interrupted-job retry, in_flight rows, pid file), crates/athena-cli/src/display.rs (detached-worker notices near lines 352-397 and drain-status near 2052), crates/athena-cli/src/main.rs (detach help text), crates/athena-cli/src/wiring.rs (detached worker start with setsid) and crates/athena-cli/src/hooks.rs. The entry points are the `athena drain`, `athena retry` and `athena go` commands. Detached workers and interrupted-job resumption already exist; the gap is that a user or agent whose worker died is not told. No record or data file under crates/ is added, so check_record_file and AnyRecord are not touched.
- Existing code: extend crates/athena-core/src/steward.rs interrupted_work, crates/athena-cli/src/display.rs drain-status rendering and crates/athena-cli/src/drain.rs pid-file handling; do not add a new supervisor or a refusal rule.
- Goal and audience: the person or agent who runs Athena commands in a container that may be reclaimed. They should learn, from the output they already read, that work was cut off and how to resume it.
- Term ladder: not used; no structural ladder, rung or tier term in the request.
- Environment: none; the change reads local state-directory files (pid file, job registry) only and no CI, push or PR.
- Field meaning: no existing field or key is reused. Any new status line is derived from the existing drain.pid and interrupted-job listing.
- This adds no refusal rule. It adds information to output, as the request prefers, so no refused-reading share applies.
- Consumers: none found for any config; no athena.toml, defaults.toml or workflow change is planned.

## Acceptance criteria

1. [content] The change description in CHANGELOG.md names the root cause: long runs tied to the lifetime of a launcher or reclaimable container, with the caller never told that the drain died and jobs were left interrupted. The CHANGELOG.md diff shows this.
2. [behavior] A new test in crates/athena-cli/tests/drain.rs plants a dead drain.pid and a dispatched job with no process. It runs the status path and asserts the output says the drain is not running, names the interrupted job, and names `athena drain` as the way to resume. Verify with `cargo test`; the test fails on the code before the change.
3. [behavior] A second new test asserts that with a live drain pid, or with no interrupted job, the new line is absent. This guards against a false alarm.
4. [content] The detached-worker notices in crates/athena-cli/src/display.rs state that a time-limited foreground or background launch ends the work with its launcher, and that the default detached start should be used. The existing display.rs unit tests still pass, including the banned-words checks.
5. [behavior] `cargo fmt --check`, `cargo clippy` and `cargo test` pass on the final tree, as shown by the recorded Athena checks.
6. [content] No refusal or admission rule is added or tightened, and no file under records/, athena.toml, defaults.toml or .github/workflows changes. The diff shows this.

## Expected deliverables

- crates/athena-cli/src/display.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- crates/athena-cli/src/drain.rs (modify)
- crates/athena-core/src/status.rs (modify)
- crates/athena-cli/src/main.rs (modify)
- crates/athena-core/src/steward.rs (modify)
- CHANGELOG.md (modify)

## Out of scope

- A supervisor or init-level service that restarts the drain on container boot
- Changing how a drain resumes interrupted jobs or how the drain budget works
- The files changed in jobs 20261026-100656-h9wq (code_health), 20261214-225903-mtq2 (budget, admission) and 20261108-164918-yakx (land.rs rebuild): all dropped, not kept
- Edits to docs/decisions.md existing entries, records/, athena.toml, defaults.toml or workflows
- Prompt file changes

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criteria check the reader seeing the dead-drain notice, not that a function exists.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: New tests plus fmt, clippy and test criteria.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The cause is named, and the fix gives the missing information to the next command's reader.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base 78054e5943d0 → candidate 831f8954b600. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                      |  1 +
 crates/athena-cli/src/commands.rs |  8 +++++-
 crates/athena-cli/src/display.rs  | 29 +++++++++++++++++++--
 crates/athena-cli/src/drain.rs    | 17 +++++++++++++
 crates/athena-cli/tests/drain.rs  | 53 +++++++++++++++++++++++++++++++++++++++
 5 files changed, 105 insertions(+), 3 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261218-000245-zk4a/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261218-000245-zk4a/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50231239784 for 831f8954b6000ba155f8ff2ac448590055153ccd)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50231239784 for 831f8954b6000ba155f8ff2ac448590055153ccd)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50231239784 for 831f8954b6000ba155f8ff2ac448590055153ccd)
- ci-result: `not a check` passed (Check results for 831f8954b6000ba155f8ff2ac448590055153ccd come from the CI run https://github.com/doodla/athena/actions/runs/50231239784 (1154s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: `cargo fmt --check`, `cargo clippy` and `cargo test` pass on the final tree, as shown by the recorded Athena checks.)

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
