#!/usr/bin/env bash
# Build the install candidate (S5): one tarball with the controller, the
# host-boundary script, the licence and copyable examples.
#
#   scripts/package.sh        -> target/dist/schlub-VERSION-x86_64-linux.tar.gz and .sha256
#
# The tarball is a release candidate for testing on clean hosts
# (scripts/s5-install-check.sh). It is not published anywhere by this script.
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
arch=$(uname -m)
name=schlub-$version-$arch-linux
dist=target/dist
stage=$dist/$name

cargo build --release --locked -p schlub
rm -rf "$stage" "$dist/$name.tar.gz" "$dist/$name.tar.gz.sha256"
mkdir -p "$stage/bin" "$stage/examples"
install -m 0755 target/release/schlub "$stage/bin/schlub"
install -m 0755 scripts/boundary.sh "$stage/bin/schlub-boundary"
install -m 0644 LICENSE "$stage/LICENSE"
install -m 0644 packaging/INSTALL.md "$stage/INSTALL.md"
cp packaging/examples/* "$stage/examples/"
cp examples/s1_task.rs "$stage/examples/rust_client.rs"
# Reproducible archive: fixed owner, order and timestamps.
tar --sort=name --owner=0 --group=0 --numeric-owner --mtime="@${SOURCE_DATE_EPOCH:-0}" \
  -C "$dist" -czf "$dist/$name.tar.gz" "$name"
(cd "$dist" && sha256sum "$name.tar.gz" >"$name.tar.gz.sha256")
echo "$dist/$name.tar.gz"
cat "$dist/$name.tar.gz.sha256"
