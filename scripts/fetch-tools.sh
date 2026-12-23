#!/usr/bin/env bash
# Downloads the Windows programs bundled with the app (FFmpeg and ExifTool) to res/.
set -euo pipefail
cd "$(dirname "$0")/.."
FFMPEG_WHEEL=0.8.2
EXIFTOOL=13.69.0
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

pip download "imageio-ffmpeg==$FFMPEG_WHEEL" --platform win_amd64 --only-binary=:all: --no-deps -q -d "$tmp"
python3 -m zipfile -e "$tmp"/*.whl "$tmp/ffmpeg"
npm pack "exiftool-vendored.exe@$EXIFTOOL" --silent --pack-destination "$tmp" >/dev/null
tar xzf "$tmp"/*.tgz -C "$tmp"

rm -rf res
mkdir -p res/ffmpeg res/exiftool
cp "$tmp"/ffmpeg/imageio_ffmpeg/binaries/ffmpeg-win-*.exe res/ffmpeg/ffmpeg.exe
cp -r "$tmp/package/bin/exiftool_files" res/exiftool/
