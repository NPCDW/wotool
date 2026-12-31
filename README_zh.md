# wotool

[English](README.md)

wotool 是一款运行在 Windows 和 Linux 桌面上的截图识别与划词翻译工具，使用 Rust 和 [CPUI](https://github.com/DEEIX-AI/cpui) 构建。

## 使用

在 Windows 上运行 `wotool.exe`，在 Linux 图形桌面中运行 `./wotool`。单击托盘图标打开设置，在「文字识别」和「机器翻译」中选择默认服务商，按需填写密钥、接口地址和模型名。关闭设置窗口时自动保存。

- **截图识别**　按 `F4`。Windows 和 Linux X11 会冻结鼠标所在显示器的画面，拖选区域后松开鼠标开始识别，按 `Esc` 或单击右键取消。Wayland 会打开系统截图界面，选择区域并确认后开始识别。
- **划词翻译**　选中文字后按 `F2`。Windows 通过 `Ctrl+Insert` 复制选区，Linux 读取 `PRIMARY` 选区。默认等待 400 毫秒，可在「常规」中调整。部分 Linux 应用或桌面限制选区读取，此时可将文字粘贴到结果窗口，再单击「翻译」。
- **结果窗口**　可编辑原文、更换识别模式后重新识别同一张截图，或选择语言、服务商和模型再翻译。勾选「设为默认」会保存当前选择。
- **托盘菜单**　右键单击图标可启动识别、翻译、打开设置或退出。关闭结果和设置窗口后，程序继续在托盘运行。

「常规」支持开机自启、中英文界面和跟随系统、浅色、深色主题。「全局快捷键」可录制组合键、查看冲突或恢复默认值。

### Linux 桌面集成

托盘使用 StatusNotifierItem，GNOME 可通过 AppIndicator 扩展显示图标。检测不到托盘时，程序启动后直接显示设置。关闭窗口后再次运行 `./wotool` 可重新打开设置。设置侧栏也提供截图、翻译和退出按钮。

Wayland 通过桌面门户（xdg-desktop-portal）请求截图和全局快捷键权限，请按系统提示授权。若桌面不支持全局快捷键门户或快捷键被占用，可在系统的自定义快捷键中绑定以下命令，将路径替换为实际的可执行文件绝对路径。

```sh
/path/to/wotool --ocr
/path/to/wotool --translate
```

命令会转发给已运行的实例。使用 `./wotool --background` 在后台启动，使用 `./wotool --quit` 退出。开启登录自启会在 XDG 配置目录的 `autostart/` 下生成 `NPCDW.wotool.desktop`。

## 服务

截图选区和待翻译文本分别发送给所选的识别和翻译服务。各服务的免费额度及使用条件见对应文档。

- [腾讯云](https://cloud.tencent.com/document/product/866/35945) 和 [百度云](https://cloud.baidu.com/doc/OCR/s/fk3h7xu7h) 支持通用、高精度、手写体识别。
- [SpaceOCR](https://ocr.space/OCRAPI) 支持引擎 1、2、3、5 和多种识别语言。
- 翻译支持 [百度翻译](https://fanyi-api.baidu.com/product/113)、谷歌翻译（非官方接口，无需密钥）和 DeepLX（[linux.do](https://linux.do/) 或 [自建](https://deeplx.owo.network/)）。
- AI 翻译支持多个 OpenAI 兼容服务商，每家可配置多个模型。填写完整的对话补全地址（例如 `https://api.openai.com/v1/chat/completions`）、API Key 和模型名，可切换流式和普通输出。

## 配置与升级

- Windows 沿用旧版配置路径，默认位置为 `%LOCALAPPDATA%\NPCDW\wotool\Config\Setting.json`。
- Linux 默认使用 `~/.config/wotool/Setting.json`。若 `XDG_CONFIG_HOME` 为绝对路径，则使用 `$XDG_CONFIG_HOME/wotool/Setting.json`。

两端均可在「常规」中查看文件位置，或切换到程序目录下的 `Config/Setting.json`。旧版 `Translate.OpenAi` 单服务商配置会自动迁移至 `Translate.AiProviders`。

wotool 只在点击「设置 → 关于 → 检查更新」时查询新版本。Windows 安装版和 Linux AppImage 发现新版本后，点击「下载并安装」即可下载并验证签名。Windows 会启动安装程序，AppImage 会原地替换，退出托盘程序再打开即可使用新版本。Deb 用户和未内置更新公钥的自编译版本可通过「发布页」手动升级。

## 构建

安装 Rust 稳定版（1.89 及以上），在项目根目录运行对应平台的命令。

### Linux

需要 X11 或 Wayland 图形会话。以 Debian / Ubuntu 为例，安装构建工具、桌面运行库和中文字体后编译并启动。

```sh
sudo apt install build-essential pkg-config libssl-dev
sudo apt install libxkbcommon0 libxkbcommon-x11-0 libx11-6 libxcursor1 libxi6 libxrandr2 libwayland-client0 libfontconfig1 xdg-utils fonts-noto-cjk
cargo test --locked
cargo build --release --locked
./target/release/wotool
```

Wayland 还需要 `xdg-desktop-portal` 和对应桌面的后端，例如 KDE 的 `xdg-desktop-portal-kde` 或 GNOME 的 `xdg-desktop-portal-gnome`。截图和快捷键支持取决于后端及其版本。

### Windows

在 Windows 10 1809 或更高版本上使用 MSVC 工具链，安装 Visual Studio Build Tools 的「使用 C++ 的桌面开发」工作负载和 Windows SDK。

```powershell
cargo test --locked
cargo build --release --locked
```

生成的 `target\release\wotool.exe` 内嵌默认配置、图标、光标和应用清单。

### 发布与更新签名

首次发布前安装 `cargo install cargo-packager --version 0.11.8 --locked`，在仓库外运行 `cargo packager signer generate --path wotool.key`。将密钥文件内容填入 GitHub 仓库的 Settings → Secrets and variables → Actions，后续版本沿用同一对密钥。

- 在 Variables 中将 `WOTOOL_UPDATE_PUBKEY` 设为 `wotool.key.pub` 的内容。
- 在 Secrets 中将 `CARGO_PACKAGER_SIGN_PRIVATE_KEY` 设为 `wotool.key` 的内容。若设置了密码，将其保存为 `CARGO_PACKAGER_SIGN_PRIVATE_KEY_PASSWORD`。

递增 `Cargo.toml` 中的版本并同步提交 `Cargo.lock`，再推送 Git 标签。Build 工作流会构建并签名 Windows x64 的 NSIS 安装包、Linux x64 和 ARM64 的 Deb 和 AppImage，并将安装包、签名和 `updater.json` 上传到 GitHub Release。应用按清单中的 Cargo 版本号判断是否需要更新。

## 源码

- `src/ui/` 包含 CPUI 设置窗口、结果窗口和共用控件。
- `src/desktop/` 负责 Windows 和 Linux 桌面集成、截图和配置位置管理。
- `src/services/` 实现文字识别和翻译接口。
- `src/config.rs` 和 `src/languages.rs` 管理配置兼容性与各服务的语言列表。

项目最早由 [NPCDW/WindowsFormsOCR](https://github.com/NPCDW/WindowsFormsOCR) 重写为 WPF 版本（`wpf` 分支），之后迁移到 WinUI 3，现使用 Rust 和 CPUI。
