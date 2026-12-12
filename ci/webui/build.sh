#!/usr/bin/env bash
# Builds the web UI into dist/, which the server embeds. `build.sh fixture` builds the bundle
# that runs on an invented household instead, into dist-fixture/, for the browser journeys;
# `build.sh preview` uses the fast incremental profile into dist-preview/ for local previews.
# Run from anywhere; needs the wasm32-unknown-unknown target and the wasm-bindgen CLI at the
# version Cargo.lock pins.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../.."
case "${1:-}" in
    '') destination=dist; profile=wasm-release; features=() ;;
    fixture) destination=dist-fixture; profile=wasm-fixture; features=(--features fixture) ;;
    preview) destination=dist-preview; profile=wasm-preview; features=(--features fixture) ;;
    *) echo 'usage: build.sh [fixture|preview]' >&2; exit 2 ;;
esac
want="$(awk '/^name = "wasm-bindgen"$/{found=1} found && /^version = /{gsub(/[",]/,"",$3);print $3;exit}' Cargo.lock)"
have="$(wasm-bindgen --version | awk '{print $2}')"
[[ -n "$want" && "$have" == "$want" ]] || { echo "wasm-bindgen CLI must match Cargo.lock ($want); found $have" >&2; exit 1; }
cargo build --locked -p fgbudget-webui-app "${features[@]}" --profile "$profile" --target wasm32-unknown-unknown
mkdir -p "$destination"
# Staged beside the destination, so publishing is renames on one filesystem.
staging="$(mktemp -d "$PWD/$destination/.webui.XXXXXX")"
trap 'rm -rf -- "$staging"' EXIT
wasm-bindgen --target web --out-dir "$staging" --out-name fgbudget \
    "${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/$profile/fgbudget-webui-app.wasm"
# The TypeScript declarations describe the module to a bundler; nothing here reads them.
rm -f -- "$staging"/*.d.ts
cp webui/app/index.html webui/app/bootstrap.js "$staging/"
cp -R webui/app/assets "$staging/assets"
# The pinned monitoring SDK, for the bundle the server embeds only. The fetch script takes only
# the registry it is given; a hash mismatch stops the build.
if [[ "$destination" == dist ]]; then
    [[ -n "${npm_config_registry:-}" ]] || { echo "npm_config_registry must name the dependency proxy" >&2; exit 1; }
    RUM_SDK_CACHE="${CARGO_TARGET_DIR:-target}/rum-sdk" sh webui/logging/fetch-rum-sdk.sh webui/logging/rum-sdk.toml "$staging/vendor"
fi
bash ci/webui/publish.sh "$staging" "$PWD/$destination"
