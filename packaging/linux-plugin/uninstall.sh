#!/usr/bin/env bash
set -euo pipefail

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
if [[ "$(basename "$script_dir")" == "chemsema-reaction" ]]; then
  plugin_dir="$script_dir"
else
  chemsema_prefix="${CHEMSEMA_HOME:-}"
  while (($#)); do
    case "$1" in
      --chemsema-prefix) chemsema_prefix="$2"; shift 2 ;;
      -h|--help)
        echo "Usage: uninstall.sh [--chemsema-prefix <path>]"
        exit 0
        ;;
      *) echo "Unknown option: $1" >&2; exit 2 ;;
    esac
  done
  if [[ -z "$chemsema_prefix" ]]; then
    chemsema_cli="$(command -v chemsema-cli || true)"
    [[ -n "$chemsema_cli" ]] || { echo "Cannot locate ChemSema CLI." >&2; exit 1; }
    chemsema_cli="$(readlink -f "$chemsema_cli")"
    chemsema_prefix="$(cd "$(dirname "$chemsema_cli")/.." && pwd)"
  fi
  plugin_dir="$chemsema_prefix/plugins/chemsema-reaction"
fi

[[ "$plugin_dir" == */plugins/chemsema-reaction ]] || {
  echo "Refusing unexpected plugin path: $plugin_dir" >&2
  exit 1
}
[[ -d "$plugin_dir" ]] || { echo "ChemSema Reaction is not installed."; exit 0; }

rm -f \
  "$plugin_dir/bin/chemsema-reaction" \
  "$plugin_dir/plugin.json" \
  "$plugin_dir/LICENSE" \
  "$plugin_dir/uninstall.sh"
rmdir "$plugin_dir/bin" "$plugin_dir" 2>/dev/null || true
echo "ChemSema Reaction removed from $plugin_dir"
