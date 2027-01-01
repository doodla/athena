# Sourced by scripts.sh and holds.sh with their arguments: <firstmate source> <record file>.
# Makes a throwaway copy of firstmate and gives the helpers that run it and note what happens.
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

