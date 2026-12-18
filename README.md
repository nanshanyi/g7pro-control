# G7Pro Control

海信 **27G7S-PRO（G7 Pro）** 4K MiniLED 显示器的 DDC/CI 控制面板 —— 常驻 macOS 菜单栏 / Windows 托盘，点开即可调亮度、对比度、色彩、音量、输入源并保存预设。基于 **Tauri 2**，一套代码双端共用。

> 主要面向 27G7S-PRO 实测校准（VCP 码与值域均来自实机探测），对通用 DDC/CI 显示器大概率也可用，但未做兼容性测试。

## 功能（v0.1）

| 区块 | 内容 | 对应 VCP |
|---|---|---|
| 信号源 | USB-C（已确认 `8`）；DP / HDMI 1 / HDMI 2 置灰待实测 | 0x60 |
| 画质 | 亮度、对比度 | 0x10 / 0x12 |
| 音量 | 滑杆 + 静音按钮 | 0x62 / 0x8D |
| 色彩（折叠） | 红 / 绿 / 蓝增益，摘要常显 | 0x16 / 0x18 / 0x1A |
| 高级（折叠） | 电源模式（0xD6，二次确认后写入）；原始 VCP 入口留空待 capabilities 接入 | 0xD6 |
| 预设 | 保存 / 应用 / 删除当前配置（亮度、对比度、RGB、音量、静音；不动输入源与电源） | — |

交互细节：

- 拖动滑杆 250ms 防抖后写入，写完读回校验；失败则回弹并在面板底部提示。
- 失焦自动收起；折叠状态记忆；窗口高度随内容自适应。
- 托盘 / 菜单栏常驻，macOS 为 `Accessory` 策略（不占 Dock），菜单栏图标为模板图（随深浅色反显）。
- 预设存放在 `~/Library/Application Support/local.lee.g7procontrol/presets.json`（Windows 为应用数据目录）。

## 实机探测结论

设备：`27G7S-PRO`，Vendor `0x20a3` (HEC) / Model `0x1143`，接 Mac mini 的 USB-C（DP Alt Mode）。

**可读写（9 项）**

| 项 | VCP | 实测值 | 值域 |
|---|---|---:|---:|
| 亮度 luminance | 0x10 | 80 | 0–100 |
| 对比度 contrast | 0x12 | 50 | 0–100 |
| 红 / 绿 / 蓝增益 | 0x16 / 0x18 / 0x1A | 28 / 28 / 28 | 0–100 |
| 音量 volume | 0x62 | 42 | 固件报 max=65535，实际按 0–100 |
| 静音 mute | 0x8D | 1 | 1=静音，2=取消静音 |
| 输入源 input | 0x60 | 8（USB-C） | max=14，其余口值待测 |
| 电源模式 standby | 0xD6 | 1 | 0–255 |

**明确不支持**：`0xF4` input-alt、`0xE9` pbp、`0xE8` pbp-input、`0xE7` kvm、`0xF3` asus-kvm（均返回 Unsupported VCP code）。

**全量扫描（0x01–0xFF，只读）**：完整记录见 [`vcp-scan.txt`](vcp-scan.txt)。除上述 9 项外，还读到一批只读设备信息（0xC0 使用时长、0xAE 垂直刷新率、0xB2 子像素结构、0xB6 面板技术、0xAA 屏幕方向、0xDF VCP 版本等），以及疑似可调的 `0x6C/0x6E/0x70`（黑电平 R/G/B，值 50 / max 255）和厂商私有区 `0xE1/0xE3/0xFA/0xFD/0xFF`。这些**均未写入验证**，语义未确认前不在界面里开放。

注意：DDC/CI 写入只改显示器设置寄存器，等价于在 OSD 里改参数，不会动供电、背光驱动或固件升级通道。

## 架构

```
app/
  ui/                 原生 HTML/CSS/JS 前端（360px 面板，无框架）
  src-tauri/src/
    main.rs           托盘、窗口定位、预设存取、Tauri 命令
    ddc.rs            平台适配层（同一套 probe/set 接口）
      macOS  → 调用 m1ddc 进程（固定 9 项白名单，写后读回）
      Windows→ Win32 EnumDisplayMonitors + dxva2 (GetVCPFeatureAndVCPFeatureReply / SetVCPFeature)
vendor/m1ddc/         上游 m1ddc v1.3.4 源码（MIT），仅打一处补丁：
                      让 control 参数支持 0xNN 十六进制任意 VCP 码（用于能力探测）
scripts/make-icons.swift   应用图标与 32x32 模板托盘图生成脚本
```

## 构建 / 运行

**macOS**

```bash
brew install m1ddc          # 运行时依赖；把 m1ddc 换成 vendor/m1ddc 编译产物亦可
cd app
npm install
npx tauri build             # 产出 src-tauri/target/release/bundle/macos/G7Pro Control.app
```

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
- 仅单显示器（取第一台物理显示器）；面板宽 360 固定。

## 许可

本仓库自有代码未声明许可证。`vendor/m1ddc` 来自 [waydabber/m1ddc](https://github.com/waydabber/m1ddc)（MIT），保留其 `LICENSE`。
