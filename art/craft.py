"""The port's small craft, its buildings by the road and the railway, what
burns and what flies, and the HUD's icons. `make_art.py` puts them on the
sheet with the rest; everything here is drawn the same way, in palette keys,
lit from the top left.
"""

import math

from pixels import Canvas, dither, mix


def art(rows):
    """A canvas from rows of keys, for the smallest things."""
    c = Canvas(max(len(r) for r in rows), len(rows))
    for y, row in enumerate(rows):
        for x, k in enumerate(row):
            if k != ".":
                c.px(x, y, k)
    return c


# ---------------------------------------------------------------- the ground

def concrete(seed, kind="plain"):
    """A piece of the quay's concrete, 32 by 16 and seamless: mottled in broad
    soft patches, with nothing at its edges, so the joints the game rules over
    it are the only lines."""
    c = Canvas(32, 16, "g")
    for p in range(3):
        cx, cy = mix(seed, p, 201) * 32, mix(seed, p, 202) * 16
        rx, ry = 7 + mix(seed, p, 203) * 8, 3 + mix(seed, p, 204) * 3
        for y in range(16):
            for x in range(32):
                dx = min(abs(x - cx), 32 - abs(x - cx)) / rx
                dy = min(abs(y - cy), 16 - abs(y - cy)) / ry
                d = dx * dx + dy * dy
                if d < 1 and mix(seed, x // 2, y, p, 205) < 0.16 * (1 - d) + 0.02:
                    c.px(x, y, "m")
    for k in range(3):
        x, y = int(mix(seed, k, 206) * 30), int(mix(seed, k, 207) * 16)
        c.hline(x, x + 1 + int(mix(seed, k, 208) * 2), y, "h")
    if kind == "crack":
        x, y = 3.0, 4 + mix(seed, 209) * 6
        while x < 28:
            c.px(x, y, "G")
            x += 1
            y += (mix(seed, int(x), 210) - 0.5) * 1.9
            y = max(1, min(14, y))
            if int(x) % 9 == 4:
                c.px(x, y + 1, "m")
    elif kind == "stain":
        cx, cy = 16, 8
        for y in range(16):
            for x in range(32):
                dx, dy = (x - cx) / 8.0, (y - cy) / 4.2
                d = dx * dx + dy * dy + (mix(seed, x // 2, y, 211) - 0.5) * 0.5
                if d < 0.35 or d < 1.0 and dither(x, y, 0.5 * (1.1 - d)):
                    c.px(x, y, "G" if d < 0.35 else "m")
    elif kind == "drain":
        c.rect(12, 5, 9, 5, "G")
        c.rect(13, 6, 7, 3, "k")
        for x in range(13, 20, 2):
            c.vline(x, 6, 8, "N")
        c.hline(12, 20, 10, "h")
        # The wet run down to it.
        for y in range(0, 5):
            c.px(16 + (y % 2), y, "m")
    elif kind == "patch":
        # A square of newer concrete let in, its edge sealed with tar.
        c.rect(8, 3, 15, 9, "h")
        for y in range(3, 12):
            for x in range(8, 23):
                if mix(seed, x // 2, y, 212) < 0.12:
                    c.px(x, y, "g")
        for x in range(8, 23):
            c.px(x, 3, "m")
            c.px(x, 11, "G")
        for y in range(3, 12):
            c.px(8, y, "m")
            c.px(22, y, "G")
    elif kind == "weeds":
        for k in range(4):
            x, y = 3 + int(mix(seed, k, 213) * 25), 2 + int(mix(seed, k, 214) * 11)
            c.px(x, y, "L")
            c.px(x + 1, y + 1, "l")
            c.px(x, y + 1, "l")
            c.px(x - 1, y + 1, "l" if k % 2 else "L")
    return c


def asphalt(seed, kind="plain"):
    """A piece of the box yard's asphalt, 32 by 16 and seamless: dark, with a
    fine grit in it."""
    c = Canvas(32, 16, "G")
    for y in range(16):
        for x in range(32):
            r = mix(seed, x, y, 221)
            if r < 0.035:
                c.px(x, y, "m")
            elif r > 0.965:
                c.px(x, y, "M")
    if kind == "worn":
        for y in range(4, 12):
            for x in range(32):
                if mix(seed, x // 3, y, 222) < 0.16:
                    c.px(x, y, "m")
    elif kind == "tyres":
        for y0 in (4, 10):
            for x in range(32):
                y = y0 + round(1.2 * math.sin((x + seed) * math.tau / 32))
                if mix(seed, x // 4, y0, 223) < 0.75:
                    c.px(x, y, "M")
    elif kind == "oil":
        for y in range(16):
            for x in range(32):
                dx, dy = (x - 15) / 6.0, (y - 8) / 3.4
                d = dx * dx + dy * dy + (mix(seed, x // 2, y, 224) - 0.5) * 0.5
                if d < 0.3:
                    c.px(x, y, "k")
                elif d < 1 and dither(x, y, 0.5):
                    c.px(x, y, "M")
        c.hline(12, 14, 7, "m")
    return c


def grit(seed):
    """Specks over a road, 32 by 14, clear between them."""
    c = Canvas(32, 14)
    for y in range(14):
        for x in range(32):
            r = mix(seed, x, y, 231)
            if r < 0.05:
                c.px(x, y, "G")
            elif r > 0.975:
                c.px(x, y, "k")
    return c


def slot(w, h, lit, worn, seed):
    """A box's place painted on the ground, w by h: its corners bright, the
    lines between them scuffed by the tyres that cross them."""
    c = Canvas(w, h)
    for x in range(w):
        for y in (0, h - 1):
            corner = min(x, w - 1 - x) < 4
            r = mix(seed, x // 2, y, 235)
            if corner or r < 0.62:
                c.px(x, y, lit if corner or r < 0.2 else worn)
    for y in range(h):
        for x in (0, w - 1):
            corner = min(y, h - 1 - y) < 3
            r = mix(seed, x, y // 2, 236)
            if corner or r < 0.6:
                c.px(x, y, lit if corner else worn)
    return c


def puddle(seed):
    """A puddle on the concrete, 22 by 9, the sky in it."""
    c = Canvas(22, 9)
    lobes = [(7 + mix(seed, 241) * 3, 4.4, 6.0, 3.0), (14 - mix(seed, 242) * 2, 4.8, 6.0, 2.8), (11, 3.6, 5.0, 2.6)]
    for x0, y0, rx, ry in lobes:
        c.ellipse(x0, y0, rx, ry, "M")
    for y in range(9):
        for x in range(22):
            if c.get(x, y) == "M" and c.filled(x, y - 1) and c.filled(x, y + 1) and c.filled(x - 1, y) and c.filled(x + 1, y):
                c.g[y][x] = "K"
    for y in range(9):
        for x in range(22):
            if c.get(x, y) == "K" and (x + 2 * y + seed) % 9 < 3 and y < 5:
                c.g[y][x] = "D"
    c.hline(7, 10, 2 + seed % 2, "d")
    c.hline(12, 13, 4, "d")
    return c


# ---------------------------------------------------------------- buildings

def warehouse():
    """The warehouse, 106 by 40: a long roof of red sheeting with skylights
    and vents, and its south wall with the dock's roller doors. Its rect
    starts at 3, 3; the wall is the last 13 rows but the lip."""
    c = Canvas(106, 40)
    # The roof: two slopes, the far one lit.
    for y in range(0, 24):
        for x in range(0, 106):
            far = y < 10
            k = "r" if far else "R"
            if x % 4 == 1:
                k = "E" if far and y < 9 else "r" if not far and dither(x, y, 0.55) else k
            if x % 4 == 3 and far:
                k = "R" if mix(x // 4, y // 3, 251) < 0.4 else "r"
            if x % 4 == 3 and not far:
                k = "k" if mix(x // 4, y // 3, 252) < 0.12 else "R"
            c.px(x, y, k)
    c.hline(0, 105, 0, "E")
    c.vline(0, 0, 23, "E")
    c.hline(0, 105, 9, "W")
    c.hline(0, 105, 10, "E")
    c.hline(0, 105, 11, "k")
    c.vline(105, 0, 23, "k")
    c.hline(0, 105, 23, "k")
    # Rust and patches in the sheeting.
    for k in range(16):
        x, y = 4 + int(mix(k, 253) * 96), 13 + int(mix(k, 254) * 9)
        c.vline(x, y, min(y + 1 + int(mix(k, 255) * 4), 22), "p" if k % 2 else "P")
    # Skylights along the near slope, each lit along its top.
    for x in (12, 32, 52, 72):
        c.rect(x, 14, 11, 6, "k")
        c.rect(x, 13, 11, 6, "H")
        c.rect(x + 1, 14, 9, 4, "d")
        c.hline(x + 1, x + 9, 14, "e")
        c.vline(x + 5, 14, 17, "H")
        c.px(x + 2, 15, "f")
        c.px(x + 3, 15, "f")
    # The turning vents sit on the ridge; the game draws their cowls.
    for x in (88, 98):
        c.rect(x - 2, 7, 5, 4, "M")
        c.hline(x - 2, x + 2, 7, "N")
    # The south wall: pale sheeting in the roof's shade.
    for y in range(24, 37):
        for x in range(2, 104):
            k = "w" if y > 26 else "H"
            if x % 3 == 0:
                k = "H" if y > 26 else "N"
            c.px(x, y, k)
    c.vline(2, 24, 36, "W")
    c.vline(103, 24, 36, "N")
    # Three roller doors on the dock, each with its number plate and lamp.
    for n, x in enumerate((14, 42, 70)):
        c.rect(x - 1, 26, 21, 11, "N")
        c.rect(x, 27, 19, 10, "m")
        for y in range(28, 37, 2):
            c.hline(x, x + 18, y, "M")
        c.rect(x + 8, 25, 3, 2, "j")
        c.hline(x, x + 18, 36, "k")
        # Black and yellow on the posts.
        for y in range(27, 37):
            k = "j" if (y // 2) % 2 == 0 else "k"
            c.px(x - 1, y, k)
            c.px(x + 19, y, k)
    # A small door for people, and a window.
    c.rect(94, 28, 6, 9, "B")
    c.vline(94, 28, 36, "b")
    c.px(98, 32, "j")
    # The dock's lip, and rubber buffers along it.
    c.rect(6, 37, 88, 3, "h")
    c.hline(6, 93, 37, "H")
    c.hline(6, 93, 39, "G")
    for x in range(12, 92, 14):
        c.rect(x, 38, 3, 2, "k")
    return c


def cowl():
    """A turning vent on a roof, four frames round."""
    frames = []
    for t in range(4):
        c = Canvas(6, 6)
        c.ellipse(3, 3, 3, 3, "N")
        for x in range(6):
            for y in range(6):
                if c.filled(x, y) and (x + t) % 4 == 0:
                    c.px(x, y, "M")
                elif c.filled(x, y) and (x + t) % 4 == 2:
                    c.px(x, y, "W")
        c.hline(1, 4, 5, "M")
        frames.append(c)
    return frames


def gate_booth():
    """The gate house beside the road: 20 by 21, its foot 10, 20."""
    c = Canvas(20, 21)
    # The roof, a flat slab with a lit edge, and an aerial.
    c.vline(16, 0, 3, "N")
    c.rect(0, 3, 20, 5, "R")
    c.hline(0, 19, 3, "E")
    c.hline(0, 19, 4, "r")
    c.hline(0, 19, 7, "k")
    c.rect(4, 4, 5, 2, "m")
    c.hline(4, 8, 4, "N")
    # Walls, and glass on the front.
    c.rect(1, 8, 18, 12, "w")
    c.vline(1, 8, 19, "W")
    c.vline(18, 8, 19, "H")
    c.rect(2, 9, 11, 6, "K")
    c.rect(3, 10, 9, 4, "e")
    c.hline(3, 11, 13, "d")
    c.px(3, 10, "f")
    c.px(4, 10, "f")
    c.px(3, 11, "f")
    c.vline(7, 10, 13, "K")
    c.rect(14, 10, 4, 10, "B")
    c.vline(14, 10, 19, "b")
    c.rect(15, 11, 2, 3, "e")
    c.px(17, 15, "j")
    # A red band, and the counter.
    c.hline(2, 13, 17, "r")
    c.hline(2, 12, 15, "h")
    c.hline(1, 18, 20, "M")
    return c


def market(t):
    """The fish market's stall, 46 by 27, its rect starting at 2, 1: a striped
    awning whose edge stirs over three frames, crates of ice below."""
    c = Canvas(46, 27)
    # Posts and the dark inside.
    c.rect(3, 7, 40, 14, "P")
    c.rect(4, 8, 38, 9, "k")
    for x in (3, 42):
        c.vline(x, 6, 24, "q")
        c.vline(x + 1, 6, 24, "p")
    # Hanging scale, and a string of lamps.
    c.vline(36, 9, 11, "N")
    c.hline(34, 38, 12, "N")
    c.px(34, 13, "N")
    c.px(38, 13, "N")
    c.hline(34, 38, 14, "H")
    # The awning: six and a half stripes, lit at the ridge, scalloped below.
    for x in range(1, 45):
        stripe = (x - 1) // 5
        red = stripe % 2 == 0
        drop = 9 + (1 if (x + t * 2) % 5 in (1, 2, 3) else 0)
        for y in range(0, drop):
            if red:
                k = "E" if y < 2 else "r" if y < 7 else "R"
            else:
                k = "W" if y < 5 else "w" if y < 7 else "H"
            c.px(x, y, k)
    c.hline(1, 44, 0, "E")
    for x in range(1, 45):
        if ((x - 1) // 5) % 2:
            c.px(x, 0, "W")
    # The counter: trays of crushed ice on a planked front.
    c.rect(3, 17, 40, 4, "f")
    for x in range(3, 43):
        if mix(x, 261) < 0.35:
            c.px(x, 17 + int(mix(x, 262) * 4), "W")
        if mix(x, 263) < 0.2:
            c.px(x, 18 + int(mix(x, 264) * 3), "e")
    for x in range(12, 40, 10):
        c.vline(x, 17, 20, "q")
    c.rect(2, 21, 42, 5, "p")
    c.hline(2, 43, 21, "T")
    for x in range(6, 43, 6):
        c.vline(x, 22, 25, "P")
    c.hline(2, 43, 25, "P")
    # The chalk board on the front.
    c.rect(18, 22, 12, 4, "k")
    c.hline(19, 23, 23, "W")
    c.hline(19, 26, 24, "H")
    return c


def coal_stage():
    """The coal stage, 20 by 42: a timber trestle, coal heaped behind boards
    on its deck. Its foot 4, 41 on the ground at the west post."""
    c = Canvas(20, 42)
    # Legs and their bracing.
    for x in (3, 14):
        c.vline(x, 14, 40, "q")
        c.vline(x + 1, 14, 40, "p")
        c.vline(x + 2, 14, 41, "P")
        c.hline(x - 1, x + 3, 41, "k")
    c.line(6, 16, 13, 26, "P")
    c.line(13, 16, 6, 26, "p")
    c.line(6, 28, 13, 38, "P")
    c.line(13, 28, 6, 38, "p")
    c.hline(5, 14, 27, "p")
    # The bin, boarded, coal over its rim.
    c.poly([(2, 7), (5, 3), (9, 1), (13, 3), (17, 7)], "k")
    for x, y, k in ((6, 4, "M"), (8, 2, "m"), (10, 4, "M"), (12, 5, "M"), (5, 6, "M"), (9, 5, "m"), (13, 4, "M"), (7, 6, "M")):
        c.put(x, y, k)
    c.rect(1, 7, 18, 7, "p")
    c.hline(1, 18, 7, "T")
    c.hline(1, 18, 10, "P")
    c.hline(1, 18, 13, "P")
    for x in (1, 7, 13, 18):
        c.vline(x, 8, 13, "P" if x else "p")
    c.vline(1, 7, 13, "q")
    return c


def water_crane(over):
    """The water crane, 24 by 40, its post's foot 18, 38: its arm swung along
    the track, or `over` the tank to its west with the bag hanging."""
    c = Canvas(30, 40)
    px = 18
    c.rect(px - 3, 36, 8, 3, "M")
    c.hline(px - 3, px + 4, 36, "N")
    for y in range(8, 36):
        c.px(px - 1, y, "H")
        c.px(px, y, "N")
        c.px(px + 1, y, "m")
        c.px(px + 2, y, "M")
    for y in (14, 26):
        c.hline(px - 2, px + 3, y, "N")
        c.hline(px - 2, px + 3, y + 1, "M")
    # The valve's wheel, and a finial.
    c.ellipse(px + 0.5, 21, 2.5, 2.5, "r")
    c.px(px, 20, "E")
    c.px(px, 21, "k")
    c.rect(px - 2, 5, 6, 4, "m")
    c.hline(px - 2, px + 3, 5, "N")
    c.rect(px, 2, 2, 3, "N")
    c.px(px, 1, "j")
    if over:
        c.rect(2, 5, 14, 3, "m")
        c.hline(2, 15, 5, "H")
        c.hline(2, 15, 7, "M")
        for y in range(8, 17):
            c.px(2, y, "q")
            c.px(3, y, "p")
            c.px(4, y, "P")
    else:
        c.rect(22, 5, 7, 3, "m")
        c.hline(22, 28, 5, "H")
        c.hline(22, 28, 7, "M")
        for y in range(8, 13):
            c.px(26, y, "q")
            c.px(27, y, "p")
            c.px(28, y, "P")
    return c


def bench():
    """A bench, seen from behind and above, facing the water: 16 by 9."""
    return art([
        ".TTTTTTTTTTTTTT.",
        ".qqqqqqqqqqqqqq.",
        "................",
        ".TTTTTTTTTTTTTT.",
        ".qqqqqqqqqqqqqq.",
        ".pppppppppppppp.",
        "..m..........m..",
        "..m..........m..",
        "..M..........M..",
    ])


def reel():
    """A timber reel of black cable on its side: 15 by 15."""
    c = Canvas(15, 15)
    c.ellipse(7.5, 7.5, 7.5, 7.5, "p")
    c.ellipse(7.2, 7.2, 6.6, 6.6, "q")
    for x in (3, 6, 9, 12):
        for y in range(15):
            if c.get(x, y) == "q":
                c.px(x, y, "p")
    c.ellipse(7.5, 7.5, 3.2, 3.2, "P")
    c.ellipse(7.5, 7.5, 1.6, 1.6, "k")
    for x, y in ((2, 5), (4, 2), (11, 4), (12, 9), (5, 12)):
        c.put(x, y, "T")
    for x in range(15):
        for y in range(15):
            if c.filled(x, y) and not c.filled(x, y + 1):
                c.px(x, y, "P")
    return c


def cone():
    """A traffic cone: 6 by 8."""
    return art(["..o...", "..oO..", "..WH..", ".oooO.", ".WWwH.", ".ooOO.", "ooooOO", "kkkkkk"])


def pots(n):
    """Lobster pots stacked, with a float on their line: 17 by 13."""
    c = Canvas(17, 13)
    spots = [(0, 6), (8, 6), (4, 0)] if n == 0 else [(0, 6), (8, 6)]
    for x, y in spots:
        c.rect(x, y, 8, 6, "p")
        c.hline(x, x + 7, y, "T")
        for xx in range(x, x + 8):
            for yy in range(y + 1, y + 6):
                if (xx + yy) % 2 == 0:
                    c.px(xx, yy, "k" if (xx - yy) % 4 else "q")
        c.vline(x, y, y + 5, "q")
        c.vline(x + 7, y + 1, y + 5, "P")
        c.hline(x, x + 7, y + 6 if y == 6 else y + 5, "P")
    c.px(15, 11, "r")
    c.px(16, 11, "R")
    c.px(15, 10, "E")
    c.px(16, 10, "r")
    return c


# ---------------------------------------------------------------- small craft

def ferry():
    """The car ferry from above, bow up, 32 by 84: its middle 16, 43. A white
    hull round an open car deck, the bridge across the bow with its wings,
    two funnels, boats under their davits and a red band."""
    c = Canvas(32, 84)
    hull = [(3, 82), (3, 16), (5, 9), (10, 3), (16, 0.5), (22, 3), (27, 9), (29, 16), (29, 82)]
    c.poly(hull, "w")
    for y in range(84):
        xs = [x for x in range(32) if c.filled(x, y)]
        if not xs:
            continue
        a, b = xs[0], xs[-1]
        c.px(a, y, "W")
        c.px(a + 1, y, "W")
        c.px(b, y, "H")
        c.px(b - 1, y, "H" if y % 2 else "w")
    # The rubbing strake in red, low on each side.
    for y in range(17, 82):
        c.px(3, y, "r")
        c.px(28, y, "R")
    # The foredeck: planked, with its windlass and bitts.
    c.poly([(8, 15), (10, 8), (16, 4), (22, 8), (24, 15)], "q")
    for x in (11, 14, 17, 20):
        for y in range(5, 15):
            if c.get(x, y) == "q":
                c.px(x, y, "p")
    c.rect(14, 8, 4, 3, "m")
    c.hline(14, 17, 8, "N")
    # The bridge, its wings out to the hull's sides, windows round its front.
    c.rect(4, 15, 24, 3, "K")
    for x in range(5, 27, 2):
        c.px(x, 15, "e")
        c.px(x, 16, "e")
    c.px(5, 15, "f")
    c.px(7, 15, "f")
    c.rect(4, 17, 24, 9, "W")
    c.hline(4, 27, 25, "H")
    c.hline(4, 27, 26, "N")
    c.rect(4, 21, 24, 2, "r")
    c.hline(4, 27, 22, "R")
    # Two funnels abaft it, banded.
    for x in (7, 21):
        c.rect(x, 24, 4, 6, "r")
        c.vline(x, 24, 29, "E")
        c.vline(x + 3, 24, 29, "R")
        c.rect(x + 1, 25, 2, 3, "k")
        c.hline(x, x + 3, 29, "K")
    # The car deck, open: steel with worn lanes.
    c.rect(7, 31, 18, 51, "M")
    for y in range(31, 82):
        for x in range(7, 25):
            if mix(x, y, 271) < 0.05:
                c.px(x, y, "m")
        c.px(7, y, "k")
    c.hline(7, 24, 31, "k")
    for y in range(34, 82, 6):
        c.vline(16, y, min(y + 3, 81), "h")
    c.vline(24, 32, 81, "m")
    # Boats in their davits either side.
    for x, lit in ((4, "o"), (25, "O")):
        for y0 in (38, 54):
            c.rect(x, y0, 3, 9, lit)
            c.px(x, y0, "w")
            c.px(x + 2, y0, "w")
            c.vline(x + 1, y0 + 2, y0 + 6, "T")
            c.px(x, y0 + 8, "O")
            c.px(x + 2, y0 + 8, "O")
    # The stern's edge, painted for the drivers.
    for x in range(7, 25):
        c.px(x, 81, "j" if (x // 2) % 2 else "k")
    return c


def yacht(paint, lit, dark):
    """A yacht from above, bow up: 13 by 32, its middle 6, 17. The furled sail
    along its boom, a teak cockpit, a stripe in the owner's paint."""
    c = Canvas(13, 32)
    hull = [(2.5, 30.5), (1.2, 22), (1.0, 14), (2.4, 7), (6.5, 0.4), (10.6, 7), (12, 14), (11.8, 22), (10.5, 30.5)]
    c.poly(hull, paint)
    inner = [(3.4, 29.6), (2.4, 22), (2.3, 14), (3.5, 8), (6.5, 2.6), (9.5, 8), (10.7, 14), (10.6, 22), (9.6, 29.6)]
    c.poly(inner, "W")
    for y in range(32):
        for x in range(13):
            if c.get(x, y) == paint:
                c.px(x, y, lit if x < 6 else dark)
            if c.get(x, y) == "W" and x > 8:
                c.px(x, y, "w")
    # The pulpit's rail and the hatch forward.
    c.px(6, 2, "N")
    c.rect(5, 6, 3, 3, "H")
    c.rect(5, 6, 3, 2, "e")
    c.px(5, 6, "f")
    # The coachroof, with its ports.
    c.rect(4, 10, 5, 9, "w")
    c.vline(4, 10, 18, "W")
    c.vline(9, 10, 18, "H")
    for y in (12, 14, 16):
        c.px(4, y, "d")
        c.px(8, y, "d")
    # The cockpit, teak, with the wheel aft.
    c.rect(4, 20, 6, 8, "q")
    for y in range(20, 28, 2):
        c.hline(4, 9, y, "p")
    c.vline(3, 20, 27, "H")
    c.hline(5, 8, 27, "N")
    c.hline(4, 8, 29, "H")
    # The mast, and the sail furled in its cover along the boom.
    c.rect(6, 10, 1, 12, "T")
    c.vline(7, 11, 21, "q")
    c.rect(5, 9, 3, 2, "N")
    c.px(6, 9, "W")
    return c


def launch():
    """The launch from above and a little to the side, bow right: 20 by 11,
    its middle 9, 5. Varnished planks, a white awning on its posts, brass."""
    c = Canvas(20, 11)
    hull = [(0.5, 1.5), (13, 1), (17, 3), (19.6, 5.5), (17, 8), (13, 10), (0.5, 9.5)]
    c.poly(hull, "p")
    inner = [(2, 3), (13, 2.6), (15.6, 4), (17.2, 5.5), (15.6, 7), (13, 8.2), (2, 8)]
    c.poly(inner, "q")
    for y in range(11):
        for x in range(20):
            if c.get(x, y) == "p":
                c.px(x, y, "T" if y < 3 else "P" if y > 7 else "p")
            if c.get(x, y) == "q" and y in (4, 6):
                c.px(x, y, "p")
    c.rect(3, 4, 2, 4, "r")
    c.vline(3, 4, 7, "E")
    c.rect(12, 4, 2, 3, "K")
    c.px(12, 4, "e")
    c.px(12, 5, "e")
    c.px(17, 5, "j")
    c.px(1, 5, "N")
    return c


def mooring_buoy():
    """A round red mooring buoy with its white band and ring: 7 by 7."""
    c = art([
        "..rrr..",
        ".rErrr.",
        "rErrrrR",
        "WWWWWwH",
        "rrrrrRR",
        ".RRRRR.",
        ".f.f.f.",
    ])
    return c


def stair(k, lit, dark):
    """A stair down a quay's face to the water, 13 by 12, its top row on the
    quay's edge: treads between two posts, the last one wet."""
    c = Canvas(13, 12)
    c.rect(1, 0, 11, 11, "k")
    for n, y in enumerate((0, 3, 6, 9)):
        c.hline(2, 10, y, lit if n < 2 else k)
        c.hline(2, 10, y + 1, k if n < 3 else "l")
    for x in (0, 12):
        c.vline(x, 0, 11, k)
        c.px(x, 0, lit)
        c.vline(x, 8, 11, dark)
    return c


# ---------------------------------------------------------------- things alive

def gull_fly():
    """A gull on the wing from above, going right: 11 by 9, four frames of a
    wing beat, the middle one gliding."""
    ups = [
        ["....H......", "....WH.....", ".....WW....", "..wwWWWWjk.", ".wwWWWWWj..", ".....WW....", "....WH.....", "....H......", "..........."],
        [".....k.....", "....HW.....", ".....WW....", "..wwWWWWjk.", ".wwWWWWWj..", ".....WW....", "....HW.....", ".....k.....", "..........."],
        ["...........", "....kH.....", ".....WW....", "..wwWWWWjk.", ".wwWWWWWj..", ".....WW....", "....kH.....", "...........", "..........."],
        ["...........", "...........", "....HWW....", "..wwWWWWjk.", ".wwWWWWWj..", "....HWW....", "...........", "...........", "..........."],
    ]
    return [art(u) for u in ups]


def gull_stand():
    """A gull standing, facing right: 8 by 7. It looks about, pecks, and
    settles its wings: frames 0 to 3."""
    return [
        art(["....WW..", "....Wkj.", ".HHWWW..", "HNNHWW..", ".kHWW...", "...j.j..", "...j.j.."]),
        art(["...WW...", "..jkW...", ".HHWWW..", "HNNHWW..", ".kHWW...", "...j.j..", "...j.j.."]),
        art(["........", "........", ".HHWW...", "HNNHWWW.", ".kHWWWk.", "...j.j.j", "...j.j.."]),
        art(["....WW..", ".NN.Wkj.", "HHHNWW..", ".NNHWW..", "..HWW...", "...j.j..", "...j.j.."]),
    ]


def gull_float():
    """A gull sitting on the water, facing right: 8 by 5, two frames."""
    return [
        art(["....WW..", "....Wkj.", "HHNWWW..", ".HHWW...", ".f...f.."]),
        art(["........", "....WW..", "HHN.Wkj.", ".HHWWW..", "f..ff..."]),
    ]


def tern():
    return art(["W.", ".W"])


def fish_jump():
    """A fish clear of the water, going right, then in again: 9 by 8."""
    return [
        art([".........", ".........", "......H..", ".....HWk.", "....HWH..", "...NWH...", "..fNH.f..", ".f.ff..f."]),
        art([".........", "...HWWH..", ".NHWWWkH.", ".N.HH.H..", ".........", "..f......", "..f...f..", "...f.f..."]),
        art([".........", "..N......", "..NHW....", "...HWWH..", "....HWWH.", ".....HkH.", "....f.H.f", "...f.ff.f"]),
    ]


def splash():
    """Where something went in: a ring opening over four frames, 13 by 7."""
    frames = []
    for r, k in ((1.5, "W"), (3.0, "f"), (4.5, "f"), (6.0, "e")):
        c = Canvas(13, 7)
        for a in range(48):
            t = a / 48 * math.tau
            if k == "e" and a % 6 < 2:
                continue
            c.px(6 + math.cos(t) * r, 3 + math.sin(t) * r * 0.5, k)
        frames.append(c)
    return frames


def radar():
    """A turning radar scanner, end on to broadside, four frames: 7 by 3."""
    return [
        art(["WWWWWWW", "...N...", "...N..."]),
        art([".WWWWH.", "...N...", "...N..."]),
        art(["...WH..", "...N...", "...N..."]),
        art([".HWWWW.", "...N...", "...N..."]),
    ]


def flame():
    """Flames along a box, 24 by 20, its foot at the bottom row: six frames.
    Tongues rise, lean and break off, each with its own beat, all in step
    with the round of six."""
    frames = []
    for t in range(6):
        c = Canvas(24, 20)
        heat = {}
        for n in range(7):
            x0 = 2.5 + n * 3.15
            beat = (t / 6 + n * 0.37) % 1.0
            high = 7 + 6.5 * (0.5 + 0.5 * math.sin(math.tau * beat)) * (1.0 if n % 2 else 0.8) + (2 if 1 < n < 5 else 0)
            for y in range(20):
                up = 19 - y
                if up > high:
                    continue
                share = up / high
                half = (2.9 if up < 3 else 2.7 * (1 - share) ** 0.7) + 0.2
                lean = math.sin(math.tau * (beat + share * 0.6)) * 1.5 * share
                for x in range(24):
                    d = abs(x + 0.5 - x0 - lean) / half
                    if d < 1:
                        v = (1 - d) * (1 - share * 0.75)
                        heat[(x, y)] = max(heat.get((x, y), 0), v)
        for (x, y), v in heat.items():
            c.px(x, y, "R" if v < 0.13 else "r" if v < 0.27 else "o" if v < 0.46 else "j" if v < 0.72 else "W")
        # Sparks thrown off the top.
        for s in range(3):
            up = (t * 3 + s * 7) % 19
            c.px(4 + s * 7 + (t + s) % 3, 19 - up, "j" if s % 2 else "o")
        frames.append(c)
    return frames


def tree(seed, sway):
    """A round-headed tree, 22 by 28, its foot 11, 27; `sway` is how many
    pixels its crown leans."""
    c = Canvas(24, 28)
    foot = 11
    c.vline(foot, 17, 27, "p")
    c.vline(foot + 1, 17, 27, "P")
    c.px(foot - 1, 27, "P")
    c.px(foot + 2, 27, "P")
    c.line(foot, 19, foot - 3, 16, "P")
    blobs = [(-5, 13, 5.5, 5.0), (5, 13.4, 5.6, 4.8), (0, 15, 7, 4), (-2, 8, 6.0, 5.6), (3.6, 8.6, 5.4, 5.0), (0.6, 5.0, 4.6, 4.2)]
    for n, (dx, y0, rx, ry) in enumerate(blobs):
        lean = sway * (17 - y0) / 12
        x0 = foot + 0.5 + dx + lean + (mix(seed, n, 281) - 0.5)
        for y in range(28):
            for x in range(24):
                nx, ny = (x + 0.5 - x0) / rx, (y + 0.5 - y0) / ry
                d = nx * nx + ny * ny
                if d > 1 or d > 0.72 and mix(seed, x, y, 282) < 0.35:
                    continue
                v = -nx * 0.55 - ny * 0.75 + (mix(seed, x // 2, y, 283) - 0.5) * 0.55
                k = "M" if v < -0.42 else "l" if v < 0.18 else "L" if v < 0.66 else "n"
                c.px(x, y, k)
    return c


# ---------------------------------------------------------------- the HUD

ICONS = [
    # 0 a coin
    ["..jjj..", ".jWjjJ.", "jWjjjjJ", "jjjJjjJ", "jjjjjjJ", ".jjjjJ.", "..JJJ.."],
    # 1 the sun
    ["...j...", ".j.j.j.", "..jWj..", "jjWjjjj", "..jjj..", ".j.j.j.", "...j..."],
    # 2 the sun low on the water
    ["...o...", ".o...o.", "..ooo..", ".ojjjo.", "eeeeeee", ".e.ee.e", "..e..e."],
    # 3 the moon
    ["..WWw..", ".WWw...", "WWw....", "WWw....", "WWww..w", ".WWwww.", "..www.."],
    # 4 wind
    ["....ff.", "......f", "fffff..", ".......", "ffffff.", "......f", "....ff."],
    # 5 fog
    [".......", ".HHHHH.", ".......", "HHHHHHH", ".......", ".HHHHH.", "......."],
    # 6 a storm
    [".HHHH..", "HWWHHH.", "HHHHHHH", ".NNNNN.", "...jj..", "..jj...", "...j..."],
    # 7 an anchor
    ["..www..", "..w.w..", "...w...", ".wwwww.", "w..w..w", "ww.w.ww", ".wwwww."],
    # 8 a rope's bight, a line to tie
    [".TTTT..", "T....T.", "T.TT.T.", "T.T..T.", "T..TT..", ".TT....", "....TTT"],
    # 9 a drop of fuel
    ["...j...", "..jj...", "..jjj..", ".jjjjj.", ".jWjjJ.", ".jjjjJ.", "..JJJ.."],
    # 10 a box
    ["qqqqqqq", "qTTTTTp", "qTqqqpp", "qTqqqpp", "qTqqqpp", "qpppppP", "PPPPPPP"],
    # 11 a fish
    [".......", "..eee.e", ".efffee", "efkffe.", ".efffee", "..eee.e", "......."],
    # 12 done
    [".......", "......n", ".....nn", "n...nn.", "nn.nn..", ".nnn...", "..n...."],
    # 13 a star
    ["...j...", "...j...", "jjjWjjj", ".jjjjj.", "..jjj..", ".jj.jj.", ".j...j."],
    # 14 a star not earned
    ["...m...", "...m...", "mmmmmmm", ".mmmmm.", "..mmm..", ".mm.mm.", ".m...m."],
    # 15 a lock
    ["..NNN..", ".N...N.", ".N...N.", "jjjjjjj", "jjjkjjJ", "jjjkjjJ", "JJJJJJJ"],
    # 16 where you are on a list
    [".j.....", ".jj....", ".jjj...", ".jjjj..", ".jjj...", ".jj....", ".j....."],
    # 17 a ship's wheel, for the pilot and the tug
    ["...q...", ".qTTTq.", ".T.q.T.", "qTqjqTq", ".T.q.T.", ".qTTTq.", "...q..."],
]


def icons():
    return [art(i) for i in ICONS]
