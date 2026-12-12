#!/usr/bin/env bash
# Windows だけのコード（#[cfg(windows)]）の型と lint を Linux で確かめる（版 3.155.0）。
#
#     bash program/tools/win-clippy.sh            # 中身（作業区の default-members）を x86_64-pc-windows-msvc で clippy（-D warnings）
#     bash program/tools/win-clippy.sh -p lotscope-ui   # 後ろの引数は cargo clippy にそのまま渡す
#
# Linux には MSVC の cl.exe・lib.exe が無く、C を組む箱（libsqlite3-sys の bundled）の build.rs が止まる。clippy は型と lint だけで
# つながないので、出力の印（/Fo・/OUT:）の所に空のファイルを置くだけの作り物を CC_・AR_ に渡す（組んだ物は動かない。clippy にだけ使う）。
# 窓全体が Linux から Windows 向けに組めないときの手（windows クレートに頼る小さな作業用クレート）は CLAUDE.md。
set -euo pipefail
cd "$(dirname "$0")/../../desktop"
rustup target list --installed | grep -qx x86_64-pc-windows-msvc || rustup target add x86_64-pc-windows-msvc
FAKE="$(mktemp -d "${TMPDIR:-/tmp}/win-clippy.XXXXXX")"
trap 'rm -rf "$FAKE"' EXIT
cat > "$FAKE/cl.exe" <<'EOF'
#!/bin/sh
for a in "$@"; do case "$a" in /Fo*|-Fo*) : > "${a#???}";; esac; done
EOF
cat > "$FAKE/lib.exe" <<'EOF'
#!/bin/sh
for a in "$@"; do case "$a" in /OUT:*|-out:*) : > "${a#?????}";; esac; done
EOF
chmod +x "$FAKE/cl.exe" "$FAKE/lib.exe"
CC_x86_64_pc_windows_msvc="$FAKE/cl.exe" AR_x86_64_pc_windows_msvc="$FAKE/lib.exe" \
  cargo clippy --locked --target x86_64-pc-windows-msvc --all-targets "$@" -- -D warnings
