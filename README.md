<p align="center"><img src="https://raw.githubusercontent.com/findex-search/.github/main/profile/logo.png" alt="findex" width="96"></p>

<p align="center"><a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue.svg" alt="License: MIT"></a> <img src="https://img.shields.io/badge/Rust-1.97-b7410e?logo=rust&logoColor=white" alt="Language"> <img src="https://img.shields.io/badge/Windows-10%2B-0078d4" alt="Windows 10+"> <img src="https://img.shields.io/badge/status-alpha-orange" alt="Status: alpha"> <a href="https://findex-search.github.io"><img src="https://img.shields.io/badge/docs-findex--search.github.io-2563eb" alt="Docs"></a> <img src="https://img.shields.io/badge/AI--assisted-yes-8b5cf6" alt="AI-assisted"></p>

# findex for Windows

The findex Windows app: a tray icon over the [findex Agent](https://github.com/findex-search/findex-agent),
which runs as a service and indexes your drives.

Part of **[findex](https://github.com/findex-search)**, a self-hosted, multi-device file search
(works with the Everything app by voidtools).

## What it does

- **Status at a glance:** the icon is blue when up to date, amber while syncing, grey when
  paused or when the Agent isn't running; the tooltip and menu say what's going on.
- **Background sync** on or off (pauses the Agent; it resumes from where it was).
- **Sync now:** reconnects and catches up at full speed.
- **Search…** opens the native [findex search](https://github.com/findex-search/findex-desktop) window; **Open web UI** the browser version.
- **Hold off shutdown while syncing** (on by default, untick to opt out): while a sync or a file
  Transfer runs, Windows lists findex on its shutdown screen ("findex is finishing a sync") and
  waits, up to 2 minutes; "Shut down anyway" still works.

It never reads your drives itself: it talks to the Agent over the local control pipe
`\\.\pipe\findex-agent`, which only SYSTEM, Administrators and the logged-on user may open.

## Install

1. Run the Agent as a service with `--control`, e.g.
   `findex-agent sync C:\ProgramData\findex\state C:\ --watch --control`.
2. Put `findex-tray.exe` in `C:\Program Files\findex` and add it to
   `HKLM\Software\Microsoft\Windows\CurrentVersion\Run` (or start it from the Start menu).

Settings live in `%APPDATA%\findex\tray.json`.

## Build

Cross-builds from Linux: `cargo build --release --target x86_64-pc-windows-gnu`.

## Roadmap

A global hotkey for the search window is next.

> [!NOTE]
> **AI disclosure.** findex is written largely by AI coding agents (Claude, Codex) under the
> direction and review of a human maintainer. Every change goes through strict lints, tests and
> independent AI audits before release, but read the code and keep backups before you trust it
> with your data.

## License

MIT. See [LICENSE](LICENSE).
