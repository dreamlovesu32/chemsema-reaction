#!/usr/bin/env bash
set -euo pipefail

archive="${1:-}"
chemsema_cli="${2:-}"
[[ -f "$archive" && -x "$chemsema_cli" ]] || {
  echo "Usage: scripts/test-linux-plugin-package.sh <archive.tar.gz> <chemsema-cli>" >&2
  exit 2
}

temporary="$(mktemp -d)"
trap 'rm -rf "$temporary"' EXIT
tar -xzf "$archive" -C "$temporary"
package_dir="$(find "$temporary" -mindepth 1 -maxdepth 1 -type d -name 'chemsema-reaction-*-linux-x86_64' -print -quit)"
prefix="$temporary/chemsema-cli"
mkdir -p "$prefix/bin" "$prefix/plugins"
install -m755 "$chemsema_cli" "$prefix/bin/chemsema-cli"

if "$package_dir/install.sh" --chemsema-prefix "$temporary/missing" >/dev/null 2>&1; then
  echo "Installer unexpectedly accepted a missing ChemSema prefix." >&2
  exit 1
fi

"$package_dir/install.sh" --chemsema-prefix "$prefix"
test -x "$prefix/plugins/chemsema-reaction/bin/chemsema-reaction"
test -f "$prefix/plugins/chemsema-reaction/plugin.json"
"$prefix/plugins/chemsema-reaction/bin/chemsema-reaction" --help >/dev/null
"$prefix/plugins/chemsema-reaction/uninstall.sh"
test ! -e "$prefix/plugins/chemsema-reaction"
"$package_dir/install.sh" --chemsema-prefix "$prefix"
test -x "$prefix/plugins/chemsema-reaction/bin/chemsema-reaction"

echo "ChemSema Reaction install/uninstall/reinstall tests passed."
