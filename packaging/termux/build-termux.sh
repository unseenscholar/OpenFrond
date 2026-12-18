#!/data/data/com.termux/files/usr/bin/bash
set -euo pipefail
if ! command -v cargo >/dev/null 2>&1; then
    pkg update -y && pkg install -y rust
fi
cargo test --release --no-default-features
cargo build --release --no-default-features
if [[ -n "${PREFIX:-}" && -d "$PREFIX/bin" ]]; then
    cp target/release/openfrond "$PREFIX/bin/openfrond"
    chmod +x "$PREFIX/bin/openfrond"
    echo "Installed! Run: openfrond --open"
fi
