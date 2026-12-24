#!/usr/bin/env python3
"""Draws the STEArMh icon and writes every file the builds use.

Needs `rsvg-convert` (librsvg). Run it after changing the drawing:

    python3 packaging/icon/build.py
"""

import math
import pathlib
import struct
import subprocess

ROOT = pathlib.Path(__file__).resolve().parents[2]
ICON = ROOT / "packaging/icon"
ASSETS = ROOT / "crates/stearmh-app/assets/icon"

TILE = "#15181d"
MARK = "#ffffff"

# The mark is drawn round (0, 0) in a 256 unit box: a crank arm with a small
# joint at the lower left and the six-petal RMH flower in the big joint.
BIG = (32, -32, 84)
SMALL = (-76, 76, 36)
PIN = 15


def n(value):
    return f"{value:.2f}".rstrip("0").rstrip(".")


def arm(x1, y1, r1, x2, y2, r2):
    """The tapered body that joins two circles."""
    turn = math.atan2(y2 - y1, x2 - x1)
    lean = math.acos((r1 - r2) / math.hypot(x2 - x1, y2 - y1))
    points = [
        (x + r * math.cos(turn + side), y + r * math.sin(turn + side))
        for x, y, r, side in (
            (x1, y1, r1, lean),
            (x2, y2, r2, lean),
            (x2, y2, r2, -lean),
            (x1, y1, r1, -lean),
        )
    ]
    return "M" + "L".join(f"{n(x)} {n(y)}" for x, y in points) + "Z"


def petal(length):
    """One petal pointing up, from just off the centre to its tip."""
    start, width = length * 0.13, length * 0.315
    low, high = start + (length - start) * 0.3, start + (length - start) * 0.72
    return (
        f"M0 {n(-start)}C{n(-width)} {n(-low)} {n(-width)} {n(-high)} 0 {n(-length)}"
        f"C{n(width)} {n(-high)} {n(width)} {n(-low)} 0 {n(-start)}Z"
    )


def svg(inset, radius, scale):
    """The mark on a rounded tile, in a 1024 box."""
    side = 1024 - 2 * inset
    bx, by, br = BIG
    sx, sy, sr = SMALL
    petals = "".join(
        f'<path transform="rotate({a})" d="{petal(66)}"/>' for a in range(0, 360, 60)
    )
    # The outline spans -112..116 across and -116..112 down: centre it.
    return f"""<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024" viewBox="0 0 1024 1024">
<rect x="{inset}" y="{inset}" width="{side}" height="{side}" rx="{radius}" fill="{TILE}"/>
<g transform="translate(512 512) scale({scale}) translate(-2 2)">
<g fill="{MARK}"><circle cx="{bx}" cy="{by}" r="{br}"/><circle cx="{sx}" cy="{sy}" r="{sr}"/><path d="{arm(bx, by, 52, sx, sy, 26)}"/></g>
<g fill="{TILE}"><circle cx="{sx}" cy="{sy}" r="{PIN}"/><g transform="translate({bx} {by})">{petals}</g></g>
</g>
</svg>
"""


def png(source, size):
    return subprocess.run(
        ["rsvg-convert", "-w", str(size), "-h", str(size), str(source)],
        check=True,
        capture_output=True,
    ).stdout


def ico(images):
    offset = 6 + 16 * len(images)
    head, body = struct.pack("<HHH", 0, 1, len(images)), b""
    for size, data in images:
        edge = size % 256
        head += struct.pack("<BBBBHHII", edge, edge, 0, 0, 1, 32, len(data), offset + len(body))
        body += data
    return head + body


def icns(images):
    body = b"".join(kind + struct.pack(">I", len(data) + 8) + data for kind, data in images)
    return b"icns" + struct.pack(">I", len(body) + 8) + body


def main():
    ASSETS.mkdir(parents=True, exist_ok=True)
    # Windows and Linux icons fill their box; small ones give the mark more of it.
    tile, small, mac = ICON / "stearmh.svg", ICON / "stearmh-small.svg", ICON / "stearmh-macos.svg"
    tile.write_text(svg(0, 230, 2.95))
    small.write_text(svg(0, 200, 3.75))
    # Apple's grid: an 824 tile centred in 1024.
    mac.write_text(svg(100, 185, 2.4))

    (ASSETS / "stearmh.png").write_bytes(png(tile, 256))
    (ASSETS / "stearmh-macos.png").write_bytes(png(mac, 512))
    sizes = [16, 20, 24, 32, 40, 48, 64, 256]
    (ASSETS / "stearmh.ico").write_bytes(
        ico([(s, png(small if s <= 32 else tile, s)) for s in sizes])
    )
    kinds = {
        b"ic11": 32, b"ic12": 64, b"ic07": 128, b"ic13": 256,
        b"ic08": 256, b"ic14": 512, b"ic09": 512, b"ic10": 1024,
    }
    (ROOT / "packaging/macos/STEArMh.icns").write_bytes(
        icns([(kind, png(mac, size)) for kind, size in kinds.items()])
    )


if __name__ == "__main__":
    main()
