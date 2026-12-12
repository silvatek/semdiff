#!/bin/sh
# Regenerates the semdiff test coverage report from the current tree.
# One run writes three files in the output directory:
#   coverage-annotated.html  one page, with every source file inlined
#   coverage.html            the line, function, and region totals
#   coverage-source/         the per-file llvm-cov pages, index, style.css, and control.js
#
# Usage: scripts/coverage.sh [output-dir]
# The default output directory is target/coverage.
# Requires cargo-llvm-cov 0.6.16, the version that produced the stored report.

set -eu

start=$(pwd)
root=$(CDPATH= cd -- "$(dirname "$0")/.." && pwd)

if [ $# -gt 1 ]; then
  echo "usage: scripts/coverage.sh [output-dir]" >&2
  exit 1
fi

if [ $# -eq 1 ]; then
  out=$1
  case $out in
    /*) ;;
    *) out=$start/$out ;;
  esac
else
  out=$root/target/coverage
fi

cd "$root"
sha=$(git rev-parse HEAD)
if git rev-parse --verify --quiet origin/main >/dev/null \
  && [ "$sha" = "$(git rev-parse origin/main)" ]; then
  label=origin/main
else
  label=HEAD
fi

raw=$(mktemp -d)
trap 'rm -rf "$raw"' EXIT

# cargo-llvm-cov 0.6.16 writes the HTML report under <output-dir>/html.
cargo +nightly llvm-cov --html --show-instantiations --output-dir "$raw"
html=$raw/html
if [ ! -f "$html/index.html" ]; then
  echo "cargo +nightly llvm-cov did not write $html/index.html" >&2
  exit 1
fi

mkdir -p "$out"
python3 "$root/scripts/merge_coverage.py" "$html" "$out" "$sha" "$label"

echo "$out/coverage-annotated.html"
echo "$out/coverage.html"
echo "$out/coverage-source/"
