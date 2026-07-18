#!/usr/bin/env bash
set -euo pipefail

package_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
chemcore_prefix="${CHEMCORE_HOME:-}"

usage() {
  cat <<'EOF'
Install the ChemCore Reaction plugin.

Usage: ./install.sh [--chemcore-prefix <path>]

The installer requires an existing ChemCore CLI installation. If no prefix is
given, it resolves chemcore-cli from PATH and installs beside it.
EOF
}

while (($#)); do
  case "$1" in
    --chemcore-prefix)
      [[ $# -ge 2 ]] || { echo "--chemcore-prefix requires a path" >&2; exit 2; }
      chemcore_prefix="$2"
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

if [[ -z "$chemcore_prefix" ]]; then
  chemcore_cli="$(command -v chemcore-cli || true)"
  [[ -n "$chemcore_cli" ]] || {
    echo "ChemCore CLI is not installed or not on PATH." >&2
    echo "Install ChemCore first, set CHEMCORE_HOME, or pass --chemcore-prefix." >&2
    exit 1
  }
  chemcore_cli="$(readlink -f "$chemcore_cli")"
  chemcore_prefix="$(cd "$(dirname "$chemcore_cli")/.." && pwd)"
fi

chemcore_prefix="$(cd "$chemcore_prefix" 2>/dev/null && pwd)" || {
  echo "ChemCore prefix does not exist: $chemcore_prefix" >&2
  exit 1
}
chemcore_cli="$chemcore_prefix/bin/chemcore-cli"
plugins_dir="$chemcore_prefix/plugins"
[[ -x "$chemcore_cli" ]] || {
  echo "ChemCore CLI not found at $chemcore_cli" >&2
  exit 1
}
[[ -d "$plugins_dir" ]] || {
  echo "ChemCore plugin directory not found at $plugins_dir" >&2
  echo "Reinstall or update ChemCore CLI before installing plugins." >&2
  exit 1
}
"$chemcore_cli" version --pretty >/dev/null

plugin_dir="$plugins_dir/chemcore-reaction"
mkdir -p "$plugin_dir/bin"
install -m755 "$package_dir/bin/chemcore-reaction" "$plugin_dir/bin/chemcore-reaction"
install -m644 "$package_dir/plugin.json" "$plugin_dir/plugin.json"
install -m644 "$package_dir/LICENSE" "$plugin_dir/LICENSE"
install -m755 "$package_dir/uninstall.sh" "$plugin_dir/uninstall.sh"

"$plugin_dir/bin/chemcore-reaction" --help >/dev/null
echo "ChemCore Reaction installed to $plugin_dir"
echo "Uninstall with: $plugin_dir/uninstall.sh"
