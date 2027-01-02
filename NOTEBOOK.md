# Lessons

## Starting on a leftover request
- A leftover request can already have been done by the job that wrote it down. Look at the latest commits on `small-core` before starting.

## When a job needs something only the owner can give
- If a job cannot go on without it, such as network access or a program that cannot be downloaded, reply `question` and name the choices. `stuck` counts as a failure and the same job is tried again.

## A second broken engine version soon after the first
- A job already begun on a broken engine version can still land and install a version with the same fault. Before suspecting the newer commit, compare the panic's place with the earlier failure and run `git blame` on that line.

## Checking claims before handing in
- A quote that matches its cited line does not make the claim true. Readers who opened the code around each quote found missing conditions in about three claims out of ten, so wait for that read before handing in.
- Claims about firstmate are often true only for Claude Code, or only while the captain is present. Check each one for the other tools and for the away case.
- Run that independent source check in the foreground. Ending a turn while background readers run forces the hand-in before they report.
- Have corrected claims read again by someone independent. Second and third readings still found false sentences, mostly in the new wording.
- Ask the reader to check the run script too. Some tests passed for a reason other than the one their sentence gave; for example, an empty commit counts as already landed.
- Before stating that a source "does not define" something, search the whole source, including script header comments. One study made such statements after reading only the cited lines, and all five were wrong.
- Check a run against the study's model and summaries too, not only its claims. One observation fitted claim c16 yet showed that step t7 of the model was wrong.
- Before handing in a study, run `cargo run -p checker -- <source> studies/*/`. It also rewrites `validation.json`.

## Planted-fault tests
- A planted-fault test counts only if its unchanged twin passes. In one case the twin failed for a missing program (tasks-axi), so the first "the test caught it" result meant nothing.

## Printing command output in the engine
- Print with `say!(...)?`, not `println!`. A panic while printing counts as a broken engine.

## Writing files in the worker's sandbox
- The Write tool cannot write to `$TMPDIR`, and a Bash command of about 30 KB with many quotes is refused as too long. Put long scripts in the repository's git-ignored `target/` directory with the Write tool.
- `/tmp` is private to each command, so a file left there is gone for the next one.

## Tools and scripts in the worker's sandbox
- The sandbox refuses the npm registry, github.com, api.github.com, kunchenguid.github.io and proxy.golang.org, so neither tasks-axi nor treehouse can be fetched or installed there.
- Firstmate's scripts and tests need the lab's `ps` stand-in on PATH.
  - Without it, the pull-request cases in the M3 study's `runs/scripts.sh` give empty results and `return-2` fails.
  - Firstmate's tests sometimes fail to load their helper library without it, and some of them still end with success. A success exit alone does not show they ran properly.

## Leftover git lock files
- An agent in the sandbox cannot see whether other processes still run, so it will not delete a leftover git lock file unless it is told that nothing is running.

## Subagents in the worker's sandbox
- Start them with `run_in_background: false`. Do not wait for them by polling their output files from Bash, which cannot see those files.
- A subagent's token total appears only in the notice of a background run, so measuring it needs one. The figure is the size of its last request, not a sum.
- To test the wording of a prompt, give subagents the old and the new wording in identical scratch repositories. This takes one or two minutes.
- A subagent (Agent tool, model `sonnet`) can play firstmate's main agent without network or sign-in. Three such runs plus the waiting turn used about $0.46.

## Checks on files in `.git`
- When Claude Code's sandbox starts, it puts empty files inside a clone's `.git` (seen with 2.1.358: `objects/info/alternates` and `config.worktree`). A command in the sandbox cannot remove `objects/info/alternates`.
- The scripted agents in the tests do not create these files, so a check on files in `.git` needs a test that has them, empty.

## GitHub check runs
- GitHub lists no check runs for the first seconds after a push, so an empty list is the normal first answer.
- The scripted `gh` in `engine/tests/loop.rs` lists no check on the first look at each commit and a completed one after that. It never shows a queued or running check, so passing `on_github_*` tests say nothing about those.

## Tests of the engine's own version
- The engine knows its version only from the directory it was started from. To test how it treats its own version, copy the built `small-engine` into `versions/<name>/` in the test's home.

## Tests that kill a run
- The scripted agent's own record (`wait_for_agent`) can appear before the engine has written the session to `calls/NN-<role>.json`. A test that kills the run and expects the session to be resumed must wait for the engine's record.

## File locks in unit tests
- A lock can stay held for a moment after it is dropped: a process another test is starting holds copies of all open files until it runs its program. A test that expects a lock to be free must retry for a while.

## Running tests in the worker's sandbox
- No test in `cargo test --workspace --locked` needs to be skipped. It takes about a minute and a half once built.
- In a fresh `target`, run `cargo build -p lab` first. `cargo test` does not build `libloopback.so`, so the lab's tmux test fails with "no libloopback.so".
- `/proc` shows process numbers of an outer namespace, so tests must not pass numbers from `/proc` or `ps` to `kill`. Use `World::processes`, or the engine's id in the `lock` file.
- Tests that need gitleaks skip themselves in the sandbox and are really run only on GitHub.

## Flaky `interrupted::` tests
- If an `interrupted::` test fails on a change that cannot affect it, run just that test in 6 to 8 parallel loops for about a minute. This has reproduced a failure that three full runs missed, and the job's story then showed the cause.

## Running real Claude Code in the worker's sandbox
Both ways below cost nothing.
- **Interactive, with firstmate's hooks:** run it against a local scripted model (see `lab/`). tmux works in the sandbox through the lab's wrapper (`lab/src/loopback.rs`). Running more than about six scenes at once gives false results on this machine.
- **Long lab runs:** first copy `lab` and `libloopback.so` out of `target/debug` (not to `/tmp`), because a rebuild during the run breaks it.
- **In an outage:** set `ANTHROPIC_BASE_URL=http://127.0.0.1:9`, a fake `ANTHROPIC_API_KEY`, `CLAUDE_CODE_MAX_RETRIES=1` and its own `CLAUDE_CONFIG_DIR`.
