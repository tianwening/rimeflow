#!/bin/sh

set -eu

repo_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$repo_root"

cargo fmt --manifest-path packages/Cargo.toml --all -- --check
cargo clippy --manifest-path packages/Cargo.toml --workspace --all-targets -- -D warnings
cargo test --manifest-path packages/Cargo.toml --workspace

pnpm --dir server typecheck
pnpm --dir server test
pnpm --dir server build
