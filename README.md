<picture>
  <source media="(prefers-color-scheme: dark)" srcset="app/app-icon-dark.png" />
  <source media="(prefers-color-scheme: light)" srcset="app/app-icon.png" />
  <img src="app/app-icon.png" alt="Hisense Monitor Control 应用图标" width="96" height="96" />
</picture>

# Hisense Monitor Control

**把显示器的日常调节，放进菜单栏。**

Hisense Monitor Control 是一款海信显示器控制工具，常驻 **macOS 菜单栏 / Windows 托盘**。通过 DDC/CI 调节亮度、音量、色彩和输入源，不必反复打开显示器 OSD。

基于 Tauri 2，一套界面、双端原生适配。当前以 **海信 27G7S-PRO（G7 Pro）** 实机校准，**不是通用显示器控制工具**；其他型号和固件尚未完成兼容验证。

[界面预览](#界面预览) · [开始使用](#开始使用) · [兼容性与限制](#兼容性与限制) · [本地构建](#本地构建)

## 界面预览

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/macos-panel.png" />
  <source media="(prefers-color-scheme: light)" srcset="docs/images/macos-panel-light.png" />
  <img src="docs/images/macos-panel-light.png" alt="macOS 显示器控制面板：亮度、音量、信号源、色温预设与 K 滑块、RGB 增益" width="360" />
</picture>

macOS 面板界面（数值为 27G7S-PRO 实测数据）；图片随 GitHub 深浅色主题切换。

## 能做什么

| 功能 | 使用方式 |
|---|---|
| 亮度与音量 | 主面板直接拖动滑杆；点击扬声器图标切换静音 |
| 信号源 | 一键切换 USB-C、DP、HDMI 1、HDMI 2 |
| 色温 | 展开切换暖色 / 冷色 / 自定义色温；自定义模式下可调 RGB 增益与色温 K 滑块（K 值换算为 RGB 增益写入） |
| 显示详情 | 查看输出分辨率、系统刷新率、HDR、FreeSync 与 DDC 回报刷新率 |
| 开机自启 | 收在面板底部「开机自启与更新」折叠区；登录后常驻菜单栏或托盘，不自动展开面板 |
| 自动更新 | 启动时与每 6 小时检查；自动下载、校验签名、安装并重启，也可手动检查 |
| 原生外观 | 深浅色玻璃面板、失焦收起、自适应高度；macOS 26+ 支持原生深浅图标 |

控件只在设备支持时显示或开放。调节后会读回确认；部分固件首次写入不生效时会补写一次，失败则提示并恢复显示值。

## 开始使用

### 获取与安装

应用已接入 GitHub Releases 自动更新。**首次使用仍需手动安装带更新能力的版本**；旧版本不会自动获得更新功能。正式安装包在 [Releases](https://github.com/nanshanyi/hisense-monitor-control/releases) 获取；若尚未发布 Release，可按[本地构建](#本地构建)说明生成应用，Windows 也可从 [Build Windows 工作流](.github/workflows/windows.yml)的 Artifacts 获取产物。

| 平台 | 安装方式 |
|---|---|
| macOS | 下载 Apple Silicon 的 `.app.tar.gz` 并解压，将 `Hisense Monitor Control.app` 放进 `/Applications`，再从“应用程序”启动 |
| Windows | 使用构建出的 `*-setup.exe` NSIS 安装包安装；不要继续运行旧目录里复制的 exe |

Mac 应用不显示 Dock 图标，启动后请在**菜单栏右侧**查找；Windows 请查看托盘，图标也可能位于隐藏图标区域。

### 首次连接

1. 在显示器 OSD 中开启 **DDC/CI**，确认显示器已唤醒，并选中连接当前电脑的输入源。
2. 尽量直连电脑的视频输出；部分转接器、扩展坞或外置 KVM 会阻断 DDC。
3. 点击菜单栏 / 托盘图标。连接成功后，顶部会显示读取到的显示器名称及输入源。
4. 调整亮度和音量；需要细调色彩时展开「色温」，可切色温预设或拖动 K 滑块。

开机自启默认关闭，可在面板底部「开机自启与更新」中开启。开启前请先完成安装，避免登录项指向临时构建目录。

> **切换输入源会立即执行。** 切走后，当前电脑可能失去 DDC 通道，无法再从本机切回。请在另一台电脑上切回，或使用显示器 OSD。

### 自动更新

启动时和运行期间每 6 小时自动检查稳定版更新；发现新版后自动下载并校验签名。**下载期间可以继续调节显示器**，安装前会暂停面板交互，等待已排队和正在进行的操作完成，再安装并重启。超过 30 秒仍未完成则取消本次安装，不丢弃原操作。

面板底部「开机自启与更新」折叠区显示当前版本和更新状态，可点击 **「检查更新」**手动重试。没有连接显示器也能更新；检查、下载、签名校验或安装失败不会阻止日常控制。尚无更新索引或发布源暂时不可用时显示“暂无更新信息”，不冒充“已是最新版本”。

更新包签名与操作系统的应用签名是两回事：更新器只安装由项目更新密钥签名的包；当前 macOS 使用 ad-hoc 应用签名，未提供 Developer ID 公证，Windows 也未配置 Authenticode，首次安装可能出现系统安全提示。

## 兼容性与限制

| 项目 | 当前状态 |
|---|---|
| 显示器 | 以海信 27G7S-PRO 实测固件为准，其他型号不保证兼容 |
| macOS | 已在 Apple Silicon Mac、USB-C 连接下实机验证；Intel Mac 和其他接线组合未完成验证 |
| Windows | 提供原生 DDC、托盘和 NSIS 构建；完整 Windows 原生回归验证尚未完成 |
| 外观 | macOS 26+ 使用 Liquid Glass 与原生多外观图标；较旧系统回退磨砂与静态浅色图标。Windows 10/11 使用 Acrylic，默认浅色应用图标 |
| 多显示器 | 自动探测并绑定目标显示器，暂不提供手动显示器选择器 |
| 更新平台 | 正式发布工作流提供 macOS Apple Silicon、Windows x64 更新；其他架构暂无发布包 |
| 快捷键 | 暂无全局快捷键和媒体键控制 |

暖色 / 冷色模式下 RGB 增益只读，切到**自定义**后才能调节。自定义档的色温 K 滑块（3000–10000K）按黑体辐射近似把目标 K 换算成 RGB 增益：6500K 对应 30/30/30，暖端抬高红、冷端抬高蓝，各通道夹在 30–100（实测固件把 RGB 增益下限钳在 30，写 25 读回 30）。这是应用侧的近似映射，并非显示器官方 K 标定。K 滑块始终可拖：在预设档拖动会自动切到「自定义」并写入 RGB；预设档下显示约定 K 值（标准 6500K、暖色 5000K、冷色 9300K，仅作展示）。标准色温只识别当前状态，不提供直接切换；图像模式、区域控光、饱和度、色调、清晰度尚未开放。

### 显示详情不是 OSD 的完整镜像

分辨率、系统刷新率和 HDR 来自操作系统；DDC 回报刷新率来自显示器，**两者都不是游戏实时帧率**。FreeSync 显示的是当前链路可读取到的状态，Windows 暂时显示“未知”。状态读取失败不会阻止已经可用的 DDC 控制。

### 反馈问题

请注明系统、显示器型号 / 固件、连接方式、当前输入源及复现步骤。Windows 的材质、圆角和托盘行为仍需结合实机反馈确认，不保证与 macOS 外观完全一致。

## 常见问题

### 找不到显示器，或刚唤醒时调节失败

确认 DDC/CI 已开启、输入源正确，并尝试直连。显示器休眠时，即使系统还能识别设备名称，DDC 也可能完全无应答；唤醒后等待几秒，再点击面板右上角刷新。

### 为什么切到另一台电脑后，不能从原电脑切回来？

本机的 DDC 通道通常随视频输入一起失效。USB-C 与 DP 双机切换已经做过闭环验证，但切回仍需要另一台电脑或 OSD；HDMI 1/2 已确认码值，完整切换闭环尚未验证。

### 为什么没有“标准”色温按钮？

这台固件中，OSD 的标准和暖色会回报相同的色温码；直接写入该码会切到暖色。虽然恢复出厂色彩可以回到标准，但会重置亮度和色彩参数，所以应用**不把恢复出厂伪装成普通色温切换**，也不提供模拟标准选项。

### 开机自启为什么需要固定安装位置？

登录项必须能找到已安装的应用。Mac 请使用 `/Applications` 中的版本；macOS 13+ 使用原生应用登录项，旧系统使用关联应用身份的 LaunchAgent。旧注册仅在新方式成功启用后移除；系统要求批准时，请到“系统设置 → 通用 → 登录项”中允许应用。Windows 使用当前用户的启动注册项。

## 本地构建

### 开发环境

- Node.js 与 npm（Windows CI 使用 Node.js 22）。
- Rust stable；Windows 使用 MSVC 工具链。
- macOS：Xcode Command Line Tools，提供 `clang` / `make`。
- Windows：Visual Studio Build Tools 的“使用 C++ 的桌面开发”组件，以及 Microsoft Edge WebView2 Runtime。

重新编译 macOS 原生多外观图标需要 **Xcode 26+**；仓库也保留已编译的 `Assets.car`，没有新版完整 Xcode 时使用该资源。应用会打包 `m1ddc` 与状态读取器，运行时无需另外安装 Homebrew 版 `m1ddc`。

### 开发与检查

在仓库根目录执行：

```bash
cd app
npm ci
npm test
npm run tauri dev
```

Rust 检查在 `app/src-tauri` 中执行：

```bash
cargo fmt -- --check
cargo test
```

### 构建 macOS 应用

```bash
cd app
npm ci
npm run tauri build -- --config src-tauri/tauri.ci.conf.json
```

产物为 `app/src-tauri/target/release/bundle/macos/Hisense Monitor Control.app`，构建时已完成 ad-hoc 签名。退出旧应用后，将新应用放进 `/Applications` 再启动。

### 构建 Windows 安装包

在 Windows 的仓库根目录执行：

```powershell
cd app
npm ci
npm run tauri build -- --config src-tauri/tauri.ci.conf.json
```

Tauri 会自动合并 `tauri.windows.conf.json`，NSIS 安装包位于 `app/src-tauri/target/release/bundle/nsis/`。也可运行 **Build Windows** 工作流；产物名包含提交 SHA，便于确认使用的是哪次构建。

上述本地 / 普通 CI 构建关闭更新包生成，**不需要、也不使用项目私钥**，但应用仍可检查正式发布的签名更新。

### 发布签名更新

[Release 工作流](.github/workflows/release.yml)在推送 `v*` 标签时运行，也支持手动执行。发布前同步 `app/package.json`、`app/package-lock.json`、`Cargo.toml`、`Cargo.lock` 和 `tauri.conf.json` 的版本，标签必须为对应的稳定版，如 `v0.2.2`。工作流拒绝覆盖已发布的同版本。

仓库 Actions Secret `TAURI_SIGNING_PRIVATE_KEY` 保存更新私钥；密码通过 `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` 环境变量传入，目前为空。私钥不得放进仓库或共享给普通 PR 构建。更换密钥前必须设计迁移方案：已安装的应用只信任其内置公钥。

工作流先创建草稿，依次构建 macOS ARM64 与 Windows x64，生成签名更新包和 `latest.json`；两端成功且索引校验通过后才公开发布。失败时保持草稿，不把不完整版本推送给用户。

本地生成正式更新包时，不使用 `tauri.ci.conf.json`，通过环境变量提供私钥文件路径及密码。**不要在更新归档生成之后再修改或补签 `.app`**，否则安装包与更新签名可能不一致。

### 只读诊断

Mac 构建后，可在仓库根目录运行：

```bash
"app/src-tauri/target/release/bundle/macos/Hisense Monitor Control.app/Contents/MacOS/hisense-monitor-control" --probe
```

这会打印探测 JSON，不启动图形界面、不执行写入。

### 项目结构

```text
app/
  ui/                    共享 HTML / CSS / JavaScript 面板
  tests/                 前端行为测试
  AppIcon.icon/          macOS 原生多外观图标源文件
  app-icon*.png          深浅色静态图标
  src-tauri/src/
    main.rs              窗口、托盘与原生命令
    ddc.rs               DDC 平台适配与控制项白名单
    macos_autostart.rs    Mac 原生登录项及旧注册迁移
    updater.rs           更新检查、签名下载、安装与重启
    windows_status.rs    Windows 系统显示状态
    windows_frame.rs     Windows 原生边框、圆角与焦点辅助
scripts/                 本机构建、显示状态与图标工具
vendor/m1ddc/            macOS DDC 工具源码与本项目补丁
docs/images/             README 实机截图
```

前端通过 Tauri 命令调用原生能力；后端串行处理 DDC 读写，macOS 调用打包工具，Windows 使用 Win32 物理显示器接口。应用只开放已经确认的控制项，不执行任意厂商命令、寄存器写入或固件操作。

## 技术附录

<details>
<summary>展开显示状态来源、VCP 映射与实机探测记录</summary>

以下是特定设备、固件和接线条件下的测试记录，**不是当前实时读数，也不代表其他型号的行为**。完整原始记录见 [`vcp-scan.txt`](vcp-scan.txt) 与 [`vcp-write-test.txt`](vcp-write-test.txt)。

### 显示状态的读取方式

除“DDC 回报”外，这些是**系统输出/链路状态，不是直接读取 OSD 内部开关**。界面标明 macOS / Windows 数据来源；macOS 实机验证过的间接映射不视为 Windows 上也成立。

| 状态 | macOS | Windows |
|---|---|---|
| 系统分辨率 / 刷新率 | CoreDisplay / CoreGraphics | `QueryDisplayConfig` 的目标输出时序（保留分数刷新率） |
| 系统 HDR | CoreDisplay 私有查询接口 | DXGI `IDXGIOutput6::GetDesc1` 当前输出色彩空间，避免将 SDR 的 ACM 当作 HDR |
| DDC 回报刷新率 | 显示器 `0xAE` | 显示器 `0xAE` |
| FreeSync | 由当前链路宣告的 VRR 能力间接判断，此机已做 OSD 对照 | 尚无已接入的可靠读取接口，显示“未知” |

Windows 按 DDC 目标对应的 `HMONITOR` 匹配 GDI 显示源及 DXGI 输出，不拿主屏状态兜底。镜像路径或单个逻辑显示器对应多台物理设备、无法唯一定位时，对应系统状态保留“未知”。Windows 状态读取的完整实机回归尚未完成。

macOS 实机细节：

- **分辨率**读取目标显示器的实际输出尺寸，不把 HiDPI 渲染缓冲区或逻辑桌面尺寸当作输出分辨率。例如同一模式下分别可能是 3840×2160、4096×2304、2048×1152。
- **刷新率**分别显示系统设定值与显示器 `0xAE` 回报值（单位 0.01 Hz）；实测分别为 144 Hz 与 143.05 Hz，都不代表游戏实时帧率。
- **HDR**通过动态加载的 CoreDisplay 私有查询接口读取系统 HDR 输出状态。此机手动切换 OSD 开→关→开时，读数对应 true→false→true。
- **FreeSync**从对应显示器 IORegistry 的 `SupportsVariableRefreshRate` 读取当前宣告的 VRR 能力；此机已验证与 OSD 开关同步。不能将其等同于系统正在使用 VRR。
- 原生读取器 `display-info` 随应用打包，按 DDC 目标的系统 UUID 匹配同一台显示器，不使用主屏幕数据兜底。接口缺失、读取失败或尚未支持的平台显示“未知”，不影响原有 DDC 控制。
- 这些项目仅用于显示，随手动刷新或面板聚焦刷新更新，不提供开关。

### 实机探测与固件特性

设备：`27G7S-PRO`，Vendor `0x20a3` (HEC) / Model `0x1143`，接 Mac mini 的 USB-C（DP Alt Mode）。

### 已接入的 8 个 DDC 控制项

| 项 | VCP | 实测值 | 值域 | 备注 |
|---|---|---:|---:|---|
| 亮度 luminance | 0x10 | 80→72（OSD 重置后） | 0–100 | |
| 红 / 绿 / 蓝增益 | 0x16 / 0x18 / 0x1A | 28 / 28 / 28 | 0–100 | 预设色温档下只读 |
| 音量 volume | 0x62 | 42 | 按 0–100 显示 | **固件报 max=65535**；`42→chg +10→52→还原 42` 线性已验证 |
| 静音 mute | 0x8D | 1 | 0=静音，1=有声 | 显示器耳机口听音确认，写入与读回均为 0/1，不使用通用 MCCS 的 1/2 |
| 输入源 input | 0x60 | 8（USB-C）/ 7（DP）/ 5（HDMI 1）/ 6（HDMI 2） | max=14 | HDMI 1/2 码值由用户确认，写入切换闭环未验证；切走后旧输入侧 DDC 失联 |
| 色温预设 color_temp | 0x14 | 5（标准/暖色）/ 8、11（冷色）/ 12（自定义） | max=12 | 只接受 5/8/11/12；见下 |

### 色温 0x14 的实测行为（固件有坑）

DDC 写入 `0x14` 后读回 RGB 增益（0x16/18/1A）的结果：

| DDC 写入值 | RGB 增益 | OSD 档位 |
|---:|---|---|
| 5 | 50 / 50 / 42 | 暖色 |
| 8 | 47 / 50 / 47 | 冷色 |
| 11 | 50 / 46 / 42 | 冷色（用户于 2026-12-19 确认） |
| 12 | 28 / 28 / 28 | 自定义（可再调 RGB） |

- 其余值（0–4、6、7、9、10、13…）写入被忽略，读回不变。
- 用户确认写入 11 后 OSD 显示冷色；此前 8 也记录为冷色，但 RGB 分别为 50/46/42 与 47/50/47，不能视为同一配置。按用户要求，菜单仅保留 8 作为可选冷色，11 仅识别当前状态，不再提供切换选项。
- **OSD 回读与 DDC 语义不完全一一对应**：在 OSD 里选“标准”和“暖色”都回读 `0x14=5`，只能靠 RGB 增益区分（暖色固定为 `50/50/42`；标准档的 RGB 回读不固定，实测见过 `28/28/28` 和 `71/72/60`，只要不是暖色那组即判标准）；“冷色”=8/11、“自定义”=12。
- **“标准”不能通过写 `0x14=5` 恢复**（会切到暖色），但已找到另一条 DDC 路径：`0x08=1` 恢复出厂色彩。2026-12-19 在 macOS 实机执行后，回读 `0x14=5`、RGB=28/28/28，用户确认 OSD 为标准。该命令同时把亮度从 80 重置到 100，对比度仍为 50；随后写回亮度 80，标准档保持不变。调用前必须备份亮度，命令后等待 DDC 恢复并读回验证，再写回亮度；RGB 等色彩参数会被重置（对比度 `0x12` 不可写，无需备份）。这条路径尚未接入菜单，Windows 尚未实机验证。
- **预设色温档下直接写 RGB 增益会被忽略**（实测写 28 读回仍为当前预设值），只有 `0x14=12` 自定义档可改。
- **对比度 `0x12` 只能读不能写**：OSD 把对比度从 50 改到 60 后回读 `0x12=60`（读值跟随 OSD），但 DDC 写入 40–100（含标准与自定义色温档）均返回 `Writing` 而读回不变；因此不提供对比度控件。
- `0x14` 偶发第一次 `set` 返回成功但读回旧值，重写一次才生效（后端已加读回不一致补写一次）。

### 其它探测结果

**可写但未纳入界面：**

- `0x6C / 0x6E / 0x70` 黑电平 R/G/B（MCCS Black Level，值 50 / max 255）：写 51 读回 51、还原 50 验证可写。属工厂校准级的 RGB Bias/Offset 参数，对应 OSD 选项不明，未开放。

**假成功（命令返回 0 但读回不变）：** `0x0E` 时钟、`0x3E` 相位、`0x20` 水平位置、`0x30` 垂直位置、`0x1E` 自动设置——模拟输入时代的寄存器，数字接口下不生效。

**未获支持的标准码：** `0x72` 伽马、`0x87` 锐度、`0x8A` 饱和度、`0x8C` TV 锐度、`0x90` 色调、`0x92` TV 黑电平/亮度（均返回 Unsupported VCP code）。注意 `0x92` 不是饱和度；标准码不支持不代表对应的 OSD 设置不存在。曾按其他机型经验尝试的私有码 `0xF4/0xE9/0xE8/0xE7/0xF3` 也返回 Unsupported，不能套用其他厂商的功能名称。

**只读设备信息（全量扫描 0x01–0xFF 只读结果见 [`vcp-scan.txt`](vcp-scan.txt)）：** `0xC0` 使用时长（454 小时）、`0xAE` 垂直刷新率（143.05 Hz）、`0xAC` 水平频率（621.56 kHz）、`0xB2` 子像素结构（RGB 竖条）、`0xB6` 面板技术（LCD）、`0xAA` 屏幕方向、`0xDF` VCP 版本（513=2.1）、`0xC6` Application key（17868）、`0xC8/0xC9` 控制器/固件（22021/0）、`0x69` 当前垂直分辨率（2160）等；另有若干读数不稳定/超限的码（`0x13`、`0x22`、`0x24`、`0x26`、`0x27`、`0x31`、`0x33`、`0x35`、`0x51`、`0x55`、`0x68`、`0xA8`、`0xB4` 等）疑似固件噪声，不建议依赖。

**有应答但未做写入验证（语义不明/有锁定风险）：** `0xCA` OSD 控制、`0xDC`、`0x52`，以及厂商私有区 `0xE1/0xE3/0xFD`；尚未建立与具体 OSD 设置的对应关系，未盲写。

**图像菜单逐项核对（2026-12-19，只读）：** 用户确认 OSD 包含图像模式、区域控光、对比度、饱和度、色调、清晰度、色温。色温已有部分控制，对比度只能读不能写，其余项目的状态如下：

| OSD 项目 | 候选码 | 当前证据 |
|---|---|---|
| 图像模式：竞速、FPS、RPG、MOBA、标准、电影 | `0xDC` | 可读，当前为 0；本机能力串声明 `DC(00 02 03 05)`，与实际六种模式不一致，未确认任何模式映射或写入效果 |
| 对比度 | `0x12` | 可读（OSD 改到 60 后读回 60），DDC 写入被忽略（40–100 均返回 Writing 但读回不变），不提供控制 |
| 区域控光：关、低、高 | 未知 | 尚未定位；不能用 RGB 黑电平代替 |
| 饱和度 | `0x8A` | 返回 Unsupported；OSD 把饱和度调到 40 后重读 58 个可应答码，无可信码变化（仅 `0x51/0xFF` 伪状态），尚未定位其他控制途径 |
| 色调 | `0x90` | 返回 Unsupported；OSD 改动色调后重读 58 个可应答码，同样无可信码变化，尚未定位其他控制途径 |
| 清晰度 | `0x87/0x8C` | 均返回 Unsupported，尚未定位其他控制途径 |

能力串不是完整且准确的实机映射：它声明的输入值 `0x11/0x12/0x0F/0x10` 与已验证的 USB-C=8、DP=7 不符，也未列出实测可用的音量和静音。后续需要经用户同意，由用户在 OSD 中逐项切换、电脑只读对照，不能据清单直接开放控制。

**排除伪状态：** `0xFA/0xFF` 虽有应答，但查询结果会复用前一次查询的数值。交叉读取亮度 100 → 查询该码得到 100，读取对比度 50 → 查询该码得到 50；两码均重复出现此现象，不能当独立状态或控制线索。

**MStar 私有命令入口已实测响应（2026-12-19，仅读身份）：**

- 使用匹配本机 EDID 厂商/型号的 IOAVService 传输，先完成一次有效的亮度读取，再发送原始 DDC/CI payload `CC 36`（完整请求帧 `6E 51 82 CC 36 47`），不是 `Get VCP 0xCC` 或 `Get VCP 0x36`。
- 收到 `6E 9B` 开头、共 30 字节且 XOR 校验通过的回复，返回标识 `MST9U6_PanelCMIM236HGJ_L21`。该字符串仅作为设备返回的平台标识，不据此推断实际面板型号。
- 这证明普通 VCP 扫描未覆盖本机全部接口；目前仅确认私有身份查询，未确认区域控光、图像模式、饱和度、色调、清晰度的私有读写命令，未加入应用控制。
- 查询格式参考 [Xiaomi G Pro 27i 的公开 MStar 协议记录](https://github.com/abdull935/xiaomi-gpro27i-local-dimming/blob/main/docs/PROTOCOL.md)。其控光实现针对其他型号及 `MST9U5` 标识，不能直接套用寄存器地址或参数到本机；本次没有发送寄存器写入、复位或固件操作。

**已移除的电源模式：** `0xD6` 实测可读（当前 1，max 255），曾短暂实现后移除——关屏系统本身就能做，且显示器进入休眠后 DDC 完全无应答、写不回去，唤醒只能靠物理按键，风险大于价值。

**KVM 独立切换调查（2026-12-19，只读）：**

- OSD 选项为 USB-B、USB-C、自动。用户接线为 Mac → USB-C、PC → DP + USB-B；用户确认自动模式下键鼠随信号源切换。因此现有 `0x60` 信号源切换可联动 KVM，但不是已验证的独立 USB 上行控制。
- 用户手动将 KVM 从自动改为 USB-C，电脑分别读取全部 `0x01–0xFF` VCP。仅 `0x0B/0x55` 出现差异；随后交叉读取亮度 60、对比度 50、音量 64，两码均依次回报 60、50、64，证明它们复用其他查询的读数，不能作为 KVM 状态。其他读数没有随此切换变化；USB-B 模式未测试。
- 其他品牌常用的 KVM 码 `0xE7`（Dell）、`0xF3`（ASUS）在本机明确返回 Unsupported，未尝试写入。当前 USB 拓扑中，键鼠所在集线器为 Genesys `05e3:0610`，仅枚举 Hub 类接口，未发现显示器专用 HID 控制接口；不能据此排除未公开的 USB 厂商请求。
- [LG 同平台逆向](https://github.com/shinyquagsire23/lg_display_manager)和 [Samsung MST9U 固件研究](https://github.com/franc1sc0sv/monitor-firmware)依赖各自型号的固件地址或补丁，不是可直接迁移的海信 KVM 命令。继续定位需要本型号固件中的设置表与命令处理函数，或厂商协议资料；目前没有该型号固件包，未定位独立 KVM 命令。
- 用户已恢复自动，DDC 链路保持可读。本次未写未知命令，也未进入 ISP、导出/刷写固件或修改 USB 集线器端口。

**DDC 链路行为：**

- 显示器闲置约 20 分钟自动休眠；休眠时 `display list` 仍能读到 EDID，但所有 `get` 返回 `no valid reply`。
- 唤醒后 1–2 秒内链路不稳（约 1/5 次 `no valid reply`），几秒后恢复；后端对非“Unsupported”错误最多重试两次（120ms / 350ms）。
- 写入使用探测到的目标身份：macOS 每次重新列举，优先按 UUID 定位，缺失时按 EDID 名称查找有应答的链路；Windows 按描述+枚举序号匹配。找不到目标时取消写入。
- Windows 的物理显示器描述通常只是通用驱动名（Generic PnP Monitor）；面板显示名称优先解析注册表 `Enum\DISPLAY\<EDID 型号>\*\Device Parameters` 下 EDID 的 0xFC 显示器名称描述符（如 27G7S-PRO），解析失败时回退到物理描述。DDC 目标匹配仍按物理描述+枚举序号。
- 当前应用只开放既定的 VCP 白名单，不执行任意厂商命令、直接寄存器写入或固件操作。不能据此认为 DDC/CI 通道天然安全：私有命令可能访问底层硬件，不能盲写，也不能保证通过 OSD 重置恢复。

### USB-C / DP 双机切换记录

完整闭环已实测：Mac 写入 `0x60=7` 后画面切到 PC（DP），Mac 读回 `no valid reply`；PC 写入 `0x60=8` 后切回 USB-C，Mac 重新读到 `input=8`。PC 在 DP 输入下读到当前值 `7`，切走后的旧链路曾返回 `0xC0262589`。HDMI 1=`5`、HDMI 2=`6` 已由用户确认，但未完成同样的切换闭环验证。

### 交互与原生外观

- 滑杆写入使用 250ms 防抖；窗口聚焦时最多每 3 秒刷新一次，有待处理的滑杆写入时跳过刷新。折叠状态会记忆，面板固定宽 360px，高度随内容与屏幕可用空间调整。
- Windows 的 WebView 与面板保持透明，使用原生 Acrylic；Windows 11 圆角与无描边由 DWM 设置，不依赖会产生白边的窗口阴影。Windows 10 或系统关闭透明效果时，外观会有所不同。
- macOS 原生多外观图标由 `app/AppIcon.icon` 编译为 `Assets.car`，放入应用资源目录，并通过 `CFBundleIconName=AppIcon` 关联。静态 `.icns` / `.ico` 不具备相同的自动外观选择能力。

</details>

## 许可

本仓库自有代码未声明许可证。`vendor/m1ddc` 来自 [waydabber/m1ddc](https://github.com/waydabber/m1ddc)（MIT），保留其 `LICENSE`。
