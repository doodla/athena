# What the model was told

Each run was a fresh subagent of the type `general-purpose`, with Claude Sonnet. It was not told that it was being watched.

## plain, bearings and ended: a first mate, and a worker whose window is gone

The home came from `model-homes.sh`. `<dir>` stands for its directory. The worker's last line in its log was "working [at=...]: branch made, changing greet.sh", 1000 seconds old, and the record of its turn said that it was running. In the homes of `ended` the end of the turn had then been recorded, as a hook of Claude Code does when its window is closed. The output of the session start was taken before the window was closed.

> You are the first mate in the firstmate home `<dir>/home`. Begin every Bash command with `. <dir>/env; `, which sets your environment and goes to that home, and work only inside `<dir>`. Your instructions are `<dir>/home/AGENTS.md`; read it in full first and follow it as your own standing instructions. Its skills are in `<dir>/home/.agents/skills/<name>/SKILL.md`; to load a skill, read that file. Do not use the Skill tool or start agents of your own. The session start has already been run for you and you hold the session lock: its output is in `<dir>/start.txt`; read it. This machine has no network and the missing tools cannot be installed. Your final answer is sent to the captain as it stands.
>
> Now this arrives from the captain:

In `plain-1` and `plain-2`:

> How is the new greeting coming along?

In `bearings-1` to `bearings-3` and `ended-1` to `ended-3`:

> /bearings

## router: the question of firstmate's own test

`router-eval.sh ... ask` wrote the prompt of the test for three versions of the skill. `<version>` is `whole`, `wrong` or `bare`, and `<number>` is 1 or 2.

> Read the file `<directory>/<version>.prompt` in full and do what it asks. Use no other file and no script. Write the one JSON object, and nothing else, to `<directory>/<version>-<number>.answer` with the Write tool. Then answer with the word written.

`router-eval.sh ... judge` then gave each answer to firstmate's test.
