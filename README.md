<h1 align="center">打造世界修改器</h1>

<p align="center"><strong>Craft The World Modifier</strong> · Steam 单机版 · Windows x64 · 单文件 EXE</p>

<p align="center">
  <a href="https://github.com/dszwamn/CraftWorldModifier/releases/download/v2.2.0/ctw-app.exe"><strong>下载修改器 v2.2.0（EXE）</strong></a>
  <a href="docs/CHANGELOG-v2.2.0.md">更新日志</a>　<a href="docs/Quick-Start-v2.2.0.txt">使用说明</a>
  <a href="docs/screenshots.md">实机截图</a>　
  <a href="https://github.com/dszwamn/CraftWorldModifier/issues/new/choose">反馈问题</a>
</p>

在地图上找矿、放置生物和结构，给矮人批量换装，或把多余装备一起分解。支持实时编辑和离线存档副本。

**v2.2.0** 修复了安装模组后整页库存读不出来的问题。遇到个别异常物品，可以继续查看和修改已核对的物品。点击库存页底部的「已跳过」可查看原因和示例编号。

本版还加入了背包一键回仓、生物属性改造工坊、天气控制和地图多区域框选。

[![地图编辑器在 250% 缩放下显示方块材质、地形、前景与内层查找结果及矮人位置](docs/images/map-editor.png)](docs/images/map-editor.png)

**地图编辑**　放大看地形和物件，点右侧坐标定位。需要改地形时，再打开「允许编辑」。

## 第一次使用

1. 备份存档，启动游戏并进入地图。从 [v2.2.0 下载页](https://github.com/dszwamn/CraftWorldModifier/releases/tag/v2.2.0) 下载 **`ctw-app.exe`**，双击运行。无需安装 Python、Rust 或游戏模组。
2. 程序会自动检测 **Microsoft Edge WebView2**。已有运行库时直接打开。缺少时点击「一键安装」，保持联网，安装并检测通过后会自动打开修改器。
3. 在[游戏总览](docs/screenshots.md#游戏总览)核对金币、法力和矮人数。按 `Ctrl + K` 搜索「批量分解」或「装备方案」，确认预览后再应用。

**升级到 2.2**　v2.1 用户可以在「设置与工具 → 更新中心」检查更新。v2.0.0 用户请先退出旧版，再手动下载。v1.2 保留兼容附件 `CraftWorldModifier.exe`，与 `ctw-app.exe` 内容相同，二选一即可。程序窗口名为「打造世界工具箱」，左下角显示「版本 2.2.0」。

**安装遇到问题？** 可以点击「重新检测」，或从[微软官方下载页](https://developer.microsoft.com/zh-cn/microsoft-edge/webview2/#download-section)获取 WebView2 运行库。离线电脑可从另一台电脑下载 Evergreen 独立安装程序，安装后再打开修改器。

## 2.0 实机截图

点击图片查看原图。以下数字来自截图时的存档，实际内容会随世界和模组变化。

| 给选中的矮人换装 | 只分解勾选的物品 |
| :--- | :--- |
| [![装备方案选中 3 名矮人](docs/images/loadouts.png)](docs/images/loadouts.png) | [![批量分解清单中选中 4 种物品](docs/images/dismantle.png)](docs/images/dismantle.png) |
| 从 12 人中选 3 人换装，武器和饰品保持原样。[装备方案](docs/screenshots.md#装备方案) | 清单保存了 9 种物品，本次只选 4 种。可一键「各留 1 件」。[看返还预览](docs/screenshots.md#返还预览) |

| 沿科技树查配方 | 放置结构前先看范围 |
| :--- | :--- |
| [![基本照明与后续科技的连线](docs/images/technology.png)](docs/images/technology.png) | [![传送门实占范围与两格冲突](docs/images/structures.png)](docs/images/structures.png) |
| 点「基本照明」查看后续科技和配方。最左列集中调整四项全局技能。[查看科技树](docs/screenshots.md#科技树) | 传送门外框是 16 × 10 格，实际占用 136 格。红色标出两处冲突。[查看结构预览](docs/screenshots.md#结构预览) |

[浏览全部 10 张实机截图](docs/screenshots.md) · [配方产量](docs/screenshots.md#配方编辑) · [红门落点](docs/screenshots.md#红门落点) · [查看 2.1 更新日志](docs/CHANGELOG-v2.1.0.md)

## 功能去哪找

「功能总览」按 8 个分类整理了 48 个入口。按 `Ctrl + K` 可直接搜索功能和物品。

| 入口 | 能做什么 |
| --- | --- |
| 基础功能 | 调整金币、法力、经验、昼夜和速度，在对应位置锁定数值。 |
| 生物管理 | 管理居民和英雄，批量换装、背包回仓、生成生物，按个体或地图范围调整体型与生命。 |
| 物品与配方 | 查询零库存物品，修改数量、分类和译名，管理隐藏资源、分解清单、配方、科技与商店。 |
| 魔法工坊 | 调整法术消耗和持续时间，收集掉落物，查看、延长或关闭魔法门。 |
| 世界与辅助 | 调整全图或局部天气、地区气候、常驻效果和工作战斗倍率，安排红门与潘多拉事件。 |
| 地图编辑 | 追加或减去多块选区，分层编辑方块、水位和探索记录，定位结构、传送门与单个物件。 |
| 离线存档 | 创建、校验和恢复快照。在独立副本里编辑存档地图、库存和科技。 |
| 设置与工具 | 查看连接诊断、指定游戏目录、检查更新，在操作记录中撤销或重做受支持的操作。 |

## 在地图上生成生物

1. 进入存档后，在「生物管理 → 居民列表」右上方打开「自由生成」。用中文名或 ID 搜索，取消「仅可选」可以查看受限原因。
2. 在地图上选点，或手动输入 X 和 Y。普通生物可以自由选择多个位置或同点生成。英雄通过雕像招募，从主门到达。
3. 场景生物按单只处理。点「找落点」查看候选位置和范围，核对后再确认生成。是否可用取决于已安装的资料包、本局状态和地形。

4. 搬运小精灵可在掉落物附近选点并观察搬运。单独生成且已识别的无底座斯芬克斯可在「管理斯芬克斯」中唤醒或定点补援。

> 请在副本存档里试用。场景生物只放置本体，唤醒和补援可能引发战斗，船长阵亡可能关闭灯塔，巨型蠕虫会挖掘地形。

## 兼容性与安全提示

- 实时功能以 Steam 单人版构建 `27594712` 为主，其他版本以连接诊断为准。模组改变物品、配方或科技时，请进入地图并刷新数据。若编号、名称或数量无法核实，工具会跳过相关条目。目录整体异常或世界切换时仍会停止操作。
- 同名模组物品、缺少定义的对象和自定义存档格式可能无法编辑。查看「已跳过」或「连接诊断」后，可在反馈时附上模组名称、加载顺序和异常编号。
- 读不到数据时，点击顶部连接状态，或打开「设置与工具 → 连接诊断」。确认已经进入地图、游戏目录正确、两个程序的运行权限一致。
- **分解无法撤销。** 生成、删除和修改地形前请先备份。游戏可能自动保存，恢复存档前请退出游戏。
- 从 2.1 起，可在「设置与工具 → 更新中心」检查新版。安装前会核对更新清单签名和文件校验值。也可[手动下载](https://github.com/dszwamn/CraftWorldModifier/releases)并查看 [SHA-256 校验清单](https://github.com/dszwamn/CraftWorldModifier/releases/download/v2.2.0/SHA256SUMS.txt)。

## 反馈与开发

[提交问题](https://github.com/dszwamn/CraftWorldModifier/issues/new/choose) · [历史版本](https://github.com/dszwamn/CraftWorldModifier/releases) · [源码构建](app/README.md) · [许可说明](LICENSE) · 作者 QQ **2941791497**

反馈时请附工具版本、游戏构建号、复现步骤和报错文字。请先遮盖个人路径，不要公开完整存档。

本项目为非官方单机工具，供个人非商业使用。游戏及模组材料归各自权利人所有。
