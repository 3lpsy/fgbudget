# fgbudget task runner. The first segment of every name says what runs: cargo-* Cargo, fc-*
# forge-ci, fc-fj-* the Forgejo API, git-* git, docker-<prefix>-* that recipe in its container.
# Settings come from the shell; no recipe here reads .env.
set shell := ["bash", "-euo", "pipefail", "-c"]
set positional-arguments

# The shared fc-*, git-* and docker-* recipes forge-ci renders from .forgejo/ci.toml. Optional,
# because a public mirror drops .forgejo/ and the recipes below must still parse there.
import? '.forgejo/forge-ci.just'

# .cargo/config.toml sends every fetch to the dependency proxy and takes its index from this
# variable. DEPENDENCY_INDEX is forge-ci's name for the same URL. Unset, cargo fails closed.
export CARGO_REGISTRIES_CHILLED_PROXY_INDEX := env("CARGO_REGISTRIES_CHILLED_PROXY_INDEX", env("DEPENDENCY_INDEX", ""))
export CARGO_TARGET_DIR := env("CARGO_TARGET_DIR", justfile_directory() / "target")
# The commit a local build names to telemetry and RUM; CI builds take forge-ci's, when it gives one.
export FGBUDGET_SOURCE_REVISION := env("FGBUDGET_SOURCE_REVISION", `git rev-parse --verify HEAD`)

default:
    @just --list

[group('cargo')]
cargo-fmt:
    cargo fmt --all

[group('cargo')]
cargo-fmt-check:
    cargo fmt --all -- --check

# Native targets, then the crates the web UI shares with the server, for wasm. cargo-ui-check
# covers the web UI crates themselves for wasm.
[group('cargo')]
cargo-clippy:
    cargo clippy --locked --workspace --all-targets -- -D warnings
    cargo clippy --locked -p fgbudget-utils -p fgbudget-wire-meta -p fgbudget-recurring-rates -p fgbudget-wire -p fgbudget-actual-math -p fgbudget-pseudo-category --target wasm32-unknown-unknown -- -D warnings

# Every host test: the server's crates, then the web UI's.
[group('cargo')]
cargo-test: cargo-test-crates cargo-test-webui

# The server's crates, for example `just cargo-test-crates -p fgbudget-config`.
[group('cargo')]
cargo-test-crates *args:
    cargo test --locked "$@"

# The web UI crates' host tests: their pure logic, no browser.
[group('cargo')]
cargo-test-webui:
    cargo test --locked $(bash ci/webui/packages.sh)

[group('cargo')]
cargo-build *args:
    cargo build --locked --workspace "$@"

# Clippy for every web UI crate as the browser builds it.
[group('cargo')]
cargo-ui-check:
    cargo clippy --locked $(bash ci/webui/packages.sh) --target wasm32-unknown-unknown -- -D warnings

# The web bundle into dist/, which the server embeds at compile time.
[group('cargo')]
cargo-ui-build:
    bash ci/webui/build.sh

# The same UI on an invented household in memory, into dist-fixture/: what most journeys drive.
[group('cargo')]
cargo-ui-build-fixture:
    bash ci/webui/build.sh fixture

# Fast incremental fixture bundle into dist-preview/ for local previews and screenshots.
[group('cargo')]
cargo-ui-build-preview:
    bash ci/webui/build.sh preview

# The release binary with the web UI inside.
[group('cargo')]
cargo-build-release: cargo-ui-build
    cargo build --locked --release -p fgbudget-server

# The web UI's HTTP client against the real server, every backend method.
[group('cargo')]
cargo-contract *args:
    cargo test --locked -p fgbudget-contract "$@"

# The browser journeys: most over dist-fixture/, the live one over the bundle a local server
# build embeds. chromedriver and Chromium must be installed. For example
# `just cargo-e2e sign_in::`.
[group('cargo')]
cargo-e2e *args: cargo-ui-build cargo-ui-build-fixture
    cargo build --locked -p fgbudget-server
    FGBUDGET_E2E_BINARY="${FGBUDGET_E2E_BINARY:-$CARGO_TARGET_DIR/debug/fgbudget-server}" \
      cargo test --locked -p fgbudget-e2e --features browser-ci --lib -- --ignored "$@"

# The gate to pass before pushing.
[group('cargo')]
cargo-check: cargo-fmt-check cargo-clippy cargo-ui-check cargo-test

# Run the server binary, for example `just cargo-run serve`.
[group('cargo')]
cargo-run *args:
    cargo run --locked -p fgbudget-server -- "$@"

# Moves [workspace.package] version by one part (major, minor or patch) and refreshes Cargo.lock.
_version-bump part:
    #!/usr/bin/env bash
    set -euo pipefail
    cur="$(sed -n '/^\[workspace\.package\]/,/^\[/p' Cargo.toml | sed -n 's/^version = "\([^"]*\)"/\1/p' | head -n1)"
    [[ "$cur" =~ ^([0-9]+)\.([0-9]+)\.([0-9]+)$ ]] || { echo "error: [workspace.package] version '$cur' is not X.Y.Z" >&2; exit 1; }
    major="${BASH_REMATCH[1]}"; minor="${BASH_REMATCH[2]}"; patch="${BASH_REMATCH[3]}"
    case '{{ part }}' in
      major) major=$((major + 1)); minor=0; patch=0 ;;
      minor) minor=$((minor + 1)); patch=0 ;;
      patch) patch=$((patch + 1)) ;;
      *) echo "error: unknown bump part '{{ part }}'" >&2; exit 1 ;;
    esac
    new="${major}.${minor}.${patch}"
    awk -v new="$new" '
      /^\[/ { inpkg = ($0 == "[workspace.package]") }
      inpkg && /^version[[:space:]]*=/ && !done { sub(/"[^"]*"/, "\"" new "\""); done = 1 }
      { print }
    ' Cargo.toml > Cargo.toml.tmp && mv Cargo.toml.tmp Cargo.toml
    cargo metadata --offline --format-version 1 > /dev/null
    echo "[workspace.package] version: ${cur} -> ${new}"

# Bump the patch version.
[group('cargo')]
cargo-version-bump-bugfix: (_version-bump "patch")

# Bump the minor version and reset patch.
[group('cargo')]
cargo-version-bump-minor: (_version-bump "minor")

# Bump the major version and reset minor and patch.
[group('cargo')]
cargo-version-bump-major: (_version-bump "major")
