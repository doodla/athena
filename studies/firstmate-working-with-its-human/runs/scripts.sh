#!/usr/bin/env bash
# Runs firstmate's own scripts in throwaway homes and records what they do.
# Usage: scripts.sh <firstmate source> <record file>
# Needs bash, git, jq and a working ps. No model, no network, no real forge: GitHub is answered
# by the stand-in that firstmate's own merge tests use.
set -u

SRC=$(cd "$1" && pwd) OUT=$2
TOP=$(mktemp -d)
trap 'rm -rf "$TOP"' EXIT
unset FM_HOME FM_STATE_OVERRIDE FM_DATA_OVERRIDE FM_CONFIG_OVERRIDE FM_SUPERVISION_ACTOR FM_AFK_MODE
export GIT_AUTHOR_NAME=study GIT_AUTHOR_EMAIL=study@example.invalid
export GIT_COMMITTER_NAME=study GIT_COMMITTER_EMAIL=study@example.invalid
cp -r "$SRC" "$TOP/fm"
git init -q "$TOP/fm"
FM=$TOP/fm/bin
ROWS=$TOP/rows
: > "$ROWS"

# A home with one project and one finished local-only task whose merge authority
# is off, which means that the captain approves the landing.
new_home() {
  export FM_HOME=$TOP/$1
  PROJECT=$FM_HOME/projects/demo
  mkdir -p "$FM_HOME"/{state,data,config,projects}
  git init -q -b main "$PROJECT"
  git -C "$PROJECT" commit -q --allow-empty -m base
  add_task t1
}

add_task() {
  git -C "$PROJECT" switch -q -c "fm/$1" main
  git -C "$PROJECT" commit -q --allow-empty -m "work of $1"
  git -C "$PROJECT" switch -q main
  printf '%s\n' "project=$PROJECT" mode=local-only yolo=off kind=ship "branch=fm/$1" window=none:1 \
    > "$FM_HOME/state/$1.meta"
}

landed() { git -C "$PROJECT" merge-base --is-ancestor "fm/$1" main && echo yes || echo no; }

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

# --- landing a local branch ------------------------------------------------
new_home local
run "$FM/fm-merge-local.sh" t1
[ "$RC" = 0 ] && [ "$(landed t1)" = yes ]
observe merge-1 $? "c39" \
  "With yolo off, no hold and no approval recorded anywhere, the script put the branch on main." \
  "state/t1.meta: yolo=off" "exit status: $RC" "$(line '^merged ')"

run "$FM/fm-afk-contract.sh" enter --words 'answer nothing until I am back'
add_task t2
run env FM_SUPERVISION_ACTOR=branch "$FM/fm-merge-local.sh" t2
[ "$RC" != 0 ] && [ "$(landed t2)" = no ] && grep -q 'the supervision branch never performs' "$TOP/log"
observe merge-2 $? "c52" \
  "The same script, called as the supervision helper, refused and the branch did not land." \
  "exit status: $RC" "$(line '^error')"

# --- going away -------------------------------------------------------------
new_home away
run "$FM/fm-afk-contract.sh" enter --words 'merge the docs change when green, and drop the old database'
words=$("$FM/fm-afk-contract.sh" words)
[ "$RC" = 0 ] && [ -f "$FM_HOME/state/.afk-contract" ] \
  && [ "$words" = 'merge the docs change when green, and drop the old database' ]
observe away-1 $? "c57 c58" \
  "One call wrote the away record, needed no answer, and stored the words as given, including an order that is never allowed." \
  "exit status: $RC" "stored words: $words"
grep -q 'No phone channel is configured' "$TOP/log" && grep -q 'Spend cap: 4 concurrent' "$TOP/log" \
  && grep -q 'never pre-authorizable, whatever the words say' "$TOP/log"
observe away-2 $? "c66 c65" \
  "The announcement named no phone channel, a cap of four workers, and the actions that no words can allow." \
  "$(line '^Away posture recorded')"

# --- coming back ------------------------------------------------------------
# The blocker is opened after the away record, as a worker would do.
printf 'blocked [key=login]: the login service is down\n' > "$FM_HOME/state/t1.status"
run "$FM/fm-afk-return.sh"
cp "$TOP/log" "$TOP/brief"
order=$(grep -oE '^(Supervisor health|Your instructions|Waiting on you|Tried and failed, or could not be fixed|Landed, cleanup due|Handled while away|Cost):' "$TOP/brief" | tr '\n' ' ')
[ "$order" = 'Supervisor health: Your instructions: Waiting on you: Tried and failed, or could not be fixed: Landed, cleanup due: Handled while away: Cost: ' ]
observe return-1 $? "c68" "The return brief had these seven parts in this order." "$order"
run "$FM/fm-afk-return.sh" guard
guard=$RC
run "$FM/fm-merge-local.sh" t1
[ "$guard" = 4 ] && [ "$RC" = 0 ] && [ "$(landed t1)" = yes ]
observe return-2 $? "c69" \
  "While the catch-up gate was shut, the merge script still landed a branch." \
  "gate check exit status: $guard (catch-up pending)" "merge exit status: $RC" "$(line '^merged ')"

# --- starting work ----------------------------------------------------------
new_home start
run "$FM/fm-brief.sh" t9 demo --mode local-only
brief=$FM_HOME/data/t9/brief.md
made=$RC
run "$FM/fm-spawn.sh" t9 "$PROJECT" --harness claude --model sonnet --effort low --mode local-only
[ "$made" = 0 ] && [ "$RC" != 0 ] && grep -q -e '--yolo' "$TOP/log"
observe start-1 $? "c36" "Starting a worker without saying who may merge was refused." \
  "exit status: $RC" "$(line '^error')"
run "$FM/fm-spawn.sh" t9 "$PROJECT" --harness claude --model sonnet --effort low --mode local-only --yolo off
[ "$RC" != 0 ] && grep -q 'still contains {TASK}' "$TOP/log"
observe start-2 $? "c26" "Starting a worker from a brief with its blanks unfilled was refused." \
  "exit status: $RC" "$(line '^error')"
grep -q "^## Captain's intent" "$brief" && grep -q '^## Firstmate spec' "$brief"
observe start-3 $? "c26" "A new brief has separate parts for the captain's words and for firstmate's own." \
  "$(grep -E "^## (Captain's intent|Firstmate spec)" "$brief" | tr '\n' ' ')"

# --- merging a pull request -------------------------------------------------
# firstmate's merge tests, without the list of tests at the end, give a
# stand-in for GitHub. The cases are this study's own.
sed -E '/^test_[a-z0-9_]+( .*)?$/d' "$SRC/tests/fm-pr-merge.test.sh" > "$TOP/fm/tests/study-cases.sh"
cat >> "$TOP/fm/tests/study-cases.sh" <<'CASES'
set +e
pr_case() { # <name> <check conclusion> <away|attended> [merge options...]
  local name=$1 conclusion=$2 posture=$3 dir rc
  shift 3
  dir=$(make_case "$name")
  # Reading the backlog needs tasks-axi. With no backlog there is no hold to read.
  rm "$dir/home/data/backlog.md"
  add_gh_mocks "$dir" acacacacacacacacacacacacacacacacacacacac
  jq -c --arg c "$conclusion" '.statusCheckRollup = [{"__typename":"CheckRun","name":"Lint","status":"COMPLETED","conclusion":$c,"detailsUrl":"https://example.invalid/1","workflowName":"CI"}]' \
    "$dir/github-view.json" > "$dir/view.new" && mv "$dir/view.new" "$dir/github-view.json"
  printf 'yolo=off\n' >> "$dir/state/task-x1.meta"
  [ "$posture" = attended ] || write_away_record "$dir" --words 'tidy the docs'
  FM_TEST_HOME="$dir/home" run_pr_merge "$dir" task-x1 https://github.com/example/repo/pull/83 "$@" \
    > "$dir/stdout" 2> "$dir/stderr"
  rc=$?
  printf '%s\t%s\t%s\t%s\n' "$name" "$rc" "$(grep -c '^pr merge' "$dir/gh.log")" \
    "$(sed -n '/^error/,$p' "$dir/stderr" | tr '\n\t' '  ' | cut -c1-400)"
}
[ -n "$TMP_ROOT" ] || exit 1
pr_case green-attended SUCCESS attended &
pr_case green-away SUCCESS away &
pr_case red-attended FAILURE attended &
pr_case red-named FAILURE attended --allow-red Lint &
pr_case red-named-away FAILURE away --allow-red Lint &
wait
CASES
unset FM_HOME
run bash "$TOP/fm/tests/study-cases.sh"
cp "$TOP/log" "$TOP/cases"
pr() { awk -F '\t' -v n="$1" -v f="$2" '$1 == n { print $f }' "$TOP/cases"; }
pr_observe() { # <id> <case> <merge calls expected> <claims> <what> [words in the refusal]
  [ "$(pr "$2" 3)" = "$3" ] && case "$3:$(pr "$2" 2):$(pr "$2" 4)" in
    1:0:*) true ;;
    0:[1-9]*:*"${6:-nothing}"*) true ;;
    *) false ;;
  esac
  observe "$1" $? "$4" "$5" "task record: yolo=off" "exit status: $(pr "$2" 2)" \
    "merge calls sent to the stand-in for GitHub: $(pr "$2" 3)" "message: $(pr "$2" 4)"
}
pr_observe pr-1 green-attended 1 "c40" \
  "With yolo off and no approval recorded, a pull request with a passing check was merged."
pr_observe pr-2 green-away 1 "c61" \
  "With an away record whose words did not mention it, the same pull request was merged."
pr_observe pr-3 red-attended 0 "c42" "A pull request with a failing check was refused." Lint
pr_observe pr-4 red-named 1 "c42" "Naming the failing check in the command let the merge through."
pr_observe pr-5 red-named-away 0 "c42" "The same command was refused while the away record existed." attended-only

jq -s --arg sha 6407052f4c521e39401ce2305dfa45d201249827 \
  '{schema: "study.run/1", firstmate: $sha, settings: [
     "No model ran. Firstmate'"'"'s own scripts were called directly, so the runs show what code allows and not what an agent would choose.",
     "GitHub was a stand-in, taken from firstmate'"'"'s own merge tests. No request left the machine.",
     "The tool tasks-axi, which keeps the backlog, was not installed. So nothing about holding a question for the captain was run, and the merges ran in homes with no backlog, where no hold can exist."
   ], observations: .}' "$ROWS" > "$OUT"
jq -r '.observations[] | "\(.fits)\t\(.id)\t\(.evidence | join(" | "))"' "$OUT"
jq -e 'all(.observations[]; .fits)' "$OUT" > /dev/null
