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
