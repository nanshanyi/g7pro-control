(() => {
  const { invoke: nativeInvoke } = window.__TAURI__.core;
  let activeInvocations = 0;

  async function invoke(name, args) {
    activeInvocations++;
    try {
      return await nativeInvoke(name, args);
    } finally {
      activeInvocations--;
    }
  }

  const META = {
    luminance: { label: "亮度" },
    contrast: { label: "对比度" },
    volume: { label: "音量", mute: true },
  };
  const MUTE_ON = 0;
  const MUTE_OFF = 1;
  const RGB = [
    ["red", "红"],
    ["green", "绿"],
    ["blue", "蓝"],
  ];

  const SVG_MUTED =
    '<svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M11 5 6 9H3v6h3l5 4V5z"/><path d="m16 9 5 6M21 9l-5 6"/></svg>';
  const SVG_SOUND =
    '<svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M11 5 6 9H3v6h3l5 4V5z"/><path d="M15.5 8.5a5 5 0 0 1 0 7"/><path d="M18.5 5.5a9 9 0 0 1 0 13"/></svg>';
  const SVG_SUN =
    '<svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true"><circle cx="12" cy="12" r="4"/><path d="M12 2v2m0 16v2M2 12h2m16 0h2M5 5l1.5 1.5m11 11L19 19M5 19l1.5-1.5m11-11L19 5"/></svg>';

  let S = { ok: false, display: "", error: "", input_label: "", controls: {}, status: {} };
  let openDisc = { color: false, status: false, app: false };
  try {
    const saved = JSON.parse(localStorage.getItem("hisense.openDisc") || "null");
    if (saved && typeof saved === "object") openDisc = Object.assign(openDisc, saved);
  } catch (e) {}

  const timers = {};
  const $ = (id) => document.getElementById(id);

  function el(tag, cls, text) {
    const n = document.createElement(tag);
    if (cls) n.className = cls;
    if (text !== undefined) n.textContent = text;
    return n;
  }

  function pct(v, max) {
    const m = Math.max(Number(max), 1);
    return Math.max(0, Math.min(100, (Number(v) / m) * 100));
  }

  function applyFill(range, v, max) {
    range.style.setProperty("--p", pct(v, max).toFixed(1) + "%");
  }

  let toastTimer = null;
  function toast(msg, err) {
    const t = $("toast");
    t.textContent = msg;
    t.className = "toast" + (err ? " err" : "");
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => t.classList.add("hidden"), 2600);
  }

  async function call(args, name = "set_value") {
    try {
      return await invoke(name, args);
    } catch (e) {
      return { ok: false, error: typeof e === "string" ? e : (e && e.message) || String(e) };
    }
  }

  /* ---------- sliders ---------- */

  function makeSliderRow(id, label, opts) {
    opts = opts || {};
    const c = S.controls[id];
    const row = el("div", "slider-row");
    row.dataset.id = id;
    if (opts.quick) {
      row.classList.add("quick-slider");
      if (opts.mute && S.controls.mute) {
        row.append(buildMuteButton());
      } else {
        const icon = el("span", "control-icon");
        icon.setAttribute("aria-hidden", "true");
        icon.title = label;
        icon.innerHTML = id === "luminance" ? SVG_SUN : SVG_SOUND;
        row.append(icon);
      }
    }
    if (!opts.quick) {
      row.append(el("span", "slider-label", label));
    }

    const range = el("input", "slider");
    range.type = "range";
    range.min = "0";
    range.max = String(c.max);
    range.step = "1";
    range.value = String(c.value);
    range.setAttribute("aria-label", label);
    range.title = label;
    applyFill(range, c.value, c.max);

    const val = el("span", "slider-val", String(c.value));
    row.append(range, val);
    if (!opts.quick && opts.mute && S.controls.mute) {
      row.append(buildMuteButton());
    }
    if (opts.disabled) {
      range.disabled = true;
      row.classList.add("disabled");
      row.title = opts.disabledTitle || "当前不可调";
    }

    range.addEventListener("input", () => {
      const v = Number(range.value);
      val.textContent = String(v);
      applyFill(range, v, c.max);
      clearTimeout(timers[id]);
      timers[id] = setTimeout(() => {
        timers[id] = null;
        writeControl(id, v, range, val);
      }, 250);
    });
    return row;
  }

  async function writeControl(id, v, range, val) {
    const c = S.controls[id];
    const r = await call({ id, value: v });
    if (r && r.ok) {
      c.value = r.value;
      if (r.value !== v) {
        range.value = String(r.value);
        val.textContent = String(r.value);
        applyFill(range, r.value, c.max);
      }
    } else {
      range.value = String(c.value);
      val.textContent = String(c.value);
      applyFill(range, c.value, c.max);
      toast((r && r.error) || "写入失败", true);
    }
    updateSummaries();
  }

  function buildMuteButton() {
    const b = el("button", "mute-btn");
    b.type = "button";
    b.id = "muteBtn";
    syncMuteButton(b);
    b.addEventListener("click", async () => {
      const m = S.controls.mute;
      if (!m) return;
      const next = m.value === MUTE_ON ? MUTE_OFF : MUTE_ON;
      const r = await call({ id: "mute", value: next });
      if (r && r.ok) {
        m.value = r.value;
        syncMuteButton(b);
        updateSummaries();
        toast(r.value === MUTE_ON ? "已静音" : "已取消静音");
      } else {
        toast((r && r.error) || "切换静音失败", true);
      }
    });
    return b;
  }

  function syncMuteButton(b) {
    const m = S.controls.mute;
    const muted = !!(m && m.value === MUTE_ON);
    b.innerHTML = muted ? SVG_MUTED : SVG_SOUND;
    b.classList.toggle("muted", muted);
    b.title = muted ? "取消静音" : "静音";
    b.setAttribute("aria-label", b.title);
    b.setAttribute("aria-pressed", String(muted));
  }

  function updateSummaries() {
    const c = S.controls;
    const sum = $("sumColor");
    const contrastTxt = c.contrast ? "对比度 " + c.contrast.value : "";
    const ctLabel = c.color_temp ? colorTempState().label : "";
    sum.textContent = [contrastTxt, ctLabel].filter(Boolean).join(" · ");
    const mb = $("muteBtn");
    if (mb) syncMuteButton(mb);
    syncKelvin();
  }

  /* ---------- source ---------- */

  const SOURCES = [
    { label: "USB-C", code: 8, known: true },
    { label: "DP", code: 7, known: true },
    { label: "HDMI 1", code: 5, known: true },
    { label: "HDMI 2", code: 6, known: true },
  ];

  async function switchInput(s) {
    const r = await call({ id: "input", value: s.code });
    if (!(r && r.ok)) {
      toast((r && r.error) || "切换输入源失败", true);
      return;
    }
    toast("已切到 " + s.label + "：面板会随原输入失联，切回需在另一端或 OSD 操作");
    await refresh(true);
  }

  function renderSources() {
    const seg = $("sourceSeg");
    const sec = $("sourceSection");
    seg.innerHTML = "";
    const inp = S.controls.input;
    if (!inp) {
      sec.classList.add("hidden");
      return;
    }
    sec.classList.remove("hidden");
    for (const s of SOURCES) {
      const label = s.label;
      const b = el("button", "seg-btn", label);
      b.type = "button";
      if (!s.known) {
        b.disabled = true;
        b.classList.add("disabled");
        b.title = "该输入口的 DDC 码值尚未实测，暂不开放";
      } else if (inp.value === s.code) {
        b.classList.add("active");
        b.disabled = true;
        b.title = "当前输入";
      } else {
        b.title = "切到 " + s.label + "；切换后本机可能 DDC 失联，需在另一端或 OSD 切回";
        b.addEventListener("click", () => switchInput(s));
      }
      seg.append(b);
    }
  }

  /* ---------- color ---------- */

  // 0x14 色温预设：固件只接受 5/8/11/12；OSD 回读与 DDC 语义不完全一一对应
  // （OSD 标准与暖色都回读 5，需用 RGB 增益区分；DDC 写 5 会切到暖色）。
  const CT_OPTIONS = [
    { value: 5, label: "暖色" },
    { value: 8, label: "冷色" },
    { value: 12, label: "自定义" },
  ];

  function colorTempState() {
    const ct = S.controls.color_temp;
    const r = S.controls.red;
    const g = S.controls.green;
    const b = S.controls.blue;
    if (!ct) return { label: "", standard: false };
    const rgb = r && g && b ? [r.value, g.value, b.value] : null;
    if (ct.value === 5) {
      // 暖色固定为 50/50/42；标准档的 RGB 回读不是固定值（实测见过 28/28/28 和 71/72/60），
      // 只要不是暖色那组就按标准处理。
      if (rgb && rgb[0] === 50 && rgb[1] === 50 && rgb[2] === 42) return { label: "暖色", standard: false };
      return { label: "标准", standard: true };
    }
    if (ct.value === 8 || ct.value === 11) return { label: "冷色", standard: false };
    if (ct.value === 12) return { label: "自定义", standard: false };
    return { label: "预设 " + ct.value, standard: false };
  }

  function renderColorTemp() {
    const row = $("colorTempRow");
    const sel = $("colorTempSelect");
    const ct = S.controls.color_temp;
    if (!ct) {
      row.classList.add("hidden");
      sel.innerHTML = "";
      return;
    }
    row.classList.remove("hidden");
    const state = colorTempState();
    const selectable = CT_OPTIONS.some((o) => o.value === ct.value);
    sel.innerHTML = "";
    if (state.standard || !selectable) {
      const o = el("option", "", state.standard ? "标准（OSD）" : state.label + "（当前）");
      o.value = "";
      o.disabled = true;
      sel.append(o);
    }
    for (const opt of CT_OPTIONS) {
      const o = el("option", "", opt.label);
      o.value = String(opt.value);
      sel.append(o);
    }
    sel.value = state.standard || !selectable ? "" : String(ct.value);
  }

  async function setColorTemp(v) {
    const r = await call({ id: "color_temp", value: v });
    if (!(r && r.ok)) {
      toast((r && r.error) || "切换色温失败", true);
      renderColorTemp();
      return;
    }
    const hit = CT_OPTIONS.find((o) => o.value === r.value);
    toast("色温已切换：" + (hit ? hit.label : "值 " + r.value));
    await refresh(true);
  }

  // 色温 K ↔ 自定义档 RGB 增益映射：6500K 对应基准 30/30/30。
  // 用黑体辐射近似的 R/G、B/G 比例相对 6500K 缩放；实测固件把 RGB 增益
  // 下限钳在 30（写 25 读回 30），因此各通道都夹在 30–100。
  const KELVIN_MIN = 3000;
  const KELVIN_MAX = 10000;
  const KELVIN_STEP = 100;
  const KELVIN_NEUTRAL = 6500;
  const KELVIN_BASE_GAIN = 30;
  const KELVIN_MIN_GAIN = 30;
  const KELVIN_STRENGTH = 2;

  function blackbodyRgb(k) {
    const t = k / 100;
    let r;
    let g;
    let b;
    if (t <= 66) {
      r = 255;
      g = 99.4708025861 * Math.log(t) - 161.1195681661;
      b = t <= 19 ? 0 : 138.5177312231 * Math.log(t - 10) - 305.0447927307;
    } else {
      r = 329.698727446 * Math.pow(t - 60, -0.1332047592);
      g = 288.1221695283 * Math.pow(t - 60, -0.0755148492);
      b = 255;
    }
    const clamp = (x) => Math.max(0, Math.min(255, x));
    return [clamp(r), clamp(g), clamp(b)];
  }

  function kelvinToGains(k) {
    const [r, g, b] = blackbodyRgb(k);
    const [nr, ng, nb] = blackbodyRgb(KELVIN_NEUTRAL);
    const clampGain = (x) => Math.max(KELVIN_MIN_GAIN, Math.min(100, Math.round(x)));
    const ratioR = (r / g) / (nr / ng);
    const ratioB = (b / g) / (nb / ng);
    return [
      clampGain(KELVIN_BASE_GAIN * Math.pow(ratioR, KELVIN_STRENGTH)),
      KELVIN_BASE_GAIN,
      clampGain(KELVIN_BASE_GAIN * Math.pow(ratioB, KELVIN_STRENGTH)),
    ];
  }

  function gainsToKelvin(r, g, b) {
    let best = KELVIN_NEUTRAL;
    let bestD = Infinity;
    const span = Math.max(KELVIN_NEUTRAL - KELVIN_MIN, KELVIN_MAX - KELVIN_NEUTRAL);
    for (let d = 0; d <= span; d += KELVIN_STEP) {
      const ks = d === 0 ? [KELVIN_NEUTRAL] : [KELVIN_NEUTRAL - d, KELVIN_NEUTRAL + d];
      for (const k of ks) {
        if (k < KELVIN_MIN || k > KELVIN_MAX) continue;
        const [R, G, B] = kelvinToGains(k);
        const dist = (R - r) ** 2 + (G - g) ** 2 + (B - b) ** 2;
        if (dist < bestD) {
          bestD = dist;
          best = k;
        }
      }
    }
    return best;
  }

  // 预设色温档（OSD 切换后）显示的约定 K 值：仅作展示，不是实测值。
  const KELVIN_PRESET = { standard: 6500, warm: 5000, cool: 9300 };

  function presetKelvin() {
    const ct = S.controls.color_temp;
    if (!ct || ct.value === 12) return null;
    const state = colorTempState();
    if (state.standard) return KELVIN_PRESET.standard;
    if (state.label === "暖色") return KELVIN_PRESET.warm;
    if (state.label === "冷色") return KELVIN_PRESET.cool;
    return null;
  }

  function applyKelvinFill(range, k) {
    const p = pct(k - KELVIN_MIN, KELVIN_MAX - KELVIN_MIN);
    range.style.setProperty("--p", p.toFixed(1) + "%");
  }

  let kelvinDragging = false;
  let kelvinTimer = null;
  let kelvinBusy = false;
  let kelvinPending = null;
  let kelvinLast = null;

  function syncKelvin() {
    const row = $("kelvinRow");
    const range = $("kelvinSlider");
    const val = $("kelvinVal");
    const r = S.controls.red;
    const g = S.controls.green;
    const b = S.controls.blue;
    if (!row || !range || !val) return;
    if (!r || !g || !b) {
      row.classList.add("hidden");
      return;
    }
    row.classList.remove("hidden");
    range.disabled = false;
    row.classList.remove("disabled");
    row.title = "";
    if (kelvinDragging) return;
    let k = presetKelvin();
    if (k === null) {
      k = gainsToKelvin(r.value, g.value, b.value);
      if (kelvinLast !== null) {
        const [lr, lg, lb] = kelvinToGains(kelvinLast);
        if (lr === r.value && lg === g.value && lb === b.value) k = kelvinLast;
      }
    }
    range.value = String(k);
    applyKelvinFill(range, k);
    val.textContent = k + "K";
  }

  async function applyKelvin(k) {
    const ct = S.controls.color_temp;
    let force = false;
    if (ct && ct.value !== 12) {
      // 拖动即切到「自定义」；切换后固件可能保留旧 RGB 值，三通道全部强制重写
      const sw = await call({ id: "color_temp", value: 12 });
      if (!(sw && sw.ok)) {
        toast((sw && sw.error) || "切换到自定义色温失败", true);
        renderColor();
        return;
      }
      ct.value = sw.value;
      force = true;
    }
    const [rr, gg, bb] = kelvinToGains(k);
    for (const [id, target] of [["red", rr], ["green", gg], ["blue", bb]]) {
      const c = S.controls[id];
      if (!c || (!force && c.value === target)) continue;
      const res = await call({ id, value: target });
      if (!(res && res.ok)) {
        toast((res && res.error) || "写入色温失败", true);
        break;
      }
      c.value = res.value;
    }
    kelvinLast = k;
    renderColor();
  }

  // 串行队列：拖动过程中多次停顿只保留最新的 K，写完最新值前不会乱同步滑块
  async function runKelvin() {
    kelvinBusy = true;
    try {
      while (kelvinPending !== null) {
        const k = kelvinPending;
        kelvinPending = null;
        await applyKelvin(k);
      }
    } finally {
      kelvinBusy = false;
      kelvinDragging = false;
      syncKelvin();
    }
  }

  function queueKelvin(k) {
    kelvinPending = k;
    if (!kelvinBusy) runKelvin();
  }

  function renderColor() {
    const contrast = $("contrastControls");
    contrast.innerHTML = "";
    if (S.controls.contrast) contrast.append(makeSliderRow("contrast", META.contrast.label));
    renderColorTemp();
    const ct = S.controls.color_temp;
    // 实测：预设色温档下 RGB 增益只读（写 0x16/18/1A 被忽略），仅「自定义」(12) 可调
    const presetLocked = !!(ct && ct.value !== 12);
    const rows = $("rgbRows");
    rows.innerHTML = "";
    let have = 0;
    for (const [id, label] of RGB) {
      if (S.controls[id]) {
        rows.append(
          makeSliderRow(id, label, {
            disabled: presetLocked,
            disabledTitle: "预设色温档下 RGB 增益只读，切到「自定义」后可调",
          })
        );
        have++;
      }
    }
    const hint = $("colorHint");
    if (hint) {
      hint.textContent = presetLocked
        ? "预设色温档下 RGB 增益只读；拖动 K 滑块会自动切到「自定义」并写入 RGB"
        : "自定义档：K 值按 RGB 增益换算（6500K = 30/30/30，下限 30），也可直接调 RGB";
    }
    $("disc-color").classList.toggle("hidden", have === 0 && !ct && !S.controls.contrast);
    updateSummaries();
  }

  /* ---------- render ---------- */

  function renderDisplayStatus() {
    const s = S.status;
    const enabled = (v) => (v === true ? "已开启" : v === false ? "已关闭" : "未知");
    const hz = (v) => (Number.isFinite(v) && v > 0 ? Number(v.toFixed(2)) + " Hz" : "未知");
    $("displayStatusSource").textContent = (s.system_source || "系统") + " + DDC · 只读";
    $("displayResolution").textContent =
      Number.isInteger(s.width) && s.width > 0 && Number.isInteger(s.height) && s.height > 0
        ? s.width + "×" + s.height
        : "未知";
    $("displayResolution").title = "显示器接收的输出分辨率，不是 HiDPI 渲染缓冲区或逻辑桌面尺寸";
    $("displayRefresh").textContent = hz(s.refresh_hz);
    $("displayRefresh").title = "系统当前设定的刷新率，不是游戏实时帧率";
    $("displayHdr").textContent = enabled(s.hdr_enabled);
    $("displayHdr").title = "系统 HDR 输出状态，不是直接读取显示器 OSD 开关";
    $("displayFreesync").textContent = enabled(s.freesync_enabled);
    $("displayFreesync").title = s.system_source === "Windows"
      ? "Windows 暂未接入可靠的 FreeSync 开关读取接口；未知不代表关闭"
      : "从系统侧宣告的 VRR 能力间接判断；仅 macOS 此机验证与 OSD FreeSync 同步";
    $("displayDdcRefresh").textContent = hz(s.monitor_refresh_hz);
    $("displayDdcRefresh").title = "显示器 VCP 0xAE 回报值，可能与系统设定略有差异，不是实时帧率";
    $("statusSummary").textContent = [
      $("displayResolution").textContent === "未知" ? "分辨率未知" : $("displayResolution").textContent,
      $("displayRefresh").textContent === "未知" ? "刷新率未知" : $("displayRefresh").textContent,
      s.hdr_enabled === true ? "HDR 开启" : s.hdr_enabled === false ? "HDR 关闭" : "HDR 未知",
    ].join(" · ");
  }

  function applyDiscUI() {
    for (const k of ["color", "status", "app"]) {
      const sec = $("disc-" + k);
      if (sec) sec.classList.toggle("open", !!openDisc[k]);
    }
    document.querySelectorAll(".disc-head").forEach((btn) => {
      btn.setAttribute("aria-expanded", String(!!openDisc[btn.dataset.disc]));
    });
  }

  function render() {
    const model = $("modelName");
    const status = $("statusText");
    const dot = $("statusDot");
    const stateBox = $("stateBox");
    const mainArea = $("mainArea");

    if (!S.ok) {
      model.textContent = "未发现显示器";
      status.textContent = "未连接";
      dot.classList.remove("on");
      $("statusSummary").textContent = "";
      $("stateTitle").textContent = "未发现可控制的外接显示器";
      $("stateMsg").textContent =
        S.error || "请确认显示器已开机，并处于 USB-C 输入（DDC/CI 需在 OSD 中开启）";
      stateBox.classList.remove("hidden");
      mainArea.classList.add("hidden");
      return;
    }

    model.textContent = S.display || "显示器";
    model.title = S.display || "显示器";
    status.textContent = "已连接" + (S.input_label ? " · " + S.input_label : "");
    dot.classList.add("on");
    stateBox.classList.add("hidden");
    mainArea.classList.remove("hidden");

    renderDisplayStatus();
    renderSources();

    const fast = $("fastControls");
    fast.innerHTML = "";
    for (const id of ["luminance", "volume"]) {
      if (S.controls[id]) {
        fast.append(makeSliderRow(id, META[id].label, { quick: true, mute: !!META[id].mute }));
      }
    }
    renderColor();

    applyDiscUI();
    updateSummaries();
  }

  let busy = false;
  let lastRefresh = 0;
  const REFRESH_MIN_MS = 3000;

  function hasPendingWrites() {
    return Object.values(timers).some((t) => t);
  }

  async function refresh(showSpinner) {
    if (busy) return;
    busy = true;
    const btn = $("refreshBtn");
    if (showSpinner) btn.classList.add("spin");
    let p;
    try {
      p = await invoke("probe");
    } catch (e) {
      p = { ok: false, error: String(e) };
    }
    busy = false;
    lastRefresh = Date.now();
    S.ok = !!(p && p.ok);
    S.display = (p && p.display) || "";
    S.error = (p && p.error) || "";
    S.input_label = (p && p.input_label) || "";
    S.controls = (p && p.controls) || {};
    S.status = (p && p.status) || {};
    btn.classList.remove("spin");
    render();
  }

  // 窗口每次获得焦点只做节流刷新：3 秒内不重复探测；有未落盘的滑杆写入时跳过
  function refreshIfStale() {
    if ($("panel").inert || busy || hasPendingWrites()) return;
    if (Date.now() - lastRefresh < REFRESH_MIN_MS) return;
    refresh(false);
  }

  function bindDisc() {
    document.querySelectorAll(".disc-head").forEach((btn) => {
      btn.addEventListener("click", () => {
        const k = btn.dataset.disc;
        openDisc[k] = !openDisc[k];
        try {
          localStorage.setItem("hisense.openDisc", JSON.stringify(openDisc));
        } catch (e) {}
        applyDiscUI();
      });
    });
  }

  function bindResize() {
    const panel = $("panel");
    let last = 0;
    const fire = () => {
      const h = Math.ceil(panel.getBoundingClientRect().height);
      if (h <= 0 || h === last) return;
      last = h;
      invoke("resize_panel", { height: h }).then((limit) => {
        if (Number.isFinite(limit) && limit > 0) {
          document.documentElement.style.setProperty("--panel-max-height", limit + "px");
        }
      }).catch(() => {});
    };
    if (window.ResizeObserver) new ResizeObserver(fire).observe(panel);
    window.addEventListener("resize", fire);
  }

  async function bindAutostart() {
    const toggle = $("autostartSwitch");
    const hint = $("autostartHint");
    toggle.addEventListener("change", async () => {
      const enabled = toggle.checked;
      toggle.disabled = true;
      hint.textContent = "正在保存…";
      try {
        toggle.checked = await invoke("set_autostart", { enabled });
        hint.textContent = "登录后在托盘运行";
      } catch (e) {
        toggle.checked = !enabled;
        hint.textContent = "保存失败：" + ((e && e.message) || String(e));
      } finally {
        toggle.disabled = false;
      }
    });
    try {
      toggle.checked = await invoke("autostart_status");
      toggle.disabled = false;
    } catch (e) {
      hint.textContent = "无法读取自启设置：" + ((e && e.message) || String(e));
    }
  }

  async function bindUpdater() {
    const button = $("updateCheckBtn");
    const hint = $("updateHint");
    const panel = $("panel");
    const interval = 6 * 60 * 60 * 1000;
    let currentVersion = "";
    let updating = false;
    let lastCheck = 0;
    const label = (text) => (currentVersion ? "v" + currentVersion + " · " : "") + text;

    async function checkUpdates() {
      if (updating) return;
      updating = true;
      lastCheck = Date.now();
      button.disabled = true;
      hint.title = "";
      hint.textContent = label("正在检查更新…");
      let step = "检查";
      let installed = false;
      try {
        const update = await invoke("check_update");
        if (!update.version) {
          hint.textContent = label(update.release_available ? "已是最新版本" : "暂无更新信息");
          return;
        }
        const version = update.version;
        step = "下载";
        hint.textContent = label("正在下载 v" + version + "…");
        await invoke("download_update", { version });
        step = "准备安装";
        panel.inert = true;
        hint.textContent = label("等待当前操作完成…");
        const deadline = Date.now() + 30000;
        while (activeInvocations || busy || hasPendingWrites()) {
          if (Date.now() >= deadline) throw new Error("当前操作尚未完成，请稍后重试");
          await new Promise((resolve) => setTimeout(resolve, 100));
        }
        step = "安装";
        hint.textContent = label("正在安装 v" + version + "…");
        await invoke("install_update", { version });
        installed = true;
        hint.textContent = "更新已安装，正在重启…";
      } catch (error) {
        hint.textContent = label(step + "失败，请稍后重试");
        hint.title = (error && error.message) || String(error);
      } finally {
        if (!installed) {
          updating = false;
          button.disabled = false;
          panel.inert = false;
        }
      }
    }

    button.addEventListener("click", checkUpdates);
    try {
      currentVersion = await invoke("app_version");
      $("sumApp").textContent = currentVersion ? "v" + currentVersion : "";
    } catch (error) {}
    window.setInterval(() => checkUpdates(), interval);
    window.addEventListener("focus", () => {
      if (Date.now() - lastCheck >= interval) checkUpdates();
    });
    await checkUpdates();
  }

  async function init() {
    try {
      document.documentElement.dataset.platform = await invoke("platform");
    } catch (e) {}
    bindDisc();
    bindResize();
    await bindAutostart();

    $("refreshBtn").addEventListener("click", () => refresh(true));
    $("retryBtn").addEventListener("click", () => refresh(true));
    $("colorTempSelect").addEventListener("change", (e) => {
      const raw = e.target.value;
      if (!raw) return;
      const v = Number(raw);
      if (!CT_OPTIONS.some((o) => o.value === v)) return;
      setColorTemp(v);
    });

    const kelvin = $("kelvinSlider");
    kelvin.addEventListener("input", () => {
      const k = Number(kelvin.value);
      $("kelvinVal").textContent = k + "K";
      applyKelvinFill(kelvin, k);
      kelvinDragging = true;
      clearTimeout(kelvinTimer);
      kelvinTimer = setTimeout(() => {
        kelvinTimer = null;
        queueKelvin(k);
      }, 250);
    });

    await refresh(true);

    window.addEventListener("focus", refreshIfStale);
    await bindUpdater();
  }

  document.addEventListener("DOMContentLoaded", init);
})();
