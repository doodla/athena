# How Hermes Agent handles long-running sessions

[Hermes Agent](https://github.com/NousResearch/hermes-agent) is an open-source AI agent for one person or a small group. People talk to it in a terminal, in a desktop app or in chat apps such as Telegram. A conversation with it can go on for months, and it can work while nobody is there. This study asks what makes that possible and where it breaks: how Hermes keeps its state, comes back after a break, survives a crash, works unattended, updates itself, and stays on course when a conversation grows long and the world around it changes.

It describes one version of Hermes, release v1.1.3, commit [`2973aca`](https://github.com/NousResearch/hermes-agent/tree/2973acab88a1580343b65a9811748f0c3e14840f), with its default settings. It comes from reading the source. 50 of its 130 claims were also seen, whole or in part, by [running Hermes's own code](#what-was-tried) with a script in place of the model. Most statements link to a numbered claim at the end, with the exact lines or the run behind it. Terms are explained under [Words used here](#words-used-here). Hermes is very large. What was left out is listed under [Limits](#limits). How a single message is handled from its arrival to its answer is the subject of [another study](../hermes-work-handling/README.md). How Hermes works with the person it works for is the subject of [a third](../hermes-working-with-its-human/README.md). What Hermes remembers is the subject of [a fourth](../hermes-memory/README.md). What its agents and tools agree on is the subject of [a fifth](../hermes-protocols/README.md). How it uses its models is the subject of [a further study](../hermes-model-use/README.md). What its agents may do, and how they could be misled, is the subject of [Trust and security in Hermes Agent](../hermes-trust-and-security/README.md).

## The short answer

- **State.** Every message is a row in one database, and it is saved as the work goes on: the person's words before the model is asked, the model's request before a tool runs, the result as soon as it is there [[c1]](#c1) [[c2]](#c2) [[c3]](#c3) [[c4]](#c4) [[c6]](#c6). Nothing is deleted by default [[c15]](#c15).
- **Coming back.** A conversation goes on from the database. Hermes sends the same system prompt as before, byte for byte, so that the provider can reuse what it has already read [[c18]](#c18) [[c22]](#c22). The price is that a changed instruction file is not noticed [[c18]](#c18).
- **Crashes.** A turn that was cut off is never run again. A chat is told and can go on. Elsewhere the conversation waits until a person lets go of the lost turn [[c29]](#c29) [[c33]](#c33). Whether Hermes itself comes back depends on a service that a person has to accept at setup, or on an open client [[c44]](#c44) [[c45]](#c45) [[c42]](#c42).
- **Nobody there.** Scheduled jobs run in new conversations, and a repeating job makes up for lost time with one run [[c57]](#c57) [[c59]](#c59). Dangerous commands are refused at once [[c64]](#c64). A goal can keep a conversation at work for up to 250 turns [[c69]](#c69). By default nothing limits the length of a turn [[c74]](#c74), and no limit on money was found [[c76]](#c76).
- **Updates.** Hermes does not update itself unasked [[c79]](#c79), but its plugins do [[c90]](#c90), and it adds memories and skills of its own without asking [[c91]](#c91). A restart waits until no turn and no helper is at work, however long that takes [[c81]](#c81).
- **A filling context.** At 75% of the window, or 50% for very large ones, Hermes moves old results of tools to files. If that is not enough, a summary replaces the older part [[c94]](#c94) [[c97]](#c97) [[c98]](#c98). The original stays in the database, where the model can search for it [[c2]](#c2) [[c104]](#c104).
- **Drift.** Skills that are added or removed, and memories that change, are announced in a short note [[c20]](#c20). Instruction files, the date and files that the model has read are not [[c18]](#c18) [[c114]](#c114) [[c118]](#c118). Shortening the conversation is also the moment at which the prompt is brought up to date [[c19]](#c19).

## Where the state lives

One folder holds everything for one agent. In it is one database for all conversations, whether they come from the terminal, the desktop app or a chat [[c1]](#c1). The system prompt, the list of tools, the goal and the chosen model of a chat are kept there too [[c18]](#c18) [[c21]](#c21) [[c72]](#c72) [[c25]](#c25). The todo list is not. It is found again in the history [[c24]](#c24).

Within a turn Hermes saves at each step, and it is strict about the order:

| Moment | What is saved | If it cannot be saved |
| --- | --- | --- |
| Before the model is asked | The person's message [[c3]](#c3) | The model is asked all the same [[c3]](#c3) |
| Before tools run | The model's request for them [[c4]](#c4) | No tool runs, and the turn ends [[c4]](#c4) |
| Just before one tool starts | For most tools, a note that it starts [[c5]](#c5) | That tool is not started [[c5]](#c5) |
| When a tool is done | Its result [[c6]](#c6) | The model does not get it, and the turn ends [[c6]](#c6) |
| At the end | The answer [[c7]](#c7) | The answer is shown, marked as not saved [[c7]](#c7) |

So after a crash the database can tell what was asked for, what had begun and what was done. What a tool had half done it cannot tell [[c5]](#c5) [[c39]](#c39).

When the storage itself has a problem:

| What happens | What Hermes does |
| --- | --- |
| Another process holds the database | Waits up to 60 seconds to save a message [[c8]](#c8) |
| The disk is full | Stops a turn when it cannot save a request for tools or a result, and says so [[c9]](#c9) [[c4]](#c4) [[c6]](#c6) |
| The gateway cannot save messages for a while | Puts them into a folder, and into the database later [[c11]](#c11) |
| The main tables are damaged | Stops writing. The file has to be repaired or replaced, and Hermes started again [[c10]](#c10) |
| The file is empty or has lost its header | Moves it aside, starts with an empty database and names a command that may bring the old one back [[c12]](#c12) |
| The gateway died suddenly | Tests the database in the background at the next start [[c13]](#c13) |

The database grows without end unless a person turns cleaning on [[c15]](#c15). Even then an open chat in a chat app stays [[c16]](#c16). There is no regular copy of it, except for one before each update, and that leaves out a database of more than 1 GiB [[c14]](#c14). Files that the agent changes are not kept for undoing either, unless a person turns that on [[c17]](#c17).

## Coming back to a conversation

A chat in a chat app has no natural end. Time alone never starts a new one [[c26]](#c26). Hermes has two interfaces for the terminal, a classic one and one that fills the screen. In the terminal a person comes back with one short command, which looks first for the conversation of the same window [[c27]](#c27). The classic terminal refuses a conversation with more than 20,000 messages [[c28]](#c28).

What the model is given then is not built anew. Hermes takes the old system prompt from the database [[c18]](#c18) and the old list of tools [[c21]](#c21), and a cleaned copy of the history [[c22]](#c22). For the prompt and the history it makes no difference whether the agent was still in memory, was dropped after an hour or died with the gateway [[c23]](#c23). The prompt is built anew mainly in these cases [[c19]](#c19):

- the model, its provider, or the working folder changed, or the person's own computer, which Hermes can be connected to, was turned on or off
- the conversation was shortened
- a person ran `hermes sessions refresh-prompts`

Some things a person set for one conversation survive a restart and others do not. In a chat app the chosen model and even the switch that turns approvals off are kept, and the level of reasoning is lost [[c25]](#c25).

## When something dies

| What was going on | After the gateway died |
| --- | --- |
| A turn in a chat app | Not run again. The chat is told, and the next message runs [[c29]](#c29) |
| A turn in the desktop app, in the terminal or over the API | Not run again. The conversation waits until a person discards the turn, or in a terminal quits [[c33]](#c33) |
| A message that waited | Kept. It runs after the restart, but outside chat apps only once the lost turn is settled [[c31]](#c31) |
| An answer not yet sent to a chat app | Sent, for up to 24 hours, with a mark if it may be there twice [[c32]](#c32) |
| An open approval | Void [[c40]](#c40) |
| A command in the background, on Linux and macOS | Goes on or ends with the gateway, depending on how the gateway was started [[c50]](#c50). One that goes on is found again, but its exit code is lost and mostly no notice comes [[c51]](#c51). If it prints something, it is likely to end [[c52]](#c52) |
| A helper in the background | Not continued. Its outcome is unknown [[c53]](#c53) |
| A run of a scheduled job | Not repeated. A repeating job goes on at its next time, and a one-time job does not run again [[c60]](#c60) |

One rule is behind most of this: work that may already have had an effect is not done twice. Only a finished answer may be sent twice. So little of what was done is lost, and little goes on by itself. Two settings that are off by default let some turns in the terminal on Linux live through a restart [[c30]](#c30).

**A plain stop is not gentler to a chat.** This does not mean `/restart` or an update, which wait until no turn and no helper is at work [[c81]](#c81). A stop, as a service manager sends it, interrupts the turns of chats without giving them time of their own [[c35]](#c35), and kills commands in the background [[c50]](#c50). The chat is told before that Hermes will try to go on when the person writes again [[c36]](#c36). With that next message the model gets a note about the break, if it is not more than an hour old [[c37]](#c37). After a sudden death the model gets only the notice that a turn was lost [[c38]](#c38). If stops cut off a chat three times in a row, it gets a new conversation [[c41]](#c41).

**Who brings the gateway back.** Setup offers a service. If the person accepts it, the system does it [[c42]](#c42) [[c44]](#c44). Without one, an open client has to do it [[c45]](#c45). A gateway that a terminal started also ends by itself when it has nothing to do, and one that the desktop app started does not [[c43]](#c43). Each start looks for signs of a sudden end, but writes them only to the log and the status page [[c54]](#c54).

Hermes watches over itself in several places:

| Watches | Acts after | What it does |
| --- | --- | --- |
| The gateway's main loop | 3 missed signs of life, asked for every 30 seconds | Ends the process, so that a service starts it again. Every conversation is cut off [[c47]](#c47) |
| A turn | 600 seconds without a sign of life. A tool that runs is one, even if it hangs | Aborts it [[c48]](#c48) |
| The connection to the model's provider | The computer is offline | Waits up to 360 minutes [[c49]](#c49) |
| A run of a scheduled job | 600 seconds without activity | Ends it [[c58]](#c58) |
| Starts of the gateway | More than 5 in 120 seconds | Makes further starts wait as long as that holds [[c46]](#c46) |
| The connection to a chat app | Each failure that may pass | Tries again for ever, at most 300 seconds apart [[c55]](#c55) |

## When nobody is there

**Scheduled jobs.** Those that need the model need a running gateway [[c56]](#c56). Each run is a new conversation without the tools to ask or to send [[c57]](#c57). After a break a repeating job runs once, while a one-time job that is more than 120 seconds late is dropped [[c59]](#c59). A job does not overlap itself [[c61]](#c61). A failed run of a repeating job is tried again only in a few cases, mainly if the model's service was down and never answered [[c62]](#c62). A job that fails every time goes on for ever, and the same error is told again only after 6 hours [[c63]](#c63).

**Goals and loops.** With `/goal` the conversation itself goes on [[c69]](#c69). After most turns a model judges from the last answer whether the goal is reached [[c71]](#c71). It stops for failures and for questions to the person [[c70]](#c70). If a crash cuts it off, it goes on only after the next message [[c72]](#c72). `/loop` repeats a prompt, 100 times by default [[c73]](#c73).

What happens when a person is needed and does not answer:

| Hermes needs | Where somebody might answer | Where nobody can |
| --- | --- | --- |
| Approval for a dangerous command | A model may let it through. Otherwise Hermes waits up to 300 seconds for the person and then refuses [[c66]](#c66) | Refuses at once [[c64]](#c64) [[c65]](#c65). `hermes -z`, a command that runs one request and ends, is the exception and approves most of them [[c67]](#c67) |
| An answer to a question | Waits 90 seconds, then the model decides [[c68]](#c68) | A scheduled job has no tool to ask [[c57]](#c57) |

**What limits a run.** Not the number of steps and not the time [[c74]](#c74). There is a limit of 50 searches on the web and 50 helpers in one turn [[c75]](#c75). Hermes cannot tell the cost [[c76]](#c76). What remains are the watchdogs above, which notice silence and not waste [[c48]](#c48), the guards against repeated calls [[c122]](#c122) [[c123]](#c123), and `hermes pause`, which holds new work but not the next turn of a goal [[c78]](#c78). A command in the background calls the model back only if that was arranged [[c77]](#c77).

## How it updates itself

**Hermes's own code.** An installation from source waits for somebody to start the update [[c79]](#c79) and gets the latest stable release [[c80]](#c80). The steps are:

1. The new code is checked before its files move [[c85]](#c85), and settings and data are copied [[c83]](#c83).
2. The gateways are asked to stop when they are idle. Until then they serve as usual [[c81]](#c81).
3. The files move. If a gateway is still busy after about half an hour, they move under it [[c82]](#c82). It notices, and goes on with ordinary turns [[c84]](#c84).
4. The files needed to start are checked once more. Then the packages that Hermes needs are installed, the gateways start again, and the rest is built. Trouble from here on is reported and does not undo the update [[c87]](#c87).

If the update is killed while files move, the next start puts the old ones back [[c86]](#c86). If it is killed while the gateways are stopped, they stay down until somebody runs a command [[c88]](#c88). If a person changed the source, Hermes asks whether to keep the changes. In a terminal *no* deletes them [[c89]](#c89).

A conversation that lives through an update keeps its old prompt and gets the new tools [[c18]](#c18) [[c21]](#c21).

**Everything around the code changes more freely.** Plugins from the catalog or from Git update themselves once a day while a gateway runs [[c90]](#c90). After some answers a hidden copy of the agent reads the conversation again and writes down memories and skills [[c91]](#c91) [[c92]](#c92). Skills that this copy wrote and nobody used for 30 days are put into an archive [[c93]](#c93).

## When the conversation gets long

Hermes looks at the size at the start of a turn and before every request, so this can happen in the middle of a task [[c96]](#c96). For a model with a window of 200,000 tokens it acts at 150,000 [[c94]](#c94) [[c113]](#c113). It goes step by step:

1. **Old results of tools go to files.** One line with the name of the file stays. This can be enough [[c97]](#c97). A very large result is put into a file as soon as it arrives [[c120]](#c120).
2. **The older part becomes a summary.** The main model writes it [[c98]](#c98). Roughly the newest 10,000 to 25,000 tokens stay as they are [[c99]](#c99).
3. **Code adds what a summary may lose**: the person's own words, exact names, open todo items and a hint how to find the rest [[c101]](#c101). A text in front tells the model that open work still stands [[c103]](#c103).
4. **The next time the summary is rewritten** with what came since. From the second time on the person is advised in the terminal to start anew [[c102]](#c102).

The model that writes the summary sees at most 160,000 characters, however long the older part is [[c100]](#c100). Near the limit the summary is written ahead [[c111]](#c111). A chat that was left alone may be shortened earlier [[c95]](#c95), and before a turn there is one more look with a limit of its own [[c108]](#c108). With a ChatGPT subscription the provider does the work [[c112]](#c112).

When the summary goes wrong, much depends on how:

| What goes wrong | What happens to the conversation |
| --- | --- |
| An error such as 500, no answer in time, a broken connection, refused access, used-up credit, or an empty or cut-off summary | Nothing is cut [[c105]](#c105) |
| The provider is overloaded | Nothing is cut the first two times. The third time in a row the older part is taken out [[c105]](#c105) |
| The provider limits the rate or answers with error 502 or 504, or the summary takes too long again and again | The older part is taken out, and a record made by code takes its place. In chat apps the person does not hear of it [[c106]](#c106) |
| The model refuses in plain words | The refusal can become the summary, and nobody is told [[c107]](#c107) |
| Shortening does not help twice in a row | Hermes stops trying for 300 seconds [[c110]](#c110) |
| The provider says that the request is too long, and nothing helps | In a chat app a new conversation begins [[c109]](#c109) |

## Staying on course

Things change while a conversation goes on. What the model learns of it:

| What changed | Does the model learn of it? |
| --- | --- |
| A skill was added or removed, or a memory changed | Yes, with the next message [[c20]](#c20) |
| `SOUL.md`, which describes the persona, or `AGENTS.md`, which holds the rules of a project | Not until the prompt is built anew [[c18]](#c18) [[c19]](#c19) |
| The personality, or an extra text for the prompt in the settings | In a chat app with the next turn [[c18]](#c18) |
| The date | Not until the prompt is built anew on a later day [[c114]](#c114) |
| The state of git, which the prompt shows in a code folder | The picture in the prompt stays old. The model has to ask git itself [[c115]](#c115) |
| A file that the model has read | When it reads or writes the file [[c118]](#c118). In the same turn a full overwrite is refused and a small edit gets a warning [[c116]](#c116). In the next turn the overwrite is still refused, and the warning is missing [[c117]](#c117) |
| A file that the model reads a second time in a turn | It is told that nothing changed, and from the third time on it gets an error [[c119]](#c119) |
| A memory that is no longer true | No. Memories have no age and stay until the model or a person changes them. When the small space is full, the model has to make room [[c125]](#c125) |

Little holds the model to its task. The todo list is shown again only after the conversation was shortened [[c121]](#c121). A check for untested code is off [[c124]](#c124). If the model goes in circles, notes tell it so, but the count starts again with each turn [[c122]](#c122). In chat apps and scheduled jobs many different failures of one tool end the turn, except for commands, code and web pages [[c123]](#c123). Only a goal, which a person has to set, looks at the task across turns [[c69]](#c69) [[c71]](#c71). How full the window is can be seen in the terminal and the desktop app, and in chat apps only if that is switched on [[c126]](#c126).

## Where the documents say something else

- **Going on after a restart.** The guide promises it for chats [[c127]](#c127). An older part of the code does that, but it passes over every conversation with a row in the queue, and ordinary messages have one [[c34]](#c34).
- **The same for the desktop app.** A setting for it is on and is read only by an older way of running conversations [[c128]](#c128).
- **Missed jobs.** The guide gives a window of at most 2 hours. In the code a repeating job runs late however much time has passed [[c129]](#c129) [[c59]](#c59).
- **The limit for shortening.** An example says 100,000 tokens where the code gives 150,000 [[c113]](#c113).
- **The opening messages.** They do not stay for ever [[c130]](#c130).

## What was tried

On 2 January 2027 parts of Hermes's own code were run, each with a new, empty home. A script took the place of the model. No provider was called and nothing was paid. The [record](runs/2027-01-02.json) has what came back and says what was set up by hand. To run it again, which takes about a minute and needs Python 3.13: `python3 studies/hermes-long-running-sessions/runs/scenes.py <hermes source> <empty directory> > <record file>`. It uses the [stand-ins](../hermes-work-handling/runs/standins.py) of the study of work handling for packages that were missing on the machine.

| Case | What Hermes did |
| --- | --- |
| Instruction files, a memory and a skill were changed between two turns | The prompt stayed the same, and a note told of the memory and the skill. After a refresh the prompt had everything [[c18]](#c18) [[c20]](#c20) [[c19]](#c19) |
| A talk with long answers went on until it was shortened, twice | The main model wrote the summary at the computed limit. The conversation kept its id, the old rows stayed, and a word from an old answer was found [[c94]](#c94) [[c98]](#c98) [[c2]](#c2) [[c104]](#c104) [[c102]](#c102) |
| The model read one file after another | Old results went to files, and that was enough. A summary had been written ahead in vain [[c97]](#c97) [[c111]](#c111) |
| The request for a summary failed or was refused | After an error 500, and when no answer came in time, nothing was cut. After a rate limit and after an error 504 the older part was taken out. A refusal in words became the summary [[c105]](#c105) [[c106]](#c106) [[c107]](#c107) |
| The database was full, had a damaged page, or was all zeros | The write failed and worked again once there was room. After the damage no more was written. The zeroed file was moved aside and the new database was empty [[c9]](#c9) [[c10]](#c10) [[c12]](#c12) |
| The process was killed while it worked on a chat message | The turn was not run again. It ended as interrupted, and the next message ran [[c29]](#c29) |
| Two background commands were running when their process was killed, without systemd | The silent one went on to its end, and no notice came. The one that printed died [[c50]](#c50) [[c51]](#c51) [[c52]](#c52) |
| The main loop was blocked, with the times of its watchdog made shorter | The process ended itself with exit code 75 [[c47]](#c47) |
| The gateway was started again and again | The sixth to ninth start waited 10, 20, 40 and 80 seconds. By then the older starts no longer counted, and the next four did not wait [[c46]](#c46) |
| An update died with one of two files moved | The next start put the old file back [[c86]](#c86) |
| An hourly job was ten hours late, and a one-time job five minutes | The first was due once, and the second was dropped [[c59]](#c59) |
| A scheduled job wanted to delete a folder | It was refused at once [[c64]](#c64) |
| A goal was never reached, or its judge failed | It paused after its limit of turns, set to 3 here, or after 5 failures [[c69]](#c69) [[c70]](#c70) |
| The same call was made seven times | A command went on, with notes to the model from the third time on. For a search the notes came from the second time on, and from the sixth time on it was no longer run [[c122]](#c122) |
| A person changed a file that the model had read | In the same turn the small edit got a warning, and in the next turn it did not. The full overwrite was refused both times [[c116]](#c116) [[c117]](#c117) |

## Why it is built this way

*Stated* means that the authors give the reason. *Inferred* means that the reason is this study's reading. Every cost of changing is this study's estimate.

**Keep the old prompt.** A conversation keeps its system prompt when things around it change. News goes into the next message.

- Instead of: Build the prompt anew after each change.
- Cost: What stands in the prompt can be out of date, and a later note may contradict it.
- Cost of changing it: High (inferred): the prompt, the tools and the notes are all built around it.
- Reason: *stated*. "so the provider prefix cache stays warm" ([agent/prompt_refresh.py:3-4](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/prompt_refresh.py?plain=1#L3-L4)) [[c18]](#c18) [[c20]](#c20) [[c21]](#c21)

**Bring the prompt up to date when shortening.** When a conversation is shortened, the prompt is built anew from the files, at once or with the next turn.

- Instead of: Keep the old prompt then too.
- Cost: How fresh the prompt is depends on how fast the window fills. A slow chat waits longest.
- Cost of changing it: Low (inferred): one place in the code.
- Reason: *stated*. "keeping the old bytes meant prompt-builder changes never reached a long-lived session" ([agent/compaction/conversation_compression.py:907-908](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/compaction/conversation_compression.py?plain=1#L907-L908)) [[c19]](#c19) [[c18]](#c18)

**No new conversation because of time.** No chat is ended because time has passed.

- Instead of: Start anew each night or after some idle hours, as a plugin still does.
- Cost: Chats grow without end and depend on good summaries.
- Cost of changing it: Low (inferred): the plugin shows how.
- Reason: *inferred*. Time says nothing about whether a subject is finished, and a summary keeps more than a fresh start. ([gateway/session_lifecycle.py:218](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/session_lifecycle.py?plain=1#L218-L218)) [[c26]](#c26) [[c102]](#c102)

**Book the next run before this one.** The next time of a repeating job is saved before the job starts.

- Instead of: Book it when the job is done.
- Cost: A crash costs one run.
- Cost of changing it: Medium (inferred): the record of runs and the recovery rely on it.
- Reason: *stated*. "one missed run beats a crash-loop burst" ([cron/jobs.py:2740-2741](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/cron/jobs.py?plain=1#L2740-L2741)) [[c60]](#c60) [[c59]](#c59)

**Refuse at once where nobody can answer.** A dangerous command in a job is refused without waiting.

- Instead of: Ask all the same and wait.
- Cost: A job that needs such a command has to find another way, or fails, until a person allows it beforehand.
- Cost of changing it: Low (inferred): one setting for each case.
- Reason: *stated*. "blocks instantly (and, except a person's own -q, refuses gh pr merge, gh api writes, a push to main) instead of waiting out the timeout and failing closed." ([hermes_cli/config_defaults.py:1563-1567](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L1563-L1567)) [[c64]](#c64) [[c66]](#c66)

**Restart when idle.** A restart waits for a quiet moment and lets new work in meanwhile.

- Instead of: Refuse new work at once and interrupt the rest after a while, as Hermes did before.
- Cost: A gateway that is never idle stays on the old code.
- Cost of changing it: Medium (inferred): the updater and every kind of background work take part.
- Reason: *stated*. "Parents could not hear back from their children for the whole wait, then lost them." ([gateway/restart_when_idle.py:7-8](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/restart_when_idle.py?plain=1#L7-L8)) [[c81]](#c81) [[c82]](#c82)

**Stop writing when a main table is damaged.** A process that meets a damaged main table writes no more to that file.

- Instead of: Repair it on the spot, or go on with the healthy parts.
- Cost: All conversations of that process stand still until it is started again.
- Cost of changing it: Medium (inferred): saving and loading rely on it.
- Reason: *stated*. "Stopping the writes is the protection." ([apps/docs/content/en/developer-guide/state-db-recovery.md:47](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/developer-guide/state-db-recovery.md?plain=1#L47-L47)) [[c10]](#c10) [[c13]](#c13)

**Keep history until a person says otherwise.** Old conversations are not deleted by default.

- Instead of: Delete them after some months.
- Cost: The database grows, and with it the time for a copy or a repair.
- Cost of changing it: Low (inferred): one setting.
- Reason: *stated*. "deleting history is opt-in" ([hermes_cli/config_defaults.py:2180](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L2180-L2180)) [[c15]](#c15) [[c14]](#c14)

**A failing job is not switched off.** A repeating job goes on although it fails each time.

- Instead of: Switch it off after some failures.
- Cost: It can cost money for ever without a result.
- Cost of changing it: Low (inferred): the count of failures is there.
- Reason: *inferred*. Elsewhere the authors say that a job must not be disabled silently. A failure that passes, such as a service that is down for a day, then costs nobody a job. ([cron/jobs.py:2469-2471](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/cron/jobs.py?plain=1#L2469-L2471)) [[c63]](#c63)

**Do not tell the model that space is running out.** The model gets no warning before its conversation is shortened.

- Instead of: Warn it some time before.
- Cost: The model cannot prepare for it.
- Cost of changing it: Low (inferred): the size is known at each request.
- Reason: *inferred*. The guide gives a reason that was first written about a limit on steps: such warnings made models give up too early. A warning about space would probably do the same. ([apps/docs/content/en/developer-guide/context-compression-and-caching.md:1050](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/developer-guide/context-compression-and-caching.md?plain=1#L1050-L1050)) [[c96]](#c96) [[c103]](#c103)

**Only open todo items come back.** After shortening the model sees the unfinished items again, and not the finished ones.

- Instead of: Show the whole list.
- Cost: The model no longer sees from the list what is done.
- Cost of changing it: Low (inferred): one filter.
- Reason: *stated*. "finished ones make the model re-do work after compression" ([tools/todo_tool.py:129-131](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/todo_tool.py?plain=1#L129-L131)) [[c121]](#c121) [[c101]](#c101)

## Weak points

Each has the strongest defence the study could find.

1. **Work that a crash or a plain stop cuts off does not go on by itself** (severity major, impact high, effort to fix medium). A crash or a plain stop cuts off a turn, and Hermes does not take it up again. Helpers in the background are lost too, and a goal stands still. Somebody has to write again. A task that should run overnight can so stand still from the first minute, while the guide says that it goes on by itself. [[c29]](#c29) [[c33]](#c33) [[c35]](#c35) [[c53]](#c53) [[c34]](#c34) [[c127]](#c127) [[c72]](#c72)
   *Defence:* Nobody can know what the lost turn had already done, and doing it twice may be worse. Chats are told. A restart that is asked for waits until turns and helpers are done. What should run without a person can be a scheduled job.
2. **Without a service nobody wakes Hermes** (severity major, impact high, effort to fix low). A gateway that was started by a client has no one to start it again. After a crash or a restart of the computer, jobs and chats are silent until a client is opened. Nothing tells the person, because what would tell them is what died. [[c45]](#c45) [[c42]](#c42) [[c56]](#c56) [[c59]](#c59)
   *Defence:* Setup offers the service, and Enter means yes. An open desktop app or terminal interface starts the gateway again. Repeating jobs then make up for the lost time once.
3. **A run can go on without end** (severity major, impact high, effort to fix low). By default there is no limit on steps or time, and none on money was found. Only searches on the web and helpers are counted. The watchdogs look for silence, so a turn that is busy with nothing passes. A job that fails every time keeps its schedule, and the same error is then told only every few hours. [[c74]](#c74) [[c75]](#c75) [[c76]](#c76) [[c48]](#c48) [[c63]](#c63) [[c122]](#c122) [[c123]](#c123)
   *Defence:* Limits cut real work short without a word, say the authors. Two of them can be set. Repeated calls are noticed, and where nobody watches, repeated failures end the turn.
4. **A rate limit can cost the details of the older part** (severity major, impact medium, effort to fix low). If the provider limits the rate just when a summary is due, the older part is taken out of the conversation and a short text made by code takes its place. The errors 502 and 504 do the same. An error 500 and a request that times out pass just as fast and leave everything as it was. In a chat app nobody hears that the older part is gone. And a refusal by the model is accepted as a summary without a word. [[c106]](#c106) [[c105]](#c105) [[c107]](#c107) [[c101]](#c101) [[c104]](#c104)
   *Defence:* In the terminal the person is told in the first case. The rows stay in the database, and the model can search them. Much of the person's own words and exact names are added by code. One setting changes the first case.
5. **Changed rules are not noticed** (severity major, impact medium, effort to fix low). A person who corrects AGENTS.md or SOUL.md while a chat goes on changes nothing for this chat, and nobody says so. New skills and changed memories have a note for this, and these files have none. In a chat that never ends it can take long until the prompt is built anew. [[c18]](#c18) [[c20]](#c20) [[c19]](#c19) [[c26]](#c26)
   *Defence:* A new prompt makes the provider read the whole conversation again. A command for it exists and is documented, and each shortening does it too.
6. **The model may believe that it is still the first day** (severity minor, impact medium, effort to fix low). In a chat that goes on for days without being shortened, the prompt shows only the day on which it began. Times on messages are off by default. So plans and reminders can be built on a wrong day. [[c114]](#c114) [[c26]](#c26)
   *Defence:* A time in the prompt would cost the cache. The model can ask the computer for the date.
7. **A long command survives a crash only halfway** (severity major, impact medium, effort to fix medium). A build or a training run in the background may live through a crash and is then found again. But its exit code is lost, mostly nobody is told when it ends, and if it prints something it is likely to end at once. [[c50]](#c50) [[c51]](#c51) [[c52]](#c52)
   *Defence:* Hermes does not claim that it succeeded. A command that writes to a file of its own goes on. Under systemd it can have a scope of its own, and then the notice comes.
8. **The longest histories have no copy** (severity minor, impact high, effort to fix medium). Nothing copies the database regularly, and before an update one of more than 1 GiB is left out. It grows without end. So the people with the most to lose have the least cover. If the file loses its header, Hermes starts empty. [[c14]](#c14) [[c15]](#c15) [[c12]](#c12)
   *Defence:* A large copy would hold up every update. The person is warned. A full copy can be chosen. A damaged file is kept, and a command can often read conversations out of it.
9. **A busy gateway runs old code over new files** (severity minor, impact medium, effort to fix high). If work takes longer than the updater waits, the files change under the process that runs. A part of the code that it loads for the first time after that comes from the new version. This hits just those who have the most at work. [[c82]](#c82) [[c84]](#c84) [[c81]](#c81)
   *Defence:* The other ways would be to kill the work or to refuse the update. Hermes notices the difference and blocks some risky steps. The restart comes at the next quiet moment.
10. **The judge of a goal believes the agent** (severity minor, impact medium, effort to fix medium). The judge reads only the last answer of the agent, and of a long one its beginning and its end. It sees neither files nor results. An agent that says with confidence that it is done can end a goal too early. [[c71]](#c71) [[c69]](#c69)
   *Defence:* A person can add commands that must succeed first. Reading everything would cost much more.
11. **Plugins change and memories are added without asking** (severity minor, impact medium, effort to fix low). Plugins get new code once a day, and the agent writes memories and skills for itself. Each of them acts on later conversations. A wrong memory has no date at which it ends. [[c90]](#c90) [[c91]](#c91) [[c125]](#c125) [[c93]](#c93)
   *Defence:* Plugins that want more access are held back. The person sees a line about what was saved, and both can be made to ask. The space for memories is small, so the model has to sort them now and then.
12. **The guides describe an older Hermes** (severity minor, impact medium, effort to fix low). In at least five places the guide promises something else than the code does. Two of them are about going on after a restart, which is just what a person wants to rely on. [[c127]](#c127) [[c128]](#c128) [[c129]](#c129) [[c113]](#c113) [[c130]](#c130)
   *Defence:* Hermes changes fast, and the guides for developers describe the new way of recovery correctly elsewhere. Some of the differences are in the person's favour.

## A conversation as a set of states

This follows one conversation over its life, and not one message. The states are this study's division. The database has no field for them. They can be read from the messages, the rows for waiting inputs and some marks [[c2]](#c2). *Left behind* does not mean deleted. The old conversation stays in the database, and a person can go back to it, which the diagram leaves out [[c15]](#c15) [[c27]](#c27).

```mermaid
stateDiagram-v2
  state "Resting in the database" as resting
  state "Ready in memory" as ready
  state "A turn at work" as working
  state "Waiting for the person" as asking
  state "Being shortened" as shortening
  state "Turn lost" as lost
  state "Left behind" as left
  [*] --> resting
  resting --> working
  ready --> working
  ready --> resting
  resting --> left
  resting --> resting
  ready --> left
  working --> working
  working --> shortening
  shortening --> working
  working --> left
  working --> ready
  working --> asking
  asking --> working
  working --> lost
  asking --> lost
  shortening --> lost
  lost --> resting
  ready --> shortening
  shortening --> ready
  shortening --> resting
  asking --> resting
  working --> resting
  left --> [*]
```

| From | To | What happens | Who decides | Only if | Tries again | Claims |
| --- | --- | --- | --- | --- | --- | --- |
| Resting in the database | A turn at work | A message comes, or something that is due starts a turn | code |  |  | [[c18]](#c18) [[c22]](#c22) |
| Ready in memory | A turn at work | A message comes, or something that is due starts a turn | code |  |  | [[c18]](#c18) [[c20]](#c20) |
| Ready in memory | Resting in the database | Nobody writes for 3600 seconds, or the gateway ends | code |  |  | [[c23]](#c23) |
| Resting in the database | Left behind | A person starts a new conversation | human |  |  | [[c26]](#c26) |
| Resting in the database | Left behind | The gateway starts | code | stops have cut off the turn of this chat three times in a row |  | [[c41]](#c41) |
| Resting in the database | Resting in the database | The gateway starts | code | stops have not cut it off so often |  | [[c41]](#c41) [[c31]](#c31) |
| Ready in memory | Left behind | A person starts a new conversation | human |  |  | [[c26]](#c26) |
| A turn at work | A turn at work | The conversation reaches its limit | code | moving old results of tools to files is enough |  | [[c97]](#c97) [[c94]](#c94) |
| A turn at work | Being shortened | The conversation reaches its limit | code | moving results is not enough |  | [[c94]](#c94) [[c98]](#c98) [[c96]](#c96) [[c110]](#c110) |
| A turn at work | A turn at work | The conversation reaches its limit, and a pause is on | code |  |  | [[c110]](#c110) |
| Being shortened | A turn at work | The summary is there | code |  |  | [[c98]](#c98) [[c101]](#c101) [[c19]](#c19) [[c107]](#c107) |
| Being shortened | A turn at work | The summary fails | code | the cause is a rate limit, an error 502 or 504, Hermes's own time limit running out again, or the third overload in a row |  | [[c106]](#c106) |
| Being shortened | A turn at work | The summary fails | code | the cause is an error such as 500, a request that timed out, a broken connection, refused access, an empty or cut-off summary, or one of the first two overloads |  | [[c105]](#c105) |
| A turn at work | Being shortened | The provider says that the request is too long | code | tries are left | 3 times | [[c109]](#c109) |
| A turn at work | Left behind | The provider says that the request is too long | code | no tries are left, it is a chat in a chat app, and the person had not just changed to a smaller model |  | [[c109]](#c109) |
| A turn at work | Ready in memory | The provider says that the request is too long | code | no tries are left, and it is another conversation |  | [[c109]](#c109) |
| A turn at work | Waiting for the person | A dangerous command needs approval | code | a person could answer, and the model that checks it did not let it through |  | [[c66]](#c66) |
| A turn at work | A turn at work | A dangerous command needs approval | code | nobody can answer |  | [[c64]](#c64) [[c65]](#c65) |
| A turn at work | Waiting for the person | The model asks the person a question | code |  |  | [[c68]](#c68) |
| Waiting for the person | A turn at work | The person answers, or the time is up | human or code |  |  | [[c66]](#c66) [[c68]](#c68) |
| A turn at work | Ready in memory | The turn ends | code | no goal asks for more |  | [[c7]](#c7) [[c70]](#c70) |
| A turn at work | A turn at work | The turn ends | code | a goal is set and not reached, and turns are left | 250 turns | [[c69]](#c69) [[c71]](#c71) |
| A turn at work | Ready in memory | The turn shows no sign of life for 600 seconds | code |  |  | [[c48]](#c48) |
| A turn at work | Turn lost | The gateway dies | code |  |  | [[c29]](#c29) [[c5]](#c5) |
| Waiting for the person | Turn lost | The gateway dies | code |  |  | [[c29]](#c29) [[c40]](#c40) |
| Being shortened | Turn lost | The gateway dies | code | a turn was at work |  | [[c29]](#c29) [[c2]](#c2) |
| Turn lost | Resting in the database | The next gateway finds the lost turn | code | it came from a chat app or from a job |  | [[c29]](#c29) [[c60]](#c60) |
| Turn lost | Resting in the database | A person discards the lost turn, or quits the last terminal in which it is open | human |  |  | [[c33]](#c33) |
| Ready in memory | Being shortened | The provider's cache for an idle chat is about to run out | code | the chat has at least half the size of the usual limit |  | [[c95]](#c95) |
| Being shortened | Ready in memory | The summary of an idle chat is there | code |  |  | [[c95]](#c95) |
| Being shortened | Resting in the database | The gateway dies | code | the chat was idle |  | [[c95]](#c95) [[c2]](#c2) |
| Waiting for the person | Resting in the database | A stop signal comes | code | it is a chat in a chat app |  | [[c35]](#c35) [[c40]](#c40) |
| Being shortened | Resting in the database | A stop signal comes | code | it is a chat in a chat app |  | [[c35]](#c35) |
| A turn at work | Resting in the database | A stop signal comes | code | it is a chat in a chat app |  | [[c35]](#c35) [[c37]](#c37) |

## Failures that nothing handles

- The gateway dies, no service is installed and no client is open. Nothing starts it, and nobody is told. [[c45]](#c45)
- The model goes on with useless work that never stands still. No limit that is on by default ends the turn. [[c74]](#c74) [[c48]](#c48)
- The summary leaves out something important. Code adds exact names from the original, but nothing checks whether the meaning is right. The model has to think of searching for what is missing. [[c98]](#c98) [[c104]](#c104) [[c101]](#c101)
- A rule or a file that the model has read changes outside. No note tells the model. [[c18]](#c18) [[c118]](#c118)
- The gateways are stopped for an update and the updater dies. They stay down until somebody runs a command. [[c88]](#c88)
- The database is lost and is larger than 1 GiB, so there is no copy. [[c14]](#c14)

## Limits

- The model was a script with fixed answers. So the runs show what Hermes does with an answer or a failure. They show nothing about how good a real summary is, how well a model works after one, or how often anything fails.
- The gateway was not run as a server, and no chat app, desktop app, terminal or service was attached. The runs call parts of Hermes one by one, sometimes with inputs made by hand, as the record says at each. What a person sees was read and not seen.
- Nothing was watched over days. Long times were reached by changing a date, a clock or a limit.
- This machine lacks several packages that Hermes needs, and could not fetch them. Small stand-ins took their place. Hermes's own files were not changed.
- The update was read and not run, except for the repair of a half-moved checkout and the wait for a quiet moment.
- Followed is what a person gets with the default settings, on an installation from source under Linux or macOS. Windows, Docker, Nix and the packaged desktop app differ in how they start, restart and update, and are only touched.
- Left out: the task board (Kanban), rooms with several people or agents, managed workers, the Codex app server, answers by several models together, other engines for shortening and memory that come as plugins, agents hosted in the cloud, and how each chat app behaves. How good the stored memories and skills are is a subject of its own.
- A statement that something was not found rests on searches through the source, which is very large.

## Words used here

- **chat app**: A program such as Telegram or Discord through which a person talks to Hermes. [[c55]](#c55)
- **conversation**: A thread of messages with one history. Hermes calls it a session. [[c2]](#c2)
- **gateway**: The process that runs the turns, the scheduled jobs and the connections to chat apps. [[c56]](#c56) [[c42]](#c42)
- **goal**: An aim that a person sets with /goal. Hermes goes on by itself until it is reached or a limit comes. [[c69]](#c69)
- **helper**: An agent that the model starts to do a part of the work. Hermes calls it a subagent. [[c53]](#c53)
- **provider's cache**: A provider keeps what it has read for a short time and charges less if the next request begins with the same text. [[c95]](#c95)
- **queue**: The rows in the database for inputs that wait, run or have run. [[c34]](#c34)
- **service**: An entry in the operating system that starts a program and starts it again when it ends. [[c44]](#c44)
- **shorten**: To replace the older part of what the model sees with files and a summary. Hermes calls it compression or compaction. [[c97]](#c97) [[c98]](#c98)
- **sudden death**: The process ends without doing anything more, for example because it was killed or the power went. [[c38]](#c38)
- **system prompt**: The text in front of a conversation with instructions, persona, memories and a list of skills. [[c18]](#c18) [[c20]](#c20)
- **turn**: One input and all the work on it until the answer. [[c3]](#c3)
- **window**: The amount of text that a model can take in at once, counted in tokens. A token is about four characters. [[c94]](#c94)

## Claims

Each claim with the lines behind it, and the runs in which it was seen. *Partly seen* means that a run showed a part of it.

<a id="c1"></a>**c1** (code or document). One agent, which Hermes calls a profile, keeps its state in one folder. The conversations of every client and chat app are in one SQLite file there, state.db. A named profile has a folder and a file of its own.

- [persistence_assembly.py:262](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/persistence_assembly.py?plain=1#L262-L262) `return Path(scope.hermes_home_key) / "state.db"`
- [hermes_constants.py:251](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_constants.py?plain=1#L251-L251) ``` Hermes home: context-local override → ``HERMES_HOME`` env var → platform default. ```

<a id="c2"></a>**c2** (code or document, partly seen). Every message of a conversation is a row in the database. When a conversation is shortened, the old rows are marked and not deleted, so the database holds more than the model sees. The conversation keeps its id.

- [persistence/sqlite/_schema_ddl.py:298-299](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/persistence/sqlite/_schema_ddl.py?plain=1#L298-L299) `compacted INTEGER NOT NULL DEFAULT 0,`
- [persistence/sqlite/conversation/_store/messages.py:854](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/persistence/sqlite/conversation/_store/messages.py?plain=1#L854-L854) `Non-destructive in-place compaction under ONE session id: soft-archive the active rows`
- [shortened](runs/2027-01-02.json): a talk with long answers went on until Hermes made it shorter; the window was 128,000 tokens
- [shortened-twice](runs/2027-01-02.json): the same talk went on until it was made shorter a second time

<a id="c3"></a>**c3** (code or document). The person's message is saved before the model is asked for the first time in a turn. If that fails, the model is asked all the same.

- [agent/turn_context.py:1545-1546](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_context.py?plain=1#L1545-L1546) `before the first LLM call.`
- [agent/turn_context.py:685-686](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_context.py?plain=1#L685-L686) `logger.warning(failure_msg, agent.session_id or "none", exc_info=True)`

<a id="c4"></a>**c4** (code or document). The model's request for tools is saved before any tool runs. If the database is open and the request cannot be saved, no tool runs and the turn ends.

- [agent/turn_tool_round.py:148-172](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_tool_round.py?plain=1#L148-L172) `# Persist the tool-call turn before any tool side effects so resume sees the executed`
- [agent/turn_tool_round.py:148-172](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_tool_round.py?plain=1#L148-L172) `_turn_exit_reason = "session_persistence_failed"`

<a id="c5"></a>**c5** (code or document). Before most tools start, such as commands, file tools and web tools, a note that the tool started is written too, in a turn that holds the claim on a stored conversation. If the note cannot be written, the tool is not started. So after a crash the database can tell a tool that was asked for from one that had begun. Tools that Hermes handles inside the agent, such as memory, the todo list and starting a helper, get no such note.

- [agent/tool_attempts.py:69](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/tool_attempts.py?plain=1#L69-L69) `raise ToolNotStarted("Tool not started: could not record dispatch") from exc`
- [persistence/sqlite/conversation/messages.py:376](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/persistence/sqlite/conversation/messages.py?plain=1#L376-L376) `INSERT INTO tool_attempts(request_row, call_uid, attempt_uid)`
- [agent/inline_tool_executors.py:3-4](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/inline_tool_executors.py?plain=1#L3-L4) `bypass the tool registry.`

<a id="c6"></a>**c6** (code or document). The results of tools are saved as they come, before a screen shows them. If that fails, the model does not get them, and the turn ends with a warning that some tools may have run.

- [agent/tool_executor.py:215](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/tool_executor.py?plain=1#L215-L215) `Flush tool-call progress to the session DB before any UI sees it`
- [agent/turn_tool_round.py:206](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_tool_round.py?plain=1#L206-L206) `# Tool result (or its dispatch record) could not be made canonical: never send the in-memory`
- [locales/en.yaml:3846](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/locales/en.yaml?plain=1#L3846-L3846) `Some tools may have run. Check what happened before repeating any action.`

<a id="c7"></a>**c7** (code or document). The final answer is treated less strictly. If it cannot be saved, the turn does not fail. Hermes tries once more at the end of the turn and then shows the answer with a mark that it was not saved.

- [agent/turn_final_response.py:448-449](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_final_response.py?plain=1#L448-L449) `Failure must NOT abort the turn: finalize retries.`
- [agent/turn_finalizer.py:129](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_finalizer.py?plain=1#L129-L129) `A turn whose closing flush wrote nothing says so`

<a id="c8"></a>**c8** (code or document). If another process holds the database, Hermes waits up to 60 seconds to save a message, and 20 seconds for most other writes.

- [persistence/sqlite/_holder.py:296-302](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/persistence/sqlite/_holder.py?plain=1#L296-L302) `_WRITE_PATIENCE_S, _TRANSCRIPT_WRITE_PATIENCE_S, _ACTIVITY_WRITE_PATIENCE_S = 20.0, 60.0, 0.5`

<a id="c9"></a>**c9** (code or document, partly seen). On a full disk a turn stops when it cannot start or cannot save a request for tools, with the advice to free space. If only the answer cannot be saved, it is shown with a warning. Nothing in the database is deleted to make room.

- [locales/en.yaml:3854](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/locales/en.yaml?plain=1#L3854-L3854) `The disk is probably full: free some space`
- [agent/turn_finalizer.py:129](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_finalizer.py?plain=1#L129-L129) `A turn whose closing flush wrote nothing says so`
- [disk-full](runs/2027-01-02.json): the database was given no more room, which SQLite reports as a full disk, and then room again

<a id="c10"></a>**c10** (code or document, partly seen). If Hermes finds the main tables damaged while it writes or reads, the process stops writing to the file. It does not try to repair the file while it is in use. That takes a repair or an older copy, and a new start. What was not saved goes to a text file beside the database. If only the search index is damaged, saving goes on.

- [persistence/sqlite/_holder.py:1393](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/persistence/sqlite/_holder.py?plain=1#L1393-L1393) `Quarantine this handle and raise; never run in-file repair here.`
- [persistence/sqlite/_state/health.py:15](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/persistence/sqlite/_state/health.py?plain=1#L15-L15) `The latch never clears on its own.`
- [agent/session_persistence.py:709](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/session_persistence.py?plain=1#L709-L709) `keep it on disk, beside its store.`
- [apps/docs/content/en/developer-guide/state-db-recovery.md:31-33](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/developer-guide/state-db-recovery.md?plain=1#L31-L33) `canonical writes stay available`
- [apps/docs/content/en/developer-guide/state-db-recovery.md:64](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/developer-guide/state-db-recovery.md?plain=1#L64-L64) `repaired or restored file.`
- [page-damaged](runs/2027-01-02.json): one page of the table of messages was overwritten while the store was open

<a id="c11"></a>**c11** (code or document). Messages that the gateway itself could not save go to a folder after 3 failures in a row, or one by one when more than 200 wait. They are put into the database before the next message of that conversation is saved, or at the next start.

- [gateway/session_transcript.py:101-109](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/session_transcript.py?plain=1#L101-L109) `_MAX_PENDING_PER_SESSION = 200`
- [gateway/session_transcript.py:418-422](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/session_transcript.py?plain=1#L418-L422) ``` replays it at boot, ``_drain_spooled_drops`` before the next live write. ```

<a id="c12"></a>**c12** (code or document, partly seen). If the database file is empty or has lost its header at the start, it is moved aside and Hermes starts with a new, empty one. A message names the old file. Nothing is restored by itself.

- [persistence/sqlite/_holder.py:605](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/persistence/sqlite/_holder.py?plain=1#L605-L605) `Quarantine a zero-byte/headerless state.db so a fresh one can open`
- [persistence/sqlite/_holder.py:616](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/persistence/sqlite/_holder.py?plain=1#L616-L616) `Hermes started with a`
- [persistence/sqlite/_holder.py:617-618](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/persistence/sqlite/_holder.py?plain=1#L617-L618) `hermes sessions recover --source`
- [file-zeroed](runs/2027-01-02.json): the database file was overwritten with zeros while Hermes was off, and opened again

<a id="c13"></a>**c13** (code or document). A normal start does not test the database for damage. After the gateway died without a clean exit, it does so in the background, for at most 1800 seconds, if the database is in its usual mode.

- [gateway/lifecycle_ledger.py:331-337](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/lifecycle_ledger.py?plain=1#L331-L337) `STATE_DB_INTEGRITY_DEADLINE_S = 1800.0`
- [gateway/lifecycle_ledger.py:331-337](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/lifecycle_ledger.py?plain=1#L331-L337) `Only after an unclean death`
- [gateway/lifecycle_ledger.py:497](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/lifecycle_ledger.py?plain=1#L497-L497) `Only a WAL store is scanned`

<a id="c14"></a>**c14** (code or document). By default the only regular copy of the database is the one before an update. One such copy is kept, and a database of more than 1 GiB is left out with a warning. Hermes also copies a database whose structure it has to repair when it opens it.

- [hermes_cli/config_defaults.py:2263](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L2263-L2263) `"pre_update_backup": "quick",`
- [hermes_cli/update_cmd_maint.py:33-37](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/update_cmd_maint.py?plain=1#L33-L37) `_PRE_UPDATE_SNAPSHOT_KEEP = 1`
- [hermes_cli/update_cmd_maint.py:33-37](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/update_cmd_maint.py?plain=1#L33-L37) `_PRE_UPDATE_SNAPSHOT_MAX_FILE_SIZE = 1 << 30 # 1 GiB`
- [persistence/sqlite/_holder.py:515-520](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/persistence/sqlite/_holder.py?plain=1#L515-L520) `repair (a backup copy is made first).`

<a id="c15"></a>**c15** (code or document). Old conversations are never deleted by default, so the database grows without end. When the disk runs low, Hermes asks a person who never chose whether it should clean up.

- [hermes_cli/config_defaults.py:2173-2183](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L2173-L2183) `which otherwise grows without bound`
- [hermes_cli/config_defaults.py:2173-2183](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L2173-L2183) `"auto_prune": False,`
- [hermes_cli/prune_advisor.py:31-34](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/prune_advisor.py?plain=1#L31-L34) `LOW_FREE_FLOOR = 2 * GIB`

<a id="c16"></a>**c16** (code or document). With cleaning on, conversations that have ended and were quiet for 90 days go. Forgotten open ones from the terminal, scheduled jobs and some other sources are closed, and go only after another such period. Open conversations of chat apps are not closed, so they stay.

- [hermes_cli/config_defaults.py:2185](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L2185-L2185) `"retention_days": 90,`
- [persistence/housekeeping/maintenance.py:77](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/persistence/housekeeping/maintenance.py?plain=1#L77-L77) `AUTO_PRUNE_STALE_OPEN_SOURCES: tuple[str, ...] = ("cli", "cron", "kanban", "acp", "api_server", "subagent", "tool", "recovered")`
- [session_retention.py:234](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/session_retention.py?plain=1#L234-L234) `# Prune first: orphans closed below get a full retention window.`

<a id="c17"></a>**c17** (code or document). Copies of the working folder, which /rollback needs to undo changes to files, are off by default.

- [hermes_cli/config_defaults.py:471](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L471-L471) `"enabled": False,`
- [apps/docs/content/en/user-guide/checkpoints-and-rollback.md:10](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/checkpoints-and-rollback.md?plain=1#L10-L10) `so the default is off.`

<a id="c18"></a>**c18** (code or document, partly seen). On every later turn, and after a restart, Hermes takes the system prompt from the database and sends this stored part again unchanged. So a change to SOUL.md or AGENTS.md does not reach a running conversation by itself. Two settings, the personality and agent.system_prompt, are not in the stored part. They are added behind it when a request is sent, and in chat apps a change to them works from the next turn. In private chats with one's own bots a change of the bot's abilities is noticed too.

- [agent/conversation_loop.py:882-884](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/conversation_loop.py?plain=1#L882-L884) `# Continuing session — reuse the exact system prompt from the`
- [agent/prompt_refresh.py:13](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/prompt_refresh.py?plain=1#L13-L13) `Nothing watches files and nothing changes mid-turn.`
- [agent/prompt_refresh.py:3-4](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/prompt_refresh.py?plain=1#L3-L4) ``` edits never reach it before ``/new``. ```
- [agent/turn_context.py:1805-1810](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_context.py?plain=1#L1805-L1810) `if agent.ephemeral_system_prompt:`
- [prompt-kept](runs/2027-01-02.json): SOUL.md, AGENTS.md, a memory and a skill were changed between two turns, and the second turn ran in a new agent, as after a restart

<a id="c19"></a>**c19** (code or document, partly seen). The prompt is built anew mainly in these cases: the model, its provider or the working folder is no longer the one it names, the computer that the person has connected changed, the conversation is shortened, or a person ran hermes sessions refresh-prompts. It also happens if the stored prompt is missing, and when a person goes on with the conversation of a finished job.

- [agent/conversation_loop.py:980-997](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/conversation_loop.py?plain=1#L980-L997) `for label, attr in (("Model", "model"), ("Provider", "provider")):`
- [agent/conversation_loop.py:980-997](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/conversation_loop.py?plain=1#L980-L997) `if stored_cwd and stored_cwd != str(resolve_agent_cwd()):`
- [agent/compaction/conversation_compression.py:907](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/compaction/conversation_compression.py?plain=1#L907-L907) `# ALWAYS rebuild the prompt`
- [agent/prompt_refresh.py:5](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/prompt_refresh.py?plain=1#L5-L5) ``` ``hermes sessions refresh-prompts`` records a refresh epoch ```
- [agent/conversation_loop.py:916](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/conversation_loop.py?plain=1#L916-L916) `stored_state in ("null", "empty")`
- [gateway/session_inbox.py:216](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/session_inbox.py?plain=1#L216-L216) `(the next turn builds both for the new surface)`
- [prompt-refreshed](runs/2027-01-02.json): a refresh of the prompts was then asked for, as `hermes sessions refresh-prompts` does, and a third turn ran
- [after-shortening](runs/2027-01-02.json): the next request after that; two todo items had been put into the store by hand

<a id="c20"></a>**c20** (code or document, partly seen). Skills and saved memory have a way around the old prompt. If the list of skills or the saved memory changed, the next message of the person carries a note with what changed.

- [agent/skills_index_delta.py:4](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/skills_index_delta.py?plain=1#L4-L4) `for its whole life so the provider prefix cache stays warm`
- [agent/memory_delta.py:4](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/memory_delta.py?plain=1#L4-L4) `rides the next user message instead.`
- [prompt-kept](runs/2027-01-02.json): SOUL.md, AGENTS.md, a memory and a skill were changed between two turns, and the second turn ran in a new agent, as after a restart

<a id="c21"></a>**c21** (code or document, partly seen). The list of tools is kept with the conversation too. Within one version of Hermes a tool keeps its exact form, new tools come at the end, and a tool that no longer exists goes. After an update, and when the conversation is shortened, the tools take their current descriptions.

- [agent/tool_snapshot.py:507-510](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/tool_snapshot.py?plain=1#L507-L510) ``` its bytes; otherwise (``hermes update``, a legacy name list) each tool takes this process's ```
- [agent/tool_snapshot.py:651-654](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/tool_snapshot.py?plain=1#L651-L654) `so each takes its current definition.`
- [agent/compaction/conversation_compression.py:891-898](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/compaction/conversation_compression.py?plain=1#L891-L898) `so compaction is the ONLY point where a config`
- [prompt-kept](runs/2027-01-02.json): SOUL.md, AGENTS.md, a memory and a skill were changed between two turns, and the second turn ran in a new agent, as after a restart

<a id="c22"></a>**c22** (code or document). The history is read from the database, and a cleaned copy goes to the model. The stored rows are not changed by the cleaning.

- [agent/compaction/assembly.py:1162-1165](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/compaction/assembly.py?plain=1#L1162-L1165) `The input is never modified.`
- [gateway/run.py:1306](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/run.py?plain=1#L1306-L1306) `agent_history = canonicalize_replay_history(agent_history)`

<a id="c23"></a>**c23** (code or document). The gateway keeps up to 128 agents in memory and drops one that was idle for 3600 seconds, or earlier if memory runs short. That loses nothing of the conversation, because its history is read again from the database.

- [hermes_cli/config_defaults.py:78-83](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L78-L83) `"max_size": 128, # LRU entry cap`
- [hermes_cli/config_defaults.py:78-83](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L78-L83) `"idle_ttl_secs": 3600,`
- [gateway/run_agent_cache.py:1087](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/run_agent_cache.py?plain=1#L1087-L1087) `but the message list is rebuilt from`

<a id="c24"></a>**c24** (code or document). The model's todo list has no table of its own. After a restart it is taken from the newest todo result in the part of the history that is still in use. If that result was summarised away, the list starts empty, and its open items stand only as text in the shortened conversation.

- [agent/turn_context.py:961](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_context.py?plain=1#L961-L961) `agent._hydrate_todo_store(conversation_history)`
- [run_agent.py:1148](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/run_agent.py?plain=1#L1148-L1148) `Replay the most recent todo tool response`

<a id="c25"></a>**c25** (code or document). In a chat app the chosen model and the switch that turns approvals off survive a restart. A level of reasoning that was set for the conversation alone is only in memory and does not.

- [gateway/session.py:1366](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/session.py?plain=1#L1366-L1366) ``` Persist (or clear, with ``None``) the /model override; ```
- [gateway/slash_commands.py:1378](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/slash_commands.py?plain=1#L1378-L1378) `persisted on the routing entry so it survives a gateway restart.`
- [gateway/session_state.py:71](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/session_state.py?plain=1#L71-L71) `reasoning_override: Optional[dict[str, Any]] = None # /reasoning override`

<a id="c26"></a>**c26** (code or document). A chat in a chat app is not given a new conversation because time has passed. That takes /new or /reset, or one of two rules of Hermes's own: three stops in a row that cut off its turn, or a chat that is too long and cannot be made shorter.

- [gateway/session_lifecycle.py:218-219](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/session_lifecycle.py?plain=1#L218-L219) `Only explicit suspension replaces a routed conversation; time never does.`
- [locales/en.yaml:966](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/locales/en.yaml?plain=1#L966-L966) `Session auto-reset — the conversation exceeded the maximum context size and could not be compressed further.`
- [gateway/run.py:3355](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/run.py?plain=1#L3355-L3355) `_STUCK_LOOP_THRESHOLD = 3`

<a id="c27"></a>**c27** (code or document). In the terminal, hermes -c goes back to the conversation last used in the same window, if that is known and not older than 30 days. Otherwise it takes the latest one of the project, and then the latest of the terminal at all.

- [hermes_cli/main.py:1166](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/main.py?plain=1#L1166-L1166) `terminal's breadcrumb session if valid, else the MRU session.`
- [hermes_cli/main.py:1097](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/main.py?plain=1#L1097-L1097) `Falls back to the unscoped MRU when no session matches the`
- [hermes_cli/terminal_breadcrumbs.py:22](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/terminal_breadcrumbs.py?plain=1#L22-L22) `_STALE_AFTER_SECONDS = 30 * 24 * 60 * 60`

<a id="c28"></a>**c28** (code or document). The classic terminal refuses to open a conversation again that has more than 20,000 messages, and explains why. Messages that were summarised away count too in the usual way of opening it.

- [hermes_cli/config_defaults.py:2216](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L2216-L2216) `"max_resume_messages": 20000,`
- [persistence/conversation/messages.py:779](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/persistence/conversation/messages.py?plain=1#L779-L779) `This session is too long to reload safely`
- [persistence/sqlite/conversation/_store/messages.py:1751](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/persistence/sqlite/conversation/_store/messages.py?plain=1#L1751-L1751) `"(active = 1 OR compacted = 1)"`

<a id="c29"></a>**c29** (code or document, partly seen). A turn that was at work when the gateway died is never run again. In a chat app it ends as interrupted when the next gateway has connected to the app. Hermes tries once to tell the chat that the turn may have partly run, and the next message runs normally.

- [gateway/session_unattended_unknown.py:3-16](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/session_unattended_unknown.py?plain=1#L3-L16) `it is never replayed, because its side`
- [gateway/session_unattended_unknown.py:3-16](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/session_unattended_unknown.py?plain=1#L3-L16) `settles the same way, and that chat is told in place that the turn was stopped and not re-run.`
- [chat-killed](runs/2027-01-02.json): the process died while it worked on a message from a chat app, a new one took over, and the person wrote again

<a id="c30"></a>**c30** (code or document). Two settings for Linux, off by default, let some turns run in a process of their own that goes on while the gateway starts again. An ordinary conversation qualifies only in the terminal and with a model at an address of the person's own.

- [gateway/session_detached_workers.py:56](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/session_detached_workers.py?plain=1#L56-L56) `gateway.get('detached_workers') is True`
- [gateway/session_detached_workers.py:1-9](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/session_detached_workers.py?plain=1#L1-L9) `managed-worker turns that survive a gateway restart.`
- [gateway/session_managed_worker.py:73-75](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/session_managed_worker.py?plain=1#L73-L75) `request.get('provider') != 'custom'`

<a id="c31"></a>**c31** (code or document). Messages that had only waited are kept. In a chat app they run after the restart. Elsewhere those behind a lost turn run only when that turn is settled.

- [gateway/run_startup.py:1573-1576](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/run_startup.py?plain=1#L1573-L1576) `await recover_gateway_native_sessions(self)`
- [apps/docs/content/en/user-guide/sessions.mdx:556-558](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/sessions.mdx?plain=1#L556-L558) `Inputs queued behind it run once it is discarded.`

<a id="c32"></a>**c32** (code or document). An answer that was finished but had not reached the chat app is sent after the restart, with a mark if it may be there twice. Hermes tries this up to 3 times and for 24 hours at most.

- [hermes_cli/config_defaults.py:2017-2020](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L2017-L2020) `"delivery_ledger": True,`
- [gateway/delivery_ledger.py:35-36](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/delivery_ledger.py?plain=1#L35-L36) `STALE_AFTER_SECONDS = 24 * 60 * 60`

<a id="c33"></a>**c33** (code or document). In the desktop app, in both terminal interfaces and over the API, the lost turn blocks the conversation until a person discards it. In the terminal interfaces, quitting counts as that when nobody else has the conversation open. A lost connection does not, and no such signal was found in the desktop app. A script in the classic terminal gets exit code 3.

- [gateway/session_unattended_unknown.py:15-16](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/session_unattended_unknown.py?plain=1#L15-L16) `Desktop, TUI and API turns keep the pause, where Retry / Discard live beside the lost turn.`
- [apps/docs/content/en/user-guide/sessions.mdx:541-545](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/sessions.mdx?plain=1#L541-L545) `refuses with exit code 3 and submits nothing.`
- [gateway/session_viewer_close.py:430-434](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/session_viewer_close.py?plain=1#L430-L434) `close is that decision, so the owner resolves it as Discard does`

<a id="c34"></a>**c34** (code or document, partly seen). An older part of the code goes on with interrupted chats by itself after a start. It leaves alone every conversation that has a row in the queue of messages, whatever the row's state. An ordinary message makes such a row, so in normal use this part has nothing to do.

- [gateway/run_restored_delivery.py:95-98](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/run_restored_delivery.py?plain=1#L95-L98) `if any(holds_admission(authority, entry.session_id) for authority in all_authorities(runner)):`
- [persistence/authority/admissions.py:513-514](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/persistence/authority/admissions.py?plain=1#L513-L514) ``` (any status when ``None``) ```
- [gateway/run_inbound.py:1358](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/run_inbound.py?plain=1#L1358-L1358) `return True, await admit_message(authority, event)`
- [chat-killed](runs/2027-01-02.json): the process died while it worked on a message from a chat app, a new one took over, and the person wrote again

<a id="c35"></a>**c35** (code or document). A plain stop signal, as a service manager sends it, gives the turns of chats no time of their own. They are interrupted at once if nothing else runs. If a scheduled job, a run over the API or a helper in the background is at work, the gateway first waits up to 30 seconds for it, and chats go on meanwhile.

- [hermes_cli/config_defaults.py:93-99](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L93-L99) `"restart_drain_timeout": 0,`
- [hermes_cli/config_defaults.py:93-99](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L93-L99) `"cron_drain_timeout": 30,`
- [gateway/run_shutdown.py:788-793](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/run_shutdown.py?plain=1#L788-L793) `or ((cron or api or delegations) and now < cron_deadline))`

<a id="c36"></a>**c36** (code or document). Before a planned stop the chats with work in hand are told that their task will be interrupted, and that Hermes will try to go on when they write again.

- [locales/en.yaml:1012](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/locales/en.yaml?plain=1#L1012-L1012) `Send any message after the restart and I'll try to resume where you left off.`
- [gateway/run_shutdown.py:976-981](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/run_shutdown.py?plain=1#L976-L981) `Send shutdown/restart notifications to active chats and home channels.`

<a id="c37"></a>**c37** (code or document, partly seen). After such a stop, or a forced restart, the next message in a chat carries a note to the model: the last turn was interrupted, the new message comes first, and a tool call without a result has an unknown effect. The note is left out if the break is more than 3600 seconds old.

- [gateway/run.py:1063-1067](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/run.py?plain=1#L1063-L1067) `(f"[System note: The previous turn was interrupted by {reason_phrase}; the gateway is now back online.`
- [gateway/run_turn_runner.py:1251](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/run_turn_runner.py?plain=1#L1251-L1251) `if resume_pending and (interruption_is_fresh or mark_is_fresh):`
- [gateway/run_shutdown.py:1694-1696](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/run_shutdown.py?plain=1#L1694-L1696) `# Mark resume_pending BEFORE interrupting so the next message auto-resumes`
- [hermes_cli/config_defaults.py:225-229](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L225-L229) `"gateway_auto_continue_freshness": 3600,`
- [break-note](runs/2027-01-02.json): Hermes was asked for the words of its note to the model after an interruption

<a id="c38"></a>**c38** (code or document). After a sudden death that note is not prepared for an ordinary chat message, unless a stop had already begun. The next start removes the mark of each turn whose row became unknown. What remains is the notice that the turn was lost, in the conversation and in the chat.

- [gateway/run_runtime.py:291-312](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/run_runtime.py?plain=1#L291-L312) `its marker is cleared rather than ledgered as a delivery the FIFO never committed.`

<a id="c39"></a>**c39** (code or document, partly seen). If a history still ends with tool calls that have no result, Hermes looks at which tools they were. If one may have changed something, the model is told that its effect is unknown. If all of them only read, the step is taken out of the copy. Sixteen tools count as only reading, and every other tool counts as one that may have changed something. After a sudden death in a chat this does not apply: there the notice of the lost turn follows the open call, the call is removed, and the model sees only the notice.

- [session_rules/recovery.py:21-25](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/session_rules/recovery.py?plain=1#L21-L25) `[Orphan recovery: this tool may have executed before Hermes stopped; its effect is UNKNOWN. Inspect current state before retrying.]`
- [session_rules/recovery.py:21-25](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/session_rules/recovery.py?plain=1#L21-L25) `return tool_name not in NO_EFFECT_TOOL_NAMES`
- [agent/compaction/assembly.py:1148](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/compaction/assembly.py?plain=1#L1148-L1148) `Stripping dangling unanswered read-only assistant(tool_calls) tail`
- [persistence/sqlite/authority/_admission_owner.py:197-200](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/persistence/sqlite/authority/_admission_owner.py?plain=1#L197-L200) `gets the same boundary (merged onto the call row, whose calls are then pruned).`
- [open-tool-calls](runs/2027-01-02.json): a history made by hand that ends with an unanswered tool call was made ready for the model

<a id="c40"></a>**c40** (code or document). An approval that was open when the gateway died is void. A few fixed phrases that confirm something drastic, such as confirm shutdown, also expire after 60 seconds: the model then finds a request to ask again in their place. Other words of consent stay in the history.

- [gateway/session_prompt_restore.py:25-26](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/session_prompt_restore.py?plain=1#L25-L26) `every approval of an earlier owner is invalidated`
- [agent/compaction/assembly.py:1174-1175](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/compaction/assembly.py?plain=1#L1174-L1175) `_DANGEROUS_CONFIRMATION_EXPIRY_SECONDS = 60.0`
- [agent/compaction/confirmation_quotes.py:10-14](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/compaction/confirmation_quotes.py?plain=1#L10-L14) `"yes, delete everything", "confirm wipe", "confirm factory reset",`
- [gateway/session_prompt_restore.py:24-26](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/session_prompt_restore.py?plain=1#L24-L26) `applied by its successor.`

<a id="c41"></a>**c41** (code or document). A chat whose turn was cut off by three stops or forced restarts in a row is set aside, and its next message starts a new conversation. A sudden death does not count for an ordinary chat message. A turn that completes, or a stop that does not cut it off, clears the count.

- [gateway/run.py:3355](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/run.py?plain=1#L3355-L3355) `_STUCK_LOOP_THRESHOLD = 3 # restarts while active before auto-suspend`
- [gateway/run_turn_persistence.py:171](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/run_turn_persistence.py?plain=1#L171-L171) `# Successful turn: clear the consecutive-restart stuck-loop counter`
- [gateway/run_shutdown.py:1904-1908](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/run_shutdown.py?plain=1#L1904-L1908) `# Only turns the drain could not finish count;`
- [gateway/run_runtime.py:291-312](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/run_runtime.py?plain=1#L291-L312) `its marker is cleared rather than ledgered as a delivery the FIFO never committed.`

<a id="c42"></a>**c42** (code or document). If no service is installed, the first client that needs a gateway starts one in the background. Nothing watches over that process, and starting it installs nothing. Setup offers to install a service, and its preset answer is yes.

- [hermes_cli/gateway_runtime.py:620-626](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/gateway_runtime.py?plain=1#L620-L626) `Never installs anything.`
- [hermes_cli/gateway_setup_service.py:50-54](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/gateway_setup_service.py?plain=1#L50-L54) `if prompt_yes_no(SERVICE_INSTALL_QUESTION, True):`

<a id="c43"></a>**c43** (code or document). Such a gateway ends itself after 600 seconds without clients and without work. It stays while a chat app is set up, a scheduled job can run, or a turn or a background command is open. The desktop app starts its gateway without this rule.

- [hermes_cli/config_defaults.py:2012](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L2012-L2012) `"unmanaged_idle_exit_seconds": 600,`
- [gateway/run_idle_exit.py:3-20](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/run_idle_exit.py?plain=1#L3-L20) `no runnable cron job and no kanban task the dispatcher must act on;`
- [gateway/run_idle_exit.py:3-20](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/run_idle_exit.py?plain=1#L3-L20) `Every probe fails CLOSED: an unreadable source counts as work, so the gateway stays up.`

<a id="c44"></a>**c44** (code or document). With an installed service the system brings the gateway back. On Linux systemd does so 5 seconds after an exit, without giving up. It leaves the gateway down after a stop that was asked for through systemd and after an exit for a broken configuration. On a Mac launchd does so after a failure but not after a clean exit.

- [hermes_cli/gateway_systemd_unit_text.py:67-79](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/gateway_systemd_unit_text.py?plain=1#L67-L79) `RestartSec=5`
- [hermes_cli/gateway_systemd_unit_text.py:67-79](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/gateway_systemd_unit_text.py?plain=1#L67-L79) `StartLimitIntervalSec=0`
- [hermes_cli/gateway_launchd.py:458-462](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/gateway_launchd.py?plain=1#L458-L462) `<key>SuccessfulExit</key>`

<a id="c45"></a>**c45** (code or document). Without a service a dead gateway comes back only when a client is open or is opened. The desktop app and the full-screen terminal interface, if open, start a new one by themselves, the latter up to 3 times a minute. So with no client open, scheduled jobs and chats stand still.

- [apps/shared/src/node/gateway-client.ts:123-130](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/shared/src/node/gateway-client.ts?plain=1#L123-L130) `export const OWNER_RECOVERY_LIMIT = 3`
- [hermes_cli/gateway_launchd_runtime.py:10-11](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/gateway_launchd_runtime.py?plain=1#L10-L11) `launchd never restarts the gateway`
- [apps/desktop/electron/local-gateway.ts:337-342](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/desktop/electron/local-gateway.ts?plain=1#L337-L342) `Forget the cached descriptor exactly once and re-run the canonical ensure;`

<a id="c46"></a>**c46** (code or document, partly seen). If the gateway is started more than 5 times within 120 seconds, each further start waits first: 10 seconds, then longer while starts keep coming. It slows the circle down and never gives up.

- [gateway/status.py:215-236](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/status.py?plain=1#L215-L236) `backoff = min(backoff_cap_s, 5.0 * (2 ** min(len(recent) - max_starts, 6)))`
- [hermes_cli/config_defaults.py:2108](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L2108-L2108) `"respawn_storm": {"max_starts": 5, "window_seconds": 120},`
- [many-starts](runs/2027-01-02.json): the gateway's count of its own starts was called for a gateway that dies one second after each start, with a clock that was moved on by each wait

<a id="c47"></a>**c47** (code or document, partly seen). A watchdog in a thread of its own asks the gateway's main loop for a sign of life every 30 seconds and gives it 10. After 3 misses in a row it ends the process with exit code 75, which asks a service for a new start. Every conversation in that gateway is cut off, not only the one at fault.

- [hermes_cli/config_defaults.py:2035-2045](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L2035-L2045) `"loop_watchdog_max_strikes": 3,`
- [gateway/shutdown_watchdog.py:225-275](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/shutdown_watchdog.py?plain=1#L225-L275) `base.kill_live_foreground_processes(now=True)`
- [loop-blocked](runs/2027-01-02.json): the loop that all conversations share was blocked; the probes were set to 0.3 seconds and 0.1 to answer, in place of 30 and 10

<a id="c48"></a>**c48** (code or document, partly seen). A turn that shows no sign of life for 600 seconds is aborted. Hermes looks every 15 seconds. Words from the model, a wait for its answer and any tool that is still running all count as life. So neither a tool that hangs nor a turn that is busy with useless work is caught by this.

- [hermes_cli/config_defaults.py:267](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L267-L267) `"turn_liveness": {"timeout_s": 600.0, "poll_s": 15.0},`
- [agent/turn_liveness.py:183-204](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_liveness.py?plain=1#L183-L204) `Turn made no progress for {int(snapshot.idle_seconds)}s; aborting to release the session.`
- [agent/tool_executor.py:917-920](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/tool_executor.py?plain=1#L917-L920) `agent._touch_activity(f"sequential tool running ({elapsed}s): {function_name}")`
- [limits](runs/2027-01-02.json): Hermes was asked for its limits with no settings file

<a id="c49"></a>**c49** (code or document). If the computer itself cannot reach the provider, a request to the model waits up to 360 minutes for the connection. If it comes back, the turn goes on. There is no such wait if a backup provider can be reached or a part of the answer was already shown.

- [hermes_cli/config_defaults.py:120](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L120-L120) `this machine can't reach the provider: wait, then continue.`
- [agent/turn_recovery_autorecover.py:363-366](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_recovery_autorecover.py?plain=1#L363-L366) `giving up the wait.`

<a id="c50"></a>**c50** (code or document, partly seen). On Linux and macOS a background command on the computer itself is not tied to the life of the gateway. If the gateway dies, the command can go on, and the next gateway finds it again. Under a systemd service this needs a scope of its own for the command, which systemd gives only in some set-ups. A planned stop, in contrast, kills background commands.

- [terminal_backends/process_registry_ownership.py:25-29](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/terminal_backends/process_registry_ownership.py?plain=1#L25-L29) `which re-adopts its jobs from the checkpoint after a crash`
- [gateway/run_shutdown.py:1560-1572](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/run_shutdown.py?plain=1#L1560-L1572) `_step("process_registry.kill_all", _kill_processes)`
- [terminal_backends/process_registry.py:712-721](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/terminal_backends/process_registry.py?plain=1#L712-L721) `session.systemd_unit = f"hermes-worker-{unit_suffix}.scope"`
- [commands-after-crash](runs/2027-01-02.json): two background commands, started through Hermes's registry and not under systemd, were running when their process was killed: one silent, one that printed a line every tenth of a second

<a id="c51"></a>**c51** (code or document, partly seen). The exit code of a command that was found again is not learned. Without a scope of its own under systemd no notice comes when it ends, even if one was asked for. With such a scope the notice still comes, but without a known exit code.

- [terminal_backends/process_registry.py:597-598](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/terminal_backends/process_registry.py?plain=1#L597-L598) `A completion is not queued here: recovery has no waitable handle, so it`
- [terminal_backends/process_registry.py:640-646](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/terminal_backends/process_registry.py?plain=1#L640-L646) `return session if session.systemd_unit else None`
- [commands-after-crash](runs/2027-01-02.json): two background commands, started through Hermes's registry and not under systemd, were running when their process was killed: one silent, one that printed a line every tenth of a second

<a id="c52"></a>**c52** (code or document, partly seen). The output of such a command goes into a pipe to the gateway that died. So a command that still prints something after that is likely to end at that moment.

- [terminal_backends/process_registry.py:818](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/terminal_backends/process_registry.py?plain=1#L818-L818) `output = open_output_log(log) if log else subprocess.PIPE`
- [terminal_backends/process_registry.py:787](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/terminal_backends/process_registry.py?plain=1#L787-L787) `A worker's pipe or PTY dies with the worker (the child's next write is SIGPIPE)`
- [commands-after-crash](runs/2027-01-02.json): two background commands, started through Hermes's registry and not under systemd, were running when their process was killed: one silent, one that printed a line every tenth of a second

<a id="c53"></a>**c53** (code or document). Helpers that worked in the background are not continued. Their outcome is reported as unknown, with what they had finished. Continuing them by itself is a setting that is off.

- [agent/subagents/background.py:347-352](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/subagents/background.py?plain=1#L347-L352) `Delegation owner exited before recording a terminal result; outcome unknown.`
- [hermes_cli/config_defaults.py:1300-1302](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L1300-L1302) `"auto_resume": False,`

<a id="c54"></a>**c54** (code or document). Each start looks whether the life before it ended without a clean exit. If so, it writes a warning to the log and a mark for the status page. A chat hears only that its turn was lost, and not why.

- [gateway/lifecycle_ledger.py:398-402](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/lifecycle_ledger.py?plain=1#L398-L402) `exited UNCLEANLY (no exit path ran`
- [gateway/memory_status.py:125](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/memory_status.py?plain=1#L125-L125) `status["last_boot_unclean"]`

<a id="c55"></a>**c55** (code or document). A chat app whose connection fails for a reason that may pass is tried again for ever: after 30 seconds, then with longer waits up to 300 seconds.

- [gateway/run.py:2885-2899](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/run.py?plain=1#L2885-L2899) `return min(30 * (2 ** (attempt - 1)), _RECONNECT_BACKOFF_CAP)`
- [gateway/run_adapters.py:740-741](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/run_adapters.py?plain=1#L740-L741) `forever (self-heal), non-retryable drop out.`

<a id="c56"></a>**c56** (code or document). Scheduled jobs are fired by a clock inside the gateway, every 60 seconds. If no gateway runs, no planned job that needs the model runs.

- [cron/scheduler_provider.py:542-544](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/cron/scheduler_provider.py?plain=1#L542-L544) `Default in-process 60s ticker;`
- [cron/scheduler_gateway_gate.py:22-23](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/cron/scheduler_gateway_gate.py?plain=1#L22-L23) `the gateway is not running, so agent jobs cannot fire;`

<a id="c57"></a>**c57** (code or document). Each run of a job is a new conversation. It does not see the chat that made the job, and of earlier runs only its own notes, or the last result if it is set up so. It has the persona and the saved memory, but no tool to ask the person, to send messages or to plan more jobs.

- [cron/scheduler.py:2355-2359](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/cron/scheduler.py?plain=1#L2355-L2359) `skip_memory=False,`
- [cron/scheduler.py:436-440](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/cron/scheduler.py?plain=1#L436-L440) `disabled = ["cronjob", "messaging", "clarify"]`
- [gateway/session_cron.py:131-132](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/session_cron.py?plain=1#L131-L132) `sid = local_session_id(authority.profile_id, actor.subject, request_id)`
- [cron/scheduler_prompt.py:440-446](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/cron/scheduler_prompt.py?plain=1#L440-L446) `# Durable per-job notepad;`

<a id="c58"></a>**c58** (code or document). A run of a job is ended after 600 seconds without any activity. A long run that stays active is not.

- [cron/scheduler.py:1874-1877](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/cron/scheduler.py?plain=1#L1874-L1877) `watchdog: default 600s, override HERMES_CRON_TIMEOUT, 0 = unlimited.`

<a id="c59"></a>**c59** (code or document, partly seen). If the gateway was away, a repeating job runs once for all the times it missed, however late that is. The other missed times are written down as missed. A one-time job that is more than 120 seconds late does not run and is written down as missed, unless it was set up to catch up.

- [cron/missed_runs.py:3-7](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/cron/missed_runs.py?plain=1#L3-L7) ``` ``true`` runs ONE catch-up for everything it missed ```
- [cron/jobs.py:118](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/cron/jobs.py?plain=1#L118-L118) `ONESHOT_GRACE_SECONDS = 120`
- [hermes_cli/config_defaults.py:1703](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L1703-L1703) `"catch_up_missed": True,`
- [cron/missed_runs.py:112-114](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/cron/missed_runs.py?plain=1#L112-L114) `job, missed - 1, first, "collapsed into one catch-up run", capped=capped))`
- [jobs-after-downtime](runs/2027-01-02.json): an hourly job was ten hours late and a one-time job five minutes late when the scheduler looked

<a id="c60"></a>**c60** (code or document, partly seen). The next time of a repeating job is written before the job runs. A run that had started and is cut off is not repeated: it is booked as failed or as unknown. A repeating job goes on at its next time. A one-time job has no next time and does not run again by itself.

- [cron/scheduler_tick.py:168-171](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/cron/scheduler_tick.py?plain=1#L168-L171) `# Advance next_run_at for recurring jobs FIRST, under the lock, before any execution`
- [cron/executions.py:561-562](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/cron/executions.py?plain=1#L561-L562) `Mark abandoned attempts unknown without scheduling retries`
- [cron/jobs.py:3143](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/cron/jobs.py?plain=1#L3143-L3143) `_oneshot_dispatch_limit_reached`
- [jobs-after-downtime](runs/2027-01-02.json): an hourly job was ten hours late and a one-time job five minutes late when the scheduler looked

<a id="c61"></a>**c61** (code or document). A job does not overlap itself. If its last run is still going, the new time is skipped. Different jobs run side by side, with no limit by default.

- [cron/scheduler.py:4131-4133](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/cron/scheduler.py?plain=1#L4131-L4133) `already running — skipping`
- [hermes_cli/config_defaults.py:1757-1759](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L1757-L1759) `"max_parallel_jobs": None,`

<a id="c62"></a>**c62** (code or document). A failed run is mostly not tried again. A repeating job is run again after 300, 900 and 1800 seconds if the model's service was down and never answered, and after 60 and 300 seconds if the database was locked before a tool had run. Not so if its own next time comes sooner, or if a script or a monitor belongs to it. If a login cannot be renewed because of a limit, and the provider says for how long, the job waits for that. A one-time job gets no second try by default.

- [cron/unreachable_retry.py:10-44](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/cron/unreachable_retry.py?plain=1#L10-L44) `RETRY_DELAYS_SECONDS: tuple[int, ...] = (300, 900, 1800)`
- [cron/unreachable_retry.py:10-44](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/cron/unreachable_retry.py?plain=1#L10-L44) `re-running cannot double a tool side effect`
- [cron/oneshot_retry.py:3-7](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/cron/oneshot_retry.py?plain=1#L3-L7) `so only a job that may run late gets one`
- [cron/quota_hold.py:3-10](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/cron/quota_hold.py?plain=1#L3-L10) `run's alert says the job is held;`
- [cron/unreachable_retry.py:49-52](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/cron/unreachable_retry.py?plain=1#L49-L52) `STORAGE_BUSY_RETRY_DELAYS_SECONDS: tuple[int, ...] = (60, 300)`
- [cron/quota_hold.py:40-43](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/cron/quota_hold.py?plain=1#L40-L43) ``` rate-limited ``AuthError`` carrying a wait hint. ```

<a id="c63"></a>**c63** (code or document, partly seen). A repeating job is not switched off because its runs fail. Hermes pauses a job when it is empty, or when it cannot tell what became of a run. The same error is reported again only after 6 hours, unless a run succeeded in between. From the 3rd failure in a row, a message that is sent also suggests a review.

- [cron/scheduler_prompt.py:536-546](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/cron/scheduler_prompt.py?plain=1#L536-L546) `Fail a run closed and pause the job`
- [cron/scheduler.py:147-173](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/cron/scheduler.py?plain=1#L147-L173) `This job has failed {streak} runs in a row — worth a review.`
- [hermes_cli/config_defaults.py:1778-1783](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L1778-L1783) `"failure_repeat_alert_hours": 6,`
- [cron/scheduler.py:3250-3260](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/cron/scheduler.py?plain=1#L3250-L3260) `paused with unverified admission`
- [job-keeps-failing](runs/2027-01-02.json): the hourly job was then marked as failed twelve times in a row

<a id="c64"></a>**c64** (code or document, partly seen). Where nobody can answer, as in a scheduled job, in hermes chat -q or after a webhook, a command that looks dangerous is refused at once. Most other commands run. A job or a webhook may also not push to the main branch or merge a pull request. A whole program for execute_code is refused there whatever it does, unless it runs in an isolated place.

- [hermes_cli/config_defaults.py:1583-1587](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L1583-L1587) `"cron_mode": "deny",`
- [approval/gate.py:1836-1843](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/approval/gate.py?plain=1#L1836-L1843) `for ctx in _unattended_contexts():`
- [approval/gate.py:1921-1936](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/approval/gate.py?plain=1#L1921-L1936) `# Nobody can approve arbitrary code in -q / cron / unattended sessions.`
- [hermes_cli/config_defaults.py:1562-1567](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L1562-L1567) `refuses gh pr merge, gh api writes, a push to main`
- [risky-command-in-a-job](runs/2027-01-02.json): a scheduled job wanted to run `rm -rf ./build`, and then `ls`

<a id="c65"></a>**c65** (code or document). The same rule holds in an ordinary chat for a turn that Hermes started itself: for the end of a background command, the result of a helper or a card on the task board.

- [approval/context.py:288-296](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/approval/context.py?plain=1#L288-L296) ``` so the turn resolves from ``approvals.unattended_mode`` like a webhook turn. ```

<a id="c66"></a>**c66** (code or document, partly seen). Where a person could answer, a dangerous command waits up to 300 seconds for approval and is then refused. Before a person is asked, a separate request to a model may let it through. Silence is never taken as yes.

- [hermes_cli/config_defaults.py:1580-1581](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L1580-L1581) `"mode": "smart",`
- [hermes_cli/config_defaults.py:1580-1581](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L1580-L1581) `"timeout": 300,`
- [approval/gate.py:1235-1236](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/approval/gate.py?plain=1#L1235-L1236) `Silence is not consent.`
- [unanswered](runs/2027-01-02.json): Hermes was asked how long it waits for a person, and a question was left unanswered for one second

<a id="c67"></a>**c67** (code or document). hermes -z, started by a person or a script, goes the other way: it approves what a dangerous command would normally be asked about, except for a fixed list that is always blocked and what the person has forbidden.

- [approval/gate.py:470-476](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/approval/gate.py?plain=1#L470-L476) `return unattended_turn() and not hermes_launched_turn()`

<a id="c68"></a>**c68** (code or document, partly seen). A question to the person waits 90 seconds. Then the turn goes on with a note that nobody answered, and the model decides. No default answer is chosen.

- [hermes_cli/config_defaults.py:202-205](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L202-L205) `# 90s: an unanswered question must not hold the turn (and the chat) for long.`
- [gateway/run_turn_runner_clarify_delivery.py:126-127](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/run_turn_runner_clarify_delivery.py?plain=1#L126-L127) `[user did not respond within {int(timeout / 60)}m]`
- [unanswered](runs/2027-01-02.json): Hermes was asked how long it waits for a person, and a question was left unanswered for one second

<a id="c69"></a>**c69** (code or document, partly seen). With /goal a separate request to a model judges the last answer after most turns. If the goal is not reached, Hermes sends the goal again and the next turn starts without the person. After 250 turns the goal pauses. While helpers are still at work, the judge waits for them.

- [hermes_cli/config_defaults.py:1307-1313](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L1307-L1313) `"max_turns": 250,`
- [hermes_cli/goals/manager.py:80](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/goals/manager.py?plain=1#L80-L80) `[Continuing toward your standing goal]`
- [goal-limit](runs/2027-01-02.json): a goal with a limit of three turns, whose judge always said that it was not reached

<a id="c70"></a>**c70** (code or document, partly seen). A goal also pauses after a turn that failed or gave no answer, when it needs the person, when the judge finds that it cannot be reached, when a check that the person added goes on failing, after 3 verdicts in a row that cannot be read, and when the judge's model fails for 5 turns in a row.

- [hermes_cli/goals/manager.py:1846-1853](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/goals/manager.py?plain=1#L1846-L1853) `paused_reason, notice = failed_turn_pause(failure)`
- [hermes_cli/goals/manager.py:48-53](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/goals/manager.py?plain=1#L48-L53) `DEFAULT_MAX_CONSECUTIVE_TRANSPORT_FAILURES = 5`
- [hermes_cli/goals/manager.py:1578-1582](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/goals/manager.py?plain=1#L1578-L1582) `quality gate still failing after`
- [goal-judge-away](runs/2027-01-02.json): a goal whose judge was answered with error 500 every time

<a id="c71"></a>**c71** (code or document). Of the work the judge reads at most 4000 characters of the last answer, its beginning and its end, and for a goal with several parts also short quotes from earlier answers. It sees neither the files nor the results of tools. A person can add commands that must succeed before the goal may count as reached.

- [hermes_cli/goals/manager.py:45-57](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/goals/manager.py?plain=1#L45-L57) `_JUDGE_RESPONSE_SNIPPET_CHARS = 4000`
- [hermes_cli/goals/manager.py:45-57](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/goals/manager.py?plain=1#L45-L57) `# Quality gates: deterministic shell commands that must pass before the judge may declare DONE.`
- [hermes_cli/goals/progress.py:44-49](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/goals/progress.py?plain=1#L44-L49) `Keep the conclusion as well as the headline of a long report.`

<a id="c72"></a>**c72** (code or document). A goal is stored in the database under the id of its conversation, so it is still there after a restart. Nothing was found that starts it again at once if its turn was cut off. The next message that gets an answer sets it going again.

- [hermes_cli/goals/manager.py:634](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/goals/manager.py?plain=1#L634-L634) `return f"goal:{session_id}"`

<a id="c73"></a>**c73** (code or document). /loop repeats a prompt in one conversation and pauses after 100 rounds unless told otherwise. A loop that was set in the classic terminal stops when a person quits that terminal. If the terminal was killed and the conversation is open elsewhere, the gateway goes on with it. For work without a person the authors' guide points to scheduled jobs.

- [hermes_cli/config_defaults.py:1318-1323](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L1318-L1323) `"max_ticks": 100,`
- [apps/docs/content/en/user-guide/features/loops.md:108](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/features/loops.md?plain=1#L108-L108) `A loop set from the classic CLI is fired by that CLI while it stays open.`
- [apps/docs/content/en/user-guide/features/loops.md:20](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/features/loops.md?plain=1#L20-L20) `use a [cron job](./cron.md) instead.`

<a id="c74"></a>**c74** (code or document). By default a turn has no limit on requests to the model and none on its length in time.

- [hermes_cli/config_defaults.py:58-67](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L58-L67) `# Turn cap. null = unlimited (default; caps caused silent mid-task truncation).`
- [hermes_cli/config_defaults.py:58-67](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L58-L67) `"run_budget_seconds": None,`

<a id="c75"></a>**c75** (code or document). In one turn the model can call the web search at most 50 times, and once 50 helpers were started it can start no more. Searches by a script that it runs are not counted.

- [hermes_cli/config_defaults.py:540-543](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L540-L543) `"max_subagents": 50,`
- [tools/code_execution_rpc.py:63](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/code_execution_rpc.py?plain=1#L63-L63) `handle_function_call`

<a id="c76"></a>**c76** (code or document). Hermes does not know what a conversation cost. A filter by cost was removed for that reason, and no limit on money for requests to the model was found.

- [hermes_cli/session_filters.py:94-100](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/session_filters.py?plain=1#L94-L100) `was removed because Hermes cannot know what a session cost.`

<a id="c77"></a>**c77** (code or document). A background command wakes the conversation at its end if the model asked for that when it started the command. Hermes also arranges it for a command that it put into the background itself, because its time limit was too long for the foreground.

- [tools/terminal_tool.py:1858-1859](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/terminal_tool.py?plain=1#L1858-L1859) `one notification on exit; use it for anything that ends (builds, tests, deploys), or the job runs silently.`
- [tools/terminal_tool.py:1778-1784](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/terminal_tool.py?plain=1#L1778-L1784) `Promotion implies notify_on_complete`

<a id="c78"></a>**c78** (code or document). hermes pause holds new jobs, tasks on the board, loops and messages from people, but not requests over the API. Work that is already running goes on. By the code, a goal that is under way is not held either: its next turn still starts. A goal that waits for something is held.

- [agent/estop.py:3-6](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/estop.py?plain=1#L3-L6) `in-flight work is never killed.`
- [gateway/run_goals_wakeup.py:146-152](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/run_goals_wakeup.py?plain=1#L146-L152) `The wake's turn bypasses the inbound estop gate`
- [gateway/run_inbound.py:300-306](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/run_inbound.py?plain=1#L300-L306) `if is_internal:`

<a id="c79"></a>**c79** (code or document). On an installation from source, Hermes does not update itself unasked. It looks for a new version, says so, and waits until somebody starts the update.

- [hermes_cli/config_defaults.py:2252-2253](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L2252-L2253) `# Passive version/banner checks only;`

<a id="c80"></a>**c80** (code or document). An official copy of the source with no channel chosen gets the latest stable release, and only moves forward.

- [hermes_cli/update_channel.py:394](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/update_channel.py?plain=1#L394-L394) `return CHANNEL_STABLE if _tracks_official_origin(root) else CHANNEL_MAIN`
- [hermes_cli/update_channel.py:431-434](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/update_channel.py?plain=1#L431-L434) `so it only moves forward`

<a id="c81"></a>**c81** (code or document, partly seen). A restart for an update waits until nothing is at work: no turn, no helper, no background command whose end was to be reported. Turns that show no activity for a long time do not count. Other background commands are not waited for and are ended by the restart. Meanwhile the gateway goes on serving, new turns included. No time limit ends this wait. Every 1800 seconds it only writes a warning.

- [gateway/restart_when_idle.py:10-14](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/restart_when_idle.py?plain=1#L10-L14) `nothing is refused while work is in flight, the restart`
- [gateway/restart_when_idle.py:231-237](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/restart_when_idle.py?plain=1#L231-L237) `live work is NOT interrupted (only a forced`
- [hermes_cli/config_defaults.py:100-105](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L100-L105) `"restart_after_turn_timeout": 1800,`
- [gateway/restart_when_idle.py:59-61](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/restart_when_idle.py?plain=1#L59-L61) `Background processes whose completion will start a new turn: a live notify watcher`
- [restart-waits](runs/2027-01-02.json): Hermes's wait for a quiet moment ran against a count of work made up here, which stayed at one for ten times the configured interval and then fell to none

<a id="c82"></a>**c82** (code or document, partly seen). The updater itself does not wait for ever. On Linux and macOS it waits 1885 seconds by default. If a gateway is still busy then, it changes the files while the old process runs on. That process restarts at its first quiet moment. Some gateways have a separate listener process, and for those the updater gives up instead.

- [hermes_cli/update_cmd_posix_pause.py:809-813](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/update_cmd_posix_pause.py?plain=1#L809-L813) `For legacy gateways the pause is protection, not a gate.`
- [hermes_cli/update_cmd_posix_pause.py:1188](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/update_cmd_posix_pause.py?plain=1#L1188-L1188) `Could not pause every gateway ({exc}); restarting them, the update continues without the pause`
- [gateway/restart.py:380-391](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/restart.py?plain=1#L380-L391) `return _seconds(after_turn_timeout) + resolve_systemd_timeout_stop_sec(drain_timeout, cron_drain_timeout) + _seconds(headroom)`
- [hermes_cli/update_cmd_posix_pause.py:675-690](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/update_cmd_posix_pause.py?plain=1#L675-L690) `takes it at its first idle moment`
- [limits](runs/2027-01-02.json): Hermes was asked for its limits with no settings file

<a id="c83"></a>**c83** (code or document). Before an update Hermes copies its settings and data. Going back to an older version is not supported once the new gateway has written to the database, except by putting such a copy back.

- [hermes_cli/config_defaults.py:2260-2263](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L2260-L2263) `"pre_update_backup": "quick",`
- [apps/docs/content/en/getting-started/updating.md:293](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/getting-started/updating.md?plain=1#L293-L293) ``` Rolling back is unsupported once the new gateway has written `state.db`. ```

<a id="c84"></a>**c84** (code or document). A gateway can tell that the files no longer match the code it started with. It then refuses to change the model and leaves plugins alone. It goes on with ordinary turns.

- [gateway/code_skew.py:3-8](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/code_skew.py?plain=1#L3-L8) ``` The gateway's ``sys.modules`` is frozen at boot. ```
- [gateway/slash_commands_model.py:53-58](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/slash_commands_model.py?plain=1#L53-L58) `Refuse a model switch when the gateway is running stale code`

<a id="c85"></a>**c85** (code or document). Before a file moves, the new code is checked: the syntax of the files that Hermes needs to start, its age and whether it fits the stored data. If a check fails, nothing changes. None of this shows whether the new code works well.

- [hermes_cli/update_cmd.py:1225-1265](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/update_cmd.py?plain=1#L1225-L1265) `No update was applied; your install is unchanged.`

<a id="c86"></a>**c86** (code or document, partly seen). Notes are saved before the first file moves. If the update dies while the files move, the next start puts the old files back. If it dies later, a later start finishes it.

- [hermes_cli/update_cmd_commit.py:3-10](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/update_cmd_commit.py?plain=1#L3-L10) `Before git (or the ZIP swap) writes the first file of the new code, three things are durable:`
- [hermes_cli/main.py:28-29](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/main.py?plain=1#L28-L29) `if _early_recovery_mod.restore_interrupted_pull():`
- [update-killed](runs/2027-01-02.json): a small checkout stood in for Hermes's own; the process died after Hermes's marker was written and one of two files had moved

<a id="c87"></a>**c87** (code or document). Once the files have moved, the files needed to start are checked again, and if one is broken the old version comes back. After that a step that fails, such as installing a dependency or restarting a gateway, does not make the update fail. It is reported as work that is still owed. The one exception is a person's own changes that could not be put back.

- [hermes_cli/update_completion.py:403-410](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/update_completion.py?plain=1#L403-L410) `No step failure fails the update (contract C3).`
- [hermes_cli/update_cmd.py:917-919](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/update_cmd.py?plain=1#L917-L919) `Post-pull syntax guard: roll back to *pre_pull_sha*`

<a id="c88"></a>**c88** (code or document). If the updater is killed after it stopped the gateways, they stay down until somebody runs another hermes command.

- [hermes_cli/update_pause_record.py:1164-1175](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/update_pause_record.py?plain=1#L1164-L1175) `Start-of-run recovery: resume every orphaned pause.`

<a id="c89"></a>**c89** (code or document). If a person changed Hermes's source, an update in a terminal first asks whether to keep the changes. Yes puts them aside and back after the update, and no deletes them. In a chat they are put aside first and, without an answer, stay aside. The desktop app leaves them aside. If they break the new code, they stay aside too.

- [hermes_cli/update_cmd_stash.py:815-817](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/update_cmd_stash.py?plain=1#L815-L817) `syntax_ok, failing_path, syntax_error = _validate_python_files_syntax(cwd, restored_python)`
- [hermes_cli/update_cmd_stash.py:697-718](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/update_cmd_stash.py?plain=1#L697-L718) ``` Interactive gate; a remote ``input_fn`` defaults to No ```
- [hermes_cli/update_cmd.py:1519-1521](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/update_cmd.py?plain=1#L1519-L1521) `never re-apply the autostash`
- [hermes_cli/update_cmd_stash.py:194](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/update_cmd_stash.py?plain=1#L194-L194) `(n deletes them now)`

<a id="c90"></a>**c90** (code or document). Plugins that came from the catalog or from Git update themselves. A running gateway looks every 24 hours and installs new versions without asking. It holds one back for several reasons: it would add tools or other access, it needs a newer Hermes, the safety scan of a plugin from Git raises a doubt, or a person fixed the version.

- [hermes_cli/config_defaults.py:1618-1632](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L1618-L1632) `"auto_apply": True,`
- [hermes_cli/config_defaults.py:1618-1632](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L1618-L1632) `"auto_update_check_hours": 24,`
- [hermes_cli/plugins_auto_update.py:87-92](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/plugins_auto_update.py?plain=1#L87-L92) `when the candidate adds tools, hooks, capabilities or`
- [hermes_cli/plugins_auto_update.py:163-167](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/plugins_auto_update.py?plain=1#L163-L167) `Git update) or a caution scan of a git update is NOT accepted on the user's behalf`
- [hermes_cli/plugins_cadence.py:248-254](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/plugins_cadence.py?plain=1#L248-L254) `held_for_newer_hermes(r)`

<a id="c91"></a>**c91** (code or document). After some answers a hidden copy of the agent reads the conversation again and may write memories and skills. It asks nobody first, but a memory it wants to change or remove waits for the person. If it saved something, the person sees one line afterwards. The running conversation is not changed. Scheduled jobs have no such review.

- [agent/background_review.py:1-6](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/background_review.py?plain=1#L1-L6) `the main conversation and prompt cache are never touched.`
- [agent/turn_finalizer.py:625-634](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_finalizer.py?plain=1#L625-L634) `# Background memory/skill review runs AFTER delivery`
- [hermes_cli/config_defaults.py:1228](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L1228-L1228) `"write_approval": False,`
- [tools/memory_tool.py:187-189](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/memory_tool.py?plain=1#L187-L189) `are never applied unattended.`
- [cron/scheduler.py:2359](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/cron/scheduler.py?plain=1#L2359-L2359) `skip_background_review=True`

<a id="c92"></a>**c92** (code or document). The copy looks for memories after every 10 messages of a person, and in a short conversation together with skills. It looks for skills after about 10 rounds of tools, earlier in a short conversation with a clear sign, and later in a long one without.

- [hermes_cli/config_defaults.py:1232](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L1232-L1232) `"nudge_interval": 10,`
- [agent/agent_init.py:1174-1177](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/agent_init.py?plain=1#L1174-L1177) `agent._skill_nudge_interval = int(_agent_cfg.get("skills", {}).get("creation_nudge_interval", 10))`
- [agent/review_signals.py:95-124](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/review_signals.py?plain=1#L95-L124) `if iterations >= interval * (1 if short else _QUIET_INTERVAL_FACTOR):`
- [agent/review_signals.py:72-73](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/review_signals.py?plain=1#L72-L73) `so the skill review of a short conversation looks at both.`

<a id="c93"></a>**c93** (code or document). Skills that the hidden copy made are put into an archive when they were not used for 30 days. They can be taken back. Skills written in the conversation itself, pinned ones and those that a job uses are left alone. By default no model checks whether a skill is still right.

- [hermes_cli/config_defaults.py:1406-1413](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L1406-L1413) `"archive_after_days": 30,`
- [agent/curator.py:3-7](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/curator.py?plain=1#L3-L7) `never delete, only archive (recoverable)`
- [tools/skill_usage.py:589-591](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/skill_usage.py?plain=1#L589-L591) `without handing them to autonomous curation`

<a id="c94"></a>**c94** (code or document, partly seen). A conversation in use is made shorter when it fills 75% of the model's window, if the window is under 512,000 tokens, and 50% from there on. Room that is reserved for the answer is taken off the window first. With a ChatGPT subscription most current models start at 85%. The setting itself says 0.50.

- [agent/compaction/policy.py:35](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/compaction/policy.py?plain=1#L35-L35) `_SMALL_WINDOW, _SMALL_WINDOW_RATIO = 512_000, 0.75`
- [hermes_cli/config_defaults.py:556-558](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L556-L558) `"threshold": 0.50,`
- [agent/compaction/output_reservation.py:3](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/compaction/output_reservation.py?plain=1#L3-L3) ``` The compaction trigger is ``threshold x (window - reserved output)`` ```
- [agent/auxiliary_client.py:609-611](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/auxiliary_client.py?plain=1#L609-L611) `_CODEX_GPT54_GPT55_COMPACTION_THRESHOLD = 0.85`
- [agent/compaction/context_compressor.py:921](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/compaction/context_compressor.py?plain=1#L921-L921) `models under 512K trigger at >= 75%.`
- [triggers](runs/2027-01-02.json): Hermes's compressor was asked at how many tokens it starts and how many it keeps word for word, for several windows
- [shortened](runs/2027-01-02.json): a talk with long answers went on until Hermes made it shorter; the window was 128,000 tokens

<a id="c95"></a>**c95** (code or document). A chat that a person left alone can be made shorter earlier, from half of that size, when Hermes stops keeping it in the provider's cache. There is no setting for this alone. Old results of tools are moved to files earlier too, once the cache has run out.

- [agent/prompt_cache_lifecycle/edge.py:12-17](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/prompt_cache_lifecycle/edge.py?plain=1#L12-L17) `COMPACT_CONTEXT_FRACTION = 0.5`
- [agent/compaction/stubs.py:128-129](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/compaction/stubs.py?plain=1#L128-L129) `# Reclaim gate on an already-expired provider cache: there is no cache break to amortize.`
- [gateway/run_watchers.py:165-168](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/run_watchers.py?plain=1#L165-L168) `automatic`

<a id="c96"></a>**c96** (code or document). Hermes looks at the size at the start of a turn, before each request and after each round of tools, so a conversation can be made shorter in the middle of a task. After 3 tries without a proven success it stops trying in that stage of the turn.

- [agent/compaction/turn/pre_api.py:1](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/compaction/turn/pre_api.py?plain=1#L1-L1) `The compaction gate before each API request:`
- [agent/compaction/turn/post_tool.py:1](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/compaction/turn/post_tool.py?plain=1#L1-L1) `Compaction after a round of tool results, before the next model call.`
- [hermes_cli/config_defaults.py:578](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L578-L578) `"max_attempts": 3,`
- [agent/turn_usage.py:565-578](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_usage.py?plain=1#L565-L578) `compression_attempts = 0`

<a id="c97"></a>**c97** (code or document, partly seen). First, old and long results of tools are moved to files, and one line that names the file takes the place of each. The last 20 messages and the turn at work are mostly spared. If that alone brings the conversation under the limit, no summary is put in.

- [agent/compaction/turn/projection.py:20-23](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/compaction/turn/projection.py?plain=1#L20-L23) `running turn kept), committed only when the projected request re-measures under the threshold.`
- [agent/compaction/stubs.py:647-654](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/compaction/stubs.py?plain=1#L647-L654) ``` its full original written to ``cache/pruned/`` first and its stub names the file; ```
- [hermes_cli/config_defaults.py:572](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L572-L572) `"protect_last_n": 20,`
- [tool-output-moved](runs/2027-01-02.json): the model read one file of about 40,000 characters in each turn, until a request was smaller than the one before it

<a id="c98"></a>**c98** (code or document, partly seen). Otherwise the older part is replaced by a summary. The main model writes it, unless another one is set.

- [agent/auxiliary_client.py:4370](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/auxiliary_client.py?plain=1#L4370-L4370) `main model, regardless of provider type`
- [apps/docs/content/en/user-guide/configuration.mdx:1360](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/configuration.mdx?plain=1#L1360-L1360) `Uses your main provider and main model.`
- [shortened](runs/2027-01-02.json): a talk with long answers went on until Hermes made it shorter; the window was 128,000 tokens

<a id="c99"></a>**c99** (code or document, partly seen). The newest part is kept. The aim is 2.5% of the window, but at least 10,000 and at most 25,000 tokens. Whole messages can take it to one and a half times that, and a large result of a tool or a long last message further. The first 3 messages stay the first time and are summarised the next time.

- [agent/compaction/policy.py:91-95](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/compaction/policy.py?plain=1#L91-L95) `window_term = min(_TAIL_CAP, int(context_length * 0.025))`
- [agent/compaction/policy.py:37](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/compaction/policy.py?plain=1#L37-L37) `_TAIL_FLOOR, _TAIL_CAP = 10_000, 25_000`
- [hermes_cli/config_defaults.py:618](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L618-L618) `"protect_first_n": 3,`
- [agent/compaction/attempt.py:1170](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/compaction/attempt.py?plain=1#L1170-L1170) `decayed to 0 once the session has been compressed so early turns don't fossilize.`
- [agent/compaction/policy.py:89-90](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/compaction/policy.py?plain=1#L89-L90) `2.5% of the window clamped to`
- [agent/compaction/_tail_limits.py:25-26](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/compaction/_tail_limits.py?plain=1#L25-L26) `required anchors and atomic tool groups may still exceed it.`
- [triggers](runs/2027-01-02.json): Hermes's compressor was asked at how many tokens it starts and how many it keeps word for word, for several windows
- [after-shortening](runs/2027-01-02.json): the next request after that; two todo items had been put into the store by hand
- [shortened-twice](runs/2027-01-02.json): the same talk went on until it was made shorter a second time

<a id="c100"></a>**c100** (code or document). The model that writes the summary is given at most 160,000 characters of the old part, an earlier summary among them. A longer part is thinned out first.

- [agent/compaction/context_compressor.py:193](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/compaction/context_compressor.py?plain=1#L193-L193) `_SUMMARY_INPUT_MAX_CHARS = 160_000`

<a id="c101"></a>**c101** (code or document, partly seen). Code adds things that the summary could lose: the person's own messages up to 24,000 characters, with long ones cut, exact names and paths, how to look up the rest, and the unfinished items of the todo list.

- [agent/compaction/skills.py:134-139](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/compaction/skills.py?plain=1#L134-L139) `_LEAN_USER_MESSAGES_BUDGET_CHARS = 24_000`
- [agent/compaction/skills.py:134-139](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/compaction/skills.py?plain=1#L134-L139) `_LEAN_RECOVERY_HEADING = "## Context Recovery"`
- [agent/compaction/anchors.py:89](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/compaction/anchors.py?plain=1#L89-L89) `_LEAN_ANCHOR_BUDGET_CHARS = 7_000`
- [agent/compaction/conversation_compression.py:855-857](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/compaction/conversation_compression.py?plain=1#L855-L857) `todo_snapshot = agent._todo_store.format_for_injection()`
- [after-shortening](runs/2027-01-02.json): the next request after that; two todo items had been put into the store by hand

<a id="c102"></a>**c102** (code or document, partly seen). The next time, the old summary is rewritten together with what came after it. From the 2nd time on the person is warned in the terminal that accuracy may drop, and is advised to start anew. In chat apps this warning is held back. Nothing forces a new start.

- [agent/compaction/summary.py:1361-1363](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/compaction/summary.py?plain=1#L1361-L1363) `You are updating a context compaction summary.`
- [agent/compaction/conversation_compression.py:1059-1061](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/compaction/conversation_compression.py?plain=1#L1059-L1061) `Session compressed {count} times — accuracy may degrade. Consider /new to start fresh.`
- [gateway/run.py:106](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/run.py?plain=1#L106-L106) `compressed\s+\d+\s+times`
- [shortened-twice](runs/2027-01-02.json): the same talk went on until it was made shorter a second time

<a id="c103"></a>**c103** (code or document, partly seen). The summary tells the model that it is a record, that open work still stands, and that the newest message of the person leads.

- [session_rules/turns.py:309-316](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/session_rules/turns.py?plain=1#L309-L316) `[CONTEXT COMPACTION — REFERENCE ONLY] Earlier turns of this conversation were condensed into the summary`
- [after-shortening](runs/2027-01-02.json): the next request after that; two todo items had been put into the store by hand

<a id="c104"></a>**c104** (code or document, partly seen). The model can find what was summarised with the tool session_search. The summary tells it how, but it must do so itself.

- [persistence/sqlite/conversation/_store/search.py:269](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/persistence/sqlite/conversation/_store/search.py?plain=1#L269-L269) `where.append("(m.active = 1 OR m.compacted = 1)")`
- [old-words-found](runs/2027-01-02.json): session_search was asked for a word of an answer that was no longer in the request

<a id="c105"></a>**c105** (code or document, partly seen). If the summary fails because of an error such as 500, a request that timed out, a broken connection, refused access or used-up credit, or if it comes back empty or cut off, nothing is cut, and the turn goes on with the full history. If the provider says that it is overloaded, nothing is cut the first two times. The third time in a row the older part is taken out.

- [agent/compaction/summary.py:286-330](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/compaction/summary.py?plain=1#L286-L330) `Summary generation failed with a provider server error — aborting compression.`
- [agent/compaction/summary.py:334](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/compaction/summary.py?plain=1#L334-L334) `_CONSECUTIVE_OVERLOAD_ABORT_ESCALATION = 3`
- [agent/compaction/summary.py:1481-1483](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/compaction/summary.py?plain=1#L1481-L1483) `elif kind.server_error and not kind.timeout:`
- [agent/error_classifier.py:1270-1271](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/error_classifier.py?plain=1#L1270-L1271) `extra["transport"] = "timeout"`
- [agent/compaction/summary.py:1467-1468](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/compaction/summary.py?plain=1#L1467-L1468) `self._last_summary_network_failure = True`
- [summary-server-error](runs/2027-01-02.json): the request for the summary was answered with error 500
- [summary-no-answer](runs/2027-01-02.json): the request for the summary ended with the error that the provider's library raises when no answer comes in time

<a id="c106"></a>**c106** (code or document, partly seen). If it fails because of a rate limit or with one of the errors 502 and 504, the older part is taken out all the same. So it is when Hermes's own time limit for the summary runs out again, or runs out when the conversation no longer fits. A record that code puts together takes its place, of at most 8,000 characters plus much of the person's own words and exact names. In the terminal the person is told. In chat apps the warning is held back. A setting turns this off.

- [hermes_cli/config_defaults.py:622](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L622-L622) `"abort_on_summary_failure": False,`
- [agent/compaction/summary.py:175](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/compaction/summary.py?plain=1#L175-L175) `_FALLBACK_SUMMARY_MAX_CHARS = 8_000`
- [agent/compaction/summary.py:462](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/compaction/summary.py?plain=1#L462-L462) `timeout=stall or status in {408, 429, 502, 504}`
- [gateway/run.py:86-87](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/run.py?plain=1#L86-L87) `compression\s+summary\s+failed`
- [agent/compaction/persistence/locks.py:1386](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/compaction/persistence/locks.py?plain=1#L1386-L1386) `escalate_deterministic = request_exceeds_window or _prior_timeout_failures(telemetry_agent) >= 1`
- [summary-rate-limit](runs/2027-01-02.json): the request for the summary was answered with error 429
- [summary-gateway-timeout](runs/2027-01-02.json): the request for the summary was answered with error 504

<a id="c107"></a>**c107** (code or document, partly seen). A refusal in words can become the summary. Hermes takes an answer without an explicit mark for a refusal only if its first 400 characters also speak of the summary or a checkpoint. Otherwise it is stored, and nobody is told that something went wrong.

- [agent/compaction/summary.py:340-359](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/compaction/summary.py?plain=1#L340-L359) `return any(term in normalized[:400].casefold() for term in ("summar", "checkpoint"))`
- [summary-refusal](runs/2027-01-02.json): the model answered the request for the summary with a refusal in words

<a id="c108"></a>**c108** (code or document). Before a turn that the gateway runs there is one more look: at 85% of the window or at 5000 messages. It holds the message back for about 10 seconds at most, and the summary is finished in the background if needed.

- [gateway/run_turn_hygiene.py:265](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/run_turn_hygiene.py?plain=1#L265-L265) `threshold_pct=0.85, compression_enabled=True,`
- [hermes_cli/config_defaults.py:592-604](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L592-L604) `"hygiene_hard_message_limit": 5000,`
- [hermes_cli/config_defaults.py:592-604](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L592-L604) `"hygiene_max_turn_hold_seconds": 10,`
- [apps/docs/content/en/developer-guide/context-compression-and-caching.md:89](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/developer-guide/context-compression-and-caching.md?plain=1#L89-L89) `Fixed at 85% of model context length`

<a id="c109"></a>**c109** (code or document). If the provider itself says that the request is too long, Hermes shortens and sends again, up to 3 times. If nothing helps, a conversation in a chat app is replaced by a new one, unless the person had just changed to a smaller model. The unanswered message may run once more there if nothing had been done yet. In the desktop app, in the terminal and over the API the conversation is kept.

- [hermes_cli/config_defaults.py:578](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L578-L578) `"max_attempts": 3,`
- [gateway/run_turn_persistence.py:519](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/run_turn_persistence.py?plain=1#L519-L519) `A local chat (Desktop, TUI, CLI) is one its user can carry on with`
- [locales/en.yaml:966](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/locales/en.yaml?plain=1#L966-L966) `Session auto-reset — the conversation exceeded the maximum context size and could not be compressed further.`
- [gateway/run_turn_persistence.py:519-523](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/run_turn_persistence.py?plain=1#L519-L523) `A messaging chat stays only when a person's switch to`
- [gateway/run_turn_persistence.py:537-538](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/run_turn_persistence.py?plain=1#L537-L538) `never when the turn already acted (a tool ran)`

<a id="c110"></a>**c110** (code or document). If 2 shortenings in a row do not bring the conversation under the limit, Hermes stops trying by itself and looks again after 300 seconds, or at once if the provider refuses the request as too long.

- [agent/compaction/guard.py:24](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/compaction/guard.py?plain=1#L24-L24) `INEFFECTIVE_BREAKER_STRIKES = 2`
- [agent/compaction/context_compressor.py:891](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/compaction/context_compressor.py?plain=1#L891-L891) `_ANTI_THRASH_RECOVERY_SECONDS = 300.0`

<a id="c111"></a>**c111** (code or document, partly seen). Near the limit the summary is written ahead in the background, so that the person often need not wait for it later. It can also be written in vain.

- [hermes_cli/config_defaults.py:651](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L651-L651) `"prepare_ahead": True,`
- [agent/compaction/modes/prepared.py:65](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/compaction/modes/prepared.py?plain=1#L65-L65) `PREPARE_BAND_RATIO = 0.12`
- [tool-output-moved](runs/2027-01-02.json): the model read one file of about 40,000 characters in each turn, until a request was smaller than the one before it

<a id="c112"></a>**c112** (code or document). With a ChatGPT subscription OpenAI's server makes the conversation shorter, in a form that Hermes cannot read. Hermes's own way is the fallback.

- [hermes_cli/config_defaults.py:636](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L636-L636) `"codex_responses_native": "auto",`
- [agent/compaction/modes/native.py:5](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/compaction/modes/native.py?plain=1#L5-L5) `Official Codex OAuth tries every model by default.`

<a id="c113"></a>**c113** (code or document, partly seen). The guide for developers works out the limit for a window of 200,000 tokens as 100,000. The code gives 150,000 if no room is reserved for the answer.

- [apps/docs/content/en/developer-guide/context-compression-and-caching.md:591](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/developer-guide/context-compression-and-caching.md?plain=1#L591-L591) `threshold_tokens = 200,000 × 0.50 = 100,000`
- [agent/compaction/policy.py:150](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/compaction/policy.py?plain=1#L150-L150) `if resolved_window < _SMALL_WINDOW:`
- [triggers](runs/2027-01-02.json): Hermes's compressor was asked at how many tokens it starts and how many it keeps word for word, for several windows

<a id="c114"></a>**c114** (code or document, partly seen). The prompt holds the day on which the conversation started, and no time. A line with today's date is added when the prompt is built anew on a later day. Midnight does not cause that. In chat apps a time on each message can be switched on. Some bot chats get no date at all.

- [agent/system_prompt.py:613-623](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/system_prompt.py?plain=1#L613-L623) `Today's date (as of the last context rebuild)`
- [gateway/run.py:1210](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/run.py?plain=1#L1210-L1210) `True when gateway.message_timestamps.enabled is opted in (default OFF: changes what the model sees).`
- [date-lines](runs/2027-01-02.json): the date lines of the prompt were built today for a conversation whose id says 1 January 2026

<a id="c115"></a>**c115** (code or document). In a code folder the prompt also has a picture of the state of git, but not in chat apps. It is taken once for a conversation and a folder, and it is repeated even when the prompt is built anew.

- [agent/system_prompt.py:814-831](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/system_prompt.py?plain=1#L814-L831) `repo that moved and defeats the keep-prompt fast path.`
- [agent/coding_context.py:29](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/coding_context.py?plain=1#L29-L29) `messaging platforms are deliberately absent.`

<a id="c116"></a>**c116** (code or document, seen). If a file changed after the model read it, write_file is refused until the model reads it again. A small edit with patch goes through with a warning.

- [tools/builtin/files/state.py:320](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/builtin/files/state.py?plain=1#L320-L320) `was modified since you last read it`
- [tools/builtin/files/guards.py:803](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/builtin/files/guards.py?plain=1#L803-L803) `Refusing to overwrite {filepath}: {reason}`
- [tools/builtin/files/tool.py:1318](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/builtin/files/tool.py?plain=1#L1318-L1318) `result_dict["_warning"] = " | ".join(stale_warnings)`
- [file-changed](runs/2027-01-02.json): a person changed the file after the model had read it, in the same turn

<a id="c117"></a>**c117** (code or document, partly seen). When a turn ends, most of this knowledge goes, if commands run on the computer itself. A patch in the next turn to a file that a person changed in between gets no warning. The refusal to replace the whole file stays.

- [agent/chat_completion_helpers.py:2200](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/chat_completion_helpers.py?plain=1#L2200-L2200) `Per-turn VM + browser cleanup for a task.`
- [tools/builtin/files/tool.py:443](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/builtin/files/tool.py?plain=1#L443-L443) `_read_tracker.pop(task_id, None)`
- [tools/builtin/files/state.py:422](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/builtin/files/state.py?plain=1#L422-L422) `carried.update({path: view.version for path, view in self._views.get(key, {}).items()`
- [file-changed-next-turn](runs/2027-01-02.json): the same, but the turn of the reading had ended

<a id="c118"></a>**c118** (code or document). No note tells the model by itself that a person or another program changed a file it read. It learns that when it reads or writes the file. Only changes made by its own helpers are reported.

- [agent/turn_context.py:1180-1195](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_context.py?plain=1#L1180-L1195) `consume_surface_switch_note(agent), consume_skills_index_note(agent),`
- [agent/subagents/child_run.py:1359](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/subagents/child_run.py?plain=1#L1359-L1359) `[NOTE: subagent modified files the parent previously read — re-read before editing:`

<a id="c119"></a>**c119** (code or document, partly seen). If the model reads the same part of an unchanged file a second time in the same turn, it gets a short note that nothing changed in place of the text. A third time without other tools in between gives an error that tells it to stop. In a later turn, or after the conversation was shortened, it gets the full text again.

- [tools/builtin/files/guards.py:762](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/builtin/files/guards.py?plain=1#L762-L762) `File unchanged since last read.`
- [tools/builtin/files/tracking.py:248](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/builtin/files/tracking.py?plain=1#L248-L248) `# Reads and searches may need to recover results removed by compaction.`
- [tools/builtin/files/tool.py:443](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/builtin/files/tool.py?plain=1#L443-L443) `_read_tracker.pop(task_id, None)`
- [tools/builtin/files/tool.py:624-627](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/builtin/files/tool.py?plain=1#L624-L627) `BLOCKED: You have called read_file on this`
- [tools/calls.py:661](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/calls.py?plain=1#L661-L661) `# Any non-read/search tool resets the consecutive-read-loop counter.`
- [file-read-twice](runs/2027-01-02.json): the model read the same unchanged file twice

<a id="c120"></a>**c120** (code or document). One result of a tool over 100,000 characters goes to a file, and the model gets a preview of 1,500 characters and the path. Tools of MCP servers have a limit of 50,000, and models with a small window have lower ones. Files that the model reads and skills are not moved for their size alone.

- [tools/results.py:66-76](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/results.py?plain=1#L66-L76) `DEFAULT_RESULT_SIZE_CHARS: int = 100_000`
- [tools/results.py:66-76](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/results.py?plain=1#L66-L76) `DEFAULT_PREVIEW_SIZE_CHARS: int = 1_500`
- [tools/results.py:66-76](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/results.py?plain=1#L66-L76) `DEFAULT_MCP_RESULT_SIZE_CHARS: int = 50_000`
- [tools/results.py:66-76](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/results.py?plain=1#L66-L76) `PINNED_THRESHOLDS: dict[str, float] = {"read_file": float("inf"), "skill_view": float("inf")}`

<a id="c121"></a>**c121** (code or document, partly seen). The todo list is a tool that the model may use. Hermes shows the model its unfinished items again only after the conversation was shortened. Between such moments nothing reminds the model of it.

- [tools/todo_tool.py:128-132](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/todo_tool.py?plain=1#L128-L132) `pending/in_progress items are injected — finished ones make the model re-do work after`
- [agent/compaction/conversation_compression.py:855-857](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/compaction/conversation_compression.py?plain=1#L855-L857) `todo_snapshot = agent._todo_store.format_for_injection()`
- [after-shortening](runs/2027-01-02.json): the next request after that; two todo items had been put into the store by hand

<a id="c122"></a>**c122** (code or document, partly seen). If the model makes the same call again and gets the same result, a note to the model says so from the 2nd or 3rd time on. After 5 equal failures or 5 equal results Hermes no longer runs the call. Commands, code and opening a page in the browser still run when they succeed. None of this ends the turn, and the count starts again with each turn.

- [agent/tool_guardrails.py:7-10](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/tool_guardrails.py?plain=1#L7-L10) `A repeated IDENTICAL call never ends the turn on any surface`
- [agent/tool_guardrails.py:43](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/tool_guardrails.py?plain=1#L43-L43) `STALL_GUARD_IDENTICAL_CALL_THRESHOLD = 3`
- [agent/tool_guardrails.py:138-143](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/tool_guardrails.py?plain=1#L138-L143) `no_progress_block_after: int = 5`
- [agent/tool_guardrails.py:271](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/tool_guardrails.py?plain=1#L271-L271) `Not run again: this is attempt {count} of the exact same {tool_name} call with identical`
- [hermes_cli/config_defaults.py:533](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L533-L533) `"idempotent_no_progress": 2`
- [same-call-seven-times](runs/2027-01-02.json): Hermes's guard was told of one command, and then of one search, made seven times in a row with the same result

<a id="c123"></a>**c123** (code or document, seen). If one tool fails with 8 different calls, and in between neither that tool nor one that does something, such as a command or a change to a file, succeeds, the turn ends. By default this is so only in chat apps and scheduled jobs. Commands, code and web pages are exempt everywhere.

- [hermes_cli/config_defaults.py:530-536](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L530-L536) `"non_interactive_hard_stop_enabled": True,`
- [hermes_cli/config_defaults.py:530-536](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L530-L536) `"same_tool_failure": 8,`
- [agent/tool_guardrails.py:95-97](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/tool_guardrails.py?plain=1#L95-L97) `_ATTENDED_PLATFORMS = frozenset({"cli", "tui", "desktop", "acp", "subagent", "api_server"})`
- [agent/tool_guardrails.py:58-63](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/tool_guardrails.py?plain=1#L58-L63) `"terminal", "execute_code", "process_manage", "process", "browser_navigate", "web_extract",`
- [agent/tool_guardrails.py:65-71](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/tool_guardrails.py?plain=1#L65-L71) `A successful call to one of these marks progress for every failing signature still counted`
- [who-is-stopped](runs/2027-01-02.json): nine failing calls of one tool, each with other arguments, were reported to Hermes's guard; the number is the call at which it ends the turn

<a id="c124"></a>**c124** (code or document). A check that sends the model back if it changed code and did not test it exists, and is off.

- [hermes_cli/config_defaults.py:190-195](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L190-L195) `"verify_on_stop": False,`

<a id="c125"></a>**c125** (code or document). Saved memories have no date to run out. They stay until the model or a person changes them. Two limits, of 2200 and 1375 characters, keep them small: when a store is full, a new entry is refused until an old one is removed or made shorter.

- [hermes_cli/config_defaults.py:1229-1230](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L1229-L1230) `"memory_char_limit": 2200,`
- [hermes_cli/config_defaults.py:1230](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L1230-L1230) `"user_char_limit": 1375,`

<a id="c126"></a>**c126** (code or document). The terminal, its full-screen interface and the desktop app show how full the window is. In chat apps this is a line under each answer that is off by default.

- [hermes_cli/cli_status_bar_mixin.py:80](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/cli_status_bar_mixin.py?plain=1#L80-L80) `if percent_used >= 95:`
- [gateway/runtime_footer.py:1](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/runtime_footer.py?plain=1#L1-L1) `off by default to keep replies`
- [apps/desktop/src/app/shell/context-usage-panel.tsx:16](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/desktop/src/app/shell/context-usage-panel.tsx?plain=1#L16-L16) `contextUsagePercent`

<a id="c127"></a>**c127** (code or document). The guide says that after a restart the gateway goes on by itself with the chats it had to interrupt, and that this is on by default. In the code that leaves out every conversation with a row in the queue.

- [apps/docs/content/en/user-guide/messaging/index.md:1077-1081](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/messaging/index.md?plain=1#L1077-L1081) `On the next startup, the gateway schedules an auto-resume for each one`
- [gateway/run_restored_delivery.py:95-98](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/run_restored_delivery.py?plain=1#L95-L98) `# Canonical admissions own restart decisions, including unknown pauses: legacy synthetic resume must`

<a id="c128"></a>**c128** (code or document). A setting for the desktop app, desktop.auto_continue, is on and is described as sending an interrupted prompt again. Only an older way of running conversations inside the app's own server reads it, and by default the gateway runs them.

- [apps/docs/content/en/reference/advanced-settings.md:58](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/reference/advanced-settings.md?plain=1#L58-L58) `On recovery, allow a recent interrupted turn to resubmit its prompt.`
- [hermes_cli/web_server_session_relay.py:11-14](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/web_server_session_relay.py?plain=1#L11-L14) ``` ``legacy`` keeps the in-process dispatcher. ```
- [hermes_cli/config_defaults.py:2566-2572](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L2566-L2572) `# Auto-continue a turn killed by a crash: resuming re-submits the interrupted prompt if`

<a id="c129"></a>**c129** (code or document). The guide says that a missed job runs late only within half its period, at most 2 hours. In the code this window counts only if catching up is off or the job has a window of its own.

- [apps/docs/content/en/user-guide/features/cron.md:305](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/features/cron.md?plain=1#L305-L305) `A missed cron occurrence is run late only inside a catch-up window: half the job's period, clamped to 2 minutes–2 hours.`
- [cron/missed_runs.py:92-98](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/cron/missed_runs.py?plain=1#L92-L98) `and not job_catches_up(d.job)):`

<a id="c130"></a>**c130** (code or document, partly seen). The guide says that the opening messages stay through every shortening. In the code they go the second time.

- [apps/docs/content/en/user-guide/configuration.mdx:1328](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/configuration.mdx?plain=1#L1328-L1328) `the opening user/assistant exchange survives every summarizer pass`
- [agent/compaction/attempt.py:1170](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/compaction/attempt.py?plain=1#L1170-L1170) `decayed to 0 once the session has been compressed so early turns don't fossilize.`
- [shortened-twice](runs/2027-01-02.json): the same talk went on until it was made shorter a second time
