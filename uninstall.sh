#!/usr/bin/env bash
# Quita clipo de tu usuario en Linux o macOS. Conserva el historial, los ajustes y las contraseñas del llavero.
set -euo pipefail
if [[ "$(uname)" == Darwin ]]; then
  launchctl bootout "gui/$UID/lab.clipo" 2>/dev/null || true
  "$HOME/.cargo/bin/clipo" stop || true
  rm -f "$HOME/Library/LaunchAgents/lab.clipo.plist"
  cargo uninstall --root "$HOME/.cargo" clipo || true
  echo "clipo is uninstalled. Your history and settings are still here; to delete them too:"
  echo "  rm -r \"$HOME/Library/Application Support/clipo\""
  exit
fi
data="${XDG_DATA_HOME:-$HOME/.local/share}"
systemctl --user disable --now clipo || true
rm -f "$HOME/.config/systemd/user/clipo.service" "$data/applications/clipo.desktop"
rm -f "$data/icons/hicolor/scalable/apps/clipo.svg"
systemctl --user daemon-reload
cargo uninstall --root "$HOME/.cargo" clipo || true
echo "clipo is uninstalled. Your history is still in $data/clipo; to delete it too:"
echo "  rm -r \"$data/clipo\" \"${XDG_CONFIG_HOME:-$HOME/.config}/clipo\""
