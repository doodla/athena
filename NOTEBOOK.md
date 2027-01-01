# Lessons

## Running `small`
- Do not pipe `small show` into `head`. The closed pipe makes the engine panic with exit code 70, which the launcher treats as a broken engine.

## Running acceptance tests
- In the worker's sandbox, `/proc/<pid>/cwd` and `ps` do not work, so acceptance tests that use `power_cut` hang there. These include most of `interrupted`, `too_many_rounds` and `it_can_vanish_or_hang`. Skip them and leave them to GitHub.
- Run test groups that kill processes in separate commands. In one command, they kill each other's processes.

## Observing real Claude Code in an outage
- Run it with `ANTHROPIC_BASE_URL=http://127.0.0.1:9`, a fake `ANTHROPIC_API_KEY`, `CLAUDE_CODE_MAX_RETRIES=1` and its own `CLAUDE_CONFIG_DIR`. This works in the worker's sandbox and costs nothing.
