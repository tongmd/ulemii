#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
native=npm/bin/ulemii-native
lipo -create "$1" "$2" -output "$native"
lipo -verify_arch arm64 x86_64 "$native"
chmod 755 "$native"
codesign --force --sign - "$native"
codesign --verify --all-architectures "$native"
cp LICENSE npm/LICENSE
cp README.md npm/README.md
archive=$(npm pack ./npm --ignore-scripts --silent)
tmp=$(mktemp -d)
npm install --prefix "$tmp" --ignore-scripts --no-audit --no-fund "./$archive"
cli="$tmp/node_modules/.bin/ulemii"
test "$("$cli" --version)" = "$(node -p "require('./npm/package.json').version")"
"$cli" serve --help
"$cli" serve --port 0 --db "$tmp/test.redb" >"$tmp/server.log" 2>&1 &
pid=$!
trap 'kill -INT "$pid" 2>/dev/null || true' EXIT
for _ in {1..60}; do
  url=$(sed -nE 's/^Ulemii listening on (http:\/\/127\.0\.0\.1:[0-9]+)$/\1/p' "$tmp/server.log" | head -1)
  if [[ -n "$url" ]] && curl -fsS "$url/health" | grep -q '"status":"ok"'; then
    curl -fsS "$url/" > "$tmp/home"
    grep -qi 'ulemii' "$tmp/home"
    kill -INT "$pid"
    wait "$pid"
    trap - EXIT
    echo "Verified $archive"
    exit 0
  fi
  kill -0 "$pid" || break
  sleep .5
done
cat "$tmp/server.log"
exit 1
