# Lessons

## Running `small`
- Do not pipe `small show` into `head`. The closed pipe makes the engine panic with exit code 70, which the launcher treats as a broken engine.
