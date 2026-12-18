# G7Pro Control

海信 **27G7S-PRO（G7 Pro）** 4K MiniLED 显示器的 DDC/CI 控制面板 —— 常驻 macOS 菜单栏 / Windows 托盘，点开即可调亮度、对比度、色彩、音量、输入源并保存预设。基于 **Tauri 2**，一套代码双端共用。

> **定位：只针对海信显示器（以 27G7S-PRO / G7 Pro 实测校准），不做通用 DDC/CI 工具**。VCP 码、值域、色温档位与各固件坑点均来自这台实机探测；同品牌其它型号可能有差异，未做兼容。

## 功能（v0.1）

| 区块 | 内容 | 对应 VCP |
|---|---|---|
| 信号源 | USB-C（已确认 `8`）；DP / HDMI 1 / HDMI 2 置灰待实测 | 0x60 |
| 画质 | 亮度、对比度 | 0x10 / 0x12 |
| 音量 | 滑杆 + 静音按钮 | 0x62 / 0x8D |
| 色彩（折叠） | 红 / 绿 / 蓝增益，摘要常显 | 0x16 / 0x18 / 0x1A |
| 高级（折叠） | 原始 VCP 入口留空，待 capabilities 接入 | — |
| 预设 | 保存 / 应用 / 删除当前配置（亮度、对比度、RGB、音量、静音；不动输入源） | — |

交互细节：

- 拖动滑杆 250ms 防抖后写入，写完读回校验；失败则回弹并在面板底部提示。
- 失焦自动收起；折叠状态记忆；窗口高度随内容自适应。
- 托盘 / 菜单栏常驻，macOS 为 `Accessory` 策略（不占 Dock），菜单栏图标为模板图（随深浅色反显）。
- 预设存放在 `~/Library/Application Support/local.lee.g7procontrol/presets.json`（Windows 为应用数据目录）。
- 面板弹在托盘图标所在的那块屏幕内（按该屏原点与菜单栏/任务栏位置计算，多屏坐标不越界）。
- 面板刷新节流：窗口获得焦点时 3 秒内不重复探测；有未写完的滑杆值时跳过聚焦刷新；后端对 DDC 读写串行加锁，避免并发请求互相干扰。

## 实机探测结论

设备：`27G7S-PRO`，Vendor `0x20a3` (HEC) / Model `0x1143`，接 Mac mini 的 USB-C（DP Alt Mode）。

**界面采用的 8 项（可读写）**

| 项 | VCP | 实测值 | 值域 |
|---|---|---:|---:|
| 亮度 luminance | 0x10 | 80 | 0–100 |
| 对比度 contrast | 0x12 | 50 | 0–100 |
| 红 / 绿 / 蓝增益 | 0x16 / 0x18 / 0x1A | 28 / 28 / 28 | 0–100 |
| 音量 volume | 0x62 | 42 | 固件报 max=65535，实际按 0–100 |
| 静音 mute | 0x8D | 1 | 1=静音，2=取消静音 |
| 输入源 input | 0x60 | 8（USB-C） | max=14，其余口值待测 |

> 电源模式 `0xD6` 实测可读（当前 1），但已从程序移除：关屏系统本身就能做，且显示器进入休眠后 DDC 完全无应答、写不回去，唤醒只能靠物理按键，风险大于价值。

**明确不支持**：`0xF4` input-alt、`0xE9` pbp、`0xE8` pbp-input、`0xE7` kvm、`0xF3` asus-kvm（均返回 Unsupported VCP code）。

**全量扫描（0x01–0xFF，只读）**：完整记录见 [`vcp-scan.txt`](vcp-scan.txt)。除上述各项外，还读到一批只读设备信息（0xC0 使用时长、0xAE 垂直刷新率、0xB2 子像素结构、0xB6 面板技术、0xAA 屏幕方向、0xDF VCP 版本等），以及 `0x6C/0x6E/0x70`（黑电平 R/G/B，值 50 / max 255）、`0x14`（色彩/色温预设，max 12，当前 5）和厂商私有区 `0xE1/0xE3/0xFA/0xFD/0xFF`。

**写入验证（±1→读回→还原，记录见 [`vcp-write-test.txt`](vcp-write-test.txt)）**：
- 确认可写：`0x6C/0x6E/0x70`（50→51→还原 50）；`0x14` 固件只接受 `5/8/11/12` 四个值（其余写入被忽略）：DDC 写 `5`→RGB 50/50/42（暖色）、`8`→47/50/47（冷色）、`11`→50/46/42、`12`→28/28/28（自定义）；OSD 回读并不完全一一对应（标准/暖色都回读 5）。预设模式下直接写 RGB 增益会被忽略。
- 假成功（命令返回 0 但读回不变）：`0x0E` 时钟、`0x3E` 相位、`0x20` 水平位置、`0x30` 垂直位置、`0x1E` 自动设置。
- 不支持：`0x72` 伽马、`0x87` 锐度、`0x90` 色调、`0x92` 饱和度。
- 语义不明确/有锁定风险的 `0xCA`（OSD 控制）、`0xDC`、`0x52` 及厂商私有码 `0xE0–0xFF` 未做写入测试。

注意：DDC/CI 写入只改显示器设置寄存器，等价于在 OSD 里改参数，不会动供电、背光驱动或固件升级通道。

## 架构

```
app/
  ui/                 原生 HTML/CSS/JS 前端（360px 面板，无框架）
  src-tauri/src/
    main.rs           托盘、窗口定位、预设存取、Tauri 命令
    ddc.rs            平台适配层（同一套 probe/set 接口）
      macOS  → 调用 m1ddc 进程（8 项白名单，写后读回；按名称锁定探测到的那台显示器）
      Windows→ Win32 EnumDisplayMonitors + dxva2 (GetVCPFeatureAndVCPFeatureReply / SetVCPFeature)
               记录探测到的物理显示器，写入只发给同一台
vendor/m1ddc/         上游 m1ddc v1.3.4 源码（MIT），仅打一处补丁：
                      让 control 参数支持 0xNN 十六进制任意 VCP 码（用于能力探测）
scripts/build-m1ddc.sh     构建前自动编译 vendor/m1ddc → app/src-tauri/bin/m1ddc，
                           由 Tauri 打包进 .app/Contents/Resources/bin/m1ddc
scripts/make-icons.swift   应用图标与 32x32 模板托盘图生成脚本
```

macOS 端优先使用应用包内自带的 m1ddc（资源目录 / 可执行文件相对路径 / 开发目录），找不到才回退系统安装的 `/opt/homebrew/bin/m1ddc` 等。DDC 读写统一经全局互斥锁串行执行。

## 构建 / 运行

**macOS**

```bash
cd app
npm install
npx tauri build             # 构建前自动编译 vendor/m1ddc 并打包，产出 .../bundle/macos/G7Pro Control.app
```

需要 Xcode Command Line Tools（clang / make）。运行时不再依赖 Homebrew 的 m1ddc。

自检（不开窗口，直接打印探测结果 JSON）：

```bash
./src-tauri/target/release/bundle/macos/G7Pro\ Control.app/Contents/MacOS/g7pro-control --probe
```

**Windows**（尚未真机实测，仅交叉编译验证过 `ddc.rs`）

```powershell
cd app
npm install
npx tauri build
```

**前置条件**：显示器 OSD 里需开启 DDC/CI；必须直连显卡（经 KVM / 部分扩展坞可能丢 DDC）；显示器休眠时 DDC 无应答，唤醒后等几秒恢复。

## 已知限制 / 待做

- **输入源码值不全**：只确认了 USB-C = 8，DP / HDMI 值需在显示器前逐个试（`set input` 后可能因切走而 DDC 失联，需按 OSD 切回）。
- **未接 capabilities string 读取**：需在 fork 的 m1ddc / Windows 端补 `Get Capabilities String Length` + 分块请求，才能拿到显示器自己声明的 VCP 清单，并据此开放「原始 VCP」写入。
- **Windows 端未实机运行**（无 Windows 环境），托盘与路径细节待确认。
- 全局快捷键 / 媒体键（不打开面板调亮度音量）未做，需系统级按键监听权限。
- 面板绑定首次探测到的那台显示器（按名称/描述匹配写入）。支持该台在多屏环境下的定位与切换后重新识别，但面板内暂未提供多显示器选择器；面板宽 360 固定。

## 许可

本仓库自有代码未声明许可证。`vendor/m1ddc` 来自 [waydabber/m1ddc](https://github.com/waydabber/m1ddc)（MIT），保留其 `LICENSE`。
