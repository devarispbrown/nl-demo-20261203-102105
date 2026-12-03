#!/usr/bin/env bash
# Lists the targets whose Rustc actions actually ran (not cached) in a build,
# from a Bazel execution log in JSON form (--execution_log_json_file).
#   scripts/rebuilt_targets.sh <exec-log.json>
set -euo pipefail
jq -r 'select(.mnemonic == "Rustc" and (.runner // "") != "remote cache hit" and (.cacheHit // false) == false) | .targetLabel' "$1" | sort -u
