#!/bin/sh
# Builds one of the web apps for Vercel. Each app's Vercel service points at a folder under web/
# that has no Cargo.toml, so Vercel treats it as static files instead of a Rust function.
# Usage (from web/editor or web/player): sh ../build.sh <crate> <output folder>
set -eu
crate="$1"
out="$(pwd)/$2"

# On Vercel, skip the whole build when nothing the app is made from has changed since its last
# successful build: the pages built then are kept in .vercel/cache and copied back as they are.
# The key covers the app's crate, the crates it uses, the workspace files and this script.
root="$(cd "$(dirname "$0")/.." && pwd)"
pages_cache="$root/.vercel/cache/pages-$crate"
key="$(cd "$root" && find "crates/$crate" crates/frames-core crates/frames-render \
  Cargo.toml Cargo.lock rust-toolchain.toml web/build.sh \
  -type f -not -path '*/dist/*' -not -path '*/target/*' -print0 \
  | LC_ALL=C sort -z | xargs -0 sha256sum | sha256sum | cut -c1-16)"
if [ -n "${VERCEL:-}" ] && [ -f "$pages_cache/$key.ok" ]; then
  echo "$crate: no changes since the last build ($key), reusing its pages."
  rm -rf "$out" && mkdir -p "$out" && cp -R "$pages_cache/pages/." "$out/"
  exit 0
fi
echo "$crate: building ($key)."

if ! command -v cargo >/dev/null 2>&1; then
  [ -f "$HOME/.cargo/env" ] || curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
  . "$HOME/.cargo/env"
fi
# Vercel builds the API, editor and player at the same time, and each installs the toolchain named
# in rust-toolchain.toml. Sharing one folder makes the downloads collide, so each web app gets its
# own; and if a download still fails, wait and try again.
if [ -n "${VERCEL:-}" ]; then
  export RUSTUP_HOME="$HOME/.rustup-$crate"
  # Vercel keeps .vercel/cache (at the repo root) between successful builds, so compiled code
  # lands there and later builds only recompile what changed. Editor and player share it.
  export CARGO_TARGET_DIR="$(cd "$(dirname "$0")/.." && pwd)/.vercel/cache/wasm-target"
  # Release builds normally recompile a whole crate on any change; incremental keeps the rest.
  export CARGO_INCREMENTAL=1
fi
for try in 1 2 3 4 5; do
  rustup toolchain install && rustup target add wasm32-unknown-unknown && break
  [ "$try" = 5 ] && exit 1
  sleep 15
done

if ! command -v trunk >/dev/null 2>&1; then
  # One folder per app: the editor and player build at the same time, and one would overwrite
  # trunk while the other is running it.
  bin="$HOME/.local/trunk-$crate"
  mkdir -p "$bin"
  # The musl build is static: Vercel's image has an older glibc than the gnu build needs.
  curl -sSfL https://github.com/trunk-rs/trunk/releases/download/v0.22.2/trunk-x86_64-unknown-linux-musl.tar.gz \
    | tar -xz -C "$bin"
  export PATH="$bin:$PATH"
fi

cd "$(dirname "$0")/../crates/$crate"
trunk build --release --dist "$out"

if [ -n "${VERCEL:-}" ]; then
  rm -rf "$pages_cache" && mkdir -p "$pages_cache/pages"
  cp -R "$out/." "$pages_cache/pages/" && touch "$pages_cache/$key.ok"
fi
