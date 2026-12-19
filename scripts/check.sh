#!/usr/bin/env bash
# Every check CI runs. Run this before each commit.
set -euo pipefail
cd "$(dirname "$0")/.."

scripts/check-file-size.sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features

if [ -f web/package.json ]; then
  bun run --cwd web lint
  bun run --cwd web test:lint
  bun run --cwd web format:check
  bun run --cwd web test --watch=false
  bun run --cwd web build
fi
