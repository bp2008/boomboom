#!/bin/sh
# Builds the relay server for Linux, on Linux: one program that needs nothing else, packed with its
# installer, in dist. On Windows, build-relay-linux.cmd does the same.
set -eu
cd "$(dirname "$0")/.."
command -v cargo >/dev/null || { echo "Rust is missing. Install it from https://rustup.rs and start this again." >&2; exit 1; }
arch=$(uname -m)
target=$arch-unknown-linux-musl
name=boomboom-relay-linux-$arch
folder=target/package/$name
rustup target add "$target"
cargo run --release --locked -p boomboom-notices -- check BoomBoom-Relay
cargo build --profile dist --locked -p boomboom-relay --bin boomboom-relay --target "$target"
mkdir -p "$folder" dist
cp "target/$target/dist/boomboom-relay" crates/relay/linux/install.sh crates/relay/linux/boomboom-relay.service "$folder/"
cp LICENSE "$folder/LICENSE.txt"
cp licences/BoomBoom-Relay.txt "$folder/NOTICES.txt"
chmod 755 "$folder/boomboom-relay" "$folder/install.sh"
tar -C target/package --owner=0 --group=0 -czf "dist/$name.tar.gz" "$name"
(cd dist && sha256sum "$name.tar.gz" >"$name.tar.gz.sha256")
echo
echo "dist/$name.tar.gz has the server and its installer. To install it here:"
echo "    cd $folder && sudo ./install.sh"
