# wotool

[简体中文](README_zh.md) · [Download](https://github.com/NPCDW/wotool/releases/latest) · [Build from source](#build-from-source)

wotool is a Windows and Linux tray app for reading text from screenshots and translating selected text. Press **F4** to capture text you can't select, or **F2** to translate a selection in another app.

## Install

Choose a package for your operating system and processor from [GitHub Releases](https://github.com/NPCDW/wotool/releases).

| Desktop | Package | How to start |
| --- | --- | --- |
| Windows 10 version 1809 or later, x64 | `wotool_<version>_x64-setup.exe` | Run the installer, then start wotool. |
| Debian or Ubuntu, x64 or ARM64 | `.deb` | Install the package with your package manager, then run `wotool`. |
| Linux, x64 or ARM64 | `.AppImage` | Make the file executable and launch it in an X11 or Wayland session. |

Click the tray icon to open **Settings**. Right-click it to run either action or choose **Quit**. Closing a window keeps wotool running. If the tray icon is missing, see [Linux desktop integration](#linux-desktop-integration).

## First use

### Translate selected text with F2

1. Open **Settings → Translation**. Under **Default translation**, choose **Google Translate** to try translation without an API key. The initial **AI translation** option requires a [provider and model](#translation-providers).
2. Choose the target language and close Settings to save. Select a sentence in another app and press **F2**. The result window shows the source and its translation.
3. To try another translation, edit **Source text**, change the languages or provider, and click **Translate**. Choose **Set as default** to reuse the current options.

Windows copies the selection with `Ctrl+Insert`. Linux reads the `PRIMARY` selection. If **Source text** is empty, paste the text there and click **Translate**. You can adjust the 400 ms selection delay under **General**.

### Recognize text in a screenshot with F4

1. Open **Settings → Text recognition**, choose an [OCR provider](#ocr-providers) and recognition mode, enter the credentials, then close Settings.
2. Press **F4**. On Windows and X11, the screen under the pointer freezes. Drag to select an area and release to start recognition. Press `Esc` or right-click to cancel. On Wayland, choose and confirm the area in the desktop screenshot dialog.
3. Review the text in **Source text**. To retry with a different mode or provider, click **Recognize again**. This reuses the screenshot. To translate the result, correct any errors and click **Translate**.

To change either shortcut, open **Settings → Global hotkeys**, click the current shortcut and press the new keys. **Restore defaults** resets both shortcuts.

## Providers and data

wotool sends the captured image to the selected OCR service. Translating sends the source text to the selected translation service. Each provider sets its own quotas and data handling terms. The local settings file stores API keys and other credentials as plain text.

### OCR providers

| Provider | Fields in Settings | Recognition options |
| --- | --- | --- |
| [Tencent Cloud](https://cloud.tencent.com/document/product/866/35945) | SecretId, SecretKey | General, Accurate, Handwriting |
| [Baidu Cloud](https://cloud.baidu.com/doc/OCR/s/fk3h7xu7h) | API Key, Secret Key | General, Accurate, Handwriting |
| [SpaceOCR](https://ocr.space/OCRAPI) | API Key | Engines 1, 2, 3 and 5, with a language selector |

### Translation providers

| Provider | What to enter under **Translation** |
| --- | --- |
| Google Translate | No credentials required. Uses an unofficial endpoint. |
| [Baidu Translate](https://fanyi-api.baidu.com/product/113) | AppID and SecretKey |
| [DeepLX](https://deeplx.owo.network/) | URL of your translation endpoint and its Authorization header value, if required |
| AI translation | An OpenAI-compatible chat completions URL, API key and model name |

For AI translation, click **Add provider** and give the provider a name. Enter the full URL, such as `https://api.openai.com/v1/chat/completions`. Fill in **API Key** and **Model**. Use **Add model** for additional models on the same endpoint. Under **Default translation**, select the provider and model and choose whether to **Stream** the response.

## Linux desktop integration

**Missing tray icon.** wotool uses StatusNotifierItem. GNOME users can enable an AppIndicator extension. If wotool can't create a tray icon, it opens Settings on startup. Run the same executable again to reopen Settings, for example with `wotool` for a Debian package. The sidebar includes **Screenshot OCR**, **Translate selection** and **Quit**.

**Wayland permissions.** Install `xdg-desktop-portal` and the backend for your desktop, such as `xdg-desktop-portal-kde` or `xdg-desktop-portal-gnome`. Follow the desktop prompts for screenshots and global shortcuts. Support depends on the backend and its version.

**Unavailable shortcuts.** Bind these commands in your desktop's keyboard settings. Replace `/path/to/wotool` with the absolute path to the executable or AppImage.

```sh
/path/to/wotool --ocr
/path/to/wotool --translate
```

Commands go to the running instance. Use `--background` to start in the background and `--quit` to exit. **Start at sign-in** creates `autostart/NPCDW.wotool.desktop` under the XDG configuration directory.

## Settings and updates

Under **General**, choose English or Simplified Chinese, select a system, light or dark theme, and configure startup. Click **Show file** to locate the active settings file.

| Location | Settings file |
| --- | --- |
| Windows user folder | `%LOCALAPPDATA%\NPCDW\wotool\Config\Setting.json` |
| Linux user folder | `~/.config/wotool/Setting.json`, or `$XDG_CONFIG_HOME/wotool/Setting.json` when the variable holds an absolute path |
| **App folder** on either platform | `Config/Setting.json` beside the executable or AppImage |

wotool remembers your chosen location. When loading older settings, it migrates the single `Translate.OpenAi` configuration to `Translate.AiProviders`.

To check for a new version, click **Settings → About → Check for updates**. On Windows and Linux AppImage releases, **Download and install** verifies the package signature before installation. Windows launches the installer. Linux replaces the AppImage in place. Choose **Quit** and reopen the AppImage to finish updating. For Debian packages and builds without an embedded update key, download the new package from [Releases](https://github.com/NPCDW/wotool/releases).

## Build from source

Install stable Rust 1.89 or newer. Run the Cargo commands from the repository root.

**Windows** requires the MSVC Rust toolchain, Visual Studio Build Tools with the **Desktop development with C++** workload, and the Windows SDK.

**Linux** requires an X11 or Wayland session to run the app. On Debian or Ubuntu, install the build tools, desktop libraries and fonts for Chinese text.

```sh
sudo apt install build-essential pkg-config libssl-dev libxkbcommon-dev \
  libxkbcommon-x11-dev libwayland-dev libfontconfig1-dev libx11-6 \
  libxcursor1 libxi6 libxrandr2 xdg-utils fonts-noto-cjk
```

Run the tests and build the release binary on either platform.

```sh
cargo test --locked
cargo build --release --locked
```

Launch `target\release\wotool.exe` on Windows or `./target/release/wotool` on Linux.

<details>
<summary>Maintainers · Release packages and update signing</summary>

Install the version of cargo-packager used by the [Build workflow](.github/workflows/build.yml). Before the first release, generate a key pair in a private directory outside the repository. Reuse it for later releases.

```sh
cargo install cargo-packager --version 0.11.8 --locked
cargo packager signer generate --path wotool.key
```

In the GitHub repository, open **Settings → Secrets and variables → Actions**.

| Type | Name | Value |
| --- | --- | --- |
| Variable | `WOTOOL_UPDATE_PUBKEY` | Contents of `wotool.key.pub` |
| Secret | `CARGO_PACKAGER_SIGN_PRIVATE_KEY` | Contents of `wotool.key` |
| Secret | `CARGO_PACKAGER_SIGN_PRIVATE_KEY_PASSWORD` | Key password, if set |

Bump the version in `Cargo.toml`, commit the matching `Cargo.lock` and push a Git tag. The workflow builds, signs and verifies the packages, then publishes them with their signatures and `updater.json`. The updater compares the running Cargo version with the version in that manifest.

</details>

## Project

wotool began as a WPF rewrite of [WindowsFormsOCR](https://github.com/NPCDW/WindowsFormsOCR) on the `wpf` branch. It later moved to WinUI 3 and now uses Rust and [CPUI](https://github.com/DEEIX-AI/cpui). The project is available under the [MIT License](LICENSE).
