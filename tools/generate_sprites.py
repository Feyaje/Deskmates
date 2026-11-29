"""Deskmates sprite generator.

Draws every built-in character procedurally as pixel art and writes, per
character, `app/src/characters/<id>/sheet.png` + `character.json`.

Sheet layout: one row per state (STATES order), up to MAX_FRAMES columns,
FRAME px cells. Each state has its own frame count and speed (FRAMES, FPS).
Run:  python tools/generate_sprites.py
"""
import json
import math
import os
from PIL import Image, ImageDraw

# All drawing uses a 48 px "logical" grid (LOGICAL). Each cell of the sheet is
# FRAME px with that grid placed at (OX, OY): room on the sides and on top for
# jumps, tilts, clouds and props, so nothing gets clipped. Feet stay on the
# bottom edge (no bottom margin), which the taskbar snapping relies on.
LOGICAL = 48
OX, OY = 8, 16
FRAME = LOGICAL + 2 * OX  # 64, square: LOGICAL + OY on the height
assert FRAME == LOGICAL + OY
# The first six are the core states every character must have; the rest are
# extra animations the app falls back from when a character lacks them
# (see FALLBACK in app/src/pet.js).
# Directions the eyes follow the cursor in, and the pull directions of a drag.
LOOK_DIRS = {
    "left": (-1, 0), "right": (1, 0), "up": (0, -1), "down": (0, 1),
    "ul": (-1, -1), "ur": (1, -1), "dl": (-1, 1), "dr": (1, 1),
}
DRAG_DIRS = ("left", "right", "up", "down")
STATES = [
    "idle", "working", "happy", "waiting", "error", "sleep",
    "reading", "terminal", "celebrate", "wave", "dragged", "sit",
    "look_left", "look_right", "look_up", "yawn", "wake", "insist",
    # added later; the order above must not change (rows are positions)
    "look_down", "look_ul", "look_ur", "look_dl", "look_dr",
] + [f"sit_{d}" for d in LOOK_DIRS] + [f"drag_{d}" for d in DRAG_DIRS] + ["thinking"]
# Moods that can also play while sitting on the taskbar (rows "sit_<mood>"),
# so the pet does not stand up for them.
SIT_MOODS = ["wave", "happy", "waiting", "insist", "error", "reading", "thinking", "yawn", "sleep", "wake"]
STATES += [f"sit_{m}" for m in SIT_MOODS]
FRAMES = {"celebrate": 6}
FPS = {
    "idle": 3, "working": 8, "happy": 8, "waiting": 3, "error": 8, "sleep": 2,
    "reading": 3, "terminal": 6, "celebrate": 10, "wave": 6, "dragged": 6, "sit": 3,
    "look_left": 2, "look_right": 2, "look_up": 2, "yawn": 3, "wake": 4, "insist": 8,
    **{f"look_{d}": 2 for d in LOOK_DIRS}, **{f"sit_{d}": 3 for d in LOOK_DIRS},
    **{f"drag_{d}": 8 for d in DRAG_DIRS},
    "thinking": 3,
}
FPS.update({f"sit_{m}": FPS[m] for m in SIT_MOODS})
MAX_FRAMES = max([4] + list(FRAMES.values()))
# In "sit" the body ends just above this row and the legs hang below it; the
# app lowers the window so this row lines up with the top of the taskbar
# (SIT_SINK in app/src/main.js = FRAME - SEAT_ROW).
SEAT_ROW = 42


def frames_of(state):
    if state.startswith("sit_") and state[4:] in SIT_MOODS:
        state = state[4:]
    return FRAMES.get(state, 4)


# Which way the character is turned while drawing (-1 left, 0 front, 1 right);
# main() renders one sheet per facing. SEATED drops the ground shadow.
FACING = 0
SEATED = False
ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
OUT = os.path.join(ROOT, "app", "src", "characters")


def shade(c, f):
    return tuple(max(0, min(255, int(v * f))) for v in c)


def lighten(c, a):
    return tuple(int(v + (255 - v) * a) for v in c)


# --------------------------------------------------------------- characters
# Each character: draw(d) paints region ids into an "L" image; palette maps
# region id -> base RGB; face describes eyes/mouth; extra(img, state, f) adds
# character-specific decoration after shading.

def draw_kivilcim(d, leg=0.0):
    """`leg` swings the bottom ray, which is Kıvılcım's one and only foot."""
    cx, cy = 24, 30
    for i in range(8):
        a = i * math.pi / 4 - math.pi / 2 + (leg if i == 4 else 0.0)
        pts = []
        for r, da in ((9, -0.32), (17, 0), (9, 0.32)):
            pts.append((cx + r * math.cos(a + da), cy + r * math.sin(a + da)))
        d.polygon(pts, fill=2)
    d.ellipse((cx - 11, cy - 11, cx + 11, cy + 11), fill=1)


def draw_demli(d):
    # ince belli Turkish tea glass: wide rim, slim waist, rounder belly, flat foot
    glass = [(14, 8), (34, 8), (33, 11), (31, 17), (30, 22), (30, 24), (31, 27), (32, 31),
             (32, 35), (30, 39), (18, 39), (16, 35), (16, 31), (17, 27), (18, 24), (18, 22), (17, 17), (15, 11)]
    d.polygon(glass, fill=1)
    tea = [(17, 13), (31, 13), (29, 18), (28, 22), (28, 24), (29, 27), (30, 31),
           (30, 35), (29, 37), (19, 37), (18, 35), (18, 31), (19, 27), (20, 24), (20, 22), (19, 18)]
    d.polygon(tea, fill=2)
    d.ellipse((9, 39, 39, 44), fill=3)
    d.ellipse((17, 40, 31, 42), fill=4)


def draw_karti(d):
    d.rectangle((16, 39, 18, 44), fill=4)
    d.rectangle((30, 39, 32, 44), fill=4)
    d.polygon([(12, 12), (36, 12), (36, 33), (29, 40), (12, 40)], fill=1)
    d.polygon([(36, 33), (29, 33), (29, 40)], fill=2)
    d.ellipse((21, 8, 27, 14), fill=3)


def draw_bloki(d):
    d.rectangle((15, 39, 20, 44), fill=3)
    d.rectangle((28, 39, 33, 44), fill=3)
    d.rectangle((11, 13, 37, 40), fill=1)
    d.rectangle((11, 13, 37, 19), fill=2)
    for x, h in ((13, 3), (17, 1), (22, 4), (27, 2), (32, 3), (35, 1)):
        d.rectangle((x, 20, x + 1, 19 + h), fill=2)


def draw_mantar(d):
    d.rounded_rectangle((16, 24, 32, 43), radius=5, fill=3)
    d.chord((7, 7, 41, 37), 180, 360, fill=1)
    d.rectangle((7, 21, 41, 24), fill=1)
    for box in ((12, 14, 17, 19), (22, 9, 28, 14), (32, 15, 36, 19), (17, 19, 20, 22)):
        d.ellipse(box, fill=2)


def draw_simit(d):
    d.ellipse((8, 14, 40, 44), fill=1)
    d.ellipse((21, 34, 27, 39), fill=0)


def draw_pati(d, tail=1):
    """`tail` 1 puts the tail on the right, -1 on the left (mirrored around x 24)."""
    pts = [(35, 40), (41, 36), (42, 29), (40, 24)]
    if tail < 0:
        pts = [(48 - x, y) for x, y in pts]
    d.line(pts, fill=1, width=3)
    d.polygon([(12, 24), (14, 10), (22, 18)], fill=1)
    d.polygon([(26, 18), (34, 10), (36, 24)], fill=1)
    d.polygon([(14, 19), (15, 13), (19, 17)], fill=2)
    d.polygon([(29, 17), (33, 13), (34, 19)], fill=2)
    d.ellipse((11, 16, 37, 44), fill=1)
    d.ellipse((18, 32, 30, 44), fill=3)


def draw_cip(d):
    d.line([(24, 6), (24, 13)], fill=3, width=1)
    d.ellipse((21, 3, 27, 9), fill=4)
    d.rectangle((17, 34, 31, 41), fill=5)
    d.rectangle((15, 41, 21, 44), fill=3)
    d.rectangle((27, 41, 33, 44), fill=3)
    d.rounded_rectangle((10, 12, 38, 35), radius=5, fill=1)
    d.rectangle((7, 20, 9, 27), fill=3)
    d.rectangle((39, 20, 41, 27), fill=3)
    d.rounded_rectangle((14, 16, 34, 31), radius=3, fill=2)


CHARACTERS = [
    {"id": "kivilcim", "name": "Kıvılcım", "en": "Spark", "draw": draw_kivilcim,
     "pal": {1: (236, 120, 44), 2: (250, 178, 62)}, "outline": (92, 36, 14),
     "face": {"eyes": ((19, 28), (29, 28)), "mouth": (24, 34), "color": (43, 20, 6), "blush": True}},
    {"id": "demli", "name": "Demli", "en": "Steep", "draw": draw_demli,
     "pal": {1: (214, 234, 244), 2: (178, 58, 26), 3: (204, 56, 48), 4: (232, 96, 84)}, "outline": (58, 28, 30),
     "face": {"eyes": ((22, 30), (27, 30)), "mouth": (24, 34), "color": (255, 246, 230), "blush": False, "screen": True}},
    {"id": "karti", "name": "Kartı", "en": "Cardy", "draw": draw_karti,
     "pal": {1: (247, 206, 82), 2: (219, 168, 44), 3: (226, 78, 60), 4: (128, 96, 36)}, "outline": (84, 62, 20),
     "face": {"eyes": ((19, 25), (29, 25)), "mouth": (24, 31), "color": (52, 40, 14), "blush": True}},
    {"id": "bloki", "name": "Bloki", "en": "Blocky", "draw": draw_bloki,
     "pal": {1: (150, 108, 70), 2: (98, 170, 72), 3: (110, 78, 50)}, "outline": (44, 32, 22),
     "face": {"eyes": ((18, 27), (30, 27)), "mouth": (24, 33), "color": (30, 22, 14), "blush": True, "square": True}},
    {"id": "mantar", "name": "Mantar", "en": "Shroom", "draw": draw_mantar,
     "pal": {1: (214, 58, 64), 2: (250, 244, 232), 3: (244, 226, 196)}, "outline": (78, 26, 34),
     "face": {"eyes": ((20, 31), (28, 31)), "mouth": (24, 36), "color": (60, 34, 26), "blush": True}},
    {"id": "simit", "name": "Simit", "en": "Simit", "draw": draw_simit,
     "pal": {1: (196, 120, 56)}, "outline": (84, 44, 18),
     "face": {"eyes": ((19, 23), (29, 23)), "mouth": (24, 28), "color": (52, 24, 8), "blush": True}},
    {"id": "pati", "name": "Pati", "en": "Paws", "draw": draw_pati,
     "pal": {1: (132, 140, 158), 2: (240, 160, 170), 3: (236, 236, 240)}, "outline": (40, 42, 56),
     "face": {"eyes": ((19, 26), (29, 26)), "mouth": (24, 30), "color": (32, 34, 44), "blush": True, "cat": True}},
    {"id": "cip", "name": "Çip", "en": "Chip", "draw": draw_cip,
     "pal": {1: (70, 176, 170), 2: (24, 40, 52), 3: (120, 132, 140), 4: (246, 196, 64), 5: (52, 140, 136)}, "outline": (18, 50, 54),
     "face": {"eyes": ((20, 23), (28, 23)), "mouth": (24, 27), "color": (110, 240, 230), "blush": False, "screen": True}},
]


# --------------------------------------------------------------- rendering
def render_body(ch, **pose):
    return _render_body(ch, **pose)


def run_bounds(px, x, y, k):
    """Left and right end of the horizontal run of region k through (x, y)."""
    lo = x
    while lo > 0 and px[lo - 1, y] == k:
        lo -= 1
    hi = x
    while hi < LOGICAL - 1 and px[hi + 1, y] == k:
        hi += 1
    return lo, hi


def _render_body(ch, **pose):
    reg = Image.new("L", (LOGICAL, LOGICAL), 0)
    ch["draw"](ImageDraw.Draw(reg), **pose)
    px = reg.load()
    img = Image.new("RGBA", (LOGICAL, LOGICAL), (0, 0, 0, 0))
    out = img.load()

    def r(x, y):
        return px[x, y] if 0 <= x < LOGICAL and 0 <= y < LOGICAL else 0

    for y in range(LOGICAL):
        for x in range(LOGICAL):
            k = px[x, y]
            if not k:
                continue
            base = ch["pal"][k]
            if FACING:
                lo, hi = run_bounds(px, x, y, k)
                if hi - lo + 1 >= 7:
                    far = (x - lo) if FACING > 0 else (hi - x)
                    near = (hi - x) if FACING > 0 else (x - lo)
                    if far <= 2:
                        base = shade(base, 0.84 + 0.04 * far)
                    elif near == 1:
                        base = lighten(base, 0.15)
            c = base
            if r(x, y + 1) != k or r(x + 1, y) != k:
                c = shade(base, 0.78)
            elif r(x, y - 1) != k or r(x - 1, y) != k:
                c = lighten(base, 0.35)
            elif r(x, y + 2) != k or r(x + 2, y + 1) != k:
                c = shade(base, 0.9)
            out[x, y] = c + (255,)
    # specular dot top-left of the largest region
    for y in range(LOGICAL):
        for x in range(LOGICAL):
            if px[x, y] == 1 and r(x - 1, y) == 1 and r(x, y - 1) == 1 and r(x - 2, y) != 1 and r(x, y - 2) != 1:
                out[x + 1, y + 1] = lighten(ch["pal"][1], 0.7) + (255,)
    # outline
    ol = ch["outline"] + (255,)
    edge = []
    for y in range(LOGICAL):
        for x in range(LOGICAL):
            if px[x, y]:
                continue
            if any(r(x + dx, y + dy) for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1))):
                edge.append((x, y))
    for x, y in edge:
        out[x, y] = ol
    # sesame for simit
    if ch["id"] == "simit":
        for sx, sy in ((14, 20), (22, 17), (31, 19), (35, 27), (12, 31), (33, 36), (16, 39), (25, 42), (29, 15), (11, 25)):
            if px[sx, sy] == 1:
                out[sx, sy] = (250, 236, 200, 255)
                out[sx + 1, sy] = (226, 206, 160, 255)
    # glass shine for demli
    if ch["id"] == "demli":
        for gy in range(10, 16):
            out[17 if gy < 12 else 18, gy] = (255, 255, 255, 255)
        for gy in (29, 30, 31, 32):
            out[19, gy] = (236, 140, 110, 255)
    # note lines for karti
    if ch["id"] == "karti":
        for ly in (16, 19):
            for lx in range(15, 33):
                out[lx, ly] = shade(ch["pal"][1], 0.86) + (255,)
    big = Image.new("RGBA", (FRAME, FRAME), (0, 0, 0, 0))
    big.paste(img, (OX, OY))
    return big


def put(img, x, y, c):
    """Sets a pixel given in logical coordinates."""
    x, y = x + OX, y + OY
    if 0 <= x < FRAME and 0 <= y < FRAME:
        img.putpixel((x, y), c + (255,) if len(c) == 3 else c)


def draw_eye(img, x, y, kind, face):
    c = face["color"]
    hl = (255, 255, 255) if not face.get("screen") else (220, 255, 250)
    if kind == "closed":
        for dx in (-1, 0, 1):
            put(img, x + dx, y + 1, c)
    elif kind == "half":
        for dx in (-1, 0):
            put(img, x + dx, y, c)
            put(img, x + dx, y + 1, c)
    elif kind == "happy":
        put(img, x - 1, y + 1, c); put(img, x, y, c); put(img, x + 1, y + 1, c)
    elif kind == "x":
        for dx, dy in ((-1, -1), (1, -1), (0, 0), (-1, 1), (1, 1)):
            put(img, x + dx, y + dy, c)
    elif face.get("small"):
        put(img, x, y, c); put(img, x, y + 1, c)
    else:
        sq = face.get("square")
        w = 2
        h = 2 if sq else 3
        if isinstance(kind, tuple):
            ox, oy = kind
        else:
            oy = {"up": -1, "down": 1}.get(kind, 0)
            ox = {"side": 1, "left": -1}.get(kind, 0)
        for dx in range(w):
            for dy in range(h):
                put(img, x - 1 + dx + ox, y - 1 + dy + oy, c)
        if not face.get("screen"):
            put(img, x + ox, y - 1 + oy, hl)


def draw_mouth(img, x, y, kind, face):
    c = face["color"] if not face.get("screen") else face["color"]
    if face.get("cat") and kind in ("smile", "flat"):
        put(img, x, y - 1, (240, 140, 150))
        put(img, x - 1, y, c); put(img, x + 1, y, c)
        put(img, x - 2, y - 1, c); put(img, x + 2, y - 1, c)
        return
    if kind == "smile":
        put(img, x - 1, y, c); put(img, x, y + 1, c); put(img, x + 1, y, c)
    elif kind == "open":
        for dx in (-1, 0, 1):
            put(img, x + dx, y, c)
            put(img, x + dx, y + 1, (200, 70, 80) if not face.get("screen") else c)
        put(img, x - 2, y, c); put(img, x + 2, y, c)
    elif kind == "wavy":
        for i, dx in enumerate((-2, -1, 0, 1, 2)):
            put(img, x + dx, y + (i % 2), c)
    elif kind == "o":
        put(img, x, y, c); put(img, x, y + 1, c)
    elif kind == "yawn":
        inner = (120, 40, 50) if not face.get("screen") else c
        for dx in (-1, 0, 1):
            put(img, x + dx, y - 1, c)
            put(img, x + dx, y + 2, c)
        for dy in (0, 1):
            put(img, x - 2, y + dy, c); put(img, x + 2, y + dy, c)
            for dx in (-1, 0, 1):
                put(img, x + dx, y + dy, inner)
    else:
        put(img, x - 1, y, c); put(img, x, y, c)


def draw_face(img, ch, eyes, mouth, dx, dy):
    f = ch["face"]
    if FACING:
        dx += 2 * FACING
        if eyes == "open":
            eyes = (FACING, 0)
    for ex, ey in f["eyes"]:
        draw_eye(img, ex + dx, ey + dy, eyes, f)
    mx, my = f["mouth"]
    draw_mouth(img, mx + dx, my + dy, mouth, f)
    if f.get("blush") and eyes != "x":
        (lx, ly), (rx, ry) = f["eyes"]
        for bx in (lx - 3, rx + 2):
            put(img, bx + dx, ly + 3 + dy, (246, 140, 140))
            put(img, bx + 1 + dx, ly + 3 + dy, (246, 140, 140))


GLYPHS = {
    "z": ["111", "001", "010", "100", "111"],
    ">": ["100", "010", "001", "010", "100"],
    "!": ["1", "1", "1", "0", "1"],
    "?": ["111", "001", "011", "000", "010"],
}


def glyph(img, ch, x, y, color, outline=(30, 30, 40)):
    rows = GLYPHS[ch]
    for gy, row in enumerate(rows):
        for gx, v in enumerate(row):
            if v == "1":
                for ox, oy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                    px = x + gx + ox, y + gy + oy
                    sx, sy = px[0] + OX, px[1] + OY
                    if 0 <= sx < FRAME and 0 <= sy < FRAME and img.getpixel((sx, sy))[3] == 0:
                        put(img, *px, outline)
    for gy, row in enumerate(rows):
        for gx, v in enumerate(row):
            if v == "1":
                put(img, x + gx, y + gy, color)


def star(img, x, y, size, color=(255, 220, 90)):
    put(img, x, y, color)
    if size > 0:
        for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            put(img, x + dx, y + dy, color)
    put(img, x, y, (255, 255, 230))


def laptop(img, f):
    """Laptop seen from the side, screen facing the pet (pet stands on its left)."""
    reg = Image.new("L", (FRAME, FRAME), 0)
    d = ImageDraw.Draw(reg)
    d.polygon([(42, 40), (45, 40), (46, 27), (44, 27)], fill=1)   # lid, hinged at the back edge of the base
    d.rectangle((29, 41, 45, 43), fill=2)                          # base
    px = reg.load()
    pal = {1: (150, 158, 172), 2: (196, 204, 216)}
    outline = (34, 38, 50, 255)
    glow = (140, 226, 255)

    def r(x, y):
        return px[x, y] if 0 <= x < FRAME and 0 <= y < FRAME else 0

    for y in range(FRAME):
        for x in range(FRAME):
            k = px[x, y]
            if k:
                c = pal[k]
                if r(x, y + 1) != k or r(x + 1, y) != k:
                    c = shade(c, 0.8)
                elif r(x, y - 1) != k:
                    c = lighten(c, 0.4)
                put(img, x, y, c)
            elif any(r(x + a, y + b) for a, b in ((1, 0), (-1, 0), (0, 1), (0, -1))):
                put(img, x, y, outline)
    # screen surface on the pet side of the lid
    for y in range(28, 40):
        for x in range(40, 47):
            if px[x, y] == 1 and not r(x - 1, y):
                put(img, x, y, glow)
                break
    # light spilling from the screen towards the pet
    for i, (gx, gy) in enumerate(((40, 31), (39, 34), (40, 37))):
        if (f + i) % 2 == 0:
            put(img, gx, gy, glow + (120,))
    # keys being tapped
    for i, kx in enumerate((31, 33, 35, 37)):
        if (f + i) % 2 == 0:
            put(img, kx, 41, (90, 100, 120))


def ground_shadow(img, lift, cx=24, w=None):
    if SEATED:
        return
    w = w or max(6, 12 - lift)
    for x in range(cx - w, cx + w):
        put(img, x, 45, (0, 0, 0, 60))
        if abs(x - cx) < w - 2:
            put(img, x, 46, (0, 0, 0, 40))


def steam(img, f):
    for i, bx in enumerate((19, 24, 29)):
        ph = (f + i) % 4
        for k in range(3):
            y = 8 - k * 2 - ph
            x = bx + (1 if (k + ph) % 2 else 0)
            if 0 <= y:
                put(img, x, y, (210, 214, 222, 200))


# --------------------------------------------------------------- extra animations
CONFETTI = [(255, 92, 92), (255, 200, 60), (90, 200, 255), (120, 220, 120), (220, 120, 255), (255, 150, 200)]


# Hands and legs in each character's own colours: (fill, shade, pad).
LIMBS = {
    "kivilcim": ((250, 178, 62), (214, 128, 40), None),
    "demli": ((232, 96, 84), (176, 52, 44), None),
    "karti": ((247, 206, 82), (200, 160, 50), None),
    "bloki": ((150, 108, 70), (110, 78, 50), None),
    "mantar": ((244, 226, 196), (206, 186, 150), None),
    "simit": ((214, 140, 72), (170, 104, 48), None),
    "pati": ((150, 158, 174), (110, 116, 132), (240, 160, 170)),
    "cip": ((150, 162, 170), (104, 114, 122), None),
}


def limb_colours(ch):
    return LIMBS.get(ch["id"], (lighten(ch["pal"][1], 0.15), shade(ch["pal"][1], 0.75), None))


def hand(img, ch, x, y):
    """A small mitten (4x4 with outline and a thumb) in the character's colours, centred near (x, y).
    The characters have no arms, so floating hands read best at this size."""
    ol = ch["outline"]
    fill, dark, pad = limb_colours(ch)
    for dx in range(-2, 2):
        for dy in range(-2, 2):
            put(img, x + dx, y + dy, fill)
    for dx in range(-2, 2):
        put(img, x + dx, y - 3, ol); put(img, x + dx, y + 2, ol)
    for dy in range(-2, 2):
        put(img, x - 3, y + dy, ol); put(img, x + 2, y + dy, ol)
    for dx in range(-2, 2):
        put(img, x + dx, y + 1, dark)
    put(img, x - 2, y - 2, lighten(fill, 0.45))
    if pad:
        put(img, x - 1, y, pad); put(img, x, y, pad)
    put(img, x + 2, y - 1, fill); put(img, x + 3, y - 1, ol); put(img, x + 2, y - 2, ol); put(img, x + 2, y, ol)


def layer(ch, body, eyes, mouth, face=(0, 0)):
    """Body with its face, as one image (so it can be moved, squashed or rotated).
    `face` shifts the whole face (eyes, mouth, blush) to turn the head."""
    out = body.copy()
    draw_face(out, ch, eyes, mouth, face[0], face[1])
    return out


def look_face(d, f):
    """Eyes and face offset for looking in direction d; frame 3 blinks."""
    dx, dy = d
    eyes = "closed" if f == 3 else (dx, dy)
    return eyes, (dx * 2, dy)


def squash(img, sx, sy):
    """Scales a layer around its bottom centre (nearest neighbour), cropped to the frame."""
    w, h = max(1, round(FRAME * sx)), max(1, round(FRAME * sy))
    s = img.resize((w, h), Image.NEAREST)
    out = Image.new("RGBA", (FRAME, FRAME), (0, 0, 0, 0))
    left = (FRAME - w) // 2
    top = FRAME - h
    out.alpha_composite(s.crop((max(0, -left), max(0, -top), max(0, -left) + min(w, FRAME), max(0, -top) + min(h, FRAME))),
                        (max(0, left), max(0, top)))
    return out


def book(img, f):
    """A book held up to read: we see its back cover, the pages face the pet.
    The page edges show along the top and a page flips over on frame 2."""
    cover, cover_dark, page, edge = (150, 62, 52), (112, 42, 36), (246, 240, 222), (214, 204, 182)
    ol, gold = (60, 30, 26), (236, 196, 92)
    # back cover
    for x in range(14, 35):
        put(img, x, 34, ol); put(img, x, 43, ol)
    for y in range(34, 44):
        put(img, 14, y, ol); put(img, 34, y, ol)
    for x in range(15, 34):
        for y in range(35, 43):
            put(img, x, y, cover if y < 41 else cover_dark)
    for y in range(35, 43):  # spine down the middle
        put(img, 24, y, cover_dark)
    for x in range(17, 22):  # small gold title plates
        put(img, x, 37, gold)
    for x in range(27, 32):
        put(img, x, 37, gold)
    # page edges between the covers, seen from above
    for x in range(15, 34):
        put(img, x, 33, page if x != 24 else edge)
        put(img, x, 32, ol)
    for x in (15, 33):
        put(img, x, 33, edge)
    if f == 2:  # a page turning over the top
        for x, y in ((25, 31), (26, 30), (27, 30), (28, 30), (29, 31)):
            put(img, x, y, page)
            put(img, x, y - 1, ol)
        put(img, 30, 31, ol)


def keyboard(img, f):
    """A small keyboard in front of the monitor; the key under a finger lights up."""
    ol, case, key = (30, 34, 44), (150, 156, 170), (206, 210, 220)
    for x in range(25, 43):
        put(img, x, 44, ol); put(img, x, 47, ol)
    for y in range(44, 48):
        put(img, 25, y, ol); put(img, 42, y, ol)
    for x in range(26, 42):
        put(img, x, 45, key if x % 2 else case)
        put(img, x, 46, case if x % 2 else key)
    put(img, 32 + 6 * (f % 2), 45, (120, 240, 160))


def terminal(img, f):
    """Small monitor on the right with scrolling output and a blinking cursor."""
    ol, case, screen = (30, 34, 44), (170, 176, 190), (18, 26, 34)
    green = (100, 240, 150)
    for x in range(31, 47):
        for y in range(23, 38):
            put(img, x, y, ol if x in (31, 46) or y in (23, 37) else case)
    for x in range(33, 45):
        for y in range(25, 36):
            put(img, x, y, screen)
    for x in range(36, 42):
        put(img, x, 38, ol); put(img, x, 39, case)
    for x in range(33, 45):
        put(img, x, 40, ol); put(img, x, 41, case); put(img, x, 42, shade(case, 0.8))
    for i, ly in enumerate((26, 28, 30)):
        n = (3, 6, 4, 7)[(f + i) % 4]
        for x in range(34, 34 + n):
            put(img, x, ly, (70, 140, 110))
    put(img, 34, 33, green); put(img, 35, 34, green); put(img, 34, 35, green)
    if f % 2 == 0:
        for x in (37, 38, 39):
            put(img, x, 35, green)


def confetti(img, f):
    for i in range(14):
        x = (i * 37 + 5) % 46 + 1
        y = ((i * 13) % 20) + f * 4 - 6
        if 0 <= y < 40:
            c = CONFETTI[i % len(CONFETTI)]
            put(img, x, y, c)
            if (i + f) % 2:
                put(img, x + 1, y, shade(c, 0.8))


def thought_bubble(img, f, ch):
    """A thought cloud above the head in the character's colours (a pale tint of
    its accent colour, its own outline); the dots appear one by one."""
    ol = ch["outline"]
    accent = tuple(int(ACCENTS[ch["id"]][i:i + 2], 16) for i in (1, 3, 5))
    white = lighten(accent, 0.8)
    dot = shade(accent, 0.8)
    for x, y in ((32, 16), (35, 12)):  # small trail circles
        for dx, dy in ((0, 0), (1, 0), (0, 1), (1, 1)):
            put(img, x + dx, y + dy, white)
        for dx, dy in ((-1, 0), (-1, 1), (2, 0), (2, 1), (0, -1), (1, -1), (0, 2), (1, 2)):
            put(img, x + dx, y + dy, ol)
    # cloud x 33..46, y 0..9, with rounded (cut) corners
    x0, x1, y0, y1 = 33, 46, 0, 9
    for x in range(x0, x1 + 1):
        for y in range(y0, y1 + 1):
            cx = x in (x0, x1)
            cy = y in (y0, y1)
            if cx and cy:
                continue
            put(img, x, y, ol if (cx or cy) else white)
    for x, y in ((x0 + 1, y0 + 1), (x1 - 1, y0 + 1), (x0 + 1, y1 - 1), (x1 - 1, y1 - 1)):
        put(img, x, y, ol)
    # up to three round 2x2 dots, centred with room to the edges
    for i in range(f % 4):
        x = 36 + i * 3
        for dx, dy in ((0, 0), (1, 0), (0, 1), (1, 1)):
            put(img, x + dx, 4 + dy, dot)


def seated(ch, body, mood, f):
    """A mood played sitting on the taskbar: the standing frame without its
    shadow, pressed onto the seat with the legs hanging (the sun keeps its ray)."""
    global SEATED
    SEATED = True
    try:
        base = frame(ch, body, mood, f)
    finally:
        SEATED = False
    if ch["id"] == "kivilcim":
        return base
    img = Image.new("RGBA", (FRAME, FRAME), (0, 0, 0, 0))
    img.alpha_composite(squash(base, 1.06, 0.88), (0, -3))
    sit_legs(img, ch, (0, 1, 0, -1)[f % 4])
    return img


def sit_legs(img, ch, swing):
    ol = ch["outline"]
    leg, leg_dark, pad = limb_colours(ch)
    for lx, sw in ((18, swing), (28, -swing)):  # legs dangling over the taskbar edge
        for y in range(SEAT_ROW, 47):
            x = lx + (sw * (y - SEAT_ROW)) // 4
            put(img, x - 1, y, ol); put(img, x, y, leg); put(img, x + 1, y, leg_dark); put(img, x + 2, y, ol)
        x = lx + sw
        put(img, x, 46, pad or leg_dark); put(img, x + 1, 46, pad or leg_dark)
        for dx in range(-1, 3):
            put(img, x + dx, 47, ol)


def extra_frame(ch, body, state, f):
    """The extra animations. Returns None for the core states."""
    if state.startswith("sit_") and state[4:] in SIT_MOODS:
        return seated(ch, body, state[4:], f)
    img = Image.new("RGBA", (FRAME, FRAME), (0, 0, 0, 0))
    steam_ok = False
    if state == "thinking":
        dy = (0, 0, 1, 1)[f]
        ground_shadow(img, 0)
        img.alpha_composite(layer(ch, body, (1, -1), "flat", (1, 0)), (0, dy))
        mx, my = ch["face"]["mouth"]
        hand(img, ch, mx - 5, my + 6 + dy)  # hand on the chin
        thought_bubble(img, f, ch)
        if ch["id"] == "demli":
            steam(img, f)
        return img
    if state == "reading":
        dy = (0, 0, 1, 0)[f]
        ground_shadow(img, 0)
        img.alpha_composite(layer(ch, body, "down", "flat"), (0, dy))
        book(img, f)
        hand(img, ch, 13, 37 + dy); hand(img, ch, 35, 37 + dy)
        steam_ok = True
    elif state == "terminal":
        dy = (0, 1, 0, 1)[f]
        ground_shadow(img, 0, cx=26, w=19)
        img.alpha_composite(layer(ch, body, "side", "flat"), (-6, dy))
        terminal(img, f)
        keyboard(img, f)
        hand(img, ch, 31, 42 + (f % 2)); hand(img, ch, 37, 43 - (f % 2))
        steam_ok = True
    elif state == "celebrate":
        dy = (0, -4, -8, -9, -6, -2)[f]
        ground_shadow(img, -dy)
        pet = layer(ch, body, "happy", "open")
        if f in (0, 5):
            pet = squash(pet, 1.08, 0.9)
        img.alpha_composite(pet, (0, dy))
        hand(img, ch, 8, 16 + dy + (f % 2)); hand(img, ch, 40, 16 + dy + ((f + 1) % 2))
        confetti(img, f)
        for i, (sx, sy) in enumerate(((4, 6), (43, 4), (2, 22), (45, 18))):
            star(img, sx, sy, (f + i) % 2)
    elif state == "wave":
        dy = (0, 0, 1, 0)[f]
        ground_shadow(img, 0)
        img.alpha_composite(layer(ch, body, "happy", "smile"), (0, dy))
        hx, hy = ((40, 18), (42, 16), (40, 18), (38, 16))[f]
        hand(img, ch, hx, hy + dy)
        if f in (1, 3):
            put(img, hx + 3, hy - 3, (255, 240, 200)); put(img, hx - 3, hy - 3, (255, 240, 200))
        steam_ok = True
    elif state == "dragged":
        angle = (7, 2, -7, -2)[f]
        lifted = Image.new("RGBA", (FRAME, FRAME), (0, 0, 0, 0))
        lifted.alpha_composite(layer(ch, body, "open", "o"), (0, -2))
        img.alpha_composite(lifted.rotate(angle, resample=Image.NEAREST, center=(24 + OX, 6 + OY)))
    elif state == "sit" or state.startswith("sit_"):
        d = LOOK_DIRS.get(state[4:], (0, 0))
        if d == (0, 0):
            eyes, face = ("happy" if f == 3 else "open"), (0, 0)
        else:
            eyes, face = look_face(d, f)
        if ch["id"] == "kivilcim":
            # No legs for the sun: its bottom ray is the foot and dangles over the edge.
            swung = render_body(ch, leg=(0.0, 0.2, 0.0, -0.2)[f])
            img.alpha_composite(layer(ch, swung, eyes, "smile", face))
        else:
            pet = squash(layer(ch, body, eyes, "smile", face), 1.06, 0.88)
            img.alpha_composite(pet, (d[0], -3))
            sit_legs(img, ch, (0, 2, 0, -2)[f])
        steam_ok = True
    elif state.startswith("drag_"):
        # Pulled by the scruff: the body trails behind the pull and looks where it goes.
        d = LOOK_DIRS[state[5:]]
        wob = (0, 2, 0, -2)[f]
        pet = layer(ch, body, d, "open", (d[0] * 2, d[1]))
        if d[1] < 0:
            pet = squash(pet, 0.94, 1.06)
        elif d[1] > 0:
            pet = squash(pet, 1.06, 0.92)
        # PIL rotates counter-clockwise: a positive angle swings the bottom to the
        # right, which is where it trails when pulled to the left.
        angle = -d[0] * 16 + wob if d[0] else wob
        lifted = Image.new("RGBA", (FRAME, FRAME), (0, 0, 0, 0))
        lifted.alpha_composite(pet, (0, -2))
        img.alpha_composite(lifted.rotate(angle, resample=Image.NEAREST, center=(24 + OX, 6 + OY)))
        if d[0]:  # speed lines behind it
            for i, ly in enumerate((18, 26, 34)):
                for k in range(3 + (f + i) % 2):
                    x = (40 + k * 2) if d[0] < 0 else (7 - k * 2)
                    put(img, x, ly, (220, 225, 240, 150))
    elif state.startswith("look_"):
        d = LOOK_DIRS[state[5:]]
        eyes, face = look_face(d, f)
        bob = (0, 0, 1, 1)[f]
        ground_shadow(img, 0)
        img.alpha_composite(layer(ch, body, eyes, "smile", face), (d[0], bob + min(0, d[1])))
        steam_ok = True
    elif state == "yawn":
        stretch = (1.0, 1.06, 1.08, 0.96)[f]
        ground_shadow(img, 0)
        mouth = ("o", "yawn", "yawn", "flat")[f]
        img.alpha_composite(squash(layer(ch, body, "closed", mouth), 1 / stretch ** 0.5, stretch))
        if f in (1, 2):
            hand(img, ch, 9, 14 - f); hand(img, ch, 39, 14 - f)
    elif state == "wake":
        eyes = ("closed", "closed", "half", "open")[f]
        ground_shadow(img, 0)
        img.alpha_composite(layer(ch, body, eyes, "o" if f < 3 else "smile"))
        (lx, ly), _ = ch["face"]["eyes"]
        if f < 3:
            hand(img, ch, lx - 1 + (f % 2) * 2, ly + 2)
        else:
            star(img, 40, 10, 1)
    elif state == "insist":
        dy = (0, -4, 0, -4)[f]
        ground_shadow(img, -dy)
        img.alpha_composite(layer(ch, body, "up", "open"), (0, dy))
        hand(img, ch, 7, 14 + dy + (f % 2) * 2); hand(img, ch, 41, 14 + dy + ((f + 1) % 2) * 2)
        glyph(img, "!" if f % 2 else "?", 40 if f % 2 else 4, 2, (255, 120, 90) if f % 2 else (120, 200, 255))
    else:
        return None
    if steam_ok and ch["id"] == "demli":
        steam(img, f)
    return img

def pati_tail(state):
    """Pati's tail stays behind it: opposite to where it looks or turns, and
    trailing behind a drag."""
    side = -1 if FACING > 0 else 1
    if state in ("working", "terminal"):
        return -1  # the laptop / monitor stands on the right: keep the tail clear of it
    for prefix in ("look_", "sit_", "drag_"):
        if state.startswith(prefix):
            d = LOOK_DIRS.get(state[len(prefix):])
            if d and d[0]:
                side = -d[0]
    return side


def frame(ch, body, state, f):
    if ch["id"] == "pati":
        body = render_body(ch, tail=pati_tail(state))
    extra = extra_frame(ch, body, state, f)
    if extra is not None:
        return extra
    img = Image.new("RGBA", (FRAME, FRAME), (0, 0, 0, 0))
    dx = dy = 0
    eyes, mouth = "open", "smile"
    if state == "idle":
        dy = (0, 0, 1, 1)[f]
        if f == 3:
            eyes = "closed"
    elif state == "working":
        dx = -5
        dy = (0, 1, 0, 1)[f]
        eyes, mouth = "side", "flat"
    elif state == "happy":
        dy = (0, -3, -5, -3)[f]
        eyes, mouth = "happy", "open"
    elif state == "waiting":
        dx = (0, 0, 1, 1)[f]
        eyes, mouth = "up", "o"
    elif state == "error":
        dx = (-1, 1, -1, 1)[f]
        eyes, mouth = "x", "wavy"
    elif state == "sleep":
        dy = (1, 1, 2, 2)[f]
        eyes, mouth = "closed", "o"
    if state == "working":
        ground_shadow(img, 0, cx=26, w=19)   # one shadow under pet + laptop
    else:
        ground_shadow(img, -dy if dy < 0 else 0)
    if state == "sleep":
        b = body.copy()
        img.alpha_composite(b, (dx, dy))
    else:
        img.alpha_composite(body, (dx, dy))
    draw_face(img, ch, eyes, mouth, dx, dy)
    if ch["id"] == "demli" and state in ("idle", "working", "happy"):
        steam(img, f)
    if state == "working":
        laptop(img, f)
        # both hands on the keys, tapping in turn
        hand(img, ch, 34, 39 + (f % 2)); hand(img, ch, 40, 40 - (f % 2))
    elif state == "happy":
        for i, (sx, sy) in enumerate(((7, 12), (41, 9), (5, 28), (43, 24))):
            star(img, sx, sy + ((f + i) % 2), (f + i) % 2)
    elif state == "waiting":
        glyph(img, "?", 39, 4 + (f % 2), (120, 200, 255))
    elif state == "error":
        if f % 2 == 0:
            glyph(img, "!", 41, 3, (255, 80, 70))
    elif state == "sleep":
        for i in range(2):
            ph = (f + i * 2) % 4
            glyph(img, "z", 33 + ph * 2, 12 - ph * 3, (190, 200, 255))
    return img


# Bubble accent colour per character (see app/src/style.css).
ACCENTS = {
    "kivilcim": "#e87828", "demli": "#b03818", "karti": "#e8b830", "bloki": "#5fa847",
    "mantar": "#d03840", "simit": "#c07838", "pati": "#e0849a", "cip": "#40b0a8",
}


SHEETS = {0: "sheet.png", -1: "sheet_left.png", 1: "sheet_right.png"}


def main():
    global FACING
    index = []
    for ch in CHARACTERS:
        d = os.path.join(OUT, ch["id"])
        os.makedirs(d, exist_ok=True)
        for facing, name in SHEETS.items():
            FACING = facing
            body = render_body(ch)
            sheet = Image.new("RGBA", (FRAME * MAX_FRAMES, FRAME * len(STATES)), (0, 0, 0, 0))
            for si, st in enumerate(STATES):
                for f in range(frames_of(st)):
                    sheet.alpha_composite(frame(ch, body, st, f), (f * FRAME, si * FRAME))
            sheet.save(os.path.join(d, name))
        FACING = 0
        manifest = {
            "id": ch["id"],
            "name": ch["name"],
            "nameEn": ch["en"],
            "author": "Deskmates",
            "license": "CC0-1.0",
            "accent": ACCENTS[ch["id"]],
            "sheet": "sheet.png",
            # Slightly turned versions, picked from the menu (Facing).
            "facings": {"left": SHEETS[-1], "right": SHEETS[1]},
            "frameWidth": FRAME,
            # Empty rows above the 48 px drawing grid (room for jumps and clouds).
            "padTop": OY,
            "frameHeight": FRAME,
            "states": {st: {"row": i, "frames": frames_of(st), "fps": FPS[st]} for i, st in enumerate(STATES)},
        }
        with open(os.path.join(d, "character.json"), "w", encoding="utf-8", newline="\n") as fh:
            json.dump(manifest, fh, ensure_ascii=False, indent=2)
            fh.write("\n")
        index.append(ch["id"])
    with open(os.path.join(OUT, "index.json"), "w", encoding="utf-8") as fh:
        json.dump(index, fh, indent=2)
    print("generated", len(index), "characters")


if __name__ == "__main__":
    main()
