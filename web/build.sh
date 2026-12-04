#!/bin/sh
# Builds one of the web apps for Vercel. Each app's Vercel service points at a folder under web/
# that has no Cargo.toml, so Vercel treats it as static files instead of a Rust function.
# Usage (from web/editor or web/player): sh ../build.sh <crate> <output folder>
set -eu
crate="$1"
out="$(pwd)/$2"

if ! command -v cargo >/dev/null 2>&1; then
  [ -f "$HOME/.cargo/env" ] || curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
  . "$HOME/.cargo/env"
fi
rustup target add wasm32-unknown-unknown
if ! command -v trunk >/dev/null 2>&1; then
  curl -sSfL https://github.com/trunk-rs/trunk/releases/download/v0.22.2/trunk-x86_64-unknown-linux-gnu.tar.gz \
    | tar -xz -C "$HOME/.cargo/bin"
fi

cd "$(dirname "$0")/../crates/$crate"
trunk build --release --dist "$out"
