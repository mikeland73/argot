#!/bin/sh
# usage: hidden/run.sh <command that runs the solution...>
exec python3 "$(dirname "$0")/../../../_lib/hidden_runner.py" "$(dirname "$0")/cases.jsonl" -- "$@"
