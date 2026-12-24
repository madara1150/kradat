#!/bin/bash
# Build helpers, run inside WSL:  bash tools.sh fonts|test|lint|wasm
set -e
. "$HOME/.cargo/env"
export CARGO_TARGET_DIR="$HOME/target"
ROOT="$(cd "$(dirname "$0")" && pwd)"
export KRADAT_FONTS="$ROOT/app/fonts"
# Build from a copy inside Linux: faster disk, and safe when the WSL clock runs ahead of Windows
# (cargo would otherwise think edited files are older than the last build).
W="$HOME/kradat-core"; mkdir -p "$W/src" "$W/tests"
(cd "$ROOT/core" && find . -type f -not -path './target/*') | while read -r f; do
  mkdir -p "$W/$(dirname "$f")"; cmp -s "$ROOT/core/$f" "$W/$f" || cp "$ROOT/core/$f" "$W/$f"
done
(cd "$W" && find src tests -type f) | while read -r f; do [ -e "$ROOT/core/$f" ] || rm -f "$W/$f"; done
cd "$W"
case "$1" in
  fonts)
    T=/usr/share/fonts/truetype; O="$ROOT/app/fonts"; mkdir -p "$O"
    cp $T/tlwg/{Laksaman,Laksaman-Bold,Laksaman-Italic,Laksaman-BoldItalic,Norasi,Norasi-Bold,Norasi-Italic,Norasi-BoldItalic,Loma,Loma-Bold,Loma-Oblique,Loma-BoldOblique,Garuda,Garuda-Bold,Garuda-Oblique,Garuda-BoldOblique}.ttf "$O"
    cp $T/noto/NotoSansThai-{Regular,Bold}.ttf "$O"
    cp $T/liberation/Liberation{Sans,Serif,Mono}-{Regular,Bold,Italic,BoldItalic}.ttf "$O"
    cp $T/crosextra/Carlito-*.ttf "$O" ;;
  test) shift; cargo test --lib "$@" ;;
  lint) cargo clippy --all-targets -- -D warnings ;;
  wasm)
    cargo build --release --target wasm32-unknown-unknown
    wasm-bindgen --target web --no-typescript --out-dir "$ROOT/app/pkg" "$CARGO_TARGET_DIR/wasm32-unknown-unknown/release/kradat_core.wasm"
    ls -la "$ROOT/app/pkg" ;;
esac
