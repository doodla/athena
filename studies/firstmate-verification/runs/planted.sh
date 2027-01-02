#!/usr/bin/env bash
# Plants faults in copies of firstmate and records which of them firstmate's own tests notice.
# Usage: planted.sh <firstmate source> <record file> <the lab program>
# Needs what scripts.sh needs. Takes several minutes, because it runs the 44 test scripts that firstmate's runner
# picks for a change to its instructions, once with the faults and once without.
set -u
unset FM_HOME FM_STATE_OVERRIDE FM_DATA_OVERRIDE FM_CONFIG_OVERRIDE FM_ROOT_OVERRIDE FM_SUPERVISION_ACTOR FM_LIVE TMUX CLAUDECODE NO_MISTAKES_GATE

SRC=$(cd "$1" && pwd) OUT=$2 LAB=$(realpath "$3")
TOP=$(mktemp -d)
trap 'rm -rf "$TOP"' EXIT
export GIT_AUTHOR_NAME=study GIT_AUTHOR_EMAIL=study@example.invalid
export GIT_COMMITTER_NAME=study GIT_COMMITTER_EMAIL=study@example.invalid
mkdir "$TOP/stubs" "$TOP/tmp"
export TMPDIR=$TOP/tmp
ln -s "$LAB" "$TOP/stubs/ps"
export PATH=$TOP/stubs:$PATH
for copy in plain words code; do
  cp -r "$SRC" "$TOP/$copy"
  git init -q -b main "$TOP/$copy"
  git -C "$TOP/$copy" add -A && git -C "$TOP/$copy" commit -q -m base
done

# Three rules on checking, taken out of the words that agents read
drop() { sed -i "/$2/d" "$TOP/words/$1"; }
drop AGENTS.md '^Never merge a red PR'
drop .agents/skills/diagnostic-reasoning/SKILL.md '^Seek disconfirming evidence'
drop .agents/skills/ship-landing/SKILL.md '^Tear down a ship task only after landing is confirmed'
dropped=$(git -C "$TOP/words" diff | grep -c '^-[^-]')
elsewhere=$(grep -rlE 'Never merge a red PR|Seek disconfirming evidence|only after landing is confirmed' "$SRC/tests" | wc -l)

# One fault in code: a failed check counts as green. The test of that rule is run alone, because its file takes minutes.
sed -i 's/or .conclusion == "SKIPPED"/& or .conclusion == "FAILURE"/' "$TOP/code/bin/fm-pr-merge.sh"
changed=$(git -C "$TOP/code" diff | grep '^+[^+]' | head -1 | sed 's/^+ *//')
rule=test_github_red_checks_refuse_and_allow_red_waives_named
one() {
  sed -E '/^test_[a-z0-9_]+( .*)?$/d' "$TOP/$1/tests/fm-pr-merge.test.sh" > "$TOP/$1/tests/one.test.sh"
  # The case starts with a list of open work, which cannot be read without tasks-axi. So that list is taken away.
  cat >> "$TOP/$1/tests/one.test.sh" <<'E'
eval "$(declare -f make_case | sed '1s/make_case/whole_case/')"
make_case() { local dir; dir=$(whole_case "$@"); rm "$dir/home/data/backlog.md"; echo "$dir"; }
E
  echo "$rule" >> "$TOP/$1/tests/one.test.sh"
  bash "$TOP/$1/tests/one.test.sh" > "$TOP/one.$1" 2>&1
  echo $? > "$TOP/one.$1.rc"
}

cd "$TOP/words" && mapfile -t picked < <(bin/fm-test-run.sh --list --changed --base HEAD)
each() { # <copy>: runs every picked test script, two at a time, and keeps how it ended
  cd "$TOP/$1" || return
  printf '%s\n' "${picked[@]}" | xargs -P2 -I{} bash -c 'said=$(bash {} 2>&1 < /dev/null); code=$?; [[ $said != skip:* ]] || code=skipped; echo "{} $code"' | sort > "$TOP/$1.status"
}
one code & one plain & wait
each plain & each words & wait
# A script that ends otherwise in the two copies is run again in both, alone, before it counts.
for script in $(diff "$TOP/plain.status" "$TOP/words.status" | sed -n 's/^> \(.*\) .*/\1/p'); do
  for copy in plain words; do
    cd "$TOP/$copy" && { said=$(bash "$script" 2>&1 < /dev/null); code=$?; [[ $said != skip:* ]] || code=skipped; sed -i "s#^$script .*#$script $code#" "$TOP/$copy.status"; }
  done
done
noticed=$(diff "$TOP/plain.status" "$TOP/words.status" | sed -n 's/^> //p')
passed=$(grep -c ' 0$' "$TOP/plain.status") skipped=$(grep -c ' skipped$' "$TOP/plain.status")

observations=$(
  jq -n --arg at "$(date -u +%FT%TZ)" --arg changed "$changed" --arg with "$(grep -m1 '^not ok' "$TOP/one.code")" --arg without "$(grep -m1 '^ok' "$TOP/one.plain")" \
    --argjson fits "$([ -n "$changed" ] && [ "$(cat "$TOP/one.plain.rc")" = 0 ] && [ "$(cat "$TOP/one.code.rc")" != 0 ] && echo true || echo false)" \
    '{id: "fault-1", at: $at, claims: ["c52"], what: "The merge script was changed so that a failed check counts as green. Firstmate'"'"'s own test for that rule failed. Without the change it passed.", evidence: ["changed line: " + $changed, "with the change: " + $with, "without it: " + $without], fits: $fits}'
  jq -n --arg at "$(date -u +%FT%TZ)" --arg n "${#picked[@]}" --arg passed "$passed" --arg skipped "$skipped" --arg noticed "${noticed:-none}" --arg elsewhere "$elsewhere" --arg dropped "$dropped" \
    --argjson fits "$([ "$dropped" = 3 ] && [ "${#picked[@]}" = 44 ] && [ -z "$noticed" ] && [ "$elsewhere" = 0 ] && echo true || echo false)" \
    '{id: "fault-2", at: $at, claims: ["c53"], what: "Three rules on checking were deleted from the instructions: never merge a red pull request, look for evidence against an explanation, clean up only after landing is confirmed. The runner picked test scripts for the change. Each ended the same way with the rules and without them. Those that fail or skip themselves here in both cases could not have noticed.", evidence: ["lines deleted: " + $dropped, "test scripts picked: " + $n + ", of which " + $passed + " pass here without the deletion, and " + $skipped + " skip themselves", "scripts that ended otherwise after it: " + $noticed, "test files that hold the words of one of the rules: " + $elsewhere], fits: $fits}'
)
jq -s --arg sha 6407052f4c521e39401ce2305dfa45d201249827 \
  '{schema: "study.run/1", firstmate: $sha, settings: [
     "No model ran. Firstmate'"'"'s own test scripts were run on changed copies of its source.",
     "Some test scripts fail or skip themselves here with or without the change, because tasks-axi, ShellCheck and other programs are missing. They cannot show whether they would notice it. A script that ended differently in the two copies would have been run again alone in both before it counted.",
     "The case of the merge test was run without its list of open work, because tasks-axi is needed to read one. The pipeline and CI of firstmate did not run."
   ], observations: .}' <<< "$observations" > "$OUT"
jq -r '.observations[] | "\(.fits)\t\(.id)\t\(.evidence | join(" | "))"' "$OUT"
grep -v ' 0$' "$TOP/plain.status" >&2
jq -e 'all(.observations[]; .fits)' "$OUT" > /dev/null
