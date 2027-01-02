# Lessons

## Leftover requests
- The job that wrote one down may have done it. Check the latest commits on `small-core` first.

## Needing something only the owner can give
- If a job cannot go on without it (network access, an undownloadable program), reply `question` and name the choices. `stuck` counts as a failure and is retried.

## A second broken engine version soon after the first
- A job begun on a broken version can still land the same fault. Before suspecting the newer commit, compare the panic's place with the earlier failure and `git blame` that line.

## Checking claims and runs before handing in
- A matching quote does not make a claim true. Have independent readers open the code around each quote and follow the callers.
- Before writing a claim, check it on every path, tool, setting and place it covers. False clauses have survived three rounds of readers this way.
  - Paths: streamed or not, background helper or not, other provider.
  - Firstmate: other AI tools (not only Claude Code), Pi, the captain-away case, single-forge limits.
  - Hermes, whose defaults differ by place: classic terminal, full-screen terminal, desktop app, chat with or without buttons, `-q`, `-z`, scheduled jobs.
- To list what a system sends to a model, search for every caller of its model functions at the start, before writing claims. Runs can miss senders that are not running in the lab: a gateway's request, sent after nearly every answer, went unnoticed until the third round of readers.
- Run the check in the foreground. Ending a turn with background readers forces the hand-in before they report.
- Have someone independent reread corrected claims, and ask one reader which important facts are missing.
- Stand-ins can change what a run shows:
  - They can hide what real hooks do. Check hook-dependent claims with real Claude Code and a scripted model (below).
  - With Hermes, give `snowballstemmer` a working stub, or it silently hides no tools and the tool list and instructions differ from a default user's.
  - Keep scripted Hermes scenes under 10 tool calls per process. Beyond that, its hidden review takes a scripted reply.
- Have a reader check run scripts as hard as claims. Seen: a moved clock changed a headline number; a stand-in's token count hid the default path; checks could not fail or passed for the wrong reason (an empty commit counts as already landed).
- Before saying a source "does not define" something, search all of it, including script header comments.
- Check a run against the study's model and summaries too. An observation can fit a claim yet show a model step is wrong.
- Before handing in a study, run `cargo run -p checker -- <source> studies/*/`. It also rewrites `validation.json`.

## Source histories and partial clones
- In a git copy fetched with `--filter=blob:limit`, `git log --follow`, `--stat` and `-S` die at the first missing file, even for an unrelated path.
- So source histories (`sources/<name>.git`) hold a one-line note, not the content, for each file of 2 MB or more.

## Planted-fault tests
- One counts only if its unchanged twin passes. A twin once failed for a missing program, so "the test caught it" meant nothing.

## Lab scripts
- `cd` to the throwaway directory first, and check a looked-up path is not empty before `git -C "$path"`. An empty path acts on the current directory and once made stray branches in the clone.

## Printing command output in the engine
- Use `say!(...)?`, not `println!`. A panic while printing counts as a broken engine.

## Worker's sandbox: files, network, tools
- The Write tool cannot write to `$TMPDIR`, and a roughly 30 KB Bash command with many quotes is refused. Write long scripts with Write into the repository's git-ignored `target/`.
- `/tmp` is private to each command.
- The npm registry, github.com, api.github.com, kunchenguid.github.io and proxy.golang.org are refused, so tasks-axi and treehouse cannot be installed.
- Firstmate's scripts and tests need the lab's `ps` stand-in on PATH. Without it, the M3 study's `runs/scripts.sh` gives empty pull-request results and `return-2` fails.
- Firstmate's tests may fail to load their helper library yet exit successfully, so a success exit proves nothing.
- A test script failing for an unrelated reason may stop before your check. Run that case by itself.
- To view pages, use the headless shell (`find /opt/pw-browsers -name "*headless*shell*"`) with Playwright from `/opt/node22`; full Chrome fails. Unfold every `<details>` first, and measure overflow against the intended width, not `innerWidth`, which grows with the page on a phone.

## Leftover git lock files
- A sandboxed agent cannot see other processes, so it will not delete a leftover lock unless told nothing is running.

## Subagents in the worker's sandbox
- Start them with `run_in_background: false`. Bash cannot see their output files, so do not poll.
- To test prompt wording, give subagents old and new wording in identical scratch repositories (one or two minutes).
- A `sonnet` subagent can play firstmate's main agent without network or sign-in (three runs plus the waiting turn: about $0.46). It does not settle what real hooks do.

## Checks on files in `.git`
- Claude Code's sandbox puts empty files in a clone's `.git` (seen with 2.1.358: `objects/info/alternates`, `config.worktree`). A sandboxed command cannot remove `objects/info/alternates`.
- Scripted test agents do not create them, so a check on `.git` files needs a test that has them, empty.

## Engine tests
- The scripted `gh` in `engine/tests/loop.rs` lists no check on the first look at each commit (normal just after a push) and a completed one after. Passing `on_github_*` tests say nothing about queued or running checks.
- The engine knows its version only from its start directory. Copy the built `small-engine` into `versions/<name>/` in the test's home.
- In tests that kill a run, `wait_for_agent` can return before the engine writes the session to `calls/NN-<role>.json`. To expect a resume, wait for that record.
- A dropped file lock can stay held briefly, because a process another test is starting holds copies of open files. Retry when expecting it free.

## Before handing in a Rust change
- Passing tests are not enough. Run what CI runs, in order:
  1. `cargo fmt --all --check`
  2. `cargo clippy --workspace --all-targets --locked -- -D warnings`
  3. `cargo test --workspace --locked`

## Running tests in the worker's sandbox
- No test in `cargo test --workspace --locked` needs skipping. It takes about 1.5 minutes once built.
- In a fresh `target`, run `cargo build -p lab` first: `cargo test` does not build `libloopback.so`, which the lab's tmux test needs.
- `/proc` shows outer-namespace process numbers, so never pass numbers from `/proc` or `ps` to `kill`. Use `World::processes`, or the engine's id in the `lock` file.
- Tests needing gitleaks skip themselves in the sandbox and really run only on GitHub.
- If an `interrupted::` test fails on a change that cannot affect it, run just that test in 6 to 8 parallel loops for about a minute. This has reproduced a failure three full runs missed.

## Running real Claude Code in the worker's sandbox
Both ways cost nothing.
- **Interactive, with firstmate's hooks:** run against a local scripted model (see `lab/`), about a minute per run. tmux works through the lab's wrapper (`lab/src/loopback.rs`). More than about six scenes at once gives false results.
- **In an outage:** set `ANTHROPIC_BASE_URL=http://127.0.0.1:9`, a fake `ANTHROPIC_API_KEY`, `CLAUDE_CODE_MAX_RETRIES=1` and its own `CLAUDE_CONFIG_DIR`.
- For long lab runs, first copy `lab` and `libloopback.so` out of `target/debug` (not to `/tmp`), because a rebuild breaks the run.
