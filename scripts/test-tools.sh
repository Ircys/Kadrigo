#!/usr/bin/env bash
# Downloads FFmpeg and ExifTool for the tests on Linux, in the versions that ship with the app.
# Prints the folder: PATH="$(scripts/test-tools.sh):$PATH" cargo test -p kadrigo-core
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/versions.env
folder=$PWD/target/test-tools
rm -rf "$folder"
mkdir -p "$folder"
cd "$folder"

pip download "imageio-ffmpeg==$FFMPEG_WHEEL" --platform manylinux_2_28_x86_64 --only-binary=:all: --no-deps -q >&2
python3 -m zipfile -e ./*.whl .
npm pack "exiftool-vendored.pl@$EXIFTOOL" --silent >/dev/null
tar xzf ./*.tgz
mv imageio_ffmpeg/binaries/ffmpeg-linux-* package/bin/ffmpeg
chmod +x package/bin/ffmpeg
echo "$folder/package/bin"
