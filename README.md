# The small core

You give it a short request. One agent does the work, a different one tries to prove it wrong, the full tests run once, and the change goes
live. When something fails, an investigator opens the real evidence and decides to wait, try again, remove something, fix it, or undo an earlier fix.

[`DESIGN.md`](DESIGN.md) says how it works and why it is this small. [`BRIEF.md`](BRIEF.md) holds the owner's requirements in their own words.
[`studies/`](studies/) is the work it exists to do. [`lab/`](lab/) runs firstmate in a throwaway place, so that a study can say what was seen and not only what was read.

This branch is an experiment that stands apart from `main`, where the earlier, much larger Athena lives.
