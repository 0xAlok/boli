#!/usr/bin/env bash
# Fetch the pinned single-thread TinyASR WebAssembly build used by the demo.
# Source: upstream tinyasr repo (Apache-2.0), built by web/build.sh there.
set -euo pipefail
cd "$(dirname "$0")"

revision=c2e03f26442ab2e4b9e14c3919a85eede2f86d84
url="https://raw.githubusercontent.com/dkaraush/tinyasr/$revision/web/tinyasr.wasm"
expected_sha256=feaf674f85b66ff80243397f3c10f103d5eef92ffae277490601ea45af2eb0e7

curl -fLsS --retry 3 "$url" -o tinyasr.wasm.part
echo "$expected_sha256  tinyasr.wasm.part" | sha256sum -c -
mv tinyasr.wasm.part tinyasr.wasm
echo "tinyasr.wasm ready ($(stat -c%s tinyasr.wasm) bytes)"
