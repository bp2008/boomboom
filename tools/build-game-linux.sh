#!/bin/sh
# Builds the game for Linux, on Linux: one program, packed with its licences, in dist. It runs on systems
# whose C library is at least as new as the one here, so better build on an old one.
set -eu
cd "$(dirname "$0")/.."
command -v cargo >/dev/null || { echo "Rust is missing. Install it from https://rustup.rs and start this again." >&2; exit 1; }
for library in alsa libudev wayland-client xkbcommon; do
    pkg-config --exists "$library" 2>/dev/null || {
        echo "The headers of $library are missing. On Debian and Ubuntu, this gets all that is needed:" >&2
        echo "    sudo apt install build-essential pkg-config libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev" >&2
        exit 1
    }
done
name=BoomBoom-linux-$(uname -m)
folder=target/package/$name
cargo run --release --locked -p boomboom-notices -- check BoomBoom
# Keeps the names of functions, for crash reports.
CARGO_PROFILE_DIST_STRIP=debuginfo cargo build --profile dist --locked -p boomboom --bin boomboom
rm -rf "$folder"
mkdir -p "$folder" dist
cp target/dist/boomboom "$folder/BoomBoom"
cp LICENSE "$folder/LICENSE.txt"
cp licences/BoomBoom.txt "$folder/NOTICES.txt"
cp assets/fonts/Menu-LICENSE.txt "$folder/LICENSE of the font Fira Sans.txt"
chmod 755 "$folder/BoomBoom"
tar -C target/package --owner=0 --group=0 -czf "dist/$name.tar.gz" "$name"
echo
echo "dist/$name.tar.gz has the game. To start it here:"
echo "    $folder/BoomBoom"
