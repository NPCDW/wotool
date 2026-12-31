# wotool

[English](README.md) · [下载最新版](https://github.com/NPCDW/wotool/releases/latest) · [从源码构建](#从源码构建)

wotool 是一款常驻 Windows 和 Linux 系统托盘的截图识别与划词翻译工具。遇到无法选中的文字，按 **F4** 截图识别。在其他应用中选中文字后，按 **F2** 即可翻译。

## 安装

在 [GitHub 发布页](https://github.com/NPCDW/wotool/releases)选择与操作系统和处理器架构匹配的安装包。

| 系统 | 安装包 | 启动方式 |
| --- | --- | --- |
| Windows 10 1809 或更高版本，x64 | `wotool_<version>_x64-setup.exe` | 运行安装程序，安装完成后启动 wotool。 |
| Debian 或 Ubuntu，x64 或 ARM64 | `.deb` | 使用包管理器安装，然后运行 `wotool`。 |
| Linux，x64 或 ARM64 | `.AppImage` | 为文件添加执行权限，然后在 X11 或 Wayland 图形会话中运行。 |

单击托盘图标打开「设置」，右键单击可选择「截图识别」「划词翻译」或「退出」。关闭窗口后，wotool 会继续在后台运行。如果看不到托盘图标，请参阅 [Linux 桌面集成](#linux-桌面集成)。

## 首次使用

### 按 F2 划词翻译

1. 打开「设置 → 机器翻译」，在「默认翻译设置」中选择「谷歌翻译」，无需 API 密钥即可试用。初始选项为「AI 翻译」，使用前需要[添加服务商和模型](#翻译服务商)。
2. 选择目标语言，关闭设置窗口以保存。切换到其他应用，选中一句话后按 **F2**，结果窗口会显示原文和译文。
3. 如需重新翻译，可编辑「原文」、调整语言或切换服务商，然后单击「翻译」。勾选「设为默认」即可在下次翻译时沿用当前选项。

Windows 通过 `Ctrl+Insert` 复制选中的文字，Linux 读取 `PRIMARY` 选区。如果「原文」为空，可将文字粘贴到该输入框，再单击「翻译」。划词取词延迟默认为 400 毫秒，可在「常规」中调整。

### 按 F4 截图识别

1. 打开「设置 → 文字识别」，选择[文字识别服务商](#文字识别服务商)和识别模式，填写相应的密钥信息，然后关闭设置窗口。
2. 按 **F4**。在 Windows 和 X11 下，鼠标指针所在显示器的画面会冻结。拖选区域后松开鼠标开始识别，按 `Esc` 或单击鼠标右键可取消。在 Wayland 下，请在系统截图对话框中选择区域并确认。
3. 在「原文」中检查识别结果。切换模式或服务商后，单击「重新识别」即可再次识别同一张截图。如需翻译，可先修正识别错误，再单击「翻译」。

要更改快捷键，请打开「设置 → 全局快捷键」，单击当前快捷键，再按下新的组合键。单击「恢复默认」可重置两个快捷键。

## 服务商与数据处理

截图识别时，wotool 会将截取的图像发送给所选的文字识别服务商。翻译时，wotool 会将原文发送给所选的翻译服务商。使用额度和数据处理条款由各服务商规定。本地配置文件以明文保存 API 密钥等凭据。

### 文字识别服务商

| 服务商 | 设置中需要填写的字段 | 识别选项 |
| --- | --- | --- |
| [腾讯云](https://cloud.tencent.com/document/product/866/35945) | SecretId、SecretKey | 通用、高精度、手写体 |
| [百度云](https://cloud.baidu.com/doc/OCR/s/fk3h7xu7h) | API Key、Secret Key | 通用、高精度、手写体 |
| [SpaceOCR](https://ocr.space/OCRAPI) | API Key | 引擎 1、2、3、5，可选择识别语言 |

### 翻译服务商

| 服务商 | 「机器翻译」中需要填写的内容 |
| --- | --- |
| 谷歌翻译 | 使用非官方接口，无需密钥。 |
| [百度翻译](https://fanyi-api.baidu.com/product/113) | AppID 和 SecretKey |
| [DeepLX](https://deeplx.owo.network/) | 翻译接口的 URL。如果服务需要身份验证，还需填写 Authorization 请求头的值。 |
| AI 翻译 | 兼容 OpenAI 的对话补全接口地址、API 密钥和模型名 |

使用 AI 翻译时，单击「添加服务商」，填写名称和完整的接口地址，例如 `https://api.openai.com/v1/chat/completions`。填写「API Key」和「模型」后，可单击「添加模型」为同一接口配置更多模型。最后在「默认翻译设置」中选择服务商和模型，并按需勾选「流式输出」。

## Linux 桌面集成

**看不到托盘图标** wotool 使用 StatusNotifierItem，GNOME 用户可启用 AppIndicator 扩展。如果无法创建托盘图标，wotool 会在启动时打开设置窗口。再次运行同一个可执行文件即可重新打开设置，例如安装 Debian 软件包后可运行 `wotool`。设置侧栏提供「截图识别」「划词翻译」和「退出」按钮。

**Wayland 权限** 安装 `xdg-desktop-portal` 和对应桌面的后端，例如 `xdg-desktop-portal-kde` 或 `xdg-desktop-portal-gnome`，然后按系统提示授予截图和全局快捷键权限。具体支持情况取决于后端及其版本。

**快捷键不可用** 可在桌面环境的键盘设置中为以下命令绑定快捷键。请将 `/path/to/wotool` 替换为可执行文件或 AppImage 的绝对路径。

```sh
/path/to/wotool --ocr
/path/to/wotool --translate
```

如果 wotool 已在运行，命令会转发给当前实例。使用 `--background` 在后台启动，使用 `--quit` 退出。开启「开机自启」后，wotool 会在 XDG 配置目录下创建 `autostart/NPCDW.wotool.desktop`。

## 设置与更新

在「常规」中可将界面语言设为英语或简体中文，选择跟随系统、浅色或深色主题，并设置开机自启。单击「打开位置」可查看当前使用的配置文件。

| 保存位置 | 配置文件 |
| --- | --- |
| Windows 用户目录 | `%LOCALAPPDATA%\NPCDW\wotool\Config\Setting.json` |
| Linux 用户目录 | 默认为 `~/.config/wotool/Setting.json`。若 `XDG_CONFIG_HOME` 为绝对路径，则使用 `$XDG_CONFIG_HOME/wotool/Setting.json`。 |
| Windows 和 Linux 的「程序目录」 | 可执行文件或 AppImage 所在目录下的 `Config/Setting.json` |

wotool 会记住所选的保存位置。加载旧版配置时，程序会将 `Translate.OpenAi` 中的单服务商配置自动迁移至 `Translate.AiProviders`。

单击「设置 → 关于 → 检查更新」即可查询新版本。Windows 安装版和 Linux AppImage 用户可单击「下载并安装」，程序会在安装前验证软件包签名。Windows 会启动安装程序。Linux 会原地替换 AppImage，请选择「退出」后重新打开 AppImage 以完成更新。使用 Debian 软件包或未内置更新公钥的构建版本时，请前往[发布页](https://github.com/NPCDW/wotool/releases)下载新版本。

## 从源码构建

安装 Rust 1.89 或更高版本的稳定版工具链，在仓库根目录运行 Cargo 命令。

**Windows** 需要 Rust MSVC 工具链、Visual Studio Build Tools 的「使用 C++ 的桌面开发」工作负载和 Windows SDK。

**Linux** 需要在 X11 或 Wayland 图形会话中运行应用。在 Debian 或 Ubuntu 上，可使用以下命令安装构建工具、桌面库和中文字体。

```sh
sudo apt install build-essential pkg-config libssl-dev libxkbcommon-dev \
  libxkbcommon-x11-dev libwayland-dev libfontconfig1-dev libx11-6 \
  libxcursor1 libxi6 libxrandr2 xdg-utils fonts-noto-cjk
```

两个平台均使用以下命令运行测试并构建发布版本。

```sh
cargo test --locked
cargo build --release --locked
```

在 Windows 上运行 `target\release\wotool.exe`，在 Linux 上运行 `./target/release/wotool`。

<details>
<summary>维护者指南 · 发布软件包与更新签名</summary>

安装与 [Build 工作流](.github/workflows/build.yml)相同版本的 cargo-packager。首次发布前，在仓库外的私有目录中生成密钥对，后续版本沿用这对密钥。

```sh
cargo install cargo-packager --version 0.11.8 --locked
cargo packager signer generate --path wotool.key
```

在 GitHub 仓库中打开 **Settings → Secrets and variables → Actions**，按下表配置。

| 类型 | 名称 | 值 |
| --- | --- | --- |
| 变量 | `WOTOOL_UPDATE_PUBKEY` | `wotool.key.pub` 的文件内容 |
| 密钥 | `CARGO_PACKAGER_SIGN_PRIVATE_KEY` | `wotool.key` 的文件内容 |
| 密钥 | `CARGO_PACKAGER_SIGN_PRIVATE_KEY_PASSWORD` | 私钥密码（如已设置） |

递增 `Cargo.toml` 中的版本号，同步提交 `Cargo.lock`，然后推送 Git 标签。工作流会构建软件包、签名并验证签名，再将软件包、签名文件和 `updater.json` 一并发布。更新程序会比较当前应用的 Cargo 版本号与更新清单中的版本号，判断是否有新版本。

</details>

## 项目简介

wotool 最初是 [WindowsFormsOCR](https://github.com/NPCDW/WindowsFormsOCR) 的 WPF 重写版（`wpf` 分支），后来迁移至 WinUI 3，现使用 Rust 和 [CPUI](https://github.com/DEEIX-AI/cpui) 构建。项目采用 [MIT 许可证](LICENSE)。
