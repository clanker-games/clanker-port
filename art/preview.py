"""Draws canvases to a PNG, to look at art before the game loads it."""

import struct
import zlib


def palette(path):
    pal = {}
    for line in open(path):
        w = line.split()
        if len(w) >= 3 and len(w[0]) == 1 and w[2].startswith("#"):
            pal[w[0]] = tuple(int(w[2][i : i + 2], 16) for i in (1, 3, 5))
    return pal


def png(path, canvases, pal, scale=4, bg=(40, 44, 60), gap=4, width=640):
    """Lay the canvases out left to right in rows, and write them."""
    x = y = gap
    row_h = 0
    spots = []
    for c in canvases:
        if x + c.w * scale + gap > width and x > gap:
            x, y = gap, y + row_h + gap
            row_h = 0
        spots.append((x, y, c))
        x += c.w * scale + gap
        row_h = max(row_h, c.h * scale)
    H = y + row_h + gap
    img = [[bg] * width for _ in range(H)]
    for ox, oy, c in spots:
        for cy in range(c.h):
            for cx in range(c.w):
                k = c.g[cy][cx]
                if k == ".":
                    continue
                col = pal.get(k, (255, 0, 255))
                for dy in range(scale):
                    r = img[oy + cy * scale + dy]
                    for dx in range(scale):
                        if 0 <= ox + cx * scale + dx < width:
                            r[ox + cx * scale + dx] = col
    raw = b"".join(b"\x00" + bytes(v for p in r for v in p) for r in img)

    def chunk(t, d):
        return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d) & 0xFFFFFFFF)

    data = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, H, 8, 2, 0, 0, 0))
    data += chunk(b"IDAT", zlib.compress(raw, 6)) + chunk(b"IEND", b"")
    open(path, "wb").write(data)
