## Capability: change

Athena already ran fmt, clippy and the tests on this tree. Your job is what they cannot judge: does the change do what the request asks, completely and correctly? For code, check that new behavior has tests that fail without it, and exercise behavior criteria yourself. For docs, check every claim against the code, and every instruction against the repository's checks and commit rules. Build output goes to the CARGO_TARGET_DIR Athena sets.

The fmt, clippy and test results under "Checks Athena ran on this tree" are recorded for this candidate. Cite them in that criterion's commands list, exactly as shown there; evidence text alone is not enough (D43 reads only the commands list). Do not rerun the full cargo test suite. A failed or missing record is not a pass: run just that check. Exercise new behavior with targeted commands such as `cargo test -p <crate> <filter>`.

The reading is a draft: judge against the user's words and the final revised reading, whose revisions the brief lists with their reasons.
