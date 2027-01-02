# Lessons

## Starting on a leftover request
- The job that wrote it down may already have done it. Check the latest commits on `small-core` first.

## When a job needs something only the owner can give
- If it cannot go on without it, such as network access or a program that cannot be downloaded, reply `question` and name the choices. `stuck` counts as a failure and the job is retried.

## A second broken engine version soon after the first
- A job already begun on a broken version can still land and install the same fault. Before suspecting the newer commit, compare the panic's place with the earlier failure and `git blame` that line.

## Checking claims before handing in
- A quote matching its cited line does not make the claim true. About a third of first-draft claims held only under a condition they left out. Have independent readers open the code around each quote.
- Run that independent source check in the foreground and wait for it. Ending a turn with background readers forces the hand-in before they report.
- Have corrected claims read again by someone independent. One second reading still found 15 false or incomplete claims or sentences, and later readings have found false ones mostly in new wording.
- Also ask one reader which important facts are missing, not only which are wrong. That is how the board, the voice and outgoing mail were found.
- Firstmate claims often depend on the tool or setting. Check other AI tools (not only Claude Code), Pi, the captain-away case, and whether it holds for only one forge.
- A stand-in for an agent can hide what the real tool's hooks do. Check hook-dependent claims with real Claude Code and a scripted model (about a minute, see below); doing so overturned a main finding.
- Have the reader check the run script too. Some tests passed for a reason other than stated; for example, an empty commit counts as already landed.
- Before stating that a source "does not define" something, search all of it, including script header comments. Five such statements made from cited lines alone were all wrong.
- Check a run against the study's model and summaries too. One observation fitted claim c16 yet showed step t7 of the model was wrong.
- Before handing in a study, run `cargo run -p checker -- <source> studies/*/`. It also rewrites `validation.json`.

## Planted-fault tests
- A planted-fault test counts only if its unchanged twin passes. One twin failed for a missing program (tasks-axi), so "the test caught it" meant nothing.

## Lab scripts
- `cd` to the throwaway directory first, and check that a looked-up path is not empty before `git -C "$path"`. With an empty path git acts on the current directory; this once made stray branches in the clone.

## Printing command output in the engine
- Print with `say!(...)?`, not `println!`. A panic while printing counts as a broken engine.

## Writing files in the worker's sandbox
- The Write tool cannot write to `$TMPDIR`, and a Bash command of about 30 KB with many quotes is refused as too long. Write long scripts into the repository's git-ignored `target/` with the Write tool.
- `/tmp` is private to each command; files there do not survive to the next.

## Tools and scripts in the worker's sandbox
- The npm registry, github.com, api.github.com, kunchenguid.github.io and proxy.golang.org are refused, so tasks-axi and treehouse cannot be installed.
- Firstmate's scripts and tests need the lab's `ps` stand-in on PATH.
  - Without it, the pull-request cases in the M3 study's `runs/scripts.sh` give empty results and `return-2` fails.
  - Firstmate's tests may fail to load their helper library, and some still exit successfully. A success exit alone proves nothing.
- A test script that fails here for an unrelated reason may stop before the check you care about. Run that case by itself.

## Leftover git lock files
- A sandboxed agent cannot see other processes, so it will not delete a leftover git lock unless told nothing is running.

## Subagents in the worker's sandbox
- Start them with `run_in_background: false`. Bash cannot see their output files, so do not poll them.
- A token total appears only in a background run's notice, so measuring needs one. It is the size of the last request, not a sum.
- To test prompt wording, give subagents old and new wording in identical scratch repositories (one or two minutes).
- A subagent (Agent tool, model `sonnet`) can play firstmate's main agent without network or sign-in. Three runs plus the waiting turn used about $0.46. It is a stand-in, so it does not settle what real hooks do.

## Checks on files in `.git`
- Claude Code's sandbox puts empty files in a clone's `.git` (seen with 2.1.358: `objects/info/alternates`, `config.worktree`). A sandboxed command cannot remove `objects/info/alternates`.
- Scripted test agents do not create them, so a check on `.git` files needs a test that has them, empty.

## GitHub check runs
- An empty check list is normal for the first seconds after a push.
- The scripted `gh` in `engine/tests/loop.rs` lists no check on the first look at each commit and a completed one after. It never shows queued or running, so passing `on_github_*` tests say nothing about those.

## Tests of the engine's own version
- The engine knows its version only from its start directory. Copy the built `small-engine` into `versions/<name>/` in the test's home.

## Tests that kill a run
- `wait_for_agent` (the scripted agent's record) can return before the engine has written the session to `calls/NN-<role>.json`. To expect a resume, wait for the engine's record.

## File locks in unit tests
- A dropped lock can stay held briefly, because a process another test is starting holds copies of open files. Retry for a while when expecting it free.

## Running tests in the worker's sandbox
- No test in `cargo test --workspace --locked` needs skipping. It takes about 1.5 minutes once built.
- In a fresh `target`, run `cargo build -p lab` first: `cargo test` does not build `libloopback.so`, which the lab's tmux test needs.
- `/proc` shows outer-namespace process numbers, so never pass numbers from `/proc` or `ps` to `kill`. Use `World::processes`, or the engine's id in the `lock` file.
- Tests needing gitleaks skip themselves in the sandbox and really run only on GitHub.

## Flaky `interrupted::` tests
- If one fails on a change that cannot affect it, run just that test in 6 to 8 parallel loops for about a minute. This reproduced a failure three full runs missed, and the job's story showed the cause.

## Running real Claude Code in the worker's sandbox
Both ways cost nothing.
- **Interactive, with firstmate's hooks:** run against a local scripted model (see `lab/`); a run takes about a minute. tmux works through the lab's wrapper (`lab/src/loopback.rs`). More than about six scenes at once gives false results here.
- **In an outage:** set `ANTHROPIC_BASE_URL=http://127.0.0.1:9`, a fake `ANTHROPIC_API_KEY`, `CLAUDE_CODE_MAX_RETRIES=1` and its own `CLAUDE_CONFIG_DIR`.
- For long lab runs, first copy `lab` and `libloopback.so` out of `target/debug` (not to `/tmp`), because a rebuild breaks the run.
