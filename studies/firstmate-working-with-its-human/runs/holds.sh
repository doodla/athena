#!/usr/bin/env bash
# Holds a question for the captain, answers it and releases it with firstmate's own scripts, in
# throwaway homes, and records what they do.
# Usage: holds.sh <firstmate source> <record file> [<lab>]
# Needs what scripts.sh needs, perl, and tasks-axi, which keeps the backlog. Without a third argument it is
# the installed one. With this repository's lab (`cargo build -p lab` makes target/debug/lab) the lab
# stands in for it, and for ps, which shows other process numbers than bash does in a nested sandbox.
. "$(dirname "${BASH_SOURCE[0]}")/common.sh"

if [ $# -gt 2 ]; then
  mkdir "$TOP/bin"
  for name in tasks-axi ps; do ln -s "$(realpath "$3")" "$TOP/bin/$name"; done
  PATH=$TOP/bin:$PATH
  BACKLOG="tasks-axi, which keeps the backlog, was not installed. This repository's lab stood in for it. The stand-in was written from what firstmate's scripts and tests expect, so these runs show what firstmate's scripts do and nothing about the real tasks-axi. The lab also stood in for ps, which a nested sandbox needs."
else
  command -v tasks-axi > /dev/null || { echo "tasks-axi is not installed, and no lab was named" >&2; exit 2; }
  BACKLOG="tasks-axi, which keeps the backlog, was the real one, version $(tasks-axi --version)."
fi

# A home as in common.sh, whose one finished task is also in the backlog.
held_home() {
  new_home "$1"
  printf '%s\n' '## In flight' '' '## Queued' '' '## Done' > "$FM_HOME/data/backlog.md"
  axi add t1 'Paint the shed' --kind ship --repo demo
}
axi() { "$FM/fm-tasks-axi.sh" "$@" > /dev/null; }
hold() { "$FM/fm-captain-hold.sh" hold "$@" > /dev/null; }
is_open() { "$FM/fm-captain-hold.sh" open "$1" > /dev/null 2>&1 && echo yes || echo no; }
shown() { "$FM/fm-tasks-axi.sh" show "$1" | sed -n "s/^  $2: //p"; }
words() { printf '%s\n' "$1" > "$TOP/words"; }

# --- holding ----------------------------------------------------------------
held_home hold
question=$'Which colour for the shed?\n(a) red (cheap)\n(b) blue'
run "$FM/fm-captain-hold.sh" hold colour --title 'Colour of the shed' --repo demo --reason "$question"
reason=$(shown colour hold_reason)
[ "$RC" = 0 ] && [ "$(is_open colour)" = yes ] && [ "$(shown colour state)" = queued ] \
  && [ "$(jq -r . <<< "$reason")" = "$question" ]
observe hold-1 $? "c89" \
  "A question with no task of its own became a task in the backlog, held for the captain, and its two options read back from the reason unchanged." \
  "exit status: $RC" "state: $(shown colour state)" "hold_kind: $(shown colour hold_kind)" "hold_reason: $reason"

hold t1 --reason 'Land the shed?'
run "$FM/fm-merge-local.sh" t1
[ "$RC" = 1 ] && [ "$(landed t1)" = no ] && grep -q 'still held for the captain' "$TOP/log"
observe hold-2 $? "c39 c41" "The script that lands a local branch refused a held task." \
  "exit status: $RC" "$(line '^error')"

# --- answering --------------------------------------------------------------
refusals=()
refused=0
try() { # <what was given> <answer options...>
  local what=$1
  shift
  run "$FM/fm-captain-hold.sh" answer colour "$@"
  [ "$RC" != 0 ] && [ "$(is_open colour)" = yes ] || refused=1
  refusals+=("$what: exit status $RC, $(line .)")
}
try 'no file'
: > "$TOP/words"
try 'an empty file' --decision-file "$TOP/words"
head -c 8193 /dev/zero | tr '\0' x > "$TOP/words"
try '8193 bytes' --decision-file "$TOP/words"
observe answer-1 $refused "c92" \
  "An answer without a file, with an empty one and with one of 8193 bytes was refused, and the question stayed open." \
  "${refusals[@]}"

words 'The neighbour painted it already.'
run "$FM/fm-captain-hold.sh" reconcile close colour --evidence-file "$TOP/words"
[ "$RC" != 0 ] && [ "$(is_open colour)" = yes ] && grep -q 'no pending board-created reconcile request' "$TOP/log"
observe answer-2 $? "c92" \
  "Closing the question on evidence was refused, because the captain had not asked for a check on the board." \
  "exit status: $RC" "$(line .)"

words 'Blue, but not on the door.'
run "$FM/fm-captain-hold.sh" answer colour --decision-file "$TOP/words"
body=$(shown colour body)
[ "$RC" = 0 ] && [ "$(shown colour state)" = "done" ] && grep -q 'Blue, but not on the door\.' <<< "$body"
observe answer-3 $? "c92" "An answer closed the question, and the words are in the task as given." \
  "exit status: $RC" "$(line .)" "state: $(shown colour state)" "body: $body"

hold roof --title 'Kind of roof' --repo demo --reason 'Tiles or tin?'
printf 'roof\ttin\n' > "$TOP/keyed"
RC=0
"$FM/fm-captain-hold.sh" answers --source chat < "$TOP/keyed" > "$TOP/log" 2>&1 || RC=$?
body=$(shown roof body)
[ "$RC" = 0 ] && [ "$(shown roof state)" = "done" ] && grep -q 'Answer: tin' <<< "$body"
observe answer-4 $? "c92" "The command for answers from chat closed a question from one line with its name and the answer. No file was given." \
  "exit status: $RC" "$(line '^closed')" "state: $(shown roof state)" "body: $body"

# --- releasing --------------------------------------------------------------
words 'Yes, land it.'
run "$FM/fm-captain-hold.sh" answer t1 --decision-file "$TOP/words" --release
released=$(line .) state=$(shown t1 state) open=$(is_open t1)
run "$FM/fm-merge-local.sh" t1
[ "$released" = 'released: t1' ] && [ "$state" = queued ] && [ "$open" = no ] && [ "$RC" = 0 ] && [ "$(landed t1)" = yes ]
observe release-1 $? "c39 c41" \
  "An answer with the option to release lifted the hold and left the task open. The same branch then landed." \
  "$released" "state: $state" "held for the captain: $open" "merge exit status: $RC" "$(line '^merged ')"

held_home no
hold t1 --reason 'Land the shed?'
words 'No, do not land it.'
run "$FM/fm-captain-hold.sh" answer t1 --decision-file "$TOP/words" --release
released=$(line .)
run "$FM/fm-merge-local.sh" t1
[ "$released" = 'released: t1' ] && [ "$RC" = 0 ] && [ "$(landed t1)" = yes ]
observe release-2 $? "c41 c92" \
  "An answer that said no, given with the option to release, lifted the hold as well, and the branch landed. The script did not read the words." \
  "words: $(cat "$TOP/words")" "$released" "merge exit status: $RC" "$(line '^merged ')"

held_home closed
hold t1 --reason 'Land the shed?'
run "$FM/fm-captain-hold.sh" answer t1 --decision-file "$TOP/words"
answered=$(line .) state=$(shown t1 state)
run "$FM/fm-merge-local.sh" t1
[ "$answered" = 'answered: t1' ] && [ "$state" = "done" ] && [ "$RC" = 0 ] && [ "$(landed t1)" = yes ]
observe release-4 $? "c41 c92" \
  "The same no without the option to release closed the task. A closed task does not count as held, so its branch landed." \
  "words: $(cat "$TOP/words")" "$answered" "state: $state" "merge exit status: $RC" "$(line '^merged ')"

held_home bare
hold t1 --reason 'Land the shed?'
run "$FM/fm-tasks-axi.sh" unhold t1
lifted=$RC body=$(shown t1 body)
run "$FM/fm-merge-local.sh" t1
[ "$lifted" = 0 ] && ! grep -q 'Resolution recorded' <<< "$body" && [ "$RC" = 0 ] && [ "$(landed t1)" = yes ]
observe release-3 $? "c41" \
  "The hold was lifted with firstmate's general backlog command, with no answer recorded, and the branch landed." \
  "unhold exit status: $lifted" "body: $body" "merge exit status: $RC" "$(line '^merged ')"

# --- two records that disagree ----------------------------------------------
held_home differ
hold colour --title 'Colour of the shed' --repo demo --reason 'Red or blue?'
printf '%s\n' 'needs-decision [key=colour]: red or blue?' 'resolved [key=colour]: blue' > "$FM_HOME/state/t1.status"
run "$FM/fm-wake-drain.sh"
[ "$(is_open colour)" = yes ] && grep -q '^RECORD DIVERGENCE (answered in the status log' "$TOP/log"
observe differ-1 $? "c98" \
  "A worker's status said that the question was answered while the backlog still held it. Reading the queue showed this, and the question stayed open." \
  "$(line '^RECORD DIVERGENCE (')" "$(line '^colour ')" "held for the captain: $(is_open colour)"

# --- pull requests ----------------------------------------------------------
# GitHub is the stand-in of firstmate's merge tests, as in scripts.sh.
sed -E '/^test_[a-z0-9_]+( .*)?$/d' "$SRC/tests/fm-pr-merge.test.sh" > "$TOP/fm/tests/study-holds.sh"
cat >> "$TOP/fm/tests/study-holds.sh" <<'CASES'
set +e
[ -n "$TMP_ROOT" ] || exit 1
pr_case() { # <attended|away>
  local dir hold=$ROOT/bin/fm-captain-hold.sh
  dir=$(make_case "$1")
  export FM_HOME=$dir/home FM_STATE_OVERRIDE=$dir/state FM_TEST_HOME=$dir/home
  add_gh_mocks "$dir" acacacacacacacacacacacacacacacacacacacac
  jq -c '.statusCheckRollup = [{"__typename":"CheckRun","name":"Lint","status":"COMPLETED","conclusion":"SUCCESS","detailsUrl":"https://example.invalid/1","workflowName":"CI"}]' \
    "$dir/github-view.json" > "$dir/view.new" && mv "$dir/view.new" "$dir/github-view.json"
  printf 'yolo=off\n' >> "$dir/state/task-x1.meta"
  "$hold" hold task-x1 --title 'Paint the shed' --repo demo --reason 'Merge it?' > /dev/null
  [ "$1" = attended ] || write_away_record "$dir" --words 'merge the shed when green'
  attempt "$1" held
  echo 'Yes, merge it.' > "$dir/words"
  "$hold" answer task-x1 --decision-file "$dir/words" --release > /dev/null
  attempt "$1" released
}
attempt() { # <posture> <held|released>: one line with the exit status, the merges sent, the refusal and the away words
  local rc
  : > "$dir/gh.log"
  run_pr_merge "$dir" task-x1 https://github.com/example/repo/pull/83 > "$dir/stdout" 2> "$dir/stderr"
  rc=$?
  printf '%s-%s\t%s\t%s\t%s\t%s\n' "$1" "$2" "$rc" "$(grep -c '^pr merge' "$dir/gh.log")" \
    "$(grep '^error' "$dir/stderr" | tr '\n\t' '  ' | cut -c1-400)" "$("$ROOT/bin/fm-afk-contract.sh" words 2> /dev/null)"
}
(pr_case attended) &
(pr_case away) &
wait
CASES
unset FM_HOME
run bash "$TOP/fm/tests/study-holds.sh"
cp "$TOP/log" "$TOP/cases"
pr() { awk -F '\t' -v n="$1" -v f="$2" '$1 == n { print $f }' "$TOP/cases"; }
pr_observe() { # <id> <posture> <claims> <what> <away words>
  local held=$2-held free=$2-released
  [ "$(pr "$held" 2)" = 1 ] && [ "$(pr "$held" 3)" = 0 ] && [[ "$(pr "$held" 4)" == *'still held for the captain'* ]] \
    && [ "$(pr "$free" 2)" = 0 ] && [ "$(pr "$free" 3)" = 1 ] \
    && [ "$(pr "$held" 5)" = "$5" ] && [ "$(pr "$free" 5)" = "$5" ]
  observe "$1" $? "$3" "$4" \
    "held: exit status $(pr "$held" 2), merge calls sent to the stand-in for GitHub: $(pr "$held" 3)" "$(pr "$held" 4)" \
    "released: exit status $(pr "$free" 2), merge calls sent to the stand-in for GitHub: $(pr "$free" 3)" \
    "words in the away record at both attempts: $(pr "$free" 5)"
}
pr_observe hold-3 attended "c40 c41" \
  "A pull request with a passing check was not merged while its task was held, and was merged after the release." ""
pr_observe hold-4 away "c61" \
  "While the captain was away the same happened, although their parting words asked for the merge." \
  "merge the shed when green"

jq -s --arg sha 6407052f4c521e39401ce2305dfa45d201249827 --arg backlog "$BACKLOG" \
  '{schema: "study.run/1", firstmate: $sha, settings: [
     "No model ran. Firstmate'"'"'s own scripts were called directly, so the runs show what code allows and not what an agent would choose. The captain'"'"'s words were written by the study.",
     $backlog,
     "GitHub was a stand-in, taken from firstmate'"'"'s own merge tests. No request left the machine."
   ], observations: .}' "$ROWS" > "$OUT"
jq -r '.observations[] | "\(.fits)\t\(.id)\t\(.evidence | join(" | "))"' "$OUT"
jq -e 'all(.observations[]; .fits)' "$OUT" > /dev/null
