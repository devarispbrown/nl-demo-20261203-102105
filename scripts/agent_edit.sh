#!/usr/bin/env bash
# Simulates a coding agent's small edit to one crate: bumps the REVISION
# constant in crates/<crate>/src/tuning.rs. The edit is deterministic (same
# starting tree, same result) and touches one source file, so a warm build
# rebuilds only that crate and the crates that depend on it.
#
#   scripts/agent_edit.sh <crate>     crate: telemetry planner control sim api
#   scripts/agent_edit.sh --reset     set every REVISION back to 0
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
crates=(telemetry planner control sim api)

bump() {
  local file="$root/crates/$1/src/tuning.rs"
  local current next
  current=$(sed -n 's/^pub const REVISION: u32 = \([0-9][0-9]*\);$/\1/p' "$file")
  [[ -n "$current" ]] || { echo "no REVISION line in $file" >&2; exit 1; }
  next=$((current + 1))
  sed -i.bak "s/^pub const REVISION: u32 = ${current};$/pub const REVISION: u32 = ${next};/" "$file"
  rm -f "$file.bak"
  echo "$1: REVISION ${current} -> ${next} (crates/$1/src/tuning.rs)"
}

case "${1:-}" in
--reset)
  for c in "${crates[@]}"; do
    sed -i.bak 's/^pub const REVISION: u32 = [0-9][0-9]*;$/pub const REVISION: u32 = 0;/' "$root/crates/$c/src/tuning.rs"
    rm -f "$root/crates/$c/src/tuning.rs.bak"
  done
  echo "all REVISION constants reset to 0"
  ;;
telemetry | planner | control | sim | api) bump "$1" ;;
*)
  echo "usage: $0 <${crates[*]// /|}> | --reset" >&2
  exit 2
  ;;
esac
