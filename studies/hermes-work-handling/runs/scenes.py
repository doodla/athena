"""Runs Hermes's own queue and turn loop, and writes down what they did.

    python3 studies/hermes-work-handling/runs/scenes.py <hermes source> <empty directory> > out.json

Real: Hermes's source, unchanged, with its SQLite store and its tools. Stood in for: the model, which answers from a
script, and the packages in `standins.py`. In the scenes of the queue a small function takes the place of a whole turn. Waiting for a retry costs no time here: the clock that Hermes waits on is
moved forward instead, and the seconds it asked for are written down.
"""

import asyncio
import json
import logging
import os
import signal
import sqlite3
import subprocess
import sys
import threading
import time
from pathlib import Path
from types import SimpleNamespace

HERE = Path(__file__).resolve().parent
SOURCE, WORK = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve()
os.environ.update(HERMES_HOME=str(WORK / "home"), HOME=str(WORK / "home"))
(WORK / "home").mkdir(parents=True, exist_ok=True)
os.chdir(WORK)
sys.dont_write_bytecode = True
sys.path[:0] = [str(SOURCE), str(HERE)]

import standins

standins.install()

import openai

import agent.chat_completion_helpers as sending
import agent.chat_completion_stream_monitor as streaming
import agent.turn_interrupt_exit as backoff
import hermes_time
import run_agent
from persistence_assembly import open_persistence, profile_scope

logging.disable(logging.CRITICAL)

out, sys.stdout = sys.stdout, sys.stderr  # Hermes prints as it works; only the record goes to the output
seen = []
waits = []
moved = [0.0]


def cut(text, start=None, end=None):
    """A part of a text, without the place where this was run."""
    return str(text).replace(str(WORK), "<work>")[start:end]


def note(id, what, evidence, fits):
    seen.append({"id": id, "at": time.strftime("%H:%M:%S"), "what": what, "evidence": [str(line) for line in evidence], "fits": bool(fits)})
    print(f"{'ok ' if fits else 'NOT'} {id}", *([] if fits else evidence), sep="\n      ", file=sys.stderr)


# ---- a clock that is moved instead of waited for ----------------------------------------------------------------------

_real_clock, _real_wait = hermes_time.deadline_clock, backoff.interruptible_backoff_sleep
hermes_time.deadline_clock = lambda: _real_clock() + moved[0]


def _sleep(seconds):
    moved[0] += seconds
    time.sleep(0)


class _MovedTime:
    """The module `time`, for the two files of Hermes that count the 60 seconds between repeats without streaming."""

    def __getattr__(self, name):
        return getattr(time, name)

    def monotonic(self):
        return time.monotonic() + moved[0]


backoff.time = SimpleNamespace(sleep=_sleep, time=time.time, monotonic=time.monotonic)
sending.time = streaming.time = _MovedTime()


def _noted_wait(agent, wait_time, *args, **kwargs):
    waits.append(round(wait_time, 1))
    return _real_wait(agent, wait_time, *args, **kwargs)


for module in list(sys.modules.values()):
    if getattr(module, "interruptible_backoff_sleep", None) is _real_wait:
        module.interruptible_backoff_sleep = _noted_wait


# ---- the model and the agent ------------------------------------------------------------------------------------------


def failure(status, words):
    kind = {400: openai.BadRequestError, 401: openai.AuthenticationError, 429: openai.RateLimitError}
    return kind.get(status, openai.InternalServerError)(words, status=status, body={"error": {"message": words}})


def turn(replies, words="Do the work.", toolsets=("file",), change=None, **options):
    """One whole turn against a model that gives `replies` in order and then repeats the last one."""
    given = iter(replies)
    last = [None]

    def script(request):
        last[0] = next(given, last[0])
        return last[0](request) if callable(last[0]) else last[0]

    standins.script = script
    standins.requests.clear()
    waits.clear()
    agent = new_agent(toolsets, **options)
    if change:
        change(agent)
    result = agent.run_conversation(words)
    return agent, result


def new_agent(toolsets=("file",), **options):
    options.setdefault("base_url", "http://127.0.0.1:9/v1")
    options.setdefault("platform", "cli")
    return run_agent.AIAgent(api_key="k", provider="custom", model="main", quiet_mode=True,
                             enabled_toolsets=list(toolsets), **options)


def call(name, **arguments):
    return {"name": name, "arguments": json.dumps(arguments)}


def end(result):
    keys = ("turn_outcome", "turn_exit_reason", "completed", "failed", "interrupted", "failure_reason", "error")
    return {k: str(result[k])[:160] for k in keys if result.get(k) not in (None, "")}


def roles(messages):
    return [m["role"] + (" asking for " + ", ".join(c["function"]["name"] for c in m["tool_calls"])
                         if m.get("tool_calls") else "") for m in messages if m["role"] != "system"]


# ---- scenes: one turn -------------------------------------------------------------------------------------------------


def scene_turn():
    _, result = turn([{"text": "Hello."}])
    note("one-answer", "the model answered with words and no tool call", [f"model calls: {result['api_calls']}", end(result)],
         result["api_calls"] == 1 and result["turn_outcome"] == "complete")


def scene_tool():
    found = []
    target = WORK / "written.txt"

    def watched(agent):
        real = agent._execute_tool_calls

        def execute(*args, **kwargs):
            with sqlite3.connect(WORK / "home" / "state.db") as db:
                rows = db.execute("SELECT role, tool_calls IS NOT NULL FROM messages WHERE session_id=? ORDER BY id",
                                  (agent.session_id,)).fetchall()
            found.append((target.exists(), rows))
            return real(*args, **kwargs)
        agent._execute_tool_calls = execute

    with open_persistence(profile_scope(), eager=True) as store:
        _, result = turn([{"text": "I will write it.", "calls": [call("write_file", path=str(target), content="hi")]},
                          {"text": "Written."}], change=watched, persistence=store)
        note("tool-round", "the model asked for a file to be written; the database was read just before the tool ran",
             [f"model calls: {result['api_calls']}", f"file there when the tool was about to run: {found[0][0]}",
              f"rows already saved (role, has tool calls): {found[0][1]}", f"file there afterwards: {target.exists()}",
              f"what the second model call was sent: {roles(standins.requests[1]['messages'])}", end(result)],
             not found[0][0] and found[0][1][-1] == ("assistant", 1) and target.exists() and result["api_calls"] == 2)

        target.unlink()

        def unsaved(agent):
            real = agent._flush_messages_to_session_db
            agent._flush_messages_to_session_db = lambda messages, *a, **k: (
                False if messages[-1].get("tool_calls") else real(messages, *a, **k))
        _, result = turn([{"text": "I will write it.", "calls": [call("write_file", path=str(target), content="hi")]}],
                         change=unsaved, persistence=store)
        note("unsaved-request", "the same turn, with our change: saving the tool request fails",
             [f"file there afterwards: {target.exists()}", f"model calls: {result['api_calls']}", end(result)],
             not target.exists() and result["turn_exit_reason"] == "session_persistence_failed")


def scene_tool_fails():
    _, result = turn([{"calls": [call("read_file", path=str(WORK / "nowhere.txt"))]}, {"text": "It is not there."}])
    told = standins.requests[1]["messages"][-1]
    note("tool-error", "a tool failed: the file to read does not exist",
         [f"the next model call ends with a {told['role']} message: {cut(told['content'], end=240)}", end(result)],
         told["role"] == "tool" and "error" in told["content"] and result["turn_outcome"] == "complete")


def scene_many_tools():
    from agent.tool_dispatch_helpers import _plan_tool_batch_segments
    for name in ("a", "b"):
        (WORK / name).write_text(name)
    asked = [call("read_file", path=str(WORK / "a")), call("read_file", path=str(WORK / "b")),
             call("write_file", path=str(WORK / "a"), content="new"), call("read_file", path=str(WORK / "b")),
             call("terminal", command="true")]
    plan = _plan_tool_batch_segments([standins.Loose(id=str(i), function=standins.Loose(**c)) for i, c in enumerate(asked)])
    shown = [(kind, [json.loads(c.function.arguments).get("path", "")[-1:] and c.function.name + " "
                     + json.loads(c.function.arguments).get("path", "")[-1:] or c.function.name for c in calls])
             for kind, calls in plan]
    note("tool-plan", "Hermes's planner was given five tool calls: read a, read b, write a, read b, run a command",
         shown, [kind for kind, _ in plan] == ["parallel", "parallel", "sequential"])

    import tools.registry as registry
    entry = registry.registry._tools["read_file"] if hasattr(registry.registry, "_tools") else None
    spans, real = [], entry.handler

    def slow(*args, **kwargs):
        began = time.monotonic()
        time.sleep(0.5)
        answer = real(*args, **kwargs)
        spans.append((began, time.monotonic(), threading.current_thread().name))
        return answer
    entry.handler = slow
    try:
        _, result = turn([{"calls": [call("read_file", path=str(WORK / "b"), offset=n) for n in range(1, 11)]},
                          {"text": "Read."}])
    finally:
        entry.handler = real
    most = max(sum(b <= t < e for b, e, _ in spans) for t, _, _ in spans)
    sent = standins.requests[1]["messages"]
    ids = [c["id"] for m in sent if m.get("tool_calls") for c in m["tool_calls"]]
    back = [m["tool_call_id"] for m in sent if m["role"] == "tool"]
    note("tools-together", "the model asked for ten reads at once, each made to take half a second",
         [f"reads running at the same moment, at most: {most}", f"results came back in the order asked: {ids == back}"],
         most == 8 and ids == back and len(back) == 10)


# ---- scenes: the provider fails --------------------------------------------------------------------------------------


def scene_retries():
    down = failure(503, "overloaded")
    _, result = turn([down, down, {"text": "Here."}])
    note("retry", "the provider answered 503 twice and then worked",
         [f"requests sent: {len(standins.requests)}", f"asked for a stream: {[bool(r.get('stream')) for r in standins.requests]}",
          f"seconds waited between them: {waits}", end(result)],
         [bool(r.get("stream")) for r in standins.requests] == [True, False, True] and len(waits) == 1 and result["turn_outcome"] == "complete")

    _, result = turn([down])
    note("retries-run-out", "the provider answered 503 every time",
         [f"requests sent: {len(standins.requests)}",
          f"of these without a stream: {sum(not r.get('stream') for r in standins.requests)}",
          f"times waited: {len(waits)}", f"seconds waited: {waits}", end(result)],
         len(standins.requests) == 23 and len(waits) == 17 and result["turn_outcome"] == "unfinished")

    _, result = turn([failure(401, "bad key")])
    note("refused-key", "the provider refused the key (401)",
         [f"requests sent: {len(standins.requests)}", f"seconds waited: {waits}", end(result)],
         len(standins.requests) <= 2 and not waits and result["turn_outcome"] == "unfinished")


def scene_fallback():
    backup = {"provider": "custom", "model": "backup", "base_url": "http://127.0.0.1:8/v1", "api_key": "k"}

    def one_down(status):
        return lambda request: {"text": "From the backup."} if request["model"] == "backup" else failure(status, "no")
    for status in (429, 503, 401):
        _, result = turn([one_down(status)], fallback_model=backup)
        asked = [r["model"] for r in standins.requests]
        note(f"fallback-{status}", f"the first model answers {status} every time and a backup model is set up",
             [f"models asked, in order: {asked}", f"seconds waited: {waits}", end(result)],
             asked[-1] == "backup" and result["turn_outcome"] == "complete")


def scene_empty():
    for id, tokens, requests, what in (
            ("empty-answer", 0, 2, "and the provider's count says that it wrote nothing"),
            ("empty-uncounted", None, 2, "and the provider gives no count"),
            ("empty-but-counted", 10, 4, "although the provider's count says that it wrote something")):
        _, result = turn([{"text": "", "tokens": tokens}])
        note(id, f"the model answered with nothing, every time, {what}",
             [f"requests sent: {len(standins.requests)}", end(result), f"final words: {cut(result['final_response'], end=200)}"],
             result["turn_outcome"] == "complete" and result["failure_reason"] == "empty_response"
             and len(standins.requests) == requests)


# ---- scenes: limits and people ----------------------------------------------------------------------------------------


def scene_limit():
    def reply(request):
        return {"calls": [call("read_file", path=str(WORK / "a"), offset=len(standins.requests))]} \
            if len(standins.requests) < 4 else {"text": "I read some of it."}
    _, result = turn([reply], max_iterations=3)
    note("turn-limit", "the limit was set to three model calls and the model kept asking for tools",
         [f"requests sent: {len(standins.requests)}",
          f"the last one offered tools: {bool(standins.requests[-1].get('tools'))}",
          f"final words: {result['final_response']}", end(result)],
         result["turn_outcome"] == "budget_handoff")


def scene_repeats():
    def reply(request):
        return {"calls": [call("read_file", path=str(WORK / "nowhere.txt"))]} if len(standins.requests) < 12 \
            else {"text": "I give up."}
    _, result = turn([reply])
    told = [cut(m["content"]) for m in standins.requests[-1]["messages"] if m["role"] == "tool"]
    refused = [i for i, t in enumerate(told, 1) if '"executed": false' in t]
    note("same-call-again", "the model made the same failing call eleven times and then gave up",
         [f"requests sent: {len(standins.requests)}", f"calls that were not run: {refused}",
          f"what the model was told after the 2nd: {told[1][-230:]}", f"and after the 6th: {told[5][:300]}", end(result)],
         "count=2" in told[1] and "loop" not in told[0] and refused == [6, 7, 8, 9, 10, 11] and result["turn_outcome"] == "complete")

    _, result = turn([lambda request: {"calls": [call("read_file", path=str(WORK / f"nowhere {len(standins.requests)}"))]}],
                     platform="telegram")
    note("many-failures", "in a turn marked as coming from Telegram, the model made one failing call after another, each a different one",
         [f"requests sent: {len(standins.requests)}", end(result), f"final words: {cut(result['final_response'], end=200)}"],
         len(standins.requests) == 8 and result["turn_exit_reason"] == "guardrail_halt" and result["turn_outcome"] == "complete")


def scene_stop():
    def stopped(request):
        box[0].interrupt()
        time.sleep(1)
        return {"text": "Too late."}
    box = []
    _, result = turn([stopped], change=box.append)
    note("stop", "a person stopped the turn while the model was answering",
         [f"requests sent: {len(standins.requests)}", f"final words: {result['final_response'][:120]}", end(result)],
         len(standins.requests) == 1 and result["turn_outcome"] == "interrupted")

    box.clear()

    def corrected(request):
        if len(standins.requests) == 1:
            box[0].redirect("Use the other file.")
            time.sleep(1)
        return {"text": "Done with the other file."}
    _, result = turn([corrected], change=box.append)
    note("correct-mid-answer", "a person corrected the turn while the model was answering",
         [f"requests sent: {len(standins.requests)}",
          f"messages in the second: {roles(standins.requests[-1]['messages'])}",
          f"the last of them: {cut(standins.requests[-1]['messages'][-1]['content'])}",
          end(result)],
         len(standins.requests) == 2 and result["turn_outcome"] == "complete"
         and "Use the other file." in str(standins.requests[-1]["messages"][-1]["content"]))

    box.clear()

    from tools.registry import registry
    entry = registry.get_entry("read_file")
    real = entry.handler

    def noted(*args, **options):
        box[0].steer("Also say which file.")
        return real(*args, **options)
    entry.handler = noted
    (WORK / "a").write_text("a")
    try:
        _, result = turn([{"calls": [call("read_file", path=str(WORK / "a"))]}, {"text": "Done."}], change=box.append)
    finally:
        entry.handler = real
    sent = standins.requests[1]["messages"]
    note("steer", "a person added a note while a tool was at work",
         [f"requests sent: {len(standins.requests)}", f"messages in the second: {roles(sent)}", f"the tool's result: {cut(sent[-2]['content'])}",
          f"the last message: {cut(sent[-1]['content'])}"],
         "1|a" in str(sent[-2]["content"]) and sent[-1]["role"] == "user" and "Also say which file." in str(sent[-1]["content"]))


# ---- scenes: the queue ------------------------------------------------------------------------------------------------

ran = []


async def owner_of(home, answer, name="owner", sessions=("s", "t")):
    """Hermes's own queue owner over a store in `home`, with conversations named after a chat app. The
    inputs of these scenes lack the envelope of a real chat message. So after a crash Hermes treats them as it treats
    those of the desktop app, the terminal and the API. `answer` runs the turn."""
    from gateway.config import GatewayConfig, Platform
    from gateway.session import SessionSource, SessionStore
    from gateway.session_authority import LiveSession, initialize_session_authority
    from persistence.conversation.sessions import NewSession
    store = SessionStore(home / "sessions", GatewayConfig())
    store._db = open_persistence(profile_scope(home=home), eager=True)
    store._persistence_beside = lambda pinned: pinned

    async def handle(event):
        from gateway.session_results import execution_result
        result = await answer(event.text)
        execution_result.get()["result"] = result
        return result["final_response"]
    runner = SimpleNamespace(_session_db=store._db, session_store=store, _draining=False, _handle_message=handle,
                             _adapter_for_source=lambda source: None)
    owner = await initialize_session_authority(runner, profile_id="p", instance_id=name)
    for session in sessions:
        if store._db.sessions.get(session) is None:
            store._db.sessions.create(NewSession(session, "telegram"))
        owner.sessions[session] = LiveSession(SessionSource(platform=Platform.TELEGRAM, chat_id=session), session)
    return owner


def person(owner):
    from gateway.session_contract import SessionActor
    return SessionActor("someone", "p", frozenset({"session:create", "session:submit", "session:control", "session:read"}), "c")


async def send(owner, id, words, session="s"):
    from gateway.session_contract import SessionRef, Submission
    return await owner.submit(person(owner), Submission(id, SessionRef("p", session), {"text": words}, "queue"))


def rows(owner, session="s"):
    return [(r.request_id, str(r.status), r.outcome) for r in
            owner.persistence.admissions.list(session_id=session, pending_only=False)]


async def idle(owner):
    while any(live.task is not None and not live.task.done() for live in owner.sessions.values()):
        await asyncio.sleep(0.02)


def scene_queue():
    from persistence.core.errors import AuthorityRefusal

    async def go():
        home, gate, now, most = WORK / "queue", asyncio.Event(), set(), []

        async def answer(words):
            ran.append(words)
            now.add(words)
            most.append(set(now))
            if words in ("one", "elsewhere"):
                await gate.wait()
            now.discard(words)
            if words == "breaks":
                await asyncio.sleep(0.3)
                raise RuntimeError("a fault in the turn")
            return {"final_response": "ok", "completed": True, "messages": []}
        owner = await owner_of(home, answer)
        first = await send(owner, "1", "one")
        told = await send(owner, "2", "two")
        await send(owner, "3", "three")
        await send(owner, "4", "elsewhere", "t")
        await asyncio.sleep(0.5)
        before = rows(owner)
        other = owner.persistence.admissions.claim(epoch=owner.epoch, session_id="s")
        gate.set()
        await idle(owner)
        note("one-at-a-time", "three inputs were sent to one conversation and one to another, and the first turn was held open",
             [f"what the sender of the second got back: {told.status}, {told.outcome}",
              f"what the store gave out when asked for one more turn of the first: {other}",
              f"turns running at the same moment: {sorted(most[1])}", f"rows of the first meanwhile: {before}",
              f"turns run, in order: {ran}", f"rows afterwards: {rows(owner)}"],
             str(told.status) == "queued" and other is None and most[1] == {"one", "elsewhere"} and [r[1] for r in before] == ["started", "queued", "queued"]
             and ran == ["one", "elsewhere", "two", "three"])

        again, conflict = await send(owner, "1", "one"), None
        try:
            await send(owner, "1", "something else")
        except AuthorityRefusal as refusal:
            conflict = refusal.reason
        note("sent-twice", "the same input was sent again with its old id, and then other words under that id",
             [f"answer to the same words: {again.status}, {again.outcome}", f"it names the old row: {again.admission_id == first.admission_id}", f"answer to other words: {conflict}",
              f"turns run in all: {len(ran)}"], again.admission_id == first.admission_id and conflict == "admission_conflict" and len(ran) == 4)

        del ran[:]
        await send(owner, "5", "breaks")
        await send(owner, "6", "after")
        await idle(owner)
        note("turn-breaks", "a turn raised an error while another input waited behind it",
             [rows(owner)[-2:], f"turns run: {ran}"],
             [r[1:] for r in rows(owner)[-2:]] == [("terminal", "failed"), ("terminal", "completed")] and ran == ["breaks", "after"])

        gate.clear()
        del ran[:]
        await send(owner, "7", "one")
        await asyncio.sleep(0.2)
        late = await send(owner, "8", "not needed")
        await owner.cancel_queued(person(owner), _ref(), late.admission_id)
        refused, taken = None, 0
        try:
            for n in range(40):
                await send(owner, f"more {n}", f"more {n}")
                taken += 1
        except AuthorityRefusal as refusal:
            refused = refusal.reason
        gate.set()
        await idle(owner)
        cancelled = [r for r in rows(owner) if r[0] == "8"]
        saved = sum(r[0].startswith("more") for r in rows(owner))
        note("cancel-and-full", "while a turn ran, one waiting input was withdrawn and then forty more were sent",
             [f"the withdrawn one: {cancelled[0]}", f"inputs taken before a refusal: {taken}", f"refusal: {refused}", f"rows of these in the database: {saved}",
              f"the withdrawn one ran: {'not needed' in str(ran)}"],
             cancelled[0][1:] == ("terminal", "cancelled") and taken == saved == 32 and refused == "queue_full"
             and "not needed" not in str(ran))
    asyncio.run(go())


def _ref(session="s"):
    from gateway.session_contract import SessionRef
    return SessionRef("p", session)


async def _doomed(home):
    """In a process of its own: a real turn whose tool has run and whose next model call never ends."""
    def reply(request):
        if len(standins.requests) > 1:
            (home / "ready").write_text("")
            time.sleep(600)
        return {"calls": [call("write_file", path=str(home / "done-once"), content="x")]}
    standins.script = reply

    async def answer(words):
        return await asyncio.to_thread(new_agent(persistence=open_persistence(profile_scope(home=home)),
                                                 session_id="s").run_conversation, words)
    owner = await owner_of(home, answer, "first")
    await send(owner, "1", "write the file")
    await asyncio.sleep(0.3)
    await send(owner, "2", "and then this")
    await asyncio.sleep(600)


def scene_killed():
    home = WORK / "killed"
    home.mkdir()
    child = subprocess.Popen([sys.executable, __file__, str(SOURCE), str(WORK), "--doomed"], stdout=subprocess.DEVNULL,
                             stderr=subprocess.DEVNULL)
    until = time.time() + 60
    while not (home / "ready").exists() and time.time() < until:
        time.sleep(0.1)
    time.sleep(1)
    child.send_signal(signal.SIGKILL)
    child.wait()
    with sqlite3.connect(home / "state.db") as db:
        kept = db.execute("SELECT role, tool_calls IS NOT NULL FROM messages WHERE session_id='s' ORDER BY id").fetchall()

    async def go():
        calls = []

        async def answer(words):
            calls.append(words)
            return {"final_response": "ok", "completed": True, "messages": []}
        with sqlite3.connect(home / "state.db") as db:
            before = db.execute("SELECT request_id, status FROM session_admissions ORDER BY seq").fetchall()
        owner = await owner_of(home, answer, "second")
        after = rows(owner)
        owner._schedule(_ref())
        await idle(owner)
        paused = list(calls)
        lost = next(r for r in owner.persistence.admissions.list(session_id="s") if r.status == "unknown")
        from gateway.session_controls import AuthorityConnection
        viewer = AuthorityConnection(owner, SimpleNamespace(write=lambda frame: True), {"user_id": "someone"})
        await viewer.dispatch({"id": 1, "method": "session.resume", "params": {"session_id": "s"}})
        answer_to = await viewer.dispatch({"id": 2, "method": "prompt.resolve_unknown", "params": {
            "session_id": "s", "admission_id": lost.admission_id, "execution_generation": lost.generation}})
        await idle(owner)
        note("killed", "the process was killed in the middle of a turn whose tool had already run, and a new one took over; "
             "the inputs had no mark of a chat app, so Hermes treated them like those of a client or the API",
             [f"the tool's file is there: {(home / 'done-once').exists()}", f"messages saved (role, has tool calls): {kept}",
              f"rows at the kill: {before}", f"rows after the new owner started: {after}",
              f"turns run after the queue was woken: {paused}"],
             kept[-1][0] == "tool" and [r[1] for r in after] == ["unknown", "queued"] and paused == [])
        note("discarded", "a person then let go of the lost turn",
             [f"answer: {answer_to.get('result', answer_to)}"[:300], f"rows: {rows(owner)}", f"turns run: {calls}"],
             calls == ["and then this"] and rows(owner)[0][1:] == ("terminal", "interrupted"))
    asyncio.run(go())


# ---- scenes: helpers ---------------------------------------------------------------------------------------------------


def scene_helpers():
    from tools.process_registry import process_registry
    spans, jobs = [], ("one", "two", "three")

    def reply(request):
        asked = str(request["messages"][-1]["content"])
        if asked.startswith("HELPER"):
            began = time.monotonic()
            time.sleep(1 if asked == "HELPER two" else 2)
            spans.append((began, time.monotonic()))
            return failure(401, "bad key") if asked == "HELPER two" else {"text": "helper's answer"}
        if any(m["role"] == "tool" for m in request["messages"]):
            return {"text": "My turn is over."}
        return {"calls": [call("delegate_task", tasks=[{"goal": f"HELPER {n}"} for n in jobs])]}

    def short(results):
        return [{k: str(r.get(k))[:60] for k in ("task_index", "status", "summary", "error") if r.get(k) is not None} for r in results]

    def handed_back():
        return json.loads(next(m["content"] for r in standins.requests for m in r["messages"] if m["role"] == "tool"))

    _, result = turn([reply], toolsets=("file", "delegation"))
    over, answer = time.monotonic(), handed_back()
    first, early = process_registry.completion_queue.get(timeout=20), time.monotonic()
    event = process_registry.completion_queue.get(timeout=20)
    ends = sorted(e for _, e in spans)
    beside, alone = over < ends[0], early < ends[1]
    together = max(sum(b <= t < e for b, e in spans) for t, _ in spans)
    note("helpers-behind", "the model handed three jobs to helpers, and the second one's model call was refused",
         [f"what the tool answered at once: {answer['status']}, {answer['mode']}", f"note to the model: {answer['note'][:260]}",
          f"the turn was over before the helpers were: {beside}", f"helpers running at the same moment: {together}",
          f"what came first: {short(first['results'])}", f"the others still ran then: {alone}",
          "what came at the end, as one event:", *short(event["results"]), end(result)],
         [r["status"] for r in first["results"]] == ["failed"] and answer["status"] == "dispatched" and beside and alone and together == 3
         and [r["status"] for r in event["results"]] == ["completed", "failed", "completed"])

    jobs = range(11)
    turn([reply], toolsets=("file", "delegation"))
    note("helpers-too-many", "the model handed eleven jobs to helpers in one call",
         [f"what the tool answered: {cut(handed_back(), end=300)}", f"requests by helpers: {len(spans) - 3}"],
         "Too many tasks" in str(handed_back()) and len(spans) == 3)

    asked = [11]  # calls in the next answer

    def one_each(request):
        if str(request["messages"][-1]["content"]).startswith("HELPER"):
            time.sleep(3)
            return {"text": "helper's answer"}
        if not asked:
            return {"text": "My turn is over."}
        rounds = len(asked), asked.pop()
        return {"calls": [call("delegate_task", tasks=[{"goal": f"HELPER {rounds} {n}"}]) for n in range(rounds[1])]}

    def handed_out():
        messages = max((r["messages"] for r in standins.requests), key=len)
        return [json.loads(m["content"]) for m in messages if m["role"] == "tool"], roles(messages)
    turn([one_each], toolsets=("file", "delegation"))
    answers, told = handed_out()
    note("helpers-dropped", "the model made eleven such calls in one answer, with one job each",
         [f"answers to these calls: {len(answers)}, all of them: {sorted({a['status'] for a in answers})}",
          f"calls in the conversation that the model got back: {told[1].count('delegate_task')}"],
         len(answers) == 10 and told[1].count("delegate_task") == 10)
    while process_registry.completion_queue.get(timeout=20) and len(standins.requests) < 12:
        pass
    time.sleep(1)

    asked[:] = [1, 10]
    turn([one_each], toolsets=("file", "delegation"))
    answers, _ = handed_out()
    behind = [a.get("status") == "dispatched" for a in answers]
    note("helpers-full", "the model made ten such calls, and then one more while they were at work",
         [f"sent to the background: {sum(behind)}", f"run inside the turn: {short(answers[-1].get('results', []))}",
          f"note on that one: {cut(answers[-1].get('note'), end=120)}"],
         behind == [True] * 10 + [False] and "at capacity" in str(answers[-1].get("note")))

    jobs = ("one", "two")
    os.environ["HERMES_SINGLE_QUERY_SESSION"] = "1"
    try:
        _, result = turn([reply], toolsets=("file", "delegation"))
    finally:
        del os.environ["HERMES_SINGLE_QUERY_SESSION"]
    answer = handed_back()
    note("helpers-joined", "two such jobs, in a run that answers one question and ends",
         [*short(answer.get("results", [])), f"note to the model: {str(answer.get('note'))[:160]}", end(result)],
         [r["status"] for r in answer.get("results", [])] == ["completed", "failed"]
         and result["turn_outcome"] == "complete")


if __name__ == "__main__":
    only = sys.argv[3:]
    if only == ["--doomed"]:
        asyncio.run(_doomed(WORK / "killed"))
    for name, scene in list(globals().items()):
        if name.startswith("scene_") and (not only or name[6:] in only):
            scene()
    claims = json.loads((HERE.parent / "claims.json").read_text())
    for one in seen:
        one["evidence"] = [cut(line) for line in one["evidence"]]
        one["claims"] = [c["id"] for c in claims for s in c["sources"] if s.get("observation") == one["id"]]
    pin = json.loads((HERE.parent / "pin.json").read_text())
    json.dump({"schema": "study.run/1", pin["system"]: pin["sha"], "settings": [
        f"Python {sys.version.split()[0]}, Linux, run on {time.strftime('%Y-%m-%d')}",
        "Hermes's own source, its SQLite store and its tools, unchanged, with a new empty home and no settings file",
        "the model is a script: no provider was called and nothing was paid",
        "standins.py replaces openai, httpx and other packages that this machine lacks",
        "waits between retries were skipped by moving the clocks that Hermes uses for them; the seconds are those it asked for",
        "no chat app, no desktop app and no gateway server was running: the queue scenes call the queue's owner directly, "
        "with a small function in place of each turn, except for the one that is killed",
    ], "observations": seen}, out, indent=1, ensure_ascii=False)
    print(file=out)
    out.flush()
    os._exit(0)
