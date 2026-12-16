#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT_DIR="$ROOT/windows"
SRC_DIR="$ROOT/src-tauri/target/release/bundle/nsis"

mkdir -p "$OUT_DIR"

shopt -s nullglob
srcs=("$SRC_DIR"/*.exe)
if [ ${#srcs[@]} -eq 0 ]; then
  echo "未找到 NSIS 安装包产物：$SRC_DIR" >&2
  exit 1
fi
src="${srcs[0]}"

date_key="$(date +%Y%m%d)"

existing=""
while IFS= read -r f; do
  existing="$f"
done < <(ls "$OUT_DIR" 2>/dev/null | grep -E "^今日事_${date_key}(_[0-9]+)?\.exe$" | sort -V || true)

seq=""
if [ -n "$existing" ]; then
  base="今日事_${date_key}.exe"
  if [ "$existing" = "$base" ]; then
    seq=2
  else
    num="${existing##*_}"
    num="${num%.exe}"
    seq=$((num + 1))
  fi
fi

name="今日事_${date_key}.exe"
if [ -n "$seq" ]; then
  name="今日事_${date_key}_${seq}.exe"
fi

find "$OUT_DIR" -mindepth 1 -maxdepth 1 -type f -exec rm -f {} +
cp "$src" "$OUT_DIR/$name"
echo "已输出安装包：$OUT_DIR/$name"
