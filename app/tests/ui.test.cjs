const assert = require("node:assert/strict");
const { readFileSync } = require("node:fs");
const { join } = require("node:path");
const { test } = require("node:test");
const vm = require("node:vm");
const UI = join(__dirname, "../ui");

class Element {
  constructor() {
    this.children = [];
    this.listeners = {};
    this.textContent = "";
    this.inert = false;
    this.dataset = {};
    this.attributes = {};
    this.style = { setProperty() {} };
    const classes = new Set();
    this.classList = {
      add: (name) => classes.add(name),
      remove: (name) => classes.delete(name),
      contains: (name) => classes.has(name),
      toggle: (name, on) => (on ? classes.add(name) : classes.delete(name)),
    };
  }
  setAttribute(name, value) { this.attributes[name] = value; }
  set className(value) {
    for (const name of value.split(" ").filter(Boolean)) this.classList.add(name);
  }
  set innerHTML(_) { this.children = []; }
  append(...children) {
    for (const child of children) {
      for (const node of child.fragment ? child.children : [child]) {
        node.parent = this;
        this.children.push(node);
      }
    }
  }
  remove() { this.parent.children = this.parent.children.filter((c) => c !== this); }
  focus() {}
  addEventListener(name, callback) { this.listeners[name] = callback; }
}

async function panel(status, options = {}) {
  const html = readFileSync(join(UI, "index.html"), "utf8");
  const elements = Object.fromEntries([...html.matchAll(/id="([^"]+)"/g)].map((m) => [m[1], new Element()]));
  const listeners = {};
  let probe = options.initialProbe || { ok: true, display: "27G7S-PRO", controls: options.controls || {}, status };
  const intervals = [];
  const windowListeners = {};
  const disclosures = ["color", "status", "app"].map((key) => {
    const button = new Element();
    button.dataset.disc = key;
    return button;
  });
  const findClass = (name) => {
    const find = (element) => element.classList?.contains(name)
      ? element : (element.children || []).map(find).find(Boolean);
    return Object.values(elements).map(find).find(Boolean) || null;
  };
  const document = {
    documentElement: new Element(),
    getElementById: (id) => elements[id] || null,
    createElement: () => new Element(),
    createDocumentFragment: () => Object.assign(new Element(), { fragment: true }),
    querySelector: (selector) => findClass(selector.slice(1)),
    querySelectorAll: (selector) => selector === ".disc-head" ? disclosures : [],
    addEventListener: (name, callback) => { listeners[name] = callback; },
  };
  const window = {
    __TAURI__: { core: { invoke: async (name, args) =>
      name === "platform" ? options.platform || "macos"
        : name === "app_version" ? options.version || "0.2.5"
        : name === "check_update" ? options.checkUpdate ? options.checkUpdate() : { version: null, release_available: true }
        : name === "download_update" ? options.downloadUpdate && options.downloadUpdate(args)
        : name === "install_update" ? options.installUpdate && options.installUpdate(args)
        : name === "autostart_status" ? options.autostart || false
        : name === "set_autostart" ? options.setAutostart ? options.setAutostart(args) : args.enabled
        : name === "probe" ? probe
        : name === "set_value" && options.setValue ? options.setValue(args) : [] } },
    setInterval: (callback, delay) => { intervals.push({ callback, delay }); },
    addEventListener: (name, callback) => { (windowListeners[name] ||= []).push(callback); },
  };
  vm.runInNewContext(readFileSync(join(UI, "app.js"), "utf8"), {
    window, document, localStorage: { getItem: () => null, setItem() {} }, setTimeout, clearTimeout,
    Date: options.clock || Date,
  });
  if (options.onReady) options.onReady(elements);
  await listeners.DOMContentLoaded();
  return {
    text: (id) => elements[id].textContent,
    elements,
    disclosures,
    intervals,
    windowListeners,
    root: document.documentElement,
    refresh: async (next) => {
      probe = next;
      await elements.refreshBtn.listeners.click();
    },
  };
}

test("shows the detected monitor name and updates it on refresh", async () => {
  const p = await panel({});
  assert.equal(p.text("modelName"), "27G7S-PRO");
  await p.refresh({ ok: true, display: "Another Monitor", controls: {}, status: {} });
  assert.equal(p.text("modelName"), "Another Monitor");
  assert.equal(p.elements.modelName.title, "Another Monitor");
  await p.refresh({ ok: true, display: "", controls: {}, status: {} });
  assert.equal(p.text("modelName"), "显示器");
  await p.refresh({ ok: false });
  assert.equal(p.text("modelName"), "未发现显示器");
});

test("checks updates automatically without a monitor and distinguishes an unavailable release", async () => {
  let checks = 0;
  const p = await panel({}, {
    initialProbe: { ok: false },
    version: "1.2.3",
    checkUpdate: () => {
      checks++;
      return { version: null, release_available: checks > 1 };
    },
  });
  assert.equal(p.text("modelName"), "未发现显示器");
  assert.equal(p.text("updateHint"), "v1.2.3 · 暂无更新信息");
  assert.equal(p.elements.updateCheckBtn.disabled, false);
  assert.equal(p.elements.panel.inert, false);
  await p.intervals[0].callback();
  assert.equal(checks, 2);
  assert.equal(p.text("updateHint"), "v1.2.3 · 已是最新版本");
});

test("coalesces manual and automatic checks while a check is running", async () => {
  let releaseCheck, notifyStarted, elements;
  let checks = 0;
  const started = new Promise((resolve) => { notifyStarted = resolve; });
  const pending = new Promise((resolve) => { releaseCheck = resolve; });
  const loading = panel({}, {
    onReady: (value) => { elements = value; },
    checkUpdate: () => { checks++; notifyStarted(); return pending; },
  });
  await started;
  assert.equal(elements.updateCheckBtn.disabled, true);
  await elements.updateCheckBtn.listeners.click();
  assert.equal(checks, 1);
  releaseCheck({ version: null, release_available: true });
  const p = await loading;
  assert.equal(p.elements.updateCheckBtn.disabled, false);
});

test("keeps controls usable during download and drains queued and active writes before installation", async () => {
  let elements, releaseWrite, notifyWrite;
  const events = [];
  const writeStarted = new Promise((resolve) => { notifyWrite = resolve; });
  const writeResult = new Promise((resolve) => { releaseWrite = resolve; });
  const loading = panel({}, {
    controls: { luminance: { value: 50, max: 100 } },
    onReady: (value) => { elements = value; },
    checkUpdate: () => ({ version: "0.2.3", release_available: true }),
    downloadUpdate: ({ version }) => {
      events.push("download:" + version);
      assert.equal(elements.panel.inert, false);
      const slider = elements.fastControls.children[0].children.find((c) => c.type === "range");
      slider.value = "88";
      slider.listeners.input();
    },
    setValue: (args) => { events.push("write:" + args.value); notifyWrite(); return writeResult; },
    installUpdate: ({ version }) => {
      assert.equal(elements.panel.inert, true);
      events.push("install:" + version);
    },
  });
  await writeStarted;
  assert.equal(elements.panel.inert, true);
  assert.match(elements.updateHint.textContent, /等待当前操作完成/);
  assert.deepEqual(events, ["download:0.2.3", "write:88"]);
  releaseWrite({ ok: true, value: 88 });
  const p = await loading;
  assert.deepEqual(events, ["download:0.2.3", "write:88", "install:0.2.3"]);
  assert.match(p.text("updateHint"), /正在重启/);
  await p.elements.updateCheckBtn.listeners.click();
  assert.equal(events.length, 3);
});

test("never installs a failed download and permits a fresh retry", async () => {
  let downloads = 0, installs = 0;
  const p = await panel({}, {
    checkUpdate: () => ({ version: "0.2.3", release_available: true }),
    downloadUpdate: () => { if (++downloads === 1) throw new Error("签名校验失败"); },
    installUpdate: () => { installs++; },
  });
  assert.equal(installs, 0);
  assert.match(p.text("updateHint"), /下载失败/);
  assert.equal(p.elements.updateHint.title, "签名校验失败");
  assert.equal(p.elements.updateCheckBtn.disabled, false);
  assert.equal(p.elements.panel.inert, false);
  await p.elements.updateCheckBtn.listeners.click();
  assert.equal(downloads, 2);
  assert.equal(installs, 1);
});

test("restores the panel after an installation failure and uses fresh version metadata on retry", async () => {
  const versions = [];
  const p = await panel({}, {
    checkUpdate: () => ({ version: versions.length ? "0.2.4" : "0.2.3", release_available: true }),
    installUpdate: ({ version }) => {
      versions.push(version);
      if (versions.length === 1) throw new Error("权限不足");
    },
  });
  assert.match(p.text("updateHint"), /安装失败/);
  assert.equal(p.elements.updateCheckBtn.disabled, false);
  assert.equal(p.elements.panel.inert, false);
  await p.elements.updateCheckBtn.listeners.click();
  assert.deepEqual(versions, ["0.2.3", "0.2.4"]);
});

test("cancels installation when native operations cannot drain and restores interaction", async () => {
  let elements, releaseAutostart, saving;
  let installs = 0, time = 0;
  const p = await panel({}, {
    clock: { now: () => { time += 40000; return time; } },
    onReady: (value) => { elements = value; },
    checkUpdate: () => ({ version: "0.2.3", release_available: true }),
    setAutostart: () => new Promise((resolve) => { releaseAutostart = resolve; }),
    downloadUpdate: () => {
      elements.autostartSwitch.checked = true;
      saving = elements.autostartSwitch.listeners.change();
    },
    installUpdate: () => { installs++; },
  });
  assert.equal(installs, 0);
  assert.match(p.text("updateHint"), /准备安装失败/);
  assert.equal(p.elements.panel.inert, false);
  assert.equal(p.elements.updateCheckBtn.disabled, false);
  releaseAutostart(true);
  await saving;
});

test("shows check errors without locking controls and lets the user retry", async () => {
  let checks = 0;
  const p = await panel({}, {
    checkUpdate: () => {
      if (++checks === 1) throw new Error("网络不可用");
      return { version: null, release_available: true };
    },
  });
  assert.match(p.text("updateHint"), /检查失败/);
  assert.equal(p.elements.updateHint.title, "网络不可用");
  assert.equal(p.elements.panel.inert, false);
  await p.elements.updateCheckBtn.listeners.click();
  assert.match(p.text("updateHint"), /已是最新版本/);
});

test("initializes the Windows backdrop without using a different UI", async () => {
  const p = await panel({}, {
    platform: "windows",
    controls: {
      luminance: { value: 72, max: 100 },
      volume: { value: 42, max: 100 },
      mute: { value: 0, max: 1 },
    },
  });
  assert.equal(p.root.dataset.platform, "windows");
  assert.deepEqual(p.elements.fastControls.children.map((row) => row.dataset.id), ["luminance", "volume"]);
  assert.equal(p.elements.mainArea.classList.contains("hidden"), false);
});

test("loads and changes the system autostart setting independently of the monitor", async () => {
  const calls = [];
  const p = await panel({}, {
    autostart: true,
    setAutostart: ({ enabled }) => { calls.push(enabled); return enabled; },
  });
  const toggle = p.elements.autostartSwitch;
  assert.equal(toggle.checked, true);
  await p.refresh({ ok: false });
  toggle.checked = false;
  await toggle.listeners.change();
  assert.deepEqual(calls, [false]);
  assert.equal(toggle.checked, false);
  assert.equal(toggle.disabled, false);
});

test("reverts the autostart switch and reports failure when registration is rejected", async () => {
  const p = await panel({}, { setAutostart: () => { throw new Error("拒绝访问"); } });
  const toggle = p.elements.autostartSwitch;
  toggle.checked = true;
  await toggle.listeners.change();
  assert.equal(toggle.checked, false);
  assert.equal(toggle.disabled, false);
  assert.match(p.text("autostartHint"), /保存失败：拒绝访问/);
});

test("shows output resolution, refresh rates, HDR and FreeSync", async () => {
  const p = await panel({
    system_source: "macOS",
    width: 3840, height: 2160, refresh_hz: 144, monitor_refresh_hz: 143.05,
    hdr_enabled: true, freesync_enabled: true,
  });
  assert.equal(p.text("displayResolution"), "3840×2160");
  assert.equal(p.text("displayRefresh"), "144 Hz");
  assert.equal(p.text("displayDdcRefresh"), "143.05 Hz");
  assert.equal(p.text("displayHdr"), "已开启");
  assert.equal(p.text("displayFreesync"), "已开启");
  assert.equal(p.text("displayStatusSource"), "macOS + DDC · 只读");
});

test("labels Windows system readings and does not infer an unavailable FreeSync state", async () => {
  const p = await panel({
    system_source: "Windows", width: 3840, height: 2160,
    refresh_hz: 144000 / 1001, monitor_refresh_hz: 143.05, hdr_enabled: true,
  });
  assert.equal(p.text("displayStatusSource"), "Windows + DDC · 只读");
  assert.equal(p.text("displayResolution"), "3840×2160");
  assert.equal(p.text("displayRefresh"), "143.86 Hz");
  assert.equal(p.text("displayHdr"), "已开启");
  assert.equal(p.text("displayFreesync"), "未知");
  assert.match(p.elements.displayHdr.title, /不是直接读取/);
  assert.match(p.elements.displayFreesync.title, /未知不代表关闭/);
});

test("preserves explicit off states and displays unavailable readings as unknown", async () => {
  const p = await panel({
    width: 0, height: 2160, refresh_hz: 0, monitor_refresh_hz: null,
    hdr_enabled: false, freesync_enabled: false,
  });
  assert.equal(p.text("displayResolution"), "未知");
  assert.equal(p.text("displayRefresh"), "未知");
  assert.equal(p.text("displayDdcRefresh"), "未知");
  assert.equal(p.text("displayHdr"), "已关闭");
  assert.equal(p.text("displayFreesync"), "已关闭");
});

test("clears stale status on refresh without hiding working DDC controls", async () => {
  const p = await panel({ hdr_enabled: true, freesync_enabled: true });
  await p.refresh({ ok: true, display: "27G7S-PRO", controls: {} });
  for (const id of ["displayResolution", "displayRefresh", "displayDdcRefresh", "displayHdr", "displayFreesync"]) {
    assert.equal(p.text(id), "未知");
  }
  assert.equal(p.elements.mainArea.classList.contains("hidden"), false);
  await p.refresh({ ok: false, error: "未连接" });
  assert.equal(p.elements.mainArea.classList.contains("hidden"), true);
  assert.equal(p.elements.stateBox.classList.contains("hidden"), false);
  assert.equal(p.text("statusSummary"), "");
});

test("keeps daily controls on the home panel and hides the empty color disclosure", async () => {
  const p = await panel({ width: 3840, height: 2160, refresh_hz: 144, hdr_enabled: true }, {
    controls: {
      luminance: { value: 72, max: 100 },
      volume: { value: 42, max: 100 },
      mute: { value: 1, max: 1 },
      input: { value: 8, max: 14 },
    },
  });
  assert.equal(p.text("statusSummary"), "3840×2160 · 144 Hz · HDR 开启");
  assert.deepEqual(p.elements.fastControls.children.map((row) => row.dataset.id), ["luminance", "volume"]);
  for (const [index, label] of ["亮度", "音量"].entries()) {
    const row = p.elements.fastControls.children[index];
    assert.equal(row.children.length, 3);
    assert.equal(row.children.some((c) => c.classList.contains("slider-label")), false);
    assert.equal(row.children[1].type, "range");
    assert.equal(row.children[1].attributes["aria-label"], label);
    assert.equal(row.children[2].classList.contains("slider-val"), true);
  }
  assert.equal(p.text("sumColor"), "");
  assert.equal(p.elements["disc-color"].classList.contains("hidden"), true);
  assert.deepEqual(p.elements.sourceSeg.children.map((button) => button.textContent), ["USB-C", "DP", "HDMI 1", "HDMI 2"]);
  assert.equal(p.disclosures[0].attributes["aria-expanded"], "false");
  p.disclosures[0].listeners.click();
  assert.equal(p.disclosures[0].attributes["aria-expanded"], "true");
  assert.equal(p.elements["disc-color"].classList.contains("open"), true);
  assert.equal(p.disclosures[2].attributes["aria-expanded"], "false");
  p.disclosures[2].listeners.click();
  assert.equal(p.disclosures[2].attributes["aria-expanded"], "true");
  assert.equal(p.elements["disc-app"].classList.contains("open"), true);
});

test("switches each input with one click and keeps the current input disabled", async () => {
  for (const [current, target, label] of [[8, 7, "DP"], [8, 5, "HDMI 1"], [8, 6, "HDMI 2"], [7, 8, "USB-C"]]) {
    const writes = [];
    const p = await panel({}, {
      controls: { input: { value: current, max: 14 } },
      setValue: (args) => {
        writes.push(args);
        return { ok: true, value: args.value };
      },
    });
    const active = p.elements.sourceSeg.children.find((b) => b.classList.contains("active"));
    assert.equal(active.disabled, true);
    const button = p.elements.sourceSeg.children.find((b) => b.textContent === label);
    await button.listeners.click();
    assert.equal(writes.length, 1);
    assert.equal(writes[0].id, "input");
    assert.equal(writes[0].value, target);
    assert.equal(button.textContent, label);
    assert.equal(p.text("stateTitle"), "已切换到 " + label);
    assert.equal(p.text("stateMsg").includes("重新扫描"), true);
    assert.equal(p.elements.mainArea.classList.contains("hidden"), true);
  }
});

test("does not imply HDR is off when display status is unavailable", async () => {
  const p = await panel({});
  assert.equal(p.text("statusSummary"), "分辨率未知 · 刷新率未知 · HDR 未知");
});

test("removes preset 11 without mislabeling an existing cold setting as warm", async () => {
  const writes = [];
  const p = await panel({}, {
    controls: { color_temp: { value: 11, max: 12 } },
    setValue: (args) => { writes.push(args); return { ok: true, value: args.value }; },
  });
  const select = p.elements.colorTempSelect;
  assert.equal(select.value, "");
  assert.equal(select.children[0].textContent, "冷色（当前）");
  assert.equal(select.children[0].disabled, true);
  assert.deepEqual(select.children.filter((o) => !o.disabled).map((o) => o.textContent), ["暖色", "冷色", "自定义"]);
  select.listeners.change({ target: { value: "11" } });
  assert.equal(writes.length, 0);
  assert.equal(p.text("sumColor"), "冷色");
});

test("refreshes the mute icon without adding text or changing the saved volume level", async () => {
  const controls = { volume: { value: 42, max: 100 }, mute: { value: 0, max: 1 } };
  const p = await panel({}, { controls });
  const button = () => p.elements.fastControls.children[0].children.find((c) => c.id === "muteBtn");
  const slider = () => p.elements.fastControls.children[0].children.find((c) => c.type === "range");
  assert.equal(p.elements.fastControls.children[0].children.length, 3);
  assert.equal(button().attributes["aria-pressed"], "true");
  assert.equal(button().title, "取消静音");
  assert.equal(slider().value, "42");
  await p.refresh({ ok: true, controls: { ...controls, mute: { value: 1, max: 1 } } });
  assert.equal(p.elements.fastControls.children[0].children.length, 3);
  assert.equal(button().attributes["aria-pressed"], "false");
  assert.equal(button().title, "静音");
  assert.equal(slider().value, "42");
});

test("uses Hisense mute values for both toggle directions and their feedback", async () => {
  const writes = [];
  const p = await panel({}, {
    controls: { volume: { value: 42, max: 100 }, mute: { value: 1, max: 1 } },
    setValue: async ({ id, value }) => {
      writes.push({ id, value });
      return { ok: true, value };
    },
  });
  const row = p.elements.fastControls.children[0];
  const button = row.children.find((c) => c.id === "muteBtn");
  const slider = row.children.find((c) => c.type === "range");
  assert.equal(button.title, "静音");
  assert.equal(button.attributes["aria-pressed"], "false");
  assert.equal(button.classList.contains("muted"), false);
  assert.equal(row.children.length, 3);

  await button.listeners.click();
  assert.deepEqual(writes, [{ id: "mute", value: 0 }]);
  assert.equal(button.title, "取消静音");
  assert.equal(button.attributes["aria-pressed"], "true");
  assert.equal(button.classList.contains("muted"), true);
  assert.equal(row.children.length, 3);
  assert.equal(p.text("toast"), "已静音");
  assert.equal(slider.value, "42");

  await button.listeners.click();
  assert.deepEqual(writes, [{ id: "mute", value: 0 }, { id: "mute", value: 1 }]);
  assert.equal(button.title, "静音");
  assert.equal(button.attributes["aria-pressed"], "false");
  assert.equal(button.classList.contains("muted"), false);
  assert.equal(row.children.length, 3);
  assert.equal(p.text("toast"), "已取消静音");
  assert.equal(slider.value, "42");
});

test("maps the K slider to custom RGB gains and switches from presets automatically", async () => {
  const writes = [];
  const p = await panel({}, {
    controls: {
      color_temp: { value: 12, max: 12 },
      red: { value: 28, max: 100 },
      green: { value: 28, max: 100 },
      blue: { value: 28, max: 100 },
    },
    setValue: async (args) => { writes.push({ id: args.id, value: args.value }); return { ok: true, value: args.value }; },
  });
  const slider = p.elements.kelvinSlider;
  assert.equal(slider.disabled, false);
  assert.equal(slider.value, "6500");
  assert.equal(p.text("kelvinVal"), "6500K");
  slider.value = "5000";
  slider.listeners.input();
  assert.equal(p.text("kelvinVal"), "5000K");
  await new Promise((resolve) => setTimeout(resolve, 320));
  assert.deepEqual(writes, [{ id: "red", value: 37 }, { id: "green", value: 30 }, { id: "blue", value: 30 }]);
  assert.equal(p.text("kelvinVal"), "5000K");

  const presetWrites = [];
  const preset = await panel({}, {
    controls: {
      color_temp: { value: 5, max: 12 },
      red: { value: 71, max: 100 },
      green: { value: 72, max: 100 },
      blue: { value: 60, max: 100 },
    },
    setValue: async (args) => { presetWrites.push({ id: args.id, value: args.value }); return { ok: true, value: args.value }; },
  });
  assert.equal(preset.elements.kelvinSlider.disabled, false);
  assert.equal(preset.elements.kelvinSlider.value, "6500");
  assert.equal(preset.text("kelvinVal"), "6500K");
  preset.elements.kelvinSlider.value = "5000";
  preset.elements.kelvinSlider.listeners.input();
  await new Promise((resolve) => setTimeout(resolve, 320));
  assert.deepEqual(presetWrites, [
    { id: "color_temp", value: 12 },
    { id: "red", value: 37 },
    { id: "green", value: 30 },
    { id: "blue", value: 30 },
  ]);
  assert.equal(preset.text("kelvinVal"), "5000K");

  const cold = await panel({}, {
    controls: {
      color_temp: { value: 8, max: 12 },
      red: { value: 47, max: 100 },
      green: { value: 50, max: 100 },
      blue: { value: 47, max: 100 },
    },
  });
  assert.equal(cold.elements.kelvinSlider.value, "9300");
  assert.equal(cold.text("kelvinVal"), "9300K");
});

test("recognizes standard color temp even when RGB gains read back differently", async () => {
  for (const rgb of [[28, 28, 28], [71, 72, 60]]) {
    const p = await panel({}, {
      controls: {
        color_temp: { value: 5, max: 12 },
        red: { value: rgb[0], max: 100 },
        green: { value: rgb[1], max: 100 },
        blue: { value: rgb[2], max: 100 },
      },
    });
    assert.equal(p.text("sumColor"), "标准");
    const select = p.elements.colorTempSelect;
    assert.equal(select.children[0].textContent, "标准（OSD）");
    assert.equal(select.value, "");
  }
  const warm = await panel({}, {
    controls: {
      color_temp: { value: 5, max: 12 },
      red: { value: 50, max: 100 },
      green: { value: 50, max: 100 },
      blue: { value: 42, max: 100 },
    },
  });
  assert.equal(warm.text("sumColor"), "暖色");
});
