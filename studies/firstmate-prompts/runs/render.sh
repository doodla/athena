#!/usr/bin/env bash
# Lets firstmate's own scripts write the prompts that they put together, and keeps each as a file.
# Usage: render.sh <firstmate source> <directory for the prompts>
# Needs bash, git and jq. No model, no network, no terminal. Takes a few seconds.
# The path of the throwaway home is replaced by /fm, and the two blanks of a brief stay open.
set -eu
unset FM_HOME FM_STATE_OVERRIDE FM_DATA_OVERRIDE FM_CONFIG_OVERRIDE FM_ROOT_OVERRIDE FM_SUPERVISION_ACTOR TMUX CLAUDECODE NO_MISTAKES_GATE

SRC=$(cd "$1" && pwd)
mkdir -p "$2"
OUT=$(cd "$2" && pwd)
TOP=$(mktemp -d)
trap 'rm -rf "$TOP"' EXIT
export GIT_AUTHOR_NAME=study GIT_AUTHOR_EMAIL=study@example.invalid
export GIT_COMMITTER_NAME=study GIT_COMMITTER_EMAIL=study@example.invalid
export FM_HOME=$TOP/fm HOME=$TOP/user
mkdir "$HOME"
cp -r "$SRC" "$FM_HOME"
mkdir -p "$FM_HOME"/{state,data,config,projects}
git init -q -b main "$FM_HOME"
git -C "$FM_HOME" add -A && git -C "$FM_HOME" commit -q -m base
cd "$FM_HOME"

keep() { sed "s#$FM_HOME#/fm#g" > "$OUT/$1.md"; }
brief() { # <name> <arguments of fm-brief.sh after the task's id>
  local name=$1
  shift
  bin/fm-brief.sh task "$@" > /dev/null
  keep "$name" < data/task/brief.md
  rm -r data/task
}

brief brief-no-mistakes shop --mode no-mistakes
brief brief-direct-pr shop --mode direct-PR
brief brief-local-only shop --mode local-only
brief brief-no-mistakes-gerrit shop --mode no-mistakes --forge gerrit
brief brief-direct-pr-gerrit shop --mode direct-PR --forge gerrit
brief brief-direct-pr-forgejo shop --mode direct-PR --forge forgejo
brief brief-direct-pr-base shop --mode direct-PR --base-branch release
brief brief-local-only-herdr shop --mode local-only --herdr-lab
brief brief-scout shop --scout
brief charter --secondmate shop
brief charter-no-projects --secondmate --no-projects
touch config/wait-no-turns
brief brief-no-mistakes-wait shop --mode no-mistakes
rm config/wait-no-turns
echo 'Write commit messages in English.' > config/brief-include.md
brief brief-local-only-include shop --mode local-only
rm config/brief-include.md

(
  . bin/fm-dod-lib.sh
  fm_brief_worker_role "$FM_HOME/state" task "$FM_HOME" | keep worker-role
  fm_brief_intent_overlay "{TASK}" | keep intent-overlay
)
bin/fm-branch-prompt.sh | keep helper
for tool in claude codex opencode pi grok cursor omp unknown; do
  bin/fm-supervision-instructions.sh --harness $tool | keep "supervision-$tool"
  bin/fm-supervision-instructions.sh --harness $tool --repair-line
done | keep repair-lines
