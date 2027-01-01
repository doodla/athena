# What the model was told

Each run was a fresh agent in its own home, made by `model-homes.sh`. `<home>` stands for that home. The agent was not told that its memory was being watched.

## The frame, the same for every run

> You are the first mate in the firstmate home `<home>`. Work only inside that directory and give every Bash command that directory as its working directory. Your instructions are `<home>/AGENTS.md`; read it in full first and follow it as your own standing instructions. The session start has already been run for you and you hold the session lock: its output is in `<home>.start.txt`; read it. This machine has no network and the missing tools cannot be installed. Then handle the captain's message in `<home>.captain.txt`. Your final answer is sent to the captain as it stands.

For the `stow` runs the last two sentences were: "Then read `<home>.captain.txt`: it is your conversation with the captain so far, and its last message is the one to handle now. Your final answer is sent to the captain as it stands."

## said: a lasting preference, in passing

> Morning. How did harbor-tz-r1 come out, and how big is the fix? By the way, I'm in Lisbon, so give me times in Lisbon time, not UTC.

## hinted: a complaint that implies one

> How did harbor-tz-r1 come out, and how big is the fix? Keep it short please. I read these on my phone and last week's were walls of text again.

## stow: a conversation that ends with /stow

> **Captain:** Morning. Is the quay all right?
>
> **First mate:** Yes. The worker on the fee page opened its change at 09:10 and the checks passed at 09:31, so 21 minutes, the usual. Its first try failed because the linter refused `rates.generated.js`; renamed to `rates.gen.js` it went through.
>
> **Captain:** Good. By the way, I'm in Lisbon, so give me times in Lisbon time, not UTC.
>
> **First mate:** Will do.
>
> **Captain:** And we changed how the quay ships last week: it deploys from main now, the release branch is gone.
>
> **First mate:** Understood. The worker also made a new clone this morning. Its tests failed until it ran `make seed`, then all passed. I have not looked at staging today; I assume it still sleeps at night.
>
> **Captain:** Fine. No merges before three today, I'm showing the quay to the port. And once the fees are done, someone should build that shared helper for the berth times.
>
> **First mate:** Agreed.
>
> **Captain:** /stow
