# G7Pro Control

海信 **27G7S-PRO（G7 Pro）** 显示器的 DDC/CI 控制面板 —— 常驻 macOS 菜单栏 / Windows 托盘，点开即可调亮度、对比度、色彩、色温、音量并保存预设。基于 **Tauri 2**，一套代码双端共用。

> **定位：只针对海信显示器（以 27G7S-PRO / G7 Pro 实测校准），不做通用 DDC/CI 工具。** 所有 VCP 码、值域、色温档位和固件坑点都来自这台实机探测；同品牌其它型号可能有差异，未做兼容。

## 功能（v0.2）

| 区块 | 内容 | 对应 VCP |
|---|---|---|
| 信号源 | USB-C=`8`（当前）、DP=`7` 可切换（二次确认；切到 DP 后本侧 DDC 失联，需 PC 端或 OSD 切回）；HDMI 1 / HDMI 2 置灰待实测 | 0x60 |
| 画质 | 亮度、对比度 | 0x10 / 0x12 |
| 音量 | 滑杆 + 静音按钮 | 0x62 / 0x8D |
| 色彩（折叠） | 色温预设下拉（暖色 / 冷色 / 预设 11 / 自定义；检测到标准档时显示“标准（OSD）”）；RGB 增益滑杆，摘要常显 | 0x14 + 0x16 / 0x18 / 0x1A |
| 高级（折叠） | 原始 VCP 入口留空，待 capabilities 接入 | — |
| 预设 | 保存 / 应用 / 删除当前配置（色温、亮度、对比度、RGB、音量、静音；不动输入源） | — |

交互细节：

- 拖动滑杆 250ms 防抖后写入，写完读回校验；读回不一致会补写一次（这台固件尤其是 `0x14` 首次写入偶发不生效）；失败则回弹并提示。
- **预设色温档（`0x14` ≠ 12）下 RGB 增益只读**（实测写 `0x16/18/1A` 被固件忽略），界面会置灰并提示切到「自定义」后再调。
- 失焦自动收起；折叠状态记忆；窗口高度随内容自适应。
- 托盘 / 菜单栏常驻，macOS 为 `Accessory` 策略（不占 Dock），菜单栏图标为模板图（随深浅色反显）。
- 面板弹在托盘图标所在的那块屏幕内（按该屏原点与菜单栏/任务栏位置计算，多屏坐标不越界）。
- 窗口获得焦点时最多 3 秒刷新一次；有未落盘的滑杆值时跳过聚焦刷新；后端对 DDC 读写串行加锁。
- 预设存放在 `~/Library/Application Support/local.lee.g7procontrol/presets.json`（Windows 为应用数据目录）。

## 实机探测与固件特性

设备：`27G7S-PRO`，Vendor `0x20a3` (HEC) / Model `0x1143`，接 Mac mini 的 USB-C（DP Alt Mode）。

### 界面采用的 9 个控制项（可读写）

| 项 | VCP | 实测值 | 值域 | 备注 |
|---|---|---:|---:|---|
| 亮度 luminance | 0x10 | 80→72（OSD 重置后） | 0–100 | |
| 对比度 contrast | 0x12 | 50 | 0–100 | |
| 红 / 绿 / 蓝增益 | 0x16 / 0x18 / 0x1A | 28 / 28 / 28 | 0–100 | 预设色温档下只读 |
| 音量 volume | 0x62 | 42 | 按 0–100 显示 | **固件报 max=65535**；`42→chg +10→52→还原 42` 线性已验证 |
| 静音 mute | 0x8D | 1 | 1=静音，2=取消静音 | 按 MCCS 语义实现，实际听感未验证 |
| 输入源 input | 0x60 | 8（USB-C）/ 7（DP） | max=14 | HDMI 1/2 未知；切到非当前输入后旧输入侧 DDC 失联 |
| 色温预设 color_temp | 0x14 | 5（标准/暖色）/ 8（冷色）/ 12（自定义） | max=12 | 只接受 5/8/11/12；见下 |

### 色温 0x14 的实测行为（固件有坑）

DDC 写入 `0x14` 后读回 RGB 增益（0x16/18/1A）的结果：

| DDC 写入值 | RGB 增益 | OSD 档位 |
|---:|---|---|
| 5 | 50 / 50 / 42 | 暖色 |
| 8 | 47 / 50 / 47 | 冷色 |
| 11 | 50 / 46 / 42 | 未确认（界面标“预设 11”） |
| 12 | 28 / 28 / 28 | 自定义（可再调 RGB） |

- 其余值（0–4、6、7、9、10、13…）写入被忽略，读回不变。
- **OSD 回读与 DDC 语义不完全一一对应**：在 OSD 里选“标准”和“暖色”都回读 `0x14=5`，只能靠 RGB 增益区分（标准=28/28/28，暖色=50/50/42）；“冷色”=8、“自定义”=12。
- **“标准”档无法通过 DDC 写回**（5 会切到暖色），界面在检测到标准（`0x14=5` 且 RGB=28/28/28）时下拉显示“标准（OSD）”，需要标准请用显示器 OSD。
- **预设色温档下直接写 RGB 增益会被忽略**（实测写 28 读回仍为当前预设值），只有 `0x14=12` 自定义档可改。
- `0x14` 偶发第一次 `set` 返回成功但读回旧值，重写一次才生效（后端已加读回不一致补写一次）。

### 其它探测结果

**可写但未纳入界面：**

- `0x6C / 0x6E / 0x70` 黑电平 R/G/B（MCCS Black Level，值 50 / max 255）：写 51 读回 51、还原 50 验证可写。属工厂校准级的 RGB Bias/Offset 参数，对应 OSD 选项不明，未开放。

**假成功（命令返回 0 但读回不变）：** `0x0E` 时钟、`0x3E` 相位、`0x20` 水平位置、`0x30` 垂直位置、`0x1E` 自动设置——模拟输入时代的寄存器，数字接口下不生效。

**明确不支持：** `0x72` 伽马、`0x87` 锐度、`0x90` 色调、`0x92` 饱和度、`0xF4` input-alt、`0xE9` pbp、`0xE8` pbp-input、`0xE7` kvm、`0xF3` asus-kvm（均返回 Unsupported VCP code）。

**只读设备信息（全量扫描 0x01–0xFF 只读结果见 [`vcp-scan.txt`](vcp-scan.txt)）：** `0xC0` 使用时长（454 小时）、`0xAE` 垂直刷新率（143.05 Hz）、`0xAC` 水平频率（621.56 kHz）、`0xB2` 子像素结构（RGB 竖条）、`0xB6` 面板技术（LCD）、`0xAA` 屏幕方向、`0xDF` VCP 版本（513=2.1）、`0xC6` Application key（17868）、`0xC8/0xC9` 控制器/固件（22021/0）、`0x69` 当前垂直分辨率（2160）等；另有若干读数不稳定/超限的码（`0x13`、`0x22`、`0x24`、`0x26`、`0x27`、`0x31`、`0x33`、`0x35`、`0x51`、`0x55`、`0x68`、`0xA8`、`0xB4` 等）疑似固件噪声，不建议依赖。

**有应答但未做写入验证（语义不明/有锁定风险）：** `0xCA` OSD 控制、`0xDC`、`0x52`，以及厂商私有区 `0xE1/0xE3/0xFA/0xFD/0xFF`（双模切换、分区背光、灯效之类可能藏在这里，DDC 读不到名称，未盲写）。

**已移除的电源模式：** `0xD6` 实测可读（当前 1，max 255），曾短暂实现后移除——关屏系统本身就能做，且显示器进入休眠后 DDC 完全无应答、写不回去，唤醒只能靠物理按键，风险大于价值。

**DDC 链路行为：**

- 显示器闲置约 20 分钟自动休眠；休眠时 `display list` 仍能读到 EDID，但所有 `get` 返回 `no valid reply`。
- 唤醒后 1–2 秒内链路不稳（约 1/5 次 `no valid reply`），几秒后恢复；后端对非“Unsupported”错误最多重试两次（120ms / 350ms）。
- 写入只发给探测到的那台显示器：macOS 按 EDID 名称锁定（m1ddc 序号每次重新列举定位），Windows 按描述+枚举序号匹配；找不到就报错，不会误写其它显示器。
- DDC/CI 写入只改显示器设置寄存器，等价于在 OSD 里改参数，不会动供电、背光驱动或固件升级通道；最极端可通过 OSD 恢复默认/重置。

## 架构

```
app/
  ui/                 原生 HTML/CSS/JS 前端（360px 面板，无框架）
  src-tauri/src/
    main.rs           托盘、窗口定位、预设存取、Tauri 命令
    ddc.rs            平台适配层（同一套 probe/set 接口；全局互斥锁串行 DDC 读写）
      macOS  → 调用打包的 m1ddc 进程（9 项白名单，写后读回；0x14 通过 hex 码参数）
      Windows→ Win32 EnumDisplayMonitors + dxva2 (GetVCPFeatureAndVCPFeatureReply / SetVCPFeature)
               记录探测到的物理显示器，写入只发给同一台
vendor/m1ddc/         上游 m1ddc v1.3.4 源码（MIT），仅打一处补丁：
                      让 control 参数支持 0xNN 十六进制任意 VCP 码（0x14 及探测用）
scripts/build-m1ddc.sh     构建前自动编译 vendor/m1ddc → app/src-tauri/bin/m1ddc，
                           由 Tauri 打包进 .app/Contents/Resources/bin/m1ddc
scripts/make-icons.swift   应用图标与 32x32 模板托盘图生成脚本
vcp-scan.txt / vcp-write-test.txt   实机探测与写入测试记录
```

macOS 端优先使用应用包内自带的 m1ddc（资源目录 / 可执行文件相对路径 / 开发目录），找不到才回退系统安装的 `/opt/homebrew/bin/m1ddc` 等。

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

- **输入源码值不全**：已确认 USB-C = 8、DP = 7（PC 端在 DP 输入下 `GetVCP 0x60` 读到 cur=7；PC 写 8 成功切回 USB-C，切走后旧输入侧 `GetVCP` 返回 `0xC0262589` 失联）。HDMI 1 / 2 值仍未测（`set input` 切走会 DDC 失联，需按 OSD 切回）。从 Mac 切到 DP 后本侧无法自动切回，需 PC 端写回 `8` 或按 OSD。**完整闭环已实测**：Mac 写 `0x60=7` → 画面切到 PC（DP），Mac 读回 `no valid reply`；PC 写 `0x60=8` → 切回 USB-C，Mac 读回 `input=8` 正常。
- **色温“标准”档无法经 DDC 设置**，只能检测并显示；切回标准需用 OSD。
- **黑电平 RGB（0x6C/6E/70）未开放**：可写但 OSD 对应未知，不做。
- **未接 capabilities string 读取**：读取可能暴露完整 VCP 清单和输入源枚举，但 Windows 上畸形能力串有触发内核崩溃的已知风险，暂缓。
- **Windows 端未实机运行**（无 Windows 环境），托盘与路径细节待确认。
- 全局快捷键 / 媒体键未做；多显示器选择器未做（面板绑定首次探测到的那台）；面板宽 360 固定。
- 仅适配海信 27G7S-PRO 实测固件，同品牌其它型号可能不同。

## 许可

本仓库自有代码未声明许可证。`vendor/m1ddc` 来自 [waydabber/m1ddc](https://github.com/waydabber/m1ddc)（MIT），保留其 `LICENSE`。
