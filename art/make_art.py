"""Draws the port's scenery and ships as pixel art and writes
assets/scenery.sprites. Run it from the game folder:

    python3 art/make_art.py            # writes the sprites
    python3 art/make_art.py --preview  # and out/art/preview.png to look at

Everything is in palette keys (assets/palette.txt), lit from the top left like
the hand-drawn sprites in port.sprites. Randomness comes from a fixed hash, so
the same script always writes the same file.
"""

import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from pixels import Canvas, Sheet, dither, mix  # noqa: E402
import craft  # noqa: E402

DARKER = {"H": "N", "N": "m", "m": "M", "M": "K", "K": "k", "h": "g", "g": "G", "G": "M",
          "W": "w", "w": "H", "q": "p", "p": "P", "P": "k", "E": "r", "r": "R", "R": "k",
          "f": "e", "e": "d", "d": "D", "D": "K", "n": "L", "L": "l", "l": "K", "j": "J", "J": "P",
          "T": "q", "o": "O", "O": "R", "b": "B", "B": "K"}
LIGHTER = {v: k for k, v in reversed(list(DARKER.items()))}
LIGHT = (-0.55, -0.75, 0.70)


def norm(v):
    l = math.sqrt(sum(a * a for a in v)) or 1.0
    return tuple(a / l for a in v)


L = norm(LIGHT)


# ---------------------------------------------------------------- rocks

def rock(w, h, seed, ramp=("K", "M", "m", "N", "H")):
    """A boulder of the breakwater, broken into flat faces."""
    c = Canvas(w, h)
    cx, cy = w / 2, h / 2
    rx, ry = w / 2 - 0.3, h / 2 - 0.3
    n = 9
    pts = []
    for i in range(n):
        a = 2 * math.pi * (i + 0.6 * mix(seed, i, 1)) / n
        r = 0.80 + 0.20 * mix(seed, i, 2)
        pts.append((cx + math.cos(a) * rx * r, cy + math.sin(a) * ry * r))
    c.poly(pts, "x")
    faces = []
    count = max(3, (w * h) // 40)
    tries = 0
    while len(faces) < count and tries < 500:
        tries += 1
        fx, fy = mix(seed, tries, 3) * w, mix(seed, tries, 4) * h
        if c.get(int(fx), int(fy)) == "x":
            faces.append((fx, fy, (mix(seed, tries, 5) - 0.5) * 0.9, (mix(seed, tries, 6) - 0.5) * 0.9))
    owner = {}
    for y in range(h):
        for x in range(w):
            if c.get(x, y) != "x":
                continue
            best = min(range(len(faces)), key=lambda f: (faces[f][0] - x - 0.5) ** 2 + ((faces[f][1] - y - 0.5) * 1.3) ** 2)
            owner[(x, y)] = best
            fx, fy, tx, ty = faces[best]
            nx, ny = (x + 0.5 - cx) / rx, (y + 0.5 - cy) / ry
            d2 = min(nx * nx + ny * ny, 1.0)
            nz = math.sqrt(max(0.04, 1 - d2)) * 1.25
            nv = norm((nx * 0.85 + tx, ny * 0.85 + ty, nz))
            i = sum(a * b for a, b in zip(nv, L))
            i += ((x * 7 + y * 3) % 4 - 1.5) * 0.02
            levels = [0.05, 0.38, 0.66, 0.9]
            k = sum(1 for t in levels if i > t)
            c.g[y][x] = ramp[k]
    # Cracks between faces, on the side away from the light.
    for (x, y), f in owner.items():
        for dx, dy in ((1, 0), (0, 1)):
            o = owner.get((x + dx, y + dy))
            if o is not None and o != f and c.g[y][x] != ramp[-1]:
                c.g[y][x] = ramp[max(0, ramp.index(c.g[y][x]) - 1)]
    # The wet foot of the rock, at the waterline.
    for x in range(w):
        for y in range(h - 1, -1, -1):
            if c.filled(x, y):
                c.g[y][x] = ramp[0] if c.g[y][x] != ramp[0] else "k"
                break
    return c


def cobble(w, h, seed):
    """An armour stone, small: a rounded block lit from the top left, in
    three tones and a glint, with no faces to break it up."""
    c = Canvas(w, h)
    cx, cy = w / 2, h / 2
    rx, ry = w / 2 - 0.2, h / 2 - 0.2
    pts = []
    for i in range(7):
        a = 2 * math.pi * (i + 0.5 * mix(seed, i, 81)) / 7
        r = 0.86 + 0.14 * mix(seed, i, 82)
        pts.append((cx + math.cos(a) * rx * r, cy + math.sin(a) * ry * r))
    c.poly(pts, "x")
    tilt = (mix(seed, 0, 83) - 0.5) * 0.5
    for y in range(h):
        for x in range(w):
            if c.get(x, y) != "x":
                continue
            nx, ny = (x + 0.5 - cx) / rx, (y + 0.5 - cy) / ry
            d2 = min(nx * nx + ny * ny, 1.0)
            # Flat on top, rounding off at the edges.
            nz = math.sqrt(max(0.0, 1 - d2 ** 2)) * 1.6
            nv = norm((nx + tilt, ny, nz))
            i = sum(a * b for a, b in zip(nv, L))
            k = "M" if i < 0.2 else "m" if i < 0.62 else "N"
            c.g[y][x] = k
    # The glint where the light falls fullest, and a dark foot.
    gx, gy = int(cx - rx * 0.35), int(cy - ry * 0.4)
    if c.get(gx, gy) == "N":
        c.px(gx, gy, "H")
        if c.get(gx + 1, gy) == "N":
            c.px(gx + 1, gy, "H")
    for x in range(w):
        for y in range(h - 1, -1, -1):
            if c.filled(x, y):
                c.g[y][x] = "K"
                break
    return c


def breakwater():
    """The breakwater from above: a rubble arm off the quay's corner, 28 by
    56, its root at the bottom, its round head at the top. Armour stone packed
    down both flanks and round the head, and a concrete crest along its spine
    to a round platform for the harbour light."""
    w, h = 28, 56
    cx, head, radius = 14.0, 12.0, 11.0
    c = Canvas(w, h)

    def mound(x, y, grow=0.0):
        """Inside the arm: a round head and a body that widens a little
        toward the root."""
        r = radius + grow
        if y < head:
            return (x - cx) ** 2 + (y - head) ** 2 <= r * r
        return abs(x - cx) <= r + (y - head) / (h - head) * 1.5

    # Armour stone in courses: an inner and an outer row down each flank,
    # staggered, and a ring of them round the head. Dark gaps between.
    stones = []
    k = 0
    for side in (-1, 1):
        for inner, off, top in ((True, 6.0, head + 1), (False, 10.0, head + 3)):
            y = top + (0 if side < 0 else 3)
            while y < h + 4:
                k += 1
                sw = (8 if inner else 6) + int(mix(k, 3, 71) * 3)
                sh = 5 + int(mix(k, 4, 71) * 3)
                x = cx + side * (off + (mix(k, 1, 71) - 0.5) * 1.2)
                stones.append((y + (mix(k, 2, 71) - 0.5) * 1.5, x, sw, sh, k))
                y += sh - 1
    for i in range(9):
        a = math.pi * (1.0 + i / 8.0)
        k += 1
        x = cx + math.cos(a) * 9.0
        y = head + math.sin(a) * 9.0
        stones.append((y, x, 7 + int(mix(k, 3, 71) * 2), 6 + int(mix(k, 4, 71) * 2), k))
    stones.sort()
    # The gaps between stones, in shadow.
    for y in range(h):
        for x in range(w):
            if mound(x + 0.5, y + 0.5, -1.5):
                c.g[y][x] = "K"
    for y, x, sw, sh, k in stones:
        r = cobble(sw, sh, 200 + k)
        ox, oy = int(round(x - sw / 2)), int(round(y - sh / 2))
        # Its shadow on what lies below and right of it.
        for yy in range(r.h):
            for xx in range(r.w):
                if r.filled(xx, yy):
                    for dx, dy in ((1, 0), (0, 1), (1, 1)):
                        if not r.filled(xx + dx, yy + dy):
                            c.px(ox + xx + dx, oy + yy + dy, "K")
        c.blit(r, ox, oy)
    # The wet foot of the arm, dark where the sea washes it.
    for y in range(h):
        for x in range(w):
            if c.filled(x, y) and mound(x + 0.5, y + 0.5, 0.5) and not mound(x + 0.5, y + 0.5, -1.0):
                c.g[y][x] = DARKER.get(c.g[y][x], c.g[y][x])
    # Keep the arm's outline clean.
    for y in range(h):
        for x in range(w):
            if not mound(x + 0.5, y + 0.5, 0.5):
                c.g[y][x] = "."
    # The crest: a walk of concrete slabs down the spine to the platform.
    crest = Canvas(w, h)
    crest.rect(11, 10, 6, h - 10, "g")
    crest.ellipse(cx, 10.5, 5.0, 5.0, "g")
    for y in range(h):
        for x in range(w):
            if crest.get(x, y) != "g":
                continue
            k = "g"
            if not crest.filled(x - 1, y) or not crest.filled(x, y - 1):
                k = "h"
            elif not crest.filled(x + 1, y) or not crest.filled(x, y + 1):
                k = "G"
            elif y > 16 and (y - 16) % 7 == 0:
                k = "G"
            elif y > 16 and (y - 16) % 7 == 1:
                k = "h"
            elif mix(x, y, 73) < 0.12:
                k = "h" if mix(x, y, 74) < 0.5 else "G"
            crest.g[y][x] = k
    # Its kerb in shadow on the stones beside it.
    for y in range(h):
        for x in range(w):
            if crest.filled(x, y) and not crest.filled(x + 1, y) and c.filled(x + 1, y):
                c.px(x + 1, y, "K")
            if crest.filled(x, y) and not crest.filled(x - 1, y) and c.filled(x - 1, y):
                c.px(x - 1, y, "M")
    c.blit(crest, 0, 0)
    return c


# ---------------------------------------------------------------- ground

def deck(seed):
    """Planks of the pier, 32 wide: the capping beam, then four boards."""
    c = Canvas(32, 22, "p")
    c.hline(0, 31, 0, "q")
    c.hline(0, 31, 1, "p")
    c.hline(0, 31, 2, "P")
    for x in (7, 23):
        c.px(x, 1, "M")
    tops = [3, 8, 13, 18]
    for b, top in enumerate(tops):
        bottom = min(top + 4, 21)
        tone = mix(seed, b, 9)
        for y in range(top, bottom + 1):
            for x in range(32):
                k = "p"
                if y == top:
                    k = "q" if mix(seed, b, x // 2, 8) < 0.8 else "p"
                elif y == bottom:
                    k = "P"
                elif tone < 0.33 and dither(x, y, 0.22):
                    k = "q"
                elif tone > 0.72 and dither(x + 1, y, 0.18):
                    k = "P"
                c.g[y][x] = k
        # Grain: short dark streaks along the board.
        for g in range(3):
            if mix(seed, b, g, 11) < 0.7:
                gx = int(mix(seed, b, g, 12) * 28)
                gy = top + 1 + int(mix(seed, b, g, 13) * 3)
                if gy < bottom:
                    c.hline(gx, gx + 2 + int(mix(seed, b, g, 14) * 4), gy, "P")
        # Where two boards butt together, and the nails on the joists.
        if mix(seed, b, 15) < 0.8:
            jx = 2 + int(mix(seed, b, 16) * 28)
            c.vline(jx, top, bottom - 1, "P")
            c.px(jx + 1, top, "p")
        for nx in (7, 23):
            if mix(seed, b, nx, 17) < 0.6:
                c.px(nx, top + 2, "P")
    return c


def apron(seed):
    """The concrete of a quay's edge, 40 wide: the steel coping, then concrete,
    an expansion joint on its left."""
    c = Canvas(40, 22, "h")
    c.hline(0, 39, 0, "W")
    c.hline(0, 39, 1, "w")
    c.hline(0, 39, 2, "H")
    c.hline(0, 39, 3, "G")
    for x in range(4, 40, 9):
        c.px(x, 1, "N")
    speckle(c, seed, 4, 22, ("g", "H"), 0.07)
    c.vline(0, 3, 21, "G")
    c.vline(1, 4, 21, "H")
    if mix(seed, 1) < 0.5:
        crack(c, seed, 4, 21)
    if mix(seed, 2) < 0.4:
        stain(c, seed, 6 + int(mix(seed, 3) * 26), 10 + int(mix(seed, 4) * 8), 4, 2)
    return c


def meadow(seed):
    """The grass by the railway, 32 by 16 and seamless: uneven sward in two
    greens, with clumps of longer blades, each lit at the tip and dark at the
    root."""
    c = Canvas(32, 16, "l")
    for p in range(4):
        cx, cy = mix(seed, p, 141) * 32, mix(seed, p, 142) * 16
        rx, ry = 6 + mix(seed, p, 143) * 8, 3 + mix(seed, p, 144) * 3
        key, most = (("L", 0.3), ("L", 0.2), ("M", 0.12), ("L", 0.12))[p]
        for y in range(16):
            for x in range(32):
                dx = min(abs(x - cx), 32 - abs(x - cx)) / rx
                dy = min(abs(y - cy), 16 - abs(y - cy)) / ry
                d = dx * dx + dy * dy + (mix(seed, x, y, p, 145) - 0.5) * 0.5
                if d < 1 and dither(x, y, most * (1 - d) + 0.04):
                    c.g[y][x] = key
    for b in range(5):
        x, y = int(mix(seed, b, 146) * 32), int(mix(seed, b, 147) * 16)
        lit = "n" if mix(seed, b, 148) < 0.4 else "L"
        for dx, dy, key in ((0, 2, "M"), (1, 2, "M"), (0, 1, "L"), (1, 0, lit), (-1, 0, "L")):
            c.g[(y + dy) % 16][(x + dx) % 32] = key
    return c


def tuft(seed):
    """A tuft of long grass, its foot at the bottom: 9 by 7."""
    c = Canvas(9, 7)
    for b in range(6):
        foot = 2.5 + b * 0.8
        lean = (b - 2.5) * 0.8 + (mix(seed, b, 151) - 0.5)
        high = 3 + int(mix(seed, b, 152) * 3.4)
        c.line(foot, 6, foot + lean, 6 - high, "L")
        c.px(foot + lean, 6 - high, "n" if b % 2 == 0 else "L")
        c.px(foot, 6, "M")
    return c


def flowers(seed, petal, heart):
    """Wild flowers in the grass, a few heads on short stems: 12 by 7."""
    c = Canvas(12, 7)
    for f in range(5):
        x = 1 + f * 2.2 + mix(seed, f, 161)
        y = 1 + int(mix(seed, f, 162) * 4)
        c.px(x, y + 1, "L")
        c.px(x, y + 2, "M")
        c.px(x, y, petal)
        if f % 2 == 0:
            c.px(x + 1, y, heart)
            c.px(x, y - 1, petal)
    return c


def bush(seed):
    """A leafy bush along the fence, lit from the top left: 18 by 13. Three
    crowns, ragged at the edge, with sprays of lit leaves."""
    c = Canvas(18, 13)
    ramp = ("M", "l", "l", "L", "L", "L")
    ball(c, 5.0, 8.2, 4.6, 4.0, ramp)
    ball(c, 13.0, 8.4, 4.4, 3.8, ramp)
    ball(c, 8.0 + mix(seed, 171) * 2, 5.6, 5.0, 4.8, ramp)
    # Leaves breaking the outline, and hollows between them.
    for x in range(18):
        for y in range(13):
            edge = c.filled(x, y) and not (c.filled(x - 1, y) and c.filled(x + 1, y) and c.filled(x, y - 1))
            if edge and mix(seed, x, y, 172) < 0.35:
                c.px(x, y, ".")
    for k in range(9):
        x, y = int(2 + mix(seed, k, 173) * 14), int(4 + mix(seed, k, 174) * 8)
        c.put(x, y, "M")
        c.put(x + 1, y, "l")
    for k in range(12):
        x, y = int(1 + mix(seed, k, 175) * 13), int(1 + mix(seed, k, 176) * 7)
        if c.get(x, y) == "L":
            c.px(x, y, "n")
            c.put(x + 1, y, "n" if k % 3 == 0 else "L")
    c.hline(4, 14, 12, "M")
    return c


def gorse(seed):
    """A gorse bush from above, lit from the top left, in yellow flower."""
    rx, ry = 5 + mix(seed, 51) * 2, 3.5 + mix(seed, 52) * 1.5
    c = Canvas(16, 11)
    ball(c, 8, 5.5, rx, ry, ("M", "M", "l", "l", "l", "L"))
    for f in range(10 + int(mix(seed, 53) * 5)):
        x, y = 1 + mix(seed, f, 54) * (c.w - 2), 1 + mix(seed, f, 55) * (c.h - 2)
        if c.get(int(x), int(y)) in ("l", "L"):
            c.px(x, y, "j" if mix(seed, f, 56) < 0.7 else "J")
    return c


def speckle(c, seed, y0, y1, keys, share):
    """Clusters of two or three pixels of other shades, never lone specks."""
    for y in range(y0, y1):
        for x in range(c.w):
            if mix(seed, x, y, 21) < share / 3:
                k = keys[int(mix(seed, x, y, 22) * len(keys))]
                c.px(x, y, k)
                c.px(x + 1, y, k)
                if mix(seed, x, y, 23) < 0.5:
                    c.px(x, y + 1, k)


def crack(c, seed, y0, y1):
    x = 4 + mix(seed, 31) * (c.w - 8)
    y = y0 + 1
    while y < y1:
        c.px(x, y, "G")
        x += (mix(seed, y, 32) - 0.5) * 2.2
        x = max(2, min(c.w - 3, x))
        y += 1


def stain(c, seed, x, y, rx, ry):
    for yy in range(y - ry, y + ry + 1):
        for xx in range(x - rx, x + rx + 1):
            dx, dy = (xx - x) / rx, (yy - y) / ry
            d = dx * dx + dy * dy + (mix(seed, xx, yy, 33) - 0.5) * 0.5
            if d < 0.45:
                c.put(xx, yy, "G")
            elif d < 1.0 and dither(xx, yy, 0.5):
                c.put(xx, yy, "G")


# ---------------------------------------------------------------- helpers

def box(c, x, y, w, h, mid, lit=None, dark=None):
    """A filled box, its top and left edge lit and its bottom and right dark."""
    lit = lit or LIGHTER.get(mid, mid)
    dark = dark or DARKER.get(mid, mid)
    c.rect(x, y, w, h, mid)
    c.hline(x, x + w - 1, y, lit)
    c.vline(x, y, y + h - 1, lit)
    c.hline(x + 1, x + w - 1, y + h - 1, dark)
    c.vline(x + w - 1, y + 1, y + h - 1, dark)


def ball(c, cx, cy, rx, ry, ramp):
    """A shaded round thing, ramp dark to light."""
    for y in range(c.h):
        for x in range(c.w):
            nx, ny = (x + 0.5 - cx) / rx, (y + 0.5 - cy) / ry
            d2 = nx * nx + ny * ny
            if d2 > 1:
                continue
            nz = math.sqrt(max(0.0, 1 - d2))
            i = nx * L[0] + ny * L[1] + nz * L[2]
            k = min(len(ramp) - 1, max(0, int((i + 0.15) / 1.15 * len(ramp))))
            c.px(x, y, ramp[k])


def glyph(c, x, y, ch, k):
    """A 3 by 5 letter."""
    font = {"A": ["010", "101", "111", "101", "101"], "B": ["110", "101", "110", "101", "110"]}
    for r, row in enumerate(font[ch]):
        for i, bit in enumerate(row):
            if bit == "1":
                c.px(x + i, y + r, k)


# ---------------------------------------------------------------- the pier

def boat():
    """The fishing boat from above, bow to the left, 58 by 18. The yellow mark
    on the lower rail at 32 is its fuel point."""
    c = Canvas(58, 18)
    hull = [(0, 9), (3, 5.5), (8, 2.5), (15, 0.6), (55, 0.4), (57.6, 2), (57.6, 16), (55, 17.6), (15, 17.4), (8, 15.5), (3, 12.5)]
    c.poly(hull, "r")
    deck = [(4.5, 9), (7, 6.5), (11, 4.2), (17, 2.6), (55, 2.6), (55.6, 3.4), (55.6, 14.6), (55, 15.4), (17, 15.4), (11, 13.8), (7, 11.5)]
    inner = Canvas(58, 18)
    inner.poly(deck, "p")
    for y in range(18):
        for x in range(58):
            if inner.get(x, y) == "p":
                k = "p"
                if (y - 3) % 3 == 0:
                    k = "P"
                elif (y - 3) % 3 == 1 and mix(x // 3, y, 41) < 0.35:
                    k = "q"
                c.px(x, y, k)
    # The rail: lit on its upper edge, in shadow on its lower.
    for y in range(18):
        for x in range(58):
            if c.get(x, y) == "r":
                c.px(x, y, "E" if y < 9 else "R")
    for y in range(18):
        for x in range(58):
            if c.get(x, y) in "ER" and (not c.filled(x, y - 1) or not c.filled(x - 1, y)) and y < 9:
                c.px(x, y, "E")
            if c.get(x, y) == "R" and (y >= 16):
                c.px(x, y, "R")
    c.vline(57, 2, 16, "R")
    # A windlass and anchor on the foredeck.
    box(c, 8, 7, 4, 4, "m", "N", "M")
    c.px(5, 9, "M")
    # The fish hold's hatch.
    box(c, 17, 5, 9, 8, "M", "m", "k")
    c.hline(18, 24, 9, "K")
    # The wheelhouse: roof lit, windows forward, its shadow aft.
    c.rect(30, 4, 14, 10, "H")
    c.rect(29, 3, 14, 10, "w")
    c.hline(29, 42, 3, "W")
    c.vline(29, 3, 12, "W")
    c.rect(31, 5, 10, 6, "W")
    c.vline(29, 5, 10, "K")
    for y in (5, 7, 9):
        c.px(29, y, "e")
    c.px(36, 7, "N")
    c.px(37, 7, "m")
    # The net drum aft, its net green, its floats yellow.
    c.rect(47, 4, 6, 10, "l")
    for y in range(4, 14):
        for x in range(47, 53):
            if (x + y) % 3 == 0:
                c.px(x, y, "L")
    c.vline(47, 4, 13, "n")
    c.hline(46, 53, 3, "N")
    c.hline(46, 53, 14, "M")
    for y in (6, 10):
        c.px(50, y, "j")
    # Coils of rope by the rail, and the fuel point.
    c.px(14, 4, "T")
    c.px(15, 4, "q")
    c.px(44, 14, "T")
    c.hline(32, 33, 16, "j")
    return c


def bollard():
    c = Canvas(6, 6)
    ball(c, 3, 3, 3, 3, "MmNH")
    c.px(3, 3, "M")
    return c


def fender():
    """A tyre hung on the quay's edge as a fender."""
    c = Canvas(8, 5)
    c.ellipse(4, 2.5, 4, 2.5, "k")
    c.ellipse(4, 2.5, 3, 1.6, "K")
    c.hline(2, 5, 1, "M")
    c.hline(3, 4, 2, "k")
    return c


def pump():
    """The fuel pump: a yellow cabinet, its dial, the hose on its hook."""
    c = Canvas(10, 14)
    box(c, 1, 0, 8, 13, "j", "j", "J")
    c.hline(2, 7, 0, "E") if False else None
    c.rect(2, 2, 6, 4, "K")
    c.hline(3, 6, 3, "L")
    c.hline(3, 5, 4, "n")
    c.vline(1, 0, 12, "j")
    c.hline(1, 8, 0, "j")
    c.rect(2, 7, 6, 1, "J")
    c.rect(3, 9, 4, 2, "W")
    c.hline(3, 6, 10, "H")
    c.vline(9, 6, 9, "m")
    c.px(9, 5, "N")
    c.hline(0, 9, 13, "M")
    return c


def nozzle():
    c = Canvas(4, 4)
    c.rows_from = None
    for y, row in enumerate([".mm.", "mNNm", ".mN.", "..N."]):
        for x, k in enumerate(row):
            c.px(x, y, k) if k != "." else None
    return c


def shed():
    """The chandler's shed: its red tin roof from above, its plank front with
    the door and a window. 66 by 27; the shed's own rect starts at 2, 4."""
    c = Canvas(66, 27)
    # The roof: a ridge along it, lit above and shaded below, ribbed.
    for y in range(0, 13):
        for x in range(1, 65):
            k = "E" if y < 5 else "r" if y < 10 else "R"
            if x % 4 == 0 and y not in (5,):
                k = DARKER.get(k, k)
            c.px(x, y, k)
    c.hline(1, 64, 5, "E")
    c.hline(1, 64, 0, "E")
    c.hline(0, 65, 12, "k")
    c.vline(0, 0, 12, "R")
    c.vline(65, 0, 12, "k")
    # The front: vertical planks.
    for y in range(13, 26):
        for x in range(2, 64):
            k = "P" if x % 5 == 0 else ("p" if mix(x // 5, 3) < 0.6 else "q" if y == 13 else "p")
            c.px(x, y, k)
    c.hline(2, 63, 13, "P")
    # The door, open on a dark inside with shelves.
    c.rect(26, 16, 14, 10, "k")
    c.rect(27, 17, 12, 9, "K")
    c.hline(27, 38, 19, "P")
    c.hline(27, 38, 22, "P")
    for x in (28, 31, 34):
        c.px(x, 18, "T")
        c.px(x + 1, 21, "e")
    c.vline(25, 15, 25, "q")
    c.vline(40, 15, 25, "P")
    c.hline(25, 40, 15, "q")
    # A sign over the door, and a lamp.
    c.rect(28, 13, 10, 2, "j")
    c.hline(29, 36, 14, "J")
    # A window with its frame.
    c.rect(48, 16, 11, 6, "W")
    c.rect(49, 17, 9, 4, "e")
    c.rect(49, 17, 4, 2, "f")
    c.vline(53, 17, 20, "W")
    c.rect(8, 16, 8, 5, "W")
    c.rect(9, 17, 6, 3, "d")
    c.px(9, 17, "f")
    c.hline(2, 63, 26, "M")
    return c


def bin_():
    """A galvanised bin in front of the shed."""
    c = Canvas(13, 8)
    c.rect(0, 0, 13, 8, "m")
    c.hline(0, 12, 0, "N")
    c.rect(1, 1, 11, 3, "M")
    c.hline(0, 12, 4, "N")
    c.hline(0, 12, 5, "m")
    c.hline(0, 12, 7, "M")
    c.vline(12, 1, 7, "M")
    c.vline(0, 1, 7, "N")
    return c


def item_ice():
    c = Canvas(7, 5)
    box(c, 0, 0, 7, 5, "f", "W", "e")
    c.px(2, 2, "W")
    c.px(4, 3, "e")
    return c


def item_rope():
    c = Canvas(7, 7)
    ball(c, 3.5, 3.5, 3.5, 3.5, "qTT")
    c.ellipse(3.5, 3.5, 1.4, 1.4, "P")
    c.px(1, 2, "q")
    c.px(5, 4, "q")
    return c


def item_provisions():
    c = Canvas(7, 6)
    box(c, 0, 0, 7, 6, "q", "T", "p")
    c.hline(1, 5, 2, "p")
    c.vline(3, 0, 5, "P")
    return c


def drum(main, lit, dark):
    c = Canvas(6, 8)
    c.rect(0, 1, 6, 7, main)
    c.vline(0, 1, 7, lit)
    c.vline(5, 1, 7, dark)
    c.hline(0, 5, 3, dark)
    c.hline(0, 5, 6, dark)
    c.ellipse(3, 1, 3, 1.4, lit)
    c.px(2, 1, "M")
    c.hline(0, 5, 7, "k")
    return c


def crate():
    c = Canvas(9, 8)
    box(c, 0, 0, 9, 8, "p", "q", "P")
    c.line(1, 1, 7, 6, "P")
    c.hline(1, 7, 3, "q")
    return c


def lifebuoy():
    c = Canvas(7, 9)
    c.vline(3, 6, 8, "m")
    c.ellipse(3.5, 3.5, 3.5, 3.5, "W")
    c.ellipse(3.5, 3.5, 1.5, 1.5, ".")
    for x, y in ((0, 3), (1, 3), (5, 3), (6, 3), (3, 0), (3, 1), (3, 5), (3, 6)):
        c.px(x, y, "r")
    return c


def lamp():
    """A lamp post, seen from the side: its foot is the origin."""
    c = Canvas(7, 22)
    c.vline(3, 3, 20, "m")
    c.vline(2, 4, 20, "N")
    c.hline(2, 5, 2, "M")
    c.rect(4, 3, 3, 2, "M")
    c.hline(4, 6, 5, "j")
    c.hline(1, 5, 21, "M")
    return c


def nets():
    c = Canvas(14, 7)
    c.ellipse(7, 3.5, 7, 3.5, "l")
    for y in range(7):
        for x in range(14):
            if c.get(x, y) == "l" and (x + 2 * y) % 4 == 0:
                c.px(x, y, "L")
    for x, y in ((3, 2), (7, 1), (10, 3), (5, 4), (9, 5)):
        c.px(x, y, "j")
    c.hline(2, 11, 0, "L")
    return c


def ripples():
    """A ripple on the water, in four frames as it rises and fades."""
    frames = []
    for k in range(4):
        c = Canvas(8, 2)
        if k == 0:
            c.hline(3, 4, 1, "e")
        elif k == 1:
            c.hline(2, 5, 1, "e")
            c.hline(3, 4, 0, "f")
        elif k == 2:
            c.hline(1, 6, 1, "e")
            c.hline(2, 5, 0, "f")
        else:
            c.hline(0, 2, 1, "e")
            c.hline(5, 7, 1, "e")
        frames.append(c)
    return frames


# ---------------------------------------------------------------- the quay

def coaster():
    """The coaster from the side, bow left: 128 by 45, its middle at 64, 34.
    Its red hull, the dark boot-top at the waterline, the hatch, the bridge and
    funnel aft."""
    c = Canvas(128, 45)
    ox, oy = 64, 34

    def P(x, y):
        return (x + ox, y + oy)

    hull = [P(-64, -11), P(-58, -9), P(60, -9), P(61, -8), P(57, 10), P(-50, 10), P(-57, 6)]
    c.poly(hull, "r")
    for y in range(45):
        for x in range(128):
            if c.get(x, y) == "r":
                ly = y - oy
                k = "r"
                if ly <= -7:
                    k = "E"
                elif ly >= 4:
                    k = "k" if ly >= 8 else "K"
                elif ly >= 2:
                    k = "R"
                c.px(x, y, k)
    # Plating seams, portholes aft, the hawse pipe forward.
    for lx in range(-44, 56, 14):
        for ly in range(-6, 2):
            x, y = P(lx, ly)
            if c.get(x, y) == "r":
                c.px(x, y, "R")
    for lx in (38, 43, 48, 53):
        x, y = P(lx, -3)
        c.px(x, y, "W")
    x, y = P(-55, -6)
    c.rect(x, y, 3, 2, "k")
    c.px(x + 1, y + 2, "R")
    # Draught marks at bow and stern.
    for ly in (1, 3, 5):
        for lx in (-53, 52):
            x, y = P(lx, ly)
            c.px(x, y, "W")
    # The rail along the deck, its stanchions.
    for lx in range(-62, 60):
        x, y = P(lx, -10 if lx > -58 else -12 + (lx + 64) // 3)
        c.px(x, y, "W")
    for lx in range(-56, 58, 5):
        x, y = P(lx, -11)
        c.px(x, y, "H")
    # The hatch coaming, green.
    x, y = P(-52, -13)
    box(c, x, y, 74, 4, "L", "n", "l")
    # Foremast.
    x, y = P(-58, -24)
    c.vline(x, y, y + 13, "N")
    c.hline(x - 2, x + 2, y + 3, "m")
    c.px(x, y - 1, "W")
    # The bridge: two decks of windows, the wheelhouse on top with its wings.
    x, y = P(34, -24)
    c.rect(x, y, 22, 15, "w")
    c.vline(x + 21, y, y + 14, "H")
    c.hline(x, x + 21, y, "W")
    c.vline(x, y, y + 14, "W")
    c.hline(x - 2, x + 23, y + 3, "W")
    c.rect(x - 2, y + 4, 26, 1, "H")
    for k in range(10):
        c.px(x + 1 + k * 2, y + 2, "K")
        c.px(x + 2 + k * 2, y + 2, "e")
    for k in range(5):
        c.px(x + 3 + k * 4, y + 8, "K")
        c.px(x + 3 + k * 4, y + 11, "K")
    c.px(x + 2, y + 8, "e")
    # Funnel, and a radar mast.
    x, y = P(44, -32)
    c.rect(x, y, 6, 8, "K")
    c.vline(x, y, y + 7, "B")
    c.rect(x, y + 3, 6, 2, "j")
    c.hline(x, x + 5, y, "k")
    x, y = P(38, -31)
    c.vline(x, y, y + 6, "N")
    c.hline(x - 2, x + 2, y + 1, "m")
    return c


def pallet(damaged):
    c = Canvas(10, 8)
    box(c, 0, 0, 10, 6, "q", "T", "p")
    c.hline(0, 9, 3, "p")
    c.vline(4, 0, 5, "P")
    c.vline(5, 0, 5, "T")
    if damaged:
        c.rect(0, 0, 4, 4, "r")
        c.px(0, 0, "E")
        c.line(1, 3, 3, 1, "R")
    c.hline(0, 9, 6, "p")
    c.hline(0, 9, 7, "P")
    for x in (2, 7):
        c.px(x, 7, "k")
    return c


# A hub's ring of eight pixels round its middle, clockwise from the top left.
RING = [(-1, -1), (0, -1), (1, -1), (1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0)]


def rolling(w, h, wheels, body):
    """A vehicle in eight frames, `w` by `h + 1`: its wheels, each `(cx, cy,
    r)` with a hub of three by three whose two lit bolts go round an eighth of
    a turn a frame, clockwise, and `body(c)` drawn over them on a `w` by `h`
    canvas. Frames 0 to 3 have the body down on its wheels and 4 to 7 the same
    turns with it a pixel up on its springs: frame `turn + 4 * up`. The row of
    headroom on top is the room the body rises into, so the origin is a row
    lower than the canvas."""
    frames = []
    for up in (0, 1):
        for turn in range(4):
            c = Canvas(w, h + 1)
            for cx, cy, r in wheels:
                c.ellipse(cx + 0.5, cy + 1.5, r + 0.1, r, "k")
                c.rect(cx - 1, cy, 3, 3, "M")
                # Two bolts opposite on the hub's ring, an eighth of a turn
                # on each frame, so the turn shows under the body too.
                for k in (turn, turn + 4):
                    bx, by = RING[k]
                    c.px(cx + bx, cy + 1 + by, "N")
            b = Canvas(w, h)
            body(b)
            c.blit(b, 0, 1 - up)
            frames.append(c)
    return frames


def forklift():
    """The forklift, facing right, without its mast and forks: 17 by 20 and a
    row over it, its point 8, 20 on the ground under its middle."""
    def body(c):
        # The body, its counterweight behind, and the exhaust over it.
        box(c, 0, 9, 17, 7, "j", "j", "J")
        c.rect(0, 10, 3, 6, "M")
        c.vline(0, 10, 15, "m")
        c.rect(5, 10, 6, 2, "K")
        c.hline(5, 10, 10, "k")
        c.rect(11, 12, 4, 2, "J")
        c.hline(1, 15, 16, "J")
        c.vline(0, 6, 9, "M")
        c.px(0, 5, "k")
        # Posts and the guard over the seat.
        c.vline(2, 1, 9, "M")
        c.vline(13, 1, 9, "M")
        c.rect(1, 0, 14, 2, "K")
        c.hline(1, 14, 0, "m")
        for x in (4, 7, 10):
            c.px(x, 1, "k")
        # The lamp on the front post.
        c.px(14, 4, "W")
    return rolling(17, 20, [(3, 17, 2.5), (13, 17, 2.5)], body)


# ---------------------------------------------------------------- the berth

BOX_LOOKS = [("e", "f", "d", "A"), ("L", "n", "l", "B")]


def container(row):
    """A box from above, 18 by 8: its corrugated roof, corner castings, the
    letter of its row."""
    mid, lit, dark, letter = BOX_LOOKS[row]
    c = Canvas(18, 8, mid)
    for x in range(1, 17):
        if x % 2 == 0:
            c.vline(x, 1, 6, dark if x % 4 == 0 else mid)
    c.hline(0, 17, 0, lit)
    c.vline(0, 0, 7, lit)
    c.hline(1, 17, 7, dark)
    c.vline(17, 1, 7, dark)
    c.rect(12, 1, 5, 6, mid)
    glyph(c, 13, 1, letter, "W")
    for x, y in ((0, 0), (17, 0), (0, 7), (17, 7)):
        c.px(x, y, "k")
    return c


def reefer_end():
    """A reefer's white machinery end, laid over the box's left end."""
    c = Canvas(5, 8, "w")
    c.hline(0, 4, 0, "W")
    c.vline(0, 0, 7, "W")
    c.hline(0, 4, 7, "H")
    c.vline(4, 0, 7, "H")
    c.rect(1, 2, 3, 3, "M")
    c.hline(1, 3, 3, "N")
    return c


def leg():
    """One side of the crane's portal, a red box girder, 6 by 58: from the
    quay's rail down past the lane to the land rail, once the land is spread."""
    c = Canvas(6, 58)
    for y in range(58):
        c.px(0, y, "E")
        c.hline(1, 3, y, "r")
        c.px(4, y, "R")
        c.px(5, y, "k")
    for y in range(4, 58, 9):
        c.hline(1, 4, y, "R")
        c.hline(1, 3, y + 1, "E")
    c.hline(0, 5, 0, "E")
    return c


def sill():
    """The beam a portal leg stands on, along a rail, with its wheels."""
    c = Canvas(32, 5)
    box(c, 2, 0, 28, 4, "m", "N", "M")
    for x in (0, 4, 24, 28):
        c.rect(x, 3, 4, 2, "k")
        c.px(x + 1, 3, "M")
    return c


def boom():
    """A length of the crane's boom from above, 12 by 12: two chords and the
    lacing between, open to what is below."""
    c = Canvas(12, 12)
    for y in range(12):
        c.px(0, y, "E")
        c.px(1, y, "r")
        c.px(10, y, "r")
        c.px(11, y, "R")
    c.hline(0, 11, 0, "R")
    c.hline(1, 10, 1, "r") if False else None
    c.line(2, 1, 9, 10, "r")
    c.line(2, 2, 9, 11, "R")
    return c


def boom_tip():
    c = Canvas(12, 8)
    c.poly([(0, 8), (0, 3), (3, 0), (9, 0), (12, 3), (12, 8)], "r")
    c.rect(2, 3, 8, 5, ".")
    c.hline(1, 10, 0, "E")
    c.vline(0, 3, 7, "E")
    c.vline(11, 3, 7, "R")
    c.rect(4, 1, 4, 2, "N")
    c.hline(4, 7, 2, "M")
    return c


def crane_house():
    """The machinery house on the boom's back end."""
    c = Canvas(18, 12)
    box(c, 0, 0, 18, 12, "w", "W", "H")
    c.hline(1, 16, 4, "r")
    c.hline(1, 16, 5, "R")
    for x in range(3, 15, 3):
        c.vline(x, 7, 9, "N")
    return c


def crane_cab():
    c = Canvas(10, 9)
    box(c, 0, 0, 10, 9, "w", "W", "H")
    c.rect(1, 1, 8, 4, "K")
    c.rect(2, 2, 3, 2, "e")
    c.px(2, 2, "f")
    return c


def trolley():
    c = Canvas(14, 8)
    box(c, 1, 1, 12, 6, "j", "j", "J")
    c.rect(4, 2, 6, 4, "J")
    c.rect(5, 3, 4, 2, "N")
    for x, y in ((0, 0), (12, 0), (0, 6), (12, 6)):
        c.rect(x, y, 2, 2, "k")
    return c


def tractor():
    """The yard tractor and its trailer, facing right: 31 by 14 and a row over
    it, its point 12, 10 on the trailer's middle."""
    def body(c):
        box(c, 1, 6, 22, 5, "M", "m", "k")
        c.hline(2, 21, 7, "m")
        for x in range(4, 22, 4):
            c.px(x, 8, "K")
        c.px(1, 8, "E")
        # The fifth wheel and the cab.
        c.rect(20, 7, 3, 3, "K")
        box(c, 22, 0, 9, 11, "j", "j", "J")
        c.hline(23, 29, 0, "j")
        c.rect(26, 2, 4, 4, "K")
        c.px(28, 2, "e")
        c.px(29, 3, "e")
        c.rect(22, 7, 9, 1, "J")
        c.vline(23, 2, 6, "m")
        c.px(23, 1, "M")
        c.px(30, 8, "W")
    return rolling(31, 14, [(5, 11, 2.5), (19, 11, 2.5), (26, 11, 2.5)], body)


def truck():
    """A road truck and its skeletal trailer, facing right: 42 by 16 and a row
    over it, its point 16, 12 on the trailer's middle, where a box sits."""
    def body(c):
        # The trailer's frame: a spine and the twist locks a box sits on.
        box(c, 0, 9, 30, 3, "M", "m", "k")
        c.hline(1, 28, 10, "K")
        for x in (1, 28):
            c.rect(x, 8, 2, 1, "j")
        c.px(0, 10, "E")
        # The tractor unit: fifth wheel, sleeper and cab.
        c.rect(26, 8, 4, 2, "K")
        box(c, 29, 2, 6, 10, "R", "r", "k")
        box(c, 34, 0, 8, 12, "r", "E", "R")
        c.hline(35, 40, 0, "E")
        c.rect(37, 2, 4, 4, "K")
        c.px(39, 2, "w")
        c.px(40, 3, "w")
        c.vline(30, 0, 2, "M")
        c.rect(34, 9, 8, 1, "R")
        c.rect(40, 10, 2, 2, "j")
    return rolling(42, 16, [(4, 13, 2.5), (9, 13, 2.5), (26, 13, 2.5), (33, 13, 2.5), (38, 13, 2.5)], body)


def stacker():
    """The reach stacker, facing right: 34 by 22 and a row over it, its point
    17, 18 on the ground under its middle. A long body, the cab toward the
    back, the boom raised forward to the spreader over the front."""
    def body(c):
        box(c, 1, 12, 32, 6, "j", "j", "J")
        c.rect(1, 13, 5, 5, "M")
        c.vline(1, 13, 17, "m")
        c.hline(7, 30, 17, "J")
        for x in range(8, 30, 5):
            c.px(x, 15, "J")
        # The exhaust behind the cab.
        c.vline(6, 6, 11, "M")
        c.px(6, 5, "k")
        # The cab.
        box(c, 8, 4, 8, 9, "j", "j", "J")
        c.rect(10, 6, 5, 4, "K")
        c.px(13, 6, "w")
        # The boom, rising from the back to the spreader.
        for i in range(22):
            x = 4 + i
            y = 10 - i * 7 // 22
            c.rect(x, y, 2, 2, "M")
            c.px(x, y, "m")
        c.rect(25, 2, 3, 2, "K")
        c.rect(19, 0, 15, 2, "j")
        c.hline(19, 33, 0, "W")
        c.px(19, 1, "J")
        c.px(33, 1, "J")
        c.px(32, 13, "W")
    return rolling(34, 22, [(6, 18, 3), (12, 18, 3), (24, 18, 3), (29, 18, 3)], body)


# How a turned wheel's lit pixel and an engine's rod stand in each of a rail
# vehicle's four frames, a quarter turn on each.
QUARTERS = ((0, -1), (1, 0), (0, 1), (-1, 0))


def bogies(c, y, turn, centers=(3, 7, 18, 22)):
    """A wagon's small wheels at height `y`, their lit spoke turned round, and
    the frames that hold them."""
    dx, dy = QUARTERS[turn]
    for cx in centers:
        c.ellipse(cx + 0.5, y + 0.5, 1.9, 1.9, "k")
        c.px(cx, y, "m")
        c.px(cx + dx, y + dy, "N")
    for x in range(0, len(centers), 2):
        c.hline(centers[x], centers[x + 1], y - 2, "M")


def underframe(c, y, mid="m", lit="N", dark="M"):
    """A wagon's frame, with a truss rod slung under it and its buffers."""
    box(c, 1, y, 24, 2, mid, lit, dark)
    c.hline(10, 15, y + 3, "M")
    c.px(9, y + 2, "M")
    c.px(16, y + 2, "M")
    for x in (0, 25):
        c.rect(x, y, 1, 2, "H")


def loco(turn):
    """A diesel locomotive, facing right: 30 by 16, its point 15, 15 on the
    rail under its middle. A long hood, the cab at the front."""
    c = Canvas(30, 16)
    dx, dy = QUARTERS[turn]
    for cx in (4, 9, 20, 25):
        c.ellipse(cx + 0.5, 13.5, 2.4, 2.4, "k")
        c.px(cx, 13, "M")
        c.px(cx + dx, 13 + dy, "N")
    box(c, 1, 9, 28, 3, "M", "m", "k")
    # The bogies' frames and the fuel tank between them.
    c.hline(3, 10, 12, "M")
    c.hline(19, 26, 12, "M")
    c.rect(13, 12, 4, 2, "K")
    c.hline(13, 16, 12, "m")
    for x in (0, 29):
        c.rect(x, 9, 1, 2, "H")
    # The hood, in the line's blue with a yellow stripe, its grilles and fan.
    box(c, 2, 3, 19, 6, "b", "e", "B")
    c.hline(2, 19, 7, "j")
    for x in range(4, 18, 5):
        c.rect(x, 4, 3, 2, "B")
        c.hline(x, x + 2, 5, "K")
    c.hline(5, 9, 2, "M")
    c.hline(6, 8, 1, "m")
    c.rect(14, 1, 2, 2, "M")
    c.px(14, 1, "m")
    # The handrail along it.
    c.hline(3, 19, 8, "H")
    # The cab: a pale roof, its windows, the stripe on round the nose.
    box(c, 20, 1, 8, 8, "b", "e", "B")
    c.hline(20, 28, 0, "w")
    c.hline(20, 28, 1, "H")
    c.rect(21, 3, 2, 3, "K")
    c.rect(24, 3, 3, 3, "K")
    c.px(21, 3, "e")
    c.px(24, 3, "f")
    c.px(25, 3, "e")
    c.hline(20, 27, 7, "j")
    c.px(28, 8, "W")
    c.px(28, 7, "j")
    return c


def tank_engine(turn):
    """The shunting yard's steam tank engine, facing right: 28 by 18, its
    point 14, 17 on the rail under its middle. The cab at the back, green
    side tanks, the smokebox and chimney at the front; its wheels and their
    rod a quarter turn on each frame."""
    c = Canvas(28, 18)
    dx, dy = QUARTERS[turn]
    # Three coupled wheels, red spokes, and their rod going round.
    for cx in (7, 13, 19):
        c.ellipse(cx + 0.5, 14.5, 2.9, 2.9, "k")
        c.ellipse(cx + 0.5, 14.5, 1.9, 1.9, "R")
        c.px(cx - dx, 14 - dy, "r")
        c.px(cx, 14, "M")
    c.hline(7 + dx, 19 + dx, 14 + dy, "H")
    for cx in (7, 13, 19):
        c.px(cx + dx, 14 + dy, "W")
    # The cylinder, its piston rod in and out.
    box(c, 22, 12, 4, 3, "m", "N", "M")
    c.hline(20 + dx, 22, 13, "H")
    # The frame, lined red, and its buffer beams.
    box(c, 1, 10, 26, 2, "M", "m", "k")
    c.hline(4, 21, 11, "R")
    c.rect(0, 9, 2, 3, "r")
    c.rect(26, 9, 2, 3, "r")
    c.px(0, 10, "H")
    c.px(27, 10, "H")
    # The boiler, its bands, the side tank over it lined in yellow.
    box(c, 10, 3, 13, 4, "M", "m", "k")
    c.vline(13, 3, 4, "J")
    c.vline(19, 3, 4, "J")
    box(c, 9, 5, 13, 5, "L", "n", "l")
    c.hline(10, 20, 6, "j")
    c.hline(10, 20, 8, "j")
    c.px(10, 7, "j")
    c.px(20, 7, "j")
    c.rect(14, 7, 3, 1, "J")
    # The smokebox with its door, and the lamp over the beam.
    box(c, 22, 3, 4, 7, "M", "m", "k")
    c.px(25, 6, "H")
    c.px(26, 8, "W")
    # The chimney with its lip, the brass dome, the whistle.
    c.rect(22, 1, 3, 2, "M")
    c.px(22, 1, "m")
    c.hline(21, 25, 0, "m")
    c.rect(15, 1, 3, 2, "J")
    c.hline(15, 16, 1, "j")
    c.px(11, 2, "j")
    # The bunker behind the cab, coal heaped in it.
    box(c, 0, 5, 4, 5, "L", "n", "l")
    c.hline(0, 2, 4, "k")
    c.px(1, 3, "k")
    c.px(1, 4, "m")
    # The cab: its roof, its opening, lined.
    box(c, 3, 1, 6, 9, "L", "n", "l")
    c.hline(2, 9, 0, "M")
    c.hline(2, 8, 1, "m")
    c.rect(4, 3, 4, 3, "K")
    c.px(7, 3, "w")
    c.hline(4, 7, 8, "j")
    return c


def van(turn):
    """A closed van, bound elsewhere: 26 by 15, its point 13, 14 on the rail
    under its middle."""
    c = Canvas(26, 15)
    bogies(c, 12, turn)
    underframe(c, 8)
    # Its planked body in oxide red, iron straps, a sliding door on its rail.
    box(c, 2, 1, 22, 7, "R", "r", "k")
    for x in (5, 8, 17, 20):
        c.vline(x, 2, 6, "P")
    for x in (3, 22):
        c.vline(x, 2, 6, "M")
    box(c, 10, 2, 6, 6, "r", "E", "R")
    c.line(11, 6, 14, 3, "R")
    c.hline(9, 17, 2, "M")
    c.px(14, 5, "w")
    # A number chalked by the door, and the curved roof.
    c.hline(5, 7, 5, "T")
    c.hline(18, 19, 5, "T")
    c.hline(2, 23, 0, "h")
    c.hline(4, 21, 0, "H")
    return c


def tank_wagon(turn):
    """A tank wagon, bound elsewhere: 26 by 15, its point 13, 14 on the rail
    under its middle."""
    c = Canvas(26, 15)
    bogies(c, 12, turn)
    underframe(c, 8)
    # The pale barrel on its cradles, shaded round, with a warning band.
    for y, key in ((1, "w"), (2, "W"), (3, "w"), (4, "w"), (5, "H"), (6, "N"), (7, "m")):
        inset = {1: 4, 2: 3, 7: 4}.get(y, 2)
        c.hline(inset, 25 - inset, y, key)
    for x in (7, 18):
        c.vline(x, 1, 7, "N")
        c.px(x, 2, "H")
    c.hline(9, 16, 4, "r")
    c.hline(9, 16, 5, "R")
    # The filler dome, its ladder.
    c.rect(11, 0, 4, 1, "m")
    c.hline(11, 13, 0, "H")
    c.vline(21, 3, 7, "M")
    c.vline(23, 3, 7, "M")
    for y in (4, 6):
        c.px(22, y, "M")
    return c


def wagon(turn):
    """A flat wagon for one box, from the side: 26 by 9, its point 13, 8 on
    the rail under its middle. The deck's top is 6 above the rail."""
    c = Canvas(26, 9)
    bogies(c, 6, turn)
    underframe(c, 3)
    # The plank deck, and the pins a box locks onto.
    c.hline(1, 24, 2, "q")
    c.hline(1, 24, 3, "p")
    for x in range(4, 24, 4):
        c.px(x, 2, "p")
    for x in (2, 22):
        c.rect(x, 1, 2, 1, "j")
    return c


def buffer_stop():
    """A buffer stop, its face to the left: 9 by 11, its point 4, 9 on the
    rail. Old rails braced back, a red beam with a white band."""
    c = Canvas(9, 11)
    c.line(3, 2, 8, 9, "m")
    c.line(4, 2, 8, 8, "N")
    c.vline(3, 1, 9, "m")
    c.vline(2, 1, 9, "N")
    c.hline(1, 8, 10, "P")
    box(c, 0, 2, 3, 5, "r", "E", "R")
    c.hline(0, 2, 4, "W")
    return c


def ship(cls):
    """A box ship from above at heading 0, bow at +x: its deck, a hatch at each
    bay, the dark hull side to the south with its red boot-top."""
    hx, hy, bays, pitch, side, side_lit, boot = {
        "feeder": (110, 13, 6, 30, "B", "b", "r"),
        "panamax": (140, 14, 8, 30, "l", "L", "r"),
        "neo": (150, 16, 10, 22, "R", "r", "k"),
        "ulcv": (156, 18, 12, 18, "G", "g", "r"),
    }[cls]
    w, h = 2 * hx + 1, 2 * hy + 1
    c = Canvas(w, h)
    ox, oy = hx, hy

    def P(x, y):
        return (x + ox + 0.5, y + oy + 0.5)

    top, bot = -hy + 1, hy
    bow = []
    for i in range(9):
        t = i / 8
        bow.append(P(hx - 26 + 26 * math.sin(t * math.pi / 2), top + (0 - top) * (t ** 2.2)))
    bow2 = []
    for i in range(9):
        t = 1 - i / 8
        bow2.append(P(hx - 26 + 26 * math.sin(t * math.pi / 2), bot * (1 - t ** 2.2)))
    outline = [P(-hx, top), P(-hx + 3, top - 0.5)] + bow + bow2 + [P(-hx + 6, bot), P(-hx, bot - 4)]
    c.poly(outline, side)
    # Deck: everything but the south side and the boot-top.
    deck_rows = range(0, h)
    for y in deck_rows:
        ly = y - oy
        for x in range(w):
            if not c.filled(x, y):
                continue
            if ly >= bot - 1:
                c.px(x, y, boot if ly == bot - 1 else DARKER.get(boot, "k"))
            elif ly >= bot - 4:
                c.px(x, y, side)
            else:
                c.px(x, y, "m" if mix(x // 2, y, 51) < 0.06 else "M")
    # Shade the side: its top row lit.
    for x in range(w):
        y = oy + bot - 4
        if c.get(x, y) == side:
            c.px(x, y, side_lit)
    # The bulwark along the north edge, and round the bow.
    for x in range(w):
        for y in range(h):
            if c.filled(x, y):
                if y - oy < bot - 4:
                    c.px(x, y, "W")
                    if c.filled(x, y + 1) and y - oy + 1 < bot - 4:
                        c.px(x, y + 1, "H")
                break
    for y in range(h):
        for x in range(w - 1, -1, -1):
            if c.filled(x, y):
                if y - oy < bot - 4:
                    c.px(x, y, "w")
                break
    # Hatch covers, one at each bay.
    hw = min(pitch - 2, 24)
    for k in range(bays):
        mid = (k - (bays - 1) / 2) * pitch
        x0 = int(round(ox + mid - hw / 2))
        y0 = oy + top + 3
        hh = bot - 5 - (top + 3)
        box(c, x0, y0, hw, hh, "m", "N", "k")
        for x in range(x0 + 2, x0 + hw - 1, 4):
            c.vline(x, y0 + 1, y0 + hh - 2, "M")
        c.hline(x0 + 1, x0 + hw - 2, y0 + hh // 2, "M")
        # Lashing bridges between hatches.
        if k < bays - 1:
            c.vline(x0 + hw + (pitch - hw) // 2, y0, y0 + hh - 1, "N")
    # The breakwater forward and the forecastle with its winches and mast.
    last = (bays - 1) / 2 * pitch + hw / 2
    bx = int(ox + last + 5)
    for y in range(oy + top + 2, oy + bot - 4):
        c.px(bx, y, "w")
        c.px(bx + 1, y, "H")
    fx = bx + 8
    box(c, fx, oy - 4, 4, 4, "m", "N", "k")
    box(c, fx, oy + 2, 4, 4, "m", "N", "k")
    c.px(fx + 10, oy, "W")
    c.px(fx + 10, oy - 1, "N")
    # Mooring winches aft.
    first = -(bays - 1) / 2 * pitch - hw / 2
    ax = int(ox + first - 6)
    box(c, ax, oy + top + 3, 4, 4, "m", "N", "k")
    box(c, ax, oy + bot - 9, 4, 4, "m", "N", "k")
    return c


def bridge(funnel, band):
    """A ship's bridge and funnel, raised: 20 by 30, its foot 10, 27 on the
    deck's north edge."""
    c = Canvas(20, 30)
    # The block, its roof lit, its front in rows of windows.
    c.rect(1, 9, 18, 21, "w")
    c.hline(1, 18, 9, "W")
    c.hline(1, 18, 10, "W")
    c.vline(18, 9, 29, "H")
    c.hline(0, 19, 12, "W")
    c.hline(0, 19, 13, "K")
    for x in range(1, 19, 2):
        c.px(x, 13, "e")
    c.hline(0, 19, 14, "H")
    for y in (17, 21, 25):
        for x in range(3, 17, 3):
            c.px(x, y, "K")
    c.hline(1, 18, 29, "H")
    # Funnel and mast.
    c.rect(8, 2, 6, 8, funnel)
    c.vline(8, 2, 9, LIGHTER.get(funnel, funnel))
    c.vline(13, 2, 9, DARKER.get(funnel, funnel))
    c.hline(8, 13, 5, band)
    c.hline(8, 13, 2, "k")
    c.vline(4, 3, 9, "N")
    c.hline(2, 6, 4, "m")
    c.px(4, 2, "W")
    return c


# ---------------------------------------------------------------- deep water

def tug():
    """The tug from above, bow right: 22 by 12, its middle 10, 6."""
    c = Canvas(22, 12)
    hull = [(0.5, 1), (14, 0.5), (18, 2), (21.5, 6), (18, 10), (14, 11.5), (0.5, 11)]
    c.poly(hull, "k")
    inner = [(2, 2.5), (14, 2), (17, 3.3), (19.5, 6), (17, 8.7), (14, 10), (2, 9.5)]
    c.poly(inner, "r")
    for y in range(12):
        for x in range(22):
            if c.get(x, y) == "r":
                if y <= 3:
                    c.px(x, y, "E")
                elif y >= 8:
                    c.px(x, y, "R")
    c.rect(4, 4, 8, 4, "m")
    c.hline(4, 11, 4, "N")
    # The wheelhouse, and its windows forward.
    box(c, 9, 3, 7, 6, "w", "W", "H")
    c.vline(15, 4, 7, "K")
    c.px(15, 5, "e")
    c.px(11, 5, "N")
    # Towing hook aft, and the exhaust.
    c.rect(2, 5, 3, 2, "M")
    c.px(7, 4, "k")
    c.px(7, 7, "k")
    return c


def barge():
    """The bunker barge from above, bow right: 22 by 12, its middle 10, 6.
    A blunt dark hull with a yellow sheer line, two fuel tanks on deck, the
    hose reel forward and a small wheelhouse aft."""
    c = Canvas(22, 12)
    hull = [(0.5, 1), (17, 0.5), (20, 2), (21.5, 6), (20, 10), (17, 11.5), (0.5, 11)]
    c.poly(hull, "k")
    inner = [(1.5, 2), (17, 1.6), (19.3, 3), (20.3, 6), (19.3, 9), (17, 10.4), (1.5, 10)]
    c.poly(inner, "M")
    for y in range(12):
        for x in range(22):
            if c.get(x, y) == "M":
                if y <= 2:
                    c.px(x, y, "j")
                elif y >= 9:
                    c.px(x, y, "J")
                elif y == 3:
                    c.px(x, y, "m")
    # Two round tanks on deck, lit from the top left.
    for cx in (8, 13):
        c.ellipse(cx, 6, 2.4, 2.4, "m")
        c.px(cx - 1, 5, "N")
        c.px(cx - 1, 4, "H")
        c.px(cx + 1, 7, "K")
    c.hline(7, 14, 6, "K")
    # The hose reel at the bow, and the wheelhouse aft.
    c.rect(17, 5, 2, 2, "R")
    c.px(17, 5, "E")
    box(c, 2, 4, 4, 4, "w", "W", "H")
    c.px(5, 5, "e")
    return c


def buoy(ramp):
    c = Canvas(7, 9)
    dark, mid, lit = ramp
    c.ellipse(3.5, 6, 3.5, 2.8, dark)
    c.rect(1, 2, 5, 5, mid)
    c.vline(1, 2, 6, lit)
    c.vline(5, 2, 6, dark)
    c.hline(1, 5, 2, lit)
    c.vline(3, 0, 1, "k")
    c.px(3, 0, "W")
    c.hline(0, 6, 7, "f")
    return c


def lighthouse():
    """The light at the end of the breakwater: 14 by 36, its foot 7, 34."""
    c = Canvas(14, 36)
    c.ellipse(7, 32, 7, 3.6, "M")
    c.ellipse(7, 31.5, 6, 2.8, "m")
    c.hline(3, 10, 30, "N")
    for y in range(8, 31):
        half = 2.5 + (y - 8) * 0.07
        x0, x1 = int(round(7 - half)), int(round(7 + half)) - 1
        band = ((y - 8) // 6) % 2 == 1
        for x in range(x0, x1 + 1):
            k = ("r" if band else "w")
            if x == x0:
                k = "E" if band else "W"
            elif x == x1:
                k = "R" if band else "H"
            c.px(x, y, k)
    c.hline(2, 11, 7, "k")
    c.rect(4, 3, 6, 4, "j")
    c.vline(4, 3, 6, "W")
    c.rect(5, 4, 4, 2, "W")
    c.poly([(3.5, 3), (7, -0.2), (10.5, 3)], "R")
    c.px(7, 0, "k")
    return c


def pilot_hut():
    """The pilots' hut at the quay's east end: 16 by 15, its foot 8, 14."""
    c = Canvas(16, 15)
    c.poly([(0, 6), (8, 0), (16, 6)], "B")
    c.poly([(0, 6), (8, 0), (8, 6)], "b")
    c.hline(0, 15, 6, "K")
    c.rect(1, 7, 14, 7, "w")
    c.vline(1, 7, 13, "W")
    c.vline(14, 7, 13, "H")
    c.rect(3, 9, 4, 5, "K")
    c.rect(9, 8, 4, 3, "e")
    c.px(9, 8, "f")
    c.hline(0, 15, 14, "M")
    return c


# ---------------------------------------------------------------- the sheet

def build():
    sheet = Sheet("The port's scenery and ships, drawn by art/make_art.py.")
    looks = []

    def add(name, frames, **kw):
        frames = frames if isinstance(frames, list) else [frames]
        sheet.add(name, frames, **kw)
        looks.extend(frames)

    add("rock_big", [rock(24, 18, s) for s in (1, 2, 3)], origin=(12, 9), outline="k",
        comment="Breakwater boulders, broken into faces and wet at the foot.")
    add("rock_mid", [rock(16, 12, s) for s in (4, 5, 6)], origin=(8, 6), outline="k")
    add("rock_small", [rock(10, 8, s) for s in (7, 8, 9)], origin=(5, 4), outline="k")
    add("breakwater", breakwater(), origin=(14, 55), outline="k",
        comment="The breakwater from above: armour stone and its concrete crest, its root at the origin.")
    add("deck", [deck(s) for s in (1, 2, 3, 4)], comment="The pier's planks, 32 wide, from the water's edge to the yard.")
    add("apron", [apron(s) for s in (1, 2, 3)], comment="A concrete quay's edge, 40 wide, with its steel coping.")
    add("slab", [craft.concrete(s, k) for s, k in ((1, "plain"), (2, "plain"), (3, "plain"), (4, "crack"), (5, "stain"), (6, "drain"), (7, "patch"), (8, "weeds"))],
        comment="The yard's concrete, 32 by 16, seamless: three plain, cracked, stained, a drain, a patch, weeds.")
    add("asphalt", [craft.asphalt(s, k) for s, k in ((1, "plain"), (2, "plain"), (3, "worn"), (4, "tyres"), (5, "oil"))],
        comment="The box yard's asphalt, 32 by 16, seamless: two plain, worn, tyre marks, oil.")
    add("grit", [craft.grit(s) for s in (1, 2, 3)], comment="Specks over a road, 32 by 14.")
    add("slot_box", [craft.slot(20, 10, "j", "J", s) for s in (1, 2, 3)], origin=(10, 5), comment="Places painted on the ground: a box's in the yard, one in the lane, a pallet's.")
    add("slot_lane", [craft.slot(18, 10, "W", "H", s) for s in (4, 5, 6)], origin=(9, 5))
    add("slot_pallet", [craft.slot(14, 9, "j", "J", 7), craft.slot(14, 9, "W", "H", 8)], origin=(7, 4))
    add("puddle", [craft.puddle(s) for s in (1, 2)], origin=(11, 4), comment="A puddle standing on the concrete.")
    add("turf", [meadow(s) for s in (11, 12, 13, 14)], comment="The headland's grass, 32 by 16, seamless.")
    add("meadow", [meadow(s) for s in (1, 2, 3, 4)], comment="The grass by the railway, 32 by 16, seamless.")
    add("tuft", [tuft(s) for s in (1, 2, 3)], origin=(4, 6), comment="Long grass and wild flowers in it: daisies, buttercups, poppies, bluebells.")
    add("flowers", [flowers(1, "W", "j"), flowers(2, "j", "J"), flowers(3, "r", "R"), flowers(4, "e", "f")], origin=(6, 6))
    add("bush", [bush(s) for s in (1, 2, 3)], origin=(9, 12), comment="Bushes along the back fence.")
    add("gorse", [gorse(s) for s in (1, 2, 3)], origin=(8, 6), outline="k", comment="Gorse bushes on the headland.")
    add("ripple", ripples(), origin=(4, 1), comment="A ripple, rising and fading.")
    add("boat", boat(), origin=(28, 9), outline="k", rotsprite=64, comment="The fishing boat from above, bow to the left. The yellow mark is its fuel point.")
    add("bollard", bollard(), origin=(3, 3), outline="k", comment="A mooring bollard, from above.")
    add("fender", fender(), origin=(0, 2), comment="A tyre hung on the quay's edge.")
    add("pump", pump(), origin=(5, 13), outline="k", comment="The fuel pump in the yard, its hose on the hook.")
    add("shed", shed(), origin=(2, 4), outline="k", comment="The chandler's shed: its rect starts at the origin.")
    add("bin", bin_(), origin=(6, 4), outline="k", comment="A bin of stores in front of the shed.")
    add("ice", item_ice(), origin=(3, 2), outline="k")
    add("rope", item_rope(), origin=(3, 3), outline="k")
    add("provisions", item_provisions(), origin=(3, 3), outline="k")
    add("drum", [drum("r", "E", "R"), drum("b", "e", "B")], origin=(3, 7), outline="k", comment="Things about the yard.")
    add("crate", crate(), origin=(4, 7), outline="k")
    add("lifebuoy", lifebuoy(), origin=(3, 8), outline="k")
    add("lamp", lamp(), origin=(3, 21), outline="k")
    add("nets", nets(), origin=(7, 5), outline="k")
    add("coaster", coaster(), origin=(64, 34), outline="k", comment="The coaster from the side, bow left.")
    add("pallet", [pallet(False), pallet(True)], origin=(5, 8), outline="k", comment="A pallet of cargo; frame 1 is damaged.")
    add("forklift", forklift(), origin=(8, 20), outline="k",
        comment="The forklift facing right, without its mast and forks: frame turn + 4 * up, the wheels a quarter turn on\nand the body up a pixel on its springs.")
    add("box", [container(0), container(1)], origin=(9, 4), outline="k", comment="A box from above: frame 0 for row A, 1 for row B.")
    add("reefer_end", reefer_end(), origin=(0, 0))
    add("crane_leg", leg(), origin=(3, 0), outline="k", comment="The quay crane, in parts.")
    add("crane_sill", sill(), origin=(16, 2), outline="k")
    add("boom", boom(), origin=(6, 0))
    add("boom_tip", boom_tip(), origin=(6, 8), outline="k")
    add("crane_house", crane_house(), origin=(9, 6), outline="k")
    add("crane_cab", crane_cab(), origin=(5, 4), outline="k")
    add("trolley", trolley(), origin=(7, 4), outline="k")
    add("tractor", tractor(), origin=(12, 10), outline="k", comment="The yard tractor and its trailer, facing right, in the forklift's frames.")
    add("truck", truck(), origin=(16, 12), outline="k", comment="A road truck and trailer, facing right, in the forklift's frames.")
    add("stacker", stacker(), origin=(17, 18), outline="k", comment="The reach stacker, facing right, boom up, in the forklift's frames.")
    add("gate_booth", craft.gate_booth(), origin=(13, 20), outline="k", comment="The gate house by the road.")
    add("loco", [loco(t) for t in range(4)], origin=(15, 15), outline="k", comment="The freight train's engine, facing right. Rail vehicles' four frames turn their wheels a quarter on.")
    add("wagon", [wagon(t) for t in range(4)], origin=(13, 8), outline="k", comment="A flat wagon for one box.")
    add("tank_engine", [tank_engine(t) for t in range(4)], origin=(14, 17), outline="k", comment="The shunting yard's steam tank engine, facing right.")
    add("van", [van(t) for t in range(4)], origin=(13, 14), outline="k", comment="A closed van, bound elsewhere.")
    add("tank_wagon", [tank_wagon(t) for t in range(4)], origin=(13, 14), outline="k", comment="A tank wagon, bound elsewhere.")
    add("buffer_stop", buffer_stop(), origin=(4, 9), outline="k", comment="A buffer stop, its face to the left.")
    add("feeder", ship("feeder"), origin=(110, 13), outline="k", rotsprite=64, comment="Box ships from above, bow to the right.")
    add("panamax", ship("panamax"), origin=(140, 14), outline="k", rotsprite=64)
    add("neo", ship("neo"), origin=(150, 16), outline="k", rotsprite=64)
    add("ulcv", ship("ulcv"), origin=(156, 18), outline="k", rotsprite=64)
    add("bridge", [bridge("r", "W"), bridge("l", "W"), bridge("b", "j")], origin=(10, 27), outline="k",
        comment="A ship's bridge and funnel: feeder, Panamax, Neo-Panamax.")
    add("tug", tug(), origin=(10, 6), outline="k", comment="The tug from above, bow to the right.")
    add("barge", barge(), origin=(10, 6), outline="k", comment="The bunker barge from above, bow to the right.")
    add("buoy", [buoy(("l", "L", "n")), buoy(("R", "r", "E")), buoy(("J", "j", "W"))], origin=(3, 6), outline="k",
        comment="Channel buoys: green, red, yellow.")
    add("lighthouse", lighthouse(), origin=(7, 34), outline="k")
    add("pilot_hut", pilot_hut(), origin=(8, 14), outline="k")
    add("warehouse", craft.warehouse(), origin=(3, 3), outline="k", comment="The warehouse by the road: its rect starts at the origin.")
    add("cowl", craft.cowl(), origin=(3, 5), comment="A turning vent on its roof.")
    add("market", [craft.market(t) for t in range(3)], origin=(2, 1), outline="k", comment="The fish market's stall, its awning stirring.")
    add("coal_stage", craft.coal_stage(), origin=(4, 41), outline="k", comment="The shunting yard's coal stage and water crane.")
    add("water_crane", [craft.water_crane(False), craft.water_crane(True)], origin=(18, 38), outline="k")
    add("ferry", craft.ferry(), origin=(16, 43), outline="k", comment="The car ferry from above, bow up.")
    add("yacht", [craft.yacht("r", "E", "R"), craft.yacht("L", "n", "l"), craft.yacht("j", "W", "J"), craft.yacht("d", "e", "D")],
        origin=(6, 17), outline="k", comment="A yacht from above, bow up, one frame to each owner's paint.")
    add("launch", craft.launch(), origin=(9, 5), outline="k", comment="The launch, bow to the right.")
    add("mooring_buoy", craft.mooring_buoy(), origin=(3, 4), outline="k")
    add("stair", [craft.stair("m", "H", "M"), craft.stair("p", "T", "P")], origin=(6, 0), comment="A stair down a quay's face: iron, timber.")
    add("bench", craft.bench(), origin=(8, 8), outline="k", comment="Things about the yards: a bench, a reel of cable, a cone, lobster pots.")
    add("reel", craft.reel(), origin=(7, 14), outline="k")
    add("cone", craft.cone(), origin=(3, 7), outline="k")
    add("pots", [craft.pots(0), craft.pots(1)], origin=(8, 12), outline="k")
    add("gull_fly", craft.gull_fly(), origin=(5, 4), comment="Gulls: flying, standing, sitting on the water.")
    add("gull_stand", craft.gull_stand(), origin=(4, 6))
    add("gull_float", craft.gull_float(), origin=(4, 3))
    add("fish_jump", craft.fish_jump(), origin=(4, 6), comment="A fish leaping, and the ring it leaves.")
    add("splash", craft.splash(), origin=(6, 3))
    add("radar", craft.radar(), origin=(3, 2), comment="A turning radar scanner.")
    add("flame", craft.flame(), origin=(12, 19), comment="Flames along a burning box, six frames.")
    add("tree", [craft.tree(s, w) for s in (1, 2) for w in (0, 1, 2)], origin=(11, 27), comment="Trees: two, each upright and swayed by one and two pixels.")
    add("icon", craft.icons(), comment="The HUD's icons, 7 by 7: see ICONS in art/craft.py.")
    return sheet, looks


def main():
    here = os.path.dirname(os.path.abspath(__file__))
    game = os.path.dirname(here)
    sheet, looks = build()
    open(os.path.join(game, "assets", "scenery.sprites"), "w").write(sheet.text())
    if "--preview" in sys.argv:
        from preview import palette, png
        os.makedirs(os.path.join(game, "out", "art"), exist_ok=True)
        png(os.path.join(game, "out", "art", "preview.png"), looks, palette(os.path.join(game, "assets", "palette.txt")))


if __name__ == "__main__":
    main()
