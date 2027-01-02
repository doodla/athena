"""Lets a real model do three small jobs in Hermes, and weighs what the jobs made Hermes send.

    python3 studies/hermes-model-use/runs/model.py <hermes source> <empty directory> play
    python3 studies/hermes-model-use/runs/model.py <hermes source> <the same directory> record > out.json

`play` runs each job in a process of its own. For each request it writes `<job>/seats/<seat>/<n>.request.txt` and waits for
`<n>.reply.json`. Who plays the model is told what to do by `player.md` of the study of agreements. Each helper gets a
seat, and so a player, of its own. `record` reads what was written down and makes the record.
"""

import json
import os
import subprocess
import sys
import tempfile
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = Path(sys.argv[2]).resolve()
NAME = "claude-sonnet-5-6"
RUNS = [f"{job}-{n}" for job in ("logs", "bugs", "rename") for n in (1, 2)]
BUGS = {
    "cart": "def total(items):\n    \"\"\"The price of all items, each with its count.\"\"\"\n    s = 0\n    for price, count in items:\n        s += price\n    return s\n",
    "dates": "def is_leap(year):\n    \"\"\"Whether the year has 366 days.\"\"\"\n    return year % 4 == 0 and year % 100 != 0\n",
    "pages": "def page(rows, number, size=10):\n    \"\"\"The rows of a page. The first page is number 1.\"\"\"\n    return rows[number * size:(number + 1) * size]\n",
    "names": "def initials(name):\n    \"\"\"'Ada King' gives 'AK'. Any number of spaces may stand between the names.\"\"\"\n    return ''.join(part[0] for part in name.split(' '))\n",
}


def prepare_work(work, job):
    """The folder of the job, and what the person asks."""
    if job == "logs":
        for n in range(8):
            (work / f"day{n}.log").write_text("".join(f"2027-01-0{n + 1} {i:05d} {'ERROR payment refused' if n in (2, 5) and i % 211 == 7 else 'INFO request served in 12 ms'}\n" for i in range(700)))
        return "On which days were payments refused, and how often on each? The logs are in this folder."
    if job == "bugs":
        filler = "\n\n" + "\n\n".join(f"def helper_{i}(x):\n    \"\"\"Adds {i} to x.\"\"\"\n    return x + {i}" for i in range(40)) + "\n"
        for name, code in BUGS.items():
            (work / f"{name}.py").write_text(code + filler)
        return "Each of the four modules in this folder has one bug. Tell me what it is in each. Do not change the files."
    for name in ("shop", "bill", "report"):
        (work / f"{name}.py").write_text(f"from prices import get_price\n\n\ndef {name}_total(names):\n    return sum(get_price(n) for n in names)\n")
    (work / "prices.py").write_text("PRICES = {'tea': 3, 'cup': 8}\n\n\ndef get_price(name):\n    return PRICES[name]\n")
    (work / "test_all.py").write_text("import unittest\n\nfrom bill import bill_total\nfrom prices import get_price\n\n\nclass T(unittest.TestCase):\n    def test_all(self):\n        self.assertEqual(get_price('tea'), 3)\n        self.assertEqual(bill_total(['tea', 'cup']), 11)\n")
    return "Rename get_price to price_of everywhere in this folder, and make sure that the test still passes."


def play_one(name):
    place = ROOT / name
    sys.argv = [str(HERE / "scenes.py"), sys.argv[1], str(place), "--one", name]
    sys.path.insert(0, str(HERE))
    import scenes
    scenes.MODEL = f"anthropic/{NAME}"
    scenes.prepare()
    import standins
    work = place / "project"
    work.mkdir()
    os.environ["TERMINAL_CWD"] = str(work)
    os.chdir(work)
    say = prepare_work(work, name.split("-")[0])
    known, shown, seats = {}, {}, {}

    def ask(request):
        request["who"] = kind = scenes.who(request)
        if kind not in ("main", "helper"):
            return {"text": {"approval": "APPROVE", "review": "Nothing to save.", "question": "no"}.get(kind, "A title")}
        messages = request["messages"]
        key = json.dumps(messages, default=str)
        seat = "main" if kind == "main" else seats.setdefault(scenes.words(messages[1]["content"]), f"helper{len(seats) + 1}")
        request["seat"] = seat
        if key not in known:
            folder = place / "seats" / seat
            folder.mkdir(parents=True, exist_ok=True)
            number = len(list(folder.glob("*.request.txt"))) + 1
            parts = ["=== THE TOOLS YOU CAN CALL ===\n" + "\n\n".join(json.dumps(t["function"], ensure_ascii=False) for t in request["tools"])] if number == 1 else []
            for m in messages[shown.get(seat, 0):]:
                made = "".join(f"\n[call {c['id']}] {c['function']['name']} {c['function']['arguments']}" for c in m.get("tool_calls") or [])
                parts.append(f"=== {m['role'].upper()}{' ' + m['tool_call_id'] if m.get('tool_call_id') else ''} ===\n{scenes.words(m.get('content'))}{made}")
            shown[seat] = len(messages)
            (folder / f"{number}.part").write_text("\n\n".join(parts))
            (folder / f"{number}.part").rename(folder / f"{number}.request.txt")
            known[key] = folder / f"{number}.reply.json"
        end = time.time() + 1500
        while time.time() < end:
            try:
                said = json.loads(known[key].read_text())
                break
            except (FileNotFoundError, ValueError):
                time.sleep(0.2)
        else:
            return {"text": "Nobody answered."}
        return {"text": said.get("text"), "calls": [scenes.call(c["name"], **c.get("arguments", {})) for c in said.get("calls") or []]}
    standins.script = ask
    from agent.completion_notices.rendering import format_process_notification
    from agent.subagents import registry as running
    from tools.process_registry import process_registry
    agent = scenes.new_agent()
    history, turns = None, []
    for _ in range(6):
        result = agent.run_conversation(say, conversation_history=history)
        history = result["messages"]
        turns.append({"said": say, "answer": result.get("final_response")})
        scenes.settle()
        if not running.list_active_subagents() and process_registry.completion_queue.empty():
            break
        say = format_process_notification(process_registry.completion_queue.get(timeout=1200))
    asked = [{"who": r["who"], "seat": r.get("seat"), **r["bill"], **scenes.weigh(r)} for r in standins.requests if "bill" in r]
    (place / "done.json").write_text(json.dumps({"turns": turns, "asked": asked, "files": {f.name: f.read_text()[:300] for f in work.glob("*.py")}}, default=str))
    for seat in (place / "seats").iterdir():
        (seat / "over").write_text("")
    os._exit(0)


def play():
    started = [subprocess.Popen([sys.executable, __file__, sys.argv[1], str(ROOT), "--one", name], stdin=subprocess.DEVNULL,
                                stdout=open(ROOT / f"{name}.log", "w"), stderr=subprocess.STDOUT) for name in RUNS]
    print({name: p.wait() for name, p in zip(RUNS, started)})


WHAT = {
    "logs": "a person asked on which days payments were refused; the folder held eight logs of about 30,000 characters",
    "bugs": "a person asked for the one bug in each of four modules of about 3,000 characters",
    "rename": "a person asked to rename a function in a folder of five small files, and to see that the test passes; this study ran the test again afterwards",
}


def right(job, done):
    """Whether the job was done."""
    answer = done["turns"][-1]["answer"]
    if job == "logs":
        return "4" in answer and ("day2" in answer or "01-03" in answer or "January 3" in answer)
    if job == "bugs":
        return all(name in answer for name in BUGS) and "400" in answer and "count" in answer
    with tempfile.TemporaryDirectory() as place:  # the files as the model left them, and the test run again by us
        for name, text in done["files"].items():
            (Path(place) / name).write_text(text)
        if subprocess.run([sys.executable, "-m", "unittest", "test_all"], cwd=place, capture_output=True).returncode:
            return False
    return not any("get_price" in t for t in done["files"].values()) and "price_of" in done["files"]["prices.py"]


def record():
    found = []
    claims = json.loads((HERE.parent / "claims.json").read_text()) if (HERE.parent / "claims.json").exists() else []
    for name in RUNS:
        place, job = ROOT / name, name.split("-")[0]
        done = json.loads((place / "done.json").read_text())
        lines = []
        for seat in sorted((place / "seats").iterdir()):
            replies = [json.loads(f.read_text()) for f in sorted(seat.glob("*.reply.json"), key=lambda f: int(f.name.split(".")[0]))]
            lines.append(f"{seat.name} answered {len(replies)} requests: " + "; ".join(" + ".join(c["name"] for c in r.get("calls") or []) or "words" for r in replies))
        talk = [r for r in done["asked"] if r["who"] in ("main", "helper")]
        side = [r for r in done["asked"] if r["who"] not in ("main", "helper")]
        whole = {k: sum(r[k] for r in talk) for k in ("tools", "instructions", "conversation")}
        sent = sum(r["read"] + r["written"] + r["plain"] for r in talk)
        lines.append(f"sent in all {sent} tokens, from the cache {sum(r['read'] for r in talk)}; share of the characters: " + ", ".join(f"{k} {round(100 * v / sum(whole.values()))} percent" for k, v in whole.items()))
        lines.append(f"side calls: {', '.join(r['who'] for r in side) or 'none'}")
        lines.append("answer: " + str(done["turns"][-1]["answer"]).replace(str(place), "<run>")[:900])
        found.append({"id": f"model-{name}", "at": time.strftime("%H:%M:%S", time.localtime((place / "done.json").stat().st_mtime)), "what": WHAT[job],
                      "evidence": lines, "fits": bool(right(job, done)), "claims": [c["id"] for c in claims for s in c["sources"] if s.get("observation") == f"model-{name}"]})
    json.dump({"schema": "study.run/1", "hermes-agent": "2973acab88a1580343b65a9811748f0c3e14840f", "settings": [
        f"Python {sys.version.split()[0]}, Linux, run on 2027-01-02",
        f"the model is {NAME}, played by agents of Claude Code that answered Hermes's requests through files, as player.md of the study of agreements tells them; they had instructions of their own beside those of Hermes; that it was this model rests on the name with which the agents were started",
        "every request is Hermes's own, with its system message and its tools; each seat is an agent that saw only the requests of its own conversation",
        "scenes.py beside this file prepares Hermes and counts the tokens, at one for four characters, with the stand-ins that its record names; calls for a title, an approval or a review were answered by a script",
        "two runs of each job: too few to say how often a model does this",
    ], "observations": found}, sys.stdout, indent=1, ensure_ascii=False)
    print()


if __name__ == "__main__":
    {"--one": lambda: play_one(sys.argv[4]), "play": play, "record": record}[sys.argv[3]]()
