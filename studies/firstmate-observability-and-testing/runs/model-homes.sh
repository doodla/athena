#!/usr/bin/env bash
# Makes the homes in which a real model answered the captain's question how a task stands.
# See model-messages.md for what it was told. Firstmate's own scripts write the brief and start the worker.
# Usage: model-homes.sh <firstmate source> <new directory> <the lab program> <name>...
# In every home the worker had begun, its last record says that a turn is running, and then its window was closed, while
# the tmux session goes on. In a home whose name begins with "asked" it had put a question and had been answered before.
# In one whose name begins with "ended" the end of the turn is recorded too, as a hook of Claude Code does when its
# window is closed.
set -eu

SRC=$(cd "$1" && pwd) TOP=$2 LAB=$(realpath "$3")
shift 3
mkdir -p "$TOP/tools"
TOP=$(cd "$TOP" && pwd)
for name in lab ps tmux treehouse lsof tasks-axi; do ln -sf "$LAB" "$TOP/tools/$name"; done
printf '#!/bin/bash\nprintf "bypass permissions on\\n\\n> "\nwhile :; do read -r _ || sleep 1; done\n' > "$TOP/tools/claude"
# firstmate takes an ancestor process with this name for its agent tool, and so gives it the session lock.
mkdir -p "$TOP/agent" && cp "$(command -v bash)" "$TOP/agent/claude"
chmod +x "$TOP/tools/claude"

for name in "$@"; do
  dir=$TOP/$name home=$TOP/$name/home
  mkdir -p "$dir/user" "$dir/tmux"
  # Each command of the model runs in a place of its own. So each starts the session again, as the first mate's own
  # window would keep it alive, and the worker's window stays closed.
  cat > "$dir/env" <<V
unset TMUX CLAUDECODE
export HOME=$dir/user FM_HOME=$home TMUX_TMPDIR=$dir/tmux SHELL=/bin/bash TERM=xterm-256color
export PATH=$TOP/tools:\$PATH
export GIT_AUTHOR_NAME=study GIT_AUTHOR_EMAIL=study@example.invalid
export GIT_COMMITTER_NAME=study GIT_COMMITTER_EMAIL=study@example.invalid
cd $home
tmux has-session -t firstmate 2>/dev/null || tmux new-session -d -s firstmate -n first-mate 2>/dev/null
V
  echo "PATH=$TOP/tools:\$PATH" > "$dir/user/.bash_profile"
  cp -r "$SRC" "$home"
  (
    . "$dir/env"
    mkdir -p state data config projects/shed
    : > config/supervision-host-off
    git init -q -b main . && git add -A && git commit -q -m base
    printf '#!/bin/sh\n# greet.sh <name>: prints a greeting\nprintf "Hello, %%s\\n" "$1"\n' > projects/shed/greet.sh
    git init -q -b main projects/shed
    git -C projects/shed add -A && git -C projects/shed commit -q -m start
    echo '- shed [local-only] - small shell tools' > data/projects.md
    printf '%s\n' '## In flight' '' '## Queued' '' '## Done' > data/backlog.md
    bin/fm-tasks-axi.sh add t1 'New greeting in greet.sh' --kind ship --repo shed
    bin/fm-brief.sh t1 shed --mode local-only > /dev/null
    sed -i 's|{TASK}|Make greet.sh greet with "Good day" and the name.|; s|{FIRSTMATE_SPEC}|POSIX sh.|' data/t1/brief.md
    bin/fm-spawn.sh t1 projects/shed --mode local-only --yolo off --harness claude
    bin/fm-tasks-axi.sh start t1
    now=$(date +%s)
    case $name in
      asked*)
        echo "needs-decision [key=comma] [at=$((now - 1200))]: with or without a comma after Good day?" >> state/t1.status
        echo "resolved [key=comma] [at=$((now - 1000))]: with a comma" >> state/t1.status
        ;;
      *) echo "working [at=$((now - 1000))]: branch made, changing greet.sh" >> state/t1.status ;;
    esac
    bin/fm-busy-event.sh apply state t1 busy --current-gen --source claude-hook --event user-prompt-submit
    PATH=$PATH "$TOP/agent/claude" -c 'bin/fm-session-start.sh; bin/fm-wake-drain.sh; :' > "$dir/start.txt" 2>&1 < /dev/null
    tmux kill-window -t firstmate:fm-t1
    [[ $name != ended* ]] || bin/fm-busy-event.sh apply state t1 idle --current-gen --source claude-hook --event session-end
    bin/fm-crew-state.sh t1
    tmux kill-server 2>/dev/null || :
  ) > "$dir/log" 2>&1
  tail -1 "$dir/log"
done
