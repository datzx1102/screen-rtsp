#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "$0")/.."
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
shellcheck --severity=warning scripts/*.sh packaging/AppRun
/usr/bin/python3 -m flake8 --select=E9,F --show-source scripts packaging .github/scripts
desktop-file-validate packaging/io.github.screenrtsp.ScreenRTSP.desktop
