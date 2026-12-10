"""Generates yomimi's sticker-style logo SVGs (bubble letters, gloss, extruded edge)."""
import math, sys

OUT = sys.argv[1] if len(sys.argv) > 1 else "assets/brand"
FILL, LINE, DEPTH, GLOSS = "#8ea2ff", "#3e63dd", "#26389a", "#ffffff"
STICKER, SHADOW = "#ffffff", "#3a3d44"

def layers(paths, w, extra="", sticker=True, depth=12, pad=None):
    """Stroke-based bubble shapes: sticker shadow, sticker, extrusion, outline, fill."""
    pad = pad if pad is not None else w * 0.9
    d = " ".join(paths)
    common = 'fill="none" stroke-linecap="round" stroke-linejoin="round"'
    out = []
    if sticker:
        out.append(f'<path d="{d}" {common} stroke="{SHADOW}" stroke-width="{w + pad + 10}" transform="translate(8 14)"/>')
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
    ring, inner = scallop(cx, cy, r), scallop(cx, cy, r * 0.8, amp=r * 0.05)
    tri_r = r * 0.36
    tri = " ".join(f"{cx + tri_r * 0.25 + tri_r * math.cos(math.radians(a)):.1f},{cy + tri_r * math.sin(math.radians(a)):.1f}" for a in (0, 120, 240))
    s = []
    if sticker:
        s.append(f'<path d="{scallop(cx, cy, r + 22, amp=0)}" fill="{SHADOW}" transform="translate(8 14)"/>')
        s.append(f'<path d="{scallop(cx, cy, r + 22, amp=0)}" fill="{STICKER}"/>')
    s += [
        f'<path d="{ring}" fill="#7d8494" transform="translate(0 9)"/>',
        f'<path d="{ring}" fill="#c9cdd8" stroke="#7d8494" stroke-width="6" stroke-linejoin="round"/>',
        f'<path d="{inner}" fill="{FILL}" stroke="{LINE}" stroke-width="6" stroke-linejoin="round"/>',
        f'<polygon points="{tri}" fill="#ffffff" stroke="{DEPTH}" stroke-width="6" stroke-linejoin="round"/>',
        f'<path d="M{cx - r * 0.55:.1f} {cy - r * 0.3:.1f} q{r * 0.12:.1f} {-r * 0.22:.1f} {r * 0.32:.1f} {-r * 0.3:.1f}" fill="none" stroke="#ffffff" stroke-width="7" stroke-linecap="round" opacity="0.9"/>',
    ]
    return "\n".join(s)

def star_sticker(cx, cy, r):
    p = star(cx, cy, r)
    return "\n".join([
        f'<path d="{p}" fill="{SHADOW}" stroke="{SHADOW}" stroke-width="30" stroke-linejoin="round" transform="translate(5 9)"/>',
        f'<path d="{p}" fill="{STICKER}" stroke="{STICKER}" stroke-width="30" stroke-linejoin="round"/>',
        f'<path d="{p}" fill="{DEPTH}" stroke="{DEPTH}" stroke-width="8" stroke-linejoin="round" transform="translate(0 5)"/>',
        f'<path d="{p}" fill="{FILL}" stroke="{LINE}" stroke-width="8" stroke-linejoin="round"/>',
    ])

def svg(w, h, body):
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}">\n{body}\n</svg>\n'

# ---- mark: bubble "y" + play badge ----------------------------------------------
Y = ["M120 150 L215 300", "M330 140 L235 385 Q210 448 140 440"]
mark_body = f'''<g transform="translate(20 0) scale(0.8) translate(28 50)">
<g transform="rotate(-8 256 256)">
{layers(Y, 88)}
{gloss(["M108 158 l14 22", "M322 158 l-6 15", "M312 192 l-3 8"])}
</g>
{badge(420, 410, 84)}
</g>
'''
open(f"{OUT}/mark.svg", "w").write(svg(512, 512, mark_body))

# Mark without the sticker edge, for small sizes (favicon, tray).
mark_flat = f'''<g transform="translate(10 -8) scale(0.88) translate(20 40)">
<g transform="rotate(-8 256 256)">
{layers(Y, 96, sticker=False)}
{gloss(["M106 156 l14 22", "M323 156 l-6 15"])}
</g>
{badge(410, 405, 92, sticker=False)}
</g>
'''
open(f"{OUT}/mark-flat.svg", "w").write(svg(512, 512, mark_flat))

# ---- wordmark: "yomimi" + ヨミミ ---------------------------------------------------
def letter_y(x, y, s=1.0):
    return [f"M{x} {y} l{40*s:.0f} {62*s:.0f}", f"M{x+88*s:.0f} {y} l{-42*s:.0f} {105*s:.0f} q{-10*s:.0f} {26*s:.0f} {-40*s:.0f} {22*s:.0f}"]

def letter_o(cx, cy, r=40):
    return [f"M{cx - r} {cy} a{r} {r} 0 1 0 {2*r} 0 a{r} {r} 0 1 0 {-2*r} 0"]

def letter_m(x, y, h=86, u=40):
    return [f"M{x} {y + h} L{x} {y + 20} q0 -20 {u/2:.0f} -20 q{u/2:.0f} 0 {u/2:.0f} 20 L{x + u} {y + h}",
            f"M{x + u} {y + 20} q0 -20 {u/2:.0f} -20 q{u/2:.0f} 0 {u/2:.0f} 20 L{x + 2*u} {y + h}"]

def letter_i(x, y, h=86):
    return [f"M{x} {y + 12} L{x} {y + h}", f"M{x} {y - 34} L{x} {y - 33}"]

W = 34
letters = [
    (letter_y(70, 118), -6, 0),
    (letter_o(238, 158), 4, -6),
    (letter_m(318, 118), -3, 4),
    (letter_i(442, 118), 5, -4),
    (letter_m(500, 118), 3, 2),
    (letter_i(624, 118), -5, -2),
]
body = []
for paths, rot, dy in letters:
    body.append(f'<g transform="translate(0 {dy}) rotate({rot} 360 160)">{layers(paths, W, pad=44, depth=10)}</g>')
sticker_bg = "".join(f'<g transform="translate(0 {dy}) rotate({rot} 360 160)">' +
    f'<path d="{" ".join(p)}" fill="none" stroke="{SHADOW}" stroke-width="{W + 62}" stroke-linecap="round" stroke-linejoin="round" transform="translate(7 12)"/></g>'
    for p, rot, dy in letters)
sticker_fg = "".join(f'<g transform="translate(0 {dy}) rotate({rot} 360 160)">' +
    f'<path d="{" ".join(p)}" fill="none" stroke="{STICKER}" stroke-width="{W + 52}" stroke-linecap="round" stroke-linejoin="round"/></g>'
    for p, rot, dy in letters)
# Draw all sticker backs first so letters never overlap another letter's white edge.
plain = []
for paths, rot, dy in letters:
    plain.append(f'<g transform="translate(0 {dy}) rotate({rot} 360 160)">{layers(paths, W, sticker=False, depth=10)}</g>')
glosses = gloss(["M64 128 l10 16", "M212 142 q5 -10 15 -14", "M312 150 l0 -10", "M442 140 l0 12", "M494 150 l0 -10", "M624 140 l0 12"], 6)
kata = ["M296 280 h30 v40 h-30 M299 300 h27", "M346 281 l22 5 M344 297 l24 6 M342 313 l28 7", "M390 281 l22 5 M388 297 l24 6 M386 313 l28 7"]
kata_svg = (f'<path d="{" ".join(kata)}" fill="none" stroke="{STICKER}" stroke-width="30" stroke-linecap="round" stroke-linejoin="round"/>'
            f'<path d="{" ".join(kata)}" fill="none" stroke="{LINE}" stroke-width="8" stroke-linecap="round" stroke-linejoin="round"/>')
word = f'''{sticker_bg}
{sticker_fg}
{star_sticker(160, 70, 22)}
{star_sticker(700, 92, 16)}
{"".join(plain)}
{glosses}
{kata_svg}
{badge(735, 225, 46)}
'''
open(f"{OUT}/logo.svg", "w").write(svg(820, 360, word))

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
<g transform="translate({(BW - 820 * scale) / 2:.0f} {(BH - 360 * scale) / 2 + 20:.0f}) scale({scale})">{word}</g>
</g>'''
open(f"{OUT}/banner.svg", "w").write(svg(BW, BH, banner))
