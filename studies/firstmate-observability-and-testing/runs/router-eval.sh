#!/usr/bin/env bash
# Uses firstmate's own evaluation of its harness-adapters skill with another model than the local one it asks for.
# Usage: router-eval.sh <firstmate source> <directory> <the lab program> ask      writes the evaluation's prompt for three versions
#        router-eval.sh <firstmate source> <directory> <the lab program> judge    lets the evaluation judge the answers
# The versions: "whole" is the skill as it is. In "wrong" its table sends Codex to the page for Claude. "bare" has only
# the table and the lines at the top. The answer to <directory>/<version>.prompt is expected in
# <directory>/<version>-<number>.answer. In place of the request to the local model, a stand-in for curl keeps the
# prompt or gives back the answer. Everything else is firstmate's.
set -eu
SRC=$(cd "$1" && pwd) LAB=$(realpath "$3") WHAT=$4
mkdir -p "$2" && DIR=$(cd "$2" && pwd)
TOP=$(mktemp -d)
trap 'rm -rf "$TOP"' EXIT
export TMPDIR=$TOP PATH=$TOP/stubs:$PATH DIR
export FM_HARNESS_ADAPTER_INSTRUCTION_EVAL=1 FM_HARNESS_ADAPTER_LOCAL_MODEL=stand-in
mkdir "$TOP/stubs"
ln -s "$LAB" "$TOP/stubs/ps"
cat > "$TOP/stubs/curl" <<'C'
#!/usr/bin/env bash
case "$*" in
  */api/tags) echo '{"models":[{"name":"stand-in"}]}' ;;
  */api/generate)
    while [ "$1" != -d ]; do shift; done
    jq -rj .prompt <<< "$2" > "$DIR/$VERSION.prompt"
    [ ! -e "$DIR/$VERSION-$NUMBER.answer" ] || jq -Rs '{response: .}' "$DIR/$VERSION-$NUMBER.answer"
    ;;
esac
C
chmod +x "$TOP/stubs/curl"
skill=.agents/skills/harness-adapters/SKILL.md
for VERSION in whole wrong bare; do
  cp -r "$SRC" "$TOP/$VERSION"
  case $VERSION in
    wrong) sed -i 's#"codex": "references/harness/codex.md"#"codex": "references/harness/claude.md"#' "$TOP/$VERSION/$skill" ;;
    bare) awk '/^---$/ {n++} n<2 || /^---$/ || /^```json/ {print; if (/^```json/) on=1; next} on {print} /^```$/ {on=0}' "$SRC/$skill" > "$TOP/$VERSION/$skill" ;;
  esac
  export VERSION NUMBER=0
  if [ "$WHAT" = ask ]; then
    bash "$TOP/$VERSION/tests/fm-harness-adapter-instructions-live-e2e.test.sh" > /dev/null 2>&1 || true
    wc -w "$DIR/$VERSION.prompt"
  else
    for answer in "$DIR/$VERSION"-*.answer; do
      NUMBER=$(basename "$answer" .answer) NUMBER=${NUMBER#*-}
      code=0
      bash "$TOP/$VERSION/tests/fm-harness-adapter-instructions-live-e2e.test.sh" > "$TOP/log" 2>&1 || code=$?
      echo "$VERSION-$NUMBER: exit status $code, $(grep -m1 -E '^(not )?ok' "$TOP/log" | cut -c1-700)"
    done
  fi
done
