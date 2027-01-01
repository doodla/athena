# The small core

You give it a short request. One agent does the work, a different one tries to prove it wrong, the full tests run once, and the change goes
live. When something fails, an investigator opens the real evidence and decides to wait, try again, remove something, fix it, or undo an earlier fix.

## Getting started

You need Linux, [Rust](https://rustup.rs), `git`, [Claude Code](https://claude.com/claude-code) signed in, with `bubblewrap` and `socat` for its
sandbox, [`gitleaks`](https://github.com/gitleaks/gitleaks), and the GitHub CLI signed in (`gh auth login`, then `gh auth setup-git` so that `git` can push).

Build it, and let it try itself out with a scripted agent, which costs nothing:

```sh
git clone --branch small-core https://github.com/doodla/athena.git
cd athena
cargo build --release --locked
target/release/small selftest
```

Say which repository it works on and how much it may spend, in `~/.local/state/small/owner.toml`:

```toml
repo = "https://github.com/OWNER/NAME.git"   # you must be able to push to it
branch = "small-core"                        # where changes land
notebook_branch = "small-notebook"           # made when it is first needed
host = "github"
daily_usd = 20.0
day_starts_in = "America/Los_Angeles"
never_publish = ["you@example.com"]          # exact strings that must never leave your machine
```

That branch needs a [`small.toml`](small.toml) like the one here, and a GitHub workflow that runs the tests on pushes to `small/**`, like
[`check.yml`](.github/workflows/check.yml). [`DESIGN.md`](DESIGN.md#files-in-home) lists the other settings.

Put in a request, and work through the queue. A change that passes is merged without asking you again:

```sh
target/release/small ask "Fix the typo in the README"   # prints the job's id
target/release/small run                                # returns when the queue is empty
target/release/small status                             # what landed, what needs you, what it cost
```

`small show <id>` tells everything about one job, `small answer <id> "<words>"` answers its question, and `small undo <id>` takes its change back out.

[`DESIGN.md`](DESIGN.md) says how it works and why it is this small. [`BRIEF.md`](BRIEF.md) holds the owner's requirements in their own words.
[`studies/`](studies/) is the work it exists to do.

This branch is an experiment that stands apart from `main`, where the earlier, much larger Athena lives.
