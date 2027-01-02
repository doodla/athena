"""Runs the parts of Hermes that carry a long session, and writes down what they did.

    python3 studies/hermes-long-running-sessions/runs/scenes.py <hermes source> <empty directory> > out.json

Real: Hermes's source, unchanged, with its SQLite store, its compressor, its tools and its watchdogs. Stood in for: the
model, which answers from a script, and the packages in `standins.py` of the study of work handling. Each scene runs in a
process and a home of its own, and the scenes run side by side. Name some after the directory to run only those.
"""

import asyncio
import json
import logging
import os
import signal
import sqlite3
import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timedelta
from pathlib import Path
from types import SimpleNamespace

HERE = Path(__file__).resolve().parent
SOURCE, WORK = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve()
ONLY = sys.argv[3:]
ALONE = ONLY[:1] == ["--one"]  # this process runs one scene
HOME = WORK / "home"
WINDOW = 128_000
seen = []


def prepare():
    """Point Hermes at a home of its own and put the stand-ins in place, before anything of it is imported."""
    HOME.mkdir(parents=True, exist_ok=True)
    os.environ.update(HERMES_HOME=str(HOME), HOME=str(HOME))
    os.chdir(WORK)
    sys.dont_write_bytecode = True
    sys.path[:0] = [str(SOURCE), str(HERE.parents[1] / "hermes-work-handling" / "runs")]
    import standins
    standins.install()
    logging.disable(logging.CRITICAL)


def cut(text, start=None, end=None):
    """A part of a text, without the place where this was run."""
    return str(text).replace(str(WORK), "<work>")[start:end]


def note(id, what, evidence, fits):
    seen.append({"id": id, "at": time.strftime("%H:%M:%S"), "what": what, "evidence": [cut(line) for line in evidence],
                 "fits": bool(fits)})


def settings(text):
    (HOME / "config.yaml").write_text(text)


# ---- the agent and its model ------------------------------------------------------------------------------------------


def size(request):
    """What a provider would count, at four characters for a token."""
    return len(json.dumps([request["messages"], request.get("tools")], default=str)) // 4


def call(name, **arguments):
    return {"name": name, "arguments": json.dumps(arguments)}


def script(answer, aside=None):
    """`answer` gives the replies to the conversation, `aside` those to Hermes's own requests for a title or a summary,
    which carry no tools. Every reply reports how large its request was."""
    import standins

    def reply(request):
        own = request.get("tools") or "summar" not in str(request["messages"])[:4000].lower()
        given = answer(request) if own else (aside or (lambda _: {"text": "## Active Task\nGo on.\n## Goal\nA summary."}))(request)
        return given if isinstance(given, BaseException) else {"prompt_tokens": size(request), **given}
    standins.script = reply
    standins.requests.clear()
    return standins.requests


def new_store():
    from persistence_assembly import open_persistence, profile_scope
    return open_persistence(profile_scope(), eager=True)


def new_agent(store, session="s", toolsets=("file", "memory", "skills", "session_search", "todo"), told=None):
    import run_agent
    agent = run_agent.AIAgent(api_key="k", provider="custom", model="main", quiet_mode=True, persistence=store,
                              enabled_toolsets=list(toolsets), base_url="http://127.0.0.1:9/v1", platform="cli", session_id=session)
    if told is not None:
        agent.status_callback = lambda *words: told.append(str(words[-1]))
    return agent


def system(request):
    content = next(m["content"] for m in request["messages"] if m["role"] == "system")
    return content if isinstance(content, str) else "".join(part.get("text", "") for part in content)


def main_requests(requests):
    return [r for r in requests if r.get("tools")]


def summaries(requests):
    return [r for r in requests if not r.get("tools") and size(r) > 5000]


def rows(session="s"):
    with sqlite3.connect(HOME / "state.db") as db:
        return db.execute("SELECT active, compacted, count(*) FROM messages WHERE session_id=? GROUP BY 1, 2 ORDER BY 1 DESC",
                          (session,)).fetchall()


# ---- scenes: what a continued conversation is given --------------------------------------------------------------------


def scene_prompt():
    project = WORK / "project"
    project.mkdir()
    os.chdir(project)
    (HOME / "SOUL.md").write_text("You are PERSONA-ONE.")
    (project / "AGENTS.md").write_text("Project rule: RULE-ONE.")
    store = new_store()
    requests = script(lambda request: {"text": "Yes."})
    history = new_agent(store).run_conversation("one")["messages"]
    (HOME / "SOUL.md").write_text("You are PERSONA-TWO.")
    (project / "AGENTS.md").write_text("Project rule: RULE-TWO.")
    (HOME / "memories").mkdir(exist_ok=True)
    (HOME / "memories" / "MEMORY.md").write_text("The user's cat is called Tom.")
    skill = HOME / "skills" / "knots"
    skill.mkdir(parents=True)
    (skill / "SKILL.md").write_text("---\nname: knots\ndescription: How to tie knots.\n---\nTie it.\n")
    history = new_agent(store).run_conversation("two", conversation_history=history)["messages"]
    store.sessions.request_prompt_refresh(None)
    new_agent(store).run_conversation("three", conversation_history=history)
    first, second, third = main_requests(requests)
    said = str(second["messages"][-1]["content"])

    def has(request):
        return [word for word in ("PERSONA-ONE", "PERSONA-TWO", "RULE-ONE", "RULE-TWO") if word in system(request)]
    note("prompt-kept", "SOUL.md, AGENTS.md, a memory and a skill were changed between two turns, and the second turn ran in a new agent, as after a restart",
         [f"first prompt says: {has(first)}", f"second prompt is the same text: {system(first) == system(second)}",
          f"same tools: {first['tools'] == second['tools']}", f"the second user message, as sent: {said[:900]}"],
         system(first) == system(second) and first["tools"] == second["tools"] and "RULE-TWO" not in said and "PERSONA-TWO" not in said
         and "Tom" in said and "knots" in said)
    note("prompt-refreshed", "a refresh of the prompts was then asked for, as `hermes sessions refresh-prompts` does, and a third turn ran",
         [f"third prompt says: {has(third)}", f"the new memory is in the prompt: {'Tom' in system(third)}", f"the new skill is in the prompt: {'knots' in system(third)}"],
         has(third) == ["PERSONA-TWO", "RULE-TWO"] and "Tom" in system(third) and "knots" in system(third))


def scene_days():
    from agent.system_prompt import _timestamp_line
    agent = new_agent(new_store(), session="20260101_120000_abcdef")
    script(lambda request: {"text": "Yes."})
    lines = str(_timestamp_line(agent)).splitlines()
    today = time.strftime("%A, %B %d, %Y")
    note("date-lines", "the date lines of the prompt were built today for a conversation whose id says 1 January 2026", lines,
         "January 01, 2026" in lines[0] and today in lines[1])


# ---- scenes: a long conversation is made shorter ------------------------------------------------------------------------


def scene_triggers():
    from agent.compaction.context_compressor import ContextCompressor

    def trigger(window, reserved=None):
        c = ContextCompressor("m", config_context_length=window, max_tokens=reserved, quiet_mode=True)
        return c.threshold_tokens, c.tail_token_budget
    windows = {w: trigger(w) for w in (100_000, 128_000, 200_000, 500_000, 512_000, 1_000_000)}
    reserved = trigger(200_000, 64_000)
    note("triggers", "Hermes's compressor was asked at how many tokens it starts and how many it keeps word for word, for several windows",
         [*(f"window {w:,}: starts at {at:,}, keeps about {tail:,}" for w, (at, tail) in windows.items()),
          f"window 200,000 with 64,000 reserved for the answer: starts at {reserved[0]:,}"],
         windows[128_000][0] == 96_000 and windows[200_000] == (150_000, 10_000) and windows[500_000][0] == 375_000
         and windows[512_000][0] == 256_000 and windows[1_000_000] == (500_000, 25_000) and reserved[0] == 102_000)


def talk(agent, turns, first=0, history=None):
    for n in range(first, first + turns):
        history = agent.run_conversation(f"Question {n}: what about QWORD{n}?", conversation_history=history)["messages"]
    return history


def last_sizes(requests):
    return ([0, 0] + [size(r) for r in main_requests(requests)])[-2:]


def until_shorter(agent, requests, done, history, most=25):
    """Talk on until a request is much smaller than the one before it. Gives back the history and the number of questions."""
    while done < most:
        history, done = talk(agent, 1, done, history), done + 1
        if last_sizes(requests)[1] < 0.7 * last_sizes(requests)[0]:
            break
    return history, done


def long_answer(request):
    asked = len([m for m in request["messages"] if m["role"] == "user"])
    return {"text": f"AWORD{asked} " + " ".join(f"Point {n} of answer {asked} is about thing {n * 7919 % 9973}." for n in range(900))}


def scene_shorter():
    settings(f"model:\n  context_length: {WINDOW}\n")
    store, told = new_store(), []
    agent = new_agent(store, told=told)
    requests = script(long_answer)
    agent._todo_store.write([{"id": "1", "content": "paint the fence", "status": "in_progress"},
                             {"id": "2", "content": "buy the paint", "status": "completed"}])
    (HOME / "SOUL.md").write_text("You are PERSONA-ONE.")
    history = talk(agent, 3)
    (HOME / "SOUL.md").write_text("You are PERSONA-TWO.")
    history, done = until_shorter(agent, requests, 3, history)
    own = main_requests(requests)
    sizes = [size(r) for r in own]
    after = own[-1]
    text = json.dumps(after["messages"])
    first_users = [str(m["content"])[:12] for m in after["messages"] if m["role"] == "user"][:2]
    from tools.session_search_tool import session_search
    gone = next(f"AWORD{n}" for n in range(1, done) if f"AWORD{n} " not in text)
    found = json.loads(session_search(query=gone, current_session_id=agent.session_id, persistence=store))
    hits = [hit["snippet"] for hit in found["results"]]
    note("shortened", f"a talk with long answers went on until Hermes made it shorter; the window was {WINDOW:,} tokens",
         [f"size of each request in tokens: {sizes}", f"requests for a summary: {len(summaries(requests))}",
          f"the model asked for it: {[r['model'] for r in summaries(requests)]}", f"id of the conversation afterwards: {agent.session_id}",
          f"rows (active, compacted, number): {rows()}", f"what the person was told: {told}"],
         sizes[-1] < sizes[-2] and agent.session_id == "s" and any(r[:2] == (0, 1) for r in rows()) and len(summaries(requests)) == 1
         and summaries(requests)[0]["model"] == "main")
    note("after-shortening", "the next request after that; two todo items had been put into the store by hand",
         [f"it starts with the first messages: {first_users}", f"it calls the summary: {text[text.find('[CONTEXT COMPACTION'):][:330]}",
          f"the open todo item is back: {'paint the fence' in text}", f"the finished one is back: {'buy the paint' in text}",
          f"the prompt has the changed SOUL.md: {'PERSONA-TWO' in system(after)}"],
         "[CONTEXT COMPACTION" in text and "paint the fence" in text and "buy the paint" not in text and "PERSONA-TWO" in system(after)
         and first_users[0].startswith("Question 0"))
    note("old-words-found", "session_search was asked for a word of an answer that was no longer in the request",
         [f"the word: {gone}", f"found in: {hits}"], any(gone in hit for hit in hits))
    history, done = until_shorter(agent, requests, done, history, most=45)
    after = main_requests(requests)[-1]
    head = [str(m["content"])[:25] for m in after["messages"] if m["role"] != "system"][0]
    warned = [line for line in told if "accuracy may degrade" in line]
    note("shortened-twice", "the same talk went on until it was made shorter a second time",
         [f"the first message after the prompt now starts: {head}", f"what the person was told: {warned[:1]}",
          f"rows (active, compacted, number): {rows()}"],
         "CONTEXT COMPACTION" in head and bool(warned))


def scene_tool_output():
    settings(f"model:\n  context_length: {WINDOW}\n")
    for n in range(40):
        (WORK / f"book{n}.txt").write_text("\n".join(f"book {n} line {i} " + "word " * 12 for i in range(500)))
    store = new_store()
    agent = new_agent(store)
    reads = []

    def answer(request):
        if request["messages"][-1]["role"] == "tool":
            return {"text": "Read."}
        reads.append(1)
        return {"calls": [call("read_file", path=str(WORK / f"book{len(reads) - 1}.txt"))]}
    requests = script(answer)
    history = None
    sizes = [0, 0]
    while sizes[-1] >= sizes[-2] and len(reads) < 35:
        history = agent.run_conversation(f"Read book {len(reads)}.", conversation_history=history)["messages"]
        sizes = [size(r) for r in main_requests(requests)]
    tools = [str(m["content"]) for m in main_requests(requests)[-1]["messages"] if m["role"] == "tool"]
    moved = [t for t in tools if "cache/pruned" in t]
    files = list((HOME / "cache" / "pruned").rglob("*.*"))
    note("tool-output-moved", "the model read one file of about 40,000 characters in each turn, until a request was smaller than the one before it",
         [f"size of each request in tokens: {sizes}", f"summaries written ahead: {len(summaries(requests))}",
          f"a summary stands in the last request: {'[CONTEXT COMPACTION' in json.dumps(main_requests(requests)[-1]['messages'])}", f"rows (active, compacted, number): {rows()}",
          f"what stands for the oldest result: {moved[0] if moved else tools[0][:300]}", f"results moved to files: {len(files)}"],
         bool(moved) and "[CONTEXT COMPACTION" not in json.dumps(main_requests(requests)[-1]["messages"]) and bool(files))


def failing_summary(id, what, reply, want):
    """One talk of its own whose summary is answered with `reply`."""
    settings(f"model:\n  context_length: {WINDOW}\n")
    store, told = new_store(), []
    agent = new_agent(store, told=told)
    requests = script(long_answer, lambda request: reply())
    history, done = None, 0
    while done < 20 and not any("aborted" in line or "complete" in line for line in told):
        history, done = talk(agent, 1, done, history), done + 1
    sizes = last_sizes(requests)
    text = json.dumps(main_requests(requests)[-1]["messages"])
    at = text.find("[CONTEXT COMPACTION")
    warnings = [line for line in told if "ompress" in line or "ompact" in line]
    note(id, what, [f"rows (active, compacted, number): {rows()}", f"size of the last two requests in tokens: {sizes}",
                    f"what the person was told: {warnings}", f"a summary stands in the next request: {at >= 0}",
                    f"the model's words are in it: {'cannot help with that' in text}"],
         want(sizes, rows(), warnings, text))


def scene_summary_500():
    import openai
    failing_summary("summary-server-error", "the request for the summary was answered with error 500",
                    lambda: openai.InternalServerError("broken", status=500, body={"error": {"message": "broken"}}),
                    lambda sizes, kept, told, text: sizes[1] > sizes[0] and len(kept) == 1 and any("No messages were dropped" in t for t in told))


def scene_summary_429():
    import openai
    failing_summary("summary-rate-limit", "the request for the summary was answered with error 429",
                    lambda: openai.RateLimitError("slow down", status=429, body={"error": {"message": "rate limit"}}),
                    lambda sizes, kept, told, text: sizes[1] < sizes[0] and any(r[:2] == (0, 1) for r in kept) and any("fallback" in t for t in told))


def scene_summary_504():
    import openai
    failing_summary("summary-gateway-timeout", "the request for the summary was answered with error 504",
                    lambda: openai.InternalServerError("upstream", status=504, body={"error": {"message": "upstream"}}),
                    lambda sizes, kept, told, text: sizes[1] < sizes[0] and any(r[:2] == (0, 1) for r in kept) and any("fallback" in t for t in told))


def scene_summary_timeout():
    import openai
    failing_summary("summary-no-answer", "the request for the summary ended with the error that the provider's library raises when no answer comes in time",
                    lambda: openai.APITimeoutError("Request timed out."),
                    lambda sizes, kept, told, text: sizes[1] > sizes[0] and len(kept) == 1 and any("No messages were dropped" in t for t in told))


def scene_summary_refused():
    failing_summary("summary-refusal", "the model answered the request for the summary with a refusal in words",
                    lambda: {"text": "I'm sorry, but I cannot help with that."},
                    lambda sizes, kept, told, text: sizes[1] < sizes[0] and "cannot help with that" in text
                    and not any("⚠" in t for t in told))


# ---- scenes: the store --------------------------------------------------------------------------------------------------


def scene_store():
    from persistence.sqlite._holder import StoreHolder
    from storage_errors import classify_persistence_error
    path = HOME / "state.db"
    store = StoreHolder(path)
    store._execute_write(lambda c: c.execute("INSERT INTO sessions(id,source,started_at) VALUES('s','cli',1)"))

    def add(c):
        c.execute("INSERT INTO messages(session_id,role,content,timestamp) VALUES('s','user',?,?)", ("x" * 20_000, time.time()))

    def attempt(**options):
        try:
            store._execute_write(add, **options)
            return "saved"
        except Exception as error:
            return f"{type(error).__name__}, cause {classify_persistence_error(error)}"
    pages = store._conn.execute("PRAGMA page_count").fetchone()[0]
    store._conn.execute(f"PRAGMA max_page_count={pages + 2}")
    full = [attempt() for _ in range(3)]
    store._conn.execute("PRAGMA max_page_count=1000000")
    freed = attempt()
    note("disk-full", "the database was given no more room, which SQLite reports as a full disk, and then room again",
         [f"writes: {full}", f"the write after there was room: {freed}"], "disk" in full[-1] and freed == "saved")

    for _ in range(200):
        attempt()
    store._conn.execute("PRAGMA wal_checkpoint(TRUNCATE)")
    root, page = store._conn.execute("SELECT rootpage FROM sqlite_master WHERE name='messages'").fetchone()[0], \
        store._conn.execute("PRAGMA page_size").fetchone()[0]
    with open(path, "r+b") as file:
        file.seek((root - 1) * page)
        file.write(b"\xff" * page)
    store._conn.execute("PRAGMA shrink_memory")
    after = [attempt(), attempt()]
    note("page-damaged", "one page of the table of messages was overwritten while the store was open", [f"the next two writes: {after}"],
         all("StateDbCorrupt" in a for a in after))


def scene_store_emptied():
    from persistence.sqlite._holder import StoreHolder
    path = HOME / "state.db"
    store = StoreHolder(path)
    store._execute_write(lambda c: c.execute("INSERT INTO sessions(id,source,started_at) VALUES('s','cli',1)"))
    store.close()
    for extra in HOME.glob("state.db-*"):
        extra.unlink()
    path.write_bytes(b"\0" * 8192)
    store = StoreHolder(path)
    left = store._conn.execute("SELECT count(*) FROM sessions").fetchone()[0]
    aside = [p.name.split("-")[0] for p in HOME.glob("state.db.zeroed*")]
    note("file-zeroed", "the database file was overwritten with zeros while Hermes was off, and opened again",
         [f"sessions in it: {left}", f"the old file was kept as: {aside}"], left == 0 and bool(aside))


# ---- scenes: crashes ----------------------------------------------------------------------------------------------------


async def chat_owner(store_home, answer, name):
    """Hermes's owner of the queue, with a chat app as the sender. `answer` runs the turn."""
    from gateway.config import GatewayConfig
    from gateway.session import SessionStore
    from gateway.session_authority import initialize_session_authority
    from persistence_assembly import open_persistence, profile_scope
    store = SessionStore(store_home / "sessions", GatewayConfig())
    store._db = open_persistence(profile_scope(home=store_home), eager=True)
    store._persistence_beside = lambda pinned: pinned
    told = []

    async def handle(event):
        from gateway.session_results import execution_result
        result = await answer(event)
        execution_result.get()["result"] = result
        return result["final_response"]
    runner = SimpleNamespace(_session_db=store._db, session_store=store, _draining=False, _handle_message=handle,
                             _adapter_for_source=lambda source, app=SimpleNamespace(): app, config=GatewayConfig(), adapters={},
                             _authorization_home_for_source=lambda source: store_home, _adapter_flag=lambda *names: False,
                             _adapter_profile_for_source=lambda source: None, _is_user_authorized_for_source=lambda *who, **how: True)
    owner = await initialize_session_authority(runner, profile_id="default", instance_id=name)
    return owner, told


def admissions(home):
    with sqlite3.connect(home / "state.db") as db:
        return db.execute("SELECT request_id, status, outcome FROM session_admissions ORDER BY seq").fetchall()


def message(id, words):
    from gateway.config import Platform
    from gateway.platforms.event import MessageEvent
    from gateway.session import SessionSource
    return MessageEvent(text=words, message_id=id, source=SessionSource(
        platform=Platform.TELEGRAM, chat_id="7", chat_type="dm", user_id="7", user_name="Ann", profile="default"))


async def chat_doomed():
    async def answer(event):
        (HOME / "ready").write_text("")
        await asyncio.sleep(600)
    owner, _ = await chat_owner(HOME, answer, "first")
    await owner._admit_native(message("1", "write the file"))
    await asyncio.sleep(600)


def child(name):
    """Start this scene's victim in a process of its own, wait until it says that it is ready, and kill it."""
    process = subprocess.Popen([sys.executable, __file__, str(SOURCE), str(WORK), "--victim", name],
                               stdout=subprocess.DEVNULL, stderr=(WORK / "victim.err").open("w"))
    until = time.time() + 60
    while not (HOME / "ready").exists() and time.time() < until and process.poll() is None:
        time.sleep(0.1)
    time.sleep(0.5)
    process.send_signal(signal.SIGKILL)
    process.wait()


def scene_chat_killed():
    child("chat_doomed")
    before = admissions(HOME)

    async def go():
        ran = []

        async def answer(event):
            ran.append(event.text)
            return {"final_response": "ok", "completed": True, "messages": []}
        owner, _ = await chat_owner(HOME, answer, "second")
        await asyncio.sleep(1)
        waiting = admissions(HOME)
        from gateway.session_authorities import holds_admission
        with sqlite3.connect(HOME / "state.db") as db:
            session = db.execute("SELECT target_session_id FROM session_admissions").fetchone()[0]
        left_out = holds_admission(owner, session)
        await owner._admit_native(message("2", "are you there?"))
        await asyncio.sleep(2)
        with sqlite3.connect(HOME / "state.db") as db:
            notice = [r[0] for r in db.execute("SELECT content FROM messages WHERE content LIKE '%interrupted%'")]
        note("chat-killed", "the process died while it worked on a message from a chat app, a new one took over, and the person wrote again",
             [f"rows at the kill: {before}", f"rows after the new start: {waiting}", f"rows at the end: {admissions(HOME)}",
              f"turns that ran after the restart: {ran}", f"note in the conversation: {notice}",
              f"the test by which the older way of going on leaves a conversation alone says: {left_out}"],
             before[0][1] == "started" and ran == ["are you there?"] and [r[1:] for r in admissions(HOME)] == [
                 ("terminal", "interrupted"), ("terminal", "completed")] and left_out)
    asyncio.run(go())


def scene_after_a_break():
    from agent.compaction.assembly import canonicalize_replay_history
    from gateway.run import build_resume_recovery_note

    def history(tool):
        return [{"role": "user", "content": "do it"}, {"role": "assistant", "content": "", "tool_calls": [
            {"id": "c1", "type": "function", "function": {"name": tool, "arguments": "{}"}}]}]
    sent = {tool: [m["role"] + ": " + str(m.get("content"))[:150] for m in canonicalize_replay_history(history(tool))][1:]
            for tool in ("terminal", "read_file")}
    words = str(build_resume_recovery_note("restart_timeout", "go on", history=history("terminal")))
    note("open-tool-calls", "a history made by hand that ends with an unanswered tool call was made ready for the model",
         [f"{tool}: {rest}" for tool, rest in sent.items()],
         "UNKNOWN" in str(sent["terminal"]) and sent["read_file"] == [])
    note("break-note", "Hermes was asked for the words of its note to the model after an interruption", [words],
         "interrupted" in words and "UNKNOWN" in words and "terminal" in words)


def jobs_doomed():
    from tools.process_registry import process_registry
    process_registry.recover_from_checkpoint()  # what every gateway does at its start
    quiet = process_registry.spawn_local(f"sleep 6; touch {WORK}/quiet-done", cwd=str(WORK))
    loud = process_registry.spawn_local(f"for i in $(seq 1 60); do echo line $i; sleep 0.1; done; touch {WORK}/loud-done", cwd=str(WORK))
    for job in (quiet, loud):
        job.notify_on_complete = True
    process_registry._write_checkpoint()
    (HOME / "ready").write_text(json.dumps([quiet.id, loud.id]))
    time.sleep(600)


def scene_background_commands():
    import ctypes
    sys.modules["psutil"] = None  # without this package Hermes asks the system itself whether a process lives
    ctypes.CDLL(None).prctl(36, 1)  # what the killed process leaves behind becomes ours, as it would become init's
    child("jobs_doomed")
    from tools.process_registry import process_registry
    quiet, loud = json.loads((HOME / "ready").read_text())
    found = process_registry.recover_from_checkpoint()
    listed = {job: process_registry.poll(job).get("status") for job in (quiet, loud)}
    time.sleep(8)
    try:
        while os.waitpid(-1, os.WNOHANG)[0]:
            pass
    except ChildProcessError:
        pass
    done = {"quiet": (WORK / "quiet-done").exists(), "loud": (WORK / "loud-done").exists()}
    ended = process_registry.poll(quiet)
    note("commands-after-crash", "two background commands, started through Hermes's registry and not under systemd, were running when their process was killed: one silent, one that printed a line every tenth of a second",
         [f"picked up by the next process: {found}", f"state of the silent one then: {listed[quiet]}", f"state of the printing one then: {listed[loud]}",
          f"reached its last step: {done}", f"what Hermes says of the silent one after its end: {ended}",
          f"notices that it ended: {process_registry.completion_queue.qsize()}"],
         listed[quiet] == "running" and done == {"quiet": True, "loud": False} and ended.get("status") == "not_found"
         and process_registry.completion_queue.empty())


def loop_doomed():
    from gateway.shutdown_watchdog import start_loop_liveness_watchdog

    async def go():
        start_loop_liveness_watchdog(asyncio.get_running_loop(), probe_interval=0.3, probe_timeout=0.1, max_strikes=3)
        await asyncio.sleep(1)
        (HOME / "began").write_text(str(time.time()))
        time.sleep(60)  # a mistake in the code: everything in this process stands still
    asyncio.run(go())


def scene_watchdogs():
    began = subprocess.run([sys.executable, __file__, str(SOURCE), str(WORK), "--victim", "loop_doomed"], capture_output=True, text=True)
    note("loop-blocked", "the loop that all conversations share was blocked; the probes were set to 0.3 seconds and 0.1 to answer, in place of 30 and 10",
         [f"exit code of the process: {began.returncode}", f"it came {time.time() - float((HOME / 'began').read_text()):.0f} seconds after the block"],
         began.returncode == 75)

    import gateway.status as status
    now = [datetime.now().astimezone()]
    status.datetime = SimpleNamespace(now=lambda zone: now[0].astimezone(zone), fromtimestamp=datetime.fromtimestamp)
    waits = []
    for _ in range(14):
        waits.append(getattr(status.record_start_and_check_storm(max_starts=5, window_s=120), "backoff_s", 0))
        now[0] += timedelta(seconds=waits[-1] + 1)
    note("many-starts", "the gateway's count of its own starts was called for a gateway that dies one second after each start, with a clock that was moved on by each wait",
         [f"seconds to wait before each start: {waits}"], waits[:9] == [0] * 5 + [10, 20, 40, 80])

    from agent.turn_liveness import resolve_turn_liveness_settings
    from hermes_cli.config import load_config
    from gateway.restart import resolve_restart_exit_wait_budget
    agent = load_config()["agent"]
    budget = resolve_restart_exit_wait_budget(agent["restart_drain_timeout"], agent["restart_after_turn_timeout"], agent["cron_drain_timeout"])
    note("limits", "Hermes was asked for its limits with no settings file",
         [f"a turn without progress, and how often that is looked at: {resolve_turn_liveness_settings(load_config())}",
          f"seconds an update waits for gateways: {budget}"], resolve_turn_liveness_settings(load_config()) == (600.0, 15.0) and budget == 1885)

    from gateway.restart_when_idle import await_idle
    work = [1]
    told = []
    runner = SimpleNamespace(_awaitable_work_count=lambda: work[0], _describe_active_work=lambda: [], _restart_after_turn_timeout=0.2,
                             _scale_to_zero_status=lambda *words: told.append(words))

    async def wait():
        task = asyncio.create_task(await_idle(runner))
        await asyncio.sleep(2)
        still = not task.done()
        work[0] = 0
        return still, await asyncio.wait_for(task, 5)
    still, idle = asyncio.run(wait())
    note("restart-waits", "Hermes's wait for a quiet moment ran against a count of work made up here, which stayed at one for ten times the configured interval and then fell to none",
         [f"still waiting while the work went on: {still}", f"ready to restart once it ended: {idle}"], still and idle)


def scene_killed_update():
    """A checkout of two versions. An update writes its marker and dies with one of two files moved."""
    from hermes_cli._early_recovery import interrupted_pull_marker, restore_interrupted_pull
    root = WORK / "checkout"
    root.mkdir()

    def git(*words):
        return subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@example.org", *words], cwd=root, check=True,
                              capture_output=True, text=True).stdout.strip()
    git("init", "-q", "-b", "main")
    commits = []
    for version in ("old", "new"):
        for name in ("a.py", "b.py"):
            (root / name).write_text(f"version = '{version}'\n" * 3)
        git("add", "-A")
        git("commit", "-q", "-m", version)
        commits.append(git("rev-parse", "HEAD"))
    git("reset", "-q", "--hard", commits[0])
    subprocess.run([sys.executable, __file__, str(SOURCE), str(WORK), "--victim", "half_updated", *commits], check=False, capture_output=True)
    torn = {name: (root / name).read_text().split("'")[1] for name in ("a.py", "b.py")}
    marked = interrupted_pull_marker(root).is_file()
    restored = restore_interrupted_pull(root)
    whole = {name: (root / name).read_text().split("'")[1] for name in ("a.py", "b.py")}
    note("update-killed", "a small checkout stood in for Hermes's own; the process died after Hermes's marker was written and one of two files had moved",
         [f"files at the kill: {torn}", f"marker there: {marked}", f"the next start repaired it: {restored}", f"files then: {whole}"],
         set(torn.values()) == {"old", "new"} and set(whole.values()) == {"old"} and restored)


def half_updated(pre, target):
    from hermes_cli.update_cmd_commit import arm_tree_move
    root = WORK / "checkout"
    arm_tree_move(["git"], root, pre=pre, target=target, stash=None)
    (root / "a.py").write_bytes(subprocess.run(["git", "show", f"{target}:a.py"], cwd=root, capture_output=True, check=True).stdout)
    os.kill(os.getpid(), signal.SIGKILL)


# ---- scenes: nobody is there ----------------------------------------------------------------------------------------------


def scene_jobs():
    from cron.jobs import advance_next_run, claim_job_for_fire, create_job, get_due_jobs, load_jobs, save_jobs, use_cron_store
    with use_cron_store(HOME):
        every = create_job(prompt="report", schedule="every 1h", deliver="local", name="hourly")
        once = create_job(prompt="remind", schedule="in 30m", deliver="local", name="once")
        now = datetime.now().astimezone()

        def late(job, by):
            jobs = load_jobs()
            next(j for j in jobs if j["id"] == job["id"])["next_run_at"] = (now - by).isoformat()
            save_jobs(jobs)
        late(every, timedelta(hours=10))
        late(once, timedelta(minutes=5))
        due = [j["name"] for j in get_due_jobs()]
        advance_next_run(every["id"])  # the scheduler does these two before it starts the job
        claim_job_for_fire(every["id"])
        again = [j["name"] for j in get_due_jobs() if j["id"] == every["id"]]
        following = next(j for j in load_jobs() if j["id"] == every["id"])["next_run_at"]
        with sqlite3.connect(HOME / "cron" / "executions.db") as db:
            columns = [c[1] for c in db.execute("PRAGMA table_info(executions)")]
            missed = [{k: v for k, v in zip(columns, row) if k in ("status", "error") and v}
                      for row in db.execute("SELECT * FROM executions")]
        note("jobs-after-downtime", "an hourly job was ten hours late and a one-time job five minutes late when the scheduler looked",
             [f"due now: {due}", f"the hourly one is due again at once: {bool(again)}", f"its next time lies ahead: {datetime.fromisoformat(following) > now}",
              f"written in the record of runs: {missed}", f"the one-time job is still planned: {'once' in [j['name'] for j in load_jobs() if j.get('enabled', True)]}"],
             due == ["hourly"] and not again and "once" not in due)

        from cron.jobs import mark_job_run
        for n in range(12):
            mark_job_run(every["id"], False, error="no such file")
        job = next(j for j in load_jobs() if j["id"] == every["id"])
        note("job-keeps-failing", "the hourly job was then marked as failed twelve times in a row",
             [f"enabled: {job.get('enabled')}", f"state: {job.get('state')}", f"has a next time: {bool(job.get('next_run_at'))}"],
             job.get("enabled") is not False and job.get("state") != "paused" and job.get("next_run_at"))


def scene_nobody_answers():
    from approval.gate import check_all_command_guards
    os.environ["HERMES_CRON_SESSION"] = "1"
    check_all_command_guards("pwd", "local")  # the first call loads what the others need
    began = time.monotonic()
    risky, plain = check_all_command_guards("rm -rf ./build", "local"), check_all_command_guards("ls", "local")
    took = time.monotonic() - began
    del os.environ["HERMES_CRON_SESSION"]
    note("risky-command-in-a-job", "a scheduled job wanted to run `rm -rf ./build`, and then `ls`",
         [f"the first was approved: {risky['approved']}", f"what the model is told: {cut(risky.get('message'), end=500)}", f"the second was approved: {plain['approved']}",
          f"both answers came within one second: {took < 1}"], not risky["approved"] and plain["approved"] and took < 1)

    from approval.clarify_gateway import get_clarify_timeout, register, wait_for_response
    from approval.context import _get_approval_timeout
    register("q1", "s1", "Which one?", ["a", "b"])
    answer = wait_for_response("q1", timeout=1)
    note("unanswered", "Hermes was asked how long it waits for a person, and a question was left unanswered for one second",
         [f"seconds for an approval: {_get_approval_timeout()}", f"seconds for a question: {get_clarify_timeout()}", f"the answer that came back: {answer}"],
         _get_approval_timeout() == 300 and get_clarify_timeout() == 90 and answer is None)

    from agent.tool_guardrails import ToolCallGuardrailConfig, ToolCallGuardrailController

    def stopped(platform, tool, argument):
        """After how many different failing calls of one tool the turn is ended, or None after nine."""
        guard = ToolCallGuardrailController(ToolCallGuardrailConfig.from_mapping({}, platform=platform))
        for n in range(1, 10):
            guard.before_call(tool, {argument: f"try {n}"})
            if guard.after_call(tool, {argument: f"try {n}"}, '{"error": "no"}', failed=True).action == "halt":
                return n
    stops = {f"{tool}, {name}": stopped(name, tool, argument) for name in ("cron", "telegram", "cli", "desktop")
             for tool, argument in (("read_file", "path"), ("terminal", "command"))}
    note("who-is-stopped", "nine failing calls of one tool, each with other arguments, were reported to Hermes's guard; the number is the call at which it ends the turn",
         [stops], stops == {f"{tool}, {name}": 8 if tool == "read_file" and name in ("cron", "telegram") else None
                            for name in ("cron", "telegram", "cli", "desktop") for tool in ("read_file", "terminal")})


def scene_goals():
    import hermes_cli.goals.manager as manager
    import openai
    settings("model:\n  provider: custom\n  default: main\n  base_url: http://127.0.0.1:9/v1\n  api_key: k\n")
    store = new_store()
    from persistence.conversation.sessions import NewSession

    def goal(session, turns, verdict):
        store.sessions.create(NewSession(session, "cli"))
        one = manager.GoalManager(session)
        one.set("paint the fence", max_turns=turns)
        script(lambda request: verdict, lambda request: verdict)
        ends = []
        while len(ends) < 12:
            ends.append(one.evaluate_after_turn("I am working on it."))
            if not ends[-1]["should_continue"]:
                break
        return ends
    short = goal("g1", 3, {"text": '{"verdict": "continue", "reason": "not yet"}'})
    away = goal("g2", 100, openai.InternalServerError("broken", status=500, body={"error": {"message": "broken"}}))
    from hermes_cli.config import load_config
    note("goal-limit", "a goal with a limit of three turns, whose judge always said that it was not reached",
         [f"turns until it stopped: {len(short)}", f"state: {short[-1]['status']}", f"what Hermes sends to go on: {short[0]['continuation_prompt'][:200]}",
          f"the limit without a setting: {load_config()['goals']['max_turns']}"],
         len(short) == 3 and short[-1]["status"] == "paused" and load_config()["goals"]["max_turns"] == 250)
    note("goal-judge-away", "a goal whose judge was answered with error 500 every time", [f"turns until it stopped: {len(away)}", f"state: {away[-1]['status']}", cut(away[-1]["message"])],
         len(away) == 5 and away[-1]["status"] == "paused")


# ---- scenes: what goes stale ----------------------------------------------------------------------------------------------


def scene_files():
    from tools.builtin.files.tool import clear_file_ops_cache, patch_tool, read_file_tool, write_file_tool
    path = WORK / "plan.txt"
    path.write_text("one\ntwo\nthree\n")
    first, second = (read_file_tool(str(path), task_id="s") for _ in range(2))
    path.write_text("one\ntwo\nthree, changed by a person\n")
    same_turn = patch_tool(mode="replace", path=str(path), old_string="one", new_string="ONE", task_id="s")
    path.write_text("ONE\ntwo\nthree, changed again\n")
    whole = write_file_tool(str(path), "new\n", task_id="s")
    other = WORK / "other.txt"
    other.write_text("one\n")
    for each in (path, other):
        read_file_tool(str(each), task_id="s")
    clear_file_ops_cache("s", keep_write_baselines=True)  # what the end of a turn does
    path.write_text("ONE\ntwo\nthree, changed between turns\n")
    other.write_text("one, changed between turns\n")
    next_turn = patch_tool(mode="replace", path=str(path), old_string="two", new_string="TWO", task_id="s")
    whole_next = write_file_tool(str(other), "new\n", task_id="s")
    note("file-read-twice", "the model read the same unchanged file twice", [cut(first, end=120), cut(second, end=300)],
         "three" in first and "unchanged" in second)
    note("file-changed", "a person changed the file after the model had read it, in the same turn",
         [f"a small edit: {cut(same_turn, end=600)}", f"replacing the whole file: {cut(whole, end=300)}"],
         "_warning" in same_turn and "Refusing to overwrite" in whole)
    note("file-changed-next-turn", "the same, but the turn of the reading had ended",
         [f"a small edit: {cut(next_turn, end=600)}", f"replacing the whole file: {cut(whole_next, end=300)}"],
         "_warning" not in next_turn and "TWO" in next_turn and "Refusing to overwrite" in whole_next)


def scene_same_call():
    from agent.tool_guardrails import ToolCallGuardrailController

    def seven(tool, args, result):
        guard, lines = ToolCallGuardrailController(), []
        for n in range(1, 8):
            before = guard.before_call(tool, args).action
            if before != "allow":
                lines.append(f"{tool}, call {n}: not run ({before})")
                continue
            warned = guard.after_call(tool, args, result, failed=False)
            told = warned.message if warned.action == "warn" else guard.observe_call(tool, args, result).notice
            lines.append(f"{tool}, call {n}: run, note to the model: {cut(told or 'none', end=110)}")
        return lines
    command = seven("terminal", {"command": "make"}, json.dumps({"output": "x" * 600, "exit_code": 0}))
    search = seven("search_files", {"pattern": "x"}, json.dumps({"matches": "x" * 600}))
    note("same-call-seven-times", "Hermes's guard was told of one command, and then of one search, made seven times in a row with the same result", command + search,
         all(": run" in line for line in command) and [": none" in line for line in command] == [True, True] + [False] * 5
         and [": none" in line for line in search[:5]] == [True] + [False] * 4
         and [": run" in line for line in search] == [True] * 5 + [False] * 2)


# ---- running them -----------------------------------------------------------------------------------------------------------


def one(name):
    """Run one scene in a process of its own and give back what it saw."""
    place = WORK / name
    place.mkdir(parents=True)
    done = subprocess.run([sys.executable, __file__, str(SOURCE), str(place), "--one", name], capture_output=True, text=True, timeout=170)
    (place / "log").write_text(done.stdout[-20000:] + done.stderr[-20000:])
    record = place / "seen.json"
    if not record.exists():
        print(f"BROKE {name}\n{done.stderr[-1500:]}", file=sys.stderr)
        return []
    found = json.loads(record.read_text())
    for o in found:
        print(f"{'ok ' if o['fits'] else 'NOT'} {o['id']}", *([] if o["fits"] else o["evidence"]), sep="\n      ", file=sys.stderr)
    return found


def main():
    names = [n[6:] for n in globals() if n.startswith("scene_") and (not ONLY or n[6:] in ONLY)]
    with ThreadPoolExecutor(max(2, min(6, (os.cpu_count() or 2) - 1))) as pool:
        found = [o for part in pool.map(one, names) for o in part]
    claims = json.loads((HERE.parent / "claims.json").read_text()) if (HERE.parent / "claims.json").exists() else []
    for o in found:
        o["claims"] = [c["id"] for c in claims for s in c["sources"] if s.get("observation") == o["id"]]
    json.dump({"schema": "study.run/1", "hermes-agent": "2973acab88a1580343b65a9811748f0c3e14840f", "settings": [
        f"Python {sys.version.split()[0]}, SQLite {sqlite3.sqlite_version}, Linux, run on {time.strftime('%Y-%m-%d')}",
        "Hermes's own source, unchanged, with a new empty home for each scene",
        f"no settings file, except that the scenes about long conversations set a window of {WINDOW:,} tokens, and the one about goals names the model",
        "the model is a script that counts four characters as one token: no provider was called and nothing was paid",
        "standins.py of the study of work handling replaces openai, httpx and other packages that this machine lacks",
        "the gateway was not run as a server: its parts were called one by one",
    ], "observations": found}, sys.stdout, indent=1, ensure_ascii=False)
    print()


if __name__ == "__main__":
    if ONLY[:1] == ["--victim"]:
        prepare()
        ran = globals()[ONLY[1]](*ONLY[2:])
        if asyncio.iscoroutine(ran):
            asyncio.run(ran)
    elif ALONE:
        prepare()
        globals()["scene_" + ONLY[1]]()
        (WORK / "seen.json").write_text(json.dumps(seen))
        os._exit(0)
    else:
        main()
