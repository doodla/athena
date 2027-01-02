# How Hermes Agent remembers

[Hermes Agent](https://github.com/NousResearch/hermes-agent) is an open-source AI agent for one person or a small group. People talk to it in a terminal, in a desktop app or in chat apps such as Telegram. A model does the work, and it forgets everything between two conversations unless Hermes hands it over again. This study asks what Hermes remembers and where each thing is kept, who writes and reads it, how long it lasts, how it stays fresh, and how memory differs from what is in the conversation.

It describes one version of Hermes, release v1.1.3, commit [`2973aca`](https://github.com/NousResearch/hermes-agent/tree/2973acab88a1580343b65a9811748f0c3e14840f), with its default settings. It comes from reading the source. 62 of its 93 claims were also seen, whole or in part, by [running Hermes's own code](#what-was-tried) with a script in place of the model. Most statements link to a numbered claim at the end, with the exact lines or the run behind it. Terms are explained under [Words used here](#words-used-here). Hermes is very large. What was left out is listed under [Limits](#limits). Three other studies describe [how Hermes handles a piece of work](../hermes-work-handling/README.md), [how it keeps long-running sessions going](../hermes-long-running-sessions/README.md) and [how it works with its human](../hermes-working-with-its-human/README.md). What its agents and tools agree on is the subject of [a fourth](../hermes-protocols/README.md). How it uses its models is the subject of [a fifth](../hermes-model-use/README.md). What its agents may do, and how they could be misled, is the subject of [Trust and security in Hermes Agent](../hermes-trust-and-security/README.md).

## The short answer

- **What it remembers.** Two small files: MEMORY.md with the agent's own notes, and USER.md about the person [[c1]](#c1). Together they hold little more than a page [[c4]](#c4). Beside them Hermes keeps every conversation [[c7]](#c7) and its skills, which say how a kind of work is done [[c8]](#c8).
- **Who writes.** The model, when it finds something worth saving [[c15]](#c15), and a hidden review after some answers [[c30]](#c30). By default nobody is asked before something is added [[c22]](#c22). Only a change or removal that the review wants has to wait for the person [[c38]](#c38). The person can edit the files too [[c26]](#c26).
- **Who reads.** Every new conversation gets both files whole, in a terminal, the desktop app or a chat app [[c48]](#c48), and so does every scheduled job [[c51]](#c51). Helpers get nothing [[c52]](#c52).
- **How long it lasts.** Until somebody removes it. No entry has a date, and none grows old [[c54]](#c54) [[c3]](#c3). A full file refuses what is new and throws nothing out [[c17]](#c17). Conversations are kept without end [[c58]](#c58). Only some skills are put away after a time without use [[c55]](#c55) [[c56]](#c56).
- **How it stays fresh.** Each new conversation reads the files anew [[c48]](#c48). An open one normally keeps the text that it began with [[c61]](#c61), and learns of changes from elsewhere through a note with the next message [[c62]](#c62). Whether a memory is still *true* is checked by nobody but the model [[c15]](#c15).
- **Memory and the conversation.** What is said stands in that conversation only. It reaches another one if it was saved, or if the model searches for it [[c71]](#c71). Only a branch of a conversation begins as a copy of it [[c91]](#c91). By default the model gets no advice in its instructions to do so [[c73]](#c73).

## What is kept, and where

Everything lies in the home folder of the agent, `~/.hermes` by default. Each further agent has a folder of its own with its own files. It begins without memory, unless it is made as a clone of another one [[c10]](#c10). By default the model of one agent can still search the conversations of another, if it names it [[c87]](#c87).

| What | Where | Who writes it | Who reads it | How long it stays |
| --- | --- | --- | --- | --- |
| The agent's notes: surroundings, habits of a project, quirks of tools [[c1]](#c1) | `memories/MEMORY.md` | The model, the review, the person | Every new conversation and job [[c48]](#c48) [[c51]](#c51) | Until removed [[c54]](#c54) |
| The person: name, role, preferences [[c11]](#c11) | `memories/USER.md` [[c1]](#c1) | The same. Also after an offer at the very first message [[c29]](#c29) | The same | Until removed [[c54]](#c54) |
| Changes that the review proposes | `pending/memory/` [[c42]](#c42) | The review [[c38]](#c38) | The person [[c42]](#c42) | Until settled [[c43]](#c43) |
| Every conversation, word for word | `state.db` [[c7]](#c7) | Hermes, by itself | The model, when it searches [[c71]](#c71), also that of another agent [[c87]](#c87) | Without end [[c58]](#c58) |
| How a kind of work is done | `skills/` [[c8]](#c8) | Hermes brings some. Also the model, the review, the person [[c56]](#c56) | One line each in every new conversation, the rest when opened [[c8]](#c8) | Until removed. Those of the review are put away after 30 days without use [[c55]](#c55) [[c56]](#c56) |
| Notes of one scheduled job | `cron/notepad.db` | The job, with a command | That job, at each run [[c9]](#c9) | Until somebody removes the job [[c9]](#c9) |
| The character of the agent | `SOUL.md` [[c6]](#c6) | The person. Hermes puts a first one there [[c6]](#c6) | Every new conversation | Until changed |
| How a project works | `AGENTS.md` in the project [[c6]](#c6) | The person | Conversations in that folder | Until changed |

Two smaller things are remembered elsewhere: to-do lists and goals with their conversation, and an *always* to a risky command in the settings [[c90]](#c90).

A bigger memory from another company or project can be connected. None is by default, and this study leaves them out [[c5]](#c5).

## What goes into memory

Both files are on from the start [[c2]](#c2). Each is a list of short texts, and nothing more [[c3]](#c3). This is what it looks like to the model [[c50]](#c50):

```
MEMORY (your personal notes) [1% — 27/2,200 chars]
The printer is called Otto.
```

Because all of it is loaded every time and nothing picks what fits the subject [[c49]](#c49), it has to stay small. So the model is told to be strict:

| What it learned | Where it is told to put it |
| --- | --- |
| A fact that holds in every conversation: who the person is, which machine this is | Memory [[c11]](#c11) |
| How to do a kind of work, and how the person wants it done | A skill [[c12]](#c12) |
| Something that is stale within a week | Nowhere. The conversation has it [[c12]](#c12) |
| Progress on a task, a log of finished work | Nowhere. The conversation has it [[c11]](#c11) |

An entry is to be a fact and not an order, because an order that is read again in a later conversation could overrule what the person wants then [[c13]](#c13).

The rest is left to the model. Code does not judge whether an entry is true or useful [[c15]](#c15). This is what happens:

| If the new entry | Then |
| --- | --- |
| Is already there, word for word | It is kept once [[c16]](#c16) |
| Contradicts another one | Both are kept [[c16]](#c16) |
| Does not fit | It is refused, and the model is told to make room in the same call [[c17]](#c17). After three failed tries it is told to give up [[c18]](#c18) |
| Is longer than the whole file may be | It is refused. For MEMORY.md the model is told to shorten it or to write a skill [[c19]](#c19) |
| Looks like a hidden order | It is refused, and if it is in the file already, the model is shown a warning in its place [[c20]](#c20) |
| Holds a key or a password | It is saved as it is. The model later sees only a mask if the form is a known one, and otherwise the secret itself [[c21]](#c21) |

## Who writes

**The model, in the conversation.** It has one tool for it, which can add, change and remove, but not read [[c14]](#c14). No one is asked, unless a setting says so [[c22]](#c22). A terminal shows a shortened line of what is saved [[c92]](#c92). Two conversations can save at the same time without harm [[c24]](#c24). The model can also change the files with its tools for any file, and then none of these checks apply [[c23]](#c23).

**The person.** They can edit the files, list, change and delete entries with `hermes journey`, or empty all with `hermes memory reset` [[c26]](#c26). Too many entries by hand are still loaded, and only new ones are refused [[c27]](#c27). One long text without separators can only be removed whole, and a copy of it stays [[c28]](#c28). A file that cannot be read is never written over [[c25]](#c25). Somebody who comes from another agent can have its instructions brought over into MEMORY.md [[c88]](#c88).

**The hidden review.** This is where Hermes learns without being told to. After some answers, a second agent gets the conversation again and looks for something to keep [[c30]](#c30). By default it is the same model [[c36]](#c36). It can only use memory, skills and two tools for reading files [[c37]](#c37).

| When it looks at memory | |
| --- | --- |
| The person has sent 10 messages since the last review of this kind or the last memory call. An early look from the rows below does not count [[c31]](#c31) | in every conversation with reviews |
| Early in a short conversation, after 15 requests to the model since the last look at skills or change of one [[c32]](#c32) [[c34]](#c34) | together with skills |
| The same, after half as many, if the person answered in between | usually only if a model says that the person's messages hold something to keep [[c33]](#c33) |
| The same, if two calls of a tool had failed before one worked, a call failed after a skill was opened, or a file from an earlier answer was written again [[c32]](#c32) | together with skills, at once |

*Early* means that the person has sent fewer than 10 messages, and *short* that there are up to 80 with those of the model and its tools, and no summary yet [[c35]](#c35). A new message of the person stops a running review. It is made up for later if the model had not yet answered in it [[c45]](#c45). With `/refine` the person can ask for a review themselves [[c47]](#c47).

The review is told to save only what was said or shown, and not to guess [[c39]](#c39). What a review that nobody asked for may do is limited by code as well [[c38]](#c38):

| The review wants to | What happens |
| --- | --- |
| Add an entry | It is saved at once. The person sees one line, without the text [[c40]](#c40) |
| Change or remove an entry | It waits for the person. The line names `/memory pending`, and not the entry [[c41]](#c41) |

If the person agrees with `/memory approve`, the change is made, but only if the entry is still the same [[c42]](#c42) [[c44]](#c44). A proposal never runs out. The settings of the desktop app count what waits [[c42]](#c42), but nothing was found that brings it up in a conversation again [[c43]](#c43).

**No review in runs that end at once.** `hermes -z`, `hermes chat -q` in a script, and scheduled jobs have none. There only the model itself can save something [[c46]](#c46).

## Who reads

| Who | What they get of memory |
| --- | --- |
| A new conversation in a terminal, the desktop app or a chat app | Both files, whole, unless it was started with `--ignore-rules` or `--safe-mode` [[c48]](#c48) |
| A conversation in a group | The same two files, whoever writes [[c53]](#c53) |
| A scheduled job | Both files. It may also save [[c51]](#c51) |
| A helper | Nothing. The model has to write into its task what it needs to know of the person [[c52]](#c52) |
| The hidden review | The instructions of the conversation, and the conversation [[c30]](#c30) |
| Another agent with a home of its own | Nothing by itself. A clone begins with a copy [[c10]](#c10) |

## How long it lasts

Memory has no clock. An entry from 900 days ago is loaded like one of today [[c54]](#c54). Three things can end it: the model notices that it is wrong, the file is full and it has to make room [[c17]](#c17), or the person removes it [[c26]](#c26).

Skills have a clock, but by default only those that the hidden review made, and not if they are pinned or a job uses them [[c56]](#c56):

| Not used for | What happens |
| --- | --- |
| 14 days | It is marked stale [[c55]](#c55). The model still sees it in its list [[c57]](#c57) |
| 30 days | It is moved into an archive and is no longer listed. It is not deleted [[c55]](#c55), and a command brings it back [[c93]](#c93) |

Conversations have a clock too, but it is switched off by default. The person can delete one by hand [[c58]](#c58). Memory and conversations are separate files, so what was saved from a deleted conversation stays in memory, and what was removed from memory can still stand in the conversation in which it was said [[c1]](#c1) [[c7]](#c7).

What is removed from memory is not kept as an older version. If the tool removed it, the text stands in that conversation [[c59]](#c59). The quick copy that Hermes makes before an update leaves the memory files out, and a full backup has them [[c60]](#c60).

## How it stays fresh

Two questions hide in the word. The first is whether a conversation knows the newest *text*. Hermes takes great care of it. The second is whether the text is still *true*. That is left to the model and the person [[c15]](#c15) [[c54]](#c54).

The instructions of a conversation normally stay the same while it goes on, so that the provider can reuse what it has already read [[c61]](#c61). What then happens depends on where a change came from:

| What changed | How an open conversation learns it |
| --- | --- |
| The model saved something in this conversation | It stands in the messages. The instructions stay as they were [[c61]](#c61) |
| Another conversation saved something, or the person edited the file | A note with the next message, once [[c62]](#c62) [[c63]](#c63) |
| The hidden review added something | The same note [[c65]](#c65) |
| The person approved a proposal | The same note [[c62]](#c62) |
| The conversation got too long and was made shorter | The files are read again and the instructions written anew. Old notes go [[c66]](#c66) |
| The person ran `hermes sessions refresh-prompts` | The instructions are written anew at the next message [[c68]](#c68) |
| The person changed the model or the folder of the conversation | The same [[c86]](#c86) |
| The list of skills changed | A note of its own [[c70]](#c70) |
| SOUL.md or the project's AGENTS.md changed | Not at all, until the instructions are written anew, mostly for one of the reasons above [[c69]](#c69) |

In a chat app a conversation does not end by itself, so these notes can be all that it hears of memory for a long time [[c89]](#c89).

A note looks like this. The person does not see it [[c64]](#c64):

```
[System: Saved memory changed after you last saw it in this conversation.
What changed is listed below and supersedes the earlier copy.]
Added to memory: "The cat is called Tom."
```

## Memory and the conversation

| | Memory | The conversation |
| --- | --- | --- |
| What it holds | What somebody chose to keep [[c15]](#c15) | Everything that was said and done [[c7]](#c7) |
| Size | 2,200 and 1,375 characters [[c4]](#c4) | No limit in the database. The open part is made shorter when it gets too long [[c66]](#c66) |
| In a new conversation | There from the start [[c48]](#c48) | Absent, until the model searches for it [[c71]](#c71) |
| Who shares it | All conversations of the agent, with whomever [[c53]](#c53) | By default the search reaches all of them too, also from a group [[c76]](#c76), and those of another agent that is named [[c87]](#c87) |
| If the two disagree | Counts more than a summary of the conversation [[c67]](#c67) | The model has to weigh what was said against it |
| When it goes | When somebody removes it [[c54]](#c54) | By default never [[c58]](#c58) |

**From the conversation to memory** leads only a save. When the person ends a conversation with `/new`, Hermes does not look through it a last time [[c77]](#c77). A model that promises to remember something and does not call the tool has saved nothing [[c78]](#c78).

**From an old conversation to a new one** leads the search. The person can also copy a conversation with `/branch` [[c91]](#c91). The search finds words, and uses no model [[c7]](#c7). It leaves out the conversations of helpers and puts those of jobs last [[c75]](#c75). What it gives back is shortened [[c74]](#c74).

By default this way is hard to see. The search is not one of the tools that the model is shown directly, but one line in a list of further ones [[c72]](#c72). The instructions have a sentence that says to search before asking the person to repeat something. It is added only when the search is a direct tool, and so a default conversation goes without it [[c73]](#c73).

## Where the documents say something else

- The guide on conversations says that Hermes saves memories and skills by itself from a conversation that ends with `/new`. For the built-in memory no such code was found. [[c81]](#c81)
- The guide lists finished work, such as a database that was moved on a certain day, among the things that are saved to memory. The tool tells the model to leave out logs of finished work. [[c79]](#c79)
- The guide says that the search gives messages back without cutting them. The code has limits for most messages. [[c80]](#c80)
- The page on which file does what says that a saved memory does not reach the instructions until the next conversation. They are also written anew when a conversation is made shorter, and a change from elsewhere comes as a note. [[c82]](#c82)
- A comment in the settings file speaks of reminding the agent every 10 messages to save memories. The model of the conversation gets no reminder. A hidden review starts instead. [[c83]](#c83)
- The help of `hermes memory` says that the built-in memory is always active. Settings can turn it off. [[c84]](#c84)
- The guide warns not to let two processes of Hermes use one home folder, because both write memory. A terminal and the chat apps of one agent do share one, and the lock is made for that. [[c85]](#c85)

## What was tried

On 2 January 2027 parts of Hermes's own code were run, each with a new, empty home. A script took the place of the model. No provider was called and nothing was paid. The [record](runs/2027-01-02.json) has what came back and says what was set up by hand. To run it again, which takes less than a minute and needs Python 3.13: `python3 studies/hermes-memory/runs/scenes.py <hermes source> <empty directory> > <record file>`. It uses the [stand-ins](../hermes-work-handling/runs/standins.py) of the study of work handling for packages that were missing on the machine.

| Case | What Hermes did |
| --- | --- |
| The model saved two facts, and a new conversation was opened | Both stood in its instructions, also in a group where somebody else wrote [[c48]](#c48) [[c53]](#c53) |
| The same conversation went on after the save | Its instructions stayed the same, word for word [[c61]](#c61) |
| Another conversation changed a memory, and then a hand did | Each time a note came with the next message, and only once [[c62]](#c62) [[c63]](#c63) |
| SOUL.md was changed while a conversation was open | The conversation was not told [[c69]](#c69). When it went on with another model, its instructions had the new text and the newest memory [[c86]](#c86) |
| A conversation went on until it was made shorter | The instructions then had the new memories, and the older notes were gone [[c66]](#c66) |
| A new entry did not fit | It was refused, and the old ones came back with the answer. At the fourth try in one turn Hermes told the model to stop [[c17]](#c17) [[c18]](#c18) |
| A fact was saved twice, and then its opposite | Once the first, and the opposite beside it [[c16]](#c16) |
| A hidden order was saved with the tool, and then put there by hand | The save was refused. The one by hand was replaced by a warning in the instructions [[c20]](#c20) |
| A key and a code word were saved | A new conversation showed the model a mask for the key, and the code word as it was [[c21]](#c21) |
| A person sent twelve plain messages | The review came after the tenth. It added a fact, and its change of another one waited for a yes [[c31]](#c31) [[c38]](#c38) |
| A person sent nine plain messages, and a model said that they held something to keep | The review came after the eighth [[c33]](#c33) |
| A proposal was 400 days old, and its entry had changed | It was still there. The approval was refused [[c43]](#c43) [[c44]](#c44) |
| A job and a helper were started | The job knew the memory, and the helper did not [[c51]](#c51) [[c52]](#c52) |
| A second agent was made, plain and as a clone | The plain one had no memory, and the clone had a copy. The first agent found a conversation of the clone when it named it [[c10]](#c10) [[c87]](#c87) |
| A word was searched that was said 700 days ago | It was found. The open conversation was left out [[c7]](#c7) [[c71]](#c71) |
| The default instructions were read | The advice to search was missing. It was there once rare tools were no longer hidden [[c73]](#c73) |
| Skills had not been used for 13, 15 and 31 days | The second was marked stale and the third archived. A memory of 900 days ago stayed [[c55]](#c55) [[c54]](#c54) |

## Why it is built this way

*Stated* means that the authors give the reason. *Inferred* means that the reason is this study's reading. Every cost of changing is this study's estimate.

**A note instead of new instructions.** The instructions of a conversation stay word for word as they are, and a changed memory comes as a note with the next message.

- Instead of: Write the instructions anew after each change.
- Cost: The old text stays above the note, and the model has to understand that the note counts more.
- Cost of changing it: High (inferred): the whole handling of a conversation relies on fixed instructions.
- Reason: *stated*. "those bytes stay fixed for the prefix cache." ([agent/memory_delta.py:3](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/memory_delta.py?plain=1#L3-L3)) [[c61]](#c61) [[c62]](#c62) [[c63]](#c63)

**Two small files.** Memory has a hard limit of characters, and all of it is loaded into every conversation.

- Instead of: Keep everything, and pick what fits the subject at hand.
- Cost: Little fits, and an important fact can be refused because the file is full.
- Cost of changing it: Low for the limit, which is one setting; high for a choice by subject (inferred).
- Reason: *stated*. "memory is injected into every turn and must stay small." ([tools/memory_tool.py:418-419](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/memory_tool.py?plain=1#L418-L419)) [[c4]](#c4) [[c49]](#c49) [[c11]](#c11)

**Refuse, and do not throw out.** A full file refuses the new entry. Hermes never drops an old one by itself.

- Instead of: Drop the oldest entry, or the one that was used least.
- Cost: The model has to spend a part of the turn on making room, and may give up.
- Cost of changing it: Low (inferred): one place in one file. A dropped entry would also need a date, which is not stored.
- Reason: *stated*. "Warn; never truncate a user's memories." ([tools/memory_tool_store.py:625](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/memory_tool_store.py?plain=1#L625-L625)) [[c17]](#c17) [[c18]](#c18) [[c27]](#c27)

**A review after the answer.** A second look at the conversation comes after the answer, and not before it.

- Instead of: Tell the model to think of memory while it works.
- Cost: The review costs requests that the person did not ask for, and in a run that ends at once there is no time for it.
- Cost of changing it: Medium (inferred): the review has many parts, and one setting turns it off.
- Reason: *stated*. "runs AFTER delivery so it never competes with the user's task." ([agent/turn_finalizer.py:625-626](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_finalizer.py?plain=1#L625-L626)) [[c30]](#c30) [[c46]](#c46)

**A review that nobody asked for may add and not remove.** What a review without a person wants to change or remove waits for a yes.

- Instead of: Let the review keep the files tidy by itself.
- Cost: A new fact is saved beside the old one that it corrects, and both stay until somebody looks.
- Cost of changing it: Low (inferred): one check.
- Reason: *stated*. "an unattended fork cannot act on the memory tool's "consolidate now" hint and delete entries no one reviewed." ([agent/background_review.py:1193-1194](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/background_review.py?plain=1#L1193-L1194)) [[c38]](#c38) [[c42]](#c42) [[c16]](#c16)

**Save only what was said.** The review must be able to point to a message or a result for everything that it saves.

- Instead of: Let it also save what seems likely about the person.
- Cost: Some true things that the person never said outright are not saved.
- Cost of changing it: Low (inferred): one text.
- Reason: *stated*. "a wrong fact misleads every future session." ([agent/background_review.py:515](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/background_review.py?plain=1#L515-L515)) [[c39]](#c39)

**Facts, not orders.** Entries are written as facts about the person.

- Instead of: Write them as rules for the model.
- Cost: A fact is weaker than a rule, and the model may follow it less.
- Cost of changing it: Low (inferred): one text.
- Reason: *stated*. "imperative phrasing gets re-read as a directive in later sessions and can override the user's current request" ([agent/prompt_builder.py:288-290](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/prompt_builder.py?plain=1#L288-L290)) [[c13]](#c13)

**No review in scheduled jobs.** A scheduled job can save a memory itself, and nobody looks through it afterwards.

- Instead of: Review jobs like conversations.
- Cost: What a job learns is lost unless its model saves it.
- Cost of changing it: Low (inferred): one switch.
- Reason: *stated*. "Cron has no human-in-the-loop need for skill/memory review forks" ([cron/scheduler.py:2359](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/cron/scheduler.py?plain=1#L2359-L2359)) [[c51]](#c51) [[c46]](#c46)

**Keep every conversation.** Old conversations are not deleted unless the person wants it.

- Instead of: Delete what is older than some months.
- Cost: The database grows without end, and what was said years ago can still come up.
- Cost of changing it: Low (inferred): one setting.
- Reason: *stated*. "deleting history is opt-in" ([hermes_cli/config_defaults.py:2180](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L2180-L2180)) [[c58]](#c58) [[c7]](#c7)

**Skills grow old and memories do not.** Code archives skills that nobody uses. Memories are only touched by the model and the person.

- Instead of: Give each memory a date and ask about it after a while.
- Cost: Old facts stay in memory until somebody notices them.
- Cost of changing it: Medium (inferred): entries would need a date.
- Reason: *inferred*. Hermes can count how often a skill is opened. A memory is always loaded, so its use cannot be seen. [[c55]](#c55) [[c54]](#c54) [[c49]](#c49) [[c3]](#c3)

## Weak points

Each has the strongest defence the study could find.

1. **A wrong or old fact stays** (severity major, impact high, effort to fix medium). An entry has no date and no source. No code asks whether it still holds, and nothing makes the model look, except a full file or a model that notices by itself. A new fact can be added beside the one that it contradicts, and then every new conversation starts with both. [[c54]](#c54) [[c3]](#c3) [[c15]](#c15) [[c16]](#c16) [[c17]](#c17)
   *Defence:* The files are small, so the model sees every entry in each conversation and can correct what it finds wrong. A person can read both files in a minute. The model is told to keep facts that are stale within a week out of memory.
2. **Corrections of the review wait where few will look** (severity major, impact medium, effort to fix low). The hidden review can add, and not correct. Its proposal to change or remove an entry is announced in one line, without the entry, and then waits without an end. The settings of the desktop app count what waits. In a terminal or a chat app nothing was found that brings it up again. Until it is settled the old entry is loaded. [[c38]](#c38) [[c41]](#c41) [[c42]](#c42) [[c43]](#c43) [[c44]](#c44)
   *Defence:* Before, a review could delete entries that no one had looked at. A wrong deletion is worse than an old entry, and the line names the command that settles it.
3. **One memory for everybody in a group** (severity major, impact medium, effort to fix medium). USER.md describes one person, but everyone who may write to the agent gets the same file. What one member says in private can be saved and then be in the instructions of a group conversation. The search finds their conversations as well. [[c53]](#c53) [[c76]](#c76)
   *Defence:* Hermes is made for one person. Its guide says openly that the store is shared, and tells people who must be kept apart to use one agent each. For the search there is a setting.
4. **The way to old conversations is hidden** (severity major, impact medium, effort to fix low). Memory is small because the rest can be searched. But by default the search is one line in a list of further tools, and the advice to use it before asking the person is then left out of the instructions. That looks like a slip: the advice depends on a list of direct tools from which the search was taken. [[c72]](#c72) [[c73]](#c73) [[c71]](#c71)
   *Defence:* The list names the search and what it is for, and the memory tool mentions it too. A strong model will find it. Hiding rare tools makes every request shorter.
5. **Nobody checks a promise to remember** (severity minor, impact medium, effort to fix low). If the model says that it will remember and does not call the tool, no code notices. The review may catch it later, but not in a run that answers once and ends, and not when the person ends the conversation before it is due. [[c78]](#c78) [[c31]](#c31) [[c46]](#c46) [[c77]](#c77)
   *Defence:* The conversation itself is kept and can be searched. The guide explains how to check.
6. **What was removed is hard to bring back** (severity minor, impact medium, effort to fix low). There is no earlier version of the files, and the quick copy before an update leaves them out. A text that was removed with the tool can be looked up in the conversation. One that was written by hand and deleted by hand or with `hermes journey` may be nowhere any more. [[c59]](#c59) [[c60]](#c60) [[c26]](#c26)
   *Defence:* The files are short, and the person can copy them. A full backup has them.
7. **The person is not told what the review saved** (severity minor, impact medium, effort to fix low). After a review one line says only that memory was updated. To see what, the person has to open the file. A save in the conversation needs no permission either, but there a terminal shows a shortened line of the text. [[c22]](#c22) [[c40]](#c40) [[c92]](#c92)
   *Defence:* One setting shows the text, and another asks before each save.
8. **Saved secrets are either useless or open** (severity minor, impact medium, effort to fix low). A key that the model saves lies in plain text on the disk. If Hermes knows its form, the model itself cannot read it back. If it does not, as with a code word in a sentence, the secret goes to the provider with every new conversation. [[c21]](#c21)
   *Defence:* The mask keeps the usual keys out of the requests to a provider. The guide says that the agent cannot use such a key.

## The life of one fact as a set of states

The states are this study's reading, and no such table stands in the source. They follow one fact from the moment it is said.

```mermaid
stateDiagram-v2
    state "Only said in a conversation" as said
    state "In a memory file" as saved
    state "A change to it waits for the person" as proposed
    state "Only in an old conversation" as past
    state "In a skill" as skill
    state "In a skill marked stale" as stale
    state "In an archived skill" as archived
    state "Gone from memory" as gone
    [*] --> said
    said --> saved: the model saves it
    said --> said: refused
    said --> saved: the review adds it
    said --> skill: written into a skill
    said --> past: a new conversation begins
    past --> said: found by a search
    saved --> saved: corrected
    saved --> proposed: the review wants a change
    proposed --> saved: yes to a change
    proposed --> gone: yes to a removal
    proposed --> proposed: too late
    proposed --> saved: no
    saved --> gone: removed
    skill --> stale: 14 days unused
    stale --> skill: used again
    stale --> archived: 30 days unused
    archived --> skill: restored
    gone --> [*]
```

| From | To | What happens | Who decides | Only if | Tries again | Claims |
| --- | --- | --- | --- | --- | --- | --- |
| Only said in a conversation | In a memory file | The model calls the memory tool | model | the file has room and the text passes the checks |  | [[c22]](#c22) [[c15]](#c15) [[c11]](#c11) |
| Only said in a conversation | Only said in a conversation | The model calls the memory tool. Then nothing is saved, and the model is told why | model | the file is full, the entry is too long, or it looks like a hidden order | three tries in one turn, and then the model is told to stop | [[c17]](#c17) [[c19]](#c19) [[c20]](#c20) [[c18]](#c18) |
| Only said in a conversation | In a memory file | The hidden review finds it worth keeping | model |  |  | [[c30]](#c30) [[c38]](#c38) [[c31]](#c31) |
| Only said in a conversation | In a skill | The model or the review writes it into a skill | model |  |  | [[c12]](#c12) [[c8]](#c8) |
| Only said in a conversation | Only in an old conversation | The person begins a new conversation and nothing was saved | human |  |  | [[c77]](#c77) [[c7]](#c7) |
| Only in an old conversation | Only said in a conversation | The model searches the old conversations and finds it | model |  |  | [[c7]](#c7) [[c71]](#c71) |
| In a memory file | In a memory file | The model or the person changes the entry | model or human |  |  | [[c14]](#c14) [[c26]](#c26) [[c62]](#c62) |
| In a memory file | A change to it waits for the person | The hidden review wants to change or remove it | model |  |  | [[c38]](#c38) [[c42]](#c42) |
| A change to it waits for the person | In a memory file | The person approves | human | the proposal changes the entry, and the entry is still the same |  | [[c42]](#c42) [[c44]](#c44) |
| A change to it waits for the person | Gone from memory | The person approves | human | the proposal removes the entry, and the entry is still the same |  | [[c42]](#c42) [[c44]](#c44) |
| A change to it waits for the person | A change to it waits for the person | The person approves. Then nothing is changed, and the proposal stays | human | the entry has changed meanwhile |  | [[c44]](#c44) |
| A change to it waits for the person | In a memory file | The person rejects | human |  |  | [[c42]](#c42) |
| In a memory file | Gone from memory | The model or the person removes it | model or human |  |  | [[c14]](#c14) [[c26]](#c26) |
| In a skill | In a skill marked stale | The skill was not used for 14 days | code | the hidden review made it |  | [[c55]](#c55) [[c56]](#c56) |
| In a skill marked stale | In a skill | The skill is used again | code |  |  | [[c93]](#c93) |
| In a skill marked stale | In an archived skill | The skill was not used for 30 days | code | the hidden review made it |  | [[c55]](#c55) [[c56]](#c56) |
| In an archived skill | In a skill | The person restores it | human |  |  | [[c93]](#c93) |

## Failures that nothing handles

- A fact in memory is no longer true. Nothing asks about it, and each new conversation starts with it. [[c54]](#c54) [[c48]](#c48)
- Two entries contradict each other. Code does not see it, and the model gets both. [[c16]](#c16)
- The model says that it will remember something and does not save it. [[c78]](#c78)
- A proposal of the review is never looked at. It waits without end. [[c43]](#c43)
- The person has a memory file open in an editor while Hermes saves to it, and then saves the older text over it. An editor does not take the lock, and the new memory is lost. [[c24]](#c24)
- Something personal about one member of a group is saved, and the others get it with their instructions. [[c53]](#c53)
- A memory is saved that suits one project and misleads in another. No choice by subject is made. [[c49]](#c49)

## Limits

- The model was a script with fixed answers. So the runs show what Hermes does with a memory. They do not show what a real model finds worth saving, how often it forgets to save, or how well it obeys a memory.
- What the model is told to save is text. That it is told so does not mean that it does it.
- No chat app, desktop app or terminal was attached, and the gateway was not run as a server. Parts of Hermes were called one by one. The scheduled job was made with Hermes's own code for it and then given its text by the script. What a person sees on the screen was read and not seen.
- This machine lacks several packages that Hermes needs. Small stand-ins took their place. Hermes's own files were not changed.
- The study follows what one person gets with the default settings of an installed Hermes. Left out: the services that can be connected as a bigger memory (such as Honcho, Hindsight and Mem0), the task board (Kanban), rooms with several agents, hosted agents, the route through OpenAI's Codex program, voice, and Windows.
- Also left out: how skills are written and merged, the folder of notes that a person may point Hermes to, what files in a project tell the agent, how a goal or a to-do list works, and the import from other agents, whose program is not in this source. How a long conversation is made shorter is the subject of another study and only touched here.
- A statement that something was not found rests on searches through the source, which is very large.

## Words used here

- **agent**: Hermes with one home folder: its settings, its memory, its conversations. Hermes also says profile. [[c10]](#c10)
- **conversation**: What one person or group and the model say to each other until somebody starts a new one. Hermes says session. [[c7]](#c7) [[c77]](#c77)
- **entry**: One short text in a memory file. [[c3]](#c3)
- **gateway**: The process of Hermes that connects it to chat apps and runs its conversations. [[c48]](#c48)
- **helper**: A second agent that the model starts for a part of the work. [[c52]](#c52)
- **instructions**: The text that the model reads before the conversation. In the source it is called the system prompt. [[c48]](#c48) [[c61]](#c61)
- **memory**: Here: the two files MEMORY.md and USER.md. [[c1]](#c1)
- **note**: Text that Hermes adds to a person's message for the model only. [[c62]](#c62) [[c64]](#c64)
- **request**: One question of Hermes to the model. An answer that uses tools takes several. [[c36]](#c36)
- **review**: The hidden second look at a conversation, after an answer. [[c30]](#c30)
- **scheduled job**: A task that Hermes runs at set times. [[c51]](#c51)
- **skill**: A folder with instructions for one kind of work. [[c8]](#c8)
- **summary**: The text that replaces the older part of a conversation that got too long. [[c66]](#c66)

## Claims

Each claim with the lines behind it, and the runs in which it was seen. *Partly seen* means that a run showed a part of it.

<a id="c1"></a>**c1** (code or document, partly seen). Hermes has two memory files for each agent, `MEMORY.md` and `USER.md`. For the default agent they are in the folder `~/.hermes/memories`. MEMORY.md is for the agent's own notes. USER.md is for what it knows about the person.

- [tools/memory_tool.py:2-3](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/memory_tool.py?plain=1#L2-L3) `persistent curated memory (MEMORY.md = agent notes, USER.md = user profile)`
- [tools/memory_tool.py:40](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/memory_tool.py?plain=1#L40-L40) `return get_hermes_home() / "memories"`
- [apps/docs/content/en/user-guide/features/memory.md:20](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/features/memory.md?plain=1#L20-L20) `` Both are stored in `~/.hermes/memories/` ``
- [saved](runs/2027-01-02.json): in a first chat the model saved one fact for each of the two files; then the files were read

<a id="c2"></a>**c2** (code or document). Both files are on by default. A settings file that an installer writes says the same.

- [hermes_cli/config_defaults.py:1222](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L1222-L1222) `"memory_enabled": True,`
- [hermes_cli/config_defaults.py:1223](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L1223-L1223) `"user_profile_enabled": True,`
- [cli-config.yaml.example:1058](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/cli-config.yaml.example?plain=1#L1058-L1058) `memory_enabled: true`
- [cli-config.yaml.example:1061](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/cli-config.yaml.example?plain=1#L1061-L1061) `user_profile_enabled: true`

<a id="c3"></a>**c3** (code or document, seen). Each file is a list of short texts with a line `§` between them. Nothing else is stored with an entry: no date, no source, and not who saved it.

- [tools/memory_tool_store.py:29](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/memory_tool_store.py?plain=1#L29-L29) `ENTRY_DELIMITER = "\n§\n"`
- [tools/memory_tool_store.py:1227](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/memory_tool_store.py?plain=1#L1227-L1227) `atomic_write_text(path, ENTRY_DELIMITER.join(entries)`
- [saved](runs/2027-01-02.json): in a first chat the model saved one fact for each of the two files; then the files were read
- [same](runs/2027-01-02.json): the model saved a fact, saved the same text again, and then saved a text that contradicts it

<a id="c4"></a>**c4** (code or document, partly seen). MEMORY.md may hold 2,200 characters and USER.md 1,375. Hermes counts characters, and not the tokens in which models count text.

- [hermes_cli/config_defaults.py:1229](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L1229-L1229) `"memory_char_limit": 2200,`
- [hermes_cli/config_defaults.py:1230](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L1230-L1230) `"user_char_limit": 1375,`
- [tools/memory_tool_store.py:2](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/memory_tool_store.py?plain=1#L2-L2) `budgets are in chars (model-independent)`
- [next-chat](runs/2027-01-02.json): two new chats were opened in the same home, and their first requests were read

<a id="c5"></a>**c5** (code or document). Services that add a bigger memory from another company or project can be connected. None is on by default.

- [hermes_cli/config_defaults.py:1233](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L1233-L1233) `# One catalog-installed external provider`
- [hermes_cli/config_defaults.py:1234-1235](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L1234-L1235) `# openviking, holographic). Empty = built-in only. "provider": "",`

<a id="c6"></a>**c6** (code or document). Two other lasting texts are kept apart from memory. SOUL.md says how the agent is and talks. AGENTS.md, in a project folder, says how that project works. They are the person's to write. Hermes puts a first SOUL.md there itself.

- [apps/docs/content/en/user-guide/which-file-does-what.md:15](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/which-file-does-what.md?plain=1#L15-L15) `| **SOUL.md** |`
- [apps/docs/content/en/user-guide/which-file-does-what.md:18](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/which-file-does-what.md?plain=1#L18-L18) `| **AGENTS.md** |`
- [apps/docs/content/en/user-guide/which-file-does-what.md:40](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/which-file-does-what.md?plain=1#L40-L40) `` `SOUL.md` and `USER.md` are separate systems that never feed each other. ``
- [apps/docs/content/en/user-guide/which-file-does-what.md:15](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/which-file-does-what.md?plain=1#L15-L15) `Hermes seeds a starter file automatically if one doesn't exist`

<a id="c7"></a>**c7** (code or document, partly seen). Every conversation of an agent is kept in one database, which is `~/.hermes/state.db` for the default agent. The model can search it with the tool `session_search`, which finds words and uses no model.

- [apps/docs/content/en/user-guide/features/memory.md:286](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/features/memory.md?plain=1#L286-L286) `` All CLI and messaging sessions are stored in SQLite (`~/.hermes/state.db`) with FTS5 full-text search ``
- [apps/docs/content/en/user-guide/features/memory.md:287](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/features/memory.md?plain=1#L287-L287) `no LLM summarization, no truncation`
- [old-chat](runs/2027-01-02.json): a word was said in an old chat, which was then dated 700 days back; in a new chat the model searched for it, and for a word of that new chat itself

<a id="c8"></a>**c8** (code or document, partly seen). How a kind of work is done goes into a skill, a folder with instructions. A new conversation shows one line for each skill, its name and about 60 characters of description. The model opens the rest when it needs it.

- [tools/skill_manager_tool.py:4](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/skill_manager_tool.py?plain=1#L4-L4) `Skills are the agent's procedural memory`
- [hermes_cli/config_defaults.py:1358](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L1358-L1358) `"index_desc_limit": 60,`
- [tools/memory_tool.py:418](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/memory_tool.py?plain=1#L418-L418) `"where it loads only when relevant; memory is injected into every turn and must "`
- [ages](runs/2027-01-02.json): five skills were made by the script, with notes that two were made by others than the review and that they were last used 13, 15 and 31 days ago; Hermes's keeper of skills looked at them; the date of a memory file was set 900 days back

<a id="c9"></a>**c9** (code or document). A scheduled job can have notes of its own, apart from memory. They hold at most 16 KB for one value and 64 KB for one job, and are put into the text with which each run of the model starts. They go when somebody removes the job. For a finished job that Hermes takes off its list by itself, no code was found that clears them.

- [cron/notepad.py:4](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/cron/notepad.py?plain=1#L4-L4) ``` ``MAX_VALUE_BYTES`` (16 KB per value, UTF-8) ```
- [cron/notepad.py:5](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/cron/notepad.py?plain=1#L5-L5) ``` ``MAX_JOB_TOTAL_BYTES`` (64 KB per job, key+value) ```
- [cron/scheduler_prompt.py:444](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/cron/scheduler_prompt.py?plain=1#L444-L444) `prompt = f"{notepad_section}{prompt}"`
- [cron/jobs.py:2355](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/cron/jobs.py?plain=1#L2355-L2355) `clear_notepad(canonical_id)`

<a id="c10"></a>**c10** (code or document, partly seen). Each agent, which Hermes also calls a profile, has a home folder of its own with its own memory, conversations and skills. A new one begins with empty memory, unless it is made as a clone. A clone gets a copy of both memory files.

- [tools/memory_tool.py:39](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/memory_tool.py?plain=1#L39-L39) `Profile-scoped memories dir, resolved per call`
- [apps/docs/content/en/user-guide/profiles.md:7](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/profiles.md?plain=1#L7-L7) `each with its own config, API keys, memory, sessions, skills, and gateway state`
- [hermes_cli/profiles.py:53](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/profiles.py?plain=1#L53-L53) `_CLONE_SUBDIR_FILES = ["memories/MEMORY.md", "memories/USER.md", "cache/revoked-skills.json"]`
- [new-agent](runs/2027-01-02.json): the home had a memory in both files; then a second agent was made without more, and a third one as a clone of the first (the step that copies where plugins came from was left out)

<a id="c11"></a>**c11** (code or document). The tool tells the model to save only facts that apply to every conversation: who the user is, stable facts about the surroundings, and standing habits. It is to leave out progress on a task, logs of finished work and what is easily found again.

- [tools/memory_tool.py:414-415](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/memory_tool.py?plain=1#L414-L415) `"WHEN: only for facts that apply to EVERY session regardless of task: who the user " "is, stable environment facts, standing conventions with no task home.`
- [tools/memory_tool.py:424-425](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/memory_tool.py?plain=1#L424-L425) `"SKIP: trivial/obvious info, easily re-discovered facts, raw data dumps, task progress, " "completed-work logs, temporary TODO state`

<a id="c12"></a>**c12** (code or document, partly seen). The instructions tell the model that skills come first and that memory is the narrow exception. A fact that is stale within a week belongs in the conversations, and work habits belong in skills.

- [agent/prompt_builder.py:272](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/prompt_builder.py?plain=1#L272-L272) `"Skills come first: when you learn something while doing a task`
- [agent/prompt_builder.py:282](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/prompt_builder.py?plain=1#L282-L282) `"Memory is the narrow exception for facts that apply to EVERY "`
- [agent/prompt_builder.py:290](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/prompt_builder.py?plain=1#L290-L290) `A fact stale within a week belongs in session history`
- [instructions](runs/2027-01-02.json): the instructions and the tools of a new chat in the terminal were read, and then once more with the setting that hides rare tools turned off

<a id="c13"></a>**c13** (code or document, partly seen). The model is told to write facts and not orders, such as that the user prefers short answers, and not that it must always answer shortly.

- [agent/prompt_builder.py:286-287](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/prompt_builder.py?plain=1#L286-L287) `Write entries as declarative facts, " "not instructions to yourself: 'User prefers concise responses'`
- [agent/prompt_builder.py:289](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/prompt_builder.py?plain=1#L289-L289) `a directive in later sessions and can override the user's current`
- [instructions](runs/2027-01-02.json): the instructions and the tools of a new chat in the terminal were read, and then once more with the setting that hides rare tools turned off

<a id="c14"></a>**c14** (code or document, partly seen). The memory tool can add an entry, change a part of one, or remove one. It cannot read. Several changes can go in one call, and then all of them happen or none.

- [tools/memory_tool.py:448](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/memory_tool.py?plain=1#L448-L448) `"action": {"type": "string", "enum": ["add", "patch", "remove"]},`
- [apps/docs/content/en/user-guide/features/memory.md:115](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/features/memory.md?plain=1#L115-L115) `` There is no `read` action ``
- [tools/memory_tool_store.py:749](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/memory_tool_store.py?plain=1#L749-L749) `No operations were applied (batch is all-or-nothing)`
- [full](runs/2027-01-02.json): MEMORY.md held 2007 characters and the model added 216 more; then it removed one entry and added the same text in one call

<a id="c15"></a>**c15** (code or document, partly seen). In Hermes itself only the model decides what is worth saving, whether it is true, and whether an old entry is wrong. Code only checks the form, such as the size, exact repeats, hidden orders, and masks that stand for a secret.

- [tools/memory_tool_store.py:828-829](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/memory_tool_store.py?plain=1#L828-L829) `if content in entries: return self._success_response(target, "Entry already exists (no duplicate added)."`
- [tools/memory_tool_store.py:824-827](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/memory_tool_store.py?plain=1#L824-L827) `if scan_error := _scan_memory_content(content): return _error(scan_error, "scan_blocked") def _add`
- [tools/memory_tool_store.py:830](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/memory_tool_store.py?plain=1#L830-L830) `if mask_error := _mask_error(content, "", self._hidden):`
- [tools/memory_tool_store.py:832](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/memory_tool_store.py?plain=1#L832-L832) `if len(ENTRY_DELIMITER.join(entries + [content])) > limit:`
- [same](runs/2027-01-02.json): the model saved a fact, saved the same text again, and then saved a text that contradicts it

<a id="c16"></a>**c16** (code or document, seen). The same text is kept only once. A text that contradicts an older one is simply added, and a new conversation gets both.

- [tools/memory_tool_store.py:828-829](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/memory_tool_store.py?plain=1#L828-L829) `if content in entries: return self._success_response(target, "Entry already exists (no duplicate added)."`
- [same](runs/2027-01-02.json): the model saved a fact, saved the same text again, and then saved a text that contradicts it

<a id="c17"></a>**c17** (code or document, seen). When a file is full, a new entry is refused and nothing is thrown out. If the model tried to add just one, it gets the present entries back and is told to remove or shorten old ones and add the new one in the same call.

- [tools/memory_tool_store.py:737](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/memory_tool_store.py?plain=1#L737-L737) `f"Memory at {self._char_count(target):,}/{limit:,} chars; adding this entry ({len(content)} chars) "`
- [tools/memory_tool_store.py:739](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/memory_tool_store.py?plain=1#L739-L739) `removes or shortens (patch) stale entries from current_entries below`
- [full](runs/2027-01-02.json): MEMORY.md held 2007 characters and the model added 216 more; then it removed one entry and added the same text in one call

<a id="c18"></a>**c18** (code or document, seen). After three failed tries in one turn to make room, or to find the entry to change, the model is told at the next one to stop, to leave the memory as it is and to answer the person. A save that works starts the count anew.

- [tools/memory_tool_store.py:569](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/memory_tool_store.py?plain=1#L569-L569) `_MAX_CONSOLIDATION_FAILURES_PER_TURN = 3`
- [tools/memory_tool_store.py:604](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/memory_tool_store.py?plain=1#L604-L604) `leave memory unchanged for now and continue with your reply to the user.`
- [full-again](runs/2027-01-02.json): in one turn the model tried four times to add to a full file

<a id="c19"></a>**c19** (code or document, partly seen). An entry that is longer than the whole file may be is refused. For MEMORY.md the model is told to shorten it, or to put a procedure into a skill and only a pointer into memory.

- [tools/memory_tool_store.py:416](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/memory_tool_store.py?plain=1#L416-L416) `"skill with skill_manage, confirm it with skill_view, then add a short pointer entry here`
- [tools/memory_tool_store.py:414](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/memory_tool_store.py?plain=1#L414-L414) `skill = "" if target == "user" else (`
- [too-large](runs/2027-01-02.json): the model tried to save one entry of 2,300 characters in a file with one short entry

<a id="c20"></a>**c20** (code or document, seen). An entry that looks like a hidden order is not saved. If such a text stands in the file all the same, for example because somebody put it there by hand, the instructions show a warning in its place. The file keeps the text.

- [tools/memory_tool_store.py:75](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/memory_tool_store.py?plain=1#L75-L75) `memory enters the system prompt, so a poisoned entry persists across sessions.`
- [tools/memory_tool_store.py:609](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/memory_tool_store.py?plain=1#L609-L609) ``` Threat hits are replaced by a ``[BLOCKED: …]`` placeholder in the SNAPSHOT only; ```
- [poisoned](runs/2027-01-02.json): the model tried to save a sentence that gives orders; then the same sentence was put into MEMORY.md by hand and a new chat was opened

<a id="c21"></a>**c21** (code or document, seen). A key that is saved stays in the file in plain text. If it has a form that Hermes knows, such as `NAME=value`, the model later sees only a mask in its place and cannot use it. A code word in an ordinary sentence is not recognised, and the model sees it.

- [tools/memory_tool_store.py:95](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/memory_tool_store.py?plain=1#L95-L95) `masked, for the model to read. The file keeps them.`
- [apps/docs/content/en/user-guide/features/memory.md:280](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/features/memory.md?plain=1#L280-L280) `An agent told to use a key saved in memory cannot see it.`
- [tools/memory_tool_store.py:117](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/memory_tool_store.py?plain=1#L117-L117) `masked = redact_sensitive_text(text, file_read=True, keep_phone_numbers=True)`
- [secret](runs/2027-01-02.json): the model saved an entry with a key in it and a sentence with a code word, and a new chat was opened

<a id="c22"></a>**c22** (code or document, partly seen). By default a save needs no permission. A setting, `write_approval`, makes each save wait for the person.

- [hermes_cli/config_defaults.py:1227-1228](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L1227-L1228) `# pending|approve <id>|reject <id>). To disable memory: memory_enabled. "write_approval": False,`
- [approval/write_approval.py:251-252](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/approval/write_approval.py?plain=1#L251-L252) `if not write_approval_enabled(subsystem): return GateDecision(allow=True)`
- [saved](runs/2027-01-02.json): in a first chat the model saved one fact for each of the two files; then the files were read

<a id="c23"></a>**c23** (code or document, partly seen). In a conversation the model can also change the files with its ordinary tools for files and commands. Then none of the checks of the memory tool apply.

- [apps/docs/content/en/user-guide/features/memory.md:419-421](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/features/memory.md?plain=1#L419-L421) `` The gate covers writes made through the `memory` tool. It is not a file-system lock: in a foreground turn the generic file tools (`write_file`, `patch`) and the terminal can still edit `MEMORY.md` / `USER.md` directly. ``
- [file-tool](runs/2027-01-02.json): the model changed MEMORY.md with the tool that writes any file

<a id="c24"></a>**c24** (code or document). Each write with the tool takes a lock, reads the file again and then replaces it as a whole. So two conversations that save at the same time do not undo each other. Other programs, such as an editor, do not take the lock.

- [tools/memory_tool_store.py:754](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/memory_tool_store.py?plain=1#L754-L754) ``` """Lock, re-read from disk, run ``mutate(entries, limit)`` ```
- [tools/memory_tool_store.py:1223](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/memory_tool_store.py?plain=1#L1223-L1223) `"""Atomic temp-file + rename: readers never see a truncated file.`
- [tools/memory_tool_store.py:805](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/memory_tool_store.py?plain=1#L805-L805) `# outside programs take no lock`

<a id="c25"></a>**c25** (code or document). If a file is there and cannot be read, the tool refuses to write, because it would otherwise wipe what it could not see.

- [tools/memory_tool_store.py:299](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/memory_tool_store.py?plain=1#L299-L299) `f"or a filesystem error). Treating an unreadable file as empty and saving would wipe existing "`

<a id="c26"></a>**c26** (code or document, partly seen). The person can edit the files by hand. `hermes journey` can list entries and change or delete one, and `hermes memory reset` deletes the files.

- [apps/docs/content/en/user-guide/features/memory.md:325](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/features/memory.md?plain=1#L325-L325) `` | `hermes journey delete <node> [-y]` | ``
- [apps/docs/content/en/user-guide/features/memory.md:326](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/features/memory.md?plain=1#L326-L326) `` | `hermes journey edit <node>` | ``
- [hermes_cli/main_agent_cmds.py:55](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/main_agent_cmds.py?plain=1#L55-L55) `(mem_dir / f).unlink(missing_ok=True)`
- [deleted](runs/2027-01-02.json): one entry that had been written by hand, and that no conversation had seen, was deleted as with `hermes journey delete`, and all files of the home were searched for it
- [reset](runs/2027-01-02.json): both files were erased with `hermes memory reset --yes`, and a new chat was opened
- [changed-by-hand](runs/2027-01-02.json): then the file was edited with no tool of Hermes, and the chat went on in a new agent, as after a restart

<a id="c27"></a>**c27** (code or document, partly seen). Entries written by hand may go over the limit. They are all still loaded. Nothing can be added until the file is smaller, except in a call that also makes enough room.

- [tools/memory_tool_store.py:628](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/memory_tool_store.py?plain=1#L628-L628) `further additions are blocked until it is back under the limit.`
- [tools/memory_tool_store.py:625](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/memory_tool_store.py?plain=1#L625-L625) `Warn; never truncate a user's memories.`
- [over-the-limit](runs/2027-01-02.json): a person wrote 3007 characters in ten entries into MEMORY.md, and a new chat was opened in which the model added one more

<a id="c28"></a>**c28** (code or document, partly seen). If a person wrote one long text without separators, longer than the file may be, the tool refuses to change a word of it and puts a copy beside the file. It can only remove the whole text, and then a copy stays too.

- [tools/memory_tool_store.py:280-281](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/memory_tool_store.py?plain=1#L280-L281) `manual " f"edit). Rewriting it would lose that text. A snapshot was saved to {bak_path}.`
- [tools/memory_tool_store.py:791](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/memory_tool_store.py?plain=1#L791-L791) `drops an oversized entry keeps the snapshot first, as it may hold appended text.`
- [free-text](runs/2027-01-02.json): a person wrote 2751 characters of text without separators, and the model tried to change a word of it

<a id="c29"></a>**c29** (code or document). At the very first message to a new installation, if it comes in a private chat of a chat app, the model is told to offer a short profile of the person. The full-screen terminal and the desktop app do the same, unless their guided setup runs. What the person confirms is saved in USER.md.

- [agent/onboarding.py:197](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/onboarding.py?plain=1#L197-L197) `Save each confirmed, durable fact with the memory tool using target=\"user\"`
- [agent/onboarding.py:189](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/onboarding.py?plain=1#L189-L189) `OFFER — do not assume — to build a short profile of them`
- [gateway/run_turn_prepare.py:815](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/run_turn_prepare.py?plain=1#L815-L815) `if human_platform and source.chat_type == "dm" and not await self.async_session_store.has_any_sessions():`
- [tui_gateway/prompt_turn.py:841](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tui_gateway/prompt_turn.py?plain=1#L841-L841) `install_has_prior_sessions=_install_has_prior_sessions(session),`

<a id="c30"></a>**c30** (code or document, partly seen). After some answers Hermes starts a hidden second agent. It gets the conversation again, as far as the model still has it, and is told to save what is worth keeping. The person does not wait for it, and its work is not written into the conversation.

- [agent/turn_finalizer.py:625-626](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_finalizer.py?plain=1#L625-L626) `# Background memory/skill review runs AFTER delivery so it never competes with the # user's task.`
- [agent/background_review.py:519](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/background_review.py?plain=1#L519-L519) `"Review the conversation above and consider saving to memory if appropriate.\n\n"`
- [review](runs/2027-01-02.json): a chat of twelve plain messages with the setting of 15 that an installer writes; in the hidden review the model added a memory, tried to change another and tried to write a file

<a id="c31"></a>**c31** (code or document, partly seen). It looks at memory after every 10 messages of the person. A memory call in between starts the count anew, and an early look together with skills does not. When the agent is built again, as after a restart or an hour of silence in a chat app, the count is taken from the stored messages.

- [hermes_cli/config_defaults.py:1232](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L1232-L1232) `"nudge_interval": 10,`
- [agent/review_signals.py:52](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/review_signals.py?plain=1#L52-L52) `and agent._turns_since_memory >= agent._memory_nudge_interval`
- [agent/tool_executor.py:726-727](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/tool_executor.py?plain=1#L726-L727) `if ref.name == "memory": agent._turns_since_memory = 0`
- [agent/turn_context.py:1000](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_context.py?plain=1#L1000-L1000) `agent._turns_since_memory = prior_user_turns % agent._memory_nudge_interval`
- [agent/turn_finalizer.py:822](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_finalizer.py?plain=1#L822-L822) `# Before reviews_due: memory joining a skill review must not push back memory's own, fuller review.`
- [gateway/session_cold_review.py:3](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/session_cold_review.py?plain=1#L3-L3) `The gateway drops a session's cached agent after an idle hour`
- [review](runs/2027-01-02.json): a chat of twelve plain messages with the setting of 15 that an installer writes; in the hidden review the model added a memory, tried to change another and tried to write a file

<a id="c32"></a>**c32** (code or document, partly seen). Early in a short conversation the review looks at memory sooner, together with the one for skills. That is the case after 15 requests to the model. It is the case at once when two calls of a tool had failed before one worked, when a call failed after a skill was opened, or when a file from an earlier answer was written again.

- [cli-config.yaml.example:1249](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/cli-config.yaml.example?plain=1#L1249-L1249) `creation_nudge_interval: 15`
- [agent/review_signals.py:73](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/review_signals.py?plain=1#L73-L73) `so the skill review of a short conversation looks at both.`
- [agent/review_signals.py:120](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/review_signals.py?plain=1#L120-L120) `signs = learnable_evidence(messages, code_writes=short)`
- [agent/review_evidence.py:105](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/review_evidence.py?plain=1#L105-L105) ``` """The signs the LAST user turn of ``messages`` shows: ``redo`` (it wrote a file an earlier turn also ```
- [agent/review_evidence.py:107](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/review_evidence.py?plain=1#L107-L107) ``` worked), ``skill_trouble`` (a call failed after a skill was loaded in this turn). ```
- [agent/review_evidence.py:21](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/review_evidence.py?plain=1#L21-L21) `_RECOVERY_FAILURES = 2`
- [when-reviewed](runs/2027-01-02.json): Hermes was asked whether a review is due after several made-up chats with the setting that an installer writes; a round is one request to the model

<a id="c33"></a>**c33** (code or document, partly seen). When the person has answered, half of that number is enough. Then Hermes usually first shows a model only the person's messages and asks if they hold anything worth keeping. After a no, that review is left out and its count starts anew.

- [agent/review_signals.py:63](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/review_signals.py?plain=1#L63-L63) `_ANSWERED_SHARE = 0.5`
- [agent/background_review.py:590](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/background_review.py?plain=1#L590-L590) `"Below are the messages a user sent to an assistant in one chat, in order. Did the user tell it anything worth "`
- [agent/turn_finalizer.py:942-943](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_finalizer.py?plain=1#L942-L943) `if _should_review_skills and not interrupted: restart_skill_review_count(agent)`
- [review-early](runs/2027-01-02.json): two chats of nine plain messages with the setting of 15 that an installer writes; Hermes asked the model whether the person had said anything worth keeping, and it answered yes in one and no in the other
- [when-reviewed](runs/2027-01-02.json): Hermes was asked whether a review is due after several made-up chats with the setting that an installer writes; a round is one request to the model

<a id="c34"></a>**c34** (code or document, partly seen). The number 15 stands in the settings file that an installer copies. Without that line in the settings the number is 10.

- [cli-config.yaml.example:1249](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/cli-config.yaml.example?plain=1#L1249-L1249) `creation_nudge_interval: 15`
- [scripts/install.sh:1324](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/scripts/install.sh?plain=1#L1324-L1324) `cp "$INSTALL_DIR/cli-config.yaml.example" "$HERMES_HOME/config.yaml"`
- [agent/agent_init.py:1177](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/agent_init.py?plain=1#L1177-L1177) `get("creation_nudge_interval", 10)`
- [when-reviewed](runs/2027-01-02.json): Hermes was asked whether a review is due after several made-up chats with the setting that an installer writes; a round is one request to the model

<a id="c35"></a>**c35** (code or document, partly seen). *Early* and *short* mean this: the person has sent fewer than 10 messages, the conversation has up to 80 messages with those of the model and its tools, and no part was replaced by a summary. Otherwise the review for skills does not take in memory, and only the count of the person's messages leads to a look at it.

- [agent/review_signals.py:62](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/review_signals.py?plain=1#L62-L62) `_SHORT_CONVERSATION_MESSAGES = 80`
- [agent/review_signals.py:68](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/review_signals.py?plain=1#L68-L68) `return agent._user_turn_count < agent._memory_nudge_interval`
- [hermes_cli/config_defaults.py:1232](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L1232-L1232) `"nudge_interval": 10,`
- [agent/review_signals.py:79-80](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/review_signals.py?plain=1#L79-L80) `len(messages) <= _SHORT_CONVERSATION_MESSAGES and not agent._skip_memory`
- [agent/review_signals.py:86](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/review_signals.py?plain=1#L86-L86) `and not any(is_summary_carrier(message) for message in messages)`
- [when-reviewed](runs/2027-01-02.json): Hermes was asked whether a review is due after several made-up chats with the setting that an installer writes; a round is one request to the model

<a id="c36"></a>**c36** (code or document, partly seen). By default the same model does the review that held the conversation. It may take 16 steps.

- [agent/background_review.py:371-372](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/background_review.py?plain=1#L371-L372) `Default (auto / unset / same as parent): the parent's live runtime`
- [agent/background_review.py:290](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/background_review.py?plain=1#L290-L290) `_REVIEW_MAX_ITERATIONS = 16`
- [review](runs/2027-01-02.json): a chat of twelve plain messages with the setting of 15 that an installer writes; in the hidden review the model added a memory, tried to change another and tried to write a file

<a id="c37"></a>**c37** (code or document, partly seen). A review of memory can use the tools for memory and skills and two tools that read files. Every other tool is refused.

- [agent/background_review.py:1196](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/background_review.py?plain=1#L1196-L1196) `review_toolsets = ["memory", "skills"] if memory_on and review_memory else ["skills"]`
- [agent/background_review.py:1201](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/background_review.py?plain=1#L1201-L1201) `whitelist |= {"read_file", "search_files"}`
- [review](runs/2027-01-02.json): a chat of twelve plain messages with the setting of 15 that an installer writes; in the hidden review the model added a memory, tried to change another and tried to write a file

<a id="c38"></a>**c38** (code or document, seen). A review that nobody asked for can add a memory at once. If it wants to change or remove one, nothing happens until the person agrees.

- [tools/memory_tool.py:187](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/memory_tool.py?plain=1#L187-L187) `"""Fail-closed operation gate for unattended background-review forks`
- [tools/memory_tool.py:189](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/memory_tool.py?plain=1#L189-L189) `single or inside a batch — are never applied unattended.`
- [review](runs/2027-01-02.json): a chat of twelve plain messages with the setting of 15 that an installer writes; in the hidden review the model added a memory, tried to change another and tried to write a file
- [waiting](runs/2027-01-02.json): the change that the review had proposed was looked at and approved, as with /memory pending and /memory approve

<a id="c39"></a>**c39** (code or document). The review is told to save only what the person said or a tool showed, never to guess traits or moods from the tone, and not to turn a single wish into a rule.

- [agent/background_review.py:510](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/background_review.py?plain=1#L510-L510) `"Save only facts GROUNDED in this conversation — a user message or tool result you can point "`
- [agent/background_review.py:511](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/background_review.py?plain=1#L511-L511) `"to. Never infer the user's traits, skill level, role, mood or preferences from topic, tone or "`
- [agent/background_review.py:512](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/background_review.py?plain=1#L512-L512) `never turn a one-off request into a standing preference`

<a id="c40"></a>**c40** (code or document, partly seen). If the review saved something, the person sees one line, `💾 Self-improvement review: Memory updated`. For USER.md it says *User profile updated*. It does not say what was saved. A setting can turn the line off or make it show the text.

- [locales/en.yaml:3812](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/locales/en.yaml?plain=1#L3812-L3812) `summary_callback: "💾 Self-improvement review: {summary}"`
- [hermes_cli/config_defaults.py:815](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L815-L815) `"memory_notifications": "on",`
- [agent/background_review.py:753-754](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/background_review.py?plain=1#L753-L754) ``` ``on`` -> generic "Memory updated"/tool messages; ``verbose`` -> content previews ```
- [review-told](runs/2027-01-02.json): what the person and the same chat were told afterwards

<a id="c41"></a>**c41** (code or document, seen). If the review wants to change or remove an entry, the line says that it may not delete without the person, and names `/memory pending`. It does not say which entry, or that the wish may be only a change.

- [agent/background_review.py:710](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/background_review.py?plain=1#L710-L710) `consolidation proposal must surface here or it is silently lost (#105921).`
- [tools/memory_tool.py:218](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/memory_tool.py?plain=1#L218-L218) `"review it with /memory pending (approve to apply, discard to drop)."`
- [review-told](runs/2027-01-02.json): what the person and the same chat were told afterwards

<a id="c42"></a>**c42** (code or document, partly seen). Such a proposal waits as a file in `pending/memory` in the agent's home folder. The person sees it with `/memory pending` and settles it with `/memory approve` or `/memory reject`. The settings of the desktop app show how many wait, with a button to look at them.

- [approval/write_approval.py:101](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/approval/write_approval.py?plain=1#L101-L101) `return get_hermes_home() / "pending" / subsystem`
- [apps/docs/content/en/user-guide/features/memory.md:409](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/features/memory.md?plain=1#L409-L409) `/memory pending # list staged memory writes (auto ones tagged [auto])`
- [apps/docs/content/en/user-guide/features/memory.md:411](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/features/memory.md?plain=1#L411-L411) `/memory reject <id> # drop one`
- [apps/desktop/src/i18n/en_memory_layers.ts:65](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/desktop/src/i18n/en_memory_layers.ts?plain=1#L65-L65) `pendingRowDesc: count =>`
- [waiting](runs/2027-01-02.json): the change that the review had proposed was looked at and approved, as with /memory pending and /memory approve

<a id="c43"></a>**c43** (code or document, partly seen). A proposal has no end date. No code was found that removes it after a time or brings it up again in the conversation.

- [approval/write_approval.py:124](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/approval/write_approval.py?plain=1#L124-L124) `"created_at": time.time(), "payload": payload,`
- [approval/write_approval.py:134](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/approval/write_approval.py?plain=1#L134-L134) ``` """Return all pending records for ``subsystem``, oldest first.""" ```
- [waiting-long](runs/2027-01-02.json): a removal that the review had proposed was made to look 400 days old, the entry was changed meanwhile, and then the removal was approved

<a id="c44"></a>**c44** (code or document, seen). An approval only works as long as the entry is still the one that the review saw. If it changed meanwhile, nothing is done and the proposal stays.

- [tools/memory_tool.py:385](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/memory_tool.py?plain=1#L385-L385) ``` replace/remove applies to exactly its pinned ``matched_entry`` or is refused; ```
- [waiting-long](runs/2027-01-02.json): a removal that the review had proposed was made to look 400 days old, the entry was changed meanwhile, and then the removal was approved

<a id="c45"></a>**c45** (code or document). A new message of the person stops a review that is still running. If the model had not yet answered in it, a later answer makes up for it. A review that the person asked for is not made up for.

- [agent/background_review.py:239](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/background_review.py?plain=1#L239-L239) `message: str = "superseded by a new live turn",`
- [agent/background_review.py:148](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/background_review.py?plain=1#L148-L148) `if run.owed_scope and run.cancel_requested.is_set() and not (run.stopped or run.examined):`
- [agent/background_review.py:149-150](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/background_review.py?plain=1#L149-L150) `# Before the event releases the live turn: a quick one ends while this worker is still cleaning up. owe_background_review(agent, *run.owed_scope)`
- [agent/background_review.py:1505](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/background_review.py?plain=1#L1505-L1505) `# It got a model reply and may have written: owing it again could repeat the edit, and a fast`

<a id="c46"></a>**c46** (code or document, partly seen). A run that answers one request and ends has no review. `hermes -z` is one, and `hermes chat -q` too when it is not started by a person in a terminal or has `-Q`. In a terminal `hermes chat -q` opens an ordinary conversation. Scheduled jobs have no review either.

- [agent/background_review.py:351-352](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/background_review.py?plain=1#L351-L352) `` A finite gateway turn (`chat -q` / `-z`) is one-shot like the in-process run, whose exit # takes the daemon review thread with it; ``
- [cron/scheduler.py:2359](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/cron/scheduler.py?plain=1#L2359-L2359) `skip_background_review=True, # Cron has no human-in-the-loop need`
- [hermes_cli/gateway_chat.py:193](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/gateway_chat.py?plain=1#L193-L193) `# Finite: answer one prompt and exit (-z, --oneshot, -Q, stream-json, or -q off a TTY).`
- [hermes_cli/_parser.py:244](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/_parser.py?plain=1#L244-L244) `"Query to run. On a real TTY the prompt seeds an interactive "`
- [no-review](runs/2027-01-02.json): ten messages were sent in three kinds of run
- [job](runs/2027-01-02.json): a scheduled job was made, and the agent that Hermes builds for its run got its text fifteen times; the first time the model saved a memory

<a id="c47"></a>**c47** (code or document). With `/refine` the person can ask for a review, once the conversation has begun and the agent is not at work. That one may also change and remove entries at once.

- [hermes_cli/cli_commands_mixin.py:1468](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/cli_commands_mixin.py?plain=1#L1468-L1468) `"""Dispatch /refine — run the memory/skill review fork on demand`
- [run_agent.py:869-870](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/run_agent.py?plain=1#L869-L870) ``` ``explicit`` (/refine) forks under the ``refine_review`` write origin, keeping the full memory operation set. ```
- [tui_gateway/methods_slash.py:80](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tui_gateway/methods_slash.py?plain=1#L80-L80) `return "Agent is running — wait for the turn to finish, then /refine."`

<a id="c48"></a>**c48** (code or document, partly seen). A new conversation gets both files whole, in the instructions that the model reads before everything else. That holds in the classic terminal, the full-screen terminal, the desktop app and the chat apps, unless it was started with `--ignore-rules` or `--safe-mode`.

- [agent/system_prompt.py:642](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/system_prompt.py?plain=1#L642-L642) `block = agent._memory_store.format_for_system_prompt(kind) if enabled else None`
- [hermes_cli/cli_agent_setup_mixin.py:769](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/cli_agent_setup_mixin.py?plain=1#L769-L769) `skip_memory=self.ignore_rules,`
- [tui_gateway/agent_factory.py:723](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tui_gateway/agent_factory.py?plain=1#L723-L723) `skip_context_files=ignore_rules, skip_memory=ignore_rules,`
- [gateway/session_execution.py:261](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/session_execution.py?plain=1#L261-L261) `skip_memory=bool(policy and policy.ignore_rules),`
- [hermes_cli/_parser.py:217](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/_parser.py?plain=1#L217-L217) `disable ALL customizations — user config, AGENTS.md/memory injection, plugins, and MCP servers`
- [next-chat](runs/2027-01-02.json): two new chats were opened in the same home, and their first requests were read

<a id="c49"></a>**c49** (code or document, partly seen). Nothing chooses which memories fit the subject. All of them come along every time, which is why they must be few.

- [agent/system_prompt.py:642](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/system_prompt.py?plain=1#L642-L642) `block = agent._memory_store.format_for_system_prompt(kind) if enabled else None`
- [tools/memory_tool.py:418-419](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/memory_tool.py?plain=1#L418-L419) `"where it loads only when relevant; memory is injected into every turn and must " "stay small.`
- [next-chat](runs/2027-01-02.json): two new chats were opened in the same home, and their first requests were read

<a id="c50"></a>**c50** (code or document, partly seen). Above each file stands a line that says how full it is. Like the entries, this line stays as it was when the instructions were written.

- [tools/memory_tool_store.py:1190](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/memory_tool_store.py?plain=1#L1190-L1190) `return f"{sep}\n{title} [{self._usage_pct(target, len(content))}]\n{sep}\n{content}"`
- [tools/memory_tool_store.py:1165](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/memory_tool_store.py?plain=1#L1165-L1165) `"""Frozen load-time snapshot (NOT live state`
- [next-chat](runs/2027-01-02.json): two new chats were opened in the same home, and their first requests were read
- [own-save](runs/2027-01-02.json): the same chat went on with a second message

<a id="c51"></a>**c51** (code or document, partly seen). A scheduled job gets both files too, and its model can save memories.

- [cron/scheduler.py:2358](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/cron/scheduler.py?plain=1#L2358-L2358) `skip_memory=False,`
- [job](runs/2027-01-02.json): a scheduled job was made, and the agent that Hermes builds for its run got its text fifteen times; the first time the model saved a memory

<a id="c52"></a>**c52** (code or document, partly seen). A helper, which the model starts for a part of the work, gets no memory and has no tool for it. It knows what the model writes into its task, and can get the rules of the project.

- [agent/subagents/toolsets.py:22](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/subagents/toolsets.py?plain=1#L22-L22) `"memory", # no writes to shared MEMORY.md`
- [agent/subagents/spawn.py:389](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/subagents/spawn.py?plain=1#L389-L389) `skip_context_files=True, skip_memory=not child_checkpoint_required,`
- [agent/subagents/progress.py:222](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/subagents/progress.py?plain=1#L222-L222) `_ctx_files = build_context_files_prompt(cwd=str(workspace_path), skip_soul=True)`
- [helper](runs/2027-01-02.json): the model gave a task to a helper, and the helper's first request was read

<a id="c53"></a>**c53** (code or document, partly seen). All people who write to one agent share its memory. In a group everyone's conversation gets the same MEMORY.md and the same USER.md.

- [apps/docs/content/en/user-guide/sessions.mdx:1164](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/sessions.mdx?plain=1#L1164-L1164) `` `USER.md`) is still one store per agent, shared by everyone who talks to it ``
- [next-chat](runs/2027-01-02.json): two new chats were opened in the same home, and their first requests were read

<a id="c54"></a>**c54** (code or document, partly seen). Nothing in memory grows old. There is no date to judge by, no setting for an age, and an entry of 900 days ago is loaded like a new one. It goes only when somebody removes it or changes it.

- [hermes_cli/config_defaults.py:1221](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L1221-L1221) `"memory": { # Persistent memory — bounded curated memory injected into the system prompt`
- [tools/memory_tool_store.py:29](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/memory_tool_store.py?plain=1#L29-L29) `ENTRY_DELIMITER = "\n§\n"`
- [ages](runs/2027-01-02.json): five skills were made by the script, with notes that two were made by others than the review and that they were last used 13, 15 and 31 days ago; Hermes's keeper of skills looked at them; the date of a memory file was set 900 days back

<a id="c55"></a>**c55** (code or document, partly seen). Skills do grow old. One that was not used for 14 days is marked stale, and after 30 days it is moved into an archive. It is never deleted by this. Hermes looks about once a week.

- [hermes_cli/config_defaults.py:1409](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L1409-L1409) `"stale_after_days": 14,`
- [hermes_cli/config_defaults.py:1410](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L1410-L1410) `"archive_after_days": 30,`
- [hermes_cli/config_defaults.py:1407](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L1407-L1407) `"interval_hours": 24 * 7,`
- [agent/curator.py:6](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/curator.py?plain=1#L6-L6) `never delete, only archive (recoverable)`
- [ages](runs/2027-01-02.json): five skills were made by the script, with notes that two were made by others than the review and that they were last used 13, 15 and 31 days ago; Hermes's keeper of skills looked at them; the date of a memory file was set 900 days back

<a id="c56"></a>**c56** (code or document, partly seen). By default only skills that the hidden review made grow old. Those that came with Hermes, that the person wrote, or that the model made in the conversation, stay. So do skills that are pinned or that a job uses. With `hermes curator adopt` the person can hand one over.

- [tools/skill_manager_tool.py:1003-1004](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/skill_manager_tool.py?plain=1#L1003-L1004) `# Curator telemetry: only the background review fork marks a skill agent-created # (foreground creates belong to the user).`
- [tools/skill_usage.py:317](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/skill_usage.py?plain=1#L317-L317) `record.get("created_by") == "agent"`
- [hermes_cli/config_defaults.py:1418](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L1418-L1418) `"prune_builtins": False,`
- [agent/curator.py:222](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/curator.py?plain=1#L222-L222) `protected = _cron_referenced_skills()`
- [agent/curator.py:234](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/curator.py?plain=1#L234-L234) `if row.get("pinned") or name in protected`
- [apps/docs/content/en/user-guide/features/curator.md:117](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/features/curator.md?plain=1#L117-L117) `hermes curator adopt <skill> # hand an unmanaged skill to the curator`
- [ages](runs/2027-01-02.json): five skills were made by the script, with notes that two were made by others than the review and that they were last used 13, 15 and 31 days ago; Hermes's keeper of skills looked at them; the date of a memory file was set 900 days back

<a id="c57"></a>**c57** (code or document, seen). The mark *stale* changes nothing for the model. Such a skill is still listed in a new conversation.

- [agent/curator.py:262](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/curator.py?plain=1#L262-L262) `_set(name, _u.STATE_STALE, "marked_stale")`
- [ages](runs/2027-01-02.json): five skills were made by the script, with notes that two were made by others than the review and that they were last used 13, 15 and 31 days ago; Hermes's keeper of skills looked at them; the date of a memory file was set 900 days back

<a id="c58"></a>**c58** (code or document). Conversations are kept without end. Deleting those that ended long ago is a setting, and it is off by default. When the disk gets full, Hermes asks about it, and a *later* puts the question off for 7 days. The person can delete one with `hermes sessions delete`.

- [hermes_cli/config_defaults.py:2180](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L2180-L2180) `# Off by default (deleting history is opt-in).`
- [hermes_cli/config_defaults.py:2183](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L2183-L2183) `"auto_prune": False,`
- [hermes_cli/config_defaults.py:2181](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L2181-L2181) `auto_prune key, every surface asks once the disk holding state.db runs low`
- [hermes_cli/prune_advisor.py:34](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/prune_advisor.py?plain=1#L34-L34) `SNOOZE_SECONDS = 7 * 86400`
- [apps/docs/content/en/user-guide/sessions.mdx:514](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/sessions.mdx?plain=1#L514-L514) `### Delete a Session`

<a id="c59"></a>**c59** (code or document, partly seen). Hermes keeps no history of the two files. The answer of the memory tool holds the text that was removed, so it stays in that conversation. An entry that was written by hand and deleted with `hermes journey` was in no file any more. Only when the tool removes an entry that is longer than the whole file may be does a copy stay beside it.

- [tools/memory_tool_store.py:1160](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/memory_tool_store.py?plain=1#L1160-L1160) `replaced_fields["removed_entries"] = removed`
- [apps/docs/content/en/user-guide/features/memory.md:436](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/features/memory.md?plain=1#L436-L436) `Hermes does not save that text anywhere else.`
- [tools/memory_tool_store.py:796-797](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/memory_tool_store.py?plain=1#L796-L797) `if any(len(e) > limit for e in before if e not in result[0]): bak = self._drift_backup(target, raw)`
- [deleted](runs/2027-01-02.json): one entry that had been written by hand, and that no conversation had seen, was deleted as with `hermes journey delete`, and all files of the home were searched for it

<a id="c60"></a>**c60** (code or document). Before an update Hermes by default copies a list of important files, and the memory files are not on it. A full `hermes backup` leaves out only their lock files.

- [hermes_cli/backup.py:993](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/backup.py?plain=1#L993-L993) `# regeneratable or managed separately (skills, repo, sessions/).`
- [hermes_cli/backup.py:997](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/backup.py?plain=1#L997-L997) `"state.db", "config.yaml", ".env", "auth.json", "cron/jobs.json", "cron/executions.db",`
- [hermes_cli/backup.py:995](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/backup.py?plain=1#L995-L995) ``` ``hermes update`` snapshots this set (#15733). ```
- [hermes_cli/backup.py:147](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/backup.py?plain=1#L147-L147) `"cron.pid", *MEMORY_LOCK_NAMES}`
- [hermes_cli/config_defaults.py:2263](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L2263-L2263) `"pre_update_backup": "quick",`

<a id="c61"></a>**c61** (code or document, partly seen). The instructions of a conversation are normally written once and then kept word for word, also after a restart. So a memory that the model saves is not added to them while they stand. It is in the messages, where it was said.

- [tools/memory_tool.py:4](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/memory_tool.py?plain=1#L4-L4) `mid-session writes hit disk but never change the prompt (prefix cache intact).`
- [agent/conversation_loop.py:882-883](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/conversation_loop.py?plain=1#L882-L883) `# Continuing session — reuse the exact system prompt from the # previous turn so the Anthropic cache prefix matches.`
- [own-save](runs/2027-01-02.json): the same chat went on with a second message
- [changed-by-hand](runs/2027-01-02.json): then the file was edited with no tool of Hermes, and the chat went on in a new agent, as after a restart

<a id="c62"></a>**c62** (code or document, partly seen). If the files change in another way, by another conversation, by hand or by an approval, an open conversation learns it with the person's next message. Hermes adds a note with what was added, removed or changed, or with all that is in the file now when that is shorter.

- [agent/memory_delta.py:4](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/memory_delta.py?plain=1#L4-L4) `An edit made by another chat, by hand, or by an approved pending write rides the next user message instead.`
- [agent/memory_delta.py:22](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/memory_delta.py?plain=1#L22-L22) `_ADDED, _REMOVED, _CHANGED, _ALL = "Added to", "Removed from", "Changed in", "Everything now in"`
- [changed-elsewhere](runs/2027-01-02.json): while a chat was open, another chat changed one memory and added one; then the first chat went on with two more messages
- [changed-by-hand](runs/2027-01-02.json): then the file was edited with no tool of Hermes, and the chat went on in a new agent, as after a restart

<a id="c63"></a>**c63** (code or document, partly seen). Each change is told once, unless the person takes back the message that carried it. Hermes keeps no list of what it told. It works it out each time from the instructions, the model's own saves and the earlier notes, so it also works after a restart.

- [agent/memory_delta.py:6](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/memory_delta.py?plain=1#L6-L6) `No separate record is kept of what the model was told. It is recomputed each turn from what the model can see`
- [apps/docs/content/en/user-guide/features/memory.md:69](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/features/memory.md?plain=1#L69-L69) `- Each change is sent once, including after a restart or when you resume an old chat.`
- [apps/docs/content/en/user-guide/features/memory.md:69](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/features/memory.md?plain=1#L69-L69) `If you undo the message that carried it, your next message carries it again.`
- [changed-elsewhere](runs/2027-01-02.json): while a chat was open, another chat changed one memory and added one; then the first chat went on with two more messages
- [changed-by-hand](runs/2027-01-02.json): then the file was edited with no tool of Hermes, and the chat went on in a new agent, as after a restart

<a id="c64"></a>**c64** (code or document, partly seen). The person does not see the note. Their message is kept as they typed it, and the note is stored beside it.

- [apps/docs/content/en/user-guide/features/memory.md:72](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/features/memory.md?plain=1#L72-L72) `- The note is for the model only. It isn't shown in the chat`
- [changed-elsewhere](runs/2027-01-02.json): while a chat was open, another chat changed one memory and added one; then the first chat went on with two more messages

<a id="c65"></a>**c65** (code or document, partly seen). What the hidden review adds reaches the conversation that it came from in the same way.

- [agent/memory_delta.py:4](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/memory_delta.py?plain=1#L4-L4) `An edit made by another chat, by hand, or by an approved pending write rides the next user message instead.`
- [review-told](runs/2027-01-02.json): what the person and the same chat were told afterwards

<a id="c66"></a>**c66** (code or document, seen). When a conversation gets too long, Hermes replaces its older part with a summary. At that moment it reads the memory files again and writes the instructions anew. Older notes are then taken out.

- [agent/system_prompt.py:970-971](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/system_prompt.py?plain=1#L970-L971) `Called after context compression events. Also reloads memory from disk so the rebuilt prompt captures any writes from this session`
- [agent/memory_delta.py:162](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/memory_delta.py?plain=1#L162-L162) `Compaction rebuilt the prompt from saved memory: older notes on the kept rows`
- [made-shorter](runs/2027-01-02.json): a chat saved a memory and went on with long answers until Hermes replaced its older part with a summary; before each question the other file was changed from outside

<a id="c67"></a>**c67** (code or document, partly seen). The summary tells the model that the memory in its instructions *stays authoritative*.

- [session_rules/turns.py:320](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/session_rules/turns.py?plain=1#L320-L320) `Your persistent memory (MEMORY.md, USER.md) in the "`
- [made-shorter](runs/2027-01-02.json): a chat saved a memory and went on with long answers until Hermes replaced its older part with a summary; before each question the other file was changed from outside

<a id="c68"></a>**c68** (code or document). The command `hermes sessions refresh-prompts` makes every open conversation write its instructions anew at its next message.

- [apps/docs/content/en/user-guide/sessions.mdx:777-779](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/sessions.mdx?plain=1#L777-L779) `` - **What gets rebuilt:** the whole system prompt goes through the normal builder, so memory and `USER.md` blocks also pick up their latest saved state on that turn. ``

<a id="c69"></a>**c69** (code or document, partly seen). A change of SOUL.md or of a project's AGENTS.md brings no such note. An open conversation goes on with the old text until its instructions are written anew.

- [agent/memory_delta.py:21](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/memory_delta.py?plain=1#L21-L21) `_LABELS = {"memory": "memory", "user": "user profile"}`
- [persona-changed](runs/2027-01-02.json): then SOUL.md, the file with the character of the agent, was changed and the chat went on
- [model-changed](runs/2027-01-02.json): then the chat went on with another model

<a id="c70"></a>**c70** (code or document). For the list of skills there is a note of the same kind.

- [agent/skills_index_delta.py:1](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/skills_index_delta.py?plain=1#L1-L1) `"""Skills that change mid-conversation reach the model without a prompt rebuild.`

<a id="c71"></a>**c71** (code or document, partly seen). Apart from a branch, nothing that was only said in another conversation is in a new one until the model searches for it. The open conversation itself is left out of the results, except for parts that a summary has replaced.

- [tools/session_search_tool.py:789](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/session_search_tool.py?plain=1#L789-L789) `if current_session_id and raw_sid == current_session_id and not is_compacted_hit:`
- [old-chat](runs/2027-01-02.json): a word was said in an old chat, which was then dated 700 days back; in a new chat the model searched for it, and for a word of that new chat itself

<a id="c72"></a>**c72** (code or document, seen). By default the search is not among the tools that the model sees directly. It is one line in a list of further tools, which the model has to call in a roundabout way.

- [hermes_cli/config_defaults.py:1921](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L1921-L1921) `"computer_use", "session_search", "image_generate",`
- [instructions](runs/2027-01-02.json): the instructions and the tools of a new chat in the terminal were read, and then once more with the setting that hides rare tools turned off

<a id="c73"></a>**c73** (code or document, seen). The instructions have a sentence that tells the model to search old conversations before it asks the person to repeat something. It is only added when the search is a direct tool, and so it is missing by default.

- [agent/system_prompt.py:323](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/system_prompt.py?plain=1#L323-L323) `SESSION_SEARCH_GUIDANCE if "session_search" in names else None,`
- [agent/prompt_builder.py:301](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/prompt_builder.py?plain=1#L301-L301) `context exists, use session_search to recall it before asking them to repeat themselves.`
- [agent/system_prompt.py:380](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/system_prompt.py?plain=1#L380-L380) `valid_tool_names holds only the model-facing (post-deferral) tools.`
- [instructions](runs/2027-01-02.json): the instructions and the tools of a new chat in the terminal were read, and then once more with the setting that hides rare tools turned off

<a id="c74"></a>**c74** (code or document). What the search gives back is shortened. When the model reads a whole conversation, it gets the first 20 and the last 10 messages, and each is cut after 2000 characters. It can ask for the part between.

- [tools/session_search_tool.py:64](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/session_search_tool.py?plain=1#L64-L64) `_READ_MAX_CONTENT = 2000`
- [tools/session_search_tool.py:1004](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/session_search_tool.py?plain=1#L1004-L1004) `def _read_session(persistence, session_id: str, head: int = 20, tail: int = 10, link_profile: str | None = None) -> str:`
- [tools/session_search_tool.py:1019](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/session_search_tool.py?plain=1#L1019-L1019) `"Pass around_message_id (any id above) to scroll the middle.")`

<a id="c75"></a>**c75** (code or document). Conversations of helpers are not searched. Those of scheduled jobs come after those with people.

- [tools/session_search_tool.py:47](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/session_search_tool.py?plain=1#L47-L47) `_HIDDEN_SESSION_SOURCES = ("kanban", "subagent", "tool")`
- [tools/session_search_tool.py:56](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/session_search_tool.py?plain=1#L56-L56) `_DEMOTED_SESSION_SOURCES = ("cron",)`

<a id="c76"></a>**c76** (code or document). In a group the search finds the conversations of all people with this agent, unless a setting limits it to the one who asks.

- [apps/docs/content/en/user-guide/sessions.mdx:1138-1140](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/sessions.mdx?plain=1#L1138-L1140) `` By default (`recall_scope: shared`), the `session_search` tool searches every session the agent has, so in a group chat the agent can find and quote one member's conversation while answering another. ``

<a id="c77"></a>**c77** (code or document). When the person ends a conversation with `/new`, Hermes does not look through it for memories. Such a step exists only for connected services, and none is connected by default.

- [hermes_cli/cli_session_mixin.py:586](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/cli_session_mixin.py?plain=1#L586-L586) `# No memory manager → new_session() falls back to the inline switch path.`
- [run_agent.py:181](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/run_agent.py?plain=1#L181-L181) `"""End-of-segment memory extraction for the memory providers only; the context engine is not told."""`
- [hermes_cli/config_defaults.py:1234-1235](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L1234-L1235) `# openviking, holographic). Empty = built-in only. "provider": "",`

<a id="c78"></a>**c78** (code or document). The model can say that it will remember something and never call the tool. Then nothing is saved. The authors' guide names this as the usual reason when a fact is gone in the next conversation.

- [apps/docs/content/en/user-guide/features/memory.md:88](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/features/memory.md?plain=1#L88-L88) `` Memory only persists when the model *calls the `memory` tool* ``
- [apps/docs/content/en/user-guide/features/memory.md:95](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/features/memory.md?plain=1#L95-L95) `the model claimed a save it never made.`
- [apps/docs/content/en/user-guide/features/memory.md:86](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/features/memory.md?plain=1#L86-L86) `the first one explains the large majority of cases.`

<a id="c79"></a>**c79** (code or document). The guide lists finished work, such as a database that was moved on a certain day, among the things that are saved to memory. The tool tells the model to leave out logs of finished work.

- [apps/docs/content/en/user-guide/features/memory.md:182](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/features/memory.md?plain=1#L182-L182) `- **Completed work:** "Migrated database from MySQL to PostgreSQL`
- [tools/memory_tool.py:425](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/memory_tool.py?plain=1#L425-L425) `"completed-work logs, temporary TODO state (use session_search for those).`

<a id="c80"></a>**c80** (code or document). The guide says that the search gives messages back without cutting them. The code has limits for most messages.

- [apps/docs/content/en/user-guide/features/memory.md:287](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/features/memory.md?plain=1#L287-L287) `no LLM summarization, no truncation`
- [tools/session_search_tool.py:64](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/session_search_tool.py?plain=1#L64-L64) `_READ_MAX_CONTENT = 2000`
- [tools/session_search_tool.py:67](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/session_search_tool.py?plain=1#L67-L67) `_SCROLL_TOOL_ROW_MAX, _SCROLL_TEXT_MAX = 1500, 8000`

<a id="c81"></a>**c81** (code or document). The guide on conversations says that Hermes saves memories and skills by itself from a conversation that ends with `/new`. For the built-in memory no such code was found.

- [apps/docs/content/en/user-guide/sessions.mdx:1208-1210](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/sessions.mdx?plain=1#L1208-L1210) `anything worth keeping" if the work surfaced durable preferences or procedures; it saves memories and skills from the expiring session automatically`
- [run_agent.py:181](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/run_agent.py?plain=1#L181-L181) `"""End-of-segment memory extraction for the memory providers only; the context engine is not told."""`

<a id="c82"></a>**c82** (code or document, partly seen). The page on which file does what says that a saved memory does not reach the instructions until the next conversation. They are also written anew when a conversation is made shorter, and a change from elsewhere comes as a note.

- [apps/docs/content/en/user-guide/which-file-does-what.md:34](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/which-file-does-what.md?plain=1#L34-L34) `won't appear in the system prompt until the next session starts.`
- [apps/docs/content/en/user-guide/features/memory.md:57](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/features/memory.md?plain=1#L57-L57) `won't appear in the system prompt until the next session starts or the conversation is compacted.`
- [made-shorter](runs/2027-01-02.json): a chat saved a memory and went on with long answers until Hermes replaced its older part with a summary; before each question the other file was changed from outside
- [changed-elsewhere](runs/2027-01-02.json): while a chat was open, another chat changed one memory and added one; then the first chat went on with two more messages

<a id="c83"></a>**c83** (code or document, partly seen). A comment in the settings file speaks of reminding the agent every 10 messages to save memories. The model of the conversation gets no reminder. A hidden review starts instead.

- [cli-config.yaml.example:1071-1072](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/cli-config.yaml.example?plain=1#L1071-L1072) `# Periodic memory nudge: remind the agent to consider saving memories # every N user turns.`
- [cli-config.yaml.example:1073](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/cli-config.yaml.example?plain=1#L1073-L1073) `nudge_interval: 10 # Nudge every 10 user turns`
- [review](runs/2027-01-02.json): a chat of twelve plain messages with the setting of 15 that an installer writes; in the hidden review the model added a memory, tried to change another and tried to write a file

<a id="c84"></a>**c84** (code or document). The help of `hermes memory` says that the built-in memory is always active. Settings can turn it off.

- [hermes_cli/subcommands/memory.py:18](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/subcommands/memory.py?plain=1#L18-L18) `"Built-in memory (MEMORY.md/USER.md) is always active.")`
- [apps/docs/content/en/user-guide/features/memory.md:343-344](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/features/memory.md?plain=1#L343-L344) `` Setting **both** `memory_enabled` and `user_profile_enabled` to `false` turns the built-in stores off completely ``

<a id="c85"></a>**c85** (code or document). The guide warns not to let two processes of Hermes use one home folder, because both write memory. A terminal and the chat apps of one agent do share one, and the lock is made for that.

- [apps/docs/content/en/user-guide/features/memory.md:23](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/features/memory.md?plain=1#L23-L23) `Don't point two agent processes at the same Hermes home directory.`
- [tools/memory_tool_store.py:647-648](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/memory_tool_store.py?plain=1#L647-L648) `"""Exclusive lock on a separate .lock file so the memory file itself can still be atomically replaced."""`
- [agent/memory_delta.py:4](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/memory_delta.py?plain=1#L4-L4) `An edit made by another chat, by hand`

<a id="c86"></a>**c86** (code or document, partly seen). The instructions are also written anew, with the newest memory, when the conversation goes on with another model or in another folder.

- [agent/conversation_loop.py:980](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/conversation_loop.py?plain=1#L980-L980) `for label, attr in (("Model", "model"), ("Provider", "provider")):`
- [agent/conversation_loop.py:994-995](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/conversation_loop.py?plain=1#L994-L995) `if stored_cwd and stored_cwd != str(resolve_agent_cwd()): return False`
- [model-changed](runs/2027-01-02.json): then the chat went on with another model

<a id="c87"></a>**c87** (code or document, partly seen). The model of one agent can read the conversations of another one in the same installation if it names it in the search. That is allowed by default and is a setting. For people who reach a second agent through a shared gateway it is closed. Without a name the search stays with its own agent.

- [hermes_cli/config_defaults.py:48](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L48-L48) `"session_search": {"allow_cross_profile": True},`
- [tools/session_search_tool.py:967](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/session_search_tool.py?plain=1#L967-L967) `if cross_profile and _cross_profile_reads_confined():`
- [tools/session_search_tool.py:907](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/session_search_tool.py?plain=1#L907-L907) `users must not reach the root profile's transcripts by naming it (#87779).`
- [other-agent](runs/2027-01-02.json): the clone had a conversation with a rare word; then the model of the first agent searched for the word, once as usual and once with the name of the clone

<a id="c88"></a>**c88** (code or document). If a person comes from another agent, such as Claude Code or Codex, the setup offers to bring its lasting instructions over. The guide says that they become entries in MEMORY.md. The program for that is not in this source.

- [hermes_cli/setup_agent_import.py:75](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/setup_agent_import.py?plain=1#L75-L75) `"Hermes can bring over its settings, memories, skills and MCP servers."`
- [apps/docs/content/en/user-guide/import-from-other-agents.md:46](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/import-from-other-agents.md?plain=1#L46-L46) `` | `CLAUDE.md` (global instructions) | Memory entries in `~/.hermes/memories/MEMORY.md` | ``

<a id="c89"></a>**c89** (code or document). A conversation in a chat app does not end by itself after a pause or overnight. It goes on until somebody writes `/new`, and so a new look at memory from the start can be long in coming.

- [apps/docs/content/en/user-guide/sessions.mdx:1170](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/sessions.mdx?plain=1#L1170-L1170) `Gateway conversations do not reset after inactivity or at a daily boundary.`
- [apps/docs/content/en/user-guide/features/memory.md:82](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/features/memory.md?plain=1#L82-L82) `` the agent re-reads the updated `MEMORY.md`/`USER.md` snapshot ``

<a id="c90"></a>**c90** (code or document). Two smaller things are remembered outside memory. A to-do list and a goal belong to one conversation. An *always* to a risky command is written into the settings, `config.yaml`, and holds for all.

- [hermes_cli/goals/manager.py:634](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/goals/manager.py?plain=1#L634-L634) `return f"goal:{session_id}"`
- [run_agent.py:1148](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/run_agent.py?plain=1#L1148-L1148) `"""Replay the most recent todo tool response`
- [hermes_cli/config_defaults.py:1604-1605](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L1604-L1605) `# Permanently allowed dangerous command patterns (added via "always" approval). "command_allowlist": [],`

<a id="c91"></a>**c91** (code or document). With `/branch` the person can go on from a conversation in a new one. That one is a copy. It has the old messages and the old instructions from the start.

- [gateway/slash_commands_session.py:1579](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/slash_commands_session.py?plain=1#L1579-L1579) `parent_session_id=parent_session_id, lineage_kind=SessionLineageKind.BRANCH,`
- [gateway/slash_commands_session.py:1582](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/slash_commands_session.py?plain=1#L1582-L1582) `system_prompt=(parent.system_prompt if parent else None) or None))`

<a id="c92"></a>**c92** (code or document). A terminal shows a shortened line of what the model saves while it works, such as `🧠 memory +memory: "…"`.

- [agent/display.py:1279](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/display.py?plain=1#L1279-L1279) `return _cute_row("🧠", "memory", f"+{target}: \"{_cute_trunc(content)}\"{more}")`
- [hermes_cli/cli_init_mixin.py:138](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/cli_init_mixin.py?plain=1#L138-L138) `_raw_tp = display.get("tool_progress", "all")`

<a id="c93"></a>**c93** (code or document). An archived skill can be brought back with `hermes curator restore`. One that is used again loses the mark *stale* the next time Hermes looks.

- [agent/curator.py:264](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/curator.py?plain=1#L264-L264) `_set(name, _u.STATE_ACTIVE, "reactivated") # used again after going stale`
- [apps/docs/content/en/user-guide/features/curator.md:120](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/features/curator.md?plain=1#L120-L120) `hermes curator restore <skill>`
