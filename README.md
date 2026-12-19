# Hisense Monitor Control

海信 **27G7S-PRO（G7 Pro）** 显示器的 DDC/CI 控制面板 —— 常驻 macOS 菜单栏 / Windows 托盘，点开即可调亮度、对比度、色彩、色温、音量并保存预设。基于 **Tauri 2**，一套代码双端共用。

> **定位：只针对海信显示器（以 27G7S-PRO / G7 Pro 实测校准），不做通用 DDC/CI 工具。** 所有 VCP 码、值域、色温档位和固件坑点都来自这台实机探测；同品牌其它型号可能有差异，未做兼容。

## 功能（v0.2）

| 区块 | 内容 | 对应 VCP |
|---|---|---|
| 显示状态（只读） | 输出分辨率、系统刷新率、显示器回报刷新率、HDR、FreeSync | 系统接口 + 0xAE |
| 信号源 | USB-C=`8`、DP=`7`、HDMI 1=`5`、HDMI 2=`6`（点击即切换；切走后原输入侧可能 DDC 失联，需另一端或 OSD 切回） | 0x60 |
| 画质 | 亮度、对比度 | 0x10 / 0x12 |
| 音量 | 滑杆 + 静音按钮 | 0x62 / 0x8D |
| 色彩（折叠） | 色温预设下拉（暖色 / 冷色 / 自定义；检测到标准档时显示“标准（OSD）”）；RGB 增益滑杆，摘要常显 | 0x14 + 0x16 / 0x18 / 0x1A |
| 高级（折叠） | 原始 VCP 入口留空，待 capabilities 接入 | — |
| 预设 | 保存 / 应用 / 删除当前配置（色温、亮度、对比度、RGB、音量、静音；不动输入源） | — |

交互细节：

- 拖动滑杆 250ms 防抖后写入，写完读回校验；读回不一致会补写一次（这台固件尤其是 `0x14` 首次写入偶发不生效）；失败则回弹并提示。
- **预设色温档（`0x14` ≠ 12）下 RGB 增益只读**（实测写 `0x16/18/1A` 被固件忽略），界面会置灰并提示切到「自定义」后再调。
- 失焦自动收起；折叠状态记忆；窗口高度随内容自适应。
- 半透玻璃面板：macOS 26+ 使用原生 Liquid Glass，旧版 macOS 回退 Popover 磨砂；Windows 10/11 使用 Acrylic。跟随系统深浅色，系统要求减少透明度时使用实色底，文字与控件不整体降透明度。
- 托盘 / 菜单栏常驻，macOS 为 `Accessory` 策略（不占 Dock），菜单栏图标为模板图（随深浅色反显）。
- 面板底部提供「开机自启」开关，首次使用默认关闭；开启后在用户登录时启动并常驻托盘，不自动展开面板。状态读取和保存均走系统注册，macOS 使用 LaunchAgent，Windows 使用当前用户的启动注册项；应用需保留在固定安装路径。
- 面板弹在托盘图标所在的那块屏幕内（按该屏原点与菜单栏/任务栏位置计算，多屏坐标不越界）。
- 窗口获得焦点时最多 3 秒刷新一次；有未落盘的滑杆值时跳过聚焦刷新；后端对 DDC 读写串行加锁。
- 预设存放在 `~/Library/Application Support/local.lee.hisensemonitorcontrol/presets.json`（Windows 为应用数据目录）。

### 显示状态读取（跨平台）

除“DDC 回报”外，这些是**系统输出/链路状态，不是直接读取 OSD 内部开关**。界面标明 macOS / Windows 数据来源；macOS 实机验证过的间接映射不视为 Windows 上也成立。

| 状态 | macOS | Windows |
|---|---|---|
| 系统分辨率 / 刷新率 | CoreDisplay / CoreGraphics | `QueryDisplayConfig` 的目标输出时序（保留分数刷新率） |
| 系统 HDR | CoreDisplay 私有查询接口 | DXGI `IDXGIOutput6::GetDesc1` 当前输出色彩空间，避免将 SDR 的 ACM 当作 HDR |
| DDC 回报刷新率 | 显示器 `0xAE` | 显示器 `0xAE` |
| FreeSync | 由当前链路宣告的 VRR 能力间接判断，此机已做 OSD 对照 | 尚无已接入的可靠读取接口，显示“未知” |

Windows 按 DDC 目标对应的 `HMONITOR` 匹配 GDI 显示源及 DXGI 输出，不拿主屏状态兜底。镜像路径或单个逻辑显示器对应多台物理设备、无法唯一定位时，对应系统状态保留“未知”。**Windows 实现仅做交叉编译检查，尚未实机验证。**

macOS 实机细节：

- **分辨率**读取目标显示器的实际输出尺寸，不把 HiDPI 渲染缓冲区或逻辑桌面尺寸当作输出分辨率。例如同一模式下分别可能是 3840×2160、4096×2304、2048×1152。
- **刷新率**分别显示系统设定值与显示器 `0xAE` 回报值（单位 0.01 Hz）；实测分别为 144 Hz 与 143.05 Hz，都不代表游戏实时帧率。
- **HDR**通过动态加载的 CoreDisplay 私有查询接口读取系统 HDR 输出状态。此机手动切换 OSD 开→关→开时，读数对应 true→false→true。
- **FreeSync**从对应显示器 IORegistry 的 `SupportsVariableRefreshRate` 读取当前宣告的 VRR 能力；此机已验证与 OSD 开关同步。不能将其等同于系统正在使用 VRR。
- 原生读取器 `display-info` 随应用打包，按 DDC 目标的系统 UUID 匹配同一台显示器，不使用主屏幕数据兜底。接口缺失、读取失败或尚未支持的平台显示“未知”，不影响原有 DDC 控制。
- 这些项目仅用于显示，随手动刷新或面板聚焦刷新更新，不提供开关、不写入预设。

## 实机探测与固件特性

设备：`27G7S-PRO`，Vendor `0x20a3` (HEC) / Model `0x1143`，接 Mac mini 的 USB-C（DP Alt Mode）。

### 界面采用的 9 个控制项（可读写）

| 项 | VCP | 实测值 | 值域 | 备注 |
|---|---|---:|---:|---|
| 亮度 luminance | 0x10 | 80→72（OSD 重置后） | 0–100 | |
| 对比度 contrast | 0x12 | 50 | 0–100 | |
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
- **OSD 回读与 DDC 语义不完全一一对应**：在 OSD 里选“标准”和“暖色”都回读 `0x14=5`，只能靠 RGB 增益区分（标准=28/28/28，暖色=50/50/42）；“冷色”=8、“自定义”=12。
- **“标准”不能通过写 `0x14=5` 恢复**（会切到暖色），但已找到另一条 DDC 路径：`0x08=1` 恢复出厂色彩。2026-12-19 在 macOS 实机执行后，回读 `0x14=5`、RGB=28/28/28，用户确认 OSD 为标准。该命令同时把亮度从 80 重置到 100，对比度仍为 50；随后写回亮度 80，标准档保持不变。调用前必须备份亮度、对比度，命令后等待 DDC 恢复并读回验证，再恢复这两项；RGB 等色彩参数会被重置。这条路径尚未接入菜单，Windows 尚未实机验证。
- **预设色温档下直接写 RGB 增益会被忽略**（实测写 28 读回仍为当前预设值），只有 `0x14=12` 自定义档可改。
- `0x14` 偶发第一次 `set` 返回成功但读回旧值，重写一次才生效（后端已加读回不一致补写一次）。

### 其它探测结果

**可写但未纳入界面：**

- `0x6C / 0x6E / 0x70` 黑电平 R/G/B（MCCS Black Level，值 50 / max 255）：写 51 读回 51、还原 50 验证可写。属工厂校准级的 RGB Bias/Offset 参数，对应 OSD 选项不明，未开放。

**假成功（命令返回 0 但读回不变）：** `0x0E` 时钟、`0x3E` 相位、`0x20` 水平位置、`0x30` 垂直位置、`0x1E` 自动设置——模拟输入时代的寄存器，数字接口下不生效。

**未获支持的标准码：** `0x72` 伽马、`0x87` 锐度、`0x8A` 饱和度、`0x8C` TV 锐度、`0x90` 色调、`0x92` TV 黑电平/亮度（均返回 Unsupported VCP code）。注意 `0x92` 不是饱和度；标准码不支持不代表对应的 OSD 设置不存在。曾按其他机型经验尝试的私有码 `0xF4/0xE9/0xE8/0xE7/0xF3` 也返回 Unsupported，不能套用其他厂商的功能名称。

**只读设备信息（全量扫描 0x01–0xFF 只读结果见 [`vcp-scan.txt`](vcp-scan.txt)）：** `0xC0` 使用时长（454 小时）、`0xAE` 垂直刷新率（143.05 Hz）、`0xAC` 水平频率（621.56 kHz）、`0xB2` 子像素结构（RGB 竖条）、`0xB6` 面板技术（LCD）、`0xAA` 屏幕方向、`0xDF` VCP 版本（513=2.1）、`0xC6` Application key（17868）、`0xC8/0xC9` 控制器/固件（22021/0）、`0x69` 当前垂直分辨率（2160）等；另有若干读数不稳定/超限的码（`0x13`、`0x22`、`0x24`、`0x26`、`0x27`、`0x31`、`0x33`、`0x35`、`0x51`、`0x55`、`0x68`、`0xA8`、`0xB4` 等）疑似固件噪声，不建议依赖。

**有应答但未做写入验证（语义不明/有锁定风险）：** `0xCA` OSD 控制、`0xDC`、`0x52`，以及厂商私有区 `0xE1/0xE3/0xFD`；尚未建立与具体 OSD 设置的对应关系，未盲写。

**图像菜单逐项核对（2026-12-19，只读）：** 用户确认 OSD 包含图像模式、区域控光、对比度、饱和度、色调、清晰度、色温。对比度和部分色温已有控制，其余项目的状态如下：

| OSD 项目 | 候选码 | 当前证据 |
|---|---|---|
| 图像模式：竞速、FPS、RPG、MOBA、标准、电影 | `0xDC` | 可读，当前为 0；本机能力串声明 `DC(00 02 03 05)`，与实际六种模式不一致，未确认任何模式映射或写入效果 |
| 区域控光：关、低、高 | 未知 | 尚未定位；不能用 RGB 黑电平代替 |
| 饱和度 | `0x8A` | 返回 Unsupported，尚未定位其他控制途径 |
| 色调 | `0x90` | 返回 Unsupported，尚未定位其他控制途径 |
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
- 写入只发给探测到的那台显示器：macOS 按 EDID 名称锁定（m1ddc 序号每次重新列举定位），Windows 按描述+枚举序号匹配；找不到就报错，不会误写其它显示器。
- 当前应用只开放既定的 VCP 白名单，不执行任意厂商命令、直接寄存器写入或固件操作。不能据此认为 DDC/CI 通道天然安全：私有命令可能访问底层硬件，不能盲写，也不能保证通过 OSD 重置恢复。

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
    windows_status.rs Windows 只读系统状态（QueryDisplayConfig / DXGI，匹配 DDC 目标 HMONITOR）
vendor/m1ddc/         上游 m1ddc v1.3.4 源码（MIT），仅打一处补丁：
                      让 control 参数支持 0xNN 十六进制任意 VCP 码（0x14 及探测用）
scripts/build-m1ddc.sh     构建前自动编译 vendor/m1ddc → app/src-tauri/bin/m1ddc，
                           以及 scripts/display-info.m → app/src-tauri/bin/display-info；
                           两者均由 Tauri 打包进 .app/Contents/Resources/bin/
scripts/display-info.m    macOS 只读显示状态（CoreGraphics / CoreDisplay / IORegistry）
scripts/make-icons.swift   应用图标与 32x32 模板托盘图生成脚本
vcp-scan.txt / vcp-write-test.txt   实机探测与写入测试记录
```

macOS 端优先使用应用包内自带的 m1ddc（资源目录 / 可执行文件相对路径 / 开发目录），找不到才回退系统安装的 `/opt/homebrew/bin/m1ddc` 等。

## 构建 / 运行

**macOS**

```bash
cd app
npm install
npx tauri build             # 构建前自动编译 vendor/m1ddc 并打包，产出 .../bundle/macos/Hisense Monitor Control.app
```

需要 Xcode Command Line Tools（clang / make）。运行时不再依赖 Homebrew 的 m1ddc。

自检（不开窗口，直接打印探测结果 JSON）：

```bash
./src-tauri/target/release/bundle/macos/Hisense\ Monitor\ Control.app/Contents/MacOS/hisense-monitor-control --probe
```

**Windows**（尚未真机实测，仅交叉编译验证过 `ddc.rs`）

```powershell
cd app
npm install
npx tauri build
```

Windows 构建与 macOS 共用 `app/ui`，Tauri 自动合并 `tauri.windows.conf.json`，生成 NSIS 安装包及 `app/src-tauri/target/release/hisense-monitor-control.exe`。请退出旧进程后运行新产物，不要继续使用之前复制的 exe。GitHub Actions 的 **Build Windows** 工作流也会构建当前提交，产物名称包含提交 SHA，便于区分新旧版本。

Windows 使用原生 Acrylic，WebView 与面板背景保持透明，避免深色 CSS 背景遮住玻璃、CSS 圆角与原生形状不一致而露出一圈半透明边。Windows 11 通过 DWM 显式启用原生圆角，并关闭原生描边，不依赖会带来白边的窗口阴影。Windows 10 不支持这些圆角属性时保留原有外轮廓；系统关闭透明效果时，材质也可能不同，不保证与 macOS Liquid Glass 完全一致。

**前置条件**：显示器 OSD 里需开启 DDC/CI；必须直连显卡（经 KVM / 部分扩展坞可能丢 DDC）；显示器休眠时 DDC 无应答，唤醒后等几秒恢复。

## 已知限制 / 待做

- **输入源切换限制**：已确认 USB-C = 8、DP = 7（PC 端在 DP 输入下 `GetVCP 0x60` 读到 cur=7；PC 写 8 成功切回 USB-C，切走后旧输入侧 `GetVCP` 返回 `0xC0262589` 失联）。HDMI 1 = 5、HDMI 2 = 6（用户于 2026-12-19 确认，写入切换闭环未验证；`set input` 切走会 DDC 失联，需按 OSD 切回）。从 Mac 切到 DP 后本侧无法自动切回，需 PC 端写回 `8` 或按 OSD。**完整闭环已实测**：Mac 写 `0x60=7` → 画面切到 PC（DP），Mac 读回 `no valid reply`；PC 写 `0x60=8` → 切回 USB-C，Mac 读回 `input=8` 正常。
- **色温“标准”菜单尚未接入**：已实机验证可用 `0x08=1` 恢复出厂色彩切回标准，但需保护并恢复亮度、对比度；当前菜单仍只检测并显示标准，普通色温写入 `0x14=5` 会切到暖色。
- **黑电平 RGB（0x6C/6E/70）未开放**：可写但 OSD 对应未知，不做。
- **未接 capabilities string 读取**：读取可能暴露完整 VCP 清单和输入源枚举，但 Windows 上畸形能力串有触发内核崩溃的已知风险，暂缓。
- **Windows 端未实机运行**（无 Windows 环境），托盘与路径细节待确认。
- 全局快捷键 / 媒体键未做；多显示器选择器未做（面板绑定首次探测到的那台）；面板宽 360 固定。
- 仅适配海信 27G7S-PRO 实测固件，同品牌其它型号可能不同。

## 许可

本仓库自有代码未声明许可证。`vendor/m1ddc` 来自 [waydabber/m1ddc](https://github.com/waydabber/m1ddc)（MIT），保留其 `LICENSE`。
