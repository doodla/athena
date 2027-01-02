"""Weighs what Hermes sends to its models: how big each request is, who sends it, and how much of it was sent before.

    python3 studies/hermes-model-use/runs/scenes.py <hermes source> <empty directory> > out.json

Real: Hermes's source, unchanged, in a home made as its installer makes one. Stood in for: the model, which answers from a
script, the provider's count of tokens and its cache (`Provider` below), and the packages in `standins.py` of the study of
work handling. Each scene runs in a process and a home of its own. Name some after the directory to run only those. The
scene `idle` waits for real and takes about eighteen minutes.
"""

import importlib.util
import json
import os
import shutil
import sqlite3
import subprocess
import sys
import threading
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
_place = HERE.parents[1] / "hermes-protocols" / "runs" / "scenes.py"
_spec = importlib.util.spec_from_file_location("protocol_scenes", _place)
lab = importlib.util.module_from_spec(_spec)  # the helpers of the study of agreements; its scenes are not run here
_spec.loader.exec_module(lab)
SOURCE, WORK, ONLY, ALONE, HOME = lab.SOURCE, lab.WORK, lab.ONLY, lab.ALONE, lab.HOME
call, words, note, until = lab.call, lab.words, lab.note, lab.until

MODEL = "anthropic/claude-sonnet-4.6"
URL = "https://openrouter.ai/api/v1"
PRICE = {"input": 3.00, "output": 15.00, "cache_read": 0.30, "cache_write": 3.75}  # dollars for a million, from Hermes's own list


# ---- the stand-in for the provider --------------------------------------------------------------------------------------------


def pieces(request):
    """The request as the list of texts that a provider reads, in its order, each with whether a cache mark follows it."""
    yield json.dumps(request.get("tools") or [], ensure_ascii=False), False
    for m in request["messages"]:
        head = {k: v for k, v in m.items() if k not in ("content", "cache_control")}
        blocks = m.get("content")
        blocks = [{"type": "text", "text": blocks}] if isinstance(blocks, str) else list(blocks or [])
        yield json.dumps(head, ensure_ascii=False), bool(m.get("cache_control")) and not blocks
        for n, b in enumerate(blocks):
            yield b["text"] if b.get("type") == "text" else json.dumps({k: v for k, v in b.items() if k != "cache_control"}), bool(b.get("cache_control") or (m.get("cache_control") and n == len(blocks) - 1))


class Provider:
    """Counts a token for every four characters, which is Hermes's own rule, and remembers what was marked for its cache.
    It never forgets, so a cache that ends with time is not in these numbers. With `slow` it takes that many seconds to
    answer, and as with a real provider nobody can read a request from the cache before its answer has begun."""
    slow = 0

    def __init__(self):
        self.kept, self.bills, self.lock = set(), [], threading.Lock()

    def read(self, request):
        text, marks = "", []
        for piece, marked in pieces(request):
            text += piece
            if marked:
                marks.append(len(text))
        model = request["model"]
        with self.lock:
            hit = max((at for at in range_of(self.kept, model) if at[0] <= len(text) and hash(text[:at[0]]) == at[1]), default=(0, 0))[0]
        time.sleep(self.slow)
        with self.lock:
            self.kept |= {(model, at, hash(text[:at])) for at in marks}
        last = max(marks, default=0)
        bill = {"chars": len(text), "read": hit // 4, "written": max(0, last - hit) // 4, "plain": (len(text) - max(last, hit)) // 4}
        request["bill"] = bill
        return bill


def range_of(kept, model):
    return [(at, h) for m, at, h in kept if m == model]


provider = Provider()


def prepare():
    """A home as the installer leaves it: its settings file with the model filled in, its skills, and a key."""
    lab.prepare()
    settings()
    os.environ["OPENROUTER_API_KEY"] = "k"
    import standins
    from tools import code_kernel
    from tools.skills_sync import sync_skills
    sync_skills(quiet=True)
    from agent import model_metadata
    entry = {"context_length": 1_000_000, "max_completion_tokens": 64_000, "name": MODEL, "pricing": {
        "prompt": str(PRICE["input"] / 1e6), "completion": str(PRICE["output"] / 1e6),
        "input_cache_read": str(PRICE["cache_read"] / 1e6), "input_cache_write": str(PRICE["cache_write"] / 1e6)}}
    model_metadata._save_model_metadata_disk_cache({MODEL: entry})  # what Hermes would have fetched from OpenRouter
    create = standins._Completions.create

    def counted(self, **request):
        """The same answer, with the counts that OpenRouter gives: all read, of it from the cache, of it into the cache."""
        answer = create(self, **request)
        kept = next(r for r in reversed(standins.requests) if r["messages"] is request["messages"])
        bill = provider.read(kept)
        usage = (answer if hasattr(answer, "usage") else answer[-1]).usage
        usage.prompt_tokens = bill["read"] + bill["written"] + bill["plain"]
        usage.total_tokens = usage.prompt_tokens + usage.completion_tokens
        usage.prompt_tokens_details = standins.Loose(cached_tokens=bill["read"], cache_write_tokens=bill["written"])
        return answer
    standins._Completions.create = counted

    def over_loopback(kernel):
        """Hermes's own way for Windows: this machine lets no program open the kind of socket that it uses elsewhere."""
        import socket
        kernel.sock_path, kernel.server_sock = None, socket.create_server(("127.0.0.1", 0))
        return "tcp://%s:%s" % kernel.server_sock.getsockname()[:2]
    code_kernel._bind_rpc_socket = over_loopback


def settings(more="", window=None):
    """The installer's settings file, with the model filled in, and what a scene adds."""
    text = (SOURCE / "cli-config.yaml.example").read_text()
    limit = f"\n  context_length: {window}" if window else ""
    assert text.count('\n  default: ""\n') == 1
    (HOME / "config.yaml").write_text(text.replace('\n  default: ""\n', f'\n  default: "{MODEL}"\n  provider: openrouter{limit}\n') + "\n" + more)


def toolsets(platform):
    """The tools that this place gets, chosen by Hermes."""
    if platform == "desktop":
        from tui_gateway.server import _load_enabled_toolsets
        return list(_load_enabled_toolsets(platform) or [])
    from hermes_cli.config import load_config
    from tools.toolsets import _get_platform_tools
    return sorted(_get_platform_tools(load_config(), platform))


def new_agent(platform="cli", session=None, **more):
    import run_agent
    from persistence_assembly import open_persistence, profile_scope
    return run_agent.AIAgent(api_key="k", provider="openrouter", model=MODEL, base_url=URL, quiet_mode=True, platform=platform,
                             enabled_toolsets=toolsets(platform), session_id=session or f"s-{platform}-{time.time_ns()}",
                             persistence=open_persistence(profile_scope(), eager=True), **more)


def script(*replies, helper=None, review="Nothing to save.", aside=None):
    """The main conversation gives these replies in order, then says Done. `helper` and `review` answer for those two;
    any other request has no tools, and `aside` answers it."""
    import standins
    replies = list(replies)

    def reply(request):
        kind = who(request)
        request["who"] = kind
        if kind == "helper":
            now = helper(request)
        elif kind == "review":
            now = review
        elif kind == "guess":
            now = "and the other one?"
        elif kind not in ("main", "job"):
            now = (aside or {}).get(kind, "## Goal\nA summary." if kind == "summary" else "no" if kind == "question" else "approve" if kind == "approval" else "A title")
        else:
            now = replies.pop(0) if replies else "Done."
        return {"calls": now} if isinstance(now, list) else now if isinstance(now, dict) else {"text": now}
    standins.script = reply
    standins.requests.clear()
    provider.kept.clear()
    return standins.requests


def who(request):
    """Which of Hermes's conversations or side calls sent this, read from what it says."""
    told = json.dumps(request["messages"], default=str)
    if request.get("tools"):
        return "helper" if lab.helper_of(request) else "review" if "Review the conversation above" in told else "guess" if "Predict the next message the user will type" in told else "main"
    for kind, sign in (("title", "title"), ("question", "Below are the messages a user sent to an assistant"), ("approval", "security reviewer"), ("summary", "## Goal")):
        if sign in told[:60000]:
            return kind
    return "other"


def weigh(request):
    """How many characters of a request are tools, instructions and conversation."""
    system = [m for m in request["messages"] if m["role"] == "system"]
    rest = [m for m in request["messages"] if m["role"] != "system"]
    return {"tools": len(json.dumps(request.get("tools") or [], ensure_ascii=False)), "instructions": sum(len(words(m["content"])) for m in system),
            "conversation": sum(len(words(m.get("content"))) + len(json.dumps(m["tool_calls"], ensure_ascii=False) if m.get("tool_calls") else "") for m in rest)}


def bill(requests):
    """What a list of requests comes to, in tokens of the stand-in provider, and its price without the answers."""
    total = {k: sum(r["bill"][k] for r in requests) for k in ("read", "written", "plain")}
    total["sent"] = sum(total.values())
    total["new"] = total["written"] + total["plain"]
    total["dollars"] = round((total["read"] * PRICE["cache_read"] + total["written"] * PRICE["cache_write"] + total["plain"] * PRICE["input"]) / 1e6, 4)
    return total


def say_bill(name, requests):
    b = bill(requests)
    return f"{name}: requests {len(requests)}, tokens sent {b['sent']}, of these read from the cache {b['read']}, new {b['new']}; price of what was sent ${b['dollars']:.4f}"


def sides():
    return [t for t in threading.enumerate() if any(s in t.name for s in ("title", "bg-review"))]


def settle():
    until(lambda: not sides(), 60)
    time.sleep(0.3)


# ---- what one request holds ------------------------------------------------------------------------------------------------------------


def first(platform, requests, kinds=("main", "job")):
    return next(r for r in requests if r["who"] in kinds)


def scene_places():
    """The first request of each place where a person meets Hermes."""
    plain, code = WORK / "plain", WORK / "code"
    plain.mkdir(), code.mkdir()
    (code / "pyproject.toml").write_text("[project]\nname = 'demo'\n")
    (code / "AGENTS.md").write_text("# Rules\n" + "Keep every function short and test it.\n" * 100)
    lines, got = [], {}
    for name, platform, place in (("terminal", "cli", plain), ("terminal, in a folder of code with an AGENTS.md of 3,908 characters", "cli", code), ("desktop app", "desktop", plain), ("Telegram", "telegram", plain)):
        os.chdir(place)
        os.environ["TERMINAL_CWD"] = str(place)
        requests = script("Hello.")
        new_agent(platform).run_conversation("Hello.")
        settle()
        request = first(platform, requests)
        w = got[name] = weigh(request)
        lines.append(f"{name}: tools {w['tools']} characters in {len(request['tools'])} tools, instructions {w['instructions']}, conversation {w['conversation']}")
    os.chdir(plain)
    requests = script("Nothing new.")
    lab.script = lambda *_: requests
    lab.run_job("Nothing new.")
    request = first("cron", requests)
    w = got["job"] = weigh(request)
    lines.append(f"scheduled job: tools {w['tools']} characters in {len(request['tools'])} tools, instructions {w['instructions']}, conversation {w['conversation']}")
    note("places", "a first message, Hello., was sent from each place, a scheduled job ran, and the first request of each was weighed", lines,
         all(w["tools"] > w["instructions"] > w["conversation"] for n, w in got.items() if n != "job"))


def scene_parts():
    """Of what the fixed part of a request in the terminal is made."""
    from agent.system_prompt import build_system_prompt_parts
    requests = script("Hello.")
    agent = new_agent()
    agent.run_conversation("Hello.")
    settle()
    request = first("cli", requests)
    sizes = sorted(((len(json.dumps(t, ensure_ascii=False)), t["function"]["name"]) for t in request["tools"]), reverse=True)
    parts = {k: len(v) for k, v in build_system_prompt_parts(agent).items()}
    prompt = words(request["messages"][0]["content"])
    a, b = prompt.index("<available_skills>"), prompt.index("</available_skills>")
    index = prompt[a:b]
    note("parts", "the same first request from the terminal was taken apart",
         ["tools, by size: " + ", ".join(f"{n} {s}" for s, n in sizes), f"instructions, by part: {parts}",
          f"list of skills: {len(index)} characters for {index.count(chr(10) + '    - ') + index.count(chr(10) + '  - ')} skills; the skills themselves on disk: {sum(len(p.read_text()) for p in (HOME / 'skills').rglob('SKILL.md'))} characters in {len(list((HOME / 'skills').rglob('SKILL.md')))} files"],
         len(index) < 5000)
    (HOME / "memories").mkdir(exist_ok=True)
    (HOME / "memories" / "MEMORY.md").write_text("m" * 2200)
    (HOME / "memories" / "USER.md").write_text("u" * 1375)
    requests = script("Hello.")
    new_agent().run_conversation("Hello.")
    settle()
    full = len(words(first("cli", requests)["messages"][0]["content"]))
    note("memory-full", "both memory files were filled to their limits, and a new chat was opened", [f"instructions before: {len(prompt)} characters, with both files full: {full}"], 3575 <= full - len(prompt) < 4300)


def scene_hidden_tools():
    """What it saves to keep the rare tools out of the request."""
    lines, got = [], {}
    for name, more in (("as installed", ""), ("with the hiding switched off", "tools:\n  tool_search:\n    enabled: 'off'\n")):
        settings(more)
        requests = script("Hello.")
        new_agent().run_conversation("Hello.")
        settle()
        request = first("cli", requests)
        got[name] = weigh(request)["tools"]
        lines.append(f"{name}: {got[name]} characters, tools: {', '.join(sorted(t['function']['name'] for t in request['tools']))}")
    note("hidden-tools", "the tools of a first request were weighed as installed, and again with tools.tool_search.enabled off", lines, got["as installed"] < got["with the hiding switched off"])


# ---- what a task costs --------------------------------------------------------------------------------------------------------------------


def scene_steps():
    """The same nine small files, read one after another and read together."""
    for n in range(9):
        (WORK / f"{n}.txt").write_text(f"file {n}\n" + "A line of text that stands for work.\n" * 54)
    reads = [call("read_file", path=str(WORK / f"{n}.txt")) for n in range(9)]
    requests = script(*[[r] for r in reads], "Done.")
    new_agent().run_conversation("Read the nine files.")
    settle()
    apart = [r for r in requests if r["who"] == "main"]
    requests = script(reads, "Done.")
    new_agent().run_conversation("Read the nine files.")
    settle()
    together = [r for r in requests if r["who"] == "main"]
    w = {k: sum(weigh(r)[k] for r in apart) for k in ("tools", "instructions", "conversation")}
    share = {k: round(100 * v / sum(w.values())) for k, v in w.items()}
    b = bill(apart)
    note("steps", "the model read nine files of about 2,000 characters one after another, a request for each, and then answered",
         [f"request {n + 1}: {r['bill']['chars']} characters, from the cache {r['bill']['read']} tokens, new {r['bill']['written'] + r['bill']['plain']}" for n, r in enumerate(apart)]
         + [say_bill("in all", apart), f"share of all characters sent: {share} percent", f"sent before, of all tokens: {100 * b['read'] // b['sent']} percent"],
         len(apart) == 10 and b["read"] > 0.8 * b["sent"])
    note("steps-together", "the same nine files were asked for in one answer of the model", [say_bill("one after another", apart), say_bill("together", together)], len(together) == 2 and bill(together)["sent"] < bill(apart)["sent"] / 3)
    marks = [[n for n, m in enumerate(r["messages"]) if "cache_control" in json.dumps(m)] for r in apart]
    sorts = {json.dumps(b.get("cache_control")) for r in apart for m in r["messages"] for b in (m["content"] if isinstance(m["content"], list) else [m]) if b.get("cache_control")}
    note("marks", "the cache marks in the requests of that task were looked up", [f"request {n + 1}, {len(r['messages'])} messages: marks on messages {at}, in all {json.dumps(r['messages']).count('cache_control')}" for n, (r, at) in enumerate(zip(apart, marks)) if n in (0, 1, 9)] + [f"forms of the mark: {sorted(sorts)}"],
         all(json.dumps(r["messages"]).count("cache_control") <= 4 for r in apart))


def scene_hand_over():
    """Six files of 30,000 characters: read alone, read by a helper, read by a program."""
    for n in range(6):
        (WORK / f"{n}.log").write_text((f"{n} an ordinary line of a log file\n" * 1000)[:30000])
    reads = [call("read_file", path=str(WORK / f"{n}.log"), limit=2000) for n in range(6)]
    goal = "Read the six files 0.log to 5.log in this folder and say which of them holds an error."
    got = {}

    def helper(request):
        done = sum(m["role"] == "tool" for m in request["messages"])
        return [reads[done]] if done < 6 else "None of them holds an error."
    program = "from hermes_tools import read_file\nfor n in range(6):\n    t = str(read_file(%r %% n, limit=2000))\n    print(n, len(t), 'error' in t)" % str(WORK / "%d.log")
    from agent.completion_notices.rendering import format_process_notification
    from tools.process_registry import process_registry
    for name, steps in (("read by the main agent", [[r] for r in reads]), ("read by a helper", [[call("delegate_task", tasks=[{"goal": goal}])]]), ("read by a program", [[call("execute_code", code=program)]])):
        requests = script(*steps, "None of them.", helper=helper)
        agent = new_agent()
        result = agent.run_conversation(goal)
        if "helper" in name:  # it works in the background, and its report starts a new turn, in Hermes's own words
            report = format_process_notification(process_registry.completion_queue.get(timeout=60))
            result = agent.run_conversation(report, conversation_history=result["messages"])
        settle()
        before = list(requests)
        kept_cache = set(provider.kept)
        kept = len(json.dumps(result["messages"], ensure_ascii=False))
        script(*[[call("terminal", command=f"echo step {n}")] for n in range(10)], "Done.")
        provider.kept |= kept_cache
        agent.run_conversation("Now ten small steps.", conversation_history=result["messages"])
        settle()
        later = [r for r in requests if r["who"] == "main"]
        main, mine = [r for r in before if r["who"] == "main"], [r for r in before if r["who"] == "helper"]
        got[name] = {"all": bill(before), "left": kept, "first": next(iter(mine), None), "main": main, "mine": mine, "later": later, "told": lab.tool_results(result["messages"])[-1]}
    lines = []
    for name, g in got.items():
        lines.append(say_bill(name + ", all requests", g["main"] + g["mine"]))
        if g["mine"]:
            lines += [say_bill("  of these the main agent", g["main"]), say_bill("  of these the helper", g["mine"])]
        lines.append(f"  left in the main conversation: {g['left']} characters")
        lines.append(say_bill("  ten small steps in the same conversation afterwards", g["later"]))
    lines.append(f"result of the program: {lab.cut(got['read by a program']['told'], 300)}")
    a, h, p = (got[n] for n in got)
    note("hand-over", "six files of 30,000 characters were read one by one by the main agent, then by a helper, then by one program of the tool execute_code, and the answer was the same", lines,
         h["left"] < a["left"] / 10 and p["left"] < a["left"] / 10 and p["all"]["sent"] < a["all"]["sent"] and len(h["mine"]) == 7 and h["all"]["dollars"] > a["all"]["dollars"] and bill(h["later"])["dollars"] < bill(a["later"])["dollars"] / 4 and '"status": "success"' in p["told"])
    w, m = weigh(h["first"]), weigh(h["main"][0])
    told = h["first"]["messages"]
    note("helper-first", "the first request of that helper was weighed beside the first of its main agent",
         [f"main agent: tools {m['tools']}, instructions {m['instructions']}, conversation {m['conversation']} characters", f"helper: tools {w['tools']}, instructions {w['instructions']}, conversation {w['conversation']} characters",
          f"its tools: {', '.join(sorted(t['function']['name'] for t in h['first']['tools']))}", f"read from the cache by its first request: {h['first']['bill']['read']} tokens", f"cache marks in it: {json.dumps(told).count('cache_control')}",
          f"its model: {h['first']['model']}", f"the list of skills is in its instructions: {'<available_skills>' in words(told[0]['content'])}"],
         h["first"]["bill"]["read"] == 0 and h["first"]["model"] == MODEL)


def scene_siblings():
    """Three helpers of one call: what each pays for its start, as installed and with the setting that lets the others wait for the first."""
    from tools.process_registry import process_registry
    provider.slow = 3
    for id, wait in (("siblings", 0), ("siblings-wait", 60)):
        text = (HOME / "config.yaml").read_text()
        assert text.count("\ndelegation:\n") == 1
        (HOME / "config.yaml").write_text(text.replace("\ndelegation:\n", f"\ndelegation:\n  prefix_stagger_seconds: {wait}\n") if wait else text)
        provider.kept.clear()
        requests = script([call("delegate_task", tasks=[{"goal": f"Count the lines of file {n}."} for n in range(3)])], "Done.", helper=lambda request: "Done.")
        new_agent(session=id).run_conversation("Count them.")
        process_registry.completion_queue.get(timeout=60)
        settle()
        mine = [r for r in requests if r["who"] == "helper"]
        same = len(set(words(r["messages"][0]["content"]) for r in mine))
        shared = sum(r["bill"]["read"] > 0 for r in mine)
        note(id, "the model started three helpers with one call" + (", and prefix_stagger_seconds was set to 60" if wait else "") + "; the stand-in took three seconds for each answer",
             [f"helpers that asked the model: {len(mine)}", f"different instructions among them: {same}", *(f"helper {n + 1}: from the cache {r['bill']['read']} tokens, new {r['bill']['written'] + r['bill']['plain']}" for n, r in enumerate(mine))],
             len(mine) == 3 and same == 1 and shared == (2 if wait else 0))


def scene_results():
    """How much of a big result reaches the conversation."""
    big = WORK / "big.txt"
    big.write_text("".join(f"{n:06d} a line of a big file\n" for n in range(20000)))
    requests = script([call("terminal", command=f"cat {big}")], [call("read_file", path=str(big))], [call("read_file", path=str(big), limit=2000)], [call("search_files", pattern="a line", path=str(WORK))],
                      [call("execute_code", code=f"print(open({str(big)!r}).read())")], "Done.")
    result = new_agent().run_conversation("Look at the big file.")
    settle()
    told = lab.tool_results(result["messages"])
    names = ("terminal: cat", "read_file", "read_file with limit 2000", "search_files", "execute_code: print all of it")
    note("big-results", f"a file of {big.stat().st_size} characters was read in five ways", [f"{n}: {len(t)} characters reached the model, which begin {lab.cut(t, 160)}" for n, t in zip(names, told)], [len(t) < 80000 for t in told] == [True] * 5 and big.stat().st_size > 500000)


# ---- calls beside the conversation ---------------------------------------------------------------------------------------------------------


def scene_beside():
    """A chat of eleven messages, in which every automatic side call has its chance."""
    command = f"rm -rf {WORK}/old"
    (WORK / "old").mkdir()
    from agent.aux_accounting import reset_accounting_context, set_accounting_context
    from approval import smart
    history = None
    requests = script(*["I did what you asked. " * 10] * 11)
    agent = new_agent(session="talk")
    for n in range(11):
        history = agent.run_conversation(f"Message {n}: please look after the printer in the hall, it is called Otto. " * 3, conversation_history=history)["messages"]
        settle()
    seen_all = list(requests)
    lines = [f"{n + 1}. {r['who']}: {r['model']}, {r['bill']['chars']} characters, from the cache {r['bill']['read']} tokens, new {r['bill']['written'] + r['bill']['plain']}, most it may write: {r.get('max_tokens') or r.get('max_completion_tokens')}, cache marks {json.dumps(r['messages']).count('cache_control')}" for n, r in enumerate(seen_all)]
    note("beside", "a person wrote eleven messages to one chat, each answered in words, and every request to a model was listed", lines,
         {r["model"] for r in seen_all} == {MODEL} and sorted(r["who"] for r in seen_all) == sorted(["title", "question", "review"] + ["main"] * 11)
         and all("cache_control" not in json.dumps(r["messages"]) for r in seen_all if r["who"] in ("title", "question"))
         and all(r["bill"]["read"] > 20 * r["bill"]["written"] for r in seen_all if r["who"] == "review"))
    import standins
    standins.requests.clear()
    token = set_accounting_context(agent._session_db, agent.session_id)
    verdict = smart._smart_approve(command, "delete in a folder")
    reset_accounting_context(token)
    r = standins.requests[-1]
    note("approval", "Hermes's own check of a risky command was asked about one", [f"verdict: {verdict}", f"model: {r['model']}, {r['bill']['chars']} characters, messages {len(r['messages'])}, tools {len(r.get('tools') or [])}, most it may write: {r.get('max_tokens')}", f"all it was told: {lab.cut(json.dumps(r['messages'], ensure_ascii=False), 1800)}"],
         r["model"] == MODEL and not r.get("tools") and "Otto" not in json.dumps(r["messages"]))
    books(agent, "books", "the books that Hermes keeps of that chat were read from its database",
          lambda rows, whole: {(r[1], r[3]) for r in rows if r[0] == "talk"} == {("", 11), ("title_generation", 1), ("background_review", 2)} and [w[3] for w in whole if w[0] == "talk"] == [11])


def scene_guess():
    """After each answer the gateway, which is not running here, would ask for a guess at the next message. The scene asks in its place."""
    from agent.prompt_suggestion import predict, take_capture
    requests = script(*["I did what you asked. " * 10] * 4)
    agent, history, guesses = new_agent(session="guess"), None, []
    for n in range(4):
        history = agent.run_conversation(f"Message {n}: please look after the printer in the hall. " * 3, conversation_history=history)["messages"]
        settle()
        kept = take_capture(agent)
        guesses.append(kept and kept.context.copy().run(predict, kept))
    settle()
    mine = [r for r in requests if r["who"] == "guess"]
    note("guess", "a person wrote four messages, and after each answer Hermes's own function for it was called, as the gateway does, to guess the next message",
         [f"the guesses: {guesses}", *(f"{n + 1}. {r['who']}: {r['model']}, {r['bill']['chars']} characters, from the cache {r['bill']['read']} tokens, new {r['bill']['written'] + r['bill']['plain']}" for n, r in enumerate(requests))],
         guesses[0] is None and all(guesses[1:]) and len(mine) == 3 and all(r["model"] == MODEL and r["bill"]["read"] > 20 * (r["bill"]["written"] + r["bill"]["plain"]) for r in mine))
    books(agent, "guess-books", "the books of that chat were read", lambda rows, whole: any(r[1] == "prompt_suggestion" and r[3] == 3 for r in rows))


def shown_usage(agent):
    """What a person sees who types /usage in the terminal."""
    import contextlib
    import io
    from datetime import datetime
    from types import SimpleNamespace

    from hermes_cli import cli_info_mixin
    mixin = next(c for c in vars(cli_info_mixin).values() if isinstance(c, type) and hasattr(c, "_show_usage"))
    screen = SimpleNamespace(agent=agent, session_start=datetime.now(), conversation_history=[], verbose=False, _print_usage_account_blocks=lambda: False)
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        mixin._show_usage(screen)
    return [" ".join(line.split()) for line in out.getvalue().splitlines() if ":" in line]


def books(agent, id, what, fits=None):
    agent._session_db.flush_token_counts() if hasattr(agent._session_db, "flush_token_counts") else time.sleep(2)
    db = next(HOME.rglob("state.db"))
    with sqlite3.connect(db) as c:
        rows = c.execute("select session_id, task, model, api_call_count, input_tokens, output_tokens, cache_read_tokens, cache_write_tokens, round(estimated_cost_usd,4), cost_status from session_model_usage").fetchall()
        whole = c.execute("select id, source, parent_session_id, api_call_count, input_tokens, output_tokens, cache_read_tokens, cache_write_tokens, round(estimated_cost_usd,4) from sessions").fetchall()
    lines = [f"session {r[0]}, task {r[1] or '(the conversation)'}: calls {r[3]}, plain {r[4]}, written {r[5]}, from the cache {r[6]}, into the cache {r[7]}, ${r[8]} {r[9]}" for r in rows]
    lines += [f"whole session {r[0]} ({r[1]}, started by {r[2]}): calls {r[3]}, plain {r[4]}, written {r[5]}, from the cache {r[6]}, into the cache {r[7]}, ${r[8]}" for r in whole]
    lines.append(f"what /usage counts for the open chat: calls {agent.session_api_calls}, all read {agent.session_prompt_tokens}, written {agent.session_completion_tokens}, cost ${agent.session_estimated_cost_usd:.4f}")
    lines.append("/usage shows: " + "; ".join(row for row in shown_usage(agent) if not row.startswith(("Session duration", "Messages"))))
    note(id, what, lines, bool(rows) if fits is None else fits(rows, whole))


def scene_helper_books():
    """Where the tokens of a helper are booked."""
    (WORK / "a.txt").write_text("alpha\n")
    os.environ["HERMES_SINGLE_QUERY_SESSION"] = "1"

    def helper(request):
        return "It says alpha." if request["messages"][-1]["role"] == "tool" else [call("read_file", path=str(WORK / "a.txt"))]
    script([call("delegate_task", tasks=[{"goal": "Read a.txt."}])], "Done.", helper=helper)
    agent = new_agent(session="parent")
    agent.run_conversation("Read it.")
    books(agent, "helper-books", "the model let a helper read a file, and the books were read",
          lambda rows, whole: len(whole) == 2 and agent.session_api_calls == 2 and abs(agent.session_estimated_cost_usd - sum(w[8] for w in whole)) < 0.001)


def long_chat(files):
    """A chat with a window of 100,000 tokens, in which the model reads big files one by one. Gives its requests without the title."""
    settings(window=100_000)
    for n in range(files):
        (WORK / f"{n}.log").write_text("".join(f"{n} {i} an ordinary line of a log file\n" for i in range(1100)))
    requests = script(*[[call("read_file", path=str(WORK / f"{n}.log"), limit=1100)] for n in range(files)], "Done.", aside={"summary": "## Goal\n" + "A summary of the work. " * 250})
    agent = new_agent()
    agent.run_conversation(f"Read the {files} logs.")
    until(lambda: any(r["who"] == "summary" for r in requests), 20)
    settle()
    asked = [r for r in requests if r["who"] != "title"]
    return agent, asked, [f"{r['who']}: {r['bill']['chars']} characters, from the cache {r['bill']['read']} tokens, new {r['bill']['written'] + r['bill']['plain']}, model {r['model']}" for r in asked]


def scene_shrink():
    """A long chat is made short: what that one call reads, and what is left."""
    agent, asked, lines = long_chat(9)
    main = [r["bill"] for r in asked if r["who"] == "main"]
    drop = next(n for n in range(1, len(main)) if main[n]["chars"] < main[n - 1]["chars"])
    summary = next(r["bill"] for r in asked if r["who"] == "summary")
    lines.append(f"the chat is made short at {agent.context_compressor.threshold_tokens} tokens; the first request after that was number {drop + 1} of the conversation")
    note("shrink", "with a window of 100,000 tokens, the model read nine files of about 40,000 characters one by one", lines,
         main[drop]["chars"] < 0.6 * main[drop - 1]["chars"] and summary["read"] == 0 and main[drop]["read"] * 4 < 45000 < main[drop]["written"] * 4)
    agent, asked, lines = long_chat(5)
    note("summary-unused", "another chat read only five of the files, and the person did not write again", lines,
         asked[-1]["who"] == "summary" and sum(r["who"] == "summary" for r in asked) == 1 and asked[-2]["bill"]["chars"] // 4 < agent.context_compressor.threshold_tokens)


def scene_idle():
    """A person goes away. This waits for real."""
    (WORK / "a.txt").write_text("alpha\n")
    requests = script([call("read_file", path=str(WORK / "a.txt"))], "It says alpha.", "Still here.")
    agent = new_agent(session="away")
    begun = time.time()
    history = agent.run_conversation("Read a.txt.")["messages"]
    settle()
    asked = len([r for r in requests if r["who"] == "main"])
    times = []
    while time.time() - begun < 1080:
        now = [r for r in requests if r["who"] == "main"]
        if len(now) > asked + len(times):
            times.append(round(time.time() - begun))
        time.sleep(1)
    now = [r for r in requests if r["who"] == "main"]
    extra = now[asked:]
    lines = [f"requests while the person was there: {asked}", f"requests in the 18 minutes after: {len(extra)}, at {times} seconds"]
    lines += [f"keep-alive {n + 1}: {r['bill']['chars']} characters, from the cache {r['bill']['read']} tokens, new {r['bill']['written'] + r['bill']['plain']}, most it may write: {r.get('max_tokens') or r.get('max_completion_tokens')}" for n, r in enumerate(extra)]
    lines.append(f"state of the keep-alives: {agent._prompt_cache_warmer.status}")
    agent.run_conversation("Are you there?", conversation_history=history)
    last = [r for r in requests if r["who"] == "main"][-1]
    forms = sorted({json.dumps(b["cache_control"]) for m in last["messages"] for b in (m["content"] if isinstance(m["content"], list) else [m]) if b.get("cache_control")})
    before = sorted({json.dumps(b["cache_control"]) for m in now[0]["messages"] for b in (m["content"] if isinstance(m["content"], list) else [m]) if b.get("cache_control")})
    lines.append(f"cache marks before the break: {before}, in the request after it: {forms}")
    note("idle", "a person asked one thing in the terminal, went away for 18 minutes and came back; the clock was not moved", lines, len(extra) == 3)
    books(agent, "idle-books", "the books of that chat were read", lambda rows, whole: any(r[1] == "cache_warm" for r in rows))


# ---- running them -----------------------------------------------------------------------------------------------------------------------------------


def one(name):
    place = WORK / name
    place.mkdir(parents=True)
    done = subprocess.run([sys.executable, __file__, str(SOURCE), str(place), "--one", name], capture_output=True, text=True, timeout=1500, stdin=subprocess.DEVNULL)
    (place / "log").write_text(done.stdout[-40000:] + done.stderr[-40000:])
    record = place / "seen.json"
    if not record.exists():
        print(f"BROKE {name}\n{done.stderr[-2500:]}", file=sys.stderr)
        return []
    found = json.loads(record.read_text())
    for o in found:
        print(f"{'ok ' if o['fits'] else 'NOT'} {o['id']}", *([] if o["fits"] else o["evidence"]), sep="\n      ", file=sys.stderr)
    return found


def main():
    names = [n[6:] for n in globals() if n.startswith("scene_") and (not ONLY or n[6:] in ONLY)]
    with ThreadPoolExecutor(4) as pool:
        found = [o for part in pool.map(one, names) for o in part]
    claims = json.loads((HERE.parent / "claims.json").read_text()) if (HERE.parent / "claims.json").exists() else []
    for o in found:
        o["claims"] = [c["id"] for c in claims for s in c["sources"] if s.get("observation") == o["id"]]
    json.dump({"schema": "study.run/1", "hermes-agent": "2973acab88a1580343b65a9811748f0c3e14840f", "settings": [
        f"Python {sys.version.split()[0]}, Linux, run on {time.strftime('%Y-%m-%d')}",
        "Hermes's own source, unchanged, with a new home for each scene, made as the installer makes one: its settings file with only the model filled in, and its skills; a scene that changes a setting says so",
        f"the model is named {MODEL} at OpenRouter and is a script: no provider was called",
        "the counts of tokens are not a provider's: a stand-in counts one token for four characters, which is Hermes's own rule, and finds in its cache whatever an earlier request of the scene had marked; it never forgets, so a cache that ends with time is not in these numbers",
        "prices are those of Hermes's own list for this model: $3.00 for a million tokens, $3.75 when written into the cache, $0.30 when read from it, $15.00 for what the model writes",
        "standins.py of the study of work handling replaces openai, httpx and other packages that this machine lacks; scenes.py of the study of agreements prepares Hermes",
        "this machine has no browser and no key for connections, so the tools for these are missing from the requests; the list that Hermes keeps in tests/fixtures/prompt_surface has them",
        "no chat app, desktop app or gateway server was running: an agent was built for each place, with the tools that Hermes chooses for it",
        "in the scene hand-over a helper's report was handed on by the scene in Hermes's own words; in helper-books HERMES_SINGLE_QUERY_SESSION was set, so that the main agent waits for its helper",
        "what /usage shows was printed by Hermes's own function for it, called with the agent and without a terminal around it; the part with the balance of the account, which asks OpenRouter, was switched off, and the lines on time and on the number of messages are left out, as they would be wrong here",
        "what the script answers was written beforehand: the report of a helper is one sentence, a summary has about 5,700 characters, a review finds nothing to save; the check of a command was called directly with a made-up reason",
        "for Telegram the text that the gateway adds about the chat is missing from the instructions; no agent was told how hard to think",
        "scripts of execute_code reached Hermes over the loopback network, as Hermes does on Windows, because this machine's sandbox forbids Unix sockets",
    ], "observations": found}, sys.stdout, indent=1, ensure_ascii=False)
    print()


if __name__ == "__main__":
    if ALONE:
        prepare()
        globals()["scene_" + ONLY[1]]()
        (WORK / "seen.json").write_text(json.dumps(lab.seen))
        os._exit(0)
    else:
        main()
