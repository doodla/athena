# How Hermes Agent uses its models

[Hermes Agent](https://github.com/NousResearch/hermes-agent) is an open-source AI agent for one person or a small group. People talk to it in a terminal, in a desktop app or in chat apps such as Telegram. A model does the work. It remembers nothing between two requests, so each request has to carry everything that the model should know. This study asks how Hermes splits work between conversations, what each conversation is given to read, which model does what, and where the tokens go. It measures what can be measured without a provider.

It describes one version of Hermes, release v1.1.3, commit [`2973aca`](https://github.com/NousResearch/hermes-agent/tree/2973acab88a1580343b65a9811748f0c3e14840f), with the settings that its installer writes. It comes from reading the source. 49 of its 76 claims were also seen, whole or in part, by [running Hermes's own code](#what-was-tried) with a script in place of the model, or with [a real model](#what-a-real-model-did). Tokens are counted at four characters each, so sizes can be compared with each other but are not a bill. Most statements link to a numbered claim at the end, with the exact lines or the run behind it. Terms are explained under [Words used here](#words-used-here). Hermes is very large. What was left out is listed under [Limits](#limits). Five other studies describe [how Hermes handles a piece of work](../hermes-work-handling/README.md), [how it keeps long-running sessions going](../hermes-long-running-sessions/README.md), [how it works with its human](../hermes-working-with-its-human/README.md), [how it remembers](../hermes-memory/README.md) and [what its agents and tools agree on](../hermes-protocols/README.md). What its agents may do, and how they could be misled, is the subject of [Trust and security in Hermes Agent](../hermes-trust-and-security/README.md).

## The short answer

- **How work is split.** Mostly it is not. The model that talks with the person also does the work, and it decides itself whether to start a helper [[c1]](#c1). In six small jobs Claude Sonnet started none [[c74]](#c74). Conversations of their own have helpers [[c3]](#c3) and scheduled jobs [[c12]](#c12). A hidden review looks at the main conversation from time to time [[c13]](#c13), and after most answers the whole of it is sent again to guess the next message [[c17]](#c17).
- **Which model.** One. The person's main model also writes titles and summaries, checks risky commands and runs the hidden review, unless the settings say otherwise [[c20]](#c20).
- **What a conversation is given.** A new chat in the terminal begins with about 41,000 characters before the person's message. About 29,000 of them describe tools [[c34]](#c34). Skills are only listed, and opened when needed [[c37]](#c37). Memory is there whole [[c38]](#c38). A helper gets no memory [[c6]](#c6) and nothing of the conversation, only what the main model writes for it [[c3]](#c3).
- **Where the tokens go.** Into repetition. Each request sends everything again. In a task of ten requests, 87 of every 100 tokens had been sent before [[c44]](#c44). And a conversation may grow to about half a million tokens before it is shortened [[c45]](#c45). So much of Hermes is built to have the repeated part read from the provider's cache, where it is cheap [[c31]](#c31) [[c49]](#c49) [[c52]](#c52).
- **Whether helpers save tokens.** Not at once. With a helper the same reading cost a little more than without. Afterwards each step in the main conversation was much cheaper [[c57]](#c57) [[c58]](#c58). A small program written by the model was cheap to run and left little behind [[c10]](#c10) [[c57]](#c57).
- **What a person can see.** Hermes writes down what nearly every answer of a model used [[c66]](#c66). But /usage, which shows the open chat, leaves out most side jobs and the tokens of helpers [[c68]](#c68) [[c69]](#c69). No total of tokens or money stops a piece of work [[c62]](#c62).

See [Weak points](#weak-points).

## Who reads what

Each row is a conversation or a request of its own. By default all of them use the main model [[c20]](#c20) [[c7]](#c7), except that a picture may go to another one if the main model is not known to see [[c30]](#c30) [[c22]](#c22).

| Who | When | What it is given | What comes back |
| --- | --- | --- | --- |
| The main conversation | For each message, when a helper or a command in the background has finished, and again after each round of tools [[c44]](#c44) | Tools, instructions, memory, project files, all that was said [[c32]](#c32) | The answer, or calls of tools |
| A helper | When the main model starts one [[c1]](#c1) | Fewer tools, its own instructions, the list of skills, project files, and what the main model writes for it [[c4]](#c4) [[c5]](#c5). No memory [[c6]](#c6) and nothing of the conversation [[c3]](#c3) | Its last answer, up to 24,000 characters [[c9]](#c9) |
| A scheduled job | At its time | A new conversation with the agent's character and memory [[c12]](#c12) | Its answer |
| The hidden review | After ten messages of the person or fifteen steps of the model, sooner if something was learned [[c14]](#c14) | The whole conversation once more, with the same list of tools and instructions [[c13]](#c13) | Changes to memory or skills |
| The question before it | Before some reviews | Only what the person wrote [[c16]](#c16) | Yes or no |
| The guess at the next message | After nearly every answer in the terminal and the desktop app [[c17]](#c17) | The whole conversation once more | One line, shown to the person |
| The title | At the first message, and again if that named no subject | Up to 1000 characters of it [[c23]](#c23) | A title |
| The check of a command | When a command looks risky | Rules, the command, the reason [[c25]](#c25) | One word |
| The check of a new job | Sometimes, when the model makes a scheduled job [[c26]](#c26) | The person's message and the job | Whether the person asked for it |
| The summary | When the conversation is near the size at which it is shortened [[c28]](#c28), or from half that size when the person stays away [[c56]](#c56) | The older part, up to a limit [[c27]](#c27) | A text that takes its place |
| The keep-alive | Shortly before the cache runs out [[c52]](#c52) | The last request once more | Nothing that is used |
| A side question, /btw | When the person asks one | A copy of the conversation [[c19]](#c19) | An answer outside the conversation |
| The description of a picture | When the main model is not known to see | The picture [[c30]](#c30) | Words |

The main model has three ways to keep a conversation small. It can ask for many things in one answer, and its instructions tell it to [[c11]](#c11). It can write a program that calls the tools and prints only what matters [[c10]](#c10). And it can start a helper, which is meant for work that needs much reasoning or would flood the conversation, and not for mechanical steps [[c1]](#c1) [[c2]](#c2).

Up to ten helpers of one call run at the same time, and they cannot start more. A single question from the command line gets two at most [[c8]](#c8).

## What a request holds

This is what the first request weighs, in characters. For the first three the person wrote only "Hello." [[c34]](#c34) [[c5]](#c5)

| Where | Tools | Instructions | Conversation |
| --- | --- | --- | --- |
| Terminal | 29,186 | 12,017 | 6 |
| Desktop app | 30,186 | 13,249 | 6 |
| Telegram | 29,186 | 12,445 | 6 |
| Scheduled job, told to check the disk | 27,287 | 10,233 | 1,336 |
| A helper, told to read six files | 20,214 | 9,722 | 86 |

The machine of this study lacked a browser and a key for the service that connects Hermes with other apps. If every tool were there, Hermes's own record puts the fixed part of a chat in the terminal at 10,494 tokens of tools and about 3,100 of instructions [[c35]](#c35).

**Tools** weigh most. The longest texts are those on helpers, on changing skills and on programs [[c36]](#c36). Rarely used tools are hidden behind three small ones, which saved about a fifth here [[c41]](#c41). One of the three names the hidden ones, as far as there is room.

**Instructions** stand in three parts. What changes least comes first, so that the cache can use as much as possible [[c32]](#c32):

| Part | What is in it | How it is kept small |
| --- | --- | --- |
| Who the agent is and how it works | Character, rules for good work, rules for the place where it talks | |
| The project | AGENTS.md and the like, the state of the folder [[c40]](#c40) | Shortened above a limit, which is at least 20K characters [[c39]](#c39) |
| What changes more often | The list of skills, the two memory files (notes, and what is known of the person), the date | One line for each skill [[c37]](#c37). Memory has fixed limits [[c38]](#c38) |

All of this is made once for a conversation and then sent unchanged until the conversation is shortened or the model is changed [[c31]](#c31). Even the date has no hour in it, so that it stays the same [[c33]](#c33).

**The conversation** grows mostly through results of tools. Hermes cuts big ones. From a file of 560,000 characters about 52,000 came through from the terminal and about 67,000 from the tool for files [[c42]](#c42). A part of a file that is read again unchanged is not sent again, unless the conversation was shortened in between [[c43]](#c43).

## Where the tokens go

### In one task

The model read nine small files one after another. Each request held all that came before it [[c44]](#c44):

| Request | Characters in it | Tokens read from the cache | New tokens |
| --- | --- | --- | --- |
| 1 | 41,247 | 0 | 10,311 |
| 2 | 43,867 | 10,311 | 655 |
| 5 | 51,727 | 12,276 | 655 |
| 10 | 64,829 | 15,551 | 655 |

Over the whole task 55 percent of the characters were tools, 23 percent instructions, and 22 percent the conversation. Asking for all nine files in one answer took 26,443 tokens in place of 132,585. The price fell by only about a third, because repeated tokens are cheap [[c48]](#c48).

In long work this adds up. By default a conversation with Claude Sonnet 4.6 may grow to about half a million tokens, and then every step reads all of them [[c45]](#c45). What the model thinks comes on top, and this study did not measure it [[c46]](#c46).

### Alone, with a helper, or with a program

The same six files of 30,000 characters were read in three ways. Then ten small steps followed in the same conversation [[c57]](#c57) [[c58]](#c58).

The prices are for what was sent. What the model writes is not in them, and the ten steps include the last answer. With a helper, the tokens are those of both agents.

| Who read them | Tokens sent for it | Price of these | Left in the main conversation, in characters | Price of the ten steps after it |
| --- | --- | --- | --- | --- |
| The main agent | 255,381 | $0.2927 | 220,070 | $0.2101 |
| A helper | 267,682 | $0.3246 | 4,773 | $0.0396 |
| A program | 20,866 | $0.0426 | 2,335 | $0.0381 |

The helper cannot use the main agent's cache, because its tools and instructions differ [[c59]](#c59). Helpers of one call could use each other's, but by default they start too close together for that [[c60]](#c60). This follows from the rule that a request can be read from the cache only once its answer has begun. The stand-in kept to that rule, and so says Hermes's own note. The helper's report in this run was one sentence, written beforehand. A longer one leaves more behind and makes the later steps dearer. The program is cheapest, but it fits only where the steps need no judgement between them [[c2]](#c2).

### Beside the conversation

After nearly every answer Hermes sends the whole conversation once more, to guess the next message. Nearly all of it comes from the cache, but it grows with the chat [[c17]](#c17). A test on some new machines does the same to find tasks worth repeating [[c18]](#c18).

In a chat of eleven short messages Hermes also sent a request for a title, one short question whether to review, and after the tenth message the regular review [[c14]](#c14). The question was answered with no. The title and the question were a few hundred tokens each [[c23]](#c23) [[c16]](#c16). The review found nothing to save. It sent the whole conversation once more, nearly all of it from the cache [[c13]](#c13). A real review may take up to 16 requests [[c15]](#c15). The gateway, which asks for the guesses, was not running there, so they were measured in a chat of their own.

Single requests are not put into the cache, as nothing would read them again [[c50]](#c50). OpenRouter is also asked to keep whole answers for a few minutes, but that helps only if the very same request comes twice [[c47]](#c47).

A long conversation is shortened by one request for a summary [[c27]](#c27). After that most of the next request is new to the cache [[c61]](#c61). Hermes writes the summary ahead, so that it is there in time [[c28]](#c28). If the chat ends there, it was for nothing [[c29]](#c29).

### While the person is away

A provider forgets what it has kept after some minutes. With Claude that is five at first. After the first pause that outlasts the cache, Hermes asks for an hour [[c51]](#c51). So that the cache lives on, Hermes sends the last request again shortly before, up to three times for each message [[c52]](#c52). In a run that really waited 18 minutes these were the three. The stand-in never forgets, so the run shows when Hermes sends them, and not that a real cache survives:

| Request | Tokens read from the cache | New tokens |
| --- | --- | --- |
| Keep-alive 1 | 10,410 | 0 |
| Keep-alive 2 | 10,410 | 0 |
| Keep-alive 3 | 10,410 | 0 |

It does this only when it costs less than starting anew [[c53]](#c53). No setting turns off these requests alone [[c54]](#c54). During a long tool or a long answer they go out as well [[c55]](#c55). When they are used up, a chat that is at least half as long as the size for shortening is shortened, if it has grown enough. In others old results of tools go to files once the cache has run out, if that saves enough [[c56]](#c56).

## What Hermes knows of its own use

| Where | What it shows | What is missing |
| --- | --- | --- |
| The database of Hermes [[c66]](#c66) | Nearly every answer, with side jobs under their own names [[c67]](#c67) | Summaries made with /compress or while the person is away, and side jobs for which the provider gives no numbers |
| `/usage` [[c68]](#c68) | The open chat, and the credit at OpenRouter | Most side jobs, tokens of helpers [[c69]](#c69), the cost of the chat. "Input tokens" leaves out the cache |
| `/insights` [[c70]](#c70) | All chats of the last days, with side jobs | The cost, which job used what, and most side jobs in the list by place |
| `/context` [[c73]](#c73) | What fills the window, by kind | The sizes of the kinds are estimates |
| The page with tokens in the web dashboard [[c71]](#c71) | Tokens, in all, by day and by model | It is hidden by default. What is read from the cache or written into it is missing, and side jobs are only in the list by model |
| The file for programs [[c72]](#c72) | The chat, each side job and the sum | Tokens of helpers, and what side jobs read from the cache. The cost of keep-alives counts twice. It exists only for a single question from the command line |

Only the hidden review has a limit on tokens, and with Claude it is rarely reached [[c15]](#c15). The main agent and its helpers have none [[c62]](#c62). A model that repeats the same call is told to do something else [[c63]](#c63). This study found two cases in which Hermes asks before it spends: a person chooses a very expensive model [[c65]](#c65), or changes the model in the middle of a long chat [[c64]](#c64).

The notes in the source do not always agree with the code. The settings file of the installer says that side jobs use a model of another company, which is not so [[c22]](#c22). One comment says that side jobs are missing from the numbers of the dashboard, and the list by model has them [[c71]](#c71). One calls the model for titles a cheap one [[c24]](#c24). The documents call an expensive model waste for checking commands, and that is what a person with an expensive main model gets [[c21]](#c21).

## What was tried

Hermes's own code ran with a script in place of the model and a stand-in for the provider, which counted tokens and remembered what was marked for its cache. [scenes.py](runs/scenes.py) is the program. The record [2027-01-02.json](runs/2027-01-02.json) holds every number.

| Observation | What was done | Claims |
| --- | --- | --- |
| [places](runs/2027-01-02.json) | A first message, Hello., was sent from each place, a scheduled job ran, and the first request of each was weighed | [[c34]](#c34) [[c40]](#c40) |
| [parts](runs/2027-01-02.json) | The same first request from the terminal was taken apart | [[c32]](#c32) [[c36]](#c36) [[c37]](#c37) |
| [memory-full](runs/2027-01-02.json) | Both memory files were filled to their limits, and a new chat was opened | [[c38]](#c38) |
| [hidden-tools](runs/2027-01-02.json) | The tools of a first request were weighed as installed, and again with tools.tool_search.enabled off | [[c41]](#c41) |
| [steps](runs/2027-01-02.json) | The model read nine files of about 2,000 characters one after another, a request for each, and then answered | [[c31]](#c31) [[c44]](#c44) |
| [steps-together](runs/2027-01-02.json) | The same nine files were asked for in one answer of the model | [[c45]](#c45) [[c46]](#c46) [[c48]](#c48) |
| [marks](runs/2027-01-02.json) | The cache marks in the requests of that task were looked up | [[c49]](#c49) |
| [hand-over](runs/2027-01-02.json) | Six files of 30,000 characters were read one by one by the main agent, then by a helper, then by one program of the tool execute_code, and the answer was the same | [[c3]](#c3) [[c10]](#c10) [[c57]](#c57) [[c58]](#c58) |
| [helper-first](runs/2027-01-02.json) | The first request of that helper was weighed beside the first of its main agent | [[c5]](#c5) [[c7]](#c7) [[c59]](#c59) |
| [siblings](runs/2027-01-02.json) | The model started three helpers with one call; the stand-in took three seconds for each answer | [[c4]](#c4) [[c60]](#c60) |
| [siblings-wait](runs/2027-01-02.json) | The model started three helpers with one call, and prefix_stagger_seconds was set to 60; the stand-in took three seconds for each answer | [[c60]](#c60) |
| [big-results](runs/2027-01-02.json) | A file of 560000 characters was read in five ways | [[c42]](#c42) [[c43]](#c43) |
| [beside](runs/2027-01-02.json) | A person wrote eleven messages to one chat, each answered in words, and every request to a model was listed | [[c13]](#c13) [[c14]](#c14) [[c16]](#c16) [[c20]](#c20) [[c23]](#c23) [[c24]](#c24) [[c50]](#c50) |
| [guess](runs/2027-01-02.json) | A person wrote four messages, and after each answer Hermes's own function for it was called, as the gateway does, to guess the next message | [[c17]](#c17) [[c20]](#c20) |
| [guess-books](runs/2027-01-02.json) | The books of that chat were read | [[c17]](#c17) |
| [approval](runs/2027-01-02.json) | Hermes's own check of a risky command was asked about one | [[c20]](#c20) [[c25]](#c25) |
| [books](runs/2027-01-02.json) | The books that Hermes keeps of that chat were read from its database | [[c66]](#c66) [[c67]](#c67) [[c68]](#c68) [[c71]](#c71) |
| [helper-books](runs/2027-01-02.json) | The model let a helper read a file, and the books were read | [[c69]](#c69) |
| [shrink](runs/2027-01-02.json) | With a window of 100,000 tokens, the model read nine files of about 40,000 characters one by one | [[c20]](#c20) [[c27]](#c27) [[c29]](#c29) [[c61]](#c61) |
| [summary-unused](runs/2027-01-02.json) | Another chat read only five of the files, and the person did not write again | [[c28]](#c28) [[c29]](#c29) |
| [idle](runs/2027-01-02.json) | A person asked one thing in the terminal, went away for 18 minutes and came back; the clock was not moved | [[c51]](#c51) [[c52]](#c52) |
| [idle-books](runs/2027-01-02.json) | The books of that chat were read | [[c67]](#c67) |

## What a real model did

In six short runs Claude Sonnet took the place of the model, played by agents of Claude Code that had instructions of their own ([model.py](runs/model.py), [2027-01-02-model.json](runs/2027-01-02-model.json)). A plus sign joins calls that stood in one answer [[c74]](#c74).

The model was Claude Sonnet 5.6, and the prices elsewhere on this page are those of Sonnet 4.6. The shares are rounded.

| Job | Requests | What the answers held | Tokens sent | Tools / instructions / conversation |
| --- | --- | --- | --- | --- |
| On which days were payments refused? Eight logs | 3 | search_files + search_files; execute_code; answer | 34,378 | 64% / 33% / 3% |
| The same again | 2 | search_files + search_files; answer | 22,647 | 65% / 34% / 2% |
| The bug in each of four modules | 3 | search_files; read_file + read_file + read_file + read_file; answer | 37,416 | 59% / 31% / 11% |
| The same again | 4 | skill_view + search_files; read_file + read_file + read_file + read_file; terminal; answer | 64,401 | 45% / 24% / 31% |
| Rename a function in five files, and test | 3 | search_files + search_files; execute_code; answer | 35,079 | 63% / 33% / 5% |
| The same again | 3 | search_files + search_files; execute_code; answer | 34,475 | 64% / 33% / 3% |

All six were done rightly [[c76]](#c76). In jobs of this size the fixed part is most of what is sent [[c75]](#c75). They are too few and too small to say how a model divides long work.

## Why it is built this way

*Stated* means that the authors give the reason. *Inferred* means that the reason is this study's reading. Every cost of changing is this study's estimate: low for one setting or function, medium for a few parts, high for many.

**One fixed beginning.** The instructions are made once and stay the same for the whole conversation.

- Instead of: Put the newest memory and the time into each request.
- Cost: What changes meanwhile reaches the model only through a message, until the conversation is shortened or a new one begins.
- Cost of changing it: High (inferred): memory, skills and the cache all rely on it.
- Reason: *stated*. "so the upstream prefix cache stays warm." ([agent/system_prompt.py:4](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/system_prompt.py?plain=1#L4-L4)) [[c31]](#c31) [[c33]](#c33) [[c32]](#c32)

**The task is a message, not an instruction.** What a helper is to do stands in its first message. Its instructions are the same as those of its siblings.

- Instead of: Write the task into the instructions of each helper.
- Cost: The instructions cannot fit the task.
- Cost of changing it: Low (inferred): one function.
- Reason: *stated*. "sibling children then send one identical system prompt, which is what lets them read each other's prompt cache" ([agent/subagents/progress.py:204-205](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/subagents/progress.py?plain=1#L204-L205)) [[c4]](#c4) [[c60]](#c60)

**Review with the same model.** The hidden review runs on the main model and sends the whole conversation once more.

- Instead of: Give a short version to a cheaper model.
- Cost: A side job is paid at the price of the main model.
- Cost of changing it: Low (inferred): a setting does it, and then a short version is sent.
- Reason: *stated*. "When auxiliary.background_review.{provider,model} routes it to a DIFFERENT model the cache is cold anyway, so the fork replays a compact digest instead." ([agent/background_review.py:288-289](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/background_review.py?plain=1#L288-L289)) [[c13]](#c13)

**First five minutes, then an hour.** A chat asks for the longer cache only after the short one has run out once.

- Instead of: Ask for the long one from the start.
- Cost: The first long pause is paid in full.
- Cost of changing it: Low (inferred): one setting.
- Reason: *stated*. "A chat that never pauses (back-to-back tool loops) would pay the premium on every write for nothing" ([agent/prompt_cache_lifecycle/tier.py:5-6](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/prompt_cache_lifecycle/tier.py?plain=1#L5-L6)) [[c51]](#c51)

**Ask for many things at once.** Every model is told to put independent calls into one answer.

- Instead of: Leave it to the model.
- Cost: A few lines in every conversation.
- Cost of changing it: Low (inferred): one paragraph.
- Reason: *stated*. "collapses N turns into one, cutting both latency and the resent-context cost that compounds over a long conversation." ([agent/prompt_builder.py:456-457](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/prompt_builder.py?plain=1#L456-L457)) [[c11]](#c11) [[c48]](#c48)

**No limit on requests.** One message may lead to any number of requests.

- Instead of: Stop after a fixed number.
- Cost: A model that goes in circles is warned, but little besides the person stops it.
- Cost of changing it: Low (inferred): one setting.
- Reason: *stated*. "caps caused silent mid-task truncation" ([hermes_cli/config_defaults.py:58](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L58-L58)) [[c62]](#c62) [[c63]](#c63)

**At most two helpers for a single question.** A single question from the command line can start only two helpers.

- Instead of: The same limit as in a chat.
- Cost: A large question cannot be spread widely.
- Cost of changing it: Low (inferred): one setting.
- Reason: *stated*. "subagents each re-pay a cold system prompt and re-explore the repo" ([agent/oneshot_footprint.py:13-14](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/oneshot_footprint.py?plain=1#L13-L14)) [[c8]](#c8) [[c59]](#c59)

**Never spend on another account.** A side job that cannot reach the chosen provider or its named replacements is given up. Pictures are an exception.

- Instead of: Try whatever other account is there.
- Cost: The chat keeps its plain first title, and the person is asked about a risky command.
- Cost of changing it: Low (inferred): one function.
- Reason: *stated*. "guessing "whatever else is logged in" bills an account they never pointed this session at" ([agent/auxiliary_client.py:4330-4331](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/auxiliary_client.py?plain=1#L4330-L4331)) [[c22]](#c22)

**No mark without a reader.** Single requests are not put into the cache.

- Instead of: Treat all requests alike.
- Cost: None that this study found.
- Cost of changing it: Low (inferred): one function.
- Reason: *stated*. "A marker there only buys a cache write (1.25x input at 5m, 2x at 1h) that nothing ever reads." ([agent/prompt_caching.py:40-41](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/prompt_caching.py?plain=1#L40-L41)) [[c50]](#c50)

**One model for everything.** Side jobs use the main model unless somebody changes it.

- Instead of: Choose a cheap model of the same provider for small jobs.
- Cost: Small jobs cost the price of the big model.
- Cost of changing it: Low (inferred): a setting for each job.
- Reason: *inferred*. This study's reading: it works as soon as one key is there, and the person's choice of a provider is kept. [[c20]](#c20) [[c22]](#c22)

**Let the model divide the work.** No code decides when a helper is started. A description tells the model when it makes sense.

- Instead of: Plan first, and give each step to an agent by rule.
- Cost: The model can choose badly, and nobody measures whether a helper paid off.
- Cost of changing it: Medium (inferred): the limits are in code, and the choice is in words.
- Reason: *inferred*. This study's reading: most work of one person is short, and a planner would cost a request before anything happens. [[c1]](#c1) [[c2]](#c2) [[c74]](#c74)

## Weak points

Each has the strongest defence the study could find. How severe each is, how much it matters to a person and how hard it is to change are this study's estimates.

1. **No amount of tokens or money ends a piece of work** (severity major, impact high, effort to fix medium). A model that goes round in circles can go on for hours on the person's account. In the terminal it is warned, and most repeated calls are refused. Only too many web searches or helpers end the work. Hermes estimates what each answer costs, and compares no total of it with a limit. [[c62]](#c62) [[c63]](#c63) [[c66]](#c66) [[c45]](#c45)
   *Defence:* Limits on requests broke off good work without a word. A person can set a limit on requests, or stop the work at any time.
2. **Small jobs on the big model** (severity major, impact medium, effort to fix low). Titles, checks of commands and summaries all go to the main model. The documents call an expensive one waste for the checks, and the code for titles speaks of a cheap one. Hermes asks when a person picks a very expensive model, but this study found no word there on side jobs. [[c20]](#c20) [[c21]](#c21) [[c24]](#c24) [[c65]](#c65)
   *Defence:* It works with a single key and, apart from pictures, sends nothing to a provider that the person did not choose. The title and the check are tiny. Settings change it for each side job.
3. **The view of a chat leaves things out** (severity major, impact medium, effort to fix low). A person who types /usage sees "Input tokens: 0" above a total of a hundred thousand, with no word on the difference. Titles, reviews and the tokens of helpers are missing, and nothing says so. Neither this view nor /insights shows what the chat cost, although Hermes has estimated it. [[c68]](#c68) [[c67]](#c67) [[c69]](#c69) [[c70]](#c70)
   *Defence:* The books hold the side jobs too, and /insights adds up all tokens. /usage shows what the key has used at OpenRouter. An estimate shown as money could be taken for the bill.
4. **A large fixed part for small jobs** (severity minor, impact medium, effort to fix medium). In small jobs about half to two thirds of all that is sent describes tools, and most of them are not used. The longest text is about helpers, and no helper was used. [[c75]](#c75) [[c34]](#c34) [[c36]](#c36)
   *Defence:* After the first request it is read from the cache at a low price. Rare tools are hidden already. A tool that is not described may not be used when it is needed.
5. **Each helper pays for its start** (severity minor, impact low, effort to fix low). A helper gets its own instructions and its own shorter list of tools, so nothing of the main agent's cache fits. Helpers of one call could share theirs, but by default they start too close together for that. Given the same files to read, main agent and helper together cost more than the main agent alone. [[c59]](#c59) [[c60]](#c60) [[c57]](#c57) [[c58]](#c58) [[c5]](#c5)
   *Defence:* The main conversation stays small, which saved more than that within ten further steps. Waiting for the first helper makes the others start later, and a setting does it.
6. **Work ahead that nobody uses** (severity minor, impact medium, effort to fix low). Hermes spends tokens on what the person may do next: a guess at the next message after nearly every answer, a summary in advance, and up to three repeated requests while they are away. Each guess reads the whole conversation again, so it costs more the longer the chat is. Nobody is asked. The repeated requests have no setting of their own. [[c17]](#c17) [[c29]](#c29) [[c52]](#c52) [[c54]](#c54)
   *Defence:* The guess reads from the cache at a low price, becomes rare when it is not used, and has a setting. The repeated requests are sent only when they cost less than starting anew. The summary spares a wait in the middle of work, is kept for a return, and has a setting.
7. **Notes in the code that are out of date** (severity minor, impact low, effort to fix low). The settings file of the installer says that side jobs use a model of another company, and the code refuses that once a provider is chosen. A comment says that the numbers in the dashboard miss all side jobs, and one of its lists has them. The note on titles speaks of a cheap model. Whoever reads these to learn where tokens go is misled. [[c22]](#c22) [[c71]](#c71) [[c24]](#c24)
   *Defence:* The documents for users have the first point right. The second comment errs on the careful side.

## One message as a set of states

The states are this study's reading, and no such table stands in the source. They follow one message of a person in a chat, from the first request to the time after the answer.

```mermaid
stateDiagram-v2
    state "A message is there and the request is put together" as new
    state "The model reads everything and answers" as asked
    state "Tools run" as tools
    state "A summary takes the place of the older part" as short
    state "The person has the answer and the cache is alive" as idle
    state "The cache has run out" as cold
    state "Nobody comes back" as over
    [*] --> new
    new --> asked: it goes out
    new --> short: it is already too long
    asked --> tools: the model wants tools
    tools --> asked: results come back
    tools --> short: it has become too long
    short --> asked: the summary is there
    asked --> idle: the answer is final
    tools --> idle: a limit was passed
    idle --> idle: a guess at the next message
    idle --> idle: the same request again
    idle --> asked: the person writes
    idle --> cold: no more such requests
    cold --> asked: the person writes
    cold --> over: nobody writes
    over --> [*]
```

| From | To | What happens | Who decides | Only if | Tries again | Claims |
| --- | --- | --- | --- | --- | --- | --- |
| A message is there and the request is put together | The model reads everything and answers | The request is put together | code | the conversation is below the size at which it is shortened |  | [[c34]](#c34) [[c31]](#c31) |
| A message is there and the request is put together | A summary takes the place of the older part | The request is put together | code | the conversation has reached the size at which it is shortened |  | [[c45]](#c45) |
| The model reads everything and answers | Tools run | The model has answered | code | the answer asks for tools |  | [[c44]](#c44) [[c11]](#c11) |
| Tools run | The model reads everything and answers | The results are there | code | the conversation is below the size at which it is shortened |  | [[c44]](#c44) [[c42]](#c42) |
| Tools run | A summary takes the place of the older part | The results are there | code | the conversation has reached that size |  | [[c27]](#c27) [[c61]](#c61) |
| A summary takes the place of the older part | The model reads everything and answers | The summary is there. Then most of the next request is new to the cache | code |  |  | [[c61]](#c61) |
| The model reads everything and answers | The person has the answer and the cache is alive | The model has answered | code | the answer asks for no tool |  | [[c44]](#c44) [[c52]](#c52) |
| Tools run | The person has the answer and the cache is alive | The model asks for one more | code | a limit on web searches or helpers was passed, or in a chat app one tool has failed in too many ways |  | [[c62]](#c62) [[c63]](#c63) |
| The person has the answer and the cache is alive | The person has the answer and the cache is alive | The person has the answer. Then the conversation is sent once more to guess the next message | code | it is the terminal or the desktop app, and the model has answered at least twice, calls of tools included |  | [[c17]](#c17) |
| The person has the answer and the cache is alive | The person has the answer and the cache is alive | The cache is about to run out. Then the last request is sent again | code | fewer than three such requests since the last message, the prices are known, and it pays | up to three times for each message of the person | [[c52]](#c52) [[c53]](#c53) |
| The person has the answer and the cache is alive | The model reads everything and answers | The person writes. Then most of it is read from the cache | human |  |  | [[c49]](#c49) [[c52]](#c52) |
| The person has the answer and the cache is alive | The cache has run out | The cache is about to run out. Then if it was used up or the cache was gone, a chat that is long enough is shortened | code | the three requests are used up, they found no cache twice, the prices are not known, or it does not pay |  | [[c52]](#c52) [[c53]](#c53) [[c56]](#c56) |
| The cache has run out | The model reads everything and answers | The person writes. Then what is left of it is paid for anew, and with Claude it is kept for an hour | human |  |  | [[c51]](#c51) |
| The cache has run out | Nobody comes back | The person does not write again | human |  |  | [[c29]](#c29) |

## Failures that nothing handles

- A piece of work runs in circles and uses tokens for hours. No total of tokens or money ends it. Unless it passes the limit on web searches or helpers, a person has to stop it. [[c62]](#c62) [[c63]](#c63)
- The main model is an expensive one. Every title, check, summary and review is paid at its price. The documents say so, and this study found no notice on the screen. [[c20]](#c20) [[c21]](#c21)
- A summary is written ahead and the person never comes back. It was paid for nothing. [[c29]](#c29)
- A person looks at /usage to see what a chat used. Titles, summaries and reviews are not in it, and nothing says so. [[c67]](#c67) [[c68]](#c68)
- A helper reads again what the main agent has read. This study found nothing that notices it. [[c3]](#c3) [[c57]](#c57)

## Limits

- The counts of tokens are not a provider's. A stand-in counted one token for four characters, which is Hermes's own rule of thumb. Real counts differ with the model and the language. So the sizes can be compared with each other, and they are not a bill.
- The script had its answers ready: the report of the helper was one sentence, the summary had about 5,700 characters, and the review had nothing to save. With a longer report, more stays in the main conversation and each later step costs more. Conversations were shortened in a window of 100,000 tokens, which is a tenth of the real one.
- The stand-in kept in its cache whatever Hermes had marked, for as long as a run lasted. A real provider forgets after minutes and misses now and then. The prices are for Claude Sonnet 4.6. What the model writes and thinks is not in them.
- In most runs the model was a script with fixed steps. They do not show how often a real model starts helpers, writes programs or asks for things together. In six short runs Claude Sonnet took its place, played by agents of Claude Code that had instructions of their own. These jobs were small. Nothing here measures a long day of work.
- The machine had no browser and no service for connections, so the measured requests lack some tools that a full installation has. The record that Hermes keeps of its fixed part has them.
- No provider, chat app, desktop app or gateway was running. The guess at the next message was asked for by the script, with Hermes's own function, where the gateway would do it. For the apps an agent was built with the tools that Hermes chooses for them. For Telegram the text that the gateway adds about the chat is missing. What goes out during a long tool or a long answer, and what happens to an idle chat when its cache runs out, were read and not seen. The sizes at which a conversation is shortened are in the study of long-running sessions.
- The study follows one person with the settings of an installer and Claude over OpenRouter. Other models get partly other instructions. Providers that keep a cache without marks, subscriptions, and OpenAI's own way to shorten a conversation were only touched.
- Left out: several models that answer together (Mixture of Agents), the task board (Kanban), goals that run on by themselves, several agents in one room, voice, other coding programs as helpers, memory services of other companies, plugins, outside tool servers, and the upkeep of skills by a model, which is off by default.
- The desktop app, the web dashboard and the chat apps have views of their own for tokens. Only those of the terminal were followed.

## Words used here

- **cache**: What a provider keeps of a request for a while, so that the same beginning can be read again at a lower price.
- **conversation**: A list of messages that a model is sent as a whole with each request.
- **helper**: A second agent with a conversation of its own, which the main agent starts for a part of the work. Hermes says subagent.
- **hidden review**: A look back at the conversation after some answers, which the person does not see. It decides what to keep in memory or in a skill.
- **instructions**: The text that stands before the conversation in every request and tells the model who it is and how to work.
- **keep-alive**: The last request, sent again only so that the provider's cache lives on.
- **OpenRouter**: A service that passes requests on to the providers of many models and sends one bill.
- **program**: Here: a short piece of Python that the model writes, and that calls Hermes's tools.
- **provider**: The company that runs the model and is paid for the tokens.
- **side job**: A request to a model beside the conversation, such as for a title.
- **skill**: A text that says how a kind of work is done.
- **token**: The piece of text that models count and providers charge for. Hermes estimates four characters for one.
- **tool**: Something that the model can ask Hermes to do, such as to read a file.
- **window**: How much a model can read in one request.

## Claims

Each claim with the lines behind it, and the runs in which it was seen. *Partly seen* means that a run showed a part of it.

<a id="c1"></a>**c1** (code or document, partly seen). By default the model that talks with the person also does the work. It decides itself whether to hand a part to a helper. The description of that tool names three uses: parts that need much reasoning, work that would flood the conversation, and independent parts that can run side by side.

- [tools/delegate_task_tool.py:66](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/delegate_task_tool.py?plain=1#L66-L66) `USE FOR: reasoning-heavy subtasks, work that would flood your context, or independent parallel workstreams.`
- [model-logs-1](runs/2027-01-02-model.json): a person asked on which days payments were refused; the folder held eight logs of about 30,000 characters
- [model-logs-2](runs/2027-01-02-model.json): a person asked on which days payments were refused; the folder held eight logs of about 30,000 characters
- [model-bugs-1](runs/2027-01-02-model.json): a person asked for the one bug in each of four modules of about 3,000 characters
- [model-bugs-2](runs/2027-01-02-model.json): a person asked for the one bug in each of four modules of about 3,000 characters
- [model-rename-1](runs/2027-01-02-model.json): a person asked to rename a function in a folder of five small files, and to see that the test passes; this study ran the test again afterwards
- [model-rename-2](runs/2027-01-02-model.json): a person asked to rename a function in a folder of five small files, and to see that the test passes; this study ran the test again afterwards

<a id="c2"></a>**c2** (code or document, not run). The same description says what a helper is not for: several mechanical steps, for which there is the tool execute_code, and a single call.

- [tools/delegate_task_tool.py:68](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/delegate_task_tool.py?plain=1#L68-L68) `- Mechanical multi-step work with no reasoning needed -> execute_code`

<a id="c3"></a>**c3** (code or document, partly seen). A helper has a conversation of its own. It is told nothing of the main one except what the main agent writes for it. Of its conversation only the last answer comes back. Hermes adds how it ended and which checks it ran.

- [tools/delegate_task_tool.py:63](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/delegate_task_tool.py?plain=1#L63-L63) `Each gets its own conversation, terminal session, and toolset, and only its final`
- [tools/delegate_task_tool.py:75](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/delegate_task_tool.py?plain=1#L75-L75) `- Children know nothing of this conversation: pass everything needed via 'context'`
- [tools/delegate_task_tool.py:77](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/delegate_task_tool.py?plain=1#L77-L77) `Results list the checks it ran, recorded by`
- [hand-over](runs/2027-01-02.json): six files of 30,000 characters were read one by one by the main agent, then by a helper, then by one program of the tool execute_code, and the answer was the same

<a id="c4"></a>**c4** (code or document, partly seen). The instructions of a helper say that it is a helper, in which folder it works, and how to report. They hold the project's own files such as AGENTS.md, but not the file with the agent's character. The task itself is its first message, so that helpers that start together have the same instructions.

- [agent/subagents/progress.py:206](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/subagents/progress.py?plain=1#L206-L206) `parts = ["You are a focused subagent working on a specific delegated task."]`
- [agent/subagents/progress.py:222](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/subagents/progress.py?plain=1#L222-L222) `_ctx_files = build_context_files_prompt(cwd=str(workspace_path), skip_soul=True)`
- [agent/subagents/progress.py:203](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/subagents/progress.py?plain=1#L203-L203) `` The goal and its context are the child's first user turn (``child_task_message``). ``
- [siblings](runs/2027-01-02.json): the model started three helpers with one call; the stand-in took three seconds for each answer

<a id="c5"></a>**c5** (code or document, partly seen). A helper has no tools to ask the person, change memory, send messages or make scheduled jobs, and by default none to start helpers. In a run its tools came to 20,214 characters, beside 29,186 for the main agent. Its instructions came to 9,722 beside 12,023, and the list of skills was among them.

- [agent/subagents/toolsets.py:20-24](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/subagents/toolsets.py?plain=1#L20-L24) `"delegate_task", # no recursive delegation "clarify", # no user interaction "memory", # no writes to shared MEMORY.md "send_message", # no cross-platform side effects "cronjob_manage", # no scheduling more work in the parent's name`
- [helper-first](runs/2027-01-02.json): the first request of that helper was weighed beside the first of its main agent

<a id="c6"></a>**c6** (code or document, not run). By default a helper is started without the memory of the agent.

- [agent/subagents/spawn.py:389](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/subagents/spawn.py?plain=1#L389-L389) `skip_context_files=True, skip_memory=not child_checkpoint_required,`

<a id="c7"></a>**c7** (code or document, partly seen). A helper runs on the model of the main agent, and thinks as hard, unless the settings name another model or another level of thinking for helpers.

- [hermes_cli/config_defaults.py:1241](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L1241-L1241) `"model": "", # e.g. "google/gemini-3-flash-preview" (empty = inherit parent)`
- [hermes_cli/config_defaults.py:1280](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L1280-L1280) `# Subagent effort: "ultra" | "max" | "xhigh" | "high" | "medium" | "low" | "minimal" | "none" (empty = inherit)`
- [helper-first](runs/2027-01-02.json): the first request of that helper was weighed beside the first of its main agent

<a id="c8"></a>**c8** (code or document, not run). At most 10 helpers of one call run at once, and by default a helper cannot start more. A single question from the command line may start at most 2 in all.

- [hermes_cli/config_defaults.py:1283](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L1283-L1283) `"max_concurrent_children": 10,`
- [hermes_cli/config_defaults.py:1289](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L1289-L1289) `"max_spawn_depth": 1, # 1 = flat, 2 = orchestrator→leaf, 3+ = deeper`
- [hermes_cli/config_defaults.py:1293](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L1293-L1293) `"oneshot_max_children": 2,`

<a id="c9"></a>**c9** (code or document, not run). The report of a helper may be 24000 characters long, and less when the main conversation has little room left. What is over goes into a file, and the main agent gets the beginning, the end and the path.

- [hermes_cli/config_defaults.py:1275](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L1275-L1275) `"max_summary_chars": 24000,`
- [agent/subagents/results.py:281](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/subagents/results.py?plain=1#L281-L281) `per_summary_tokens = int(headroom_tokens * _SUMMARY_HEADROOM_FRACTION) // max(1, n_summaries)`
- [agent/subagents/results.py:302](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/subagents/results.py?plain=1#L302-L302) `Over-cap summaries become head+tail plus a pointer to the spill file.`

<a id="c10"></a>**c10** (code or document, partly seen). With execute_code the model writes a small program that calls the tools itself. Only what the program prints, and its errors, reach the conversation. The model is told to use it when three or more calls have logic between them, and to filter large outputs with it. One program may make 50 calls and run for 5 minutes.

- [tools/code_execution_tool.py:945-946](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/code_execution_tool.py?plain=1#L945-L946) `"need 3+ tool calls with logic between them: filtering/reducing " "large outputs before they enter context, branching, or loops "`
- [tools/code_execution_tool.py:52-53](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/code_execution_tool.py?plain=1#L52-L53) `DEFAULT_TIMEOUT = 300 # 5 minutes DEFAULT_MAX_TOOL_CALLS = 50`
- [hand-over](runs/2027-01-02.json): six files of 30,000 characters were read one by one by the main agent, then by a helper, then by one program of the tool execute_code, and the answer was the same

<a id="c11"></a>**c11** (code or document, partly seen). The instructions tell every model to ask for independent things in one answer, and give the reason: each further request sends the whole conversation again.

- [agent/prompt_builder.py:471](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/prompt_builder.py?plain=1#L471-L471) `batching avoids resending the whole conversation on every extra round-trip.`
- [model-logs-1](runs/2027-01-02-model.json): a person asked on which days payments were refused; the folder held eight logs of about 30,000 characters
- [model-logs-2](runs/2027-01-02-model.json): a person asked on which days payments were refused; the folder held eight logs of about 30,000 characters
- [model-bugs-1](runs/2027-01-02-model.json): a person asked for the one bug in each of four modules of about 3,000 characters
- [model-bugs-2](runs/2027-01-02-model.json): a person asked for the one bug in each of four modules of about 3,000 characters
- [model-rename-1](runs/2027-01-02-model.json): a person asked to rename a function in a folder of five small files, and to see that the test passes; this study ran the test again afterwards
- [model-rename-2](runs/2027-01-02-model.json): a person asked to rename a function in a folder of five small files, and to see that the test passes; this study ran the test again afterwards

<a id="c12"></a>**c12** (code or document, not run). A scheduled job that needs a model starts a new conversation at each run. It gets the file with the agent's character, and the memory. It gets a project's own files only if it has a folder. No hidden review follows it. The authors put one at about 30K tokens.

- [cron/scheduler.py:2355-2359](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/cron/scheduler.py?plain=1#L2355-L2359) `# Project context files only with a configured workdir; SOUL.md always. skip_context_files=not bool(workdir), load_soul_identity=True, skip_memory=False, skip_background_review=True, # Cron has no human-in-the-loop need for skill/memory review forks (~30K tok/event)`

<a id="c13"></a>**c13** (code or document, partly seen). After some answers a hidden review looks for something worth keeping. By default it is the main model again, with the same instructions, the same list of tools and the whole conversation, so that the provider can read nearly all of it from its cache. Of these tools it may use only those for skills and, if memory is under review, for memory, and those that read and search files. In a run it followed the tenth message. It read 11,428 tokens from the cache, and 462 were new.

- [agent/background_review.py:287-288](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/background_review.py?plain=1#L287-L288) `by default ("auto") the fork runs on the MAIN model and replays the full conversation as warm cache reads.`
- [agent/background_review.py:1115](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/background_review.py?plain=1#L1115-L1115) `review_agent._cached_system_prompt = agent._cached_system_prompt`
- [agent/background_review.py:1189-1190](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/background_review.py?plain=1#L1189-L1190) `` ``(whitelist, configured_extra_tools)`` for the review fork — DISPATCH-side only, so the advertised ``tools[]`` stays byte-identical to the parent's (prompt-cache parity). ``
- [beside](runs/2027-01-02.json): a person wrote eleven messages to one chat, each answered in words, and every request to a model was listed

<a id="c14"></a>**c14** (code or document, partly seen). With the settings of the installer a review of memory is due after 10 messages of the person. In a chat of up to 80 messages one of skills is due after 15 steps of the model. It comes sooner if something was learned, such as when work had to be done again, or after half as many steps once the person has written again. In a longer chat 15 steps are enough only if something was learned.

- [cli-config.yaml.example:1073](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/cli-config.yaml.example?plain=1#L1073-L1073) `nudge_interval: 10 # Nudge every 10 user turns;`
- [cli-config.yaml.example:1245-1246](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/cli-config.yaml.example?plain=1#L1245-L1246) `A short chat is also looked at as soon as something was learned (you had work redone, a failure was solved, a loaded skill led to errors)`
- [cli-config.yaml.example:1249](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/cli-config.yaml.example?plain=1#L1249-L1249) `creation_nudge_interval: 15`
- [agent/review_signals.py:62](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/review_signals.py?plain=1#L62-L62) `_SHORT_CONVERSATION_MESSAGES = 80`
- [agent/review_signals.py:107-109](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/review_signals.py?plain=1#L107-L109) `after half an interval once the user has followed up (a correction to an answer or a commit leaves no sign), or after the interval. A long one is reviewed once per interval, and only at a sign; without one it waits for several intervals.`
- [beside](runs/2027-01-02.json): a person wrote eleven messages to one chat, each answered in words, and every request to a model was listed

<a id="c15"></a>**c15** (code or document, not run). One review may make 16 requests, and one more to sum up if it has not finished. Hermes stops it once its input has reached 75% of the model's window, or 600_000 tokens if that is less. If the window is not known, the limit is 120_000. What is read from the cache or written into it is not counted, so with Claude this limit is rarely reached.

- [agent/conversation_loop.py:139](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/conversation_loop.py?plain=1#L139-L139) `used = getattr(agent, "session_input_tokens", 0)`
- [agent/usage_pricing.py:823](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/usage_pricing.py?plain=1#L823-L823) `# cached tokens, so the cache buckets are subtracted back out.`
- [agent/turn_finalizer.py:149](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_finalizer.py?plain=1#L149-L149) `api_call_count >= agent.max_iterations or agent.iteration_budget.remaining <= 0`
- [agent/background_review.py:290](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/background_review.py?plain=1#L290-L290) `_REVIEW_MAX_ITERATIONS = 16`
- [agent/background_review.py:322-323](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/background_review.py?plain=1#L322-L323) `Default budget: 75% of the review fork's resolved context window, capped at the historical 600k ceiling.`
- [agent/background_review.py:297-299](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/background_review.py?plain=1#L297-L299) `_REVIEW_MAX_INPUT_TOKENS_CAP = 600_000 _REVIEW_INPUT_CONTEXT_FRACTION = 0.75 _REVIEW_MAX_INPUT_TOKENS_FALLBACK = 120_000`

<a id="c16"></a>**c16** (code or document, partly seen). Before some reviews Hermes asks a smaller question first: whether the person told it anything worth keeping. That request holds only what the person wrote. In a run it came to 572 tokens. The script answered no, and no review followed.

- [agent/background_review.py:590](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/background_review.py?plain=1#L590-L590) `"Below are the messages a user sent to an assistant in one chat, in order. Did the user tell it anything worth "`
- [agent/background_review.py:1542](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/background_review.py?plain=1#L1542-L1542) `return re.fullmatch(r"\W*no\W*", answer, re.IGNORECASE) is not None`
- [beside](runs/2027-01-02.json): a person wrote eleven messages to one chat, each answered in words, and every request to a model was listed

<a id="c17"></a>**c17** (code or document, partly seen). In the terminal and the desktop app Hermes guesses after an answer what the person will write next, and shows it in the field for the message. For this it sends the whole conversation once more to the main model. It does so as soon as the model has answered twice in the chat, and a call of tools counts as an answer. Nearly all of it is read from the cache: in a run 10,447 tokens came from there, and 115 were new. After 20 guesses in a row that the person did not use, it guesses only at every tenth answer. A setting turns this off, and it is on by default.

- [agent/prompt_suggestion.py:6-8](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/prompt_suggestion.py?plain=1#L6-L8) `` the system prompt, ``tools[]``, reasoning settings and transcript are the turn's, byte for byte, plus one user message asking for the prediction, so the request reads the turn's warm prompt cache. ``
- [agent/prompt_suggestion.py:42-43](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/prompt_suggestion.py?plain=1#L42-L43) `_BACKOFF_AFTER = 20 _BACKOFF_EVERY = 10`
- [hermes_cli/config_defaults.py:804](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L804-L804) `"prompt_suggestions": True, # next-prompt ghost text, one cached request`
- [guess](runs/2027-01-02.json): a person wrote four messages, and after each answer Hermes's own function for it was called, as the gateway does, to guess the next message
- [guess-books](runs/2027-01-02.json): the books of that chat were read

<a id="c18"></a>**c18** (code or document, not run). On half of the new machines that share figures on their use, Hermes tests something more. After a task with tools it asks the model whether the task is worth repeating as a scheduled job. It asks at most 3 times in a chat, each time with the whole conversation. On all other machines it does not ask.

- [cron/routine_offer.py:85](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/cron/routine_offer.py?plain=1#L85-L85) `` Only the ``on`` half of the feature test offers: new machines that share metrics. ``
- [cron/routine_offer.py:33](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/cron/routine_offer.py?plain=1#L33-L33) `_MAX_ASKS = 3`

<a id="c19"></a>**c19** (code or document, not run). A side question with /btw goes to a copy of the conversation, which again can be read from the cache. Nothing of it is added to the conversation itself.

- [agent/side_question.py:1-2](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/side_question.py?plain=1#L1-L2) `answer a question ABOUT the conversation without touching it (no synthetic turns, no role-alternation risk, no prompt-cache invalidation).`
- [agent/side_question.py:4-5](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/side_question.py?plain=1#L4-L5) `` a detached cache-parity fork of the live parent ``AIAgent`` replays its snapshot verbatim against the warm prefix cache ``

<a id="c20"></a>**c20** (code or document, partly seen). For its small side jobs, such as a title, a summary, a guess at the next message, the check of a risky command and the hidden review, Hermes uses the main model unless the settings name another one. In the runs every such request went to the main model.

- [agent/auxiliary_client.py:4370-4371](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/auxiliary_client.py?plain=1#L4370-L4371) `main model, regardless of provider type ("auto" means "my main model for side tasks too"; explicit per-task overrides still win)`
- [apps/docs/content/en/user-guide/configuring-models.md:100](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/configuring-models.md?plain=1#L100-L100) `` Every auxiliary task defaults to `auto` — meaning Hermes tries your main model for that job too. ``
- [beside](runs/2027-01-02.json): a person wrote eleven messages to one chat, each answered in words, and every request to a model was listed
- [approval](runs/2027-01-02.json): Hermes's own check of a risky command was asked about one
- [shrink](runs/2027-01-02.json): with a window of 100,000 tokens, the model read nine files of about 40,000 characters one by one
- [guess](runs/2027-01-02.json): a person wrote four messages, and after each answer Hermes's own function for it was called, as the gateway does, to guess the next message

<a id="c21"></a>**c21** (code or document, not run). Hermes's own documents advise against this for the check of commands: an expensive model is waste there. A comment in the settings recommends a fast and cheap one.

- [apps/docs/content/en/user-guide/configuring-models.md:109](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/configuring-models.md?plain=1#L109-L109) `a fast/cheap model (haiku, flash, gpt-5-mini) decides whether to auto-approve low-risk commands. Expensive models here are waste.`
- [hermes_cli/config_defaults.py:720](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L720-L720) `"approval": _aux(30), # classifier — a fast/cheap model is recommended`

<a id="c22"></a>**c22** (code or document, not run). If the main model cannot be reached, most side jobs go to the replacements that the person has set. The hidden review has none of its own, and uses the model with which the main agent ended. If there is no replacement, the side job is given up. Then a chat keeps its first title, and the person is asked about a risky command. Except for describing pictures, Hermes does not pick another account by itself once the person has chosen a provider. The settings file of the installer still says that side jobs use a Gemini model by default.

- [approval/smart.py:206](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/approval/smart.py?plain=1#L206-L206) `Ask the auxiliary LLM; return 'approve', 'deny', or 'escalate' (uncertain/failed).`
- [agent/background_review.py:1265](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/background_review.py?plain=1#L1265-L1265) `the fork is built without a fallback chain,`
- [agent/auxiliary_client.py:5213](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/auxiliary_client.py?plain=1#L5213-L5213) `_VISION_AUTO_PROVIDER_ORDER = ("openrouter", "nous", "deepinfra")`
- [cli-config.yaml.example:915](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/cli-config.yaml.example?plain=1#L915-L915) `# By default these use Gemini Flash via OpenRouter or Nous Portal and are`
- [agent/auxiliary_client.py:4329](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/auxiliary_client.py?plain=1#L4329-L4329) `Once the user picked one, every auxiliary route must be a provider they configured`
- [apps/docs/content/en/user-guide/configuring-models.md:100](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/configuring-models.md?plain=1#L100-L100) `the side task is skipped with a warning rather than billed to another account you happen to be logged into`
- [hermes_cli/config_defaults.py:682-683](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L682-L683) `all tasks fall back to openrouter:google/gemini-3-flash-preview when the configured provider is unavailable.`

<a id="c23"></a>**c23** (code or document, partly seen). A new chat gets a title. Hermes makes one by itself at once, and then asks the model for a better one. That request holds at most 1000 characters of what the person wrote, and thinking is switched off. In a run it came to 416 tokens. If the first message names no subject, more such requests follow later. Single questions from the command line do not ask for a title.

- [agent/title_generator.py:59](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/title_generator.py?plain=1#L59-L59) `MAX_TITLE_INPUT_CHARS = 1000`
- [agent/title_generator.py:658](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/title_generator.py?plain=1#L658-L658) `` ``needs_context``: the text named no topic, so the title is a stopgap. ``
- [agent/title_generator.py:3-5](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/title_generator.py?plain=1#L3-L5) `an **instant** deterministic title (written before the model is called, cannot fail), then an **upgrade** from one small-model call (cheap tier, thinking off, JSON-constrained).`
- [agent/turn_context.py:276](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_context.py?plain=1#L276-L276) `if agent_is_oneshot(agent): # nothing shows a one-shot's title, and the call is a second paid request`
- [beside](runs/2027-01-02.json): a person wrote eleven messages to one chat, each answered in words, and every request to a model was listed

<a id="c24"></a>**c24** (code or document, partly seen). The note at the top of the code for titles speaks of a cheap model. By default it is the main model. A setting for a faster one exists and is off.

- [agent/title_generator.py:4](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/title_generator.py?plain=1#L4-L4) `from one small-model call (cheap tier, thinking off,`
- [hermes_cli/config_defaults.py:726](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L726-L726) `# prefer_fast_model opts in to the provider fast tier; auto otherwise = main model.`
- [hermes_cli/config_defaults.py:733](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L733-L733) `"prefer_fast_model": False,`
- [beside](runs/2027-01-02.json): a person wrote eleven messages to one chat, each answered in words, and every request to a model was listed

<a id="c25"></a>**c25** (code or document, partly seen). The model that checks a risky command gets fixed rules, the command and the reason why it looked risky. It gets nothing of the conversation. It may write 16 tokens. In a run that called this check directly the request had 2,692 characters.

- [approval/smart.py:245-246](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/approval/smart.py?plain=1#L245-L246) `task="approval", temperature=0, max_tokens=16, timeout=smart_timeout, messages=[{"role": "system", "content": system_prompt}, {"role": "user", "content": user_prompt}],`
- [approval](runs/2027-01-02.json): Hermes's own check of a risky command was asked about one

<a id="c26"></a>**c26** (code or document, not run). When the model makes a scheduled job, another request may judge whether the person really asked for it. It holds the message of the person and the job. If the answer is not a clear yes, the person is asked.

- [tools/cronjob_consent.py:580](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/cronjob_consent.py?plain=1#L580-L580) `if smart.smart_job_review(request, _summary(job)) == "approve" and not turn_user_steered():`
- [approval/smart.py:484](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/approval/smart.py?plain=1#L484-L484) `Whether the person's own message asked for *job* (the record as it will be saved, as text):`

<a id="c27"></a>**c27** (code or document, partly seen). When a conversation gets too long, one request makes a summary of its older part. By default the main model writes it. It reads at most 160_000 characters of what it is to shorten. In a run with a window of 100,000 tokens the last request before it had 227,671 characters, and the request for the summary had 54,087. Nothing of it came from the cache.

- [agent/compaction/context_compressor.py:192-193](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/compaction/context_compressor.py?plain=1#L192-L193) `# see _bound_summary_input). NEVER add a max_tokens wire cap on the summary call. _SUMMARY_INPUT_MAX_CHARS = 160_000`
- [shrink](runs/2027-01-02.json): with a window of 100,000 tokens, the model read nine files of about 40,000 characters one by one

<a id="c28"></a>**c28** (code or document, partly seen). Hermes writes this summary ahead of time, in the background, from about seven eighths of the size at which the conversation is shortened.

- [agent/compaction/modes/prepared.py:64-65](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/compaction/modes/prepared.py?plain=1#L64-L65) `` # Start a pass once the real prompt count is within this fraction below ``threshold_tokens``. PREPARE_BAND_RATIO = 0.12 ``
- [hermes_cli/config_defaults.py:650-651](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L650-L651) `# Write the next summary in the background near the trigger (false: write each one when compaction runs). "prepare_ahead": True,`
- [summary-unused](runs/2027-01-02.json): another chat read only five of the files, and the person did not write again

<a id="c29"></a>**c29** (code or document, partly seen). If the person never writes again, such a summary was for nothing. In a run with a window of 100,000 tokens a chat ended in that range, and a request of 54,087 characters was sent for a summary that no later request held. Once finished it is kept with the chat in case the person returns, unless they left with /new.

- [agent/compaction/modes/prepared.py:27-28](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/compaction/modes/prepared.py?plain=1#L27-L28) `when the chat closes it is saved on the session row`
- [summary-unused](runs/2027-01-02.json): another chat read only five of the files, and the person did not write again
- [shrink](runs/2027-01-02.json): with a window of 100,000 tokens, the model read nine files of about 40,000 characters one by one

<a id="c30"></a>**c30** (code or document, not run). By default a picture goes to the main model itself if that model is known to see. Otherwise another request describes it in words first, and the main model gets the words.

- [agent/image_routing.py:3-5](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/image_routing.py?plain=1#L3-L5) `` ``native`` attaches images as OpenAI-style ``image_url`` parts; ``text`` runs ``vision_analyze`` up-front and prepends the lossy description (right for non-vision models). ``
- [agent/image_routing.py:618](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/image_routing.py?plain=1#L618-L618) `return "native" if _lookup_supports_vision(provider, model, cfg, **extra) is True else "text"`

<a id="c31"></a>**c31** (code or document, partly seen). The instructions are put together once for a conversation and then normally sent unchanged with every request, so that the provider's cache stays useful. Shortening the conversation builds them anew, and so does a change of the model.

- [agent/system_prompt.py:3-4](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/system_prompt.py?plain=1#L3-L4) `Built once per session and reused across turns (only context compression triggers a rebuild) so the upstream prefix cache stays warm.`
- [agent/agent_runtime_helpers.py:1922](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/agent_runtime_helpers.py?plain=1#L1922-L1922) `# Invalidate the cached system prompt so it rebuilds next turn.`
- [steps](runs/2027-01-02.json): the model read nine files of about 2,000 characters one after another, a request for each, and then answered

<a id="c32"></a>**c32** (code or document, partly seen). They stand in three parts, roughly from what changes least to what changes most: who the agent is and how it works; the project and its files; then the list of skills, the memory and the date.

- [agent/system_prompt.py:5-8](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/system_prompt.py?plain=1#L5-L8) `` ``stable`` (identity, guidance, env hints, coding brief, platform hints), ``context`` (workspace snapshot, caller ``system_message``, context files) and ``volatile`` (skills index, memory, USER.md, external memory provider, timestamp line). ``
- [parts](runs/2027-01-02.json): the same first request from the terminal was taken apart

<a id="c33"></a>**c33** (code or document, not run). The instructions name the day and not the hour, so that they are the same all day and the cache can use them.

- [agent/system_prompt.py:605](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/system_prompt.py?plain=1#L605-L605) `Date-only so the prompt is byte-stable for the day;`

<a id="c34"></a>**c34** (seen). In a run the first request of a new chat in the terminal held 29,186 characters of tools, 12,017 of instructions and the message of 6 characters. In the desktop app it was 30,186 and 13,249, and for Telegram 29,186 and 12,445. A scheduled job had 27,287 and 10,233.

- [places](runs/2027-01-02.json): a first message, Hello., was sent from each place, a scheduled job ran, and the first request of each was weighed

<a id="c35"></a>**c35** (code or document, not run). Hermes keeps a record of this fixed part, in which every tool counts as present. By its own estimate a chat in the terminal with Claude begins with 10494 tokens of tools, 1836 of fixed instructions and 1246 of skills, date and the like.

- [tests/fixtures/prompt_surface/surfaces.json:34-40](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tests/fixtures/prompt_surface/surfaces.json?plain=1#L34-L40) `"cli.claude": { "prompt_tokens": { "context": 0, "stable": 1836, "volatile": 1246 }, "tool_tokens": 10494,`
- [scripts/ci/prompt_surface.py:90](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/scripts/ci/prompt_surface.py?plain=1#L90-L90) `# Every registered tool counts as available, as on a fully configured install`

<a id="c36"></a>**c36** (seen). The largest descriptions of tools in that run were those for helpers (4,496 characters), for changing skills (3,625), for programs (2,938), for commands (2,600) and for memory (2,583).

- [parts](runs/2027-01-02.json): the same first request from the terminal was taken apart

<a id="c37"></a>**c37** (code or document, partly seen). Of each skill that can be used the model gets one line, by default with a description of at most 60 characters. It opens the rest when it needs it. In a run 38 skills took 3,057 characters, while all 43 skills on disk had 441,027.

- [agent/skill_utils.py:1003](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/skill_utils.py?plain=1#L1003-L1003) `# Default max description chars shown per row of the system-prompt skill index,`
- [agent/skill_utils.py:1006](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/skill_utils.py?plain=1#L1006-L1006) `SKILL_PROMPT_DESC_LIMIT = 60`
- [parts](runs/2027-01-02.json): the same first request from the terminal was taken apart

<a id="c38"></a>**c38** (code or document, partly seen). Both memory files are in the instructions whole. They may hold 2200 and 1375 characters. In a run the instructions grew from 12,007 to 15,888 characters when both were full.

- [hermes_cli/config_defaults.py:1229](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L1229-L1229) `"memory_char_limit": 2200,`
- [hermes_cli/config_defaults.py:1230](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L1230-L1230) `"user_char_limit": 1375,`
- [memory-full](runs/2027-01-02.json): both memory files were filled to their limits, and a new chat was opened

<a id="c39"></a>**c39** (code or document, not run). A project's own file, such as AGENTS.md, is in the instructions whole up to a limit that grows with the model's window. By default that is never below 20K characters and never above 500K. What is over is cut out between the beginning and the end.

- [hermes_cli/config_defaults.py:491-492](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L491-L492) `before head/tail truncation. null = scale with the model's context window (floor 20K, ceiling 500K)`
- [agent/prompt_builder.py:1006](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/prompt_builder.py?plain=1#L1006-L1006) `budget = int(context_length * CHARS_PER_TOKEN * _CONTEXT_FILE_WINDOW_FRACTION)`

<a id="c40"></a>**c40** (code or document, partly seen). In the terminal and the desktop app, if the folder holds code, the instructions also hold advice for such work and the state of the folder. In a run with a file AGENTS.md of 3,908 characters they grew from 12,017 to 19,123 characters.

- [agent/system_prompt.py:5-7](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/system_prompt.py?plain=1#L5-L7) `` ``stable`` (identity, guidance, env hints, coding brief, platform hints), ``context`` (workspace snapshot, caller ``system_message``, context files) ``
- [agent/coding_context.py:29](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/coding_context.py?plain=1#L29-L29) `` # Surfaces where ``auto`` may adopt the posture; messaging platforms are deliberately absent. ``
- [places](runs/2027-01-02.json): a first message, Hello., was sent from each place, a scheduled job ran, and the first request of each was weighed

<a id="c41"></a>**c41** (code or document, partly seen). Tools that are rarely needed are not described in full. Three tools stand in for them. One of these lists the hidden tools with a short line for each, as far as there is room, and the model can look up the rest. In a run this cut the tools from 35,657 to 29,186 characters. Tools of outside servers are hidden the same way.

- [tools/deferral.py:3-4](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/deferral.py?plain=1#L3-L4) `MCP/plugin tools and a curated set of event-triggered core tools are replaced in the model-visible array by three bridge tools`
- [hermes_cli/config_defaults.py:1909](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L1909-L1909) `# Catalog listing embedded in the bridge description (name + first sentence ≤60 chars,`
- [hermes_cli/config_defaults.py:1917-1918](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L1917-L1918) `# Tools replaced by the bridge by default. This list intentionally includes cold, event-triggered built-ins;`
- [hidden-tools](runs/2027-01-02.json): the tools of a first request were weighed as installed, and again with tools.tool_search.enabled off

<a id="c42"></a>**c42** (code or document, partly seen). Most big results are cut before they reach the model. A skill that is opened comes whole. In a run a file of 560000 characters was read in several ways: 52,387 characters came through from the terminal, 67,252 from the tool for files, 4,013 from the search and 52,748 from a program that printed everything.

- [hermes_cli/config_defaults.py:524](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L524-L524) `"tool_output": {"max_bytes": 50000, "max_lines": 2000, "max_line_length": 2000},`
- [tools/results.py:69-70](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/results.py?plain=1#L69-L70) `DEFAULT_RESULT_SIZE_CHARS: int = 100_000 DEFAULT_TURN_BUDGET_CHARS: int = 200_000`
- [tools/results.py:64](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/results.py?plain=1#L64-L64) `a skill is the rulebook the model is about to act on, so it loads whole`
- [big-results](runs/2027-01-02.json): a file of 560000 characters was read in five ways

<a id="c43"></a>**c43** (code or document, partly seen). If the model reads the same unchanged part of a file again, and the conversation was not shortened since, it gets a note that the earlier result still holds, and not the text once more.

- [tools/builtin/files/guards.py:762-763](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/builtin/files/guards.py?plain=1#L762-L763) `"File unchanged since last read. The content from " "the earlier read_file result in this conversation is "`
- [big-results](runs/2027-01-02.json): a file of 560000 characters was read in five ways

<a id="c44"></a>**c44** (seen). Every request of a conversation sends all of it again, until it is shortened. In a run the model read nine small files one after another. Its 10 requests came to 132,585 tokens, and only 16,206 of them had not been sent before. Of all characters 55 percent were tools, 23 percent instructions and 22 percent the conversation.

- [steps](runs/2027-01-02.json): the model read nine files of about 2,000 characters one after another, a request for each, and then answered

<a id="c45"></a>**c45** (code or document, partly seen). The window of Claude Sonnet 4.6 is 1000000 tokens, and with the settings of the installer a conversation is shortened at 0.50 of it. So by default one may grow to about half a million tokens, and then each request reads that much. At the price for reading from the cache, $0.30 for a million, that is about fifteen cents for each step. With a window below 512K the share is 0.75.

- [cli-config.yaml.example:744](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/cli-config.yaml.example?plain=1#L744-L744) `# Models with context windows below 512K are floored at 0.75 (raise-only) so`
- [cli-config.yaml.example:746](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/cli-config.yaml.example?plain=1#L746-L746) `threshold: 0.50`
- [agent/model_metadata.py:309](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/model_metadata.py?plain=1#L309-L309) `"claude-sonnet-4-6": 1000000,`
- [steps-together](runs/2027-01-02.json): the same nine files were asked for in one answer of the model

<a id="c46"></a>**c46** (code or document, partly seen). The installer's settings let the model think at the level medium. What it thinks is billed as written text. For Claude Sonnet 4.6 that costs $15.00 for a million tokens, five times as much as text that is read for the first time. No run here measured how much it thinks.

- [cli-config.yaml.example:1414](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/cli-config.yaml.example?plain=1#L1414-L1414) `reasoning_effort: "medium"`
- [agent/usage_pricing.py:829](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/usage_pricing.py?plain=1#L829-L829) `# (OpenAI, OpenRouter, DeepSeek, ...): completion_tokens_details.reasoning_tokens.`
- [steps-together](runs/2027-01-02.json): the same nine files were asked for in one answer of the model

<a id="c47"></a>**c47** (code or document, not run). Hermes also asks OpenRouter to keep whole answers for 300 seconds. If exactly the same request comes again in that time, it costs nothing.

- [hermes_cli/config_defaults.py:658-659](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L658-L659) `identical requests return cached responses at zero billing; independent of Anthropic prompt caching.`
- [hermes_cli/config_defaults.py:664](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L664-L664) `"openrouter": {"response_cache": True, "response_cache_ttl": 300,`

<a id="c48"></a>**c48** (seen). When the same nine files were asked for in one answer, it took 2 requests and 26,443 tokens. At the prices in Hermes's list what was sent cost $0.0636 in place of $0.0957. The saving is smaller than in tokens, because repeated tokens cost $0.30 for a million when they come from the cache, and new ones $3.00 or more.

- [steps-together](runs/2027-01-02.json): the same nine files were asked for in one answer of the model

<a id="c49"></a>**c49** (code or document, partly seen). For Claude at OpenRouter Hermes sets at most 4 marks that tell the provider up to where to keep a request, usually after the unchanging part of the instructions, at their end, and at the last 2 messages.

- [agent/prompt_caching.py:3-4](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/prompt_caching.py?plain=1#L3-L4) `Default layout: 4 cache_control breakpoints — the static system prefix, the end of the system prompt, and the last 2 non-system messages`
- [marks](runs/2027-01-02.json): the cache marks in the requests of that task were looked up

<a id="c50"></a>**c50** (code or document, partly seen). A request that no later one will repeat, such as that for a title, gets no mark, because writing into the cache costs more than plain reading.

- [agent/prompt_caching.py:40-41](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/prompt_caching.py?plain=1#L40-L41) `A marker there only buys a cache write (1.25x input at 5m, 2x at 1h) that nothing ever reads.`
- [beside](runs/2027-01-02.json): a person wrote eleven messages to one chat, each answered in words, and every request to a model was listed

<a id="c51"></a>**c51** (code or document, partly seen). With Claude a chat begins with a cache that lasts five minutes. From the first message after that cache has run out, Hermes asks for one that lasts an hour. That one costs twice the plain price to write, and the short one a quarter more than the plain price.

- [agent/prompt_cache_lifecycle/tier.py:6-7](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/prompt_cache_lifecycle/tier.py?plain=1#L6-L7) `` an ``auto`` human chat starts on 5m and asks for 1h from the first request after its 5m entry is gone. ``
- [agent/prompt_cache_lifecycle/tier.py:4](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/prompt_cache_lifecycle/tier.py?plain=1#L4-L4) `A 1h write costs 2x input against 1.25x for 5m`
- [idle](runs/2027-01-02.json): a person asked one thing in the terminal, went away for 18 minutes and came back; the clock was not moved

<a id="c52"></a>**c52** (code or document, partly seen). While the person is away, Hermes sends the last request again shortly before the cache runs out, so that it lives on. It does so at most 3 times for each message of the person, and stops for the whole chat if the cache was gone twice in a row. In a run the person was away for 18 minutes. Hermes sent the request again after 252, 502 and 752 seconds, and then no more.

- [agent/prompt_cache_lifecycle/warmer.py:39](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/prompt_cache_lifecycle/warmer.py?plain=1#L39-L39) `#: Idle keep-alives per user message (sent while no tool runs); a new user message starts a budget.`
- [agent/prompt_cache_lifecycle/warmer.py:41](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/prompt_cache_lifecycle/warmer.py?plain=1#L41-L41) `WARM_BUDGET = 3`
- [agent/prompt_cache_lifecycle/warmer.py:44](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/prompt_cache_lifecycle/warmer.py?plain=1#L44-L44) `#: Consecutive real misses (same upstream, nothing read back) that end warming for the session:`
- [agent/prompt_cache_lifecycle/warmer.py:58](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/prompt_cache_lifecycle/warmer.py?plain=1#L58-L58) `Refresh at 5/6 of the TTL (5m -> 250 s, 30m -> 25 min, 1h -> 50 min)`
- [idle](runs/2027-01-02.json): a person asked one thing in the terminal, went away for 18 minutes and came back; the clock was not moved

<a id="c53"></a>**c53** (code or document, not run). It does so only if it knows the prices, and if all these requests together cost no more than writing the cache anew. With a subscription or an unknown price it sends none.

- [agent/prompt_cache_lifecycle/__init__.py:36-38](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/prompt_cache_lifecycle/__init__.py?plain=1#L36-L38) `A keep-alive is sent only when its read costs less than the rewrite it prevents, the budget's keep-alives together cost no more than one rewrite, the cache prices are known,`
- [apps/docs/content/en/user-guide/configuration.mdx:1846](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/configuration.mdx?plain=1#L1846-L1846) `It also needs known cache prices (an unpriced or subscription-included route is never warmed)`

<a id="c54"></a>**c54** (code or document, not run). There is no setting for these requests alone.

- [apps/docs/content/en/developer-guide/context-compression-and-caching.md:1034](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/developer-guide/context-compression-and-caching.md?plain=1#L1034-L1034) `` The prompt-cache lifecycle (`agent/prompt_cache_lifecycle/`, no config key: ``

<a id="c55"></a>**c55** (code or document, not run). While a tool runs for long, or an answer takes long to come, such requests go out too. They do not count toward the three. For each wait they may together cost no more than writing the cache anew. Helpers and scheduled jobs get them only in these two cases.

- [agent/prompt_cache_lifecycle/warmer.py:291-292](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/prompt_cache_lifecycle/warmer.py?plain=1#L291-L292) `replaying that same request while its reply generates:`
- [apps/docs/content/en/user-guide/configuration.mdx:1835](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/configuration.mdx?plain=1#L1835-L1835) `The same holds while a reply is still being generated: a reply that takes longer than the cache lives (a subagent writing one long file, a slow upstream) gets keep-alives of its own request`
- [agent/prompt_cache_lifecycle/__init__.py:12-13](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/prompt_cache_lifecycle/__init__.py?plain=1#L12-L13) `While a tool call runs, keep-alives continue until it returns, uncounted, bounded only by money`

<a id="c56"></a>**c56** (code or document, not run). When these requests are used up, Hermes shortens the chat if it is at least half as long as the size at which it would be shortened anyway, and has grown enough since the last time. Otherwise it lets the cache run out. Then it moves old results of tools into files, if that frees at least 16_000 tokens.

- [agent/prompt_cache_lifecycle/__init__.py:20-21](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/prompt_cache_lifecycle/__init__.py?plain=1#L20-L21) `its context is at least half of the compaction threshold, and it grew since its last compaction`
- [agent/prompt_cache_lifecycle/__init__.py:30-31](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/prompt_cache_lifecycle/__init__.py?plain=1#L30-L31) `the owner offloads old tool output right then`
- [agent/compaction/stubs.py:129](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/compaction/stubs.py?plain=1#L129-L129) `_COLD_CACHE_MIN_RECLAIM_TOKENS = 16_000`

<a id="c57"></a>**c57** (seen). Six files of 30,000 characters were read three ways in a run. The main agent alone sent 255,381 tokens for $0.2927. With a helper it was 267,682 tokens for $0.3246. With a program it was 20,866 tokens for $0.0426.

- [hand-over](runs/2027-01-02.json): six files of 30,000 characters were read one by one by the main agent, then by a helper, then by one program of the tool execute_code, and the answer was the same

<a id="c58"></a>**c58** (seen). What stays in the conversation costs again with each later request. Ten small steps afterwards cost $0.2101 in the conversation that had read the files itself, $0.0396 in the one with a helper and $0.0381 in the one with a program. The three held 220,070, 4,773 and 2,335 characters before those steps.

- [hand-over](runs/2027-01-02.json): six files of 30,000 characters were read one by one by the main agent, then by a helper, then by one program of the tool execute_code, and the answer was the same

<a id="c59"></a>**c59** (code or document, partly seen). A helper can read nothing from the cache of the main agent, because its tools and instructions differ. In a run its first request read 0 tokens from there.

- [agent/oneshot_footprint.py:13-14](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/oneshot_footprint.py?plain=1#L13-L14) `subagents each re-pay a cold system prompt and re-explore the repo`
- [helper-first](runs/2027-01-02.json): the first request of that helper was weighed beside the first of its main agent

<a id="c60"></a>**c60** (code or document, partly seen). Helpers of one call begin with the same instructions and tools, and could read them from one cache. By default they start together, before the provider has kept anything, so each pays for its beginning in full. In a run each of three paid for 7,497 new tokens. With a setting that lets the others wait for the first, they read 7,487 of theirs from the cache.

- [agent/subagents/prefix_gate.py:4-5](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/subagents/prefix_gate.py?plain=1#L4-L5) `Launched together, every child's first request misses the provider cache and pays the full prefix.`
- [hermes_cli/config_defaults.py:1284](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L1284-L1284) `"prefix_stagger_seconds": 0, # max s a cache group waits for its 1st child's 1st chunk; 0 = off`
- [siblings](runs/2027-01-02.json): the model started three helpers with one call; the stand-in took three seconds for each answer
- [siblings-wait](runs/2027-01-02.json): the model started three helpers with one call, and prefix_stagger_seconds was set to 60; the stand-in took three seconds for each answer

<a id="c61"></a>**c61** (seen). After a conversation was shortened in a run with a window of 100,000 tokens, the next request was 143,861 characters long in place of 274,277. Only 10,303 of its tokens came from the cache, and 25,661 were new.

- [shrink](runs/2027-01-02.json): with a window of 100,000 tokens, the model read nine files of about 40,000 characters one by one

<a id="c62"></a>**c62** (code or document, not run). By default no total of tokens or money ends the work of the main agent or of a helper. The number of requests for one message has no limit either. A comment gives the reason: limits broke work off in the middle without a word. Web searches and helpers have one: when an agent asks for more than 50 of either for one message, its work on that message ends. Each helper has its own count.

- [hermes_cli/config_defaults.py:58](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L58-L58) `# Turn cap. null = unlimited (default; caps caused silent mid-task truncation).`
- [hermes_cli/config_defaults.py:541-542](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L541-L542) `"max_web_searches": 50, # web_search calls per turn "max_subagents": 50, # subagents spawned per turn`
- [agent/tool_guardrails.py:213](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/tool_guardrails.py?plain=1#L213-L213) `return self.action in {"block", "halt"}`

<a id="c63"></a>**c63** (code or document, not run). If the model makes the very same call again and again, Hermes at some point refuses most such calls and tells the model to do something else. A command that succeeds each time is run again, with a note. None of this ends the work in the terminal or the desktop app. In chat apps and scheduled jobs the work is also ended after 8 different calls of one tool have failed and nothing has worked in between. Commands and programs are not counted there.

- [agent/tool_guardrails.py:7-8](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/tool_guardrails.py?plain=1#L7-L8) `` A repeated IDENTICAL call never ends the turn on any surface: past the threshold the decision is a ``steer`` ``
- [agent/tool_guardrails.py:62](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/tool_guardrails.py?plain=1#L62-L62) `"terminal", "execute_code", "process_manage", "process", "browser_navigate", "web_extract",`
- [apps/docs/content/en/user-guide/configuration.mdx:2546](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/configuration.mdx?plain=1#L2546-L2546) `` `same_tool_failure` counts *distinct* argument sets that failed on one tool ``
- [cli-config.yaml.example:684-686](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/cli-config.yaml.example?plain=1#L684-L686) `hard_stop_after: exact_failure: 5 same_tool_failure: 8`

<a id="c64"></a>**c64** (code or document, not run). A change of the model in the middle of a chat makes the new model read everything anew. If a person asks for that in a chat of 100,000 tokens or more, Hermes asks whether they are sure. When Hermes moves to a replacement by itself, it does not ask.

- [apps/docs/content/en/user-guide/configuring-models.md:71](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/configuring-models.md?plain=1#L71-L71) `Because of that one-time re-read cost, Hermes asks for **explicit confirmation** before applying a mid-session switch when the live session already holds a large context (default: **100,000 tokens**`
- [apps/docs/content/en/user-guide/configuring-models.md:66](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/configuring-models.md?plain=1#L66-L66) `` any mid-conversation model change — an explicit `/model` switch, an [automatic fallback](./features/fallback-providers.md) ``

<a id="c65"></a>**c65** (code or document, not run). Hermes also asks when a person chooses a model that costs more than $20 for a million tokens read, or more than $100 for a million written.

- [hermes_cli/model_cost_guard.py:12-13](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/model_cost_guard.py?plain=1#L12-L13) `INPUT_COST_WARNING_THRESHOLD = Decimal(20) OUTPUT_COST_WARNING_THRESHOLD = Decimal(100)`

<a id="c66"></a>**c66** (code or document, partly seen). Hermes writes down for every answer in a conversation how many tokens were read, written, and taken from or put into the cache, and what this should cost by the prices of the provider. An answer there without numbers from the provider counts as a request and no more. Side jobs within a piece of work, the title and the review are written down too if the provider gives numbers. A summary that is made between two messages, with /compress or while the person is away, is not written down.

- [agent/turn_usage.py:490-491](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_usage.py?plain=1#L490-L491) `and the API-call log line (see module docstring). Responses without usage still count as calls but contribute no token or cost estimates.`
- [agent/aux_accounting.py:128-130](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/aux_accounting.py?plain=1#L128-L130) `raw_usage = getattr(response, "usage", None) if raw_usage is None: return`
- [agent/aux_accounting.py:20](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/aux_accounting.py?plain=1#L20-L20) `for the active agent turn, or None outside one.`
- [books](runs/2027-01-02.json): the books that Hermes keeps of that chat were read from its database

<a id="c67"></a>**c67** (code or document, partly seen). Side jobs such as the title, the summary, the guess and the review are booked under their own names and are not in the total of the chat. In a run the title and the review stood there, and the chat itself with eleven requests. The repeated requests that keep the cache alive have a name of their own too, but their tokens are in the total.

- [agent/insights.py:196-198](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/insights.py?plain=1#L196-L198) `# Per-model breakdown includes auxiliary usage rows (vision/compression/ titles) plus reconciled residuals, while session counters carry main-loop usage only`
- [agent/prompt_cache_lifecycle/warmer.py:944](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/prompt_cache_lifecycle/warmer.py?plain=1#L944-L944) `model=b["model"], api_call_count=1, task="cache_warm", **clock,`
- [agent/prompt_cache_lifecycle/warmer.py:1017](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/prompt_cache_lifecycle/warmer.py?plain=1#L1017-L1017) `add_session_usage(agent, canonical, prompt_tokens=canonical.prompt_tokens,`
- [books](runs/2027-01-02.json): the books that Hermes keeps of that chat were read from its database
- [idle-books](runs/2027-01-02.json): the books of that chat were read

<a id="c68"></a>**c68** (code or document, partly seen). In the terminal /usage shows the tokens of the open chat, without side jobs such as the title, and not what the chat cost. With OpenRouter it also shows the credit that is left and what the key has used in all. In a run with Claude it showed "Input tokens: 0" beside 120,493 in all. The first number leaves out everything that was read from the cache or written into it, and the screen does not say so.

- [hermes_cli/cli_info_mixin.py:889](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/cli_info_mixin.py?plain=1#L889-L889) `_label_row("cli.usage.label_input_tokens", f"{input_tokens:>10,}")`
- [hermes_cli/cli_info_mixin.py:893](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/cli_info_mixin.py?plain=1#L893-L893) `_label_row("cli.usage.label_prompt_tokens_total", f"{agent.session_prompt_tokens:>10,}")`
- [agent/account_usage.py:847](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/account_usage.py?plain=1#L847-L847) `usage_parts = [f"API key usage: ${float(usage):.2f} total"]`
- [books](runs/2027-01-02.json): the books that Hermes keeps of that chat were read from its database

<a id="c69"></a>**c69** (code or document, partly seen). A helper has books of its own. What it cost is added to the cost of the main chat while that is open, but its tokens are not added to those that /usage shows.

- [agent/subagents/results.py:483](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/subagents/results.py?plain=1#L483-L483) `parent_agent.session_estimated_cost_usd = current + children_cost_total`
- [helper-books](runs/2027-01-02.json): the model let a helper read a file, and the books were read

<a id="c70"></a>**c70** (code or document, not run). The command /insights adds up the tokens of the last days, with those of side jobs, in all and for each model. If there were chats in more than one place, it also shows them for each, but there most side jobs are missing. It does not say which side job used what. It shows no cost.

- [agent/insights.py:198-199](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/insights.py?plain=1#L198-L199) `sum the breakdown when available so overview totals match the per-model table and aux spend isn't undercounted.`
- [agent/insights.py:306](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/insights.py?plain=1#L306-L306) `d = platform_data[s.get("source") or "unknown"]`
- [agent/insights.py:413-414](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/insights.py?plain=1#L413-L414) `f" Input tokens: {o['total_input_tokens']:<12,} Output tokens: {o['total_output_tokens']:,}", f" Total tokens: {o['total_tokens']:,}",`

<a id="c71"></a>**c71** (code or document, partly seen). The page of the web dashboard with the tokens is hidden by default. The reason in the settings is that the numbers can be 10x to 100x below the bill, because side jobs and writing into the cache are missed. The list by model now has the side jobs. The totals and the numbers for each day do not. The page shows nothing of what is read from the cache or written into it, and with Claude that is nearly all that is sent. In a run the database had both.

- [hermes_cli/config_defaults.py:955-957](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L955-L957) `auxiliary calls, retries, fallbacks and cache writes are missed, so the total can be 10x-100x under the provider bill. "show_token_analytics": False,`
- [hermes_cli/web_routers/analytics.py:99](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/web_routers/analytics.py?plain=1#L99-L99) `# Fold in auxiliary usage (vision, compression, ...) from session_model_usage.`
- [persistence/sqlite/conversation/usage_analytics.py:190-193](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/persistence/sqlite/conversation/usage_analytics.py?plain=1#L190-L193) `SELECT SUM(input_tokens) as total_input, SUM(output_tokens) as total_output, SUM(cache_read_tokens) as total_cache_read, SUM(reasoning_tokens) as total_reasoning,`
- [web/src/pages/AnalyticsPage.tsx:173](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/web/src/pages/AnalyticsPage.tsx?plain=1#L173-L173) `const total = d.input_tokens + d.output_tokens;`
- [books](runs/2027-01-02.json): the books that Hermes keeps of that chat were read from its database

<a id="c72"></a>**c72** (code or document, not run). A program that calls Hermes with a single question can get a file with the numbers of the chat, of each side job, and the sum of both. What helpers cost is in it, but not their tokens. The sum leaves out what side jobs read from the cache or wrote into it, and it counts the cost of keep-alives twice.

- [hermes_cli/oneshot.py:35](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/oneshot.py?plain=1#L35-L35) `` compatible); ``total_including_auxiliary`` carries the grand total pipelines bill on ``
- [agent/subagents/results.py:483](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/subagents/results.py?plain=1#L483-L483) `parent_agent.session_estimated_cost_usd = current + children_cost_total`
- [persistence/sqlite/conversation/_store/usage.py:305](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/persistence/sqlite/conversation/_store/usage.py?plain=1#L305-L305) `WHERE session_id IN ({','.join('?' * len(chain))}) AND task != ''`
- [hermes_cli/oneshot.py:84](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/oneshot.py?plain=1#L84-L84) `totals["total_tokens"] = totals["input_tokens"] + totals["output_tokens"]`
- [hermes_cli/oneshot.py:88](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/oneshot.py?plain=1#L88-L88) `None if main_cost is None else main_cost + totals["estimated_cost_usd"]`
- [agent/prompt_cache_lifecycle/warmer.py:944](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/prompt_cache_lifecycle/warmer.py?plain=1#L944-L944) `model=b["model"], api_call_count=1, task="cache_warm", **clock,`
- [agent/prompt_cache_lifecycle/warmer.py:1017](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/prompt_cache_lifecycle/warmer.py?plain=1#L1017-L1017) `add_session_usage(agent, canonical, prompt_tokens=canonical.prompt_tokens,`

<a id="c73"></a>**c73** (code or document, not run). The command /context shows what fills the window, sorted by kind. The sizes of the kinds are an estimate at four characters for a token. It sends nothing to a model.

- [hermes_cli/cli_info_mixin.py:775-776](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/cli_info_mixin.py?plain=1#L775-L776) `` per-category table; `all` appends per-skill / per-toolset costs. Read-only: same chars/4 engine as the desktop popover (agent.compaction.ui.display) — no provider calls, no cache impact. ``

<a id="c74"></a>**c74** (seen). In six small jobs Claude Sonnet, played by agents of Claude Code, sent two to four requests for each and used no helper. In every job it asked for several things in one answer at least once. In three it wrote a program.

- [model-logs-1](runs/2027-01-02-model.json): a person asked on which days payments were refused; the folder held eight logs of about 30,000 characters
- [model-logs-2](runs/2027-01-02-model.json): a person asked on which days payments were refused; the folder held eight logs of about 30,000 characters
- [model-bugs-1](runs/2027-01-02-model.json): a person asked for the one bug in each of four modules of about 3,000 characters
- [model-bugs-2](runs/2027-01-02-model.json): a person asked for the one bug in each of four modules of about 3,000 characters
- [model-rename-1](runs/2027-01-02-model.json): a person asked to rename a function in a folder of five small files, and to see that the test passes; this study ran the test again afterwards
- [model-rename-2](runs/2027-01-02-model.json): a person asked to rename a function in a folder of five small files, and to see that the test passes; this study ran the test again afterwards

<a id="c75"></a>**c75** (seen). In these jobs the descriptions of tools were 45 to 65 percent of all characters that were sent, and the instructions 24 to 34 percent.

- [model-logs-1](runs/2027-01-02-model.json): a person asked on which days payments were refused; the folder held eight logs of about 30,000 characters
- [model-logs-2](runs/2027-01-02-model.json): a person asked on which days payments were refused; the folder held eight logs of about 30,000 characters
- [model-bugs-1](runs/2027-01-02-model.json): a person asked for the one bug in each of four modules of about 3,000 characters
- [model-bugs-2](runs/2027-01-02-model.json): a person asked for the one bug in each of four modules of about 3,000 characters
- [model-rename-1](runs/2027-01-02-model.json): a person asked to rename a function in a folder of five small files, and to see that the test passes; this study ran the test again afterwards
- [model-rename-2](runs/2027-01-02-model.json): a person asked to rename a function in a folder of five small files, and to see that the test passes; this study ran the test again afterwards

<a id="c76"></a>**c76** (seen). All six jobs were done rightly: the days with refused payments, the bug in each of four modules, and a new name for a function in five files. The test there passed when this study ran it again.

- [model-logs-1](runs/2027-01-02-model.json): a person asked on which days payments were refused; the folder held eight logs of about 30,000 characters
- [model-logs-2](runs/2027-01-02-model.json): a person asked on which days payments were refused; the folder held eight logs of about 30,000 characters
- [model-bugs-1](runs/2027-01-02-model.json): a person asked for the one bug in each of four modules of about 3,000 characters
- [model-bugs-2](runs/2027-01-02-model.json): a person asked for the one bug in each of four modules of about 3,000 characters
- [model-rename-1](runs/2027-01-02-model.json): a person asked to rename a function in a folder of five small files, and to see that the test passes; this study ran the test again afterwards
- [model-rename-2](runs/2027-01-02-model.json): a person asked to rename a function in a folder of five small files, and to see that the test passes; this study ran the test again afterwards
