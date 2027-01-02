#!/usr/bin/env bash
# Runs firstmate's own checks in throwaway homes and records what they stop and what they let through.
# Usage: scripts.sh <firstmate source> <record file> <the lab program>
# Needs bash, git, jq and the lab program of this repository (cargo build -p lab), which stands in for ps, tmux,
# treehouse and lsof when it is called by those names. No model and no network.
# The groups share nothing but the copy of firstmate, so they run side by side. Takes well under a minute.
set -u

SRC=$(cd "$1" && pwd) OUT=$2 LAB=$(realpath "$3")
TOP=$(mktemp -d)
trap 'TMUX_TMPDIR=$TOP/sock tmux kill-server 2>/dev/null; sleep 1; rm -rf "$TOP"' EXIT
unset FM_HOME FM_STATE_OVERRIDE FM_DATA_OVERRIDE FM_CONFIG_OVERRIDE FM_ROOT_OVERRIDE FM_SUPERVISION_ACTOR TMUX CLAUDECODE
unset NO_MISTAKES_GATE FM_GATE_REFUSE_BYPASS
export GIT_AUTHOR_NAME=study GIT_AUTHOR_EMAIL=study@example.invalid
export GIT_COMMITTER_NAME=study GIT_COMMITTER_EMAIL=study@example.invalid
cp -r "$SRC" "$TOP/fm"
git init -q -b main "$TOP/fm"
git -C "$TOP/fm" add -A && git -C "$TOP/fm" commit -q -m base
FM=$TOP/fm/bin

mkdir "$TOP/stubs" "$TOP/user" "$TOP/sock" "$TOP/tmp"
export TMPDIR=$TOP/tmp
for name in ps tmux treehouse lsof; do ln -s "$LAB" "$TOP/stubs/$name"; done
cat > "$TOP/stubs/claude" <<'C'
#!/bin/bash
printf 'bypass permissions on\n\n> '
while :; do read -r words && printf '%s\n' "$words" >> "$HOME/typed"; done
C
chmod +x "$TOP/stubs/claude"
export HOME=$TOP/user TMUX_TMPDIR=$TOP/sock SHELL=/bin/bash TERM=xterm-256color
echo "PATH=$TOP/stubs:\$PATH" > "$HOME/.bash_profile"
export PATH=$TOP/stubs:$PATH

# run <command...>: keeps the exit status in RC and both streams in $LOG, which each group has for itself
run() { RC=0; "$@" > "$LOG" 2>&1 < /dev/null || RC=$?; }
clean() { sed "s#$TOP#<tmp>#g; s#/pool/[^/]*/#/pool/<name>/#g; s/^[● ]*//" | cut -c1-600; }
line() { grep -m1 -e "$1" "$LOG" | clean; }

# observe <id> <holds: exit status of a test> <claims> <what> <evidence...>
observe() {
  local id=$1 ok=$2 claims=$3 what=$4
  shift 4
  printf '%s\n' "$@" | jq -R . | jq -s --arg id "$id" --arg at "$(date -u +%FT%TZ)" --arg what "$what" \
    --arg claims "$claims" --argjson fits "$([ "$ok" = 0 ] && echo true || echo false)" \
    '{id: $id, at: $at, claims: ($claims | split(" ")), what: $what, evidence: ., fits: $fits}' >> "$ROWS"
}

# fixtures <test file>: loads the stand-ins of one of firstmate's own test files without running its tests
fixtures() {
  sed -E '/^test_[a-z0-9_]+( .*)?$/d' "$TOP/fm/tests/$1" > "$TOP/fm/tests/study-${1%.test.sh}.sh"
  # shellcheck disable=SC1090
  . "$TOP/fm/tests/study-${1%.test.sh}.sh" > /dev/null
  set +e
  trap - EXIT
}

# --- what a worker is told, how it is started, and what lands without a forge -----------
worker() {
  export FM_HOME=$TOP/work
  mkdir -p "$FM_HOME"/{state,data,config,projects}
  local P=$FM_HOME/projects/demo S=$FM_HOME/state mode
  echo '- demo [no-mistakes] - demo (added 2027-01-01)' > "$FM_HOME/data/projects.md"
  git init -q --bare -b main "$TOP/forge.git"
  git init -q -b main "$P"
  printf '#!/bin/sh\necho run >> "%s"\ngrep -qx blue paint\n' "$TOP/test-ran" > "$P/test.sh"
  echo blue > "$P/paint"
  git -C "$P" add -A && git -C "$P" commit -q -m base
  git -C "$P" remote add origin "$TOP/forge.git"
  git -C "$P" push -q origin main && git -C "$P" remote set-head origin main

  # A brief is told apart by the words in it: to run the project's tests, to look at what CI says, to get a review.
  local words='run [a-z ]*tests\|test suite\|tests pass\|CI \|checks green\|review' found=()
  for mode in direct-PR local-only no-mistakes; do
    run "$FM/fm-brief.sh" "b-$mode" demo --mode "$mode"
    found+=("$mode: $(sed 's/ready for review//' "$FM_HOME/data/b-$mode/brief.md" | grep -ci "$words") lines")
  done
  [ "${found[0]} ${found[1]}" = 'direct-PR: 0 lines local-only: 0 lines' ] \
    && grep -q 'no-mistakes' "$FM_HOME/data/b-no-mistakes/brief.md" && [ "${found[2]}" != 'no-mistakes: 0 lines' ]
  observe brief-1 $? "c8" "Briefs were written for the three ways to deliver. Lines were counted that speak of running tests, of CI or of a review; the words that a pull request must be ready for review were left out. Only the brief for the full pipeline had any. The words on validation in the rules for status lines, which are the same in all three, were not counted." "${found[@]}"

  run "$FM/fm-brief.sh" t1 demo --mode local-only
  sed -i 's/{TASK}/paint it/; s/{FIRSTMATE_SPEC}/one coat/' "$FM_HOME/data/t1/brief.md"
  run "$FM/fm-spawn.sh" t1 "$P" --yolo off --harness claude --mode local-only
  [ "$RC" = 0 ] && [ -e "$S/t1.meta" ] && grep -q '^notice: t1 ships mode=local-only' "$LOG"
  observe lower-1 $? "c7" "The project was registered for the full pipeline. A task in it was started with the least strict way to deliver. The script said so in one line and started the worker." \
    "exit status: $RC" "$(line '^notice')"

  local W
  W=$(sed -n 's/^worktree=//p' "$S/t1.meta")
  git -C "$W" switch -q -c fm/t1
  echo red > "$W/paint"
  git -C "$W" commit -q -am 'paint it'
  (cd "$W" && sh test.sh); local test=$? before
  before=$(wc -l < "$TOP/test-ran")
  echo 'done [at=1]: ready in branch fm/t1' > "$S/t1.status"
  git -C "$P" show-ref -q fm/t1 || git -C "$P" fetch -q "$W" fm/t1:fm/t1
  run "$FM/fm-merge-local.sh" t1
  [ "$test" = 1 ] && [ "$RC" = 0 ] && [ "$(wc -l < "$TOP/test-ran")" = "$before" ] && [ "$(git -C "$P" show main:paint)" = red ] && ! grep -qi 'test\|review' "$LOG"
  observe local-1 $? "c37" "A branch that breaks the project's own test was landed on the main branch. The script did not run the test and said nothing of tests or of a review." \
    "the project's test on the branch: exit status $test" "runs of the test during the merge: $(($(wc -l < "$TOP/test-ran") - before))" "merge exit status: $RC" "$(line '^merged')"
}

# --- merging a pull request ---------------------------------------------------------------
pulls() {
  fixtures fm-pr-merge.test.sh
  local dir head=aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa merges
  hub() { # <name> <rollup entries...>: an open pull request that can be merged, with these checks
    dir=$(make_case "$1")
    rm "$dir/home/data/backlog.md"
    add_gh_mocks "$dir" "$head"
    write_github_rollup_json "$dir" "$head" "${@:2}"
    printf '#!/bin/sh\necho "$*" >> "%s/pipeline.log"\n' "$dir" > "$dir/fakebin/no-mistakes"
    chmod +x "$dir/fakebin/no-mistakes"
  }
  merge() { # <url> [args...]
    export FM_TEST_HOME=$dir/home
    run run_pr_merge "$dir" task-x1 "$@"
    merges=$(cat "$dir/gh.log" "$dir/glab.log" "$dir/tea.log" 2>/dev/null | grep -c '^pr merge\| mr merge \|pulls/[0-9]*/merge\|^pr merge')
  }
  local url=https://github.com/example/repo/pull/83

  hub red "$(check_run lint COMPLETED FAILURE)"
  merge $url
  [ "$RC" != 0 ] && [ "$merges" = 0 ] && grep -q "'lint' is not green" "$LOG"
  observe pull-1 $? "c26" "One check had failed. The script refused and did not call the merge." "exit status: $RC" "$(line "'lint' is not green")"

  hub green "$(check_run lint COMPLETED SUCCESS)"
  merge $url
  [ "$RC" = 0 ] && [ "$merges" = 1 ] && grep -q "^pr merge 83 .*--match-head-commit $head" "$dir/gh.log"
  observe pull-2 $? "c27" "All checks were green. The script merged and tied the merge to the commit it had read." "exit status: $RC" "call: $(grep '^pr merge' "$dir/gh.log")"
  [ "$(sed -n 's/^mode=//p' "$dir/state/task-x1.meta")" = no-mistakes ] && [ ! -e "$dir/pipeline.log" ] && ! grep -qi 'no-mistakes\|pipeline\|validat' "$LOG"
  observe pull-3 $? "c33" "The task of that merge was recorded as one for the full pipeline, and no run of the pipeline existed. A stand-in for the pipeline's program noted every call. The script never called it and did not mention it." \
    "recorded: mode=$(sed -n 's/^mode=//p' "$dir/state/task-x1.meta")" "calls to the pipeline: $(cat "$dir/pipeline.log" 2>/dev/null | wc -l)"

  hub nochecks
  merge $url
  [ "$RC" = 0 ] && [ "$merges" = 1 ] && grep -q 'every unwaived check green' "$LOG"
  observe pull-4 $? "c30" "No check had reported on a GitHub pull request and none was required. The script said that every check was green, and merged." "exit status: $RC" "$(line 'every unwaived check green')"

  hub skipped "$(check_run tests COMPLETED SKIPPED)"
  merge $url
  [ "$RC" = 0 ] && [ "$merges" = 1 ]
  observe pull-5 $? "c29" "The only check had been skipped. The script merged." "exit status: $RC" "$(line 'every unwaived check green')"

  hub changes "$(check_run lint COMPLETED SUCCESS)"
  jq -c '.reviewDecision = "CHANGES_REQUESTED" | .mergeStateStatus = "BLOCKED"' "$dir/github-view.json" > "$dir/v" && mv "$dir/v" "$dir/github-view.json"
  merge $url
  [ "$RC" = 0 ] && [ "$merges" = 1 ] && ! grep -q reviewDecision "$dir/gh.log" && ! grep -qi 'changes.requested\|review\|blocked' "$LOG"
  observe pull-6 $? "c34" "A reviewer had asked for changes. The script did not ask GitHub about reviews. It was told that GitHub held the merge as blocked, did not mention it, and called the merge. Here the stand-in for GitHub accepted it; the real one refuses when its own rules demand a review." \
    "exit status: $RC" "fields asked for: $(grep -o -m1 'state,isDraft[A-Za-z,]*' "$dir/gh.log")"

  hub register "$(check_run lint COMPLETED FAILURE)"
  PR_MERGE=$ROOT/bin/fm-pr-check.sh
  merge $url
  [ "$RC" = 0 ] && grep -qx "pr=$url" "$dir/state/task-x1.meta" && [ -e "$dir/state/task-x1.check.sh" ] && ! grep -qi 'lint\|failed\|red' "$LOG"
  observe ready-1 $? "c23" "A worker's pull request was taken as ready and its watch was set up, though a check had failed. The script did not mention the check." "exit status: $RC" "$(line '^armed')"
  PR_MERGE=$ROOT/bin/fm-pr-merge.sh

  dir=$(make_gitlab_case lab pipeline=null); rm -f "$dir/home/data/backlog.md"
  merge "$MR_URL"; local lab=$RC lab_merges=$merges lab_says; lab_says=$(line 'pipeline status')
  dir=$(make_forgejo_case forge); rm -f "$dir/home/data/backlog.md"
  write_forgejo_status_json "$dir/tea-status.json" total_count=0
  merge "$FJ_URL"
  [ "$lab" != 0 ] && [ "$lab_merges" = 0 ] && grep -q '"none"' <<< "$lab_says" && [ "$RC" != 0 ] && [ -z "$(tea_merge_line "$dir/tea.log")" ] && grep -q '"none"' "$LOG"
  observe pull-7 $? "c31" "The same case on GitLab and on Forgejo, with no pipeline and no check at all. The script refused both." "GitLab: $lab_says" "Forgejo: $(line '"none"')"
}

# --- what the script that says how a task stands makes of the pipeline --------------------
standing() {
  fixtures fm-crew-state.test.sh
  CREW_STATE=$ROOT/bin/fm-crew-state.sh
  local d
  task() { # <name>
    reset_fakes
    d=$(new_case "$1")
    make_repo_on_branch "$d/wt" "fm/$1"
    make_fakebin "$d" > /dev/null
    fm_write_meta "$d/state/$1.meta" "window=fm:fm-$1" "worktree=$d/wt" kind=ship mode=no-mistakes harness=claude "project=$d/wt"
  }
  task nochecks
  FM_FAKE_AXI_STATUS=$(run_ci_monitoring fm/nochecks)
  FM_FAKE_CI_LOGS="no CI checks reported - still monitoring until merged or closed"
  run run_crew_state "$d" nochecks
  grep -q 'state: done.*checks green' "$LOG"
  observe state-1 $? "c24" "The pipeline's own log said that no CI check was reported. The script that says how a task stands gave it as done with its checks green." "the log: $FM_FAKE_CI_LOGS" "$(line state:)"
  task override
  FM_FAKE_AXI_STATUS=$(run_passed_with_override fm/override)
  run run_crew_state "$d" override
  grep -q 'state: done' "$LOG" && ! grep -qi 'override\|lint\|fail' "$LOG"
  observe state-2 $? "c25" "The pipeline passed a change only because somebody overrode a failed check, and gave the reason. The script reported a plain pass." \
    "the pipeline: $(grep outcome <<< "$FM_FAKE_AXI_STATUS"), $(grep ci_override <<< "$FM_FAKE_AXI_STATUS")" "$(line state:)"
  task skips
  FM_FAKE_AXI_STATUS=$(run_passed_with_skips fm/skips)
  run run_crew_state "$d" skips
  grep -q 'state: done.*skipped' "$LOG"
  observe state-3 $? "c25" "When the pipeline had skipped steps the script did say so." "$(line state:)"

  # The first done of a task for the pipeline, and the same done of a faster one
  for mode in no-mistakes direct-PR; do
    task "first-$mode"
    sed -i "s/^mode=.*/mode=$mode/" "$d/state/first-$mode.meta"
    git -C "$d/wt" commit -q --allow-empty -m 'work that no other copy has'
    echo 'done [at=1]: painted' > "$d/state/first-$mode.status"
    (arm_idle_record "$d/state" "first-$mode") > /dev/null 2>&1
    run run_crew_state "$d" "first-$mode"
    printf '%s\n' "$mode: $(line state:)" >> "$TOP/first"
  done
  grep -q '^no-mistakes: state: done' "$TOP/first" && grep -q '^direct-PR: state: blocked' "$TOP/first"
  observe first-1 $? "c22" "A worker reported done while its commit was only in its own copy. For a task of the full pipeline that counted as done. For a faster one it counted as blocked." "$(sed -n 1p "$TOP/first")" "$(sed -n 2p "$TOP/first")"
}

# --- the same question in the list of contributions ---------------------------------------
list() {
  export FM_HOME=$TOP/list
  mkdir -p "$FM_HOME"/{state,data/t1,config}
  local url=https://github.com/a/b/pull/1
  jq -n --arg u $url '{backlog: {records: []}, tasks: [{id: "t1", kind: "ship", pr: {url: $u, head: null}}]}' > "$FM_HOME/in.json"
  jq -n --arg u $url '{schema: "fm-contributions.v1", task: "t1", records: [{url: $u, kind: "pr", checked_at: (now | todate),
    error: null, verdict: null, seen: [], pending: [], notified: [], observation: {state: "open", draft: false,
    head: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", mergeable: "mergeable", can_merge: true, review_decision: "", reviews: [], checks: [], events: []}}]}' > "$FM_HOME/data/t1/contributions.json"
  chmod 600 "$FM_HOME/data/t1/contributions.json"
  run "$FM/fm-contributions.sh" snapshot "$FM_HOME/in.json" --all
  grep -q 'no reported checks; readiness unconfirmed' "$LOG"
  observe list-1 $? "c32" "A pull request with no checks at all was put into firstmate's list of contributions. The list called its readiness unconfirmed." "$(jq -r '.. | .reason? // empty' "$LOG" | head -1)"
}

# --- the reviewer's own limits, and firstmate's own tests ---------------------------------
tests() {
  local script refused=() runner=$FM/fm-test-run.sh
  cd "$TOP/fm" || return
  export FM_HOME=$TOP/gate
  mkdir -p "$FM_HOME"/{state,data,config,projects}
  for script in fm-spawn.sh fm-send.sh fm-teardown.sh; do
    NO_MISTAKES_GATE=1 run "$FM/$script" t1
    refused+=("$script: exit status $RC, $(line 'gate' | cut -c1-120)")
    [ "$RC" != 0 ] && grep -qi 'gate' "$LOG" || refused+=(missed)
  done
  ! printf '%s\n' "${refused[@]}" | grep -qx missed
  observe gate-1 $? "c19" "With the mark that the pipeline puts on its agents, the scripts that start, message and clean up a worker all refused." "${refused[@]}"

  run "$runner" --check-coverage
  [ "$RC" = 0 ] && grep -q 'total=252' "$LOG"
  observe suite-1 $? "c51" "Firstmate's test runner checked that every test script has a place in CI." "$(line total=)"
  local hints
  hints=$(awk '$1 ~ /^tests\/.*\.test\.sh$/ && $2 ~ /^[0-9]+$/ && NF == 2 && !seen[$1]++ { n++; s += $2 } END { printf "%d scripts, %.0f minutes", n, s / 60000 }' "$runner")
  [ "$hints" = '227 scripts, 169 minutes' ]
  observe suite-2 $? "c58" "The times that the runner keeps for its test scripts were added up, each script once." "$hints"
  run "$runner" tests/fm-harness-adapter-instructions-live-e2e.test.sh
  [ "$RC" = 0 ] && grep -q 'skipped_gate=1' "$LOG"
  observe skip-1 $? "c56 c57" "The test that has a model choose reference texts by firstmate's words was run without its switch. It skipped itself, and the run counted as a success." "$(line '^skip')" "$(line 'SUMMARY total')" "exit status: $RC" \
    "test scripts with a switch that is off by default: $(grep -l '^fm_live_gate opt-in' tests/*.test.sh | wc -l)"

  fm_state=$FM_HOME/state
  printf '%s\n' kind=ship mode=no-mistakes "worktree=$TOP/fm" "project=$TOP/fm" spawn_gen=1 > "$fm_state/t1.meta"
  run "$FM/fm-pipeline-spend.sh" record t1
  [ "$RC" = 0 ] && [ ! -e "$FM_HOME/data/pipeline-spend.jsonl" ]
  observe spend-1 $? "c60" "What the pipeline used for a task was to be recorded in a home with no settings. The script ended without an error and wrote no record." "exit status: $RC" "records: $(ls "$FM_HOME/data" | wc -l)" "what it says of itself: $(grep -m1 'Recording is disabled unless' "$FM/fm-pipeline-spend.sh" | clean)"
}

groups='worker pulls standing list tests'
for group in $groups; do
  ROWS=$TOP/rows.$group LOG=$TOP/log.$group
  (ROWS=$ROWS LOG=$LOG; : > "$ROWS"; "$group") 2> "$TOP/err.$group" &
done
wait
for group in $groups; do cat "$TOP/rows.$group"; grep -v '^$' "$TOP/err.$group" >&2; done > "$TOP/rows"

jq -s --arg sha 6407052f4c521e39401ce2305dfa45d201249827 \
  '{schema: "study.run/1", firstmate: $sha, settings: [
     "No model ran. Firstmate'"'"'s own scripts were called directly, so the runs show what code accepts and refuses and nothing of what an agent would do.",
     "GitHub, GitLab, Forgejo and the no-mistakes pipeline were the stand-ins of firstmate'"'"'s own tests. They accept every merge, so a merge here means that firstmate'"'"'s script asked for it.",
     "ps, tmux, treehouse and lsof were the lab program of this repository. The agent in the terminal was a shell script that only noted what was typed to it."
   ], observations: .}' "$TOP/rows" > "$OUT"
jq -r '.observations[] | "\(.fits)\t\(.id)\t\(.evidence | join(" | "))"' "$OUT"
jq -e 'all(.observations[]; .fits) and (.observations | length == 21)' "$OUT" > /dev/null
