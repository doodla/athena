#!/usr/bin/env bash
# Lists the instruction files that were opened in a home since model-homes.sh made it: the time of the first opening,
# the size in bytes and the name. Run it before anything else reads the home.
# Usage: read.sh <home>
cd "$1" && find AGENTS.md .agents/skills docs -name '*.md' -newerat 2001-01-01 -printf '%AT %s %p\n' | cut -c1-8,20- | sort
