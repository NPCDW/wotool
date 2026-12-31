# wotool

[简体中文](README_zh.md)

wotool is a screenshot OCR and translation app for Windows and Linux desktops, built with Rust and [CPUI](https://github.com/DEEIX-AI/cpui).

## Usage

Run `wotool.exe` on Windows or `./wotool` in a Linux desktop session. Click the tray icon to open Settings. Choose default providers under **Text recognition** and **Translation**, then enter the credentials, endpoint and model names required by each provider. Closing Settings saves your changes.

- **Screenshot OCR** — Press `F4`. On Windows and Linux X11, drag over the frozen image of the monitor under the pointer. Release to start recognition, or press `Esc` or right-click to cancel. On Wayland, select and confirm the area in the desktop screenshot dialog.
- **Translate selection** — Select text and press `F2`. Windows uses `Ctrl+Insert` to copy the selection. Linux reads the `PRIMARY` selection. Adjust the default 400 ms delay in General. If the Linux desktop or application restricts access to the selection, paste the text in the result window and click **Translate**.
- **Results** — Edit the source text, run recognition again on the same screenshot or change the language, provider or model and translate again. Select **Set as default** to save your choices.
- **Tray menu** — Right-click the icon to start either action, open Settings or exit. Closing the settings and result windows keeps wotool running in the tray.

General includes start at sign-in, English and Simplified Chinese interfaces, and system, light and dark themes. Global hotkeys lets you record shortcuts, check for conflicts and restore defaults.

### Linux desktop integration

The tray uses StatusNotifierItem. GNOME users can add an AppIndicator extension. If no tray is detected, wotool opens Settings on launch. Run `./wotool` again to reopen Settings. The sidebar also provides buttons for OCR, translation and quitting.

On Wayland, follow the desktop portal prompts to allow screenshots and global shortcuts. If the shortcuts are unavailable, bind these commands in your desktop's keyboard settings, using the absolute path to the executable.

```sh
/path/to/wotool --ocr
/path/to/wotool --translate
```

Commands go to the running instance if one exists. Use `./wotool --background` to start in the background and `./wotool --quit` to exit. Enabling start at sign-in creates `autostart/NPCDW.wotool.desktop` under the XDG configuration directory.

## Providers

wotool sends the selected screenshot area to the configured OCR service and the text to the chosen translation service. See the providers’ documentation for quotas and availability.

- [Tencent Cloud](https://cloud.tencent.com/document/product/866/35945) and [Baidu Cloud](https://cloud.baidu.com/doc/OCR/s/fk3h7xu7h) support general, high-accuracy and handwriting recognition.
- [SpaceOCR](https://ocr.space/OCRAPI) supports engines 1, 2, 3 and 5 and multiple recognition languages.
- Translation supports [Baidu Translate](https://fanyi-api.baidu.com/product/113), Google Translate (unofficial endpoint, no API key required) and DeepLX ([linux.do](https://linux.do/) or [self-hosted](https://deeplx.owo.network/)).
- AI translation supports multiple OpenAI-compatible providers with multiple models each. Enter the full chat completions URL (for example, `https://api.openai.com/v1/chat/completions`), API key and model name. You can switch between streaming and ordinary responses.

## Configuration and upgrades

- Windows retains your previous settings location and defaults to `%LOCALAPPDATA%\NPCDW\wotool\Config\Setting.json`.
- Linux uses `~/.config/wotool/Setting.json` by default or `$XDG_CONFIG_HOME/wotool/Setting.json` when `XDG_CONFIG_HOME` is an absolute path.

In General you can locate the file or switch to `Config/Setting.json` in the app folder. Legacy `Translate.OpenAi` settings migrate automatically to `Translate.AiProviders`.

wotool checks for updates only when you click **Settings → About → Check for updates**. On Windows and Linux AppImage releases, click **Download and install** to download and verify the signed update. Windows launches the installer. Linux replaces the AppImage in place. Quit wotool from the tray and reopen it to use the new AppImage. For Deb packages and builds without an embedded update key, use the **Releases** link to upgrade manually.

## Build

Install stable Rust 1.89 or newer and run the commands for your platform from the project root.

### Linux

Use an X11 or Wayland desktop session. On Debian or Ubuntu, install the build tools, runtime libraries and fonts for Chinese text, then build and launch wotool.

```sh
sudo apt install build-essential pkg-config libssl-dev
sudo apt install libxkbcommon0 libxkbcommon-x11-0 libx11-6 libxcursor1 libxi6 libxrandr2 libwayland-client0 libfontconfig1 xdg-utils fonts-noto-cjk
cargo test --locked
cargo build --release --locked
./target/release/wotool
```

Wayland also requires `xdg-desktop-portal` and a desktop backend such as `xdg-desktop-portal-kde` or `xdg-desktop-portal-gnome`. Screenshot and shortcut support depends on the backend and its version.

### Windows

Use Windows 10 1809 or later with the MSVC toolchain, Visual Studio Build Tools with the Desktop development with C++ workload, and the Windows SDK.

```powershell
cargo test --locked
cargo build --release --locked
```

The resulting `target\release\wotool.exe` embeds the default settings, icon, cursor and application manifest.

### Releases and update signing

Before the first release, run `cargo install cargo-packager --version 0.11.8 --locked` and generate a key pair outside the repository with `cargo packager signer generate --path wotool.key`. In the GitHub repository, open Settings → Secrets and variables → Actions. Reuse the same keys for subsequent releases.

- Set the variable `WOTOOL_UPDATE_PUBKEY` to the contents of `wotool.key.pub`.
- Set the secret `CARGO_PACKAGER_SIGN_PRIVATE_KEY` to the contents of `wotool.key`. If you set a password, store it in the secret `CARGO_PACKAGER_SIGN_PRIVATE_KEY_PASSWORD`.

Bump the version in `Cargo.toml`, commit the matching `Cargo.lock` and push a Git tag. The Build workflow builds and signs Windows x64 NSIS and Linux x64 and ARM64 Deb and AppImage packages, then uploads the packages, signatures and `updater.json` to GitHub Releases. The updater compares the Cargo versions in the running app and the manifest.

## Source layout

- `src/ui/` contains the CPUI settings and result windows and shared controls.
- `src/desktop/` handles Windows and Linux integration, capture and configuration locations.
- `src/services/` implements OCR and translation providers.
- `src/config.rs` and `src/languages.rs` handle settings compatibility and provider language lists.

The project began as a WPF rewrite of [NPCDW/WindowsFormsOCR](https://github.com/NPCDW/WindowsFormsOCR) on the `wpf` branch. It later moved to WinUI 3 and now uses Rust and CPUI.
