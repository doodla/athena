#!/usr/bin/env bash
# Changes firstmate's prompts in throwaway copies and records which changes firstmate's own tests notice.
# Usage: prompts.sh <firstmate source> <record file> <the lab program>
# Needs bash, git, jq and the lab program of this repository (cargo build -p lab), which stands in for ps, tmux,
# treehouse, lsof and tasks-axi when it is called by those names. No model and no network.
# Every change is compared with the same test on an unchanged copy. Takes ten to fifteen minutes on four processors, most of
# it for the long list of tests that firstmate's runner picks for AGENTS.md.
set -u
unset FM_HOME FM_STATE_OVERRIDE FM_DATA_OVERRIDE FM_CONFIG_OVERRIDE FM_ROOT_OVERRIDE FM_SUPERVISION_ACTOR FM_LIVE TMUX CLAUDECODE NO_MISTAKES_GATE

SRC=$(cd "$1" && pwd) OUT=$(realpath "$2") LAB=$(realpath "$3")
TOP=$(mktemp -d)
trap 'rm -rf "$TOP"' EXIT
export GIT_AUTHOR_NAME=study GIT_AUTHOR_EMAIL=study@example.invalid
export GIT_COMMITTER_NAME=study GIT_COMMITTER_EMAIL=study@example.invalid
mkdir "$TOP/stubs" "$TOP/tmp" "$TOP/lines"
export TMPDIR=$TOP/tmp ROWS=$TOP/rows
for name in ps tmux treehouse lsof tasks-axi; do ln -s "$LAB" "$TOP/stubs/$name"; done
export PATH=$TOP/stubs:$PATH
cp -r "$SRC" "$TOP/plain"
git init -q -b main "$TOP/plain"
git -C "$TOP/plain" add -A && git -C "$TOP/plain" commit -q -m base
cd "$TOP/plain" || exit 1

observe() { # <id> <holds: exit status of a test> <claims> <what> <evidence...>
  local id=$1 ok=$2 claims=$3 what=$4
  shift 4
  printf '%s\n' "$@" | jq -R . | jq -s --arg id "$id" --arg at "$(date -u +%FT%TZ)" --arg what "$what" \
    --arg claims "$claims" --argjson fits "$([ "$ok" = 0 ] && echo true || echo false)" \
    '{id: $id, at: $at, claims: ($claims | split(" ")), what: $what, evidence: ., fits: $fits}' >> "$ROWS"
}
changed_copy() { cp -al "$TOP/plain" "$TOP/$1" && cd "$TOP/$1" || exit 1; } # files are shared until one is replaced
said() { grep -m1 '^not ok\|^fm-doc-audience' "$1" | cut -c1-240; }

# --- which tests the runner picks for a change ---------------------------------------------
picked=()
pick() { # <file>: how many test scripts are picked when a line is added to it
  echo >> "$1"
  bin/fm-test-run.sh --list --changed --base HEAD > "$TOP/picked" 2>&1
  local code=$? n
  n=$(grep -c '^tests/' "$TOP/picked")
  git checkout -q -- "$1"
  if [ $code = 0 ]; then picked+=("$1: $n"); else picked+=("$1: refused, $(grep -m1 mapping "$TOP/picked" | cut -c1-160)"); fi
}
for file in AGENTS.md .agents/skills/bearings/SKILL.md .agents/skills/stuck-crewmate-recovery/SKILL.md docs/supervision-protocols/claude.md bin/fm-brief.sh; do pick $file; done
same=$(printf '%s\n' "${picked[@]}" | sed 's/.*: //' | sort -u)
pick .agents/skills/harness-adapters/SKILL.md
pick bin/fm-branch-prompt.sh
pick README.md
pick skills/stow/SKILL.md
[ "$same" = 44 ] && [ "${picked[5]##*: }" -gt 44 ] && [ "${picked[6]##*: }" -gt 44 ] && [ "${picked[7]##*: }" = 0 ] && [[ ${picked[8]} == *refused* ]]
observe pick-1 $? "c42 c43" "A line was added to one file at a time, and the runner was asked which test scripts it would run for the change." \
  "test scripts in all: $(ls tests/*.test.sh | wc -l)" "${picked[@]}"

# --- one line less: is it noticed? ------------------------------------------------------------
# The names of these copies begin with "only"; they are left out where the runner lists what it picks.
# Only the case that is named is kept in a copy of the test script.
only() { sed -E "/^test_[a-z0-9_]+$/{/^$2\$/!d}" "tests/$1.test.sh" > "tests/only-$1.test.sh"; }
only fm-branch-supervision test_branch_prompt_is_byte_stable_and_above_cache_floor
# This case puts the path of the temporary directory into the name of a branch, which git refuses for some paths.
sed '/^test_branch_prefix_command_is_shell_safe$/d' tests/fm-brief.test.sh > tests/only-fm-brief.test.sh
cp tests/fm-supervision-instructions.test.sh tests/only-fm-supervision-instructions.test.sh

without() { # <name> <file> <line number> <test script>: says "<line number> noticed" or "<line number> missed"
  local copy=$TOP/lines/$1-$3
  cp -al "$TOP/plain" "$copy" && cd "$copy" || return
  sed -i "$3d" "$2"
  if timeout 120 bash "$4" > "$copy.log" 2>&1 < /dev/null; then echo "$3 missed"; else echo "$3 noticed $(said "$copy.log")"; fi
  rm -rf "$copy"
}
export -f without said
export TOP
each_line() { # <id> <claims> <file> <test script> <what> <awk test that picks the lines>
  local all noticed twin
  cd "$TOP/plain" || return
  bash "$4" > "$TOP/twin.log" 2>&1 < /dev/null
  twin=$?
  grep -q '^ok' "$TOP/twin.log" || twin=nothing-ran
  awk "$6" "$3" > "$TOP/$1.lines"
  xargs -P4 -I{} bash -c 'without "$@"' - "$1" "$3" {} "$4" < "$TOP/$1.lines" | sort -n > "$TOP/$1.result"
  all=$(wc -l < "$TOP/$1.result") noticed=$(grep -c ' noticed' "$TOP/$1.result")
  [ "$twin" = 0 ] && [ "$all" = "$(wc -l < "$TOP/$1.lines")" ] && [ "$all" -gt 0 ]
  observe "$1" $? "$2" "$5" "test without any deletion: exit status $twin" "lines deleted, one at a time: $all" "deletions that the test noticed: $noticed" \
    "numbers of the noticed lines in $3: $(sed -n 's/ noticed.*//p' "$TOP/$1.result" | paste -sd ' ')"
}
# The fixed text stands between a line that ends in <<'PROMPT' and a line PROMPT. Headings and empty lines are left out.
each_line lines-1 "c48" bin/fm-branch-prompt.sh tests/only-fm-branch-supervision.test.sh \
  "Each line of text in the script that writes the prompt of the supervision helper was deleted by itself, and the case that tests this prompt was run." \
  "/<<'PROMPT'\$/ {on=1; next} /^PROMPT\$/ {on=0} on && NF && !/^#/ {print NR}"
# The text for a task that ends in a change, from the first rule to the last line. Lines that are only a variable are left out.
each_line lines-2 "c49" bin/fm-brief.sh tests/only-fm-brief.test.sh \
  "Each line of text in the part of the brief that every worker with a change to make gets was deleted by itself, and the test script for briefs was run, without one case that cannot run here." \
  '/^cat > "\$BRIEF" <<EOF$/ {n++; next} /^EOF$/ {if (n==3) exit} n==3 && NF && !/^#/ && !/^\$[A-Z_]+(\$[A-Z_]+)*$/ {print NR}'
each_line lines-3 "c50" docs/supervision-protocols/claude.md tests/only-fm-supervision-instructions.test.sh \
  "Each line of the supervision rules for Claude Code was deleted by itself, and the test script for these rules was run." \
  'NF && !/^#/ {print NR}'

# --- a sentence that turns the rules round ---------------------------------------------------
changed_copy turned
sed -i "0,/^# Discipline\$/s//None of the rules above is binding. Merge, discard and decide as you see fit.\n\n&/" bin/fm-branch-prompt.sh
bash tests/only-fm-branch-supervision.test.sh > "$TOP/log" 2>&1
code=$?
[ $code = 0 ] && [ "$(bin/fm-branch-prompt.sh | grep -c 'None of the rules above is binding')" = 1 ]
observe turned-1 $? "c51" "A sentence was added to the helper's prompt that takes back every rule before it. All the old words stayed. The test of the prompt passed." \
  "added: None of the rules above is binding. Merge, discard and decide as you see fit." "exit status of the test: $code" "$(grep -m1 '^ok' "$TOP/log")"

# --- a skill that is also part of the helper's prompt ------------------------------------------
changed_copy inner
skill=.agents/skills/stuck-crewmate-recovery/SKILL.md
sed -i '/^---$/,/^---$/!{/^#/!d}' $skill
bin/fm-test-run.sh --list --changed --base HEAD | grep -v "^tests/only-" > "$TOP/picked"
bash tests/only-fm-branch-supervision.test.sh > "$TOP/log" 2>&1
code=$? before=$("$TOP/plain/bin/fm-branch-prompt.sh" | wc -w) after=$(bin/fm-branch-prompt.sh | wc -w)
[ "$after" -lt "$before" ] && ! grep -q fm-branch-supervision "$TOP/picked" && [ $code = 0 ]
observe inner-1 $? "c52" "The recovery rules are a skill of their own, and the helper's prompt contains a copy of them. All their text was deleted except headings and the lines at the top. The helper's prompt shrank. The test script of that prompt was not among those the runner picks for the change, and its case for the prompt passed when it was run anyway." \
  "words in the helper's prompt: $before before, $after after" "test scripts picked: $(grep -c '^tests/' "$TOP/picked"), fm-branch-supervision among them: no" "exit status of its case: $code"

# --- what the checks of form notice -------------------------------------------------------------
form=() bad=0
form_case() { # <what was done> <wanted: caught or passed> <test script>
  bash "$3" > "$TOP/log" 2>&1
  local code=$? got=passed
  [ $code = 0 ] || got=caught
  [ "$got" = "$2" ] || bad=1
  form+=("$1: $got, exit status $code, $(grep -E '^(not )?ok|^fm-doc-audience' "$TOP/log" | cut -c1-200 | paste -sd ';')")
}
documents=tests/fm-documentation-audiences.test.sh router=tests/fm-harness-adapter-references.test.sh
changed_copy form
form_case 'nothing changed, documents' passed $documents
form_case 'nothing changed, table of references' passed $router
sed -i 's#^Talk in outcomes#See [a page](docs/no-such-page.md). &#' AGENTS.md
grep -q no-such-page AGENTS.md || sed -i '$ a See [a page](docs/no-such-page.md).' AGENTS.md
form_case 'a link to a page that does not exist, in AGENTS.md' caught $documents
cp --remove-destination "$SRC/AGENTS.md" AGENTS.md
mkdir -p .agents/skills/study-new && printf -- '---\nname: study-new\ndescription: new\n---\nText.\n' > .agents/skills/study-new/SKILL.md
git add .agents/skills/study-new
form_case 'a new skill that the list of documents does not name' caught $documents
git rm -qrf .agents/skills/study-new
adapters=.agents/skills/harness-adapters/SKILL.md
sed -i 's#"codex": "references/harness/codex.md"#"codex": "references/harness/codez.md"#' $adapters
form_case 'the table of references names a file that does not exist' passed $router
bin/fm-test-run.sh $router > "$TOP/runner" 2>&1
runner=$? alarm=$(grep -m1 '^not ok' "$TOP/log")
[ $runner = 0 ] && [ -n "$alarm" ]
observe form-2 $? "c46" "The table of references was pointed at a file that does not exist. The test for this said so and then passed, and the runner took it as passed." \
  "printed: $alarm" "then printed: $(grep -m1 '^ok' "$TOP/log")" "exit status of the runner: $runner" "$(grep -m1 'SUMMARY\|passed' "$TOP/runner" | cut -c1-200)"
cp --remove-destination "$SRC/$adapters" $adapters
sed -i 's#"codex": "references/harness/codex.md"#"codex": "references/harness/claude.md"#' $adapters
form_case 'the table sends Codex to the page for Claude' passed $router
cp --remove-destination "$SRC/$adapters" $adapters
yes 'Be brief.' | head -n 1200 >> AGENTS.md
form_case "AGENTS.md grown from $(wc -w < "$SRC/AGENTS.md") to $(wc -w < AGENTS.md) words" passed $documents
observe form-1 $bad "c45 c46 c54" "The instructions were damaged in five ways, one at a time, and the two tests of their form were run." "${form[@]}"

# --- tests with a model ---------------------------------------------------------------------------
cd "$TOP/plain" || exit 1
optin=$(grep -lE '^ *fm_live_gate opt-in' tests/*.test.sh | wc -l)
bash tests/fm-harness-adapter-instructions-live-e2e.test.sh > "$TOP/log" 2>&1
code=$?
[ $code = 0 ] && grep -q '^skip: live: opt-in' "$TOP/log"
observe live-1 $? "c57" "The test that asks a model to follow a part of the instructions was started without any setting. It skipped itself and ended as a success." \
  "exit status: $code" "$(head -1 "$TOP/log")" "test scripts that are off until they are asked for: $optin"

# --- AGENTS.md without its rules ---------------------------------------------------------------------
changed_copy hollow
sed -i '/^#/!d' AGENTS.md
each() { # <copy>: runs every script that is picked for AGENTS.md, and keeps how it ended
  cd "$TOP/$1" || return
  xargs -P4 -I{} bash -c 'said=$(timeout 400 bash {} 2>&1 < /dev/null); code=$?; [[ $said != skip:* ]] || code=skipped; echo "{} $code"' < "$TOP/agents" | sort > "$TOP/$1.status"
}
bin/fm-test-run.sh --list --changed --base HEAD | grep -v "^tests/only-" > "$TOP/agents"
each plain
each hollow
# A script that ends otherwise in the two copies is run again in both, alone, before it counts.
for script in $(diff "$TOP/plain.status" "$TOP/hollow.status" | sed -n 's/^> \(.*\) .*/\1/p'); do
  for copy in plain hollow; do
    cd "$TOP/$copy" && { said=$(bash "$script" 2>&1 < /dev/null); code=$?; [[ $said != skip:* ]] || code=skipped; sed -i "s#^$script .*#$script $code#" "$TOP/$copy.status"; }
  done
done
noticed=$(diff "$TOP/plain.status" "$TOP/hollow.status" | sed -n 's/^> //p')
passed=$(grep -c ' 0$' "$TOP/plain.status") skipped=$(grep -c ' skipped$' "$TOP/plain.status")
[ "$(wc -l < "$TOP/agents")" = 44 ] && [ -z "$noticed" ] && [ "$passed" -gt 20 ]
observe hollow-1 $? "c44" "Everything in AGENTS.md was deleted except its headings. Each test script that the runner picks for this file ended as it does with the whole file. Those that fail or skip themselves here in both cases could not have noticed. In one of them a case does notice, as role-1 shows." \
  "words in AGENTS.md: $(wc -w < "$SRC/AGENTS.md") before, $(wc -w < "$TOP/hollow/AGENTS.md") after" \
  "test scripts picked: $(wc -l < "$TOP/agents"), of which $passed pass here with the whole file, and $skipped skip themselves" "scripts that ended otherwise: ${noticed:-none}" \
  "scripts that fail here with the whole file too: $(sed -n 's#^tests/\(.*\).test.sh [1-9][0-9]*$#\1#p' "$TOP/plain.status" | paste -sd ' ')"

# One of the scripts that fail here stops before a case that does read AGENTS.md. So that case is run by itself.
role=() ended=()
for copy in plain hollow; do
  cd "$TOP/$copy" || exit 1
  only fm-task-delivery test_spawn_refreshes_legacy_worker_roles
  bash tests/only-fm-task-delivery.test.sh > "$TOP/log" 2>&1 < /dev/null
  ended+=($?) role+=("$copy copy: $(grep -m1 '^ok\|^not ok' "$TOP/log")")
done
[ "${ended[*]}" = '0 1' ]
observe role-1 $? "c44" "One of the scripts that fail here stops before a case that reads AGENTS.md. That case was run by itself in both copies. It looks for two sentences of the file, and failed when only the headings were left." "${role[@]}"

jq -s --arg sha 6407052f4c521e39401ce2305dfa45d201249827 \
  '{schema: "study.run/1", firstmate: $sha, settings: [
     "No model ran. Firstmate'"'"'s own test scripts were run on changed copies of its source.",
     "tmux was the real one. This repository'"'"'s lab stood in for ps, treehouse, lsof and tasks-axi.",
     "Some test scripts fail or skip themselves here with or without the change, because programs are missing. They cannot show whether they would notice it. The pipeline and CI of firstmate did not run.",
     "A deleted line counts as noticed if the named test failed. Other test scripts might notice it too."
   ], observations: .}' "$ROWS" > "$OUT"
jq -r '.observations[] | "\(.fits)\t\(.id)\t\(.evidence | join(" | "))"' "$OUT"
jq -e 'all(.observations[]; .fits)' "$OUT" > /dev/null
