#!/usr/bin/env bash
# Packs the client CI runs the check with: package-lock.json installed through the configured
# npm registry, archived with fixed order, owners, modes and times, named by its digest. Prints
# the storage object and the pin `.forgejo/ci.toml` takes. Needs Node, npm, GNU tar and gzip.
#   pack.sh <output dir>
set -euo pipefail

if [ "$#" -ne 1 ]; then
  echo "usage: $0 <output dir>" >&2
  exit 2
fi
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
mkdir -p "$1"
out="$(cd "$1" && pwd)"
version="$(node -p 'require(process.argv[1]).dependencies["@actual-app/api"]' "$here/package.json")"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

cp "$here/package.json" "$here/package-lock.json" "$work/"
(cd "$work" && npm ci --ignore-scripts --no-audit --no-fund >&2)
# npm's own hidden lockfile and command links are left out; the client reads neither.
tar -C "$work" --sort=name --mtime=@0 --owner=0 --group=0 --numeric-owner \
  --mode='u+rwX,go+rX,go-w' --exclude=.package-lock.json --exclude=.bin \
  -cf - node_modules | gzip -n -9 >"$work/client.tar.gz"
sum="$(sha256sum "$work/client.tar.gz" | cut -d' ' -f1)"
name="actual-api-$version-${sum:0:12}.tar.gz"
mv "$work/client.tar.gz" "$out/$name"
size="$(stat -c %s "$out/$name")"
echo "file: $out/$name"
echo "object = \"binaries/vendor/actual-app-api/$version/$name\", size = $size, sha256 = \"sha256:$sum\""
