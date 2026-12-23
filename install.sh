#!/usr/bin/env bash
# Instala clipo en Linux o macOS para tu usuario y arranca el daemon; repítelo para actualizar. En Windows: install.ps1
# Con el nombre de un logotipo de docs/logos, lo cambia antes (solo en Linux): ./install.sh tabla
set -euo pipefail
cd "$(dirname "$0")"
bin="$HOME/.cargo/bin/clipo"

if [[ "$(uname)" == Darwin ]]; then
  cargo install --locked --path . --root "$HOME/.cargo"
  agent="$HOME/Library/LaunchAgents/lab.clipo.plist"
  mkdir -p "$(dirname "$agent")"
  cat > "$agent" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>lab.clipo</string>
  <key>ProgramArguments</key><array><string>$bin</string><string>daemon</string></array>
  <key>RunAtLoad</key><true/>
  <key>LimitLoadToSessionType</key><string>Aqua</string>
</dict>
</plist>
PLIST
  launchctl bootout "gui/$UID/lab.clipo" 2>/dev/null || true
  # También para uno arrancado a mano, que impediría arrancar este.
  "$bin" stop
  launchctl bootstrap "gui/$UID" "$agent"
  if ! command -v tesseract >/dev/null; then
    echo "Optional, to search the text in images: brew install tesseract tesseract-lang"
  fi
  echo "Done: look for the clipo icon in the menu bar. Set a shortcut in its Settings."
  exit
fi

data="${XDG_DATA_HOME:-$HOME/.local/share}"
if [[ $# -gt 0 ]]; then
  if [[ ! -f "docs/logos/$1-symbolic.svg" ]]; then
    echo "There is no logo called $1. Choose one of: capas, tabla, clip or idem." >&2
    exit 1
  fi
  cp "docs/logos/$1.svg" assets/clipo.svg
  cp "docs/logos/$1-symbolic.svg" assets/clipo-symbolic.svg
fi
cargo install --locked --path . --root "$HOME/.cargo"
install -Dm644 assets/clipo.svg "$data/icons/hicolor/scalable/apps/clipo.svg"
# GNOME solo relee los iconos si cambia la fecha de esta carpeta.
touch "$data/icons/hicolor"
install -Dm644 clipo.desktop "$data/applications/clipo.desktop"
# La sesión gráfica no siempre tiene ~/.cargo/bin en el PATH.
sed -i "s|^Exec=.*|Exec=\"$bin\"|" "$data/applications/clipo.desktop"
install -Dm644 clipo.service "$HOME/.config/systemd/user/clipo.service"
systemctl --user daemon-reload
systemctl --user enable clipo
# También para uno arrancado fuera del servicio, que impediría arrancar este.
"$bin" stop
systemctl --user start clipo
main=$(systemctl --user show clipo -p MainPID --value)
if pgrep -u "$UID" -f '(^|/)clipo daemon$' | grep -qvx "$main"; then
  echo "Note: another clipo daemon from an older version is running in a terminal. Close it there with Ctrl+C."
fi
if ! command -v tesseract >/dev/null; then
  echo "Optional, to search the text in images, install Tesseract with its Spanish language pack."
  echo "On Ubuntu or Debian: sudo apt install tesseract-ocr tesseract-ocr-spa"
fi
echo "Done: look for the clipo icon in the top bar."
