# Lessons

## Running `small`
- Do not pipe `small show` into `head`. The closed pipe makes the engine panic with exit code 70, which the launcher treats as a broken engine.

## Running acceptance tests
- In the worker's sandbox, `/proc/<pid>/cwd` and `ps` do not work, so acceptance tests that use `power_cut` hang there. These include most of `interrupted`, `too_many_rounds` and `it_can_vanish_or_hang`. Skip them and leave them to GitHub.
- Run test groups that kill processes in separate commands. In one command, they kill each other's processes.
