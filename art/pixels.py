"""A small pixel canvas for drawing sprites in palette keys.

Nothing here knows about the port: it draws shapes into a grid of keys and
writes them in the engine's `.sprites` text format.
"""

import math


def mix(*args):
    """A fixed hash of whole numbers to 0..1, the same on every machine."""
    h = 2166136261
    for a in args:
        h ^= int(a) & 0xFFFFFFFF
        h = (h * 16777619) & 0xFFFFFFFF
        h ^= h >> 13
        h = (h * 0x5BD1E995) & 0xFFFFFFFF
        h ^= h >> 15
    return h / 0xFFFFFFFF


class Canvas:
    def __init__(self, w, h, fill="."):
        self.w, self.h = w, h
        self.g = [[fill] * w for _ in range(h)]

    def inside(self, x, y):
        return 0 <= x < self.w and 0 <= y < self.h

    def get(self, x, y):
        return self.g[y][x] if self.inside(x, y) else "."

    def px(self, x, y, k):
        x, y = int(round(x)), int(round(y))
        if self.inside(x, y):
            self.g[y][x] = k

    def put(self, x, y, k):
        """Paint only over pixels already filled."""
        if self.inside(x, y) and self.g[y][x] != ".":
            self.g[y][x] = k

    def rect(self, x, y, w, h, k):
        for yy in range(int(y), int(y + h)):
            for xx in range(int(x), int(x + w)):
                self.px(xx, yy, k)

    def hline(self, x0, x1, y, k):
        for x in range(int(x0), int(x1) + 1):
            self.px(x, y, k)

    def vline(self, x, y0, y1, k):
        for y in range(int(y0), int(y1) + 1):
            self.px(x, y, k)

    def line(self, x0, y0, x1, y1, k):
        x0, y0, x1, y1 = int(round(x0)), int(round(y0)), int(round(x1)), int(round(y1))
        dx, dy = abs(x1 - x0), -abs(y1 - y0)
        sx, sy = (1 if x0 < x1 else -1), (1 if y0 < y1 else -1)
        err = dx + dy
        while True:
            self.px(x0, y0, k)
            if x0 == x1 and y0 == y1:
                break
            e2 = 2 * err
            if e2 >= dy:
                err += dy
                x0 += sx
            if e2 <= dx:
                err += dx
                y0 += sy

    def poly(self, pts, k):
        """Fill the pixels whose centres lie inside the polygon."""
        for y in range(self.h):
            cy = y + 0.5
            xs = []
            n = len(pts)
            for i in range(n):
                (x0, y0), (x1, y1) = pts[i], pts[(i + 1) % n]
                if (y0 <= cy < y1) or (y1 <= cy < y0):
                    xs.append(x0 + (cy - y0) * (x1 - x0) / (y1 - y0))
            xs.sort()
            for a, b in zip(xs[::2], xs[1::2]):
                for x in range(int(math.ceil(a - 0.5)), int(math.floor(b - 0.5)) + 1):
                    self.px(x, y, k)

    def ellipse(self, cx, cy, rx, ry, k):
        for y in range(self.h):
            for x in range(self.w):
                dx, dy = (x + 0.5 - cx) / rx, (y + 0.5 - cy) / ry
                if dx * dx + dy * dy <= 1.0:
                    self.px(x, y, k)

    def replace(self, a, b):
        for row in self.g:
            for i, k in enumerate(row):
                if k == a:
                    row[i] = b

    def filled(self, x, y):
        return self.get(x, y) != "."

    def edge_shade(self, light, dark, only=None):
        """Light the filled pixels with an empty neighbour up or left, darken
        those with one down or right."""
        lit, shadow = [], []
        for y in range(self.h):
            for x in range(self.w):
                k = self.g[y][x]
                if k == "." or (only and k not in only):
                    continue
                if not self.filled(x, y - 1) or not self.filled(x - 1, y):
                    lit.append((x, y))
                elif not self.filled(x, y + 1) or not self.filled(x + 1, y):
                    shadow.append((x, y))
        for x, y in lit:
            self.g[y][x] = light
        for x, y in shadow:
            self.g[y][x] = dark

    def blit(self, other, ox, oy):
        for y in range(other.h):
            for x in range(other.w):
                k = other.g[y][x]
                if k != ".":
                    self.px(ox + x, oy + y, k)

    def flipped(self):
        c = Canvas(self.w, self.h)
        c.g = [row[::-1] for row in self.g]
        return c

    def rows(self):
        return ["".join(r) for r in self.g]


def dither(x, y, t):
    """True on a share t of pixels, in a 4x4 ordered pattern."""
    bayer = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]]
    return (bayer[y % 4][x % 4] + 0.5) / 16 < t


class Sheet:
    """Sprites in the order they are added, as `.sprites` text."""

    def __init__(self, title):
        self.parts = [f"# {title}\n# Written by art/make_art.py: change that, not this file.\n"]

    def add(self, name, frames, origin=None, outline=None, comment=None, shade=False, rotsprite=None):
        if isinstance(frames, Canvas):
            frames = [frames]
        w, h = frames[0].w, frames[0].h
        for f in frames:
            assert (f.w, f.h) == (w, h), name
        lines = []
        if comment:
            lines += [f"# {c}" for c in comment.split("\n")]
        lines.append(f"sprite {name}")
        if origin is not None:
            lines.append(f"origin {int(origin[0])} {int(origin[1])}")
        if rotsprite:
            lines.append(f"rotsprite {int(rotsprite)}")
        if shade:
            lines.append("shade topleft")
        if outline:
            lines.append(f"outline {outline}")
        body = "\n\n".join("\n".join(f.rows()) for f in frames)
        self.parts.append("\n".join(lines) + "\n" + body + "\n")

    def text(self):
        return "\n".join(self.parts)
