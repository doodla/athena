#!/usr/bin/env bash
# Runs firstmate's own scripts in throwaway homes and records what they do with memory.
# Usage: scripts.sh <firstmate source> <record file>
# Needs bash, git, jq, perl and a working ps. No model and no network.
set -u

SRC=$(cd "$1" && pwd) OUT=$2
TOP=$(mktemp -d)
trap 'chmod -R u+w "$TOP"; rm -rf "$TOP"' EXIT
unset FM_HOME FM_STATE_OVERRIDE FM_DATA_OVERRIDE FM_CONFIG_OVERRIDE FM_ROOT_OVERRIDE FM_SUPERVISION_ACTOR
export GIT_AUTHOR_NAME=study GIT_AUTHOR_EMAIL=study@example.invalid
export GIT_COMMITTER_NAME=study GIT_COMMITTER_EMAIL=study@example.invalid
cp -r "$SRC" "$TOP/fm"
git init -q -b main "$TOP/fm"
git -C "$TOP/fm" add -A && git -C "$TOP/fm" commit -q -m base
FM=$TOP/fm/bin
ROWS=$TOP/rows
: > "$ROWS"

new_home() {
  export FM_HOME=$TOP/$1
  mkdir -p "$FM_HOME"/{state,data,config,projects}
}

# run <command...>: keeps the exit status in RC and both streams in $TOP/log
run() { RC=0; "$@" > "$TOP/log" 2>&1 < /dev/null || RC=$?; }

line() { grep -m1 -e "$1" "$TOP/log" | sed "s#$TOP#<tmp>#g; s/^ *//" | cut -c1-400; }

# observe <id> <holds: exit status of a test> <claims> <what> <evidence...>
observe() {
  local id=$1 ok=$2 claims=$3 what=$4
  shift 4
  printf '%s\n' "$@" | jq -R . | jq -s --arg id "$id" --arg at "$(date -u +%FT%TZ)" --arg what "$what" \
    --arg claims "$claims" --argjson fits "$([ "$ok" = 0 ] && echo true || echo false)" \
    '{id: $id, at: $at, claims: ($claims | split(" ")), what: $what, evidence: ., fits: $fits}' >> "$ROWS"
}

# --- what a new session is given --------------------------------------------
new_home start
echo 7500 > "$FM_HOME/config/startup-memory-budget"
echo 'CAPTAIN-LINE prefers short reports' > "$FM_HOME/data/captain.md"
{
  echo 'STALE-LINE the pool has four slots <!--a:2020-01-01-->'
  for i in $(seq 1 600); do echo "- filler fact number $i, kept to make the file large <!--a:2020-01-01-->"; done
} > "$FM_HOME/data/learnings.md"
echo 'ARCHIVE-LINE retired long ago' > "$FM_HOME/data/memory-archive.md"
run "$FM/fm-startup-memory-budget.sh" report
budget_rc=$RC total=$(line '^total_estimated_tokens') verdict=$(line '^budget_status')
before=$(cat "$FM_HOME"/data/*.md | cksum)
run "$FM/fm-session-start.sh"
cp "$TOP/log" "$TOP/digest"
fillers=$(grep -c 'filler fact number' "$TOP/digest")
grep -q CAPTAIN-LINE "$TOP/digest" && grep -q STALE-LINE "$TOP/digest" && [ "$fillers" = 600 ]
observe start-1 $? "c14 c28" \
  "The start-up report printed the preferences and every entry of a learnings file whose entries were dated 2020." \
  "entries printed: $fillers of 600" "$(grep -m1 STALE-LINE "$TOP/digest")"
[ "$budget_rc" = 0 ] && [ "$verdict" = 'budget_status=over-budget' ] && [ "$fillers" = 600 ]
observe start-2 $? "c34 c35" \
  "With memory over the budget, the measuring script said so and ended normally, and the report still printed all of it." \
  "$total" "effective budget: 7500" "$verdict" "exit status of the measuring script: $budget_rc"
! grep -q ARCHIVE-LINE "$TOP/digest"
observe start-3 $? "c31" "The report did not print the archive file." \
  "lines from data/memory-archive.md in the report: $(grep -c ARCHIVE-LINE "$TOP/digest")"
grep -A3 '^data/captain-shared.md' "$TOP/digest" | grep -q '^ABSENT'
observe start-4 $? "c18" "A memory file that did not exist was printed as ABSENT." \
  "$(grep -A2 '^data/captain-shared.md' "$TOP/digest" | tr '\n' ' ' | sed 's/---*/-/')"
[ "$before" = "$(cat "$FM_HOME"/data/*.md | cksum)" ]
observe start-5 $? "c12 c28" "The start left the memory files and the archive byte for byte as they were." \
  "checksum before and after: $before"
fleet=$(grep -n '^FLEET STATE' "$TOP/digest" | cut -d: -f1) context=$(grep -n '^CONTEXT' "$TOP/digest" | cut -d: -f1)
[ "$fleet" -lt "$context" ]
observe start-6 $? "c15" "Live work was printed before memory." \
  "line of FLEET STATE: $fleet" "line of CONTEXT: $context"

# --- the daily growth check ---------------------------------------------------
new_home growth
echo 7500 > "$FM_HOME/config/startup-memory-budget"
echo 'one fact' > "$FM_HOME/data/learnings.md"
run env FM_STARTUP_GROWTH_NOW=1000000 "$FM/fm-startup-growth-check.sh" check
first=$(cat "$TOP/log")
head -c 3000 /dev/zero | tr '\0' x >> "$FM_HOME/data/learnings.md"
run env FM_STARTUP_GROWTH_NOW=1001000 "$FM/fm-startup-growth-check.sh" check
same_day=$(cat "$TOP/log")
run env FM_STARTUP_GROWTH_NOW=1090000 "$FM/fm-startup-growth-check.sh" check
[ -z "$first$same_day" ] && grep -q 'memory growth data/learnings.md' "$TOP/log"
observe growth-1 $? "c40" \
  "The check was silent at first and again within the same day, and reported the growth after a day." \
  "first check: '$first'" "1000 seconds later, after 3000 bytes more: '$same_day'" "a day later: $(cat "$TOP/log")"

# --- shared preferences for a secondmate ---------------------------------------
new_home primary
MATE=$TOP/mate
mkdir -p "$MATE"/{state,data,config}
SHARED=$FM_HOME/data/captain-shared.md
push() {
  run bash -c '. "$1"; FM_CONFIG_INHERIT_REPORT=$4; export FM_CONFIG_INHERIT_REPORT; : > "$4"; propagate_secondmate_inheritance "$2" "$3"' \
    _ "$FM/fm-config-inherit-lib.sh" "$FM_HOME" "$MATE" "$TOP/report"
}
echo 'plain English only' > "$SHARED"
push
[ "$RC" != 0 ] && [ ! -e "$MATE/data/captain-shared.md" ]
observe shared-1 $? "c49" "A shared file without the required header was not copied." \
  "exit status: $RC" "$(line 'header')"
header='<!-- main-authoritative; read-only in secondmate homes; must not be edited there; send new preferences to the main firstmate by marked status -->'
printf '%s\n' "$header" 'plain English only' > "$SHARED"
echo 'own preference' > "$MATE/data/captain.md"
echo 'own learning' > "$MATE/data/learnings.md"
push
mode=$(stat -c %a "$MATE/data/captain-shared.md")
[ "$RC" = 0 ] && cmp -s "$SHARED" "$MATE/data/captain-shared.md" && [ "$mode" = 444 ] \
  && [ "$(cat "$MATE/data/captain.md" "$MATE/data/learnings.md")" = $'own preference\nown learning' ]
observe shared-2 $? "c48 c53" \
  "The secondmate got a byte-identical copy that is read-only, and its own two files stayed as they were." \
  "mode of the copy: $mode" "report: $(grep captain-shared "$TOP/report" | tr '\t' ' ')"
echo 'and no emoji' >> "$SHARED"
push
[ "$(ls -A "$MATE/data" | grep -c quarantine)" = 0 ] && cmp -s "$SHARED" "$MATE/data/captain-shared.md"
fresh=$?
run bash -c '. "$1"; fm_config_write_reread_instruction "$2" "$3" "$4"' _ "$FM/fm-config-inherit-lib.sh" \
  "$MATE" "$TOP/report" "$MATE/state/reread"
[ "$fresh" = 0 ] && [ "$RC" != 0 ] && [ ! -e "$MATE/state/reread" ]
observe shared-3 $? "c48 c52" \
  "A changed preference replaced the copy, and the function that writes the notice for a running local secondmate wrote none." \
  "report: $(grep captain-shared "$TOP/report" | tr '\t' ' ')" "exit status of the notice function: $RC" "notice file: none"
chmod u+w "$MATE/data/captain-shared.md"
echo 'LOCAL-EDIT' >> "$MATE/data/captain-shared.md"
push
kept=$(grep -l LOCAL-EDIT "$MATE"/data/.captain-shared.md.quarantine.* 2>/dev/null | head -1)
[ -n "$kept" ] && cmp -s "$SHARED" "$MATE/data/captain-shared.md" && ! grep -q LOCAL-EDIT "$SHARED"
observe shared-4 $? "c50" \
  "A local edit was set aside in a dated file, the copy was restored, and the edit did not reach the main home." \
  "$(line '^SECONDMATE_SYNC')"
rm "$SHARED"
push
[ ! -e "$MATE/data/captain-shared.md" ]
observe shared-5 $? "c50" "When the main home's file was removed, the secondmate's copy was set aside and removed." \
  "$(line '^SECONDMATE_SYNC')"

# --- what is left after a task is cleaned up -------------------------------------
new_home done
project=$FM_HOME/projects/demo
git init -q -b main "$project"
git -C "$project" commit -q --allow-empty -m base
git -C "$project" worktree add -q --detach "$TOP/wt" main
mkdir -p "$FM_HOME/data/s1" "$FM_HOME/state/s1.inbox"
echo 'the instructions' > "$FM_HOME/data/s1/brief.md"
echo 'the findings' > "$FM_HOME/data/s1/report.md"
echo 'done: found it' > "$FM_HOME/state/s1.status"
echo 'a message' > "$FM_HOME/state/s1.inbox/001.msg"
printf '%s\n' "project=$project" "worktree=$TOP/wt" kind=scout mode=local-only yolo=off window=none:fm-s1 \
  spawn_gen=g1 > "$FM_HOME/state/s1.meta"
mkdir -p "$TOP/stubs"
printf '#!/bin/sh\n[ "$1" = return ] && exit 0\nexit 1\n' > "$TOP/stubs/treehouse"
printf '#!/bin/sh\necho "no server running on /tmp/none" >&2\nexit 1\n' > "$TOP/stubs/tmux"
chmod +x "$TOP"/stubs/*
run env PATH="$TOP/stubs:$PATH" "$FM/fm-teardown.sh" s1 --force
[ "$RC" = 0 ] && [ -f "$FM_HOME/data/s1/brief.md" ] && [ -f "$FM_HOME/data/s1/report.md" ] \
  && [ ! -e "$FM_HOME/state/s1.meta" ] && [ ! -e "$FM_HOME/state/s1.status" ] && [ ! -e "$FM_HOME/state/s1.inbox" ]
observe cleanup-1 $? "c61 c67" \
  "Cleaning up an investigation removed its record, its event log and its messages, and kept its instructions and report." \
  "exit status: $RC" "data/s1: $(ls "$FM_HOME/data/s1" | tr '\n' ' ')" "state/s1*: $(ls -d "$FM_HOME"/state/s1* 2>/dev/null | wc -l) files"

# --- retiring a secondmate ---------------------------------------------------------
new_home retire
git clone -q "$TOP/fm" "$TOP/retired"
mkdir -p "$TOP/retired"/{state,data,config,projects}
echo m1 > "$TOP/retired/.fm-secondmate-home"
echo 'a hard-won fact' > "$TOP/retired/data/learnings.md"
echo 'an older fact' > "$TOP/retired/data/memory-archive.md"
printf '%s\n' "home=$TOP/retired" "worktree=$TOP/retired" "project=$TOP/retired" kind=secondmate mode=secondmate yolo=off window=none:fm-m1 \
  harness=claude spawn_gen=g1 > "$FM_HOME/state/m1.meta"
echo "- m1 - demo mate (home: $TOP/retired; scope: demo; projects: ; added 2027-01-01)" > "$FM_HOME/data/secondmates.md"
run env PATH="$TOP/stubs:$PATH" "$FM/fm-teardown.sh" m1
[ "$RC" = 0 ] && [ ! -e "$TOP/retired" ] && ! grep -q 'hard-won\|older fact\|learnings\|memory-archive' "$TOP/log" \
  && ! grep -rqs 'hard-won\|older fact' "$FM_HOME"
observe retire-1 $? "c73" \
  "Retiring an idle secondmate, without the discard option, deleted its home with its learnings and archive. The script did not mention them and kept no copy in the main home." \
  "exit status: $RC" "home still there: $([ -e "$TOP/retired" ] && echo yes || echo no)" "$(line 'teardown m1')"

# --- records kept after they were read ------------------------------------------------
new_home kept
run "$FM/fm-branch-outcome.sh" append --task t1 --verdict routine --summary 'nudged the worker'
run "$FM/fm-branch-outcome.sh" mark-read --through 1
run "$FM/fm-branch-outcome.sh" unread
unread=$(wc -l < "$TOP/log")
run "$FM/fm-branch-outcome.sh" list
[ "$unread" = 0 ] && grep -q 'nudged the worker' "$TOP/log"
observe kept-1 $? "c69" "A helper's outcome that had been read was no longer listed as unread, and was still in the log." \
  "unread: $unread" "$(line 'nudged')"
run "$FM/fm-afk-contract.sh" enter --words 'merge the docs change'
run "$FM/fm-afk-contract.sh" archive
[ ! -e "$FM_HOME/state/.afk-contract" ] && grep -rq 'merge the docs change' "$FM_HOME/state/afk-contracts"
observe kept-2 $? "c70" "Ending an absence moved its record, with the captain's words, to an archive directory." \
  "archived as: $(line 'afk-contracts')"

jq -s --arg sha 6407052f4c521e39401ce2305dfa45d201249827 \
  '{schema: "study.run/1", firstmate: $sha, settings: [
     "No model ran. Firstmate'"'"'s own scripts were called directly, so the runs show what code does and nothing of how an agent curates memory.",
     "No agent tool was running, so the start-up script could not take the session lock and ran in its read-only mode. That mode prints the same memory section.",
     "The homes had no backlog and the tool tasks-axi was not installed, so the backlog and its archive were not run.",
     "Treehouse, which manages working copies, was a stand-in that only says yes, and tmux was one that says no server is running. The cleanup of the investigation used the option that skips the checks on its report. The retired secondmate lived in a plain clone and not in a treehouse slot."
   ], observations: .}' "$ROWS" > "$OUT"
jq -r '.observations[] | "\(.fits)\t\(.id)\t\(.evidence | join(" | "))"' "$OUT"
jq -e 'all(.observations[]; .fits)' "$OUT" > /dev/null
