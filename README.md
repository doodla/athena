# The small core

You give it a short request. One agent does the work, a different one tries to prove it wrong, the full tests run once, and the change goes
live. When something fails, an investigator opens the real evidence and decides to wait, try again, remove something, fix it, or undo an earlier fix.

[`DESIGN.md`](DESIGN.md) says how it works and why it is this small. [`BRIEF.md`](BRIEF.md) holds the owner's requirements in their own words.
[`studies/`](studies/) is the work it exists to do. [`lab/`](lab/) runs firstmate in a throwaway place, so that a study can say what was seen and not only what was read.
[`promptmap/`](promptmap/) measures the prompts for [one of the studies](studies/firstmate-prompts/#how-to-repeat-it).
[`site/`](site/) turns the studies into pages for somebody who has never heard of firstmate: `cargo run -p site` makes them and opens them in a browser.
[`checker/`](checker/) checks every study against the source it cites and writes its `validation.json`, and `lines.json` with the source lines it cites. What each rule asks is said in
[`checker/src/rules.rs`](checker/src/rules.rs). To repeat it, fetch the source at the commit that the studies' `pin.json` names, and run the checker on it:

```
git init target/firstmate
git -C target/firstmate fetch --depth 1 https://github.com/kunchenguid/firstmate.git 6407052f4c521e39401ce2305dfa45d201249827
git -C target/firstmate checkout FETCH_HEAD
cargo run -p checker -- target/firstmate studies/*/
```

If nothing changed, `git diff` stays empty. The tests repeat all but the four rules that need the source, and those too when `STUDY_SOURCE` names it.

This branch is an experiment that stands apart from `main`, where the earlier, much larger Athena lives.
