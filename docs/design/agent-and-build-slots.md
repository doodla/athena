# Many agents at once, few builds at once: agent slots, build slots and shared compiled output

Status: implemented, in part (D211). Built: the build-slot queue (build job 3), the producer's cargo shim (job 4),
slot-owned warm target directories for local checks (job 5), the build-folder slot (section 11), the first-record
landing stage (job 2, section 12) and the live limits `[parallel] max_concurrency = 3` and `[drain.pipeline]
max_check_slots = 2` (job 6, section 12). Not built, and so not claimed: the memory, CPU and slot-size measurement
of build job 1, the landing rebuild behind a build slot (job 7), the peak in-flight and slot-size records of
jobs 4 to 6, and a build-folder count above 1 (it stays 1, section 11). The note was written as a proposal for the
maintainer, who decides the concurrency model, and for the verifier, who checks every citation against the
records; sections 1 to 11 keep that wording and section 12 records what was done and measured.

Request: run dozens of agents in parallel on one machine with 4 CPUs, 15 GB of memory and about 27 GB of free
disk, where one job's Rust build takes about 10 to 12 GB.

Labels used below: **measured** (read from records, file named), **stated** (given in the request, not found in
any record), **estimate** (reasoned here, not measured), **existing** (built; file named), **new** (not built).
Record paths are relative to the `records/` directory of the evidence snapshot unless they start with
`landings/`, which is its sibling directory.

## 1. Existing code

Nothing in this table is created by this note. Each row says what the code does now and what this design adds.

| What exists | Where | What this design adds |
| --- | --- | --- |
| `athena drain` runs the independent items of one plan group at once, up to `[parallel] max_concurrency` (default 1, ceiling 16 in `MAX_CONCURRENCY_CEILING`, raised from 8 by the first part of build job 6; `athena.toml` sets 2). One thread per worker; landing stays one at a time behind one lock | `docs/design/parallel-jobs.md` (opening section, "First slice built"); `crates/athena-data/src/config.rs` (`Parallel`); `athena.toml` (`[parallel]`) | **Extends.** The worker count becomes the agent-slot count and its ceiling is raised (build job 6). A worker no longer implies a build: builds are a separate, smaller pool (section 4) |
| `[drain.pipeline]` with `max_in_flight`, `max_check_slots` (default 1), `reserve_disk_gb` (default 10), and the disk bound `floor((free - reserve - check_slots x T) / (T + S))` with T = one cold target directory, S = one worktree | `docs/design/async-drain.md` sections 5 and 9; `crates/athena-core/src/disk.rs` (`in_flight_limit`, `start_decision`, `Figures`, `ESTIMATE_T_BYTES` = 6 GB, `ESTIMATE_S_BYTES` = 0.2 GB); `crates/athena-data/src/config.rs` (`PipelineConfig`) | **Reused.** `max_check_slots` is read only inside the disk formula: a search of `crates/` finds it in `config.rs` and `disk.rs` and nowhere in `crates/athena-cli/`, so nothing counts running builds against it. Build job 3 turned it into an enforced count (`crates/athena-core/src/slots.rs`; built, see section 8) |
| Disk guard: `[disk] min_free_gb` (default 10) checked at dispatch, before the producer, before the checks and before the verifier; idle jobs' `target/` is removed first; a low disk holds the job, it does not fail it | `crates/athena-core/src/disk.rs` (module comment); `crates/athena-core/src/run/checks.rs` (`SnapExec::exec` gates once before the first local check; `free_producer_build` removes `target/produce` before the checks) | **Reused** as the last line of defence. The queue (section 4) keeps most starts from reaching it |
| Each job builds in its own directory: `CARGO_TARGET_DIR = "{job_dir}/target/{side}"`, and a build directory outside the job's directory is refused (D46) | `athena.toml` (`[capabilities.change.env]`); `crates/athena-agent/src/env.rs` (`BUILD_DIR_VARS`, module comment) | **Changes** how a job's directory reaches a slot's warm build (section 5, build job 5) without changing the rule that a job only ever builds in a directory it was given |
| Agents may run `cargo build`, `check`, `test`, `clippy`, `run`, `doc` through Bash; `cargo` options that set the build configuration or directories are refused. The producer and verifier may also pipe output through the read-only filters `head`, `tail`, `wc` and `grep`, with every path argument confined to the snapshot; `sed` is not allowed because `sed -i` writes | `athena.toml` (`producer_commands`, `verifier_commands`); `crates/athena-agent/src/policy.rs` (`check_cargo`) | **Extends.** The producer's own cargo runs are builds too (the producer is not build-free). They take a build slot per command (build job 4) |
| Checks: CI result first, local run as the fallback; local checks run once the disk gate passes, each under `check_timeout_s` (1800) | `docs/design/warm-baseline-build.md` sections 1 and 6; `crates/athena-core/src/routing.rs`; `crates/athena-core/src/run/checks.rs` (`SnapExec`) | **Extends.** The local fallback and the "fails without the change" reruns wait for a build slot. Nothing changes for a CI-reused check, which runs no local build |
| Warm baseline of `main` for the checks: measured at about 0.6 to 1.1 minutes per landed job and not recommended; a shared target directory across jobs was rejected (lock contention, fresh modification times); `sccache` was left unmeasured | `docs/design/warm-baseline-build.md` sections 3 to 6 | **Consulted, not repeated.** Section 5 keeps its two findings (workspace crates always rebuild in a fresh snapshot; third-party crates are reusable) and applies them per slot, not per `main` |
| `sccache` support: the pinned binary's path, a cold two-worktree measurement that records hits and misses (`athena measure-build`), the status line that prints them. The wiring in `athena.toml` was removed after a report of 0 hits (D84) | `crates/athena-data/src/paths.rs` (`sccache_root`, `sccache_binary`); `crates/athena-core/src/disk.rs` (`CargoBuilder`, `measure_build`); `crates/athena-core/src/status.rs` (`build_measurement_line`); `docs/design/async-drain.md` section 9 alternative e; `docs/design/roadmap.md` | **Reused** for the measurement. Section 5 records why `sccache` is the first thing to try again and why it does not cut disk |
| Landing and rebuild: one ordered landing queue, a `landing` lock, `rebuild_due`, `rebuild_if_due` running `setup.sh`; the proposal to batch the rebuild and keep waiting jobs in the queue | `docs/design/continuous-landing.md`; `crates/athena-cli/src/drain.rs` (`rebuild_if_due`, the `Steps::rebuild` step that runs `setup.sh`); `setup.sh` (line 29: `cargo run --locked --release -p xtask -- setup`) | **Reused** for the queue and batching jobs. This note adds one finding about the stage's measurement (section 6.1) and puts the rebuild behind a build slot (build job 7) |
| `StageMinutes`, `landing_record_time`, `landing_end`, `landed_jobs`: the six stages of a landed job, and the landing record used to end the last one | `crates/athena-core/src/status.rs` (lines 650 to 700 and 793 to 902); `crates/athena-git/src/snapshot.rs` writes the throwaway snapshot directory each agent works in (`Snapshot::create`), the per-agent source copy that the 0.2 GB figure in section 7 stands for | **Changes** `landing_record_time` (build job 2) and reads `snapshot.rs` only for what an agent's directory costs |

## 2. What the records say about where a job's time goes

### 2.1 The population and the sample

`status --snapshot` on this job's evidence snapshot prints: 370 landed, 98 failed, 130 rejected, 107 dropped,
193 queued and 976 jobs in all, 174 landing records, and a throughput line for 2026-11-04 of 14 landings.
Command: `cargo run -p athena-cli -- status --snapshot <evidence directory>`.

**Sample.** The 14 jobs whose `outcome.json` has `"state": "landed"` and an `at` on 2026-11-04 (found by searching
`jobs/**/outcome.json` for that state and date; 14 files, the same number as the status throughput line for that
day). Of the 14 I read **5 in full**: `20261104-054754-b4f5`, `20261104-141009-hsg4`, `20261104-153614-pzfw`,
`20261104-171135-911m`, `20261104-194933-s8v3` (all under `jobs/2026-11/`). Five jobs is a small sample: the
figures show how the time splits in these five and are not population medians. The population view is the
`status --snapshot` median in section 2.4.

**Left out, exactly:**

- The other 9 of the 14, **not read** (no property of theirs excluded them; I ran out of budget): `20261104-002852-g39r`,
  `20261104-065707-4pvy`, `20261104-091422-p3kx`, `20261104-091432-d10c`, `20261104-103213-f1cw`,
  `20261104-124034-ysc4`, `20261103-231410-asf2`, `20261103-231510-20z0` and `20261010-154013-a9gz`. The last was
  dispatched in October and closed as landed on 2026-11-04T03:35 (`jobs/2026-10/20261010-154013-a9gz/outcome.json`,
  `wall_time_execution` 3689 s), so it would also be a poor sample member for a one-day view.
- Every job that did not land on 2026-11-04, whatever its state. This includes directories on 2026-11-04 that never
  ran a model: `jobs/2026-11/20261104-123907-qrwr/` and `jobs/2026-11/20261104-142256-p9e4/` hold only
  `request.json`, `outcome.json` (`"state": "dropped"`) and `score.json`, with no `invocations/` and no
  `job.json`. `jobs/2026-11/20261104-074021-6z29/` holds only `request.json`, `reading-1.json` and a reader
  invocation, with no `job.json` and no `outcome.json`. `jobs/2026-11/20261104-102639-h6ep/` holds a request, a
  reading, a reader invocation, `priority-1.json`, `outcome.json` (`"state": "dropped"`) and `score.json`, with no
  `job.json`. None of these four is among the 14 landed.
- Directories whose first invocation is not a reader (`01-audience.json`, `01-steward.json`): these are audience
  ratings and steward runs, not request jobs. There are 16 of them under the date prefix `20261104-` (ten
  audience, six steward; read from the listing of `jobs/2026-11/20261104-*/invocations/01-*.json`, which has 42
  entries, 26 of them readers).
- Counts for scale: `jobs/*/*/job.json` matches 638 files and `jobs/*/*/invocations/01-*.json` matches 909 files, so
  the job directories are not uniform: some hold invocations without a `job.json`. The 976 in the status line counts
  jobs by state and is not a count of directories. I did not classify the rest of the directories.

### 2.2 The split, job by job

Definitions, so a reader can reproduce each cell:

- **Start** is the reader's `started_at` (`invocations/01-reader.json`). **End** is the `created_at` of the *first*
  record in `landings/` that lists the job as a `job_landing` commit (reason in section 6.1).
- **Model time** is the sum of `wall_time.value` over every file in the job's `invocations/` (reader, planner,
  critic, producer, verifier). Basis in the records: "athena monotonic clock".
- **Local build and test** is the sum of `duration.value` of the checks in `verification.json` that were not reused
  from CI (`"reused": true` gives 0.0 s). Cargo runs the producer made inside its own invocation are in model
  time and cannot be separated by any record (the invocation record lists `commands_run` but no per-command time).
- **Waiting** is End minus Start minus the other two. It holds the wait for the CI run of the candidate, the wait
  for the CI result of the base, queueing, and the gap to the landing record.

| Job | Start to first landing record | Model time | Local build and test | Waiting |
| --- | --- | --- | --- | --- |
| `20261104-054754-b4f5` | 1957.0 s (05:50:06 to 06:22:43) | 202.8 s (reader 40.2, producer 93.9, verifier 68.7) | 0 s (all three checks reused) | 1754.2 s |
| `20261104-194933-s8v3` | 1292.2 s (19:49:35 to 20:11:08) | 105.0 s (22.4, 57.6, 25.1) | 0 s (reused) | 1187.2 s |
| `20261104-171135-911m` | 4850.8 s (17:11:38 to 18:32:29) | 1910.0 s (reader 21.0, planner 149.1, critic 54.2, producer 1604.0, verifier 81.7) | 903.3 s (`fails-without-2` 20.0, `fails-without-3` 883.1 over 2174 tests, one more 0.2) | 2037.5 s |
| `20261104-153614-pzfw` | 2456.5 s (18:37:23 to 19:18:20) | 439.7 s (50.8, 210.8, 178.1) | 0 s (reused) | 2016.8 s |
| `20261104-141009-hsg4` | 3080.7 s (20:22:50 to 21:14:11) | 2120.8 s (reader 37.3, planner 201.4 and 133.9, critic 92.5 and 90.6, producer 1412.5, verifier 152.6) | 75.2 s (three `fails-without` runs, 41.7 + 16.8 + 16.8) | 884.7 s |
| **Total of the 5** | **13637.2 s** | **4778.4 s (35.0%)** | **978.5 s (7.2%)** | **7880.3 s (57.8%)** |

The landing-record times are read from the record file names (`landings/20261104-062243-y5nm.json` for `b4f5`,
`20261104-201108-2zzz` for `s8v3`, `20261104-183229-6dhz` for `911m`, `20261104-191820-ny02` for `pzfw`,
`20261104-211411-rts4` for `hsg4`); the file name's time matched `created_at` to the second where I opened the
file (`y5nm`: `2026-11-04T06:22:43.3Z`). Check durations are from `jobs/2026-11/<job>/verification.json`.

### 2.3 Where one job's waiting sits (`b4f5`, the job read in the most detail)

| Gap | Seconds | Records |
| --- | --- | --- |
| Dispatch (`job.json` `dispatched_at` 05:51:00.8) to the producer's `started_at` 06:06:12.0 | 911 | `jobs/2026-11/20261104-054754-b4f5/job.json`, `invocations/02-producer.json` |
| Producer `ended_at` 06:07:45.9 to verifier `started_at` 06:17:18.3 (checks stage; all three checks were reused from a CI run, recorded 0.0 s each) | 573 | `invocations/02-producer.json`, `invocations/03-verifier.json`, `verification.json` |
| Verifier `ended_at` 06:18:27.1 to the first landing record 06:22:43.3 | 256 | `invocations/03-verifier.json`, `landings/20261104-062243-y5nm.json` |

So for this job the model worked for 3.4 minutes of 32.6, and the 573 s gap matches the CI run duration
(`warm-baseline-build.md` section 2.1 measured a median CI run of 583 s). The 911 s before the producer is not
explained by any record I read: `warm-baseline-build.md` section 1 says the baseline waits for the base's CI run
up to `ci_wait_s`, which is a candidate cause, not a measurement.

### 2.4 The population view from `status --snapshot`

`status --snapshot` prints, for the last 20 measured landed jobs, the median per stage in minutes: reading 0.6,
planning 4.3, producer 12.8, checks 0.7, verifier 3.1, **landing and rebuild 1069.2**. The first five stages sum to
21.5 minutes (0.6 + 4.3 + 12.8 + 0.7 + 3.1). Idle time between jobs is 16072.1 minutes and the 296 jobs that did
not land took 4937.5 minutes. The stage definition is `StageMinutes` in `crates/athena-core/src/status.rs`.

What this means for sizing: model plus local build and test is where the machine is busy; most of a job's wall
time is waiting (57.8% in the sample), and the "longest stage" in `status` is, for these five jobs, mostly a result
of which landing record the code picks (section 6.1). Both facts point the same way: an agent slot must not be held while the
job waits.

## 3. Two kinds of slot

| | Agent slot | Build slot |
| --- | --- | --- |
| What it admits | One model invocation (reader, planner, critic, producer, verifier) and its bookkeeping | One cargo command that compiles or runs tests: a producer Bash `cargo` call, a local check, a "fails without" rerun, the landing rebuild |
| How long it is held | The invocation's wall time (sample: 22 to 1604 s) | One command (bounded by `check_timeout_s` 1800 for checks, by the Bash timeout for a producer command: `bash_default_timeout_ms` 600000 and `bash_max_timeout_ms` 1200000 in `athena.toml`) |
| Limited by | Memory, CPU for the host process, plan-group independence, the API rate limit and cost caps | Disk (target directories) and CPU (compiles) |
| Count on this machine | 12, raised to 16 after measurement (section 7) | 1 today, 2 after build jobs 3 to 5 (section 7) |
| Where it lives | `[parallel] max_concurrency` (existing; ceiling raised in build job 6) | `[drain.pipeline] max_check_slots` (existing field; enforced in build job 3; the name stays, its meaning widens to "build slots") |

The point of the split: an agent is mostly thinking, not compiling. Model time was 35.0% of the sample's wall
time and local build and test 7.2%; the rest was waiting. A single pool of "workers" would either hold a
10 to 12 GB build directory for an agent that is waiting, or hold an agent back because a build is running.
Two pools let many agents wait cheaply and keep the disk-heavy work to a number the disk can hold.

## 4. The build-slot queue

**A slot** is a counting semaphore of `max_check_slots` entries, kept as lock files under the Athena state
directory so that the drain, `athena go` and a producer's shell all see the same count. The existing job and
repository locks in `crates/athena-core/src/state.rs` are the model; a held lock dies with its process, so a
crashed job frees its slot without a sweeper.

**Who asks.** Every cargo command that compiles. In code: `SnapExec::exec` in `crates/athena-core/src/run/checks.rs`
(local checks and reruns); the producer's cargo commands (a wrapper placed first on the agent's `PATH`, build job 4);
`rebuild_if_due` in `crates/athena-cli/src/drain.rs` (the landing rebuild, build job 7).

**Order.** Strict priority classes, first in first out inside a class, with ageing:

1. Landing rebuild. It runs under the `landing` lock, so every ready landing waits behind it.
2. A check or rerun of a candidate (a job that is about to finish, which frees its worktree and directory).
3. A producer's cargo command, ordered by the job's priority tier (`priority-1.json`: urgent, then high, then the
   rest) and then by the time the command asked.

A request that has waited longer than `build_age_promote_s` (a parameter; initial value 600 s, an estimate, about
one CI run) moves up one class, so class 3 cannot starve behind a steady stream of class 2.

**Timeout.** A request waits at most `build_wait_s` (parameter; initial value 1800 s, equal to `check_timeout_s`).
Past it:

- For a check or rerun, the job is **held, not failed**: it closes with no verdict and the reason
  `environment: build slot wait`, resumes by the existing hold-and-resume path (`disk.rs`, `LowDisk`, resume mark)
  and uses no attempt. A held job is not a work failure for introspection or the scope guard.
- For a producer's cargo command, the wrapper exits 75 with the message "no build slot free for 1800 s; try
  again" and the producer decides (it may retry); this is an environment message, not a policy denial.
- For the landing rebuild, the drain does not time out: a rebuild that cannot start stops landings, as a failed
  rebuild does (D140 in `async-drain.md`).

A slot's own run is bounded as today (`check_timeout_s`, Bash timeouts), so a stuck holder cannot block the queue
past those limits. A check killed at its deadline already closes `environment: check timed out` (`disk.rs`).

**What the agent slot does while a build waits.** Nothing is held but its place: a producer waiting for a build
slot is blocked in its cargo command, which counts as model-slot time (the agent process exists). That is why the
agent count is set by memory (section 7), not by builds.

## 5. Sharing compiled output so a build costs far less disk

### 5.1 The numbers this rests on

- **Cold build, one job: 10 to 12 GB (stated in the request).** No record in the snapshot measures it: the records
  directory has no `athena.build-measurement/1` record (listing of `records/`: no such directory), and the code
  falls back to `ESTIMATE_T_BYTES` = 6 GB (`disk.rs`), a design estimate that is below the stated figure. Build job 1
  produces the measured figure. Until then the arithmetic in section 7 uses 10 and 12 GB.
- **Worktree, one agent: 0.2 GB (estimate, `ESTIMATE_S_BYTES`).**
- **The local-fallback rate is small.** In the sample, 4 of 5 jobs ran no local check (reused from CI), so the
  disk is mostly taken by the producer's own builds and by the occasional local rerun.

### 5.2 Alternatives

| Option | Effect on disk per build | Effect on time | Call |
| --- | --- | --- | --- |
| A. One shared `CARGO_TARGET_DIR` for all jobs | Best (one directory) | Cargo locks the directory, so builds queue; jobs overwrite each other's workspace crates | **Rejected**, as in `warm-baseline-build.md` section 5 and D46 (`env.rs` refuses a build directory outside the job's directory) |
| B. `sccache` shared compile cache | **None**: every job still writes a full `target/`; it only skips compiling | Cuts compile CPU where path and flags match; wiring reverted after a report of 0 hits (D84), cause not found, and per-job directories widen path differences | **Try again first, as a measurement only** (build job 1), because the code already exists. It is not the disk answer |
| C. Warm baseline copy of `main`'s `target/` per job (reflink or hard-link copy) | Near zero extra if the filesystem supports reflink; a full copy otherwise. The filesystem was not checked | Third-party crates warm; workspace crates still rebuild (fresh modification times, `warm-baseline-build.md` section 3) | **Rejected for now:** depends on a filesystem feature not verified here, and the refresh job it needs was already judged not worth it |
| D. **Slot-owned warm target directories** | **One directory per build slot, not per job**: disk is slots x one directory, however many agents there are | Third-party crates stay compiled between the jobs that use the slot; workspace crates rebuild | **Chosen** (below) |
| E. Smaller outputs: `CARGO_PROFILE_DEV_DEBUG=line-tables-only` (or 0) and `CARGO_INCREMENTAL=0` in `[capabilities.change.env]` | Cuts the size of each directory | Slightly faster links (estimate); no effect on test results, though a test that reads debug information would notice | **Chosen, with D**; it is a Cargo feature, not new code. It edits `athena.toml`, a governance file, so it is its own job by the maintainer |

**Buy-first call.** Cargo's own profile settings (E) and the existing `sccache` support (B) cost no new code, so they
come first and are measured. A custom cache, a copy-on-write layer or a new cache service (C) is built only if
build job 1 shows that D and E leave a build over the slot budget. D is new code but small: a directory that
outlives a job, a lock, and one `cargo clean -p`. No maintained tool offers "a target directory owned by a slot"
as such, and Cargo has no stable shared third-party cache, so this part is built.

### 5.3 The scheme (D with E)

1. At start, Athena makes `max_check_slots` slot directories `<state>/build-slots/<n>/target`.
2. A job that wins slot `n` gets `{job_dir}/target/<side>` as a symlink to it for the duration of one command. The
   path inside the job directory still satisfies the rule in `env.rs` (lexical, inside the job's directory), so the
   D46 isolation rule is not relaxed; whether the check in `env.rs` is lexical or resolves links must be confirmed
   by reading its body, which I did not (I read the module comment and the constant).
3. When the command ends, Athena runs `cargo clean -p <each workspace member>` in the slot directory, which removes
   workspace-crate output and keeps third-party output. This is what stops the slot growing by one set of workspace
   crates per job (each job's snapshot has a different path, so fingerprints differ).
4. A slot directory over `slot_max_gb` (parameter) is deleted whole and rebuilt cold on the next use.

**Disk per build slot (estimate): 5 to 6 GB**, that is, about half the stated 10 to 12 GB, reasoning: E removes most
debug information (which is the bulk of a debug `target/`), and D keeps only dependencies. This is an estimate with
no measurement behind it; build job 1 and build job 5 replace it with a measured figure. **Disk per additional job
is about 0 for the build** (the job reuses a slot) plus its 0.2 GB worktree.

Risks. A stale or corrupt slot gives a wrong build; `Cargo.lock` is `--locked` and the slot is deleted on a failed
build whose error is a cargo internal error, not a test failure. Two commands never share a slot at once. If the
workspace crates' output turns out to be most of the size (the estimate is wrong), D saves little, which build job 5
reports.

## 6. The landing-and-rebuild step

### 6.1 What `status --snapshot` shows, and why it is probably an artifact

`status --snapshot` shows landing and rebuild as a median of **1069.2 minutes** against about 21.5 for the other five
stages together (section 2.4): the longest stage by a factor of about 50. Code: `crates/athena-core/src/status.rs`: `landed_jobs` (line 895) sets the stage to
`minutes_between(last_end, landed_at)`, where `landed_at` comes from `landing_end` (line 811): the later of the
landing outcome and `landing_record_time` (line 795), which takes `.max()` of `created_at` over **every** landing
record whose commit list holds a `job_landing` commit of the job.

The records show that a job's commit appears in many landing records, not one. Job `20261104-054754-b4f5` has a
`job_landing` entry in **19** of the 174 `landings/` records (the files named dated 2026-11-04 unless marked: `20261104-062243-y5nm`, `073633-hkk0`,
`120040-nb2h`, `120408-rjyw`, `140457-d97c`, `183229-6dhz`, `191820-ny02`, `201108-2zzz`, `211411-rts4`,
`20261105-014757-7hd7`, `025930-qgxb`, `043742-nr97`, `053534-fjjm`, `063017-gfbj`, `070121-f1sw`, `083451-wmj7`,
`093306-sebk`, `162908-46xa`, `173027-xkkc`), always with the same commit tree `615c277b53116af0f093e19413ee544800d4ac83`. The
first is pull request 380 at 06:22:43 on 2026-11-04, 256 s after the job's verifier ended; the newest is pull
request 415 at 17:30:27 on 2026-11-05, 35.2 hours after it. `status` takes the newest.

For the five sampled jobs, minutes from the verifier's `ended_at` to the first landing record that lists the job
versus to the newest record (`landings/20261105-173027-xkkc.json`, `created_at` 2026-11-05T17:30:27Z):

| Job | To first record | To newest record |
| --- | --- | --- |
| `20261104-054754-b4f5` | 4.3 min | 2112.0 min |
| `20261104-194933-s8v3` | 11.0 min | 1290.4 min |
| `20261104-171135-911m` | 4.6 min | 1382.6 min |
| `20261104-153614-pzfw` | 4.8 min | 1337.0 min |
| `20261104-141009-hsg4` | 4.5 min | 1220.8 min |
| **Median** | **4.6 min** | **1337.0 min** |

The median to the newest record, 1337.0 minutes, is the same order as the 1069.2 that `status` prints (a different
window: the newest 20 landed jobs, which land closer to the newest record). The first-record figure is 4.6 minutes.

What is measured and what is inferred. Measured: the records above, and the code's `.max()`. Inferred, not checked:
that a landing record lists earlier jobs' commits again because the branch a squash lands from still carries them,
and that the first record is the real merge. Build job 2 checks the second against the pull request's merge time
before it changes anything. The earlier design note `continuous-landing.md` (section 2) reasons that the 440.1-minute
median it read is queueing behind other jobs or time in `Waiting`; the records above show the stage is dominated by
a different cause (the record chosen), so that note's "wrong phase" risk (section 7 there) is the one that
happened, and its build job 1 (phase split) should be done on the first-record measure.

The rebuild itself (`setup.sh`, a `--release` build of `xtask`, run in the checkout by `rebuild_if_due`) is in no record:
`continuous-landing.md` section 2 says `hestia.md` records that no record separates it from the stage (I did not
open `hestia.md`), and `continuous-landing.md` build job 5 adds its duration R. Until R exists, this note makes no claim about the rebuild's size.

### 6.2 How to shorten it

1. **Measure it right** (build job 2): end the stage at the first landing record that lists the job. Expected stage
   median for the same 20 jobs: single digit minutes instead of 1069.2 (estimate from the sample's 4.6).
2. **Record the rebuild's duration R and count per window** (`continuous-landing.md` build job 5), so a rebuild that
   is long is visible. Reused, not repeated here.
3. **Batch the rebuild and keep waiting jobs in the queue** (`continuous-landing.md` build jobs 2 to 4). Reused as
   written; this note changes only that the batched rebuild takes a build slot at class 1 (build job 7), so it never
   waits behind a producer's cargo command and never runs beside two other builds on 4 CPUs.
4. **Do not warm the rebuild with a slot directory.** `setup.sh` builds `--release` in the checkout, a different profile
   from the debug slots. Its own incremental `target/` (the checkout's) is what keeps it warm, and no slot can help.

## 7. How many at once on this machine

Inputs: 4 CPUs, 15 GB memory, about 27 GB free disk (stated); 10 to 12 GB per cold build (stated); reserve 10 GB
(`reserve_disk_gb` and `DEFAULT_MIN_FREE_GB` in `crates/athena-data/src/config.rs`); worktree 0.2 GB (estimate,
`ESTIMATE_S_BYTES`). Everything about memory and CPU use below is an **estimate**; none is in a record.

### 7.1 Build slots

Disk, today (one directory per job, no sharing):

- Usable for builds: 27 - 10 = 17 GB.
- Builds that fit: floor(17 / 12) = **1**; with 10 GB, floor(17 / 10) = **1**.
- The existing formula with `max_check_slots` = 1: floor((27 - 10 - 1 x 12) / (12 + 0.2)) = floor(5 / 12.2) = 0, and
  with T = 10, floor(7 / 10.2) = 0. Zero extra jobs fit beside the check slot: one build in total.
- `athena.toml` sets `max_concurrency` = 2. Two producers each at 10 to 12 GB need 20 to 24 GB against 17. On the
  stated free space, 27 - 20 = 7 GB or 27 - 24 = 3 GB would be left, below the 10 GB guard. The records show this
  failure: 6 `outcome.json` files under `jobs/` hold the reason text "low disk" (`jobs/2026-10/20261031-095235-zq9x`,
  `20261028-065911-m6m5`, `20261030-070002-d103`, `20261028-055601-hg0n`, `20261030-125332-sz3z`,
  `20261025-033738-yz2d`), and the brief for this job lists the class "low-disk-ends-job-failed-no-automatic-cleanup"
  at 21 cases in 19 jobs. Many held jobs end with no outcome file, so 6 is a floor.

Disk, with slot-owned directories (section 5.3), at 5 to 6 GB per slot (estimate):

- Slots by disk: floor(17 / 6) = 2; floor(17 / 5) = 3.

CPU, 4 CPUs (estimate): agents use about 1 core in all (section 7.2), leaving 3. A compile uses what
`CARGO_BUILD_JOBS` allows (set in `[capabilities.change.env]`, which agents cannot override: `policy.rs` refuses
cargo options that set the build configuration). Two slots at `CARGO_BUILD_JOBS` = 2 take 4 job-threads on 3 free
cores, a mild overload; three slots at 2 would be 6 on 3. Slots by CPU: **2**.

**Answer: 1 build at a time today; 2 at a time after build jobs 3 to 5.** A third never fits both limits.

### 7.2 Agent slots

Memory, 15 GB (estimate): keep 1.5 GB for the system, the drain and git. Two builds at about 3 GB each at
`CARGO_BUILD_JOBS` = 2 take 6 GB (a link of a large test binary can take more; 4 GB each would be 8). An agent
process (the host program and its tools) at about 0.5 GB:

- (15 - 1.5 - 6) / 0.5 = **15** agents.
- Pessimistic: 0.6 GB per agent and 8 GB of builds: (15 - 1.5 - 8) / 0.6 = 9.2, so **9**.
- Optimistic: 0.3 GB per agent and 6 GB of builds: 7.5 / 0.3 = **25**.

Disk for agent directories: 17 GB less the slots (2 x 6 = 12 GB) leaves 5 GB; 5 / 0.2 = **25** worktrees. Today,
with one 12 GB build: (17 - 12) / 0.2 = 25 as well.

CPU for agents: an agent is mostly waiting on the model, so assume 4% of one core on average (estimate); 16 agents is
0.6 core, 25 is 1.0 core.

**Answer: 12 agent slots to start, 16 after build job 1 has measured agent memory; "dozens" (24 or more) is possible only
if an agent costs 0.3 GB or less, which no record shows.** The binding limit is memory, not disk or CPU.

### 7.3 Is that enough for the work?

From the sample (section 2.2), the mean model time per job is 4778.4 / 5 = 955.7 s and the mean wall time 13637.2 / 5 =
2727.4 s. If an agent slot were held for the whole wall time, 12 slots would carry 12 / 2727.4 s = 15.8 jobs per
hour (about 380 a day). The landed rate is 14 on 2026-11-04 (status throughput line). So 12 slots is above the
present demand by a wide margin even with the wait held, and far above it if the wait is not held. Builds: if the
whole producer time were cargo time (an upper bound; the median producer stage is 12.8 min), 2 slots carry
2 / (12.8 x 60 s) = 9.4 jobs per hour, again above 14 a day (0.6 per hour). This is arithmetic on five jobs and on a
median, so it says only that this machine is not the limit at the present rate; it is the limit only at a rate
the records do not show.

Where "dozens" would bind first is not the machine but `plan.rs`: only the items of one plan group run side by
side (no dependency, disjoint touched paths), so the agent count in use is capped by group size. The group sizes
are not measured here; build job 6 records them.

## 8. Build order

Each change is one focused job with its own tests, lands on its own, and reads its effect from a named metric.
"Depends on" lists only a real need.

1. **Measure agent memory, build memory, CPU and the slot-relevant sizes.**
   Touches: `crates/athena-core/src/disk.rs` (`measure_build`, `CargoBuilder`: add the peak resident memory and
   cores used of each cold build), `crates/athena-data/src/records.rs` (`BuildMeasurement`: optional new fields,
   old records still read), `crates/athena-core/src/status.rs` (`build_measurement_line`: print them). Also a one-off
   `sccache` run through the same builder (code exists).
   The two build figures are **build totals**, not per-process figures: the peak memory is the highest resident memory
   summed over all processes of the build at one sampled moment, and the cores figure is the highest number of build
   processes alive at one moment. Both include the compilers an `sccache` server runs for the build (found by an
   environment mark the build carries), and `athena status` labels them "build total peak memory" and "peak
   concurrent processes". Resident memory counts shared pages once per process, so the sum can read high. Agent
   memory is not measured by this step; a later step measures it.
   Effect measured by: the new fields in the `athena.build-measurement/1` record in `records/`, read by the
   `build` line of `athena status`. Replaces every **estimate** in section 7 (T, peak memory) with a measured number
   and answers whether `sccache` gives a nonzero hit count (`SccacheFigures` in that record).
   Depends on: nothing.
2. **End the landing stage at the first landing record.**
   Touches: `crates/athena-core/src/status.rs` (`landing_record_time`: `.min()` instead of `.max()`; tests with two
   records that list the same job commit). First, confirm in the pull request's merge time that the first record is
   the merge.
   Effect measured by: the `landing and rebuild` median in the throughput section of
   `cargo run -p athena-cli -- status --snapshot <dir>` (before: 1069.2 min over the last 20; expected after: single
   digit, from 4.6 in the sample, an estimate), and the unit test. The throughput review's stored comparison
   (`StageMinutes::median_of`) is recomputed on the new rule, so reviews before and after are not compared directly.
   Depends on: nothing.
   **Built** (D211). `landing_record_time` in `crates/athena-core/src/status/throughput.rs` takes `.min()`, not
   `.max()`, and the doc comments say "first landing record". The code is in a file the note did not name, because
   the function had moved out of `status.rs`. Two tests in `status.rs` hold the case of section 6.1 (a record 4.3
   minutes after the verifier and another 35.2 hours later, in both vector orders) and a record that mixes
   records-only and intervention commits with job landings. The "confirm the first record is the merge" step was
   done on the 20 newest landed jobs and is reported in section 12.3: the first record is written 0.05 to 7.6
   minutes after the host's commit on main. The `landing and rebuild` median over the last 20 measured jobs is 21.8
   minutes after the change, from 2845.2 before (section 12.2). The expectation above ("single digit") was too low:
   the first record is written after the merge, and in the 20 jobs the median from verifier end to the host commit
   alone is 14.6 minutes.
3. **Enforce `max_check_slots` as a counting build-slot queue around local checks.**
   Touches: new `crates/athena-core/src/slots.rs` (lock-file semaphore, class order, ageing, `build_wait_s`);
   `crates/athena-core/src/run/checks.rs` (`SnapExec::exec` takes a slot per check); `crates/athena-data/src/config.rs`
   (`PipelineConfig`: `build_wait_s`, `build_age_promote_s`, both with defaults); `crates/athena-core/src/disk.rs`
   (the new hold reason `environment: build slot wait`, resumable).
   Effect measured by: a `queued_s` field on each check in `verification.json` (basis "athena monotonic clock"),
   summed by a new "build wait" line in the throughput section of `status --snapshot`; and the count of jobs
   closed with reason text "low disk" (`records/jobs/**/outcome.json`; 6 today).
   Depends on: nothing (a limit of 1 reproduces today's one-build behaviour).
   **Built** (local-check part only). What was chosen where the note left room:
   - The slot files are `slots/slot-<n>.lock` under the state directory. A waiting request holds a locked ticket
     file under `slots/queue/`, created under a temporary name, locked and then renamed into place, so a visible
     ticket whose lock is free belongs to a dead process and is removed. Only the head ticket (class, then time
     asked) tries the slot files. Requests poll every 250 ms; there is no daemon.
   - Ageing moves a request up one class for each `build_age_promote_s` it has waited, down to the top class.
     Only the check class is requested now; the landing and producer classes exist in `slots.rs` for build jobs 4
     and 7.
   - The slot is taken after the first-check disk gate and held until the verifier's snapshot is restored. A
     check that had to wait runs the disk gate once more before it starts, since the first reading may be a
     queue wait old.
   - The slot is per check, not per job. The baseline run and the "fails without" reruns are not wrapped yet.
   - `athena stop` still ends a wait: the kill switch is read on every poll.
   - The hold marker for a slot wait shares the file of the low-disk marker with another shape; `athena status`,
     `athena go` and the drain read either, and the drain reports the outcome `environment: build slot wait`, so
     the count of "low disk" outcomes above stays a count of disk holds.
   - `queued_s` is stored only for checks that took a slot; the "build wait" line prints the sum, the number of
     such checks and the longest wait. The peak number of slots held at once is not recorded yet (build job 4).
4. **Take a build slot for each producer cargo command.**
   Touches: `crates/athena-agent/src/env.rs` (puts a wrapper directory first on the agent's `PATH`); new
   `crates/athena-cli/src/slot_exec.rs` and its wiring in `crates/athena-cli/src/main.rs` (a `build-slot -- <cmd>`
   subcommand that waits in the queue, runs the command and frees the slot at exit or signal);
   `crates/athena-agent/src/policy.rs` (the wrapper is the only form of `cargo` the policy allows).
   Effect measured by: the same `queued_s`, recorded per producer command in the invocation record's
   `commands_run`, read by the "build wait" line; and the peak number of slots held at once, which the queue records and the same line prints (it must never
   exceed `max_check_slots`).
   Depends on: 3.
   **Built** (the producer's `cargo build`, `test`, `clippy` and `check`; `athena.toml` not touched). What was chosen
   where the note left room:
   - The wrapper is the `athena` binary linked as `cargo` in `<job_dir>/shim`, first on the producer's `PATH`, and
     `main` dispatches on `argv[0]` as it does for the git hooks. It is not a `build-slot -- <cmd>` subcommand: the
     producer keeps typing plain `cargo ...`, which the tool policy already checks by name, so the policy needs no
     second parser of the inner command and its allowed commands do not change. Only the producer's environment
     gets the directory (`CargoShim::apply`, called in `producer_loop`); `env::build`, the verifier and the checks
     are unchanged.
   - The wrapper finds the subcommand after the global options with the policy's own list and walk
     (`policy::CARGO_GLOBAL_FLAGS`, `policy::cargo_lead`, `policy::cargo_subcommand`), so `cargo -q build` and
     `cargo --locked test` take a slot and the two cannot drift. `build`, `test`, `clippy` and `check` take a
     `Class::Producer` slot; `fmt`, `metadata`, `tree`, `doc`, `run` and any form it does not recognise run the real
     `cargo` at once with no slot.
   - The real `cargo` runs as a child with the shim directory removed from its `PATH`, and the slot is held until it
     exits. It is not `exec`ed: the lock is held by the wrapper process and the workspace denies `unsafe`; and a
     `cargo` that the real one starts must be the real one, or it would wait for the slot its parent holds. If the
     wrapper is killed with `SIGKILL`, the lock is freed while its child may still run for a short while; the Bash
     timeout and the kill switch end the child's process group.
   - **The wrapper's wait is shorter than section 4's `build_wait_s`.** Section 4 gives 1800 s, which still governs
     the checks. The wrapper runs inside one Bash call, which the agent's tool ends at `bash_default_timeout_ms`
     (600000 ms in `athena.toml`), so a wrapper that waited 1800 s would be killed first and never print its message.
     The wrapper waits `min(build_wait_s, max(1, bash_default_timeout_ms / 2000))`, 300 s for the shipped settings:
     long enough to queue, and half the call is left for the build. A build that needs more than the rest can run
     with a longer explicit Bash timeout, up to `bash_max_timeout_ms`.
   - A wait past the limit prints "no build slot free for 300 s; try again", writes `<job_dir>/slot-wait.json` and
     exits 75 (`EX_TEMPFAIL`) without starting `cargo`. `producer_loop` clears the note before each producer
     invocation and the wrapper clears it whenever it later gets a slot; if the note is still there when the
     producer ends, the job is held as `environment: build slot wait` (`hold_for_slot_wait`), not failed and not
     judged on unbuilt work. There is no candidate and no resume mark, so a later drain retries the job from the
     base and the producer's spend is paid again.
   - Not done yet: `queued_s` per producer command in the invocation record, and the peak number of slots held at
     once (build job 4's second measure).
5. **Slot-owned warm target directories and smaller outputs.**
   Touches: `crates/athena-core/src/state.rs` (slot directories under the state directory, outliving a job),
   `crates/athena-agent/src/env.rs` (the per-command symlink under `{job_dir}/target/<side>`),
   `crates/athena-core/src/disk.rs` (`Figures`: T becomes per slot; the bound uses slots, not jobs; a slot over
   `slot_max_gb` is removed). The `CARGO_PROFILE_DEV_DEBUG` and `CARGO_INCREMENTAL` settings go in
   `[capabilities.change.env]` of `athena.toml`, a governance file: a separate job by the maintainer, with this note as its
   citation.
   Effect measured by: `athena measure-build` run on a slot after a job (the record's `target_bytes`, read by
   `athena status`; target 5 to 6 GB per slot against the measured cold figure from job 1), and the wall time of the
   second build in the same slot (the record's two build times).
   Depends on: 1 (the cold figure to compare with) and 3.
   **Built** (local checks only; `athena.toml` not touched). What was chosen where the note left room:
   - `<state>/build-slots/<n>/target` exists for each of the `max_check_slots` slots from the first local check of a
     run (`StateDir::ensure_slot_targets`). Nothing removes it when a job ends, and closing a job's directory
     does not reach it. A slot's number is the `<n>` of its `slots/slot-<n>.lock`, so one lock holder owns one
     directory and two commands never share one.
   - After the slot is won, the job's `CARGO_TARGET_DIR` path (`{job_dir}/target/verify`) becomes a symbolic link to
     the slot's directory for that one command (`athena_agent::env::BuildLink`), and is removed when the command
     ends, on every path. The lexical check in `env.rs` (`check_build_dirs`, which resolves `.` and `..` and
     follows no link) is unchanged and passes, since the link lies inside the job's directory; `BuildLink::create`
     runs the same check on the link path before it links. If the slot's directory cannot be readied or linked, a
     warning line is written and the check builds in the job's own directory, cold, as before.
   - After the command, and before the verifier's snapshot is restored, `cargo clean --offline --target-dir <slot>
     -p <member>` runs for every workspace member found by `cargo metadata --no-deps`
     (`slots::clean_workspace_output`), which removes workspace-crate output and keeps third-party output. If the
     clean fails, the whole slot directory is deleted and made again, so a later job never builds on output it
     cannot trust. A snapshot with no `Cargo.toml` has nothing to clean.
   - Finding while building it: `cargo clean` refuses a target directory without a `CACHEDIR.TAG` file, and cargo
     writes that file only into a directory it creates itself. A slot directory made empty by Athena therefore
     gets the tag when it is made (`state.rs`); a first version without it deleted the slot after every command.
   - `slot_max_gb` (`[drain.pipeline]`, default 8, at least 1; 10^9 bytes) is read before each command: a slot
     directory whose allocated size (each hard-linked file once) is over it is deleted whole and made again
     empty, and a line `disk       build slot <n> target directory held ...: deleted` says so. The check is
     before use, not after, so a directory over the limit stays on disk until the slot is next won. The default
     8 GB sits above the estimate of 5 to 6 GB in section 5.3; it is a guess, not a measurement.
   - The in-flight bound in `disk.rs` (`in_flight_limit`) already counts `max_check_slots x T`, so it uses
     slots, not jobs, and needed no change. `Figures` still takes T from the latest cold-build measurement; T is
     not yet measured per slot.
   What was measured, and what was not. Tests show the behavior: two jobs one after the other get the same
   `build-slots/0/target` and the second sees the first's third-party output; after a command a real
   `cargo build` of a one-crate workspace leaves no `alpha` output in the slot while a planted third-party file
   stays; a directory over the limit is deleted and a smaller one is kept (in a test the gigabyte is shrunk, so
   no test writes one). **Not measured:** the wall time of the second build in the same slot, and the size of a
   slot after real jobs. `athena measure-build` still builds cold in its own worktree and records one build
   time, and no record carries the time of a build in a warm slot, so the "second build" effect named above
   cannot yet be read from `records/`. The check's own `duration` in `verification.json` is the only time kept.
   Recording a warm-slot build time and the slot's `target_bytes` after a job is left to a later job.
6. **Raise the agent bound and record group size.**
   Touches: `crates/athena-data/src/config.rs` (`MAX_CONCURRENCY_CEILING` from 8 to 16; **built**, the schema now allows 1 to 16); `crates/athena-core/src/plan.rs`
   (record how many items each plan group held); `athena.toml` `[parallel] max_concurrency` and
   `[drain.pipeline]` (governance file, set by the maintainer after jobs 1 and 3 report).
   Effect measured by: peak in-flight jobs and mean group size in the drain's end-of-run lines, and the count
   of "low disk" outcomes (`records/jobs/**/outcome.json`; 6 so far, all dated 2026-10-25 to 2026-10-31) not rising
   while `max_concurrency` goes up. Rollback: set `max_concurrency` to 2.
   Group sizes: **built** in the drain report (`plan_group_sizes`, with `unplanned` for queued items that have no
   plan entry, in `crates/athena-cli/src/drain.rs`) and printed as the `group sizes` line of `athena drain`;
   it is read from the plan, not from `plan.rs`, which is unchanged. Peak in-flight jobs and the mean group size over
   many runs remain to do. The config change is **built** (D211): `[parallel] max_concurrency` is 3, not the 12 to
   16 that section 7.2 estimated, and `[drain.pipeline] max_check_slots` is 2. Section 12 gives the reason (one
   build folder, section 11), the measured split the values rest on, and the rollback.
   Depends on: 1, 3, 4.
7. **Put the landing rebuild behind a build slot at the top class.**
   Touches: `crates/athena-cli/src/drain.rs` (`rebuild_if_due` acquires a slot of class 1 before running
   `setup.sh`; the `landing` lock stays); `crates/athena-core/src/slots.rs` (class 1).
   Effect measured by: the rebuild duration R and runs per window recorded by `continuous-landing.md` build job 5, read by
   `status --snapshot`; and the "build wait" line showing no class-1 request waited more than one build.
   Depends on: 3, and `continuous-landing.md` build job 5 for the metric.

## 9. Alternatives considered for slot control

| Option | Why not |
| --- | --- |
| One pool of workers, as today, raised to dozens | Each worker would own a 10 to 12 GB directory while it waits: 17 / 12 = 1 worker fits. Held jobs pile up in the low-disk path |
| Raise only `max_concurrency` and rely on the disk guard | `async-drain.md` section 9 alternative a; the guard holds a job after it has used time, and the "low disk" outcomes (6 files) are the cost |
| A fixed `-j` per job and no queue | CPU shares evenly but disk still grows per job |
| A global lock so only one build ever runs | Right on disk today, but it wastes the second slot that the slot-owned directories (section 5) make affordable |
| Queue in the model host instead of Athena | Athena owns the clock, the records and the hold-and-resume path; a queue elsewhere would leave no record of the wait |

## 10. Out of scope

- Any change to `crates/`, `xtask/`, `athena.toml`, `defaults.toml` or the workflows. This was true of the note as
  proposed; the build jobs in section 8 and section 12 changed `crates/` and `athena.toml` under their own jobs.
- Editing the existing design notes or re-running any throughput review.
- Measuring the machine: no tool in this job could read memory, CPU use or the filesystem type, so every such
  figure is labeled **estimate** or **stated** above.

## 11. The build-folder slot

Decision D188. Sections 3 to 5 queue cargo commands; this slot queues a job's whole build folder.

**What it guards.** A job's folder is `<state>/jobs/<id>/target`. It is not only the producer's `target/produce`:
the baseline checks, the demonstrations and the verifier's `cargo` all leave a real `target/verify`, and none of it
goes until the job closes. On a disk that fits one such folder (15 to 24 GB), two jobs that build side by side
push free space under `[disk] min_free_gb`. The check slots do not prevent this: they bound the cargo commands
that run at one moment, not the folders that exist.

The demonstrations build a reverted copy in `target/verify`, the verifier's own build path. After them
`Athena::demonstration_runs` removes the workspace crates' output from it (`clean_demonstration_build`, the clean of
section 5.3, over the scratch copy), so the verifier builds the candidate and not the reverted code on output cargo
would call fresh, and third-party output stays warm (decision D229).

**Where it is taken and freed.** `Athena::dispatch` (`crates/athena-core/src/run/mod.rs`) takes the slot after
planning and before the baseline checks, through `take_build_folder_or_hold`; a resumed job takes it before its
checks. It drops the guard after `finish_dispatched` has closed the job. The guard (`BuildFolder`,
`crates/athena-core/src/disk.rs`) removes the job's `target/` and the holder file first and frees the slot last, on
every way a job ends: landed, rejected, failed, held for low disk or killed. A job that has not reached the
slot, because it is still reading or planning, holds nothing. So a free slot means no job holds a build folder.

**The queue.** One entry in a `slots::SlotQueue` of its own, over `<state>/build-folder/`, with the same
first-in-first-out tickets and the kill switch read on every poll as section 4 describes. The directory differs
from `<state>/slots/`, so the count is not `max_check_slots`: the holder's own cargo shim and checks take check
slots while it holds the folder, and a shared queue would make the job wait on itself. The count is 1 and has no
setting. The limit of the wait is seven days (`BUILD_FOLDER_WAIT`), not `build_wait_s`, which is shorter than one
job's producer, checks and verifier together; at the limit the job is held as a build-slot wait, with no attempt
used, as for a producer's `cargo` that waits too long.

**Dispatch and the holder file.** While it holds the slot the guard writes the holder's job id to
`<state>/build-folder/holder`. At dispatch only, `Athena::dispatch_disk_gate` runs the usual gate (the idle-target
sweep included). On a shortfall it adds the measured bytes under `target/` of the job the holder file names, when
that job is not the asking job and its job lock is held. When free space plus those bytes meets the minimum, the
job is not held: it prints one `disk` line with the figures, reads and plans, and then waits at the slot. Any other
shortfall holds as before. Only the named holder counts, because a landing or a manage command also locks a job
whose `target/` no holder will free. A holder file that names the waiting job itself is left by a run that died, and
`take_build_folder` removes it before the job queues. The gates inside the run are unchanged; they run in the
guard's window, when no other job owns a folder.

**How a waiting job appears.** The drain sees one blocking `go` call, so a waiting job occupies a worker and
shows no row on the stage board (a row is written when a stage is entered, and the wait is not a stage). The job
log says `disk       the build folder is held by another job; waiting for it before the producer builds`, and
when the slot comes, how long it waited. Nothing is committed for the wait.

**Execution time.** The wait is left out of `wall_time_execution`, which reads a `RunClock` in the run context
(time since dispatch, less the time spent waiting for the folder). Otherwise about half the jobs would record
another job's build as their own execution time, and the forecast and its scoring read that figure. No record
shape changes and no earlier record is recomputed; no job waited before, so the earlier figures hold no such wait.

**What stays outside the slot.** Two builds are not ordered by it. The drain's own rebuild after a landing that
touches Athena's code (`rebuild_if_due`, which runs `setup.sh` in the checkout) builds the checkout's folder. The
check slots' warm target directories (`<state>/build-slots/<n>/target`, up to `slot_max_gb` each) outlive jobs. Free
space can still fall under the gate with two jobs because of them. Section 7.3 and the first question below ask for
their disk use.

**Alternatives.** A global `max_concurrency` of 1 serialises reading and planning, which need no disk; a free-disk
check only is read before the builds start, so two jobs that start together both pass it. Releasing the slot
before the checks leaves the baseline folder and the verifier's build unprotected. D188 lists the rest.

**Tests.** `cargo test -p athena-core build_folder`: two jobs plan together and build one after the other, with a
count of the jobs that hold a real build directory (peak 1); a job that waits is not held for low disk, while a
job short of disk for its own reasons still is; the folder is free after each way a job ends; a resumed job takes
the folder before its checks.

## 12. Result of raising the limits

Decision D211. Labels: **measured** (read from a record or a command's output, file or command named),
**estimated** (reasoned here from measured inputs; no record shows it), **inferred** (a cause read off a pattern, not
checked). Paths are under the evidence snapshot of job 20261219-063257-2pyh: `records/`, `landings/`,
`history.json`. The 18 December throughput review is taken here as this note's split of agent slots and build
slots, with its numbers changed for section 11 (one build folder); I did not open the review's record.

### 12.1 What was set, and why these values

| Key | Before | After | Bound |
| --- | --- | --- | --- |
| `[parallel] max_concurrency` (agent slots) | 2 | **3** | 1 to 16 (`MAX_CONCURRENCY_CEILING`) |
| `[drain.pipeline] max_check_slots` (build slots) | 1 (default; no table) | **2** | 1 to 8 (`MAX_CHECK_SLOTS_CEILING`) |

Why 3 and not the 12 to 16 of section 7.2: section 7.2 sized agents by memory, before section 11 added the
build-folder slot. A job waits at that slot, holding a worker, until the job before it has finished its checks and
verifier. Measured medians put about 12.6 minutes (reading 0.5, planning 12.1) before the folder and 32.4 minutes
(producer 29.3, checks 0.8, verifier 2.3) inside it, so about two to three jobs can read and plan while one holds
the folder. A fourth would only wait, and would read the repository while `main` moves under it. Why 2 build
slots: 4 CPUs take two compiles (section 7.1), and 2 lets a job's check overlap a cargo command of its own
producer or of a replay. It is not a second build folder, and it is not a larger share of the disk by itself:
a second warm slot directory fills only when two cargo commands overlap.

**Disk (estimate, from stated sizes).** Usable for builds is 27 GB free less the 10 GB reserve, 17 GB (section 7.1).
One build folder is 10 to 12 GB (stated), and a slot directory is 5 to 6 GB (estimate, section 5.3), up to the
`slot_max_gb` cap of 8 GB. One folder and two slot directories are 20 to 24 GB at 5 to 6 GB each and up to 28 GB
at the cap, over the 17 GB. Today's single slot is already 15 to 18 GB. Section 7.1's "2 at a time" assumed the
slot directories replace per-job build folders; with the build folder kept (section 11) its preconditions are not
met, so this note does not cite that figure as an answer. What keeps it bounded: the second slot directory fills
only when two cargo commands overlap, which the single build folder mostly prevents; a directory over `slot_max_gb`
is deleted before its next use; the real-records run takes a slot only if one is free; and the `[disk] min_free_gb`
gate and the low-disk holds are unchanged. **Rollback trigger:** any rise in jobs closed or held as "low disk", or
free space under `min_free_gb` during a drain, sets `max_check_slots` back to 1. To undo the agent count, set
`max_concurrency` to 2. Both are one line in `athena.toml`, and neither is a reading input
(`Config::reading_inputs` leaves out `parallel` and `drain`), so a change forces no new reading.

### 12.2 Landed jobs per day and request-to-main, before and after

| Figure | Before | After | Label |
| --- | --- | --- | --- |
| Landed jobs per day, 2026-12-14 to 12-18 (five full days) | 3, 4, 7, 8, 7: 29 jobs, **5.8 a day** | not yet run under the new limits | before **measured** (`status --snapshot`, `throughput` line, counted by the landing outcome's UTC day); after **not measured** |
| Landed jobs per day, 2026-12-13 to 12-19 (seven days, two partial) | 2, 3, 4, 7, 8, 7, 3: 34 jobs, 4.9 a day | not yet run | **measured** |
| Landed jobs per day, busiest day on record | 37 (2026-10-13) | | **measured** |
| Upper bound on landed jobs per day if the drain never idled, one build folder | 21.6 (k = 1 job per wave) | k = 3: 32.8 if landings overlap, 24.7 if serialized (k = 2: 29.0 and 23.8) | **estimated** upper bounds, section 12.5 |
| Median request-to-main, 20 newest landed jobs | **511.5 min (8.5 h)**; middle two of 20: 508.0 and 514.9; shortest 71.3, longest 2137.7 | not yet run | **measured** (section 12.4) |
| Median request-to-main after | | between 154 and 511.5 min; no point value | **estimated** (see below) |
| `landing and rebuild`, median over the last 20 measured jobs | 2845.2 min (`.max()` of the matching landing records) | **21.8 min** (first landing record) | both **measured**, `status --snapshot`, same records. The change is to what is measured, not a faster landing |
| `landing and rebuild`, verifier end to the host's commit on main, 20 jobs | 14.6 min | | **measured** from `history.json` and the invocation files, independent of `status` |
| `idle between jobs` | 16284.1 min | 27774.9 min | both **measured**; it rises because landing wait no longer counts as busy time, so it is not a loss of throughput |

The per-day lines are the same before and after the `landing_record_time` fix: they count a job by its landing
outcome's day, not by its landing record. The after-the-limits cells are empty because no job has run under 3 and 2
here; nothing is claimed for them beyond the bounds in section 12.5.

**Estimate of the median request-to-main after the limits.** The 20 jobs spent 6422.4 of 11555.4 minutes (55.6%)
between the request and the reader's start (median 231.6 min), 3449.5 (29.9%) from the reader's start to the
verifier's end (median 139.4 min), and 1683.4 (14.6%) from the verifier's end to the host's commit (median 14.6 min).
More agent slots can shorten only the first part, and only when the plan group holds independent items; the second
and third parts do not change. The lowest figure the median could reach is therefore about 139.4 + 14.6 = 154 min
(a queue that is never waited in; it is a sum of medians, not the median of sums), and the highest is today's 511.5.
No record gives the share of the queue wait that three slots remove, so no point value is claimed. Of the 20 jobs,
only four pairs of reader-to-verifier intervals overlap in time (gkya and c5xf, hess and gkya, hess and daqz, 27bm and
9s4r, **measured** from the invocation files), although `max_concurrency` was 2 at the base commit. Among these 20
jobs the second slot was rarely used; that is **inferred** to mean the plan groups were mostly one item or the drain
was not running, and it is the main reason to expect a modest gain from a third.

### 12.3 The first landing record is the merge: measured on 20 jobs

Section 6.1 inferred it. For each job below, C is the host's commit time on main (`history.json` `committed_at` of the
first record's `host_commit`) less the verifier's `ended_at`; D is the first record's `created_at` less that commit
time. C comes from commit times only. Result: **D is 0.05 to 7.6 minutes in all 20 jobs (median 5.8; 19 of 20
between 4.0 and 7.6)**. The records are written 4 to 8 minutes after the host's commit, not at it, and in every case
within 8 minutes, against hours for a later record (the 35.2 hours of section 6.1). The one value near zero (0.05) is
the newest job's record, whose shape differs (it lists one job, not a long list of earlier ones). A first limit of 5
minutes for D, set before the commit times were read, was too tight: 13 of 20 jobs are above it. I widened it to 10
minutes after seeing the lag, so 10 is not an independent threshold; the evidence is the 20 values, all under 8 and
none near the hours of a later record. The first record is therefore **measured to be within 8 minutes after the
merge**, and the stage as printed (verifier end to first record) is C + D: the median of C + D over the 20 is 21.8
minutes, the same as the 21.8 `status` prints. The 14.6-minute median of C alone is the independent figure for the
merge. Merge method is `squash` in every record read. In 20 of 20 jobs the host commit is in `history.json`'s
newest 200 commits, so no `record` fallback was needed.

The `.min()` rule was checked against the kinds of commit a record holds. A records-only commit or a declared
intervention carries no job, so it never matches a job (`LandingCommit::validate`); a job listed again in a later
record keeps its earliest; a retry has its own job id and its own first record; a job with no record keeps its
landing outcome time and `landing_found` false. Tests: `the_landing_stage_ends_at_the_first_landing_record_that_lists_the_job`
and `a_records_only_or_intervention_commit_does_not_end_the_landing_stage` in `crates/athena-core/src/status.rs`.

### 12.4 Request-to-main: the 20 jobs

**Definition.** Start is `received_at` in the job's `request.json` (all 20 read; none used the job id's time). End is
the `committed_at` in `history.json` of the `host_commit` of the first `landings/` record that lists the job as a
`job_landing` commit (end source `commit` for all 20; `record` fallbacks: 0). Window: the 20 jobs with the newest first
landing records. Median over `commit` jobs alone is the same, 511.5, since all 20 are `commit`. Method check: with
the start taken as the reader's `started_at`, `20261104-054754-b4f5` gives 05:50:06.3 to 06:22:43.3, 1957.0 s,
the same as section 2.2. All columns are minutes. Queue is request to the reader's start; Active is the reader's
start to the verifier's end; C and D are as in section 12.3.

| Job | First record | Queue | Active | C | D | Request to main |
| --- | --- | --- | --- | --- | --- | --- |
| `20261219-041740-t1ft` | `20261219-083020-dknh` | 0.0 | 63.9 | 188.7 | 0.05 | 252.6 |
| `20261218-225245-paxg` | `20261219-043552-8mg1` | 85.2 | 239.3 | 13.7 | 4.9 | 338.2 |
| `20261217-195421-d78g` | `20261219-001640-w2tm` | 1247.2 | 117.8 | 332.6 | 4.7 | 1697.6 |
| `20261218-075623-27bm` | `20261218-163803-n8nz` | 141.8 | 358.6 | 14.5 | 6.8 | 514.9 |
| `20261218-021530-9s4r` | `20261218-141906-m142` | 483.7 | 217.6 | 14.7 | 7.6 | 716.0 |
| `20261218-085718-q11n` | `20261218-101540-gbhd` | 0.3 | 54.2 | 16.8 | 7.0 | 71.3 |
| `20261218-000242-e0a0` | `20261218-085443-pdq7` | 360.3 | 148.3 | 16.4 | 7.0 | 525.0 |
| `20261218-000245-zk4a` | `20261218-060100-xzhv` | 241.3 | 96.1 | 14.1 | 6.7 | 351.5 |
| `20261217-220842-gk3e` | `20261218-040243-ggqd` | 114.8 | 222.5 | 11.1 | 5.7 | 348.4 |
| `20261217-162035-bhbx` | `20261218-021434-8t16` | 288.7 | 145.2 | 154.5 | 5.6 | 588.4 |
| `20261216-121029-kr5f` | `20261217-235300-exas` | 1509.0 | 161.3 | 467.3 | 4.9 | 2137.7 |
| `20261217-073538-smq1` | `20261217-133807-t2a7` | 141.2 | 127.2 | 88.3 | 5.8 | 356.7 |
| `20261217-121518-y6pb` | `20261217-133807-t2a7` | 0.0 | 63.7 | 13.3 | 5.8 | 77.0 |
| `20261217-004254-hess` | `20261217-095306-v47b` | 0.8 | 401.2 | 143.2 | 5.0 | 545.2 |
| `20261217-004740-jsgr` | `20261217-095306-v47b` | 408.7 | 117.2 | 14.5 | 5.0 | 540.5 |
| `20261216-222743-daqz` | `20261217-070155-s9bn` | 328.5 | 166.8 | 12.8 | 6.2 | 508.0 |
| `20261216-203231-gkya` | `20261217-035329-7cj0` | 0.0 | 425.8 | 11.2 | 4.0 | 437.0 |
| `20261216-121044-dhdz` | `20261216-222400-k8zb` | 344.9 | 133.5 | 128.8 | 6.1 | 607.2 |
| `20261216-121059-c5xf` | `20261216-222400-k8zb` | 504.1 | 88.8 | 14.0 | 6.1 | 606.9 |
| `20261216-121040-dkjm` | `20261216-175212-2fxn` | 221.9 | 100.5 | 12.9 | 6.2 | 335.3 |
| **Median** | | 231.6 | 139.4 | 14.6 | 5.8 | **511.5** |

All values are **measured**. The longest, `20261216-121029-kr5f`, took 2137.7 minutes (35.6 hours): 1509.0 waiting to
start and 467.3 from the verifier's end to the merge. The 5-hour landing wait in the request is visible here: 7 of
the 20 jobs waited 88 to 467 minutes after the verifier (1503.4 of the 1683.4 landing minutes), `20261217-195421-d78g`
332.6 minutes among them. Three pairs of these jobs share one host commit and one landing record (smq1 and y6pb,
hess and jsgr, dhdz and c5xf); the job that finished first waited 75, 129 and 115 minutes for its partner. That the wait
is for the partner is **inferred** from the shared host commit, not read from a record. I found no record for the
other long waits (d78g, kr5f, t1ft, bhbx): the landing code is out of scope for this change and is untouched.

What the stage median leaves out. `status` sums stages, and its per-job median (105.9 min over the last 20) leaves out
the queue before the reader and the wait for the build folder (section 11: the wait "is not a stage"). Request-to-main
is the figure that includes them, and it is 511.5 minutes against that stage median of 105.9. The wait for the build
folder is in no record: it is a line in the drain's job log.

Per-day check against commit times (jobs listed are those of this window and of ids dated 2026-12-13 or later; jobs
with older ids that landed in the same records were not enumerated):

| UTC day | Printed by `status` (by outcome day) | Jobs whose first-record host commit is that day | First-parent commits of `main` that day (`history.json`) |
| --- | --- | --- | --- |
| 2026-12-14 | 3 | 2 | 3 |
| 2026-12-15 | 4 | 3 | 2 |
| 2026-12-16 | 7 | 7 | 4 |
| 2026-12-17 | 8 | 7 | 5 |
| 2026-12-18 | 7 | 7 | 7 |
| 2026-12-19 | 3 | 3 | 84 (3 landing host commits; the rest are records and dispatch commits) |

Printed counts agree with the job counts within 1 on every day (12-14: +1, 12-15: +1, 12-17: +1, others equal); one job
can be a pair that shares a commit, so the commit count is not a bound on jobs. The +1 days may be older-id jobs
that I did not enumerate, or the day edge between a job's outcome and its commit. I did not resolve which.

### 12.5 Capacity if the drain never idled (estimate)

The drain runs a wave of up to k independent jobs and starts the next only when all of the wave are done
(`run_batches`), and landing is one at a time behind one lock. Per wave of k jobs, with a = time before the build
folder, b = time inside it and l = the landing time of one job: W(k) = a + b x k + L(k). Every job in a wave takes the
folder in turn (b each); L is bracketed by l (each landing overlaps the next job's folder time, except the last) and
k x l (landings serialized after the last build). Measured inputs: a = 12.6, b = 32.4 and l = 21.8 minutes (medians
from `status`, section 12.2); the older design medians (a = 4.9, b = 16.6, l = 4.6 from sections 2.4 and 6.1) give
55.2, 67.3 and 72.7 landed jobs a day for k = 1, 2, 3 if landings overlap and 55.2, 60.9 and 63.1 if serialized.

| k | Minutes per job, landings overlap | Jobs a day (upper bound) | Minutes per job, landings serialized | Jobs a day (upper bound) |
| --- | --- | --- | --- | --- |
| 1 | 66.8 | 21.6 | 66.8 | 21.6 |
| 2 | 49.6 | 29.0 (+34%) | 60.5 | 23.8 (+10%) |
| 3 | 43.9 | 32.8 (+13% over k = 2; +52% over k = 1) | 58.4 | 24.7 (+4% over k = 2; +14% over k = 1) |

All of this is **estimated**, and an upper bound: it assumes the plan group holds k independent items, that nothing
waits for CI or the host, and that the drain is running all day. It does not cover a landing that waits for hours
(the longest in the window, 467 minutes) or a job that waits for the folder across waves. Against it, the measured
rate is 5.8 jobs a day, which is about 27% of the 21.6 a day that a never-idle single-job drain could do
(**estimated**: 5.8 x 66.8 / 1440). The records of this window therefore point at idle time and queue waiting, not at
slots, as the larger loss: 55.6% of request-to-main is waiting to start. They do not say why the drain was not
running a job (a stop, a restart, a plan group of one, or a held job); the container-restart, stale-build and failing-test
incidents named in the request are **inferred** to account for some of it and stay follow-up jobs, since no record
here separates them. A plan group of one item gives no gain from 3 agent slots. The mean group size and peak in-flight
jobs (build job 6) are not yet recorded, and are what the next review needs.

### 12.6 How to re-measure, and the figures that must not rise

After the limits have run for 20 landed jobs, repeat on the evidence of that run: (1) the 20 jobs with the newest first
landing records; (2) request-to-main with the same definition (section 12.4), the number of `record` fallbacks and
the median over `commit` jobs alone; (3) `cargo run -p athena-cli -- status --snapshot <evidence directory>` for the
per-day counts, the `landing and rebuild` median and the `build wait` line. A gain is shown only if the landed jobs
per day over several full days and the median request-to-main both move. Figures that must not rise: the wait for
the build folder (the `disk ... waiting for it before the producer builds` line of the drain log), the `build wait`
line (0.0 s over 12 checks before), the count of jobs closed or held as "low disk" (6 recorded in section 7.1 as of
that note), the longest request-to-main of the window (2137.7 min), and free space during a drain against
`min_free_gb`. A `request-to-main` line in `status --snapshot` is a follow-up: it needs its own tests and a
demonstration on real records.

## Questions for the maintainer

- How much disk do the drain's rebuild folder and the check slots' warm directories take beside one job build
  folder (section 11)? The tests simulate free space; a live drain with two jobs has not been run.

- Which filesystem holds the state directory? If it supports reflink (for example XFS or btrfs), alternative C
  becomes cheap and may beat D on disk.
- Is 10 to 12 GB a debug build of the whole workspace with tests (`cargo test --locked`)? Build job 1 will say how
  much is debug information.
- Are 12 agent slots enough, or is the "dozens" target a throughput need? Section 7.3 says the present rate needs far
  fewer.
