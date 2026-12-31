"""Generates yomimi's sticker-style logo SVGs (bubble letters, gloss, extruded edge)."""
import math, sys

OUT = sys.argv[1] if len(sys.argv) > 1 else "assets/brand"
FILL_TOP, FILL_BOTTOM, LINE, DEPTH, GLOSS = "#b9c7ff", "#7388fb", "#3352cf", "#1c2a7c", "#ffffff"
STICKER, SHADOW = "#ffffff", "#10163c"
FILL = "url(#fill)"

def fill_defs(y1, y2):
    """The letters' gradient. In user space, because a straight stroke has no box of its own."""
    return (f'<defs><linearGradient id="fill" gradientUnits="userSpaceOnUse" x1="0" y1="{y1}" x2="0" y2="{y2}">'
            f'<stop offset="0" stop-color="{FILL_TOP}"/><stop offset="1" stop-color="{FILL_BOTTOM}"/></linearGradient></defs>')

def layers(paths, w, extra="", sticker=True, depth=12, pad=None):
    """Stroke-based bubble shapes: sticker shadow, sticker, extrusion, outline, fill."""
    pad = pad if pad is not None else w * 0.9
    d = " ".join(paths)
    common = 'fill="none" stroke-linecap="round" stroke-linejoin="round"'
    out = []
    if sticker:
        out.append(f'<path d="{d}" {common} stroke="{SHADOW}" stroke-width="{w + pad + 7}" transform="translate(0 9)"/>')
        out.append(f'<path d="{d}" {common} stroke="{STICKER}" stroke-width="{w + pad}"/>')
    out.append(f'<path d="{d}" {common} stroke="{DEPTH}" stroke-width="{w + 14}" transform="translate(0 {depth})"/>')
    out.append(f'<path d="{d}" {common} stroke="{LINE}" stroke-width="{w + 14}"/>')
    out.append(f'<path d="{d}" {common} stroke="{FILL}" stroke-width="{w}"/>')
    out.append(extra)
    return "\n".join(out)

def gloss(segs, w=8):
    return "\n".join(
        f'<path d="{s}" fill="none" stroke="{GLOSS}" stroke-width="{w}" stroke-linecap="round" opacity="0.95"/>' for s in segs)

def scallop(cx, cy, r, bumps=14, amp=None, n=280):
    amp = amp if amp is not None else r * 0.05
    pts = []
    for i in range(n):
        t = 2 * math.pi * i / n
        rr = r + amp * math.cos(bumps * t)
        pts.append(f"{cx + rr * math.cos(t):.1f},{cy + rr * math.sin(t):.1f}")
    return "M" + " L".join(pts) + " Z"

def star(cx, cy, r, inner=0.5, rot=-90):
    pts = []
    for i in range(10):
        rr = r if i % 2 == 0 else r * inner
        t = math.radians(rot + 36 * i)
        pts.append(f"{cx + rr * math.cos(t):.1f},{cy + rr * math.sin(t):.1f}")
    return "M" + " L".join(pts) + " Z"

def badge(cx, cy, r, sticker=True):
    """Scalloped play-button badge: the kawaii accent next to the letter."""
    ring = scallop(cx, cy, r, bumps=12, amp=r * 0.06)
    t = r * 0.46
    x = cx + t * 0.14
    tri = " ".join(f"{x + t * math.cos(math.radians(a)):.1f},{cy + t * math.sin(math.radians(a)):.1f}" for a in (0, 120, 240))
    line = r * 0.09
    s = []
    if sticker:
        back = scallop(cx, cy, r + 22, amp=0)
        s.append(f'<path d="{back}" fill="{SHADOW}" stroke="{SHADOW}" stroke-width="6" transform="translate(0 7)"/>')
        s.append(f'<path d="{back}" fill="{STICKER}"/>')
    s += [
        f'<path d="{ring}" fill="{DEPTH}" stroke="{DEPTH}" stroke-width="{line:.1f}" stroke-linejoin="round" transform="translate(0 {r * 0.11:.1f})"/>',
        f'<path d="{ring}" fill="{LINE}" stroke="{DEPTH}" stroke-width="{line:.1f}" stroke-linejoin="round"/>',
        f'<polygon points="{tri}" fill="#ffffff" stroke="#ffffff" stroke-width="{r * 0.18:.1f}" stroke-linejoin="round"/>',
        f'<path d="M{cx - r * 0.66:.1f} {cy - r * 0.26:.1f} A{r * 0.71:.1f} {r * 0.71:.1f} 0 0 1 {cx - r * 0.2:.1f} {cy - r * 0.68:.1f}" fill="none" stroke="#ffffff" stroke-width="{r * 0.1:.1f}" stroke-linecap="round" opacity="0.75"/>',
    ]
    return "\n".join(s)

def star_sticker(cx, cy, r):
    p = star(cx, cy, r)
    return "\n".join([
        f'<path d="{p}" fill="{SHADOW}" stroke="{SHADOW}" stroke-width="35" stroke-linejoin="round" transform="translate(0 6)"/>',
        f'<path d="{p}" fill="{STICKER}" stroke="{STICKER}" stroke-width="30" stroke-linejoin="round"/>',
        f'<path d="{p}" fill="{DEPTH}" stroke="{DEPTH}" stroke-width="8" stroke-linejoin="round" transform="translate(0 5)"/>',
        f'<path d="{p}" fill="{FILL}" stroke="{LINE}" stroke-width="8" stroke-linejoin="round"/>',
    ])

def svg(w, h, body, fill=(0, 0)):
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}">\n{fill_defs(*fill)}\n{body}\n</svg>\n'

# ---- mark: bubble "y" + play badge ----------------------------------------------
Y = ["M120 150 L215 300", "M330 140 L235 385 Q210 448 140 440"]
mark_body = f'''<g transform="translate(3 -14) scale(0.87) translate(28 45)">
<g transform="rotate(-8 256 256)">
{layers(Y, 88)}
{gloss(["M101 150 l28 44", "M139 210 l1 1.6", "M310 146 l-17 44", "M286 208 l-0.6 1.6"], 11)}
</g>
{badge(410, 402, 86)}
</g>
'''
open(f"{OUT}/mark.svg", "w").write(svg(512, 512, mark_body, (90, 490)))

# Mark without the sticker edge, for small sizes (favicon, tray).
mark_flat = f'''<g transform="translate(10 -8) scale(0.88) translate(20 40)">
<g transform="rotate(-8 256 256)">
{layers(Y, 96, sticker=False)}
{gloss(["M100 150 l28 44", "M308 146 l-17 44"], 13)}
</g>
{badge(408, 400, 98, sticker=False)}
</g>
'''
open(f"{OUT}/mark-flat.svg", "w").write(svg(512, 512, mark_flat, (90, 490)))

# ---- wordmark: "yomimi" + よみみ ---------------------------------------------------
def letter_y(x, y, s=1.0):
    return [f"M{x} {y} l{40*s:.0f} {62*s:.0f}", f"M{x+88*s:.0f} {y} l{-42*s:.0f} {105*s:.0f} q{-10*s:.0f} {26*s:.0f} {-40*s:.0f} {22*s:.0f}"]

def letter_o(cx, cy, r=40):
    return [f"M{cx - r} {cy} a{r} {r} 0 1 0 {2*r} 0 a{r} {r} 0 1 0 {-2*r} 0"]

def letter_m(x, y, h=88, u=54):
    return [f"M{x} {y + h} L{x} {y + 20} q0 -20 {u/2:.0f} -20 q{u/2:.0f} 0 {u/2:.0f} 20 L{x + u} {y + h}",
            f"M{x + u} {y + 20} q0 -20 {u/2:.0f} -20 q{u/2:.0f} 0 {u/2:.0f} 20 L{x + 2*u} {y + h}"]

def letter_i(x, y, h=86):
    return [f"M{x} {y + 12} L{x} {y + h}", f"M{x} {y - 34} L{x} {y - 33}"]

LW, LH = 940, 380
W = 36
# Paths, the point each letter turns around, its tilt and how far it hops.
letters = [
    (letter_y(86, 120, 1.06), (130, 170), -3, 0),
    (letter_o(274, 164, 43), (274, 164), 0, -4),
    (letter_m(372, 118), (426, 162), -3, 3),
    (letter_i(536, 118), (536, 150), 5, -4),
    (letter_m(594, 118), (648, 162), 3, 3),
    (letter_i(760, 118), (760, 150), -6, -5),
]
def place(rot, center, dy):
    return f'transform="translate(0 {dy}) rotate({rot} {center[0]} {center[1]})"'
def backs(color, shift, extra=0):
    """Every letter's sticker back, drawn before all letters so none covers its neighbour."""
    return "".join(f'<g {place(rot, c, dy)}><path d="{" ".join(p)}" fill="none" stroke="{color}" stroke-width="{W + 54 + extra}" '
                   f'stroke-linecap="round" stroke-linejoin="round" transform="translate({shift})"/></g>' for p, c, rot, dy in letters)
sticker_bg, sticker_fg = backs(SHADOW, "0 8", 6), backs(STICKER, "0 0")
SHINE = [["M80 116 l14 22", "M172 115 l-7 18"], ["M244 146 q7 -15 22 -20"], ["M366 146 q1 -16 10 -22"],
         ["M530 128 l0 22"], ["M588 146 q1 -16 10 -22"], ["M754 128 l0 22"]]
plain = [f'<g {place(rot, c, dy)}>{layers(p, W, sticker=False, depth=10)}{gloss(g, 7)}</g>'
         for (p, c, rot, dy), g in zip(letters, SHINE)]
KANA = "M22.1-13.9Q14.4-13.9 14.4-8.9Q14.4-6 16.3-4.7Q18.2-3.3 22.1-3.3Q25.2-3.3 26.4-4.9Q27.7-6.6 27.7-10.5L27.7-12.8Q27.7-13.3 27.2-13.5Q24.9-13.9 22.1-13.9M22.1 3.7Q14.3 3.7 10.4 0.3Q6.4-3.2 6.4-8.9Q6.4-14.6 10.4-17.9Q14.5-21.1 22.1-21.1Q24.7-21.1 27.2-20.7Q27.3-20.6 27.5-20.8Q27.7-21 27.7-21.1L27.7-45.9Q27.7-47.3 28.7-48.4Q29.8-49.4 31.2-49.4L32.4-49.4Q33.9-49.4 34.9-48.4Q36-47.3 36-45.9L36-40Q36-39.5 36.5-39.5L51.3-39.5Q52.7-39.5 53.7-38.4Q54.7-37.4 54.7-36Q54.7-34.5 53.7-33.5Q52.7-32.4 51.3-32.4L36.5-32.4Q36-32.4 36-31.9L36-18.6Q36-18 36.4-17.9Q43.3-14.6 52.9-7.3Q54.1-6.4 54.3-5Q54.4-3.5 53.4-2.4L53-1.9Q52.1-0.7 50.7-0.6Q49.2-0.4 48-1.3Q40.9-6.9 36.4-9.5Q36.3-9.7 36.1-9.6Q35.9-9.5 35.9-9.3Q35.6-2.7 32.2 0.5Q28.8 3.7 22.1 3.7M84.8-20.8Q79.4-20 76.6-18Q73.8-16 73.8-13.3Q73.8-10.8 75.7-8.3Q77.6-5.8 79.4-5.8Q82.8-5.8 85.3-20.4Q85.3-20.6 85.1-20.7Q84.9-20.9 84.8-20.8M79.8 2.3Q74.6 2.3 70.2-2.5Q65.7-7.3 65.7-13.3Q65.7-19 71.1-23.2Q76.4-27.3 85.9-28.3Q86.3-28.3 86.4-28.8Q87-33.2 87.5-39Q87.5-39.5 87-39.5L73.8-39.5Q72.4-39.5 71.3-40.5Q70.2-41.5 70.2-43Q70.2-44.4 71.3-45.4Q72.4-46.5 73.8-46.5L92.4-46.5Q93.8-46.5 94.9-45.4Q95.9-44.4 95.9-43L95.9-39.5Q95.3-34.2 94.6-28.9Q94.5-28.6 94.7-28.5Q94.9-28.3 95.2-28.3Q99.8-28 103.7-27.1Q104.2-27 104.2-27.5Q104.3-33.5 104.3-38Q104.3-39.4 105.4-40.5Q106.5-41.5 107.9-41.5L108.7-41.5Q110.2-41.5 111.2-40.5Q112.2-39.5 112.2-38Q112.2-30 112-25Q112-24.4 112.5-24.2Q115.9-22.8 118.7-21.3Q120-20.6 120.3-19.2Q120.7-17.8 120-16.5L119.8-16.1Q119.2-14.8 117.8-14.4Q116.4-14.1 115.2-14.8L111.8-16.4Q111.4-16.6 111.3-16.1Q110.4-8.4 108-4.5Q105.6-0.6 100.5 2.5Q99.3 3.3 97.8 2.9Q96.4 2.5 95.6 1.3L95.2 0.7Q94.5-0.5 94.9-1.9Q95.2-3.3 96.5-4Q100.1-6.3 101.6-9.3Q103.2-12.3 103.8-18.8Q103.8-19.5 103.4-19.5Q99.1-20.7 94.1-21.1Q93.5-21.1 93.4-20.7Q91.8-11 89.8-5.9Q87.7-0.8 85.5 0.7Q83.3 2.3 79.8 2.3M146.8-20.8Q141.4-20 138.6-18Q135.8-16 135.8-13.3Q135.8-10.8 137.7-8.3Q139.6-5.8 141.4-5.8Q144.8-5.8 147.3-20.4Q147.3-20.6 147.1-20.7Q146.9-20.9 146.8-20.8M141.8 2.3Q136.6 2.3 132.2-2.5Q127.7-7.3 127.7-13.3Q127.7-19 133.1-23.2Q138.4-27.3 147.9-28.3Q148.3-28.3 148.4-28.8Q149-33.2 149.5-39Q149.5-39.5 149-39.5L135.8-39.5Q134.4-39.5 133.3-40.5Q132.2-41.5 132.2-43Q132.2-44.4 133.3-45.4Q134.4-46.5 135.8-46.5L154.4-46.5Q155.8-46.5 156.9-45.4Q157.9-44.4 157.9-43L157.9-39.5Q157.3-34.2 156.6-28.9Q156.6-28.6 156.7-28.5Q156.9-28.3 157.2-28.3Q161.8-28 165.7-27.1Q166.2-27 166.2-27.5Q166.3-33.5 166.3-38Q166.3-39.4 167.4-40.5Q168.5-41.5 169.9-41.5L170.7-41.5Q172.2-41.5 173.2-40.5Q174.2-39.5 174.2-38Q174.2-30 174-25Q174-24.4 174.5-24.2Q177.9-22.8 180.7-21.3Q182-20.6 182.3-19.2Q182.7-17.8 182-16.5L181.8-16.1Q181.2-14.8 179.8-14.4Q178.4-14.1 177.2-14.8L173.8-16.4Q173.4-16.6 173.3-16.1Q172.4-8.4 170-4.5Q167.6-0.6 162.5 2.5Q161.3 3.3 159.8 2.9Q158.4 2.5 157.6 1.3L157.2 0.7Q156.5-0.5 156.9-1.9Q157.2-3.3 158.5-4Q162.1-6.3 163.6-9.3Q165.2-12.3 165.8-18.8Q165.8-19.5 165.4-19.5Q161.1-20.7 156.1-21.1Q155.5-21.1 155.4-20.7Q153.8-11 151.8-5.9Q149.7-0.8 147.5 0.7Q145.3 2.3 141.8 2.3"
kana = f'<g transform="translate(392 340)">'
kata_svg = (kana +
    f'<path d="{KANA}" fill="{SHADOW}" stroke="{SHADOW}" stroke-width="25" stroke-linejoin="round" transform="translate(0 6)"/>'
    f'<path d="{KANA}" fill="{STICKER}" stroke="{STICKER}" stroke-width="20" stroke-linejoin="round"/>'
    f'<path d="{KANA}" fill="{DEPTH}" transform="translate(0 4)"/>'
    f'<path d="{KANA}" fill="{LINE}"/></g>')
word = f'''{sticker_bg}
{sticker_fg}
{star_sticker(212, 62, 21)}
{star_sticker(842, 96, 17)}
{"".join(plain)}
{kata_svg}
{badge(862, 246, 50)}
'''
open(f"{OUT}/logo.svg", "w").write(svg(LW, LH, word, (84, 260)))

# ---- banner: wordmark on a dark gradient with a faint icon pattern ------------------
BW, BH = 2400, 1260
def p_book(x, y, s):
    return (f'<g transform="translate({x} {y}) scale({s})" fill="none" stroke-width="9" stroke-linecap="round" stroke-linejoin="round">'
            '<path d="M0 10 Q30 -2 60 10 L60 80 Q30 68 0 80 Z M60 10 Q90 -2 120 10 L120 80 Q90 68 60 80"/></g>')
def p_tv(x, y, s):
    return (f'<g transform="translate({x} {y}) scale({s})" fill="none" stroke-width="9" stroke-linecap="round" stroke-linejoin="round">'
            '<rect x="0" y="20" width="120" height="85" rx="20"/><path d="M40 0 L60 20 L80 0 M50 45 L50 80 L78 62 Z"/></g>')
def p_star(x, y, s):
    return f'<path d="{star(x, y, 40 * s, inner=0.48)}" fill="none" stroke-width="9" stroke-linejoin="round"/>'
def p_badge(x, y, s):
    return (f'<path d="{scallop(x, y, 55 * s, amp=5 * s)}" fill="none" stroke-width="9"/>'
            f'<path d="M{x - 14*s:.0f} {y - 20*s:.0f} L{x + 22*s:.0f} {y} L{x - 14*s:.0f} {y + 20*s:.0f} Z" fill="none" stroke-width="9" stroke-linejoin="round"/>')
def p_sparkle(x, y, s):
    r = 38 * s
    return f'<path d="M{x} {y - r} Q{x} {y} {x + r} {y} Q{x} {y} {x} {y + r} Q{x} {y} {x - r} {y} Q{x} {y} {x} {y - r} Z" fill="none" stroke-width="9" stroke-linejoin="round"/>'

pattern = [p_book, p_tv, p_star, p_badge, p_sparkle]
icons = []
k = 0
for row in range(6):
    for col in range(9):
        x = col * 290 + (145 if row % 2 else 0) - 60
        y = row * 230 + 40
        icons.append(f'<g transform="rotate({(-14, 9, -6, 12)[k % 4]} {x + 60} {y + 50})">{pattern[k % 5](x, y, 1.0) if pattern[k % 5] in (p_book, p_tv) else pattern[k % 5](x + 60, y + 50, 1.0)}</g>')
        k += 3
scale = 1.95
banner = f'''<defs>
<linearGradient id="bg" x1="0" y1="0" x2="0" y2="1">
<stop offset="0" stop-color="#111113"/><stop offset="0.45" stop-color="#1a1d2e"/><stop offset="1" stop-color="#3048a8"/>
</linearGradient>
<clipPath id="r"><rect width="{BW}" height="{BH}" rx="120"/></clipPath>
</defs>
<g clip-path="url(#r)">
<rect width="{BW}" height="{BH}" fill="url(#bg)"/>
<g stroke="#ffffff" stroke-opacity="0.09">{"".join(icons)}</g>
<g transform="translate({(BW - LW * scale) / 2:.0f} {(BH - LH * scale) / 2 + 20:.0f}) scale({scale})">{word}</g>
</g>'''
open(f"{OUT}/banner.svg", "w").write(svg(BW, BH, banner, (84, 260)))
