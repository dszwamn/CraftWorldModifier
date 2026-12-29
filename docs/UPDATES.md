# 2.2 更新与本地构建

Windows 64 位用户下载 `ctw-app.exe` 即可使用。本地构建不会自动发布到 GitHub。

## 检查版本

- 首次启动默认检查正式版，每次启动最多自动查一次。可在「设置与工具 → 更新中心」关闭，也可以点击「检查更新」立即查询。后台检查不会下载 EXE。
- 主渠道访问本项目的 GitHub 最新正式版。遇到限流时，在服务端给出的等待期内改查公开发布页。版本号、摘要和可安装性分别判断。查询失败时仍可打开 [GitHub 发布页](https://github.com/dszwamn/CraftWorldModifier/releases/latest)。
- 提示新版后，可选择一键更新，或先下载再重启。没有可信签名时只提供版本信息和发布页入口。自定义更新源需要单独提供公钥。
- v1.2 识别 `CraftWorldModifier.exe`，备用查询还依赖 `SHA256SUMS.txt` 内同名记录。v2.0.0 没有内置验证公钥，从 2.0.0 升到 2.2 需要手动下载。2.1 用户可通过更新中心升级。已发布的 2.0.0 EXE 不会因更新源码而改变。

## 维护者签名

应用内置的 Ed25519 验证公钥位于 `app/src-tauri/src/updates/official-key.hex`。签名仅覆盖清单，清单绑定版本、产品、平台、渠道、字节数和 EXE 的 SHA-256。应用在下载、安装前及更新助手接管时重新校验。Windows 的 EXE 数字签名需另行处理。

签名私钥由本地维护工具使用 Windows DPAPI 保护，保存在 `%LOCALAPPDATA%\CraftWorldModifierPublisher\update-v1.dpapi`。密钥只供维护者使用，不进仓库、程序或附件。请保留原 Windows 账户和密钥文件。换机或重装系统之前应先做密钥迁移规划，单独复制加密文件通常无法在另一台机器解密。丢失原私钥后，已安装的程序无法信任新密钥，需安排一次手动升级。

现有发布者可运行下列命令核对公钥。若只有公钥没有配套私钥，工具会拒绝替换。开发者和普通玩家无需运行此命令。

```powershell
cargo run --locked --manifest-path .\app\src-tauri\Cargo.toml --example update_release -- init
```

## 准备附件

先从这版源码构建 EXE，再给打包脚本指定一个尚不存在的输出目录。脚本只在本地写文件。可用 `-SourceZip` 附加经检查的源码包，或用 `-ReleaseNotes` 指定简短的无图更新说明。

```powershell
pwsh -NoProfile -File .\app\build.ps1
pwsh -NoProfile -File .\app\prepare-update.ps1 -Executable .\app\src-tauri\target\release\ctw-app.exe -OutputDirectory .\release\v2.2.0
```

默认生成同内容的 `ctw-app.exe` 和 `CraftWorldModifier.exe`、`ctw-app.manifest.json`、`ctw-app.manifest.sig`、`SHA256SUMS.txt` 及简短的版本说明。校验文件应保持原名。生成后不要再修改 EXE 或重新排版签名清单。正式发布时应使用与清单完全相同的版本标签和对应的附件，避免只上传 EXE。

## 验证

```powershell
cargo test --locked --manifest-path .\app\src-tauri\Cargo.toml --bin ctw-app updates::
cargo test --locked --manifest-path .\app\src-tauri\Cargo.toml --example update_release
$env:CTW_TEST_SIGNED_RELEASE = (Resolve-Path .\release\v2.2.0).Path
cargo test --locked --manifest-path .\app\src-tauri\Cargo.toml --bin ctw-app verify_local_release_with_included_key -- --ignored --nocapture
```

最后一项仅在独立临时目录核对本地附件和测试暂存。还可以分别运行 `live_official_feed_and_rate_limit_fallback` 与 `desktop_update_live` 两项联网测试，它们只读取发布信息，不会执行安装。不要批量运行全部忽略测试。
