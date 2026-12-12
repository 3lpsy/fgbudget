#!/usr/bin/env bash
# Prints `-p <package>` for every web UI crate, for cargo commands that cover them all.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../.."
for manifest in webui/*/Cargo.toml; do
    printf -- '-p\nfgbudget-webui-%s\n' "$(basename "$(dirname "$manifest")")"
done
