#!/usr/bin/env python3
"""Writes acceptance-art.png, 64x64 RGBA. Run it in this directory.

It is apart from gen.py because it needs no Pillow and always writes the same bytes. The table in art_px() is the
source of the pixels that crates/bdj-platform/tests/drawing/acceptance.rs and tests/frames/verify_frames.py expect.
"""

import struct
import zlib
from pathlib import Path

HERE = Path(__file__).parent

W = H = 64

# Magenta, so that a decoder or blit that drops alpha shows up on the black scene.
TRANSPARENT = (255, 0, 255, 0)
WHITE = (255, 255, 255, 255)
GREEN = (0, 200, 0, 255)
RED = (200, 0, 0, 255)
BLUE = (0, 0, 200, 255)


def art_px(x: int, y: int):
    """The first rule that matches wins."""
    if x < 4 or y < 4 or x > 59 or y > 59:
        return TRANSPARENT
    if 31 <= x <= 32 and 31 <= y <= 32:
        return WHITE
    if 24 <= x <= 39 and 24 <= y <= 39:
        return GREEN
    if min(x - 4, 59 - x, y - 4, 59 - y) < 4:
        return RED
    return BLUE


def chunk(name: bytes, data: bytes) -> bytes:
    return (
        struct.pack(">I", len(data))
        + name
        + data
        + struct.pack(">I", zlib.crc32(name + data) & 0xFFFFFFFF)
    )


def main() -> None:
    # Filter 0 on every row.
    rows = []
    for y in range(H):
        rows.append((0, b"".join(bytes(art_px(x, y)) for x in range(W))))
    ihdr = struct.pack(">IIBBBBB", W, H, 8, 6, 0, 0, 0)  # 8-bit RGBA
    idat = zlib.compress(b"".join(bytes([f]) + d for f, d in rows), 9)
    out = (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", ihdr)
        + chunk(b"IDAT", idat)
        + chunk(b"IEND", b"")
    )
    (HERE / "acceptance-art.png").write_bytes(out)
    print(f"wrote acceptance-art.png ({len(out)} bytes)")


if __name__ == "__main__":
    main()
