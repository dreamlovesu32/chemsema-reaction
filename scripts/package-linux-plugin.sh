#!/usr/bin/env bash
set -euo pipefail

root_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
binary="$root_dir/target/release/chemsema-reaction"
out_dir="$root_dir/dist"
version="0.1.0"

while (($#)); do
  case "$1" in
    --binary) binary="$2"; shift 2 ;;
    --out-dir) out_dir="$2"; shift 2 ;;
    --version) version="$2"; shift 2 ;;
    -h|--help)
      echo "Usage: scripts/package-linux-plugin.sh [--binary <path>] [--out-dir <path>] [--version <value>]"
      exit 0
      ;;
    *) echo "Unknown option: $1" >&2; exit 2 ;;
  esac
done

[[ -x "$binary" ]] || { echo "Plugin binary not found: $binary" >&2; exit 1; }
package_name="chemsema-reaction-${version}-linux-x86_64"
temporary="$(mktemp -d)"
trap 'rm -rf "$temporary"' EXIT
stage="$temporary/$package_name"
mkdir -p "$stage/bin" "$out_dir"

install -m755 "$binary" "$stage/bin/chemsema-reaction"
install -m755 "$root_dir/packaging/linux-plugin/install.sh" "$stage/install.sh"
install -m755 "$root_dir/packaging/linux-plugin/uninstall.sh" "$stage/uninstall.sh"
install -m644 "$root_dir/plugin.json" "$stage/plugin.json"
install -m644 "$root_dir/LICENSE" "$stage/LICENSE"
install -m644 "$root_dir/README.md" "$stage/README.md"

archive="$out_dir/$package_name.tar.gz"
tar -C "$temporary" -czf "$archive" "$package_name"
sha256sum "$archive" > "$archive.sha256"
echo "$archive"
