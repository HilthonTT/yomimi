// Runs Anime4K's shaders on the video with WebGL. The files in public/anime4k are the originals,
// written for mpv: each is a list of passes, with "//!" lines saying what a pass reads and writes.

// A frame has to be ready within this many milliseconds, or the upscaling isn't worth starting.
const FRAME_BUDGET = 150;
// While playing, how often the pace is looked at, and how few frames are needed to judge it.
const PACE_WINDOW = 3000;
const PACE_FRAMES = 24;

const TOO_SLOW = "too slow";

const linux = /Linux/.test(navigator.userAgent) && !/Android/.test(navigator.userAgent);

const VERTEX = `#version 300 es
out vec2 v;
void main() {
  v = vec2((gl_VertexID << 1) & 2, gl_VertexID & 2);
  gl_Position = vec4(v * 2.0 - 1.0, 0.0, 1.0);
}`;

// Textures hold the picture with its top row first, and the screen wants it last.
const PRESENT = `#version 300 es
precision highp float;
in vec2 v;
out vec4 color;
uniform sampler2D picture;
void main() { color = vec4(texture(picture, vec2(v.x, 1.0 - v.y)).rgb, 1.0); }`;

function parse(text) {
  const passes = [];
  let pass = null;
  for (const line of text.split(/\r?\n/)) {
    const m = /^\/\/!(\S+)\s*(.*)$/.exec(line);
    if (!m) {
      if (pass) pass.body.push(line);
      continue;
    }
    if (!pass || pass.body.length) {
      pass = { binds: [], body: [] };
      passes.push(pass);
    }
    if (m[1] === "BIND") pass.binds.push(m[2]);
    else pass[m[1].toLowerCase()] = m[2];
  }
  return passes;
}

// Sizes and conditions are in reverse Polish notation: "MAIN.w 2 *".
function evaluate(expression, sizes) {
  const stack = [];
  for (const token of expression.trim().split(/\s+/)) {
    const size = /^(\w+)\.([wh])$/.exec(token);
    if (size) {
      stack.push(sizes(size[1])[size[2]]);
    } else if (/^[\d.]+$/.test(token)) {
      stack.push(Number(token));
    } else {
      const b = stack.pop();
      const a = stack.pop();
      if (token === "*") stack.push(a * b);
      else if (token === "/") stack.push(a / b);
      else if (token === "+") stack.push(a + b);
      else if (token === "-") stack.push(a - b);
      else if (token === ">") stack.push(a > b ? 1 : 0);
      else if (token === "<") stack.push(a < b ? 1 : 0);
      else throw new Error(`unknown shader expression: ${expression}`);
    }
  }
  return stack[0];
}

function fragment(pass) {
  let head = "#version 300 es\nprecision highp float;\nprecision highp int;\nin vec2 v;\nout vec4 color_;\n";
  for (const name of pass.binds) {
    head += `uniform sampler2D ${name}_raw;\nuniform vec2 ${name}_size;\n`;
    head += `#define ${name}_pos v\n#define ${name}_pt (1.0 / ${name}_size)\n`;
    head += `#define ${name}_tex(p) texture(${name}_raw, p)\n#define ${name}_texOff(o) ${name}_tex(v + ${name}_pt * (o))\n`;
    // The hooked texture can be read by its own name too.
    if (name === "HOOKED" && !pass.binds.includes("MAIN")) {
      head += "#define MAIN_pos v\n#define MAIN_pt HOOKED_pt\n#define MAIN_size HOOKED_size\n#define MAIN_tex HOOKED_tex\n#define MAIN_texOff HOOKED_texOff\n";
    }
  }
  return `${head}${pass.body.join("\n")}\nvoid main() { color_ = hook(); }`;
}

// Decides which passes run for these sizes, and which texture each one reads and writes.
// Textures are used again once nothing needs them any more.
function plan(passes, source, output) {
  const named = { MAIN: { id: 0, ...source } };
  const steps = [];
  let ids = 1;
  for (const pass of passes) {
    const sizes = (name) => (name === "OUTPUT" ? output : named[name === "HOOKED" ? "MAIN" : name]);
    if (pass.when && !evaluate(pass.when, sizes)) continue;
    const w = pass.width ? evaluate(pass.width, sizes) : named.MAIN.w;
    const h = pass.height ? evaluate(pass.height, sizes) : named.MAIN.h;
    const target = { id: ids++, w, h };
    steps.push({ pass, reads: pass.binds.map(sizes), target });
    named[pass.save ?? "MAIN"] = target;
  }
  const lastUse = new Map([[named.MAIN.id, Infinity]]);
  steps.forEach((s, i) => {
    for (const t of [s.target, ...s.reads]) lastUse.set(t.id, Math.max(lastUse.get(t.id) ?? 0, i));
  });
  const slots = [];
  const slotOf = new Map();
  steps.forEach((s, i) => {
    let slot = slots.find((x) => x.free && x.w === s.target.w && x.h === s.target.h);
    if (!slot) {
      slot = { w: s.target.w, h: s.target.h };
      slots.push(slot);
    }
    slot.free = false;
    slotOf.set(s.target.id, slot);
    for (const [id, last] of lastUse) if (last === i && slotOf.has(id)) slotOf.get(id).free = true;
  });
  return { steps, slots, slotOf, result: named.MAIN.id };
}

class Upscaler {
  constructor(video, onLost, onSlow) {
    this.video = video;
    this.onSlow = onSlow;
    this.canvas = document.createElement("canvas");
    // Before the video in the page but drawn over it, and under the subtitles that come after it.
    this.canvas.style.cssText = "position:absolute;inset:0;width:100%;height:100%;object-fit:contain;pointer-events:none;visibility:hidden";
    const gl = this.canvas.getContext("webgl2", { alpha: false, antialias: false, depth: false, powerPreference: "high-performance" });
    if (!gl) throw new Error("WebGL 2 is unavailable");
    this.gl = gl;
    if (!gl.getExtension("EXT_color_buffer_float") && !gl.getExtension("EXT_color_buffer_half_float")) {
      this.stop();
      throw new Error("the graphics card can't draw to 16-bit textures");
    }
    this.canvas.addEventListener("webglcontextlost", () => {
      if (this.stopped) return;
      this.stop();
      onLost();
    });
  }

  program(source) {
    const gl = this.gl;
    const p = gl.createProgram();
    for (const [type, text] of [[gl.VERTEX_SHADER, VERTEX], [gl.FRAGMENT_SHADER, source]]) {
      const s = gl.createShader(type);
      gl.shaderSource(s, text);
      gl.compileShader(s);
      gl.attachShader(p, s);
    }
    gl.linkProgram(p);
    return p;
  }

  async load(files) {
    const gl = this.gl;
    const texts = await Promise.all(files.map(async (f) => {
      const res = await fetch(`/anime4k/${f}.glsl`);
      if (!res.ok) throw new Error(`couldn't load ${f}`);
      return res.text();
    }));
    const all = texts.flatMap(parse);
    // PREKERNEL is the point after every MAIN pass, just before the picture is fitted to the screen.
    this.passes = [...all.filter((p) => p.hook === "MAIN"), ...all.filter((p) => p.hook !== "MAIN")];
    for (const p of this.passes) p.program = this.program(fragment(p));
    this.present = this.program(PRESENT);
    const parallel = gl.getExtension("KHR_parallel_shader_compile");
    for (const p of [...this.passes.map((p) => p.program), this.present]) {
      while (parallel && !this.stopped && !gl.isContextLost() && !gl.getProgramParameter(p, parallel.COMPLETION_STATUS_KHR)) {
        await new Promise((r) => setTimeout(r, 30));
      }
      if (this.stopped) return;
      if (!gl.getProgramParameter(p, gl.LINK_STATUS)) {
        const log = gl.getAttachedShaders(p).map((s) => gl.getShaderInfoLog(s)).join(" ");
        throw new Error(`a shader didn't compile: ${log || gl.getProgramInfoLog(p)}`);
      }
    }
    for (const p of this.passes) {
      gl.useProgram(p.program);
      p.binds.forEach((name, i) => gl.uniform1i(gl.getUniformLocation(p.program, `${name}_raw`), i));
      p.sizes = p.binds.map((name) => gl.getUniformLocation(p.program, `${name}_size`));
    }
    this.source = this.texture();
  }

  texture() {
    const gl = this.gl;
    const t = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, t);
    for (const [k, v] of [
      [gl.TEXTURE_MIN_FILTER, gl.LINEAR],
      [gl.TEXTURE_MAG_FILTER, gl.LINEAR],
      [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE],
      [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE],
    ]) gl.texParameteri(gl.TEXTURE_2D, k, v);
    return t;
  }

  freeSlots() {
    for (const s of this.plan?.slots ?? []) {
      this.gl.deleteTexture(s.texture);
      this.gl.deleteFramebuffer(s.buffer);
    }
    this.plan = null;
  }

  fit() {
    const { video, canvas, gl } = this;
    const [w, h] = [video.videoWidth, video.videoHeight];
    const ratio = window.devicePixelRatio || 1;
    const scale = Math.min((video.clientWidth * ratio) / w, (video.clientHeight * ratio) / h);
    const out = { w: Math.max(1, Math.round(w * scale)), h: Math.max(1, Math.round(h * scale)) };
    const key = [w, h, out.w, out.h].join();
    if (this.plan && this.key === key) return;
    this.freeSlots();
    this.key = key;
    canvas.width = out.w;
    canvas.height = out.h;
    this.plan = plan(this.passes, { w, h }, out);
    for (const s of this.plan.slots) {
      s.texture = this.texture();
      gl.texStorage2D(gl.TEXTURE_2D, 1, gl.RGBA16F, s.w, s.h);
      s.buffer = gl.createFramebuffer();
      gl.bindFramebuffer(gl.FRAMEBUFFER, s.buffer);
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, s.texture, 0);
    }
  }

  // Whether there's a picture to work on. Loads it and fits the textures to it when there is.
  ready() {
    const { video, gl } = this;
    if (this.stopped || video.readyState < 2 || !video.videoWidth || !video.clientWidth) return false;
    this.fit();
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, this.source);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, gl.RGBA, gl.UNSIGNED_BYTE, video);
    return true;
  }

  textureOf(id) {
    return this.plan.slotOf.get(id)?.texture ?? this.source;
  }

  step({ pass, reads, target }, w = target.w, h = target.h) {
    const gl = this.gl;
    gl.useProgram(pass.program);
    reads.forEach((t, i) => {
      gl.activeTexture(gl.TEXTURE0 + i);
      gl.bindTexture(gl.TEXTURE_2D, this.textureOf(t.id));
      gl.uniform2f(pass.sizes[i], t.w, t.h);
    });
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.plan.slotOf.get(target.id).buffer);
    gl.viewport(0, 0, w, h);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  }

  // Makes one frame a pass at a time and gives up as soon as it has taken too long. Without a
  // fast graphics card, a whole frame can take seconds, and nothing else in the app runs meanwhile.
  async measure() {
    const gl = this.gl;
    if (!this.ready()) return;
    const pixel = new Float32Array(4);
    // Reading a pixel back waits until the drawing is done.
    const finish = () => gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.FLOAT, pixel);
    let spent = 0;
    for (const s of this.plan.steps) {
      // Drivers finish compiling a shader when it's first used, which isn't part of a frame's cost.
      this.step(s, 1, 1);
      finish();
      await new Promise((r) => setTimeout(r, 0));
      if (this.stopped) return;
      const start = performance.now();
      this.step(s);
      finish();
      spent += performance.now() - start;
      if (spent > FRAME_BUDGET) throw new Error(TOO_SLOW);
    }
  }

  draw() {
    const { canvas, gl } = this;
    if (!this.ready()) return;
    for (const s of this.plan.steps) this.step(s);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.viewport(0, 0, canvas.width, canvas.height);
    gl.useProgram(this.present);
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, this.textureOf(this.plan.result));
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    canvas.style.visibility = "visible";
    this.fence = gl.fenceSync(gl.SYNC_GPU_COMMANDS_COMPLETE, 0);
    gl.flush();
  }

  busy() {
    const gl = this.gl;
    if (!this.fence) return false;
    if (gl.getSyncParameter(this.fence, gl.SYNC_STATUS) !== gl.SIGNALED && !gl.isContextLost()) return true;
    gl.deleteSync(this.fence);
    this.fence = null;
    return false;
  }

  // Draws the current picture once the graphics card is done with the last one. Pictures that
  // come meanwhile are skipped, so work never piles up.
  update() {
    if (this.stopped) return;
    if (!this.busy()) {
      this.drawn += 1;
      this.draw();
    } else if (!this.retry) {
      this.retry = setTimeout(() => {
        this.retry = null;
        this.update();
      }, 5);
    }
  }

  // A new picture is on screen.
  frameShown() {
    const now = performance.now();
    this.shown += 1;
    this.update();
    if (this.stopped || now - this.since < PACE_WINDOW) return;
    const slow = this.shown >= PACE_FRAMES && this.drawn < this.shown / 2;
    [this.since, this.shown, this.drawn] = [now, 0, 0];
    if (!slow) return;
    this.stop();
    this.onSlow();
  }

  run() {
    const { video, canvas } = this;
    video.parentNode.insertBefore(canvas, video);
    [this.since, this.shown, this.drawn] = [performance.now(), 0, 0];
    this.resize = new ResizeObserver(() => this.update());
    this.resize.observe(video);
    // WebKitGTK's requestVideoFrameCallback never fires.
    if (!linux && video.requestVideoFrameCallback) {
      const next = () => {
        this.frameShown();
        if (!this.stopped) this.frame = video.requestVideoFrameCallback(next);
      };
      this.frame = video.requestVideoFrameCallback(next);
      this.cancel = () => video.cancelVideoFrameCallback(this.frame);
    } else {
      let shown = "";
      const next = () => {
        const now = `${video.currentTime} ${video.currentSrc} ${video.readyState >= 2}`;
        if (now !== shown) {
          shown = now;
          this.frameShown();
        }
        if (!this.stopped) this.frame = requestAnimationFrame(next);
      };
      this.frame = requestAnimationFrame(next);
      this.cancel = () => cancelAnimationFrame(this.frame);
    }
  }

  stop() {
    this.stopped = true;
    clearTimeout(this.retry);
    this.cancel?.();
    this.resize?.disconnect();
    this.canvas.remove();
    this.gl.getExtension("WEBGL_lose_context")?.loseContext();
  }
}

export async function upscaleStart(video, files, onLost, onSlow) {
  const u = new Upscaler(video, onLost, onSlow);
  try {
    await u.load(files);
    // Try a frame now, so a card that can't do it is noticed here.
    await u.measure();
    if (!u.stopped) u.draw();
  } catch (e) {
    u.stop();
    throw e;
  }
  u.run();
  return u;
}

export function upscaleTooSlow(error) {
  return error?.message === TOO_SLOW;
}

export function upscaleStop(u) {
  u.stop();
}
