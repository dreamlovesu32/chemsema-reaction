#!/usr/bin/env bash
set -euo pipefail

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
if [[ "$(basename "$script_dir")" == "chemcore-reaction" ]]; then
  plugin_dir="$script_dir"
else
  chemcore_prefix="${CHEMCORE_HOME:-}"
  while (($#)); do
    case "$1" in
      --chemcore-prefix) chemcore_prefix="$2"; shift 2 ;;
      -h|--help)
        echo "Usage: uninstall.sh [--chemcore-prefix <path>]"
        exit 0
        ;;
      *) echo "Unknown option: $1" >&2; exit 2 ;;
    esac
  done
  if [[ -z "$chemcore_prefix" ]]; then
    chemcore_cli="$(command -v chemcore-cli || true)"
    [[ -n "$chemcore_cli" ]] || { echo "Cannot locate ChemCore CLI." >&2; exit 1; }
    chemcore_cli="$(readlink -f "$chemcore_cli")"
    chemcore_prefix="$(cd "$(dirname "$chemcore_cli")/.." && pwd)"
  fi
  plugin_dir="$chemcore_prefix/plugins/chemcore-reaction"
fi

[[ "$plugin_dir" == */plugins/chemcore-reaction ]] || {
  echo "Refusing unexpected plugin path: $plugin_dir" >&2
  exit 1
}
[[ -d "$plugin_dir" ]] || { echo "ChemCore Reaction is not installed."; exit 0; }

rm -f \
  "$plugin_dir/bin/chemcore-reaction" \
  "$plugin_dir/plugin.json" \
  "$plugin_dir/LICENSE" \
  "$plugin_dir/uninstall.sh"
rmdir "$plugin_dir/bin" "$plugin_dir" 2>/dev/null || true
echo "ChemCore Reaction removed from $plugin_dir"
