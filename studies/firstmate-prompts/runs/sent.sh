#!/usr/bin/env bash
# Compares the prompts as written by firstmate's scripts with what the real Claude Code sends to a model.
# Usage: sent.sh <firstmate source> <directory of the prompts from render.sh> <record file> <the lab program>
# Needs bash, jq, tmux and Claude Code, and the lab program of this repository (cargo build -p lab), whose scripted model
# keeps every request. Nothing is spent. Takes less than a minute.
# It also keeps four texts as they were sent, next to the prompts: a report at the start, an event for the first mate with
# the answer of the script that it is told to run, and an event for the helper.
# A line counts as sent when it stands in the request whole. The path of the home is replaced by /fm on both sides.
set -eu
SRC=$(cd "$1" && pwd) PROMPTS=$(cd "$2" && pwd) OUT=$(realpath "$3") LAB=$(realpath "$4")
TOP=$(mktemp -d)
LAB_KEEP=1 "$LAB" run "$SRC" "$TOP/lab.json" first-requests 2> "$TOP/log" || { cat "$TOP/log"; exit 1; }
ROOT=$(ls -dt /tmp/firstmate-lab-*/first-requests | head -1)
trap 'rm -rf "$TOP" "${ROOT%/first-requests}"' EXIT
BODIES=$ROOT/model/bodies
: > "$TOP/rows"

plain() { sed "s#$ROOT/home#/fm#g; s#$ROOT/mate#/fm#g"; }
whole() { [[ $1 =~ :\ ([0-9]+)\ of\ ([0-9]+) ]] && [ "${BASH_REMATCH[1]}" = "${BASH_REMATCH[2]}" ]; } # all lines were sent
# The texts of a request: the system prompt, then the messages with what tools gave back.
texts() { jq -r '[.system, .messages] | .. | strings' "$BODIES/$1.json" | plain > "$TOP/text"; }
with() { # <jq condition>: the numbers of the requests to an agent for which it holds
  local n
  for n in $(ls "$BODIES" | sed 's/\.json//' | sort -n); do
    jq -e "select(.tools | length > 0) | ($1)" "$BODIES/$n.json" > /dev/null 2>&1 && echo "$n"
  done
  return 0
}
lines() { # <name> <file>: how many of its lines are in the request
  local all sent
  all=$(grep -c . "$2")
  grep . "$2" | grep -Fxf "$TOP/text" > "$TOP/in" || :
  sent=$(wc -l < "$TOP/in")
  echo "$1: $sent of $all lines sent"
}
observe() { # <id> <exit status> <claims> <what> <evidence...>
  local id=$1 ok=$2 claims=$3 what=$4
  shift 4
  printf '%s\n' "$@" | jq -R . | jq -s --arg id "$id" --arg at "$(date -u +%FT%TZ)" --arg what "$what" --arg claims "$claims" \
    --argjson fits "$([ "$ok" = 0 ] && echo true || echo false)" \
    '{id: $id, at: $at, claims: ($claims | split(" ") | map(select(. != ""))), what: $what, evidence: ., fits: $fits}' >> "$TOP/rows"
}
has='[.system, .messages] | tostring | contains'
both() { with "($has(\"$1\")) and ($has(\"$2\"))"; }

# The helper.
n=$(with "$has(\"SUPERVISION BRANCH\")" | head -1)
jq -rj '.system[2].text' "$BODIES/$n.json" > "$TOP/helper"
code=0; cmp -s "$TOP/helper" "$PROMPTS/helper.md" || code=1
observe helper-1 $code "c10" "The helper was given an event. Its system prompt was compared with the prompt that the script writes." \
  "the same to the byte: $([ $code = 0 ] && echo yes || echo no)" "bytes: $(wc -c < "$PROMPTS/helper.md")" \
  "tools: $(jq -r '[.tools[].name] | join(", ")' "$BODIES/$n.json")" \
  "first words of the event: $(jq -r '[.messages[] | select(.role == "user") | .content | if type == "string" then . else (.[] | .text) end] | map(select(startswith("MAIN DIALOG"))) | .[0]' "$BODIES/$n.json" | sed "s#$ROOT/home#/fm#g" | tr '\n' ' ' | cut -c1-400)"

jq -r '.messages[].content | if type == "string" then . else (.[] | .text // empty) end' "$BODIES/$n.json" | plain |
  sed -n '/^MAIN DIALOG MIRROR/,/fm-branch-report.sh command/p' > "$PROMPTS/event-helper.md"

# A worker, on a project of its own. Its second request has the file that the first one points to.
first=$(with "$has(\"task worker launched by Firstmate\")" | head -1)
texts "$first"
pointer=$(grep -m1 'operational input waiting' "$TOP/text")
trust=$(grep -c 'You are a task worker launched by Firstmate' "$TOP/text")
before=$(lines "the brief, in the first request" "$PROMPTS/brief-local-only.md")
second=$(with "$has(\"task worker launched by Firstmate\")" | sed -n 2p)
texts "$second"
sed 's/task\.inbox/wk-paint.inbox/' "$PROMPTS/worker-role.md" > "$TOP/role"
sed 's#/task/#/wk-paint/#g; s#/task\b#/wk-paint#g; s#task\.\(status\|inbox\)#wk-paint.\1#g; s/worktree of shop/worktree of shed/; /^{TASK}$/d; /^{FIRSTMATE_SPEC}$/d' "$PROMPTS/brief-local-only.md" > "$TOP/brief"
role=$(lines "the role contract, in the second request" "$TOP/role") brief=$(lines "the brief, in the second request" "$TOP/brief")
order=$(grep -n 'Current worker role contract\|^# Task$\|^# Rules$\|^# Definition of done$' "$TOP/text" | cut -d: -f2- | sed 's/.*launch-brief: //; s/^# //' | awk '!seen[$0]++' | paste -sd';' | sed 's/;/, /g')
code=0; [ "$trust" = 1 ] && [[ $before == *": "[0-9]" of"* ]] || code=1
[[ $role =~ :\ ([0-9]+)\ of\ ([0-9]+) ]] && [ "${BASH_REMATCH[1]}" -ge $((BASH_REMATCH[2] - 1)) ] || code=1
whole "$brief" || code=1
observe worker-1 $code "c12 c13" "A worker was started. Its first request held a pointer to a file, and the second what stood in it." \
  "first message: $pointer" "the sentence that its brief can be trusted, in the system prompt: $trust time" "$before" "$role" "$brief" "order of the parts: $order"

# The first mate.
n=$(with "$has(\"Ahoy there\")" | head -1)
texts "$n"
agents=$(lines AGENTS.md "$SRC/AGENTS.md") block=$(lines "the supervision block" "$PROMPTS/supervision-claude.md")
report=$(ls -t "$(dirname "$ROOT/claude/x")"/projects/*/*/tool-results/* 2>/dev/null | head -20 | xargs grep -l 'SUPERVISION OPERATING INSTRUCTIONS' 2>/dev/null | head -1 || :)
full="the file with the whole report was not found"
if [ -n "$report" ]; then
  plain < "$report" | tee "$TOP/text" > "$PROMPTS/report-at-start.md"
  full=$(lines "the supervision block, in the file with the whole report" "$PROMPTS/supervision-claude.md")
fi
order=$(jq -r '.messages | to_entries[] | "\(.value.role): \(if (.value.content | type) == "string" then .value.content else ([.value.content[].text] | join(" + ")) end | gsub("\\s+"; " ") | .[0:70])"' "$BODIES/$n.json" | paste -sd'|' | sed 's/|/ | /g')
code=0; whole "$agents" && ! whole "$block" && whole "$full" || code=1
observe mate-1 $code "c4 c7" "The first mate's session was opened. Its first request was searched for its standing instructions and for the supervision block of the start-up report." \
  "$agents" "$block" "$full" "messages in order: $order"

n=$(with "$has(\"Ahoy there\")" | while read -r m; do
  jq -e '.messages[-1].content | tostring | contains("firstmate watcher wake")' "$BODIES/$m.json" > /dev/null && echo "$m"
done | head -1)
jq -r '.messages[-1].content | if type == "string" then . else (.[] | .text // empty) end' "$BODIES/$n.json" | plain |
  sed -n '/^Stop hook blocking error/,/^Run bin/p' > "$PROMPTS/event-first-mate.md"
jq -r '.messages[-1].content[] | select(.type == "tool_result") | .content' "$BODIES/$((n + 1)).json" | plain > "$PROMPTS/event-answer.md"

# A worker on firstmate itself, and a secondmate.
n=$(both "This is the supervisor contract" "follow this brief instead of that supervisor contract" | head -1)
texts "$n"
sed 's/task\.inbox/wk-self.inbox/' "$PROMPTS/worker-role.md" > "$TOP/role"
role=$(lines "the role contract" "$TOP/role") agents=$(lines AGENTS.md "$SRC/AGENTS.md")
order=$(grep -o 'You are the first mate\|follow this brief instead of that supervisor contract' "$TOP/text" | awk '!seen[$0]++' | paste -sd'|' | sed 's/|/, then: /')
code=0; whole "$role" && whole "$agents" && [[ $order == "You are the first mate, then: follow this brief"* ]] || code=1
observe self-1 $code "c16" "A worker was started on a copy of firstmate itself. It was sent the first mate's instructions first and its brief, with the sentence that settles the conflict, second." "$agents" "$role" "in this order: $order"
for n in $(both "This is the supervisor contract" "operational input waiting"); do
  jq -e "$has(\"task worker launched\") | not" "$BODIES/$n.json" > /dev/null && break
done
texts "$n"
agents=$(lines AGENTS.md "$SRC/AGENTS.md") trust=$(grep -c 'You are a task worker launched by Firstmate' "$TOP/text" || :)
pointer=$(grep -om1 "read '[^']*'" "$TOP/text" | cut -d"'" -f2)
plain < "$ROOT/mate/${pointer#/fm/}" > "$TOP/text"
sed 's#/task\.#/m1.#g; s#/task/#/m1/#g' "$PROMPTS/charter-no-projects.md" > "$TOP/charter"
charter=$(lines "the charter, in the file that its first message points to" "$TOP/charter")
missing=$(grep . "$TOP/charter" | grep -Fvxf "$TOP/text" | cut -c1-90 | paste -sd'|' || :)
# What the lab gave as its scope and its name are the only lines that may differ.
code=0; whole "$agents" && [ "$trust" = 0 ] && [ "$(grep . "$TOP/charter" | grep -Fvxf "$TOP/text" | wc -l)" -le 7 ] || code=1
observe secondmate-1 $code "c15" "A secondmate was started. Its first request held the first mate's instructions and a pointer to its charter." "$agents" "$charter" \
  "lines that differ: ${missing:-none}" "the sentence by which a worker is told to trust its brief: $trust times"

jq -s --arg sha 6407052f4c521e39401ce2305dfa45d201249827 --slurpfile lab "$TOP/lab.json" \
  '{schema: "study.run/1", firstmate: $sha, claude_code: $lab[0].claude_code, settings: $lab[0].settings, observations: .}' "$TOP/rows" > "$OUT"
jq -r '.observations[] | "\(.id) \(.fits)", (.evidence[] | "  \(.)")' "$OUT"
