#!/usr/bin/env bash
# Builds the Windows installer on Linux: out/Kadrigo-<version>-setup.exe
# Needs: rustup target x86_64-pc-windows-gnu, mingw-w64, nsis, node, python3-pip.
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(node -p "require('./package.json').version")
target=x86_64-pc-windows-gnu

[ -d res ] || scripts/fetch-tools.sh
npm run build
cargo build --release -p kadrigo --features custom-protocol --target "$target"

stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
cp "target/$target/release/kadrigo.exe" "target/$target/release/WebView2Loader.dll" "$stage/"
cp LICENSE "$stage/"
{ cat installer/THIRD-PARTY-LICENSES.txt; node scripts/licenses.mjs; } > "$stage/THIRD-PARTY-LICENSES.txt"
cp -r res/ffmpeg res/exiftool "$stage/"
mkdir -p out
makensis -V2 -DSTAGE="$stage" -DVERSION="$version" \
  -DOUT="$PWD/out/Kadrigo-$version-setup.exe" installer/kadrigo.nsi
