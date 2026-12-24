#!/usr/bin/env python3
"""Local test server for demo-manga.lua, demo-novel.lua and demo-anime.lua: generated pages,
text and episodes, no real manga, novels or anime. Episodes are made with ffmpeg (the bundled
sidecar, $FFMPEG or ffmpeg on PATH) and their audio is silent.

    python3 scripts/demo-source/serve.py
"""
import json
import os
import shutil
import struct
import subprocess
import tempfile
import threading
import zlib
from functools import lru_cache
from pathlib import Path
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, urlparse

HOST, PORT = "127.0.0.1", 8765
BASE = f"http://{HOST}:{PORT}"

# Chapter 2 has a two-page spread (page 6); chapter 4 uses tall pages for long-strip mode.
CHAPTERS = {1: 10, 2: 10, 3: 10, 4: 8}
TINTS = {1: (99, 102, 241), 2: (236, 72, 153), 3: (34, 197, 94), 4: (245, 158, 11)}

FONT = {
    "0": ["01110", "10001", "10011", "10101", "11001", "10001", "01110"],
    "1": ["00100", "01100", "00100", "00100", "00100", "00100", "01110"],
    "2": ["01110", "10001", "00001", "00010", "00100", "01000", "11111"],
    "3": ["11110", "00001", "00001", "01110", "00001", "00001", "11110"],
    "4": ["00010", "00110", "01010", "10010", "11111", "00010", "00010"],
    "5": ["11111", "10000", "11110", "00001", "00001", "10001", "01110"],
    "6": ["00110", "01000", "10000", "11110", "10001", "10001", "01110"],
    "7": ["11111", "00001", "00010", "00100", "01000", "01000", "01000"],
    "8": ["01110", "10001", "10001", "01110", "10001", "10001", "01110"],
    "9": ["01110", "10001", "10001", "01111", "00001", "00010", "01100"],
    "-": ["00000", "00000", "00000", "11111", "00000", "00000", "00000"],
}


class Canvas:
    def __init__(self, w, h, color):
        self.w, self.h = w, h
        self.rows = [bytearray(bytes(color) * w) for _ in range(h)]

    def rect(self, x, y, w, h, color):
        x0, x1 = max(0, x), min(self.w, x + w)
        if x1 <= x0:
            return
        span = bytes(color) * (x1 - x0)
        for row in self.rows[max(0, y) : min(self.h, y + h)]:
            row[x0 * 3 : x1 * 3] = span

    def frame(self, x, y, w, h, t, color):
        self.rect(x, y, w, t, color)
        self.rect(x, y + h - t, w, t, color)
        self.rect(x, y, t, h, color)
        self.rect(x + w - t, y, t, h, color)

    def text(self, s, cx, cy, scale, color):
        width = len(s) * 6 * scale - scale
        x = cx - width // 2
        y = cy - 7 * scale // 2
        for ch in s:
            for r, line in enumerate(FONT[ch]):
                for c, bit in enumerate(line):
                    if bit == "1":
                        self.rect(x + c * scale, y + r * scale, scale, scale, color)
            x += 6 * scale

    def png(self):
        raw = b"".join(b"\x00" + bytes(r) for r in self.rows)

        def chunk(kind, data):
            return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

        return (
            b"\x89PNG\r\n\x1a\n"
            + chunk(b"IHDR", struct.pack(">IIBBBBB", self.w, self.h, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw, 6))
            + chunk(b"IEND", b"")
        )


def page_size(ch, p):
    if ch == 2 and p == 6:
        return 1800, 1350
    if ch == 4:
        return 900, 2400
    return 900, 1350


@lru_cache(maxsize=64)
def page(ch, p):
    w, h = page_size(ch, p)
    tint = TINTS[ch]
    ink = (24, 24, 32)
    paper = tuple(255 - (255 - v) // 10 for v in tint)
    c = Canvas(w, h, paper)
    m, gap = 40, 24
    rows = 4 if h > 2000 else 3
    ph = (h - 2 * m - (rows - 1) * gap) // rows
    for i in range(rows):
        y = m + i * (ph + gap)
        if i == 1 and w < 1000:
            half = (w - 2 * m - gap) // 2
            c.frame(m, y, half, ph, 6, ink)
            c.frame(m + half + gap, y, half, ph, 6, ink)
        else:
            c.frame(m, y, w - 2 * m, ph, 6, ink)
    c.text(f"{ch}-{p}", w // 2, m + ph // 2, 22, tint)
    c.text(f"{p}", w // 2, h - m - ph // 2, 10, ink)
    return c.png()


NOVEL_CHAPTERS = 5


def novel(ch):
    body = "".join(
        f"<p>This is paragraph {p} of chapter {ch}. It has a second sentence, so reading aloud has something to follow.</p>"
        for p in range(1, 41)
    )
    image = f'<img src="/img/1/{ch}.png" alt="Test image">'
    return {"html": f"<h1>Test chapter {ch}</h1>{image}{body}", "url": f"{BASE}/novel/{ch}"}


EPISODE_SECONDS = 120
VIDEO_DIR = Path(tempfile.gettempdir()) / "yomimi-demo"
_jobs: dict[int, threading.Thread] = {}
_jobs_lock = threading.Lock()


def find_ffmpeg():
    if os.environ.get("FFMPEG"):
        return os.environ["FFMPEG"]
    bundled = sorted((Path(__file__).resolve().parents[2] / "src-tauri" / "binaries").glob("ffmpeg-*"))
    return str(bundled[0]) if bundled else shutil.which("ffmpeg")


def ass(lines, style):
    head = (
        "[Script Info]\nScriptType: v4.00+\nPlayResX: 1280\nPlayResY: 720\n\n"
        "[V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, OutlineColour, BackColour, Bold, "
        "Outline, Shadow, Alignment, MarginL, MarginR, MarginV\n"
        f"Style: Default,Arial,{style},&H00FFFFFF,&H00301818,&H80000000,0,3,1,2,40,40,50\n\n"
        "[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n"
    )
    t = lambda s: f"0:{s // 60:02d}:{s % 60:02d}.00"
    return head + "".join(f"Dialogue: 0,{t(a)},{t(b)},Default,,0,0,0,,{text}\n" for a, b, text in lines)


def make_episode(n):
    out = VIDEO_DIR / f"{n}.mkv"
    if out.exists():
        return
    ffmpeg = find_ffmpeg()
    if not ffmpeg:
        raise RuntimeError("ffmpeg not found; run scripts/fetch-ffmpeg.sh or set FFMPEG")
    VIDEO_DIR.mkdir(exist_ok=True)
    eng = VIDEO_DIR / f"{n}.en.ass"
    sign = VIDEO_DIR / f"{n}.signs.ass"
    eng.write_text(ass([(s, s + 8, f"Episode {n}, line {s // 10 + 1}. Subtitles are working.") for s in range(2, EPISODE_SECONDS, 10)], 46))
    sign.write_text(ass([(0, EPISODE_SECONDS, f"{{\\an8\\fs64\\c&HF1B663&}}Demo episode {n}")], 64))
    hue = (n * 47) % 360
    video = (
        f"gradients=s=1280x720:r=24:d={EPISODE_SECONDS}:speed=0.02:c0=0x1e1b4b:c1=0x4f46e5:c2=0x0f172a:c3=0x6366f1,"
        f"hue=h={hue}"
    )
    clock = "drawtext=text='%{pts\\:hms}':x=(w-tw)/2:y=h-th-120:fontsize=40:fontcolor=white@0.85"
    tmp = out.with_suffix(".part.mkv")
    inputs = [
        ffmpeg, "-hide_banner", "-loglevel", "error", "-y",
        "-f", "lavfi", "-i", video,
        "-f", "lavfi", "-t", str(EPISODE_SECONDS), "-i", "anullsrc=r=48000:cl=stereo",
        "-i", str(eng), "-i", str(sign),
    ]
    outputs = [
        "-map", "0:v", "-map", "1:a", "-map", "1:a", "-map", "2:s", "-map", "3:s",
        "-c:v", "libx264", "-preset", "veryfast", "-crf", "26", "-g", "48", "-pix_fmt", "yuv420p",
        "-c:a", "aac", "-b:a", "64k", "-c:s", "ass",
        "-metadata:s:a:0", "language=jpn", "-metadata:s:a:0", "title=Japanese (silent)",
        "-metadata:s:a:1", "language=eng", "-metadata:s:a:1", "title=English (silent)",
        "-metadata:s:s:0", "language=eng", "-metadata:s:s:0", "title=English",
        "-metadata:s:s:1", "language=eng", "-metadata:s:s:1", "title=Signs",
        "-disposition:s:0", "default", str(tmp),
    ]
    try:
        subprocess.run(inputs + ["-vf", clock] + outputs, check=True)
    except subprocess.CalledProcessError:
        subprocess.run(inputs + outputs, check=True)
    tmp.rename(out)


def episode_job(n):
    with _jobs_lock:
        job = _jobs.get(n)
        if job is None:
            job = threading.Thread(target=make_episode, args=(n,), daemon=True)
            _jobs[n] = job
            job.start()
    return job


class Handler(BaseHTTPRequestHandler):
    def send(self, body, kind):
        self.send_response(200)
        self.send_header("Content-Type", kind)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def video(self, n):
        episode_job(n).join()
        path = VIDEO_DIR / f"{n}.mkv"
        if not path.exists():
            with _jobs_lock:
                _jobs.pop(n, None)
            return self.send_error(500, "episode generation failed")
        size = path.stat().st_size
        start, end = 0, size - 1
        ranged = self.headers.get("Range", "").startswith("bytes=")
        if ranged:
            a, _, b = self.headers["Range"][6:].partition("-")
            start = int(a) if a else max(0, size - int(b))
            end = min(int(b), size - 1) if a and b else end
            if start >= size:
                self.send_response(416)
                self.send_header("Content-Range", f"bytes */{size}")
                return self.end_headers()
        self.send_response(206 if ranged else 200)
        self.send_header("Content-Type", "video/x-matroska")
        self.send_header("Accept-Ranges", "bytes")
        self.send_header("Content-Length", str(end - start + 1))
        if ranged:
            self.send_header("Content-Range", f"bytes {start}-{end}/{size}")
        self.end_headers()
        with path.open("rb") as f:
            f.seek(start)
            left = end - start + 1
            while left > 0:
                chunk = f.read(min(1 << 16, left))
                if not chunk:
                    break
                try:
                    self.wfile.write(chunk)
                except (BrokenPipeError, ConnectionResetError):
                    return
                left -= len(chunk)

    def json(self, value):
        self.send(json.dumps(value).encode(), "application/json")

    def do_GET(self):
        u = urlparse(self.path)
        parts = [p for p in u.path.split("/") if p]
        try:
            if parts == ["search"]:
                q = parse_qs(u.query).get("q", [""])[0]
                return self.json([{"id": "demo", "title": f"Demo pages for {q}", "cover": f"{BASE}/img/1/1.png"}])
            if parts == ["chapters"]:
                return self.json([{"id": str(n), "number": n, "title": f"Test chapter {n}"} for n in CHAPTERS])
            if parts == ["novel"]:
                return self.json([{"id": str(n), "number": n, "title": f"Test chapter {n}", "language": "en"} for n in range(1, NOVEL_CHAPTERS + 1)])
            if len(parts) == 2 and parts[0] == "novel" and 1 <= int(parts[1]) <= NOVEL_CHAPTERS:
                return self.json(novel(int(parts[1])))
            if len(parts) == 2 and parts[0] == "pages":
                ch = int(parts[1])
                return self.json([f"{BASE}/img/{ch}/{p}.png" for p in range(1, CHAPTERS[ch] + 1)])
            if parts == ["episode"]:
                n = max(1, int(float(parse_qs(u.query).get("n", ["1"])[0])))
                episode_job(n)
                return self.json([{
                    "title": f"Demo episode {n} · 720p · 2 audio · 2 subtitle tracks",
                    "url": f"{BASE}/video/{n}.mkv",
                    "kind": "direct",
                    "resolution": "720",
                }])
            if len(parts) == 2 and parts[0] == "video":
                return self.video(int(parts[1].removesuffix(".mkv")))
            if len(parts) == 3 and parts[0] == "img":
                ch, p = int(parts[1]), int(parts[2].removesuffix(".png"))
                if ch in CHAPTERS and 1 <= p <= CHAPTERS[ch]:
                    return self.send(page(ch, p), "image/png")
        except (ValueError, KeyError):
            pass
        self.send_error(404)

    def log_message(self, *_):
        pass


if __name__ == "__main__":
    print(f"Demo sources on {BASE} (Ctrl+C to stop)")
    ThreadingHTTPServer((HOST, PORT), Handler).serve_forever()
