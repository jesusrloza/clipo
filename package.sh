#!/usr/bin/env bash
# Prepara en dist/ lo que se descarga de cada versión, para el sistema en que se ejecuta. Lo usa la CI.
set -euo pipefail
cd "$(dirname "$0")"
version="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
cargo build --locked --release
rm -rf dist target/package
mkdir -p dist target/package
licenses=target/package/LICENSES.txt
python="$(command -v python3 || command -v python)"
"$python" - "$licenses" <<'PY'
# Las licencias de lo que va dentro del programa: la mayoría pide acompañarlo de su texto.
import json, pathlib, subprocess, sys
host = next(l[6:] for l in subprocess.check_output(["rustc", "-vV"], text=True).splitlines() if l.startswith("host: "))
data = subprocess.check_output(["cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", host])
meta = json.loads(data)
used = {node["id"] for node in meta["resolve"]["nodes"]}
texts = {}
for package in sorted(meta["packages"], key=lambda p: p["name"]):
    if package["id"] not in used or package["name"] == "clipo":
        continue
    folder = pathlib.Path(package["manifest_path"]).parent
    name = f'{package["name"]} {package["version"]} ({package["license"]}) {package["repository"] or ""}'
    files = [f for p in ("", "*/") for w in ("LICEN", "COPYING", "NOTICE", "UNLICENSE", "OFL", "UFL") for f in folder.glob(f"{p}{w}*") if f.is_file()]
    if package["name"] == "epaint_default_fonts":
        files += (folder / "fonts").glob("*.txt")
    for text in {f.read_text("utf-8", "replace").strip() for f in files} or {"(No license file in the package: see its repository.)"}:
        texts.setdefault(text, []).append(name)
parts = [pathlib.Path("LICENSE").read_text("utf-8")]
parts += [f.name + "\n\n" + f.read_text("utf-8") for f in sorted(pathlib.Path("assets").glob("LICENSE*"))]
parts += ["\n".join(names) + "\n\n" + text for text, names in texts.items()]
pathlib.Path(sys.argv[1]).write_text(("\n\n" + "=" * 80 + "\n\n").join(parts) + "\n", "utf-8")
PY

case "$(uname)" in
Linux)
  # El mismo árbol vale para /usr y para ~/.local.
  tree=target/package/clipo
  install -Dm755 target/release/clipo "$tree/bin/clipo"
  install -Dm644 clipo.desktop "$tree/share/applications/clipo.desktop"
  install -Dm644 assets/clipo.svg "$tree/share/icons/hicolor/scalable/apps/clipo.svg"
  # En ~/.local hay que activarlo a mano; el .deb lo deja activado para cada sesión.
  install -Dm644 clipo.service "$tree/share/systemd/user/clipo.service"
  sed -i 's|^ExecStart=.*|ExecStart=%h/.local/bin/clipo daemon|' "$tree/share/systemd/user/clipo.service"
  install -Dm644 "$licenses" "$tree/share/doc/clipo/copyright"
  tar -C target/package --owner=0 --group=0 -czf dist/clipo-linux-x64.tar.gz clipo
  deb=target/package/deb
  mkdir -p "$deb/DEBIAN"
  cp -r "$tree" "$deb/usr"
  units="$deb/usr/lib/systemd/user"
  mkdir -p "$units/graphical-session.target.wants"
  mv "$deb/usr/share/systemd/user/clipo.service" "$units/"
  rm -r "$deb/usr/share/systemd"
  sed -i 's|^ExecStart=.*|ExecStart=/usr/bin/clipo daemon|' "$units/clipo.service"
  ln -s ../clipo.service "$units/graphical-session.target.wants/clipo.service"
  glibc="$(objdump -T target/release/clipo | grep -o 'GLIBC_[0-9.]*' | sort -Vu | tail -1 | cut -d_ -f2)"
  cat >"$deb/DEBIAN/control" <<CONTROL
Package: clipo
Version: $version
Architecture: amd64
Maintainer: jesusrloza <jesusrloza@users.noreply.github.com>
Installed-Size: $(du -sk "$deb/usr" | cut -f1)
Depends: libc6 (>= $glibc), libgcc-s1, libegl1, libgl1, libx11-6, libx11-xcb1, libxcursor1, libxi6, libxkbcommon0, libxkbcommon-x11-0
Recommends: fontconfig, gnome-shell-extension-appindicator, tesseract-ocr, tesseract-ocr-spa
Section: utils
Priority: optional
Homepage: https://github.com/jesusrloza/clipo
Description: searchable clipboard history
 Remembers your texts and screenshots, finds words inside images, keeps
 passwords in the system keychain and makes QR codes. It has no network code.
 It starts with your session.
CONTROL
  dpkg-deb --root-owner-group --build "$deb" dist/clipo-linux-x64.deb
  ;;
Darwin)
  app=target/package/clipo.app/Contents
  mkdir -p "$app/MacOS" "$app/Resources"
  cp target/release/clipo "$app/MacOS/"
  cp assets/clipo.icns "$licenses" "$app/Resources/"
  cat >"$app/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>clipo</string>
<key>CFBundleIdentifier</key><string>io.github.jesusrloza.clipo</string>
<key>CFBundleExecutable</key><string>clipo</string>
<key>CFBundleIconFile</key><string>clipo</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleVersion</key><string>$version</string>
<key>CFBundleShortVersionString</key><string>$version</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
  plutil -lint "$app/Info.plist"
  # Sin certificado de Apple: la firma local solo evita que macOS la dé por dañada.
  codesign --force --sign - target/package/clipo.app
  ditto -c -k --keepParent target/package/clipo.app dist/clipo-macos-arm64.zip
  ;;
*)
  cp target/release/clipo.exe target/package/
  (cd target/package && 7z a -bso0 ../../dist/clipo-windows-x64.zip clipo.exe LICENSES.txt)
  ;;
esac
ls -l dist
