#!/usr/bin/env bash
# Runs firstmate's own scripts in throwaway homes and records which agreements they hold each side to.
# Usage: scripts.sh <firstmate source> <record file> <the lab program>
# Needs bash, git, jq, node and the lab program of this repository (cargo build -p lab), which stands in for ps, tmux,
# treehouse, lsof and tasks-axi when it is called by those names. No model and no network.
set -u

SRC=$(cd "$1" && pwd) OUT=$2 LAB=$(realpath "$3")
TOP=$(mktemp -d)
trap 'tmux kill-server 2>/dev/null; kill $HOLDER 2>/dev/null; rm -rf "$TOP"' EXIT
HOLDER=
unset FM_HOME FM_STATE_OVERRIDE FM_DATA_OVERRIDE FM_CONFIG_OVERRIDE FM_ROOT_OVERRIDE FM_SUPERVISION_ACTOR TMUX CLAUDECODE
export GIT_AUTHOR_NAME=study GIT_AUTHOR_EMAIL=study@example.invalid
export GIT_COMMITTER_NAME=study GIT_COMMITTER_EMAIL=study@example.invalid
cp -r "$SRC" "$TOP/fm"
git init -q -b main "$TOP/fm"
git -C "$TOP/fm" add -A && git -C "$TOP/fm" commit -q -m base
FM=$TOP/fm/bin
ROWS=$TOP/rows
: > "$ROWS"

mkdir "$TOP/stubs" "$TOP/backlog" "$TOP/user" "$TOP/sock"
for name in ps tmux treehouse lsof; do ln -s "$LAB" "$TOP/stubs/$name"; done
ln -s "$LAB" "$TOP/backlog/tasks-axi"
cat > "$TOP/stubs/claude" <<'C'
#!/bin/bash
printf 'bypass permissions on\n\n> '
while :; do read -r words && printf '%s\n' "$words" >> "$HOME/typed"; done
C
chmod +x "$TOP/stubs/claude"
export HOME=$TOP/user TMUX_TMPDIR=$TOP/sock SHELL=/bin/bash TERM=xterm-256color
echo "PATH=$TOP/stubs:\$PATH" > "$HOME/.bash_profile"
export PATH=$TOP/stubs:$PATH

new_home() {
  export FM_HOME=$TOP/$1
  mkdir -p "$FM_HOME"/{state,data,config,projects}
  S=$FM_HOME/state
}

# run <command...>: keeps the exit status in RC and both streams in $TOP/log
run() { RC=0; "$@" > "$TOP/log" 2>&1 < /dev/null || RC=$?; }

clean() { sed "s#$TOP#<tmp>#g; s#/pool/[^/]*/#/pool/<name>/#g; s/^[● ]*//" | tr -d '\342\201\243' | cut -c1-400; }
line() { grep -m1 -e "$1" "$TOP/log" | clean; }

# lib <library> <function> <argument...>: calls one function of a firstmate library
lib() { bash -c '. "$1"; shift; "$@"' _ "$FM/$1" "${@:2}"; }
open_decisions() { lib fm-classify-lib.sh status_open_decisions "$1" | tr '\t' ' '; }

# observe <id> <holds: exit status of a test> <claims> <what> <evidence...>
observe() {
  local id=$1 ok=$2 claims=$3 what=$4
  shift 4
  printf '%s\n' "$@" | jq -R . | jq -s --arg id "$id" --arg at "$(date -u +%FT%TZ)" --arg what "$what" \
    --arg claims "$claims" --argjson fits "$([ "$ok" = 0 ] && echo true || echo false)" \
    '{id: $id, at: $at, claims: ($claims | split(" ")), what: $what, evidence: ., fits: $fits}' >> "$ROWS"
}

# --- the brief and the start of a worker ------------------------------------------------
new_home work
P=$FM_HOME/projects/demo
echo '- demo [direct-PR] - demo (added 2027-01-01)' > "$FM_HOME/data/projects.md"
git init -q --bare -b main "$TOP/forge.git"
git init -q -b main "$P"
git -C "$P" commit -q --allow-empty -m base
git -C "$P" remote add origin "$TOP/forge.git"
git -C "$P" push -q origin main
git -C "$P" remote set-head origin main
BRIEF=$FM_HOME/data/t1/brief.md
spawn() { run "$FM/fm-spawn.sh" t1 "$P" --yolo off --harness claude --mode "$1"; }

run "$FM/fm-brief.sh" t1 demo
[ "$RC" != 0 ] && [ ! -e "$BRIEF" ]
observe brief-1 $? "c1" "A brief for a change was asked for without a delivery mode. The script refused and wrote no brief." \
  "exit status: $RC" "$(line '^error')"

run "$FM/fm-brief.sh" t1 demo --mode direct-PR
spawn direct-PR; unfilled=$RC unfilled_says=$(line '^error')
sed -i "s/{TASK}/Captain: paint it/; s/{FIRSTMATE_SPEC}/one coat/" "$BRIEF"
spawn direct-PR; label=$RC label_says=$(line '^error')
sed -i "s/Captain: paint it/paint it/" "$BRIEF"
[ "$unfilled" != 0 ] && [ "$label" != 0 ] && [ ! -e "$S/t1.meta" ]
observe brief-2 $? "c2" "A brief with its blanks unfilled, and one whose intent began with a label for the captain, were both refused at the start of the worker." \
  "$unfilled_says" "$label_says"

spawn local-only
[ "$RC" != 0 ] && [ ! -e "$S/t1.meta" ]
observe brief-3 $? "c3" "A brief written for one delivery mode was started with another. The script refused." "$(line '^error')"

cp "$BRIEF" "$TOP/whole"
awk '/^# Rules/ { skip = 1 } /^# Definition of done/ { skip = 0 } !skip' "$TOP/whole" > "$BRIEF"
spawn direct-PR
launched=$FM_HOME/data/t1/launch-brief.md
[ "$RC" = 0 ] && [ -e "$S/t1.meta" ] && grep -q 'Report status by appending' "$TOP/whole" \
  && ! grep -q 'Report status by appending\|needs-decision' "$launched" && ! grep -qi 'warning' "$TOP/log"
observe brief-4 $? "c5" "The sections with the rules, on the inbox and on project memory were cut out of a brief. With them went the path of the status file, the general rule on reporting, the rule to ask with needs-decision and what not to touch. The worker was started all the same and the script did not warn." \
  "exit status: $RC" "lines in the brief as generated: $(wc -l < "$TOP/whole"), as started: $(wc -l < "$BRIEF")" \
  "lines with the general rule on reporting, in the brief as generated: $(grep -c 'Report status by appending' "$TOP/whole"), in what the worker got: $(grep -c 'Report status by appending' "$launched")"
head -1 "$launched" | grep -q '^# Current worker role contract' && grep -q "t1.inbox" "$launched"
observe brief-5 $? "c5" "What the worker got began with the role contract that the start adds, and that part names the worker's inbox." \
  "$(head -1 "$launched")" "$(grep -m1 't1.inbox' "$launched" | clean)"

sleep 1
run "$FM/fm-send.sh" t1 'use blue paint, two coats'
sleep 1
[ "$RC" = 0 ] && grep -q 'two coats' "$S/t1.inbox/001.msg" && ! grep -q 'two coats' "$HOME/typed" && grep -q 'Firstmate instruction waiting' "$HOME/typed"
observe bell-1 $? "c23" "A message to a running worker became a file in its inbox. Only the fixed line that says to look there was typed into its terminal." \
  "in the file: $(tail -1 "$S/t1.inbox/001.msg")" "typed: $(tail -1 "$HOME/typed" | clean)"

# --- done, and cleaning up ---------------------------------------------------------------
W=$(sed -n 's/^worktree=//p' "$S/t1.meta")
git -C "$W" switch -q -c fm/t1
echo work > "$W/work"
git -C "$W" add work && git -C "$W" commit -q -m work
echo 'done [at=1]: PR https://github.com/a/b/pull/1' > "$S/t1.status"
gen=$(sed -n 's/^busy_gen=//p' "$S/t1.meta")
run "$FM/fm-busy-event.sh" apply "$S" t1 idle --gen "$gen" --source claude-hook --event stop
run "$FM/fm-crew-state.sh" t1
before=$(line '^state')
grep -q 'state: blocked' "$TOP/log" && grep -q 'unreachable outside the worker copy' "$TOP/log"
observe done-1 $? "c30" "A worker reported done while its commit was only in its own copy. The script that says how a task stands called it blocked." "$before"
run "$FM/fm-teardown.sh" t1
[ "$RC" != 0 ] && [ -e "$W" ] && [ -z "$(git -C "$W" status --porcelain)" ] && grep -q 'REFUSED' "$TOP/log"
observe clean-2 $? "c9" "Cleaning up a copy that had nothing uncommitted, but a commit that was on no remote and not merged, was refused." "$(line 'REFUSED')"
git -C "$W" push -q origin fm/t1
run "$FM/fm-crew-state.sh" t1
grep -q 'state: done' "$TOP/log"
observe done-2 $? "c30" "After the branch was pushed, the same line counted as done." "$(line '^state')"
echo left > "$W/left"
run "$FM/fm-teardown.sh" t1
[ "$RC" != 0 ] && [ -e "$W/left" ] && grep -q 'REFUSED' "$TOP/log"
observe clean-1 $? "c9" "Cleaning up a copy with an uncommitted file was refused and the file was still there." "$(line 'REFUSED')"

run "$FM/fm-brief.sh" s1 demo --scout
sed -i "s/{TASK}/look/; s/{FIRSTMATE_SPEC}/quick/" "$FM_HOME/data/s1/brief.md"
run "$FM/fm-spawn.sh" s1 "$P" --scout --harness claude
echo 'done: found it' > "$S/s1.status"
run "$FM/fm-teardown.sh" s1
missing=$RC missing_says=$(line 'REFUSED')
: > "$FM_HOME/data/s1/report.md"
printf '%s\n' '## In flight' '' '- [ ] s1 - look' '' '## Queued' '' '## Done' > "$FM_HOME/data/backlog.md"
export PATH=$TOP/backlog:$PATH
run "$FM/fm-teardown.sh" s1
ungated=$RC ungated_says=$(line 'REFUSED')
[ "$missing" != 0 ] && [ "$ungated" != 0 ] && [ -e "$S/s1.meta" ]
observe report-1 $? "c33" "An investigation could not be cleaned up without a report, nor with one until its open questions had been listed." \
  "$missing_says" "$ungated_says"
run "$FM/fm-captain-hold.sh" complete s1 --none
listed=$RC
run "$FM/fm-teardown.sh" s1
[ "$listed" = 0 ] && [ "$RC" = 0 ] && [ ! -e "$S/s1.meta" ]
observe report-2 $? "c33" "With an empty report, and the first mate's word that it left nothing to ask, the cleanup went through." \
  "bytes in the report: $(wc -c < "$FM_HOME/data/s1/report.md")" "exit status: $RC" "$(line 'teardown s1')"
PATH=${PATH#"$TOP/backlog:"}

# --- status lines and decisions -------------------------------------------------------
new_home words
seen= unseen=
for words in 'done: ok' 'parked: waiting' 'needs decision: a or b' 'I have finished' 'DONE - all good' 'working: x'; do
  if lib fm-classify-lib.sh status_is_captain_relevant "$words"; then seen="$seen[$words] "; else unseen="$unseen[$words] "; fi
done
[ "$seen" = '[done: ok] [parked: waiting] ' ]
observe words-1 $? "c11" "Six status lines were given to the function that says whether a line must be seen. A made-up status word counted; a known one without its hyphen or its colon did not." \
  "must be seen: $seen" "not by themselves: $unseen"
echo kind=ship > "$S/a.meta"
echo kind=secondmate > "$S/b.meta"
echo 'needs-decision [at=<epoch>]: pick A or B' > "$S/a.status"
stamp=$(open_decisions "$S/a.status")
[ "$stamp" = 'default needs-decision pick A or B' ]
observe words-2 $? "c11 c12" "A line whose time was never filled in still opened its question." "written: $(cat "$S/a.status")" "open: $stamp"
for task in a b; do printf '%s\n' 'needs-decision [key=paint] [at=1]: pick A or B' 'done [at=2]: all built' > "$S/$task.status"; done
worker=$(open_decisions "$S/a.status") mate=$(open_decisions "$S/b.status")
[ -z "$worker" ]
observe decide-1 $? "c17" "A worker asked a question and later wrote done. The question was no longer open, though nobody had answered it." \
  "written: $(tr '\n' '|' < "$S/a.status")" "still open: '$worker'"
[ -n "$worker" ]
observe promise-1 $? "c16" "The promise was that a question stays open when its worker later writes done. For the worker it did not hold." \
  "still open for the worker: '$worker'" "still open for a secondmate that wrote the same: '$mate'"
[ "$mate" = 'paint needs-decision pick A or B' ]
observe decide-2 $? "c17" "The same two lines from a secondmate left the question open." "still open: $mate"
printf '%s\n' 'needs-decision: blue or red' 'needs-decision: one coat or two' > "$S/a.status"
twice=$(open_decisions "$S/a.status")
[ "$twice" = 'default needs-decision one coat or two' ]
observe decide-3 $? "c19" "Of two questions asked without a key only the second was still open." "still open: $twice"
echo 'needs-decision [key=two words]: blue or red' > "$S/a.status"
spaced=$(open_decisions "$S/a.status")
[ -z "$spaced" ]
observe decide-4 $? "c19" "A question whose key held a space opened nothing." "written: $(cat "$S/a.status")" "still open: '$spaced'"

# --- messages to a worker ---------------------------------------------------------------
new_home send
git init -q -b main "$FM_HOME/projects/demo"
git -C "$FM_HOME/projects/demo" commit -q --allow-empty -m base
printf '%s\n' "project=$FM_HOME/projects/demo" "worktree=$FM_HOME/projects/demo" mode=local-only yolo=off kind=ship \
  harness=claude branch=fm/t1 window=none:1 > "$S/t1.meta"
echo 'needs-decision [key=api] [at=1]: REST or RPC' > "$S/t1.status"
run "$FM/fm-send.sh" t1 ''
empty=$RC empty_says=$(line '^error')
run env -u FM_HOME "$FM/fm-send.sh" t1 hello
[ "$empty" != 0 ] && [ "$RC" != 0 ] && [ ! -e "$S/t1.inbox" ]
observe send-1 $? "c24" "An empty message, and a message sent without saying which home, were refused and nothing was stored." \
  "$empty_says" "$(line '^error')"
run "$FM/fm-send.sh" t1 --resolve-key nope 'use REST'
[ "$RC" != 0 ] && [ ! -e "$S/t1.inbox" ]
observe send-2 $? "c20" "An answer that named a question nobody had asked was refused and not sent." "$(line '^error')"
run "$FM/fm-send.sh" t1 --resolve-key api 'use REST'
[ "$RC" = 0 ] && grep -q 'use REST' "$S/t1.inbox/001.msg" && grep -q '^resolved \[key=api\]' "$S/t1.status" && [ -z "$(open_decisions "$S/t1.status")" ]
observe send-3 $? "c21 c23" "An answer to an open question was stored and the question closed at once. The message was still unread, and the worker had no terminal it could have been told in." \
  "exit status: $RC" "unread: $(cd "$S/t1.inbox" && echo *.msg)" "written by the script: $(tail -1 "$S/t1.status")"

due() { lib fm-task-inbox-lib.sh fm_task_inbox_due_action "$S" t1 | clean | sed 's#<tmp>/send/state/##g'; }
message=$S/t1.inbox/001.msg
new=$(due)
touch -d '5 minutes ago' "$message"
old=$(due)
for _ in 1 2 3; do lib fm-task-inbox-lib.sh fm_task_inbox_record_ring "$S" t1 "$message"; done
given_up=$(due)
[ "$new" = quiet ] && [ "${old%% *}" = ring ] && [ "${given_up%% *}" = escalate ]
observe inbox-1 $? "c27" "The step due for an unread message was nothing at first, another ring when it was five minutes old, and raising it with the first mate after three recorded rings." \
  "new: $new" "five minutes old: $old" "after three rings: $given_up"
mv "$message" "$S/t1.inbox/handled/"
after=$(due)
[ "$after" = quiet ]
observe inbox-2 $? "c26" "The message was moved to handled/ by this script, without anyone reading it. Nothing more was due." "after the move: $after"

# --- what the helper may do -----------------------------------------------------------------
echo 'needs-decision [key=two] [at=1]: one or two' >> "$S/t1.status"
refused=
helper() { run env FM_SUPERVISION_ACTOR=branch "$@"; refused="$refused$(line 'the supervision branch never performs this action' | sed 's/ - .*//')|"; }
helper "$FM/fm-merge-local.sh" t1; landed=$RC
helper "$FM/fm-pr-merge.sh" t1 https://github.com/a/b/pull/1; merged=$RC
helper "$FM/fm-spawn.sh" t9 "$FM_HOME/projects/demo" --mode local-only --yolo off --harness claude; spawned=$RC
helper "$FM/fm-send.sh" t1 --resolve-key two 'take two'; answered=$RC
[ "$landed$merged$spawned$answered" = 6666 ] && [ "$(tr '|' '\n' <<< "$refused" | grep -c refused)" = 4 ]
observe helper-1 $? "c50" "The helper tried to land a branch, merge a pull request, start a worker and answer a question by its key. Each was refused because of who was asking." \
  "exit statuses: $landed $merged $spawned $answered" "$refused"
helper "$FM/fm-send.sh" t1 'Answer to your question: take two'
[ "$RC" = 0 ] && grep -rq 'take two' "$S/t1.inbox" && [ -n "$(open_decisions "$S/t1.status")" ]
observe helper-2 $? "c51" "The same answer sent by the helper as an ordinary message reached the worker's inbox. Only the record of the question stayed open." \
  "exit status: $RC" "in the inbox: $(tail -1 "$S"/t1.inbox/*.msg)" "still open: $(open_decisions "$S/t1.status")"
! grep -rq 'take two' "$S/t1.inbox"
observe promise-2 $? "c52" "The helper is told that its limits are enforced, and that it never answers a decision while the captain is present. As an ordinary message the answer went out." \
  "answer given by key, exit status: $answered" "answer given as a message, exit status: $RC"
run env FM_SUPERVISION_ACTOR=robot "$FM/fm-send.sh" t1 hello
[ "$RC" = 6 ]
observe helper-3 $? "c49" "A caller that named itself something else was refused." "exit status: $RC" "$(line '^error')"

sleep 300 & HOLDER=$!
echo "$HOLDER" > "$S/.lock"
run env FM_SUPERVISION_ACTOR=branch FM_LEASE_HOLDER_PID="$HOLDER" "$FM/fm-lease.sh" claim t1
claimed=$RC
run "$FM/fm-send.sh" t1 'hello'
held=$RC held_says=$(line '^error')
kill "$HOLDER"; wait "$HOLDER" 2>/dev/null
run "$FM/fm-send.sh" t1 'hello'
[ "$claimed" = 0 ] && [ "$held" = 6 ] && [ "$RC" = 0 ]
observe lease-1 $? "c53" "While the helper held a task, the first mate's message to it was refused. When the session that held it had ended, the message went through." \
  "$held_says" "exit status after the session ended: $RC"

# --- the helper's report --------------------------------------------------------------------
new_home report
report() { run env FM_SUPERVISION_ACTOR="$1" FM_BRANCH_REPORT_TURN="$2" "$FM/fm-branch-report.sh" --verdict routine --task "$3" --summary "$4"; }
printf '%s\n' turn=T1 tasks=t1 unscoped=0 rows=1 posture=attended wake=x > "$S/.supervision-host-turn"
report main T1 t1 ok; as_main=$RC
report branch T0 t1 ok; late=$RC
report branch T1 t2 ok; other=$RC
[ "$as_main$late$other" = 333 ]
observe outcome-1 $? "c55" "A report from the first mate, one from an earlier turn and one on another task were refused." \
  "exit statuses: $as_main $late $other" "$(line 'refused')"
report branch T1 t1 'the worker goes on'; first=$RC
report branch T1 t1 'the worker goes on'
count=$("$FM/fm-branch-outcome.sh" list | grep -c 'the worker goes on')
[ "$first$RC" = 00 ] && [ "$count" = 2 ]
observe outcome-2 $? "c56" "The same report made twice for one event was recorded twice." "records: $count"

# --- the queue of events ------------------------------------------------------------------
new_home wake
append() { lib fm-wake-lib.sh fm_wake_append "$@"; }
append gossip t1 x 2> "$TOP/log"; RC=$?
[ "$RC" != 0 ] && [ ! -s "$S/.wake-queue" ]
observe wake-1 $? "c43" "An event of an unknown kind was refused and not queued." "$(line 'invalid')"
append signal t1 'signal: t1 done'
run "$FM/fm-wake-drain.sh"; first=$(line 't1 done')
run "$FM/fm-wake-drain.sh"; again=$(line 't1 done')
generation=$(sed -n 's/.*--recovery-generation //p' "$TOP/log" | head -1)
[ -n "$first" ] && [ -n "$again" ]
observe wake-2 $? "c45" "An event that was read but not acknowledged was shown again at the next reading, with the command that acknowledges it." \
  "$(line 'WAKE_ACK_REQUIRED' | sed "s/$generation/<generation>/")"
run "$FM/fm-wake-drain.sh" --ack-through 1 --recovery-generation wrong
[ "$RC" = 0 ] && [ ! -s "$S/.wake-queue" ]
observe wake-3 $? "c46" "An acknowledgement with a wrong generation still removed the event. The script only said to read the queue once more." \
  "exit status: $RC" "events left: $(wc -l < "$S/.wake-queue")" "$(line 'acknowledged')"
append signal t2 'signal: t2 blocked'
run "$FM/fm-wake-drain.sh"
fresh=$(sed -n 's/.*--recovery-generation //p' "$TOP/log" | head -1) row=$(sed -n 's/.*--ack-through \([0-9]*\).*/\1/p' "$TOP/log" | head -1)
append signal t3 'signal: t3 blocked'
run "$FM/fm-wake-drain.sh" --ack-through "$((row + 1))" --recovery-generation "$fresh"
[ "$RC" = 0 ] && [ -n "$fresh" ] && [ ! -s "$S/.wake-queue" ]
observe wake-4 $? "c47" "One event was read, and a second came in. An acknowledgement with the right mark and a number one too high removed both, though the second had never been shown." \
  "exit status: $RC" "events left: $(wc -l < "$S/.wake-queue")" "text of the second event in what the script printed: $(grep -c 't3 blocked' "$TOP/log")"

new_home passed
echo kind=ship > "$S/t1.meta"
echo 'needs decision: MIT or Apache' > "$S/t1.status"
lib fm-wake-lib.sh fm_wake_status_mark_current "$S" "$S/t1.status"
append signal t1.turn-ended 'signal: t1 ended its turn'
append stale firstmate:fm-t1 'stale: firstmate:fm-t1'
run "$FM/fm-wake-drain.sh"
stopped=$(grep -c 'ended its turn\|stale: firstmate' "$TOP/log") asked=$(grep -c 'MIT or Apache' "$TOP/log")
echo 'done: added MIT' >> "$S/t1.status"
append signal t1.status 'signal: t1.status'
run "$FM/fm-wake-drain.sh"
[ "$stopped" = 2 ] && [ "$asked" = 0 ] && grep -q 'MIT or Apache' "$TOP/log"
observe wake-5 $? "c13" "A question with its hyphen missing was marked as the watcher marks a line that it passes over. The events that the worker had ended its turn and stood still were shown without it. It was shown together with the worker's next line." \
  "events shown when it stopped: $stopped, times the question was shown with them: $asked" "after the next line: $(line 'MIT or Apache')"

# --- a question to a secondmate -----------------------------------------------------------
new_home mate
mkdir -p "$TOP/m1/state"
printf '%s\n' "home=$TOP/m1" "worktree=$TOP/m1" "project=$TOP/m1" kind=secondmate mode=secondmate yolo=off \
  window=none:2 harness=claude > "$S/m1.meta"
run "$FM/fm-send.sh" m1 'check the audit'
corr=$(ls "$S/pending-replies" | head -1)
phase() { sed -n 's/^phase=//p' "$S/pending-replies/$corr"; }
grep -q "^\[fm-from-firstmate\].*corr=$corr" "$S/m1.inbox/001.msg" && [ "$(phase)" = awaiting_report ]
observe ask-1 $? "c35" "A question to a secondmate was stored with a mark that says who sent it and a token, and a record of the expected answer was kept under that token." \
  "in the message: $(tail -1 "$S/m1.inbox/001.msg" | clean | sed "s/$corr/<token>/")" "state of the record: $(phase)"
printf '#!/bin/sh\nprintf "%%s\\n" "$2" >> %s\n' "$TOP/asked" > "$TOP/hook"
chmod +x "$TOP/hook"
start=$(date +%s)
# tick <seconds after the question> <busy|idle>: one look by the watcher at the open question
tick() {
  FM_PENDING_REPLY_SEND_HOOK=$TOP/hook FM_PENDING_REPLY_NOW=$((start + $1)) \
    lib fm-pending-reply-lib.sh fm_pending_reply_tick_one "$S" "$corr" "$2" "$TOP/m1" > "$TOP/log" 2>&1
}
echo 'done [at=1]: audit is clean' >> "$S/m1.status"
echo "done [at=1]: corr=$corr audit is clean" > "$S/other.status"
tick 1 busy; tick 2 idle; tick 60 idle
[ "$(phase)" = awaiting_report ]
observe ask-2 $? "c37" "An answer without the token, and one with the token in another task's file, left the question open." \
  "$(head -1 "$S/m1.status")" "state of the record: $(phase)"
tick 130 idle
reminded=$(wc -l < "$TOP/asked")
tick 131 busy; tick 132 idle; tick 300 idle; tick 900 idle; tick 9000 idle
raised=$(grep -c 'pending-reply-missed' "$S/m1.status")
[ "$reminded" = 1 ] && [ "$(wc -l < "$TOP/asked")" = 1 ] && [ "$raised" = 1 ]
observe ask-3 $? "c38" "Without an answer the secondmate was asked once more, and after that turn the matter was raised once with the first mate. Hours later nothing had been added." \
  "asked again: $(head -1 "$TOP/asked" | clean | sed "s/$corr/<token>/g" | cut -c1-160)" "reminders: $(wc -l < "$TOP/asked"), times raised: $raised"
echo "working: corr=$corr still thinking" >> "$S/m1.status"
tick 9001 idle
[ "$(phase)" = resolved ] && [ -z "$(open_decisions "$S/m1.status")" ]
observe ask-4 $? "c39" "A line that said the work was still going on, with the token in it, settled the question." \
  "working: corr=<token> still thinking" "state of the record: $(phase)"

rm "$S/m1.inbox"/*.msg
before=$(wc -l < "$TOP/asked")
run "$FM/fm-send.sh" m1 'check the stores'
corr=$(ls -t "$S/pending-replies" | head -1)
start=$(date +%s)
state=$(phase)
echo "working: corr=$corr still thinking" >> "$S/m1.status"
tick 1 busy; tick 2 idle; tick 130 idle; tick 900 idle; tick 9000 idle
[ "$state" = awaiting_report ] && [ "$(phase)" = resolved ] && [ "$(wc -l < "$TOP/asked")" = "$before" ] && ! grep -q "pending-reply-id=$corr" "$S/m1.status"
observe ask-5 $? "c39" "A second question got only such a line. In the hours after the secondmate's turn no reminder was sent and nothing was raised." \
  "state of the record: $state, then $(phase)" "reminders for this question: $(($(wc -l < "$TOP/asked") - before))"

# --- hooks of the agent's own tool ------------------------------------------------------------
new_home hooks
H=$FM
bash_call() { jq -cn --arg c "$1" '{session_id: "s", tool_name: "Bash", tool_input: {command: $c}}'; }
tool_call() { jq -cn --arg t "$1" '{session_id: "s", tool_name: $t}'; }
hook() { RC=0; printf '%s' "$2" | "$H/$1" --claude > "$TOP/log" 2>&1 || RC=$?; }
hook fm-arm-pretool-check.sh "$(bash_call 'bin/fm-watch-arm.sh &')"; background=$RC says=$(grep -o '\[watcher-background\][^"]*' "$TOP/log" | cut -c1-200)
hook fm-arm-pretool-check.sh "$(bash_call 'bin/fm-watch-arm.sh')"
[ "$background" = 2 ] && [ "$RC" = 0 ]
observe hook-1 $? "c59" "Starting the watcher in the background of a shell was denied, and starting it plainly was let through." "$says" "exit statuses: $background and $RC"
hook fm-cd-pretool-check.sh "$(bash_call 'cd projects/demo && git status')"; moved=$RC
hook fm-cd-pretool-check.sh "$(bash_call '(cd projects/demo && git status)')"; inside=$RC
hook fm-cd-pretool-check.sh "$(bash_call 'echo x > projects/demo/file')"; wrote=$RC
hook fm-arm-pretool-check.sh "$(bash_call 'echo x > projects/demo/file')"
[ "$moved" = 2 ] && [ "$inside$wrote$RC" = 000 ]
observe hook-2 $? "c60 c64" "Moving the first mate's shell into a project was denied. Writing a file in that project was let through by both hooks that look at shell commands." \
  "cd projects/demo && git status: $moved" "(cd projects/demo && git status): $inside" "echo x > projects/demo/file: $wrote and $RC"
results=
for tool in Task TaskCreate mcp__x__spawn_agent Helper; do hook fm-subagent-pretool-check.sh "$(tool_call "$tool")"; results="$results$tool:$RC "; done
[ "$results" = 'Task:2 TaskCreate:0 mcp__x__spawn_agent:0 Helper:0 ' ]
observe hook-3 $? "c61" "Of four tool names the hook against helpers of the agent's own tool denied the one with a listed word in it. It let through the one for the agent's own list, the one from an outside server and a name without such a word." "$results"
hook fm-turnend-guard.sh '{"session_id":"s","stop_hook_active":false}'; idle=$RC
echo kind=ship > "$S/t1.meta"
hook fm-turnend-guard.sh '{"session_id":"s","stop_hook_active":false}'
[ "$idle" = 0 ] && [ "$RC" = 2 ]
observe hook-4 $? "c62" "With a task under way and no watcher the first mate's turn was not let end. With no task it was." "$(line 'TURN WOULD')" "$(line 'in flight, but')"
hook fm-arm-pretool-check.sh 'not json fm-watch-arm.sh &'; garbled=$RC
mkdir "$TOP/nonode"
for program in bash env cat jq git dirname sed tr grep; do ln -s "$(command -v $program)" "$TOP/nonode/$program"; done
call=$(bash_call 'bin/fm-watch-arm.sh &')
PATH=$TOP/nonode hook fm-arm-pretool-check.sh "$call"; without=$RC
hook fm-cd-pretool-check.sh 'not json cd projects/demo'
[ "$garbled$without$RC" = 000 ]
observe hook-5 $? "c63" "The same background start was let through when the program node was missing. Garbled input that named the watcher was let through too, and so was garbled input to the hook on directory changes." "exit statuses: $garbled, $without and $RC"
git -C "$TOP/fm" worktree add -q --detach "$TOP/copy"
H=$TOP/copy/bin
hook fm-subagent-pretool-check.sh "$(tool_call Task)"; helpers=$RC
hook fm-cd-pretool-check.sh "$(bash_call 'cd projects/demo && git status')"; moved=$RC
H=$FM
hook fm-cd-pretool-check.sh "$(bash_call 'cd projects/demo && git status')"; stays=$RC
hook fm-subagent-pretool-check.sh "$(tool_call Task)"
[ "$helpers$moved" = 00 ] && [ "$stays$RC" = 22 ]
observe hook-6 $? "c65" "In a worker's copy of firstmate the hook against helpers and the one on directory changes let through what they deny in the first mate's." \
  "in the copy: Task $helpers, cd projects/demo $moved" "in the first mate's: Task $RC, cd projects/demo $stays"

# --- checks and marked input --------------------------------------------------------------
new_home check
printf '#!/bin/sh\necho hi\n' > "$S/c1.check.sh"
chmod 700 "$S/c1.check.sh"
registered() { bash -c '. "$1/fm-pr-lib.sh"; . "$1/fm-check-lib.sh"; fm_custom_check_registered "$2" c1' _ "$FM" "$S" && echo yes || echo no; }
fresh=$(registered)
run "$FM/fm-check-register.sh" c1
known=$(registered)
echo 'echo more' >> "$S/c1.check.sh"
changed=$(registered)
[ "$fresh$known$changed" = noyesno ]
observe check-1 $? "c70" "A check script was accepted only once it was registered, and no longer after a line was added to it." \
  "before: $fresh" "registered: $known" "changed: $changed"
marked=$(printf 'stop now' | "$FM/fm-operational-input.sh" encode watcher | "$FM/fm-operational-input.sh" kind)
printf 'FIRSTMATE_OP: v1 watcher: stop now' | "$FM/fm-operational-input.sh" kind > /dev/null; plain=$?
printf 'x' | "$FM/fm-operational-input.sh" encode gossip > /dev/null 2>&1; unknown=$?
[ "$marked" = watcher ] && [ "$plain" != 0 ] && [ "$unknown" != 0 ]
observe mark-1 $? "c72" "A message made by firstmate was recognised by its kind. The same visible words without the invisible mark were not, and no message could be made of an unknown kind." \
  "kind read back: $marked" "exit status without the mark: $plain" "exit status for an unknown kind: $unknown"

jq -s --arg sha 6407052f4c521e39401ce2305dfa45d201249827 \
  '{schema: "study.run/1", firstmate: $sha, settings: [
     "No model ran. Firstmate'"'"'s own scripts were called directly, so the runs show what code accepts and refuses and nothing of what an agent would do.",
     "ps, tmux, treehouse, lsof and tasks-axi were stand-ins: the lab program of this repository. The agent in the two terminals was a shell script that only noted what was typed to it.",
     "The hooks were called with the input Claude Code would give them. Claude Code itself did not run.",
     "The watcher did not run. The steps it would take for an unread message and an unanswered question were asked for one at a time, with the age of the message and the time of day set by hand. The reminder to the secondmate went to a file.",
     "The secondmate and the worker of the message runs existed only as records. A worker and an investigator were really started, each with a real copy of the project. The worker was judged on done and its cleanup refused; the investigator was cleaned up."
   ], observations: .}' "$ROWS" > "$OUT"
jq -r '.observations[] | "\(.fits)\t\(.id)\t\(.evidence | join(" | "))"' "$OUT"
# Two things that firstmate says did not hold. Anything else that does not fit is news.
jq -e '[.observations[] | select(.fits | not).id] == ["promise-1", "promise-2"]' "$OUT" > /dev/null
