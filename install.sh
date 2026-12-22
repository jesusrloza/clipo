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
    echo "Opcional, para buscar por el texto de las imágenes: brew install tesseract tesseract-lang"
  fi
  echo "Listo: busca el icono de clipo en la barra de menús. El atajo se pone en sus Ajustes."
  exit
fi

data="${XDG_DATA_HOME:-$HOME/.local/share}"
if [[ $# -gt 0 ]]; then
  if [[ ! -f "docs/logos/$1-symbolic.svg" ]]; then
    echo "No hay ningún logotipo «$1». Puedes elegir: capas, tabla, clip o idem." >&2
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
  echo "Aviso: hay otro «clipo daemon» abierto a mano, de una versión anterior. Ciérralo con Ctrl+C en su terminal."
fi
if ! command -v tesseract >/dev/null; then
  echo "Opcional, para buscar por el texto de las imágenes, instala Tesseract con su idioma español."
  echo "En Ubuntu o Debian: sudo apt install tesseract-ocr tesseract-ocr-spa"
fi
echo "Listo: busca el icono de clipo en la barra superior."
