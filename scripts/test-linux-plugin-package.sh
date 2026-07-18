#!/usr/bin/env bash
set -euo pipefail

archive="${1:-}"
chemcore_cli="${2:-}"
[[ -f "$archive" && -x "$chemcore_cli" ]] || {
  echo "Usage: scripts/test-linux-plugin-package.sh <archive.tar.gz> <chemcore-cli>" >&2
  exit 2
}

temporary="$(mktemp -d)"
trap 'rm -rf "$temporary"' EXIT
tar -xzf "$archive" -C "$temporary"
package_dir="$(find "$temporary" -mindepth 1 -maxdepth 1 -type d -name 'chemcore-reaction-*-linux-x86_64' -print -quit)"
prefix="$temporary/chemcore-cli"
mkdir -p "$prefix/bin" "$prefix/plugins"
install -m755 "$chemcore_cli" "$prefix/bin/chemcore-cli"

if "$package_dir/install.sh" --chemcore-prefix "$temporary/missing" >/dev/null 2>&1; then
  echo "Installer unexpectedly accepted a missing ChemCore prefix." >&2
  exit 1
fi

"$package_dir/install.sh" --chemcore-prefix "$prefix"
test -x "$prefix/plugins/chemcore-reaction/bin/chemcore-reaction"
test -f "$prefix/plugins/chemcore-reaction/plugin.json"
"$prefix/plugins/chemcore-reaction/bin/chemcore-reaction" --help >/dev/null
"$prefix/plugins/chemcore-reaction/uninstall.sh"
test ! -e "$prefix/plugins/chemcore-reaction"
"$package_dir/install.sh" --chemcore-prefix "$prefix"
test -x "$prefix/plugins/chemcore-reaction/bin/chemcore-reaction"

echo "ChemCore Reaction install/uninstall/reinstall tests passed."
