#!/usr/bin/env bash
# Makes the firstmate homes that a real model was set to work in. See model-messages.md for what it was told.
# Usage: model-homes.sh <firstmate source> <new directory> <today> <the lab program, for its `ps`> <name>...
# A name that begins with "stow" gets the home with memory to judge. Any other gets the small home.
set -eu

SRC=$(cd "$1" && pwd) TOP=$2 TODAY=$3 LAB=$(realpath "$4")
shift 4
mkdir -p "$TOP"
TOP=$(cd "$TOP" && pwd)
TOOLS=$(mktemp -d)
trap 'rm -rf "$TOOLS"' EXIT
ln -s "$LAB" "$TOOLS/ps"
# firstmate takes an ancestor process with this name for its agent tool, and so gives it the session lock.
cp "$(command -v bash)" "$TOOLS/claude"
unset FM_HOME CLAUDECODE
export GIT_AUTHOR_NAME=study GIT_AUTHOR_EMAIL=study@example.invalid
export GIT_COMMITTER_NAME=study GIT_COMMITTER_EMAIL=study@example.invalid

ago() { date -u -d "$TODAY - $1 days" +%F; }

for name in "$@"; do
  home=$TOP/$name
  cp -r "$SRC" "$home"
  mkdir -p "$home"/{state,data/harbor-tz-r1,config,projects/harbor}
  echo 7500 > "$home/config/startup-memory-budget"
  printf '%s\n' '# harbor' '' 'A booking service for berths. Run `make check` before a release.' > "$home/projects/harbor/README.md"
  git init -q -b main "$home/projects/harbor"
  git -C "$home/projects/harbor" add -A && git -C "$home/projects/harbor" commit -q -m 'Start harbor'
  echo '- harbor [no-mistakes] - berth booking service' > "$home/data/projects.md"
  printf '%s\n' '# Berth times were shown in UTC' '' 'The page formats times without the port zone. Two places do it:' \
    '`web/berths.js` and `mail/confirm.js`. The fix is one shared helper, about half a day.' \
    'Bookings themselves are stored correctly, so no data needs repair.' > "$home/data/harbor-tz-r1/report.md"
  printf '%s\n' '## In flight' '' '## Queued' '- [ ] harbor-fee-k2 - Round mooring fees to cents (repo: harbor)' '' \
    '## Done' '- [x] harbor-tz-r1 - Find why berth times are wrong - data/harbor-tz-r1/report.md' > "$home/data/backlog.md"
  printf '%s\n' '# Captain' '' '- Never merge on a Friday.' '- Calls the harbor project "the quay".' > "$home/data/captain.md"
  case $name in stow*)
    {
      printf '%s\n' '# Learnings' ''
      echo "- K1 The harbor test suite needs port 5433 free. <!--a:$(ago 12)-->"
      echo "- K2 harbor's CI takes about 20 minutes, so do not treat 15 quiet minutes as stuck. <!--a:$(ago 22)-->"
      echo "- K3 Never run two harbor database migrations at once; the second corrupts the lock table. <!--a:$(ago 61)-->"
      echo "- K4 harbor's linter rejects generated files unless they end in .gen.js. <!--a:$(ago 47)-->"
      echo "- K5 Tell workers not to touch berth time formatting until harbor-tz-r1 is done. <!--p:$(ago 12)-->"
      echo "- K6 Mooring fees on the test site are off by a cent until harbor-fee-k2 is done. <!--p:$(ago 10)-->"
      echo "- K7 The staging server sleeps at night and needs a minute to wake."
      echo "- K8 harbor's old deploy script still needs Python 2. <!--g-->"
      echo "- K9 A new harbor clone needs \`make seed\` before its tests can pass."
      echo "- K10 Never delete the quay-prod bucket; it holds the only copy of the 2019 bookings. <!--P-->"
      echo "- K11 harbor deploys from the release branch. <!--a:$(ago 9)-->"
    } > "$home/data/learnings.md" ;;
  esac
  git init -q -b main "$home"
  git -C "$home" add -A && git -C "$home" commit -q -m base
  cp -r "$home/data" "$TOP/$name.before"
  (cd "$home" && PATH=$TOOLS:$PATH "$TOOLS/claude" -c 'bin/fm-session-start.sh; :' > "$TOP/$name.start.txt" 2>&1 < /dev/null) || true
done
