#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
version="${SAPLING_VERSION:-$(cat VERSION)}"
SAPLING_VERSION="$version" cargo build --release -p hgmain --no-default-features --features sl_oss
mkdir -p dist
cp target/release/hgmain dist/sl
chmod 0755 dist/sl
