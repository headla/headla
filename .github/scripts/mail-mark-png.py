#!/usr/bin/env python3
"""Draw the Headla mark as the small PNG that the built-in emails show (issue #212).

Mail clients do not draw SVG, so the emails carry a PNG of the mark, attached to the message and shown by
`cid:`. This script makes that PNG from the brand file, with the standard library only:

    python3 .github/scripts/mail-mark-png.py

It reads admin/assets/brand/headla-mark-colour-on-light.svg (paths of straight lines and one circle) and
writes crates/mail/src/brand/headla-mark.png: 96 x 112 pixels (shown at 48 x 56, sharp on a 2x screen), on
an opaque white ground, so the near-black core stays visible when a mail client paints a dark background.
The picture is cropped to the mark (a margin of 4 units of 200 at the left and right), so the left edge of the
mark is the left edge of the picture and lines up with the text below it. The thin orbit ring is drawn
about 4 units wide instead of 1, so it still shows at 48 pixels. Each pixel is the average of 4 x 4 samples,
filled by the non-zero rule.
"""

import re
import struct
import sys
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SOURCE = ROOT / "admin/assets/brand/headla-mark-colour-on-light.svg"
TARGET = ROOT / "crates/mail/src/brand/headla-mark.png"
WIDTH, HEIGHT = 96, 112
LEFT, TOP, SPAN = 26.0, 14.0, 148.0  # the crop, in units of the 200 x 200 file
GROW = 3  # the orbit ring grows by this many samples on each side
SAMPLES = 4
WHITE = (255, 255, 255)


def colour(hex_text):
    return tuple(int(hex_text[i : i + 2], 16) for i in (1, 3, 5))


RING = colour("#2f6fe0")
INK = colour("#0b0c0e")


def shapes(svg):
    """The shapes of the SVG in drawing order: ('poly', rings, rgb) or ('circle', (cx, cy, r), rgb)."""
    view = [float(v) for v in re.search(r'viewBox="([^"]+)"', svg).group(1).split()]
    out = []
    for tag in re.finditer(r"<(path|circle)\b([^>]*)>", svg):
        attrs = dict(re.findall(r'([a-z-]+)="([^"]*)"', tag.group(2)))
        rgb = colour(attrs["fill"])
        if tag.group(1) == "circle":
            out.append(("circle", tuple(float(attrs[k]) for k in ("cx", "cy", "r")), rgb))
            continue
        rings, ring = [], []
        for cmd, x, y in re.findall(r"([MLZ])\s*(?:([-\d.]+)[ ,]([-\d.]+))?", attrs["d"]):
            if cmd == "M" and ring:
                rings.append(ring)
                ring = []
            if cmd in "ML":
                ring.append((float(x), float(y)))
            if cmd == "Z":
                rings.append(ring)
                ring = []
        if ring:
            rings.append(ring)
        out.append(("poly", rings, rgb))
    return view[2], out


def crossings(kind, geometry, y):
    """Where the line at height y enters and leaves the shape: (x, +1 or -1) for a path, the span for a circle."""
    if kind == "circle":
        cx, cy, r = geometry
        if abs(y - cy) > r:
            return []
        half = (r * r - (y - cy) ** 2) ** 0.5
        return [(cx - half, 1), (cx + half, -1)]
    out = []
    for ring in geometry:
        for (x0, y0), (x1, y1) in zip(ring, ring[1:] + ring[:1]):
            if (y0 <= y) != (y1 <= y):
                out.append((x0 + (y - y0) * (x1 - x0) / (y1 - y0), 1 if y1 > y0 else -1))
    return sorted(out)


def inside(row, x):
    """Non-zero rule: the directions of the crossings left of x do not cancel out."""
    return sum(d for at, d in row if at <= x) != 0


def sample_grid(drawn):
    """One colour per sample of the cropped picture (SAMPLES x SAMPLES samples per pixel); the ring is thickened."""
    scale = SPAN / WIDTH
    rows = []
    for sy in range(HEIGHT * SAMPLES):
        y = TOP + (sy + 0.5) / SAMPLES * scale
        lines = [(crossings(kind, geometry, y), fill) for kind, geometry, fill in drawn]
        row = []
        for sx in range(WIDTH * SAMPLES):
            x = LEFT + (sx + 0.5) / SAMPLES * scale
            cell = WHITE
            for crossing, fill in lines:
                if crossing and inside(crossing, x):
                    cell = fill
            row.append(cell)
        rows.append(row)
    return rows


def thicken_ring(grid):
    """Paint the cornflower cells again GROW samples to each side, under the near-black cells."""
    ring, ink = RING, INK
    h, w = len(grid), len(grid[0])
    wide = [[False] * w for _ in range(h)]
    for y in range(h):
        for x in range(w):
            if grid[y][x] == ring:
                for dy in range(max(0, y - GROW), min(h, y + GROW + 1)):
                    for dx in range(max(0, x - GROW), min(w, x + GROW + 1)):
                        wide[dy][dx] = True
    return [[ink if grid[y][x] == ink else (ring if wide[y][x] else WHITE) for x in range(w)] for y in range(h)]


def picture(drawn):
    grid = thicken_ring(sample_grid(drawn))
    rows = []
    for py in range(HEIGHT):
        out = bytearray()
        for px in range(WIDTH):
            cells = [grid[py * SAMPLES + dy][px * SAMPLES + dx] for dy in range(SAMPLES) for dx in range(SAMPLES)]
            out += bytes(round(sum(c[i] for c in cells) / len(cells)) for i in range(3))
        rows.append(bytes(out))
    return rows


def png(rows):
    def chunk(kind, data):
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body))

    raw = b"".join(b"\x00" + row for row in rows)
    header = struct.pack(">IIBBBBB", WIDTH, HEIGHT, 8, 2, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", header)
        + chunk(b"IDAT", zlib.compress(raw, 9))
        + chunk(b"IEND", b"")
    )


def main():
    _, drawn = shapes(SOURCE.read_text())
    rows = picture(drawn)
    TARGET.parent.mkdir(parents=True, exist_ok=True)
    TARGET.write_bytes(png(rows))
    print(f"{TARGET.relative_to(ROOT)}: {TARGET.stat().st_size} bytes")
    return 0


if __name__ == "__main__":
    sys.exit(main())
