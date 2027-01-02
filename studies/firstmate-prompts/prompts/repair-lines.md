watcher supervision needs Stop-owned automatic recovery; inspect the hook registration and startup status before ending the turn.
repair missing watcher supervision with a foreground checkpoint: bin/fm-watch-checkpoint.sh --seconds 180.
repair missing watcher supervision by letting the OpenCode TUI plugin arm after idle; use bin/fm-watch-arm.sh only as a manual recovery probe if the plugin reports failure.
repair a missing or failed watcher cycle with the Pi tool fm_watch_arm_pi, or restart Pi with -e /fm/.pi/extensions/fm-primary-turnend-guard.ts -e /fm/.pi/extensions/fm-primary-pi-watch.ts if the extensions are not loaded.
repair missing watcher supervision with bin/fm-watch-arm.sh as its own Grok tracked background task, never shell &.
watcher supervision is owned by the stop-hook park; inspect the hook registration and watcher startup path before ending the turn.
repair a missing or failed watcher cycle with the omp tool fm_watch_arm_omp, or restart omp inside this home so /fm/.omp/extensions/fm-primary-turnend-guard.ts and /fm/.omp/extensions/fm-primary-omp-watch.ts auto-load from .omp/extensions/ (use -e with both paths only when starting omp from another directory).
repair missing watcher supervision according to the session-start block for this harness; do not use shell &.
