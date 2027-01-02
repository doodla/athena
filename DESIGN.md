# The small core

A small system that turns a user's short request into a finished, checked change, and repairs itself when it fails.
It replaces a much larger one that added a rule after every failure until it mostly worked on itself. What that
taught us: judge results instead of wording, give agents facts instead of rules, and make "wait" and "remove" normal
answers to a failure.

```
ask ──► worker ──► check ──► land ──► notebook
                     │                    ▲
                     └──► investigator ───┤ wait / retry
                                └──► ask  (remove / fix / undo)
```

There are three agents: a worker, a reviewer on a different model, and an investigator that wakes only on failure. Everything
else is plain code. All code is Rust. The size goal is a guide: under 10,000 lines including tests, and clear beats short.

## Words

- **ask**: one request. It comes from the `user` or from the system itself (`repair`, `follow-up`). User asks run first,
  oldest first, one job at a time.
- **job**: the work on one ask. Its id is a UTC time and four letters, such as `20270101-081500-k3fd`.
- **home**: the directory holding all private state (`$SMALL_HOME`, default `~/.local/state/small`). Agents cannot read it, except
  for what is handed to them.
- **target branch**: where changes land.

## Programs

| Program | What it is |
|---|---|
| `small` | A tiny launcher with no dependencies. Runs the current engine; if the engine itself breaks, runs the last good one. |
| `small-engine` | Everything else. |

`small <anything>` passes its arguments to the engine.

```
small ask "<words>" [--context <file>] [--from user|repair|follow-up]   prints the job id alone on stdout
small run [--once]        works through the queue; --once stops after one job. Exits when the queue is empty.
small status              one line per open job, newest landed jobs, today's spend
small show <id>           everything about one job in plain words, including where its transcripts are
small answer <id> "<words>"   answers a question the worker asked, and puts the job back in the queue
small undo <id>           takes one landed change back out. One step; if it conflicts, a worker is asked to do it
small retry <id>          puts a failed job back in the queue
small helped <id> "<why>" records that a person had to step in
small report [--first N]  the scoreboard: finished without help, cost, minutes, repairs and whether they held
small selftest            one whole loop (ask, land, undo) with a built-in scripted agent in a temporary directory
```

Exit codes: 0 fine, also when the daily limit ended a run, an undo went to a worker, or the reader of the output closed the pipe early (`| head`); 1 the command could not do what was asked
(say why on stderr), such as `run` or `undo` while a run is going; 70 the engine itself broke (a bug, or three failed attempts before it landed anything; not a failed job); 75 a new
engine was installed and the run is not over: start again with the same arguments. `--json` on `status`, `show` and `report` prints the same facts as JSON.

## Files in home

```
owner.toml                 the user's walls; written by a person, only ever read by the engine
mirror.git/                the engine's own copy of the repository; the only place where it runs git on agents' work
jobs/<id>/ask.json         {"id","words","from","context","at","repairs"?,"failing_case"?,"origin"?}   "at" to the nanosecond
jobs/<id>/job.json         {"id","state","round","stage",...}   rewritten atomically at every step
jobs/<id>/events.jsonl     what happened, in order: {"at","event",...}
jobs/<id>/calls/NN-<role>.jsonl   the full transcript of one agent call, exactly as streamed
jobs/<id>/calls/NN-<role>.json    {"role","model","effort","session","started","ended","cost_usd","result"|"error"}
jobs/<id>/repo/            the worker's clone           jobs/<id>/review/  the reviewer's clone
failures.jsonl             one line per failure ("job" is null for a broken engine): {"id","job","at","stage","what","cause","answer","expect","case","repair_job"?}
sources/<name>/            read-only source trees    sources/<name>.git/  their history, a bare repository    sources/.<either>  the commit it was fetched for
versions/<sha>/small-engine    versions/<sha>/failed.jsonl (attempts that failed before it was good)    versions/current, versions/good (symlinks)    versions/broken.jsonl
notebook/                  clone of the notebook branch
instructions/, gitleaks.toml   what the engine hands to the agent program and to the scanner; written anew each time
lock                       held while a run is in progress; a lock left by a dead process is taken over
```

`owner.toml`:

```toml
repo = "https://github.com/doodla/athena.git"   # or a path to a bare repository when host = "local"
branch = "small-core"                            # the target branch
notebook_branch = "small-notebook"
host = "github"                                  # "github": tests run on GitHub, and a pull request records each change
                                                 # "local": tests are local_check commands, and there is no record but git.
                                                 # They run outside the sandbox: for tests, and for people who trust
                                                 # what agents write on their own machine
local_check = ["cargo test --locked"]            # only for host = "local"; run one by one in the clone with sh -c
daily_usd = 100.0
day_starts_in = "America/Los_Angeles"
never_publish = ["someone@example.com"]          # strings that must never leave this machine, in upper or lower case
agent_program = "claude"                         # replaced by a scripted program in tests
gitleaks = "gitleaks"                            # path to the secret scanner; required when host = "github"
footer = ""                                      # appended to pull request text
commit_trailers = []                             # appended to every commit the system lands
```

`small.toml` in the repository (read at the commit the job starts on) holds models, effort, `rounds`, sandbox domains and sources.
The engine refuses to run if the worker's and the reviewer's model are the same.
A source is fetched outside the sandbox. So git reaches every remote only by file, http(s) or ssh, and takes no address or revision for an option.
Its history is a second download, into a bare repository beside the files. So a source that was fetched before there was history gets it at the next
job, its files stay as they are, and a search through them never meets a git directory. To keep it small it has no other branches or tags, and not the content of
files of 2 MB or more; a one-line note stands in for each of those, because `git log --follow` and others stop at a file that is missing. A remote that cannot leave files out sends all.
If the history cannot be fetched, the agent is told so and has the files; the next call tries again.

## Job states

`queued → working → checking → landing → landed`, and from there `undone`.
Other ends: `failed` (waits for the investigator, then for its answer), `needs_you` (the worker asked a question, or three
attempts at the same ask failed, or it is too many steps from a request), `dropped` (nothing needed to change, and the reviewer agrees). An ask that is tried again keeps
its job id; `job.json` counts the attempts.

Every step is written to disk before it starts, so a run that dies continues from that step next time. An interrupted agent
call is resumed by its session id with "You were interrupted. Carry on. Nothing you had started is still running."; if that
session cannot be resumed it is started again.
Work already committed is never thrown away: the next attempt finds it on a branch of its clone, also when the rest of the clone
cannot be read. What the engine starts dies with it. Lock files that a killed git left in `mirror.git` or `notebook/` are deleted when a run
starts: it holds home's lock, so nobody else can be using them.
Lock files in an agent's clone are left alone. They cannot stop the engine, which never runs git there and takes over committed and
uncommitted work past them. They only stop the agent's own git, which names the file in its error, and the agent can delete it inside its
sandbox. It is told that nothing it had started is still running, because it cannot see that and would rightly hesitate. For the engine to delete
them would mean deleting files outside the sandbox along paths the agent controls.

**An end.** Work the system makes for itself ends after three steps from one request. Every `repair` and every `follow-up` is a step from the
job in its `origin`; a job for a broken engine, whose origin is the job that made that version, is not a step itself. A fourth step is written
down but not started: it is `needs_you`, and `small retry` starts it. Taking out what was asked to be undone is never held back.

**Outages.** When GitHub or the model service cannot be reached, the job stays at its step, nothing counts as failed, and the same step is
tried again after 5 seconds, then after twice as long each time, up to half an hour, for as long as it takes. Each wait is an event
(`waiting_for_service`), and `small status` shows it. An outage is: no answer, or an HTTP status 401, 429 or 5xx, or GitHub's 403 for its rate limit.
Any other answer, such as 404 for a model that does not exist, is a failure. `outage.rs` alone decides that and waits.

## The steps

**Worker.** A fresh clone of the target branch on branch `small/<id>`. The prompt holds the user's exact words, the context,
the notebook text, the list of sources, and for a repair the failing case. The worker replies with:

```json
{"status": "done" | "question" | "stuck",
 "understood": "one line: what I took the request to mean",
 "how_to_tell": "one line: how the user can tell it worked",
 "summary": "what I did, for the pull request",
 "title": "commit title, at most 72 characters",
 "unsure": "what I could not check, or empty",
 "question": "only with status question",
 "next": ["further asks, in words, if the job was split"],
 "lesson": "one thing a later worker would want to know, or empty"}
```

The engine takes over what was committed and what was not, except for untracked directories that are git repositories of their own. `question` → `needs_you`. `stuck` → a failure. `done` with no change at all
ends as `dropped` if the reviewer agrees that nothing needed to change, and goes back like any failed review if not. While the worker runs, its work
is only in the job's own folder.

In every prompt, what somebody wrote (the request, the context, a lesson, the output of a test) has `> ` before each line, so that only the
system's own headings look like headings. They say who wrote the request: only words the user typed are called the user's.

**Check.** Two things run at the same time and both must pass. When the change touches `.github/`, the review comes first and the tests only
after it has passed, because GitHub runs a pushed workflow at once, with the rights it asks for.
- *Tests*, once per version of the change, on GitHub: push `small/<id>`, wait for the commit's check runs. At least one must succeed and none
  may fail; skipped and neutral ones count as neither. With `host = "local"`: `local_check`.
- *Review*, in a clone the worker never touched. First call: the request and context only, no change applied, reply
  `{"meant": "...", "expects": ["what the user would expect to see"]}`. Second call, same session, with the change now applied:
  its clone holds two commits without history, `base` and `change`, so that no word of the worker's is in it. For a repair it
  gets the failing case too. Reply:

```json
{"verdict": "pass" | "fail",
 "is_what_they_meant": true,
 "evidence": "what I ran and what happened",
 "problems": [{"what": "...", "evidence": "..."}],
 "notes": ["smaller things"],
 "could_not_check": "..."}
```

A `pass` with `is_what_they_meant: false` or with any problem counts as a fail. On a failure of either, the worker's session is resumed with the
problems and the failed tests' output, and that is one more round. `round` starts at 0, and the worker may fix `rounds` times:
with 2 it is called up to three times. After that the job has failed. A new review starts
a new session, and is told what earlier reviews found.

**Land.** Scan every line the change adds, and all text that will be published, with gitleaks and for `never_publish` strings. A hit is never published. In the
change, its file names, title or summary, the worker gets one round to remove it. Anywhere else (the user's words, what the worker
understood, a lesson, a further ask) it is replaced by `[withheld]` and the job goes on.
Then the very commit that passed the check is pushed to the target branch. It holds the whole change. The push is without force, so it is refused if the
branch has moved. On GitHub a pull request is opened first, for the record. GitHub marks it as merged by itself a few seconds after the push;
its branch stays until then, or for half a minute at most. GitHub is not asked to merge, because it would make a commit nobody tested,
with the account owner's private email address in it.
If the target branch moved and the change no longer applies cleanly, the engine puts its new state in the clone as `origin/<branch>`, and the worker is asked
to bring the change up to date. That is a round, and it is checked again.
If it applies cleanly but the branch moved, the tests run again on the combined result. When the job is over its branches are deleted, if the host lets us.

**Undo.** The change is taken out of the target branch as it is now, and lands in the same way, without a review, also in
`.github/`: it brings back only what had landed before. The tests run unless the result is exactly what was there before the change.

**Notebook.** Its own branch, so it never touches the code. `NOTEBOOK.md` holds lessons: when a job offers a lesson, one cheap call gets the
current notebook and the lesson and returns the whole new notebook, `{"notebook": "..."}`, merging or replacing. The call is asked for under 1,200 words,
and its answer is taken whatever its length. An undo leaves the lessons as they are. `jobs.jsonl` gets one public line per outcome
`landed`, `dropped` or `undone`; an undo adds a line, and no line is ever changed:
`{"id","from","words","understood","outcome","commit","cost_usd","minutes","rounds","at"}`. Both pass the scan. Context and transcripts never
leave home.

**Investigator.** Runs right after a job fails, before the next ask. It works in a copy of the failed clone, can read that job's directory, and is given all earlier entries of `failures.jsonl`, the landed repairs and the notebook.

```json
{"what": "what failed, in a line",
 "cause": "why, or what is still unknown",
 "reproduced": "yes" | "no" | "not tried",
 "how": "how it was made to happen again, or what was tried",
 "answer": "wait" | "retry" | "remove" | "fix" | "undo",
 "request": "for remove or fix: the ask, in words",
 "case": "for remove or fix: the exact case that failed",
 "expect": "what should change afterwards",
 "undo": "for undo: the job id of the repair",
 "guidance": "for the next attempt at the original ask, or empty",
 "lesson": "or empty"}
```

- `wait`: recorded. The original ask gets one more attempt.
- `retry`: the original ask is queued again with the guidance.
- `remove`, `fix`: a `repair` ask is queued ahead of everything else, and the original ask waits for it and then runs again.
- `undo`: that repair is undone, then the original ask runs again. Anything but a landed repair cannot be named; that counts as `wait`.

Three failed attempts at the same ask → `needs_you`, with a plain account of what was tried. A repair gets two attempts. Its first failure is
investigated, and `remove` or `fix` is then advice for its second attempt, not one more repair. After the second it is `needs_you` too, and the
original ask runs again without it. An investigation that itself fails counts as `wait`.

## The walls

They judge nothing about wording, and no agent can reach them.

1. **Sandbox.** Every agent call runs Claude Code with its sandbox required (`sandbox.enabled`, `failIfUnavailable`, no unsandboxed commands):
   writes only in its own clone, network only to `allow_domains`, home and the user's files unreadable. The process starts
   from an empty environment plus `HOME`, `PATH`, proxy and certificate variables. No tokens. Each clone has its own places for
   temporary files and downloaded crates, so that agents leave nothing for each other.
   The engine never runs git in a clone an agent has touched, because hooks, filters and settings planted there would run outside
   the sandbox. It reads the clone's commits as plain objects and its files through an index of `mirror.git`, and refuses a
   clone whose references or objects lead out of it.
2. **Scan** for secrets and private strings before anything is pushed: changes, branch names, pull request text, notebook.
   gitleaks runs with its own rules only: no file or comment in a change can switch it off, and file names and binary files are read too.
   It guards against accidents: text that was encoded on purpose gets through.
3. **Daily limit.** Before each call the engine adds up today's recorded cost; the call gets at most what is left. With nothing left the run stops, and says so.
   A call that was killed never says what it cost; `small status` counts such calls.
4. **Different eyes.** The reviewer is a different model and never sees the worker's reasoning or its reply.

## When the core changes itself

The engine's own source is in the repository it works on. After a landed change that touches `engine/`, `launcher/`, `prompts/` or `Cargo.*`, the engine
builds the landed commit in a clean clone, and runs the new binary's `selftest`. If it passes, `versions/current` points to it and the engine exits 75, so that
the launcher starts the new one. If not, `current` stays and the failure goes to the investigator. No ask waits for that; only the
investigator's repair, if any, follows. In home it is a job with `"from": "engine"`.

With no `versions/` yet, the launcher installs the `small-engine` beside itself as version `first`, which is both `current` and `good`.
A version becomes `good` when it has landed a real job. If `current` exits 70, panics or is killed by a signal it gave itself, and `good` is a different version, the
launcher writes a line to `versions/broken.jsonl`, points `current` back at `good`, and starts that. The good engine, on its next run, turns the line into a failure for
the investigator. So a broken engine is repaired by one that works.

An engine can also be broken without crashing, so that every job fails. So a version that is not `good` yet and sees its third failed attempt,
of any jobs together, exits 70 too. That last attempt is not counted against its ask, which runs again under the good engine.

Prompts are compiled into the engine, so a version is one file.

## Calling the agent

`agent_program` is run with `-p`, the prompt on standard input, `--output-format stream-json --verbose`, `--append-system-prompt-file`, `--json-schema`, `--model`, `--effort`, `--settings`,
`--setting-sources ""`, `--strict-mcp-config`, `--disable-slash-commands`, `--permission-mode acceptEdits`, `--permission-prompts none`, `--max-budget-usd`, and `--resume <session>` when continuing.
The engine also sets `SMALL_ROLE` to `worker`, `intent`, `reviewer`, `investigator` or `notebook`, for scripted agents in tests.
The last line of the stream with `"type":"result"` holds `structured_output`, `total_cost_usd`, `session_id` and `subtype`. On a resumed session `total_cost_usd` includes the earlier calls that ended; the recorded cost is this call's alone. `--max-budget-usd` counts only this call.

An agent with no output for 60 minutes is stopped and resumed once. A git command of the engine's own that talks to no
remote is stopped after 10 minutes, and that is an ordinary failure: something left in a clone, such as a named pipe, could keep it waiting for
ever. There is no other time limit.

## What is deliberately not here

No separate planner or plan review, no word rules on requests, no required phrases, no per-job cost stop, no replay of old readings, no check on the
agent's report, no second approval of something the user asked for. Before adding any of these back, show two failures it would have
prevented and why general ability did not.

## Done means

1. `cargo fmt --check`, `cargo clippy -D warnings` and `cargo test` pass, locally and on GitHub.
2. With a scripted agent: a request lands; a failed review goes back and then lands; a failed job is investigated and each of the five answers does what it says;
   a question waits for an answer; undo takes a change out; killing the run at any step loses nothing and the next run finishes; the daily limit stops a run;
   a planted secret and a planted private string are never pushed anywhere; a broken new engine is replaced by the last good one, and that is investigated.
3. With real agents: a small request lands on this branch and can be undone.
