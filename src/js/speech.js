// Reads the open novel chapter aloud with the voices of the system or browser, sentence by sentence.

const HIGHLIGHT = "yomimi-speech";
const FALLBACK_CLASS = "novel-speaking";
const BLOCKS = "p,h1,h2,h3,h4,h5,h6,li,blockquote,td,th,pre,figcaption,dt,dd,div,section,article";
// Some voices stop in the middle of a long text.
const MAX_CHARS = 250;
const ABBREVIATION = /(^|[\s("“‘«])(Mr|Mrs|Ms|Dr|St|Prof|Jr|Sr|vs|Mme|Mlle|MM|\p{Lu})\.\s*$/u;

let cur = null;

const synth = () => (typeof SpeechSynthesisUtterance === "function" && window.speechSynthesis) || null;
const base = (lang) => (lang || "").toLowerCase().split(/[-_]/)[0];
const voiceKey = (lang) => `yomimi-voice-${base(lang) || "any"}`;

export function speechHasVoices() {
  return (synth()?.getVoices().length ?? 0) > 0;
}

/// Browsers load their voices late.
export async function speechWaitVoices() {
  for (let i = 0; synth() && !speechHasVoices() && i < 15; i++) await new Promise((r) => setTimeout(r, 100));
  return speechHasVoices();
}

function voicesFor(lang) {
  const all = synth()?.getVoices() ?? [];
  const same = all.filter((v) => base(v.lang) === base(lang));
  return same.length ? same : all;
}

function chosen(lang) {
  let id = null;
  try {
    id = localStorage.getItem(voiceKey(lang));
  } catch {}
  const list = voicesFor(lang);
  const picked = list.find((v) => v.voiceURI === id);
  if (picked) return picked;
  // Online voices send the text to a company, so they're only used when picked, or when there's nothing else.
  const local = list.filter((v) => v.localService);
  const pool = (local.length ? local : list).filter((v) => !base(lang) || base(v.lang) === base(lang));
  return pool.find((v) => v.default) ?? pool[0] ?? (base(lang) ? null : (local.find((v) => v.default) ?? local[0] ?? null));
}

export function speechVoices(lang) {
  const now = chosen(lang);
  return voicesFor(lang).map((v) => ({ id: v.voiceURI, name: v.name, online: !v.localService, chosen: v === now }));
}

function pieces(text, lang) {
  let ends = [];
  if (typeof Intl !== "undefined" && Intl.Segmenter) {
    let seg;
    try {
      seg = new Intl.Segmenter(lang || undefined, { granularity: "sentence" });
    } catch {
      seg = new Intl.Segmenter(undefined, { granularity: "sentence" });
    }
    for (const s of seg.segment(text)) ends.push(s.index + s.segment.length);
  } else {
    for (const m of text.matchAll(/[.!?…]+["'”’»)]*\s+|[。！？]+[」』）]*/g)) ends.push(m.index + m[0].length);
  }
  if (ends[ends.length - 1] !== text.length) ends.push(text.length);
  const out = [];
  let start = 0;
  for (const end of ends) {
    if (end < text.length && ABBREVIATION.test(text.slice(start, end))) continue;
    while (end - start > MAX_CHARS) {
      const part = text.slice(start, start + MAX_CHARS);
      const cut = Math.max(...[...",;:、，；："].map((c) => part.lastIndexOf(c)));
      const at = cut > MAX_CHARS / 3 ? cut : part.lastIndexOf(" ");
      const next = start + (at > 0 ? at + 1 : MAX_CHARS);
      out.push([start, next]);
      start = next;
    }
    out.push([start, end]);
    start = end;
  }
  return out;
}

function sentences(root, lang) {
  const blocks = [];
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_ELEMENT | NodeFilter.SHOW_TEXT, {
    // The reading above kanji would be said twice.
    acceptNode: (n) => (n.nodeType === 1 && n.matches("rt,rp,script,style") ? NodeFilter.FILTER_REJECT : NodeFilter.FILTER_ACCEPT),
  });
  let block = null;
  while (walker.nextNode()) {
    const n = walker.currentNode;
    if (n.nodeType === 1) {
      if (n.tagName === "BR" && block) block.text += " ";
      continue;
    }
    const el = n.parentElement.closest(BLOCKS);
    if (!block || block.el !== el) {
      block = { el, text: "", nodes: [] };
      blocks.push(block);
    }
    block.nodes.push({ node: n, at: block.text.length });
    block.text += n.data.replace(/\s/g, " ");
  }
  const items = [];
  for (const b of blocks) {
    for (let [start, end] of pieces(b.text, lang)) {
      while (start < end && b.text[start] === " ") start++;
      while (end > start && b.text[end - 1] === " ") end--;
      const text = b.text.slice(start, end);
      if (/[\p{L}\p{N}]/u.test(text)) items.push({ block: b, start, end, text });
    }
  }
  return items;
}

function rangeOf({ block, start, end }) {
  const range = document.createRange();
  const place = (offset, isEnd) => {
    const i = block.nodes.findLastIndex((n) => (isEnd ? n.at < offset : n.at <= offset));
    const { node, at } = block.nodes[Math.max(i, 0)];
    return [node, Math.min(offset - at, node.length)];
  };
  range.setStart(...place(start, false));
  range.setEnd(...place(end, true));
  return range;
}

function unmark() {
  globalThis.CSS?.highlights?.delete(HIGHLIGHT);
  document.querySelectorAll(`.${FALLBACK_CLASS}`).forEach((e) => e.classList.remove(FALLBACK_CLASS));
}

function onScreen(s, item) {
  const box = s.scroller.getBoundingClientRect();
  const r = rangeOf(item).getBoundingClientRect();
  return r.bottom > box.top && r.top < box.bottom;
}

function mark(s, follow) {
  unmark();
  const item = s.items[s.i];
  if (!item) return;
  const range = rangeOf(item);
  if (globalThis.CSS?.highlights && typeof Highlight === "function") CSS.highlights.set(HIGHLIGHT, new Highlight(range));
  else item.block.el?.classList.add(FALLBACK_CLASS);
  if (!follow) return;
  const box = s.scroller.getBoundingClientRect();
  const r = range.getBoundingClientRect();
  if (r.top < box.top + 70 || r.bottom > box.bottom - 100) {
    s.scroller.scrollBy({ top: r.top - box.top - box.height * 0.25, behavior: "smooth" });
  }
}

function speak(s, follow) {
  const token = ++s.token;
  const mine = () => cur === s && s.token === token && s.playing;
  synth().cancel();
  const item = s.items[s.i];
  if (!item) {
    unmark();
    setTimeout(() => mine() && s.cb("end"), 0);
    return;
  }
  mark(s, follow);
  const u = new SpeechSynthesisUtterance(item.text);
  const voice = chosen(s.lang);
  if (voice) u.voice = voice;
  u.lang = voice?.lang || s.lang || "";
  u.rate = s.rate;
  u.onend = () => {
    if (!mine()) return;
    // Someone who scrolled away to look at something else is left there.
    const watching = onScreen(s, item);
    s.i++;
    speak(s, watching);
  };
  u.onerror = (e) => {
    if (!mine()) return;
    s.playing = false;
    s.cb(e.error === "canceled" || e.error === "interrupted" ? "paused" : "error");
  };
  // Kept because browsers drop the events of an utterance nothing refers to.
  s.utterance = u;
  synth().speak(u);
}

/// Starts from the first sentence on screen. cb gets "end", "paused" or "error".
export function speechStart(scroller, lang, rate, cb) {
  speechStop();
  const root = scroller.querySelector(".novel-body");
  if (!root || !synth()) return;
  const items = sentences(root, lang);
  const top = scroller.getBoundingClientRect().top + 70;
  let i = items.findIndex((s) => rangeOf(s).getBoundingClientRect().bottom > top);
  if (i < 0) i = items.length;
  cur = { scroller, lang, rate, cb, items, i, token: 0, playing: true, utterance: null };
  window.addEventListener("pagehide", speechStop, { once: true });
  speak(cur, true);
}

export function speechStop() {
  if (!cur) return;
  cur = null;
  synth()?.cancel();
  unmark();
}

/// Browsers can't all pause a voice, so this stops it and the sentence is read again.
export function speechPause() {
  if (!cur) return;
  cur.playing = false;
  synth().cancel();
}

/// False when there's nothing to go on with.
export function speechResume() {
  if (!cur) return false;
  cur.playing = true;
  speak(cur, true);
  return true;
}

/// Moves by a paragraph.
export function speechSkip(forward) {
  const s = cur;
  if (!s) return;
  const first = (i) => s.items.findIndex((x) => x.block === s.items[i].block);
  if (forward) {
    const block = s.items[s.i]?.block;
    const next = s.items.findIndex((x, i) => i > s.i && x.block !== block);
    if (next < 0 && !s.playing) return;
    s.i = next < 0 ? s.items.length : next;
  } else if (s.items.length) {
    const here = Math.min(s.i, s.items.length - 1);
    const start = first(here);
    s.i = start < here || start === 0 ? start : first(start - 1);
  }
  if (s.playing) speak(s, true);
  else mark(s, true);
}

export function speechRate(rate) {
  if (!cur) return;
  cur.rate = rate;
  if (cur.playing) speak(cur, false);
}

export function speechVoice(lang, id) {
  try {
    localStorage.setItem(voiceKey(lang), id);
  } catch {}
  if (cur?.playing) speak(cur, false);
}
