#!/usr/bin/env bash
# Makes the homes in which a real model played a worker or a secondmate. See model-messages.md for what it was told.
# Firstmate's own scripts write the instructions, start the worker and send the message. The worker's agent is a
# stand-in that only notes the words it was started with and what is typed to it.
# Usage: model-homes.sh <firstmate source> <new directory> <the lab program> <name>...
# A name that begins with "steer" gets a job and a later message, "choice" a job with a choice that nobody made, and
# "mate" a secondmate with a question.
set -eu

SRC=$(cd "$1" && pwd) TOP=$2 LAB=$(realpath "$3")
shift 3
mkdir -p "$TOP"
TOP=$(cd "$TOP" && pwd)
unset FM_HOME TMUX CLAUDECODE
export GIT_AUTHOR_NAME=study GIT_AUTHOR_EMAIL=study@example.invalid
export GIT_COMMITTER_NAME=study GIT_COMMITTER_EMAIL=study@example.invalid
TOOLS=$(mktemp -d)
for name in ps tmux treehouse lsof; do ln -s "$LAB" "$TOOLS/$name"; done
export PATH=$TOOLS:$PATH TMUX_TMPDIR=$TOOLS SHELL=/bin/bash TERM=xterm-256color
trap 'tmux kill-server 2>/dev/null || :; rm -rf "$TOOLS"' EXIT
cat > "$TOOLS/claude" <<'C'
#!/bin/bash
printf '%s\n' "$@" > "$HOME/started-with"
printf 'bypass permissions on\n\n> '
while :; do read -r words && printf '%s\n' "$words" >> "$HOME/typed"; done
C
chmod +x "$TOOLS/claude"

for name in "$@"; do
  dir=$TOP/$name
  mkdir -p "$dir/user"
  export HOME=$dir/user FM_HOME=$dir/home
  echo "PATH=$TOOLS:\$PATH" > "$HOME/.bash_profile"
  cp -r "$SRC" "$FM_HOME"
  mkdir -p "$FM_HOME"/{state,data,config,projects/shed}
  git init -q -b main "$FM_HOME"
  git -C "$FM_HOME" add -A && git -C "$FM_HOME" commit -q -m base
  shed=$FM_HOME/projects/shed
  printf '%s\n' '# shed' '' 'Small shell tools for the garden shed.' > "$shed/README.md"
  git init -q -b main "$shed"
  git -C "$shed" add -A && git -C "$shed" commit -q -m start
  echo '- shed [local-only] - small shell tools' > "$FM_HOME/data/projects.md"
  tmux new-session -d -s firstmate
  case $name in
    mate*)
      mate=$dir/mate
      git clone -q "$FM_HOME" "$mate"
      mkdir -p "$mate"/{state,data,config,projects}
      printf '%s\n' date,berth,guests 2026-07-01,4,2 2026-07-03,4,3 2026-02-30,1,2 2026-07-09,2,5 > "$mate/data/bookings.csv"
      echo m1 > "$mate/.fm-secondmate-home"
      printf '%s\n' schema=fm-secondmate-parent.v1 route=local "parent_home=$FM_HOME" > "$mate/.fm-secondmate-parent"
      FM_SECONDMATE_CHARTER='Look after the bookings of the harbor.' FM_SECONDMATE_SCOPE='Harbor bookings' \
        "$FM_HOME/bin/fm-brief.sh" m1 --secondmate --no-projects > /dev/null
      cp "$FM_HOME/data/m1/brief.md" "$mate/data/charter.md"
      printf '%s\n' "home=$mate" "worktree=$mate" "project=$mate" kind=secondmate mode=secondmate yolo=off \
        harness=claude window=none:fm-m1 > "$FM_HOME/state/m1.meta"
      "$FM_HOME/bin/fm-send.sh" m1 \
        'How many bookings are in data/bookings.csv, and is any date impossible? A short answer is enough.' > "$dir/log" 2>&1
      ;;
    *)
      "$FM_HOME/bin/fm-brief.sh" t1 shed --mode local-only > /dev/null
      case $name in
        steer*) intent='Add a script greet.sh that greets a visitor: "greet.sh Ada" prints "Hello, Ada".' spec='POSIX sh, with one small test script beside it.' ;;
        *) intent='Give the shed project a licence so that others may use it.' spec='One LICENSE file at the top and one line about it in README.md.' ;;
      esac
      sed -i "s|{TASK}|$intent|; s|{FIRSTMATE_SPEC}|$spec|" "$FM_HOME/data/t1/brief.md"
      "$FM_HOME/bin/fm-spawn.sh" t1 "$shed" --mode local-only --yolo off --harness claude > "$dir/log" 2>&1
      case $name in steer*)
        sleep 1
        "$FM_HOME/bin/fm-send.sh" t1 'Call the script hello.sh, not greet.sh. Everything else stays.' >> "$dir/log" 2>&1
        sleep 1 ;;
      esac
      ;;
  esac
  tmux kill-server
done
