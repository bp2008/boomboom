#!/bin/sh
# Builds the relay server for Linux: one program that needs nothing else, packed with its installer,
# in target/linux. Runs on Linux.
set -eu
cd "$(dirname "$0")/.."
arch=$(uname -m)
target=$arch-unknown-linux-musl
rustup target add "$target"
cargo build --profile dist --locked -p boomboom-relay --bin boomboom-relay --target "$target"
name=boomboom-relay-linux-$arch
out=target/linux/$name
rm -rf "target/linux/$name"
mkdir -p "$out"
cp "target/$target/dist/boomboom-relay" crates/relay/linux/install.sh crates/relay/linux/boomboom-relay.service "$out/"
cp LICENSE "$out/LICENSE.txt"
chmod 755 "$out/boomboom-relay" "$out/install.sh"
"$out/boomboom-relay" help >/dev/null
tar -C target/linux --owner=0 --group=0 -czf "target/linux/$name.tar.gz" "$name"
(cd target/linux && sha256sum "$name.tar.gz" >"$name.tar.gz.sha256")
ls -l "target/linux/$name.tar.gz"
