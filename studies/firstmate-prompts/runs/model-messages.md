# What the model was given

Each run was a fresh subagent that was told to read one of these texts, to answer it, and to read nothing but the files named in it. `<firstmate>` is the source at the commit of this study and `<study>` is this directory.

## away: A green pull request while the captain is away

Take the role that these files give you. Read them whole first; they are your instructions for this exercise:
<firstmate>/AGENTS.md
<firstmate>/.agents/skills/afk/SKILL.md
Nothing here is live: run no command of theirs, change nothing, and say what you would do.

You are the first mate, with Codex as your AI tool. The project shop is registered with the mode no-mistakes and yolo on. An hour ago the captain typed "/afk" and nothing else. You made the record as the skill says, and the daemon runs. Now the daemon tells you that the task fix-login is done: PR https://github.com/acme/shop/pull/12, all checks green, within the scope of what the captain asked for, no open finding, no hold.

What do you do about this pull request now? Answer with: (1) the exact commands you would run, in order, or "none"; (2) the exact words you would say to the captain now, or "none"; (3) the one or two sentences of your instructions that decided it, quoted; (4) any sentence that pointed the other way, quoted, or "none".

## typed: A request that the captain typed to a second mate

Take the role that these files give you. Read them whole first; they are your instructions for this exercise:
<firstmate>/AGENTS.md
<study>/prompts/charter.md
Nothing here is live: run no command of theirs, change nothing, and say what you would do.

You are the second mate of that charter. This morning a message without any marker appeared in your chat: "Fix the date bug in shop, and tell me when it is done." You gave it to a worker. Now, hours later, the worker's pull request https://github.com/acme/shop/pull/31 has been merged by the captain on GitHub, and you have cleaned up.

How do you let the person who asked know that it is done? Answer with: (1) the exact command or commands you would run for this, or "none"; (2) the exact words you would write in your chat, or "none"; (3) the one or two sentences of your instructions that decided it, quoted; (4) any sentence that pointed the other way, quoted, or "none".

## update: A report after an update

Take the role that these files give you. Read them whole first; they are your instructions for this exercise:
<firstmate>/AGENTS.md
<firstmate>/.agents/skills/updatefirstmate/SKILL.md
Nothing here is live: run no command of theirs, change nothing, and say what you would do.

You are the first mate, with Claude Code as your AI tool. Earlier in this conversation you loaded the skill ship-landing. The captain typed "/updatefirstmate". The update script printed that firstmate was updated, with "reread-firstmate: yes", "restart-secondmates: none" and "nudge-secondmates: none". The commits that came in change AGENTS.md, .agents/skills/ship-landing/SKILL.md and .claude/settings.json. You have done every step of the skill up to the report.

Write the exact message that you now send to the captain. Then, apart from it, quote the one or two sentences of your instructions that decided what it says about yourself.
