<!-- the floor is made of floor -->
# Relay for Windows

This edition uses Rust, GPUI and Windows Raw Input. [Download Relay.exe for Windows x64](https://github.com/jedev3095/relay-rs/releases/latest/download/Relay.exe) and launch it. The interface uses Direct3D. No .NET or WebView2 installation is needed.

Close any other running copy of Relay before using global shortcuts. Windows gives each shortcut to one application. Relay retries unavailable shortcuts every two seconds. Playback and autoclicking require a registered Stop all shortcut.

## Using Relay

Switch on **Settings > Layout > Experimental design** for the black interface with Geist typography and left-hand window controls. Switch it off to return to Classic. Relay remembers your choice and keeps the current macro open.

- F7 toggles recording. The recorder collects global mouse and keyboard input while recording, including input in other applications. Stop before entering private information.
- F8 plays a loaded or recorded macro. F10 stops all activity. During playback and autoclicking, use a physical keyboard for Stop or press Esc with Relay focused. Software-generated keys may be ignored. The Stop all button also works. Only play files you trust.
- Alt+Q toggles autoclicking outside the Relay window. Change the interval and select a mouse button in Settings.
- Relay asks before discarding unsaved recordings or event edits. Load and save use the Windows file picker. Passing a macro path to Relay opens it without running it.
- Click a numeric field, type a replacement, then press Enter or move focus to apply or Esc to cancel. Edit events enables numeric cells, including Windows virtual-key codes in the Key column. Times must be in order.
- Speed and mouse distance accept multipliers from 0.01 to 100. Restore cursor position returns to the starting point before playback. Relative movement uses recorded deltas.
- Settings imports the original Relay configuration on first launch. Changes are stored separately in `%APPDATA%/Relay/rust-settings.json`. Macros use the clear-macro v1 JSON layout.

## Building

Install Rust with rustup and Visual Studio C++ Build Tools with the Windows SDK. The toolchain file selects Rust 1.100.1. From this directory run `cargo test --locked` and `cargo build --release --locked`. The executable is written to `target/release/relay.exe`. Copy it to dist to update the standalone build.
