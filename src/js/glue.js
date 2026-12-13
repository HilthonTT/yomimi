// Small JS helpers the Rust UI calls through wasm-bindgen.

let JASSUB = null;
const linux = /Linux/.test(navigator.userAgent) && !/Android/.test(navigator.userAgent);

export async function subsCreate(video, content, fonts, offset) {
  if (!JASSUB) {
    JASSUB = (await import("/jassub/jassub.es.js")).default;
  }
  const r = new JASSUB({
    video,
    subContent: content,
    fonts,
    timeOffset: offset,
    workerUrl: "/jassub/jassub-worker.js",
    wasmUrl: "/jassub/jassub-worker.wasm",
    modernWasmUrl: "/jassub/jassub-worker-modern.wasm",
    availableFonts: { "liberation sans": "/jassub/default.woff2" },
    fallbackFont: "liberation sans",
    // WebKitGTK's requestVideoFrameCallback never fires and its worker OffscreenCanvas is unreliable.
    onDemandRender: !linux,
    offscreenRender: !linux,
  });
  // The video is usually loaded already, so JASSUB's own ResizeObserver may not fire.
  const fit = () => {
    try {
      r.resize();
    } catch (_) {}
  };
  fit();
  video.addEventListener("loadedmetadata", fit);
  video.removeEventListener("ratechange", r._boundSetRate, false);
  const rate = () => r.setRate(video.playbackRate);
  video.addEventListener("ratechange", rate);
  if (video.playbackRate !== 1) rate();
  r.__yomimiUnfit = () => {
    video.removeEventListener("loadedmetadata", fit);
    video.removeEventListener("ratechange", rate);
  };
  return r;
}

export function subsSetTrack(r, content) {
  r.setTrack(content);
}

export function subsSetOffset(r, offset) {
  r.timeOffset = offset;
}

export function subsAddFont(r, url) {
  r.addFont(url);
}

export function subsDestroy(r) {
  try {
    if (r.__yomimiUnfit) r.__yomimiUnfit();
    r.destroy();
  } catch (_) {}
}

export async function fetchJson(url) {
  const res = await fetch(url);
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

export function preloadImage(url) {
  const img = new Image();
  img.decoding = "async";
  img.src = url;
}

export function isMac() {
  return /Mac|iPhone|iPad/.test(navigator.platform || navigator.userAgent);
}

export function isTauri() {
  return typeof window.__TAURI_INTERNALS__ !== "undefined";
}

export async function webInvoke(cmd, args) {
  const res = await fetch(`/api/rpc/${cmd}`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    credentials: "same-origin",
    body: JSON.stringify(args ?? {}),
  });
  if (res.status === 401) {
    location.href = "/login";
    throw new Error("Signed out");
  }
  const text = await res.text();
  const value = text ? JSON.parse(text) : null;
  if (!res.ok) throw new Error(typeof value === "string" ? value : text);
  return value;
}

const webListeners = new Map();
let webSource = null;

function openEvents() {
  if (webSource) return;
  webSource = new EventSource("/api/events");
  webSource.onmessage = (e) => {
    let msg;
    try {
      msg = JSON.parse(e.data);
    } catch {
      return;
    }
    for (const cb of webListeners.get(msg.event) ?? []) cb({ payload: msg.payload });
  };
  webSource.onerror = () => {
    if (webSource.readyState === EventSource.CLOSED) {
      webSource = null;
      setTimeout(openEvents, 3000);
    }
  };
}

export function webListen(name, cb) {
  if (!webListeners.has(name)) webListeners.set(name, []);
  webListeners.get(name).push(cb);
  openEvents();
}

export function webUnlisten(name, cb) {
  const list = webListeners.get(name);
  if (!list) return;
  const i = list.indexOf(cb);
  if (i >= 0) list.splice(i, 1);
}

export async function webFullscreen(on) {
  try {
    if (on && !document.fullscreenElement) await document.documentElement.requestFullscreen();
    if (!on && document.fullscreenElement) await document.exitFullscreen();
  } catch {}
}

export function pipSupported() {
  return !!document.pictureInPictureEnabled;
}

export async function pipToggle(video) {
  if (document.pictureInPictureElement) await document.exitPictureInPicture();
  else await video.requestPictureInPicture();
}

export function videoFrame(video) {
  if (!video.videoWidth) return null;
  const c = document.createElement("canvas");
  c.width = video.videoWidth;
  c.height = video.videoHeight;
  c.getContext("2d").drawImage(video, 0, 0);
  return c.toDataURL("image/png");
}

export function downloadDataUrl(url, name) {
  const a = document.createElement("a");
  a.href = url;
  a.download = name;
  a.click();
}

export function gamepadButtons() {
  const pads = navigator.getGamepads ? navigator.getGamepads() : [];
  let mask = 0;
  for (const p of pads) {
    if (!p) continue;
    p.buttons.forEach((b, i) => {
      if (b.pressed && i < 30) mask |= 1 << i;
    });
    if (p.axes.length >= 2) {
      if (p.axes[0] < -0.6) mask |= 1 << 14;
      if (p.axes[0] > 0.6) mask |= 1 << 15;
      if (p.axes[1] < -0.6) mask |= 1 << 12;
      if (p.axes[1] > 0.6) mask |= 1 << 13;
    }
  }
  return mask;
}
