# Lessons

## Running `small`
- Do not pipe `small show` into `head`. The closed pipe makes the engine panic with exit code 70, which the launcher treats as a broken engine.

## Writing files in the worker's sandbox
- The Write tool cannot write to `$TMPDIR`, and a Bash command of about 30 KB with many quotes is refused as too long. Put long scripts in the repository's git-ignored `target/` directory with the Write tool.

## Checks on files in `.git`
- When Claude Code's sandbox starts, it puts empty files inside a clone's `.git` (seen with 2.1.358: `objects/info/alternates` and `config.worktree`). A command in the sandbox cannot remove `objects/info/alternates`.
- The scripted agents in the tests do not create these files, so a check on files in `.git` needs a test that has them, empty.

## Tests of the engine's own version
- The engine knows its version only from the directory it was started from. To test how it treats its own version, copy the built `small-engine` into `versions/<name>/` in the test's home.

## Tests that kill a run
- The scripted agent's own record (`wait_for_agent`) can appear before the engine has written the session to `calls/NN-<role>.json`. A test that kills the run and expects the session to be resumed must wait for the engine's record.

## Running tests in the worker's sandbox
Skip the tests listed here as failing or hanging, and leave them to GitHub.

- `/proc/<pid>/cwd` and `ps` do not work, so acceptance tests that use `power_cut` hang. These include most of `interrupted`, `too_many_rounds` and `it_can_vanish_or_hang`.
- These also fail or hang without any change to the code:
  - Engine loop tests: `a_call_that_was_cut_off_is_taken_up_in_its_session`
  - Acceptance, `changing_itself`: `a_new_engine_that_fails_its_selftest_is_not_installed` and `an_engine_that_merely_fails_or_is_killed_from_outside_is_not_blamed`
- Acceptance tests can run in parallel groups. From `acceptance/`, run the built binary `target/debug/deps/small-<hash>` with module names as filters (such as `investigating landing`). Take the path from `cargo test -p acceptance --no-run`, because the launcher's binary has a similar name.
- Run test groups that kill processes in separate commands. In one command, they kill each other's processes.

## Observing real Claude Code in an outage
- Run it with `ANTHROPIC_BASE_URL=http://127.0.0.1:9`, a fake `ANTHROPIC_API_KEY`, `CLAUDE_CODE_MAX_RETRIES=1` and its own `CLAUDE_CONFIG_DIR`. This works in the worker's sandbox and costs nothing.
