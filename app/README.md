# 构建打造世界修改器 2.2.0

## Windows x64

安装 Rust 稳定工具链（MSVC 目标）、Visual Studio 的「使用 C++ 的桌面开发」工作负载及 Windows SDK 和 PowerShell 7。构建时会调用 Windows 自带的 PowerShell 5.1 校验微软安装程序的签名。

在仓库根目录运行以下命令。

```powershell
pwsh -NoProfile -File .\app\build.ps1
```

构建脚本会把界面、样式及脚本合成到 `app/dist/index.html`，校验版本后使用锁定的依赖编译桌面程序。首次构建需要下载 Cargo 依赖。默认产物为 `app/src-tauri/target/release/ctw-app.exe`。若设置了 `CARGO_TARGET_DIR`，产物位于该目录的 `release` 子目录。

运行程序不需要 Python 或 Node.js。请保留原有应用标识，避免升级后找不到已有的本机配置。

## WebView2 与单文件分发

Windows 版使用系统 WebView2 Runtime。程序启动时先检测运行库，缺少时用 Windows 原生窗口提供「一键安装」。玩家确认后，微软引导程序联网安装运行库，检测成功才创建主窗口。此流程与修改器自身的版本更新分开。

首次构建会从[微软官方地址](https://go.microsoft.com/fwlink/p/?LinkId=2124703)下载 Evergreen Bootstrapper。构建脚本核对 Microsoft Corporation 签名和 WebView2 产品标识，将引导程序嵌入 `ctw-app.exe`。后续构建可以复用已校验的缓存。请勿将下载的 EXE 或用户数据提交到仓库。

若已备好 Cargo 依赖，可通过 `CTW_WEBVIEW2_BOOTSTRAPPER` 指定官网下载的引导程序来离线构建。请使用小型 Bootstrapper，完整离线安装包仅用于目标电脑手动安装。

```powershell
$env:CTW_WEBVIEW2_BOOTSTRAPPER = (Resolve-Path .\MicrosoftEdgeWebview2Setup.exe).Path
$env:CARGO_NET_OFFLINE = 'true'
pwsh -NoProfile -File .\app\build.ps1
```

运行时不调用 PowerShell 安装 WebView2。详见[微软的运行库分发说明](https://learn.microsoft.com/zh-cn/microsoft-edge/webview2/concepts/distribution)。

## 工程布局

- `docs/rust-port/ui-prototype-v6.html` 是主界面模板。`app/player-features.json` 是面向玩家的功能入口表。
- `app/live-data.js` 连接桌面命令与页面。`outfits.js`、`tech-board.js` 和 `director-guide.js` 分别负责装备方案、科技关系和红门工具。
- `app/src-tauri` 是桌面工程。`port/crates` 提供游戏数据、进程接口与存档解析。
- `app/tests` 保存自动化检查。模拟界面和临时测试配置不会进入发行程序。

## 本地检查

先从根目录构建界面，再分别运行两个 Cargo 工作区的测试。

```powershell
pwsh -NoProfile -File .\app\build.ps1 -FrontendOnly
cargo test --locked --manifest-path .\port\Cargo.toml --workspace
cargo test --locked --manifest-path .\app\src-tauri\Cargo.toml --bin ctw-app
```

可选的离线界面检查需要 Python、Playwright 和本机 Google Chrome。以下脚本使用模拟数据，不会提交真实游戏修改。

```powershell
python -m pip install playwright
python -B -X utf8 .\app\tests\test_toolbox_v2.py -v
python -B -X utf8 .\app\tests\test_release_ui.py -v
python -B -X utf8 .\app\tests\test_live_data.py --output .\app\tests\output
```

部分工程内测试需要单独准备本地游戏、存档或历史采样。公开源码不附带个人存档、抓取的进程数据或历史地图样本，依赖这些样本的 `historical-fixtures` 测试默认跳过。不要批量运行 `--ignored`，其中包含会实际改变游戏状态的专项测试。

## 模组库存回归

运行 `python -B -X utf8 app/tests/replay_mod_inventory.py`。脚本使用模拟资源表和构建出的页面，检查 2097 个槽中有 1 个异常时，编号靠后的零库存物品能否正确修改、读回和撤销。测试不会连接游戏。使用 `--output` 指定本地目录可以保存页面截图。

## 版本与发布

[更新中心、签名与本地打包步骤](../docs/UPDATES.md) · [2.2 简要更新说明](../docs/CHANGELOG-v2.2.0.md)

同时更新 Cargo 包版本、Tauri 版本、界面版本和使用说明。请从干净源码构建并记录产物 SHA-256。Release 附件包含单文件程序、旧版兼容文件、更新清单及签名、使用说明、更新日志、源码 ZIP 和校验文件。不要提交构建目录、运行日志、个人配置或签名私钥。
