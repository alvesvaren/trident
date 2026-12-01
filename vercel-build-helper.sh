#!/bin/bash
# Builds the web app on Vercel: a Rust toolchain and wasm-pack for the language server, then Vite.
set -e

echo "Installing rustup..."
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain none
# rustup installs into $CARGO_HOME, which Vercel sets to /rust.
. "${CARGO_HOME:-$HOME/.cargo}/env"

echo "Installing the toolchain pinned in rust-toolchain.toml..."
rustup show active-toolchain || rustup toolchain install

echo "Installing wasm-pack..."
curl https://rustwasm.github.io/wasm-pack/installer/init.sh -sSf | sh -s -- -y

echo "Building the web app..."
export PATH="$(npm prefix -g)/bin:$PATH"
pnpm --dir web build
