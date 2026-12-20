<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="app/app-icon-dark.png" />
    <img src="app/app-icon.png" alt="Hisense Monitor Control" width="112" />
  </picture>
</p>

<h1 align="center">Hisense Monitor Control</h1>

<p align="center">
  <b>把海信显示器的日常调节，放进 macOS 菜单栏 / Windows 托盘</b><br>
  亮度、音量、信号源与色温，不必反复按显示器 OSD 按键
</p>

<p align="center">
  <a href="https://github.com/nanshanyi/hisense-monitor-control/releases/latest"><img src="https://img.shields.io/github/v/release/nanshanyi/hisense-monitor-control?style=flat-square&color=00c47f" alt="release"></a>
  <a href="https://github.com/nanshanyi/hisense-monitor-control/actions/workflows/release.yml"><img src="https://github.com/nanshanyi/hisense-monitor-control/actions/workflows/release.yml/badge.svg" alt="build"></a>
  <img src="https://img.shields.io/badge/platform-macOS%20Apple%20Silicon%20%7C%20Windows%20x64-2496ED?style=flat-square" alt="platform">
  <img src="https://img.shields.io/badge/Tauri-2-24C8DB?style=flat-square&logo=tauri&logoColor=white" alt="Tauri 2">
</p>

<p align="center">
  <a href="https://github.com/nanshanyi/hisense-monitor-control/releases/latest"><b>⬇️ 下载最新版本</b></a>
  · <a href="#功能">功能</a>
  · <a href="#安装">安装</a>
  · <a href="#兼容性与限制">兼容性与限制</a>
  · <a href="#常见问题">常见问题</a>
  · <a href="#本地构建">本地构建</a>
</p>

---

基于 **Tauri 2** 的海信显示器控制工具：一套界面，双端原生适配，常驻 **macOS 菜单栏 / Windows 托盘**。通过 DDC/CI 直接调节显示器，不必反复打开 OSD。

当前以 **海信 27G7S-PRO（G7 Pro）** 实机校准，**不是通用显示器控制工具**；其他型号和固件尚未完成兼容验证。

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/macos-panel.png" />
    <img src="docs/images/macos-panel-light.png" alt="macOS 显示器控制面板：亮度、音量、信号源、色温预设与 K 滑块、RGB 增益" width="360" />
  </picture>
</p>

<p align="center"><sub>macOS 面板界面（数值为 27G7S-PRO 实测数据）；图片随 GitHub 深浅色主题切换。</sub></p>

## 功能

| 功能 | 说明 |
|---|---|
| 亮度与音量 | 主面板直接拖动滑杆；点击扬声器图标切换静音 |
| 信号源 | 一键切换 USB-C、DP、HDMI 1、HDMI 2 |
| 色温 | 暖色 / 冷色 / 自定义色温预设；自定义模式下可调 RGB 增益，也可拖动 3000–10000K 滑块（按黑体辐射近似换算为 RGB 增益写入） |
| 显示详情 | 查看输出分辨率、系统刷新率、HDR、FreeSync 与 DDC 回报刷新率（只读） |
| 原生外观 | 深浅色玻璃面板、失焦自动收起、自适应高度；macOS 26+ 支持 Liquid Glass 与原生多外观图标，Windows 10/11 使用 Acrylic |
| 开机自启 | 收在面板底部「开机自启与更新」折叠区，登录后静默驻留，不自动展开面板 |
| 自动更新 | 启动时和每 6 小时检查稳定版更新，自动下载、校验签名、安装并重启；也可手动检查 |

控件只在设备支持时显示或开放。每次调节都会读回确认；部分固件首次写入不生效时会自动补写一次，仍失败则提示并恢复显示值。**所有写入都限定在已探测确认的控制项白名单内**，不执行任意厂商命令、寄存器写入或固件操作。

## 安装

### 下载

从 [Releases](https://github.com/nanshanyi/hisense-monitor-control/releases/latest) 下载最新版本：

| 平台 | 安装包 | 安装方式 |
|---|---|---|
| macOS（Apple Silicon） | `Hisense.Monitor.Control_*_aarch64.app.tar.gz` | 解压为 `Hisense Monitor Control.app`，拖进 `/Applications`，再从“应用程序”启动 |
| Windows（x64） | `Hisense.Monitor.Control_*_x64-setup.exe` | 运行 NSIS 安装包安装 |

> [!NOTE]
> - Mac 应用不显示 Dock 图标，启动后请在**菜单栏右侧**查找；Windows 请在托盘（可能在隐藏图标区域）查找。
> - 尚无正式 Release 时，可按[本地构建](#本地构建)生成应用；Windows 也可从 [Build Windows 工作流](.github/workflows/windows.yml)的 Artifacts 获取产物。
> - 首次使用需要手动安装带更新能力的版本，旧版本不会自动获得更新功能。

> [!IMPORTANT]
> **首次安装会遇到系统安全提示**：当前 macOS 构建为 ad-hoc 签名（未做 Apple 公证），Windows 安装包未配置 Authenticode 签名，GitHub Release 下载的包首次打开可能被系统拦截。
> - **macOS**：若提示“无法验证开发者”，右键 `Hisense Monitor Control.app` → **打开**，或到「系统设置 → 隐私与安全性」底部点**仍要打开**。
> - **Windows**：若 SmartScreen 提示“Windows 已保护你的电脑”，点**更多信息 → 仍要运行**。
>
> 应用内的自动更新使用独立的更新包签名校验，与上述系统应用签名无关。

### 首次连接

1. 在显示器 OSD 中开启 **DDC/CI**，确认显示器已唤醒，并选中连接当前电脑的输入源。
2. 尽量直连电脑的视频输出；部分转接器、扩展坞或外置 KVM 会阻断 DDC。
3. 点击菜单栏 / 托盘图标。连接成功后，顶部会显示读取到的显示器名称及输入源。
4. 调整亮度和音量；需要细调色彩时展开「色温」，可切色温预设或拖动 K 滑块。

开机自启默认关闭，可在面板底部「开机自启与更新」中开启。开启前请先完成安装，避免登录项指向临时构建目录。

> [!WARNING]
> **切换输入源会立即执行。** 切走后，当前电脑可能失去 DDC 通道，无法再从本机切回。请在另一台电脑上切回，或使用显示器 OSD。

### 自动更新

启动时和运行期间每 6 小时自动检查稳定版更新；发现新版后自动下载并校验签名。**下载期间可以继续调节显示器**，安装前会暂停面板交互，等待已排队和正在进行的操作完成，再安装并重启。超过 30 秒仍未完成则取消本次安装，不丢弃原操作。

面板底部「开机自启与更新」折叠区显示当前版本和更新状态，可点击 **「检查更新」**手动重试。没有连接显示器也能更新；检查、下载、签名校验或安装失败不会阻止日常控制。尚无更新索引或发布源暂时不可用时显示“暂无更新信息”，不冒充“已是最新版本”。

## 兼容性与限制

| 项目 | 当前状态 |
|---|---|
| 显示器 | 以海信 27G7S-PRO 实测固件为准，其他型号不保证兼容 |
| macOS | 已在 Apple Silicon Mac、USB-C 连接下实机验证；Intel Mac 和其他接线组合未完成验证 |
| Windows | 提供原生 DDC、托盘和 NSIS 构建；完整 Windows 原生回归验证尚未完成 |
| 多显示器 | 自动探测并绑定目标显示器，暂不提供手动显示器选择器 |
| 快捷键 | 暂无全局快捷键和媒体键控制 |
| 更新平台 | 正式发布工作流提供 macOS Apple Silicon、Windows x64 更新；其他架构暂无发布包 |

**色温滑块是应用侧近似映射。** 暖色 / 冷色模式下 RGB 增益只读，切到「自定义」后才能调节。K 滑块始终可拖：在预设档拖动会自动切到「自定义」并写入 RGB；预设档显示约定 K 值（标准 6500K、暖色 5000K、冷色 9300K，仅作展示）。3000–10000K 按黑体辐射近似换算为 RGB 增益：6500K 对应 30/30/30，暖端抬高红、冷端抬高蓝，各通道夹在 30–100（实测固件把 RGB 增益下限钳在 30，写 25 读回 30）。这不是显示器官方 K 标定。

标准色温只识别当前状态，不提供直接切换；图像模式、区域控光、饱和度、色调、清晰度尚未开放。色温 `0x14` 的固件行为详见 [DDC 实测文档](docs/DDC-NOTES.md#色温-0x14-的实测行为固件有坑)。

**显示详情不是 OSD 的完整镜像。** 分辨率、系统刷新率和 HDR 来自操作系统；DDC 回报刷新率来自显示器，**两者都不是游戏实时帧率**。FreeSync 显示的是当前链路可读取到的状态，Windows 暂时显示“未知”。状态读取失败不会阻止已经可用的 DDC 控制。

## 常见问题

<details>
<summary><b>找不到显示器，或刚唤醒时调节失败？</b></summary>

确认 DDC/CI 已开启、输入源正确，并尝试直连。显示器休眠时，即使系统还能识别设备名称，DDC 也可能完全无应答；唤醒后等待几秒，再点击面板右上角刷新。
</details>

<details>
<summary><b>为什么切到另一台电脑后，不能从原电脑切回来？</b></summary>

本机的 DDC 通道通常随视频输入一起失效。USB-C 与 DP 双机切换已经做过闭环验证，但切回仍需要另一台电脑或 OSD；HDMI 1/2 已确认码值，完整切换闭环尚未验证。
</details>

<details>
<summary><b>为什么没有“标准”色温按钮？</b></summary>

这台固件中，OSD 的标准和暖色会回报相同的色温码；直接写入该码会切到暖色。虽然恢复出厂色彩可以回到标准，但会重置亮度和色彩参数，所以应用**不把恢复出厂伪装成普通色温切换**，也不提供模拟标准选项。
</details>

<details>
<summary><b>开机自启为什么需要固定安装位置？</b></summary>

登录项必须能找到已安装的应用。Mac 请使用 `/Applications` 中的版本；macOS 13+ 使用原生应用登录项，旧系统使用关联应用身份的 LaunchAgent。旧注册仅在新方式成功启用后移除；系统要求批准时，请到“系统设置 → 通用 → 登录项”中允许应用。Windows 使用当前用户的启动注册项。
</details>

## 本地构建

### 环境要求

- Node.js 与 npm（Windows CI 使用 Node.js 22）
- Rust stable；Windows 使用 MSVC 工具链
- macOS：Xcode Command Line Tools，提供 `clang` / `make`
- Windows：Visual Studio Build Tools 的“使用 C++ 的桌面开发”组件，以及 Microsoft Edge WebView2 Runtime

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

<details>
<summary><b>发布签名更新（维护者）</b></summary>

[Release 工作流](.github/workflows/release.yml)在推送 `v*` 标签时运行，也支持手动执行。发布前同步 `app/package.json`、`app/package-lock.json`、`Cargo.toml`、`Cargo.lock` 和 `tauri.conf.json` 的版本，标签必须为对应的稳定版，如 `v0.2.5`。同时在 `docs/releases/<标签>.md` 写好更新说明，工作流会把它作为 Release 正文（没有该文件时回退为 GitHub 自动生成的 compare 链接）。工作流拒绝覆盖已发布的同版本。

仓库 Actions Secret `TAURI_SIGNING_PRIVATE_KEY` 保存更新私钥；密码通过 `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` 环境变量传入，目前为空。私钥不得放进仓库或共享给普通 PR 构建。更换密钥前必须设计迁移方案：已安装的应用只信任其内置公钥。

工作流先创建草稿，依次构建 macOS ARM64 与 Windows x64，生成签名更新包和 `latest.json`；两端成功且索引校验通过后才公开发布。失败时保持草稿，不把不完整版本推送给用户。

本地生成正式更新包时，不使用 `tauri.ci.conf.json`，通过环境变量提供私钥文件路径及密码。**不要在更新归档生成之后再修改或补签 `.app`**，否则安装包与更新签名可能不一致。
</details>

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
    macos_autostart.rs   Mac 原生登录项及旧注册迁移
    updater.rs           更新检查、签名下载、安装与重启
    windows_status.rs    Windows 系统显示状态
    windows_frame.rs     Windows 原生边框、圆角与焦点辅助
scripts/                 本机构建、显示状态与图标工具
vendor/m1ddc/            macOS DDC 工具源码与本项目补丁
docs/images/             README 实机截图
```

前端通过 Tauri 命令调用原生能力；后端串行处理 DDC 读写，macOS 调用打包工具，Windows 使用 Win32 物理显示器接口。

## 技术文档

实机探测、VCP 映射与固件特性等细节见 [`docs/DDC-NOTES.md`](docs/DDC-NOTES.md)；原始扫描记录见 [`vcp-scan.txt`](vcp-scan.txt) 与 [`vcp-write-test.txt`](vcp-write-test.txt)。

## 反馈

请注明系统、显示器型号 / 固件、连接方式、当前输入源及复现步骤。Windows 的材质、圆角和托盘行为仍需结合实机反馈确认，不保证与 macOS 外观完全一致。

## 许可

本仓库自有代码未声明许可证。`vendor/m1ddc` 来自 [waydabber/m1ddc](https://github.com/waydabber/m1ddc)（MIT），保留其 `LICENSE`。
