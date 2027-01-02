#!/usr/bin/env bash
# Starts workers with firstmate's own scripts in throwaway homes and records what a person can see of them.
# Usage: scripts.sh <firstmate source> <record file> <the lab program>
# Needs bash, git, jq, tmux, Claude Code and the lab program of this repository (cargo build -p lab), which stands in for ps,
# treehouse, lsof and tasks-axi when it is called by those names, and starts the real tmux. No model and no network.
# The groups share nothing but the copy of firstmate, so they run side by side. Takes about a minute. ONLY="views real" runs
# only the groups that are named.
set -u

SRC=$(cd "$1" && pwd) OUT=$(realpath "$2") LAB=$(realpath "$3")
TOP=$(mktemp -d)
trap 'for s in "$TOP"/s?; do TMUX_TMPDIR=$s tmux kill-server 2>/dev/null; done; sleep 1; rm -rf "$TOP"' EXIT
unset FM_HOME FM_STATE_OVERRIDE FM_DATA_OVERRIDE FM_CONFIG_OVERRIDE FM_ROOT_OVERRIDE FM_SUPERVISION_ACTOR TMUX CLAUDECODE
cd "$TOP" || exit 1
unset NO_MISTAKES_GATE FM_TRACE_CONTEXT TRACEPARENT
export GIT_AUTHOR_NAME=study GIT_AUTHOR_EMAIL=study@example.invalid
export GIT_COMMITTER_NAME=study GIT_COMMITTER_EMAIL=study@example.invalid
cp -r "$SRC" "$TOP/fm"
git init -q -b main "$TOP/fm"
git -C "$TOP/fm" add -A && git -C "$TOP/fm" commit -q -m base
FM=$TOP/fm/bin

mkdir "$TOP/stubs" "$TOP/tmp" "$TOP/agent"
export TMPDIR=$TOP/tmp
for name in ps tmux treehouse lsof tasks-axi; do ln -s "$LAB" "$TOP/stubs/$name"; done
# The worker's agent: it notes its process, its environment and what is typed to it, and does nothing else.
cat > "$TOP/stubs/claude" <<'C'
#!/bin/bash
echo $$ > "$HOME/pid-$FM_TASK_ID"
env > "$HOME/env-$FM_TASK_ID"
printf 'bypass permissions on\n\n> '
while :; do read -r words && printf '%s\n' "$words" >> "$HOME/typed"; done
C
chmod +x "$TOP/stubs/claude"
# firstmate takes an ancestor process with this name for its agent tool, and so gives it the session lock.
cp "$(command -v bash)" "$TOP/agent/claude"
export SHELL=/bin/bash TERM=xterm-256color PATH=$TOP/stubs:$PATH

run() { RC=0; "$@" > "$LOG" 2>&1 < /dev/null || RC=$?; }
clean() { sed "s#$TOP#<tmp>#g; s#/pool/[^/]*/#/pool/<name>/#g; s/[0-9]\{10\}/<seconds>/g" | cut -c1-600; }
line() { grep -m1 -e "$1" "$LOG" | sed 's/^ *//; s/  */ /g' | clean; }
observe() { # <id> <holds: exit status of a test> <claims> <what> <evidence...>
  local id=$1 ok=$2 claims=$3 what=$4
  shift 4
  printf '%s\n' "$@" | jq -R . | jq -s --arg id "$id" --arg at "$(date -u +%FT%TZ)" --arg what "$what" \
    --arg claims "$claims" --argjson fits "$([ "$ok" = 0 ] && echo true || echo false)" \
    '{id: $id, at: $at, claims: ($claims | split(" ")), what: $what, evidence: ., fits: $fits}' >> "$ROWS"
}

# home <name>: a home with one project, in which the captain approves each landing. The directory for tmux gets a name
# of one letter, because the path of a socket may not be long.
home() {
  export FM_HOME=$TOP/$1 HOME=$TOP/user-$1 TMUX_TMPDIR=$TOP/s${1:0:1}
  P=$FM_HOME/projects/demo S=$FM_HOME/state
  mkdir -p "$FM_HOME"/{state,data,config,projects} "$HOME" "$TMUX_TMPDIR"
  echo "PATH=$TOP/stubs:\$PATH" > "$HOME/.bash_profile"
  : > "$FM_HOME/config/supervision-host-off"
  echo '- demo [local-only] - demo (added 2027-01-01)' > "$FM_HOME/data/projects.md"
  printf '%s\n' '## In flight' '' '## Queued' '' '## Done' > "$FM_HOME/data/backlog.md"
  git init -q -b main "$P"
  echo blue > "$P/paint"
  git -C "$P" add -A && git -C "$P" commit -q -m base
}
# start <task> <title>
start() {
  "$FM/fm-tasks-axi.sh" add "$1" "$2" --kind ship --repo demo > "$LOG.start" 2>&1
  "$FM/fm-brief.sh" "$1" demo --mode local-only >> "$LOG.start" 2>&1
  sed -i 's/{TASK}/paint it/; s/{FIRSTMATE_SPEC}/one coat/' "$FM_HOME/data/$1/brief.md"
  run "$FM/fm-spawn.sh" "$1" "$P" --yolo off --harness claude --mode local-only
  "$FM/fm-tasks-axi.sh" start "$1" >> "$LOG.start" 2>&1
  for _ in $(seq 50); do [ -s "$HOME/env-$1" ] && break; sleep 0.1; done
}
says() { echo "$1" >> "$S/t1.status"; }
# What the worker's own hooks record when a turn of it starts or ends.
turn() { "$FM/fm-busy-event.sh" apply "$S" t1 "$1" --current-gen --source claude-hook --event study; }
# look: what each of the four views says about t1
look() {
  run "$FM/fm-inbox.sh" status
  inbox=$(grep '^  t1  ' "$LOG" | sed 's/^ *//; s/  */ /g' | clean)
  run "$FM/fm-crew-state.sh" t1
  crew=$(line '^state')
  run "$FM/fm-fleet-view.sh"
  view=$(grep '^| t1 ' "$LOG" | clean)
  run "$FM/fm-bearings-snapshot.sh" --json
  report=$(jq -r '.in_flight[] | select(.id == "t1") | "\(.state), \(.doing)"' "$LOG")
}
four() { printf '%s\n' "inbox status: $inbox" "crew state: $crew" "fleet view: $(cut -d'|' -f2-7 <<< "$view")" "data for the report: $report"; }

# --- one worker, seen in four views ------------------------------------------------------
views() {
  home views
  start t1 'Paint the shed'
  local asked before after four_lines seen

  says "needs-decision [key=colour] [at=$(date +%s)]: teal or ochre?"
  turn idle
  look
  asked=$([[ $inbox == *'needs-decision'* && $crew == 'state: parked'*'teal or ochre?' && $view == *'parked / status-log'* && $report == 'parked, teal or ochre?' ]]; echo $?)
  mapfile -t four_lines < <(four)
  observe view-1 "$asked" "c13 c16" "A worker had asked a question and its turn had ended. All four views showed the question or that the worker waits." "${four_lines[@]}"

  turn busy
  look
  [[ $inbox == *'needs-decision'* && $crew == 'state: working'* && $view == *'working / pane'* && $report == working,* ]]
  asked=$?
  mapfile -t four_lines < <(four)
  observe view-2 "$asked" "c13 c14" "The worker was at work again and had written no new line. Three views said that it works. The inbox status still showed the old question." "${four_lines[@]}"
  run "$FM/fm-inbox.sh" status
  grep -q 'history, not current state' "$LOG"
  observe view-3 $? "c14" "The same output ended with a note on what the line is." "$(line '^Note')"

  says "resolved [key=colour] [at=$(date +%s)]: ochre"
  turn idle
  look
  [[ $crew == 'state: unknown'* && $view == *'unknown / none'* && $report == unknown,* ]]
  asked=$?
  mapfile -t four_lines < <(four)
  observe view-4 "$asked" "c15" "The worker's turn had ended without a result or a question. Firstmate said that it does not know how the worker stands." "${four_lines[@]}"

  run "$FM/fm-fleet-view.sh"
  local paths fields
  paths=$(grep -c "$TOP" "$LOG")
  run "$FM/fm-bearings-snapshot.sh" --json
  fields=$(jq -r '[.omitted[] | "\(.surface): \(.reveal)"] | join("; ")' "$LOG")
  [ "$paths" -gt 0 ] && ! grep -q "$TOP" "$LOG" && [ "$(jq '.omitted | length' "$LOG")" -ge 5 ]
  observe view-5 $? "c16 c17" "The fleet view printed full paths of this machine. The data for the report left them out and listed what it left out, with the option that shows it." \
    "lines with a full path in the fleet view: $paths" "left out: $fields"

  # The terminal itself
  run "$FM/fm-peek.sh" t1
  grep -q 'bypass permissions on' "$LOG" && tmux list-windows -t firstmate -F '#{window_name}' | grep -qx fm-t1
  observe window-1 $? "c10 c12" "The worker had a window of its own in tmux, named after its task. The script for a look printed what stood in it." \
    "windows: $(tmux list-windows -t firstmate -F '#{window_name}' | paste -sd ' ')" "$(line 'bypass permissions on')"
  before=$(cd "$FM_HOME" && find state data -type f -exec cksum {} + | sort | cksum)
  tmux send-keys -t firstmate:fm-t1 'two coats please' Enter
  for _ in $(seq 30); do [ -s "$HOME/typed" ] && break; sleep 0.1; done
  after=$(cd "$FM_HOME" && find state data -type f -exec cksum {} + | sort | cksum)
  [ "$(cat "$HOME/typed")" = 'two coats please' ] && [ "$before" = "$after" ]
  observe window-2 $? "c11" "Words typed straight into the worker's window reached its agent. No file of firstmate's state or data changed. The agent was a stand-in without hooks, so what the real hooks would record about the turn is not seen here." \
    "the agent got: $(cat "$HOME/typed")" "files in state and data: $([ "$before" = "$after" ] && echo unchanged || echo changed)"

  # The worker's agent dies in the middle of a turn, and its window stays
  turn busy
  local agent
  agent=$(cat "$HOME/pid-t1")
  kill -9 "$agent"
  sleep 0.5
  look
  ! kill -0 "$agent" 2>/dev/null && [[ $crew == 'state: working'* && $view == *'| working / pane |'* && $report == working,* ]]
  seen=$?
  mapfile -t four_lines < <(four)
  observe died-1 "$seen" "c27" "The worker's agent was killed in the middle of a turn. Its window stayed, with a shell in it. Three views went on calling the worker at work." "${four_lines[@]}"

  # The worker's window is gone while its last record says that it works
  tmux kill-window -t firstmate:fm-t1
  local left
  left=$(tmux list-windows -t firstmate -F '#{window_name}' | paste -sd ' ')
  look
  [[ " $left " != *' fm-t1 '* && $crew == 'state: working'* && $view == *'| working / pane |'*'| present |'* && $report == working,* ]]
  seen=$?
  mapfile -t four_lines < <(four)
  observe gone-1 "$seen" "c23 c24" "The worker's window was closed in the middle of a turn. The session had another window. The views still called the worker at work and its window present." "windows left: $left" "${four_lines[@]}"
  run "$FM/fm-peek.sh" t1
  [ "$RC" != 0 ]
  observe gone-2 $? "c23" "The script for a look failed on the same window." "exit status: $RC" "$(line "find window\|can't\|error")"
  run "$TOP/agent/claude" -c "\"$FM/fm-session-start.sh\"; :"
  grep -q '^endpoint: alive .*window=firstmate:fm-t1' "$LOG"
  observe gone-4 $? "c23" "A new session of the first mate was started. Its overview called the closed window alive." "$(line '^endpoint:')"
  # The session is gone too, and tmux still serves another one
  tmux new-session -d -s elsewhere
  tmux kill-session -t firstmate
  look
  [[ $crew == 'state: working'* && $view == *'| working / pane |'*'| present |'* ]]
  observe gone-5 $? "c23" "The whole session was closed while tmux still served another session. The views said the same." "sessions left: $(tmux list-sessions -F '#{session_name}' | paste -sd ' ')" "crew state: $crew" "fleet view: $(cut -d'|' -f2-7 <<< "$view")"
  tmux kill-server
  sleep 0.3
  look
  [[ $crew == 'state: unknown'*gone* && $view == *'| absent |'* ]]
  seen=$?
  mapfile -t four_lines < <(four)
  observe gone-3 "$seen" "c26" "When tmux itself had ended, the views said so." "${four_lines[@]}"
}

# --- is somebody told that a window is gone? ------------------------------------------------------
# The watcher looks every second here instead of every 15, and waits seconds instead of minutes before it speaks.
# <home> says what happened to the worker: "kept" stands idle in its window, in "dead" the agent was killed in the middle
# of a turn and the window stays, in "gone" the window was closed in the middle of a turn.
watch() { # runs the watcher for at most 40 seconds
  LOG=$LOG.$1
  home "$1"
  start t1 'Paint the shed'
  turn busy
  case $1 in
    kept) turn idle ;;
    dead) kill -9 "$(cat "$HOME/pid-t1")" ;;
    gone) tmux kill-window -t firstmate:fm-t1 ;;
  esac
  run env FM_POLL=1 FM_SIGNAL_GRACE=0 FM_HEARTBEAT=5 FM_STALE_ESCALATE_SECS=3 FM_BUSY_TURN_MAX_SECS=3 timeout 40 "$FM/fm-watch.sh"
  { echo "exit status $RC"; line '^stale'; } | paste -sd ' ' > "$TOP/$1.out"
}
told() {
  local case queue
  for case in kept dead gone; do (watch $case 2> /dev/null) & done
  wait
  queue=$(cat "$TOP/gone/state/.wake-queue" 2> /dev/null | wc -l)
  grep -q 'status 0 stale' "$TOP/kept.out" && grep -q 'status 0 stale' "$TOP/dead.out" && [ "$(cat "$TOP/gone.out")" = 'exit status 124' ] && [ "$queue" = 0 ]
  observe told-1 $? "c27 c28 c38" "Three workers stopped without a word. One stood idle in its window. The agent of the second was killed in the middle of a turn, and its window stayed. The window of the third was closed in the middle of a turn. The watcher, with all its waits cut to seconds, reported the first and the second. It did not report the third in 40 seconds." \
    "idle: $(cat "$TOP/kept.out")" "agent killed: $(cat "$TOP/dead.out")" "window closed: stopped after 40 seconds with $(cat "$TOP/gone.out"), events queued: $queue" \
    "last lines of its log for the third: $(tail -2 "$TOP/gone/state/.watch-triage.log" 2> /dev/null | sed 's/^\[[^]]*\] //' | paste -sd ';' | clean)"
}

# --- the same with the real Claude Code ---------------------------------------------------------------
# Its model is a program of the lab that answers by fixed rules: it starts a command that does not end. All that
# surrounds the model is real: Claude Code, and the hooks that firstmate gives it.
real() {
  home real
  local key=lab-not-a-real-key-at-all claude seen four_lines before after
  record() { cut -d' ' -f4- "$S/t1.busy-state" | clean; }
  claude=$(PATH=${PATH#"$TOP/stubs:"} command -v claude) || return
  mkdir "$TOP/bin" "$TOP/model" "$HOME/claude"
  for name in ps tmux treehouse lsof tasks-axi; do ln -s "$LAB" "$TOP/bin/$name"; done
  ln -s "$claude" "$TOP/bin/claude"
  export PATH=$TOP/bin:${PATH#"$TOP/stubs:"}
  echo "PATH=$TOP/bin:\$PATH" > "$HOME/.bash_profile"
  echo '[{"when": "Firstmate operational input", "run": "tail -f /dev/null"}]' > "$TOP/model/rules.json"
  echo '{"skipDangerousModePermissionPrompt": true}' > "$HOME/claude/settings.json"
  jq -n --arg key "${key: -20}" --arg home "$FM_HOME" --arg fm "$TOP/fm" '{hasCompletedOnboarding: true, theme: "dark", bypassPermissionsModeAccepted: true,
    projects: {$home: {hasTrustDialogAccepted: true}, $fm: {hasTrustDialogAccepted: true}},
    customApiKeyResponses: {approved: [$key], rejected: []}}' > "$HOME/claude/.claude.json"
  "$LAB" model "$TOP/model" & local model=$!
  for _ in $(seq 50); do [ -s "$TOP/model/address" ] && break; sleep 0.1; done
  export ANTHROPIC_BASE_URL; ANTHROPIC_BASE_URL=$(cat "$TOP/model/address")
  export ANTHROPIC_API_KEY=$key CLAUDE_CONFIG_DIR=$HOME/claude IS_SANDBOX=1 DISABLE_AUTOUPDATER=1 CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1
  export HTTPS_PROXY=http://127.0.0.1:9 https_proxy=http://127.0.0.1:9 NO_PROXY=127.0.0.1 no_proxy=127.0.0.1 # nothing leaves the machine
  start t1 'Paint the shed'
  for _ in $(seq 300); do grep -q 'tail -f' "$TOP/model/requests.jsonl" 2> /dev/null && break; sleep 0.1; done
  sleep 2
  for _ in $(seq 50); do grep -q 'event=user-prompt-submit' "$S/t1.busy-state" && break; sleep 0.1; done
  before=$(record)
  says "working [at=$(date +%s)]: the primer is on"
  run env FM_POLL=1 FM_SIGNAL_GRACE=0 timeout 20 "$FM/fm-watch.sh" # takes note of that line
  tmux new-window -d -t firstmate -n other
  tmux kill-window -t firstmate:fm-t1
  for _ in $(seq 100); do grep -q 'state=idle' "$S/t1.busy-state" && break; sleep 0.1; done
  after=$(record)
  look
  [[ $before == *'state=busy source=claude-hook'* && $after == *'state=idle source=claude-hook event=session-end'* &&
    $crew == 'state: working'*'source: status-log'* && $view == *'| working / status-log |'*'| present |'* && $report == working,* ]]
  seen=$?
  mapfile -t four_lines < <(four)
  observe real-1 "$seen" "c15 c23 c24" "The worker was the real Claude Code, and its window was closed in the middle of a turn. A hook of Claude Code then recorded the end of the turn. The last line in the worker's log said that it works, and the views went by that line. They called the window present." \
    "record of the turn before: $before" "and after: $after" "${four_lines[@]}"
  # Is anybody told of that window? The watcher ends with each report, so it is started again until 40 seconds are over.
  local until=$((SECONDS + 40)) told=()
  while [ $SECONDS -lt $until ]; do
    run env FM_POLL=1 FM_SIGNAL_GRACE=0 FM_HEARTBEAT=5 FM_STALE_ESCALATE_SECS=3 FM_BUSY_TURN_MAX_SECS=3 timeout $((until - SECONDS)) "$FM/fm-watch.sh"
    [ "$RC" = 124 ] || told+=("$(head -1 "$LOG" | clean)")
  done
  [[ "${told[*]}" != *t1* && ${#told[@]} -le 1 ]]
  observe real-2 $? "c28" "The watcher looked at this home for 40 seconds, with its waits cut to seconds. It said nothing about the worker or its window." "all that it reported: ${told[*]:-nothing}" "events queued that name the worker: $(cat "$S/.wake-queue" 2> /dev/null | grep -c t1)" "the report check: rearm-resurface says only that the watcher had been stopped for a moment"
  rm "$S/t1.status"
  look
  [[ $crew == 'state: unknown'* && $view == *'| unknown / none |'*'| present |'* ]]
  seen=$?
  mapfile -t four_lines < <(four)
  observe real-3 "$seen" "c15 c23 c24" "The same window, looked at again after the worker's log had been removed, as if it had written nothing. The state was unknown, and the window was still called present." "${four_lines[@]}"
  kill $model
}

# life <name>: one task from start to cleanup
life() {
  start t1 'Paint the shed'
  says "needs-decision [at=$(date +%s)]: teal or ochre?"
  says "resolved [at=$(date +%s)]: ochre"
  local copy
  copy=$(sed -n 's/^worktree=//p' "$S/t1.meta")
  [ -n "$copy" ] || return
  git -C "$copy" switch -q -c fm/t1
  echo red > "$copy/paint"
  git -C "$copy" commit -q -am 'paint it'
  says "done [at=$(date +%s)]: painted with two coats, in branch fm/t1"
  kept_before=$(cd "$S" && ls -d t1.* | paste -sd ' ')
  run "$FM/fm-merge-local.sh" t1
  run "$FM/fm-teardown.sh" t1
}

# --- what is left of a task -------------------------------------------------------------------
after_default() {
  home plain
  life
  local left words
  left=$(cd "$FM_HOME" && find data state -type f ! -path '*/.*' | sort | paste -sd ' ')
  words=$(grep -rlE 'teal or ochre|: ochre|with two coats' "$FM_HOME/state" "$FM_HOME/data" "$FM_HOME/config" | wc -l)
  [ "$RC" = 0 ] && [ ! -e "$S/t1.status" ] && [ ! -e "$S/t1.meta" ] && [ "$words" = 0 ] && [ -e "$FM_HOME/data/t1/brief.md" ] && [ ! -e "$S/fleet-ledger.jsonl" ]
  observe left-1 $? "c33 c35" "A task went from its start to its landing and was cleaned up, with default settings except that the helper was turned off. Its status lines and its record were deleted. The brief and a line in the backlog stayed. No file held the question, its answer or the worker's result any more." \
    "files of the task in state before: $kept_before" "files in data and state after: $left" "files that hold the worker's words: $words" "in the backlog: $(grep t1 "$FM_HOME/data/backlog.md")"
}
after_ledger() {
  home ledger
  : > "$FM_HOME/config/fleet-ledger"
  life
  local events
  events=$(jq -r '.event + (if .state then " " + .state else "" end)' "$S/fleet-ledger.jsonl" | paste -sd ',')
  [ "$events" = 'task.dispatched,task.status needs-decision,task.status resolved,task.status done,task.merged,task.cleaned_up' ]
  observe ledger-1 $? "c35" "The same task with the ledger turned on. After the cleanup the ledger still held each step with its time." \
    "events: $events" "one line: $(grep -m1 needs-decision "$S/fleet-ledger.jsonl" | clean)"
}

# --- the trace number -----------------------------------------------------------------------------
trace() {
  home trace
  local given recorded none=0
  run "$TOP/agent/claude" -c "\"$FM/fm-session-start.sh\" > /dev/null 2>&1; $(declare -f start run); LOG=$LOG P=$P FM=$FM; start off x; : > \"$FM_HOME/config/trace-context\"; start late x; \"$FM/fm-session-start.sh\" > /dev/null 2>&1; start on x; :"
  for task in off late; do grep -q '^TRACEPARENT=' "$HOME/env-$task" && none=1; grep -q '^traceparent=' "$S/$task.meta" && none=1; done
  given=$(sed -n 's/^TRACEPARENT=//p' "$HOME/env-on") recorded=$(sed -n 's/^traceparent=//p' "$S/on.meta")
  [ "$none" = 0 ] && [ -s "$HOME/env-off" ] && [ -s "$HOME/env-late" ] && [ -n "$given" ] && [ "$given" = "$recorded" ]
  observe trace-1 $? "c37" "Three workers were started: one by default, one after the trace setting was turned on in the running session, and one after the session had started again. Only the third got a trace number. The same number stood in its record." \
    "first: none" "second: none" "third, in its environment: $given" "third, in its record: $recorded"
}

# --- the watch on the length of the instructions -----------------------------------------------------
growth() {
  home growth
  echo 7500 > "$FM_HOME/config/startup-memory-budget"
  cp -r "$TOP/fm" "$TOP/fm2"
  local G=$TOP/fm2/bin/fm-startup-growth-check.sh now=1800000000 said=()
  check() { run env FM_STARTUP_GROWTH_NOW="$now" "$G" check; said+=("$1: $(cat "$LOG" | clean)"); now=$((now + 86400)); }
  run "$G" arm
  check 'first day'
  head -c 2000 /dev/zero | tr '\0' x >> "$TOP/fm2/AGENTS.md"
  check 'AGENTS.md grew by 2000 bytes'
  head -c 100 /dev/zero | tr '\0' x >> "$TOP/fm2/AGENTS.md"
  check 'by 100 more'
  check 'a day later'
  [[ ${said[0]} == *': ' && ${said[1]} == *': ' && ${said[2]} == *AGENTS.md* && ${said[3]} == *': ' ]]
  observe growth-1 $? "c55" "The daily check of the length of the instructions was turned on and called with a clock that was moved on by a day each time. It spoke once, when AGENTS.md had grown by more than 2048 bytes since the last report, and was silent the day after." "${said[@]}"
}

for group in ${ONLY:-views told real after_default after_ledger trace growth}; do
  (export ROWS=$TOP/$group.rows LOG=$TOP/$group.log; $group) &
done
wait
cat "$TOP"/*.rows | jq -s --arg sha 6407052f4c521e39401ce2305dfa45d201249827 \
  '{schema: "study.run/1", firstmate: $sha, settings: [
     "No model ran. Except in the group real, the agent of each worker was a stand-in that notes its environment and what is typed to it. The start and the end of its turns were recorded by hand, with the script that the hooks of Claude Code call.",
     "tmux was the real one. This repository'"'"'s lab stood in for ps, treehouse, lsof and tasks-axi.",
     "In the group real (real-1 to real-3) the worker was the real Claude Code. Its model was a program of the lab that answers by fixed rules. Nothing left the machine.",
     "The supervision host, which is the helper, was turned off. No watcher ran except for told-1 and real-2."
   ], observations: .}' > "$OUT"
jq -r '.observations[] | "\(.fits)\t\(.id)\t\(.evidence | join(" | "))"' "$OUT"
jq -e 'all(.observations[]; .fits)' "$OUT" > /dev/null
