#!/usr/bin/env bash
set -euo pipefail

package_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
chemsema_prefix="${CHEMSEMA_HOME:-}"

usage() {
  cat <<'EOF'
Install the ChemSema Reaction plugin.

Usage: ./install.sh [--chemsema-prefix <path>]

The installer requires an existing ChemSema CLI installation. If no prefix is
given, it resolves chemsema-cli from PATH and installs beside it.
EOF
}

while (($#)); do
  case "$1" in
    --chemsema-prefix)
      [[ $# -ge 2 ]] || { echo "--chemsema-prefix requires a path" >&2; exit 2; }
      chemsema_prefix="$2"
      shift 2
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo "Unknown option: $1" >&2
      usage >&2
      exit 2
      ;;
  esac
done

if [[ -z "$chemsema_prefix" ]]; then
  chemsema_cli="$(command -v chemsema-cli || true)"
  [[ -n "$chemsema_cli" ]] || {
    echo "ChemSema CLI is not installed or not on PATH." >&2
    echo "Install ChemSema first, set CHEMSEMA_HOME, or pass --chemsema-prefix." >&2
    exit 1
  }
  chemsema_cli="$(readlink -f "$chemsema_cli")"
  chemsema_prefix="$(cd "$(dirname "$chemsema_cli")/.." && pwd)"
fi

chemsema_prefix="$(cd "$chemsema_prefix" 2>/dev/null && pwd)" || {
  echo "ChemSema prefix does not exist: $chemsema_prefix" >&2
  exit 1
}
chemsema_cli="$chemsema_prefix/bin/chemsema-cli"
plugins_dir="$chemsema_prefix/plugins"
[[ -x "$chemsema_cli" ]] || {
  echo "ChemSema CLI not found at $chemsema_cli" >&2
  exit 1
}
[[ -d "$plugins_dir" ]] || {
  echo "ChemSema plugin directory not found at $plugins_dir" >&2
  echo "Reinstall or update ChemSema CLI before installing plugins." >&2
  exit 1
}
"$chemsema_cli" version --pretty >/dev/null

plugin_dir="$plugins_dir/chemsema-reaction"
mkdir -p "$plugin_dir/bin"
install -m755 "$package_dir/bin/chemsema-reaction" "$plugin_dir/bin/chemsema-reaction"
install -m644 "$package_dir/plugin.json" "$plugin_dir/plugin.json"
install -m644 "$package_dir/LICENSE" "$plugin_dir/LICENSE"
install -m755 "$package_dir/uninstall.sh" "$plugin_dir/uninstall.sh"

"$plugin_dir/bin/chemsema-reaction" --help >/dev/null
echo "ChemSema Reaction installed to $plugin_dir"
echo "Uninstall with: $plugin_dir/uninstall.sh"
