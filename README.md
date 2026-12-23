# clipo

[![CI](https://github.com/jesusrloza/clipo/actions/workflows/ci.yml/badge.svg)](https://github.com/jesusrloza/clipo/actions/workflows/ci.yml)

A searchable clipboard history for Linux, Windows and macOS, written in Rust. It keeps texts and screenshots, saves
snippets under an alias and stores passwords encrypted in the system keychain. An alternative to Ditto and CopyQ.

![clipo window with the list of recent copies and a covered password](assets/captura.png)

## Features

- **Instant search** across texts, aliases and the text inside images, ignoring accents and case.
- **Passwords in the system keychain**, always covered on screen and cleared from the clipboard after 30 seconds.
- **Text recognition in images**, done on your computer with Tesseract (optional).
- **QR codes** from any copied link, with custom shapes, colors, logo and reusable profiles.
- **Type detection** for links, emails, colors, paths, JSON, SQL, commands and code.
- **Keyboard first**: open, search, copy and close without touching the mouse.

The interface is in Spanish. The user guide explains the main labels in English.

## User guide

The full guide covers setup, shortcuts, passwords, QR codes and where your data lives. It is a web page inside the
repository: clone it and open `docs/index.html` in your browser. Use the selector at the top to switch between English
and Spanish (`docs/es.html`).

## Install

You need a recent version of [Rust](https://rustup.rs).

**Linux and macOS**

```bash
git clone https://github.com/jesusrloza/clipo
cd clipo
./install.sh
```

**Windows**, in PowerShell

```powershell
git clone https://github.com/jesusrloza/clipo
cd clipo
powershell -ExecutionPolicy Bypass -File install.ps1
```

The installer builds clipo, adds it to your session startup and puts its icon in the tray. To update, run `git pull` and
then the installer again.

- **Linux** needs a C compiler (`sudo apt install build-essential`) and, on GNOME, the AppIndicator extension, which
  Ubuntu includes.
- **Windows** needs the Visual Studio C++ build tools.
- **macOS** needs the command line tools (`xcode-select --install`).
- To read text in images, install Tesseract with its Spanish language pack.

The guide has the exact commands for each system.

## Everyday use

| Key | Action |
|---|---|
| Type | Search |
| `Enter` | Copy and close |
| `Ctrl+S` | Save with an icon and alias |
| `Ctrl+P` | Save as a password |
| `Ctrl+Q` | Make a QR code from the selected link |
| `Tab` | Switch between all, saved, passwords and images |
| `Ctrl+,` | Settings |

To open and close the window with a shortcut, bind `clipo toggle` in your desktop settings on Linux, or set the keys in
clipo's settings on Windows and macOS.

## Privacy

Everything stays on your computer. Passwords saved with `Ctrl+P` are encrypted by GNOME Keyring or KWallet, Windows
Credential Manager or macOS Keychain. **The rest of the history is not encrypted**: it is stored in your home folder,
readable only by your user. clipo skips anything a password manager marks as secret.

## How it works

clipo is one executable with two roles: a daemon that watches the clipboard and owns the tray icon, and a window that
closes as soon as you copy something or it loses focus.

- **Plain files instead of a database.** Each copy is a file named after the hash of its content, and its date is the last
  time you copied it.
- **Clipboard access per platform.** On Linux the daemon uses X11 through XWayland, because GNOME does not let an unfocused
  Wayland app read the clipboard. Windows and macOS expose a change counter, so there it is enough to watch it.
- **Platform code kept apart.** What is specific to each system lives in `*_linux.rs` and `*_desktop.rs` (Windows and
  macOS).
- **Tested as a real program.** On every push, CI runs clippy and the tests on the three systems, then starts clipo, copies
  a text and checks that it was saved.

I develop clipo and use it daily on Ubuntu with GNOME. The Windows and macOS versions have had much less real use, so
please open an issue if something fails.

## Development

```bash
cargo test
cargo build --release      # target/release/clipo
```

From Linux you can check that it compiles for the other two systems, without running it:

```bash
rustup target add x86_64-pc-windows-gnu aarch64-apple-darwin
cargo check --target x86_64-pc-windows-gnu
cargo check --target aarch64-apple-darwin
```

- Type detection uses simple signals (`src/kind.rs`) and only affects the icon and name shown.
- Icons come from the full Lucide set, updated with `cargo update -p lucide-icons`. The ones offered when saving are in
  `ICONS`, in `src/window.rs`.
- Tray icons (`*-symbolic.svg`) use fills only: GNOME recolors them and ignores strokes.

## Credits and license

[MIT](LICENSE). Icons by [Lucide](https://lucide.dev) (ISC). The bundled font is Atkinson Hyperlegible Next, under the
[SIL OFL](assets/LICENSE-OFL.txt). Some design ideas come from [Beetroot](https://github.com/mnardit/beetroot-releases).
