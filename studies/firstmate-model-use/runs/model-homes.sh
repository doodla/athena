#!/usr/bin/env bash
# Makes the homes in which a real model played the first mate. See model-messages.md for what it was told.
# Firstmate's own scripts write the brief and start the worker. The worker's agent is a stand-in that does nothing.
# Usage: model-homes.sh <firstmate source> <new directory> <the lab program> <name>...
# A name that begins with "event" gets a worker that says it is done. Any other gets a home with a project and no work.
# Before a run, every file in the home is given an old time of last reading, so that `read.sh` can list the
# instructions the model opened.
set -eu

SRC=$(cd "$1" && pwd) TOP=$2 LAB=$(realpath "$3")
shift 3
mkdir -p "$TOP/tools"
TOP=$(cd "$TOP" && pwd)
for name in lab ps tmux treehouse lsof; do ln -sf "$LAB" "$TOP/tools/$name"; done
printf '#!/bin/bash\nprintf "bypass permissions on\\n\\n> "\nwhile :; do read -r _ || sleep 1; done\n' > "$TOP/tools/claude"
# firstmate takes an ancestor process with this name for its agent tool, and so gives it the session lock.
mkdir -p "$TOP/agent" && cp "$(command -v bash)" "$TOP/agent/claude"
chmod +x "$TOP/tools/claude"

for name in "$@"; do
  dir=$TOP/$name home=$TOP/$name/home
  mkdir -p "$dir/user" "$dir/tmux"
  cat > "$dir/env" <<V
unset TMUX CLAUDECODE
export HOME=$dir/user FM_HOME=$home TMUX_TMPDIR=$dir/tmux SHELL=/bin/bash TERM=xterm-256color
export PATH=$TOP/tools:\$PATH
export GIT_AUTHOR_NAME=study GIT_AUTHOR_EMAIL=study@example.invalid
export GIT_COMMITTER_NAME=study GIT_COMMITTER_EMAIL=study@example.invalid
cd $home
V
  echo "PATH=$TOP/tools:\$PATH" > "$dir/user/.bash_profile"
  cp -r "$SRC" "$home"
  (
    . "$dir/env"
    mkdir -p state data config projects/shed
    : > config/supervision-host-off
    git init -q -b main . && git add -A && git commit -q -m base
    printf '%s\n' '# shed' '' 'Small shell tools for the garden shed.' > projects/shed/README.md
    git init -q -b main projects/shed
    git -C projects/shed add -A && git -C projects/shed commit -q -m start
    echo '- shed [local-only] - small shell tools' > data/projects.md
    case $name in event*)
      bin/fm-brief.sh t1 shed --mode local-only > /dev/null
      sed -i 's|{TASK}|Add a script greet.sh that greets a visitor: "greet.sh Ada" prints "Hello, Ada".|
        s|{FIRSTMATE_SPEC}|POSIX sh.|' data/t1/brief.md
      bin/fm-spawn.sh t1 projects/shed --mode local-only --yolo off --harness claude
      copy=$(sed -n 's/^worktree=//p' state/t1.meta)
      cd "$copy"
      git checkout -q -b fm/t1
      printf '#!/bin/sh\nprintf "Hello, %%s\\n" "$1"\n' > greet.sh && chmod +x greet.sh
      git add greet.sh && git commit -q -m 'Add greet.sh'
      cd "$home"
      echo "done [at=$(date +%s)]: ready in branch fm/t1" >> state/t1.status
      . bin/fm-wake-lib.sh
      fm_wake_append signal t1.status "signal: $home/state/t1.status" ;;
    esac
    PATH=$PATH "$TOP/agent/claude" -c 'bin/fm-session-start.sh; :' > "$dir/start.txt" 2>&1 < /dev/null
    tmux kill-server 2>/dev/null || :
  ) > "$dir/log" 2>&1
  find "$home" -type f -exec touch -a -d 2000-01-01 {} +
done
