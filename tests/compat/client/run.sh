#!/usr/bin/env bash
# Drives a running fgbudget server with upstream's client: two devices, one budget, changes in
# both directions, then a third download; then a budget written through /api/v1 is read and
# written by the client and both sides must agree. Exits non-zero at the first step that fails.
#   run.sh <base url> <fgb_ API key> [work dir] [budget file id]
set -euo pipefail

if [ "$#" -lt 2 ]; then
  echo "usage: $0 <base url> <fgb_ API key> [work dir] [budget file id]" >&2
  exit 2
fi
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
export FGBUDGET_URL="$1" FGBUDGET_TOKEN="$2"
work="${3:-$(mktemp -d)}"
case "$FGBUDGET_TOKEN" in
  fgb_*) ;;
  *) echo "the token is not an fgb_ API key" >&2; exit 2 ;;
esac

mkdir -p "$work"
cp "$here/package.json" "$here/package-lock.json" "$work/"
cd "$work"
# The locked install lives in the work dir, outside the repository; a second run reuses it, and
# CI unpacks the same tree there (pack.sh). No package runs a script of its own.
[ -d node_modules/@actual-app/api ] || npm ci --ignore-scripts --no-audit --no-fund

# Fresh devices every run: the state file and each data dir belong to one run.
run="$work/run-$(date +%s)-$$"
state="$run/state.json"
mkdir -p "$run"
step() {
  echo "== $1 ($2)" >&2
  # The client logs to standard output; only this script's lines and failures matter.
  node "$here/client.js" "$1" "$run/$2" "$state" >"$run/$1.log"
}

step create device-a
step populate device-a
step download-and-change device-b
step receive device-a
step download-again device-c

# The budget to set /api/v1 beside the client on: the one named, else one made through /api/v1.
if [ -n "${4:-}" ]; then
  export FGBUDGET_BUDGET_ID="$4"
else
  step make-api-budget none
fi
step read-api-budget device-d
step write-then-api-reads device-e
step recurring-api-then-client device-f
step recurring-client-then-api device-g
step recurring-detected-then-client device-h

echo "ok: every step agreed. Logs and data: $run" >&2
