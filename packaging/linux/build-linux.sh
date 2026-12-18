#!/usr/bin/env bash
set -euo pipefail
cargo test --release
cargo build --release
ls -lh target/release/openfrond
