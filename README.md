# clipo

[![Release](https://img.shields.io/github/v/release/jesusrloza/clipo)](https://github.com/jesusrloza/clipo/releases/latest)
[![CI](https://github.com/jesusrloza/clipo/actions/workflows/ci.yml/badge.svg)](https://github.com/jesusrloza/clipo/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/github/license/jesusrloza/clipo)](LICENSE)
[![Written in Rust](https://img.shields.io/badge/Rust-2024_edition-b7410e?logo=rust)](Cargo.toml)
[![Linux](https://img.shields.io/badge/Linux-333?logo=linux&logoColor=white)](#install)
[![Windows](https://img.shields.io/badge/Windows-0078d4)](#install)
[![macOS](https://img.shields.io/badge/macOS-555?logo=apple&logoColor=white)](#install)

**Everything you copy, one search away.** clipo remembers your texts and screenshots, finds words inside images, keeps
passwords in your system keychain and turns links into QR codes. One small Rust app for Linux, Windows and macOS, with no
account, no cloud and no telemetry.

![clipo window with the list of recent copies and a covered password](assets/screenshot.png)

## Why clipo

The clipboard forgets everything except the last thing you copied. clipo keeps the rest, and covers the small jobs around
it that usually take another app: saving a snippet, pasting a password, reading text from a screenshot, making a QR code.
If you know Ditto or CopyQ, you already know the idea.

- **Light.** The background process uses about 14 MB of memory and practically no CPU while idle, because it waits for the
  system to report a copy.[^measured] There is no browser engine inside, just one native executable of 21 MB.
- **Private.** clipo has no network code. Your history never leaves your computer.
- **Yours.** The history is a folder of ordinary text and PNG files, not a database only clipo can open.

[^measured]: Resident memory of `clipo daemon` 0.1.0 on Ubuntu with GNOME, with the window closed. Windows and macOS have
    not been measured; there clipo checks a change counter instead of waiting for a notice.

## Features

| | |
|---|---|
| **Search everything** | Texts, aliases, links, password details and the words inside images, ignoring accents, case and a typo in names |
| **Keep passwords safe** | Saved in the system keychain, covered on screen and cleared from the clipboard after 30 seconds |
| **Keep the format** | Bold, lists and links are shown in the preview and pasted as they were, or as plain text if you prefer |
| **Generate passwords** | From 8 to 64 characters, choosing the kinds of characters and avoiding the ones that look alike. Copying one also saves it, and you add the details later |
| **Read images** | Screenshots become searchable text you can copy, using Tesseract on your computer (optional) |
| **Make QR codes** | From any copied link, with your own shapes, colors and logo, saved as reusable profiles |
| **Save snippets** | Give what you reuse an icon and an alias, and it never expires |
| **Recognize content** | Links, emails, colors, paths, JSON, SQL, commands and code get their own icon |
| **Stay on the keyboard** | Open, search, copy and close without touching the mouse |

## Privacy and security

- **Passwords are encrypted by your system**: GNOME Keyring or KWallet, Windows Credential Manager or macOS Keychain.
  clipo's own folder only holds the user, email and URL you add to them.
- **Secrets from other apps are skipped.** clipo does not record what a password manager marks as secret, and marks its own
  passwords the same way.
- **The rest of the history is not encrypted.** It is stored in your home folder, readable only by your user. Set how many
  copies to keep and for how long in the settings, or press `Ctrl+Shift+Delete` to delete everything you have not saved.

The interface is in English or Spanish. Change it in Settings (`Ctrl+,`).

## User guide

The full guide covers setup, shortcuts, passwords, QR codes and where your data lives. It is a web page inside the
repository: clone it and open `docs/index.html` in your browser. Use the selector at the top to switch between English
and Spanish (`docs/es.html`).

## Install

Download clipo for your system.

| System | Download |
|---|---|
| **Ubuntu 24.04 or later, Debian 13 or later** | [clipo-linux-x64.deb](https://github.com/jesusrloza/clipo/releases/latest/download/clipo-linux-x64.deb) |
| **Other Linux** (x64, glibc 2.39 or later) | [clipo-linux-x64.tar.gz](https://github.com/jesusrloza/clipo/releases/latest/download/clipo-linux-x64.tar.gz) |
| **Windows** (x64) | [clipo-windows-x64.zip](https://github.com/jesusrloza/clipo/releases/latest/download/clipo-windows-x64.zip) |
| **macOS** (Apple Silicon) | [clipo-macos-arm64.zip](https://github.com/jesusrloza/clipo/releases/latest/download/clipo-macos-arm64.zip) |

**Ubuntu and Debian.** In the folder with the download, run `sudo apt install ./clipo-linux-x64.deb`, then open clipo from
your applications. From the next session it starts by itself. To remove it, run `sudo apt remove clipo`.

**Other Linux.** On GNOME you need the AppIndicator extension. In the folder with the download, run:

```bash
mkdir -p ~/.local && tar xzf clipo-linux-x64.tar.gz -C ~/.local --strip-components=1
systemctl --user daemon-reload && systemctl --user enable --now clipo
```

**Windows.** Right-click the ZIP, choose **Extract All** and open `clipo.exe`. The first time, Windows may say that it
protected your PC: choose **More info** and then **Run anyway**. Its icon may be behind the arrow next to the clock.
To start it with Windows, press `Win+R`, type `shell:startup` and put a shortcut to `clipo.exe` in that folder.

**macOS.** Open the ZIP and move clipo to Applications. The first time, macOS will not open it: go to **System Settings →
Privacy & Security** and choose **Open Anyway**. To start it with your Mac, add it in **General → Login Items**.

Windows and macOS show those warnings because clipo is not signed with a paid certificate. If you prefer, build it
yourself. To update, choose **Stop watching** in its menu, download the new version and repeat the steps: your history stays.
[All versions](https://github.com/jesusrloza/clipo/releases).

To search the text in images, clipo uses [Tesseract](https://github.com/tesseract-ocr/tesseract). The `.deb` brings it; on
the other systems, the [guide](#user-guide) has the command.

### Build it yourself

This also works on a Mac with Intel. You need a recent version of [Rust](https://rustup.rs).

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
| `Enter` | Copy, with its format if it had one, and close |
| `Shift+Enter` | Copy without format |
| `Ctrl+S` | Save with an icon and alias |
| `Ctrl+P` | Save as a password |
| `Ctrl+G` | Open the password generator |
| `Ctrl+C`, `Ctrl+B`, `Ctrl+U` | Copy the password, user or URL of the selected account |
| `Ctrl+Q` | Make a QR code from the selected link |
| `Ctrl+T` | Copy the text of the selected image |
| `Tab` | Switch between all, saved, passwords and images |
| `Ctrl+Shift+Delete` | Clear the history, except saved copies and passwords |
| `Ctrl+,` | Settings |

To open and close the window with a shortcut, bind `clipo toggle` in your desktop settings on Linux, or set the keys in
clipo's settings on Windows and macOS.

## How it works

clipo is one executable with two roles: a daemon that watches the clipboard and owns the tray icon, and a window that
closes as soon as you copy something or it loses focus.

- **Plain files instead of a database.** Each copy is a file named after the hash of its content, and its date is the last
  time you copied it.
- **Clipboard access per platform.** On Linux the daemon uses X11 through XWayland, because GNOME does not let an unfocused
  Wayland app read the clipboard. Windows and macOS expose a change counter, so there it is enough to watch it.
- **Platform code kept apart.** What is specific to each system lives in `*_linux.rs` and `*_desktop.rs` (Windows and
  macOS).
- **Tested as a real program.** CI runs clippy and the tests, then starts clipo, copies a text and checks that it was saved: on
  Linux for every code change in `main`, and on the three systems for every release.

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

Versions follow [Semantic Versioning](https://semver.org). [RELEASING.md](RELEASING.md) explains which number to raise, how
to publish a release and when CI runs.

## Credits and license

[MIT](LICENSE). Icons by [Lucide](https://lucide.dev) (ISC). The bundled font is Atkinson Hyperlegible Next, under the
[SIL OFL](assets/LICENSE-OFL.txt). Some design ideas come from [Beetroot](https://github.com/mnardit/beetroot-releases).
