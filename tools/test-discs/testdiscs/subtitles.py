"""Presentation Graphics subtitles, one centred line of text at a time."""

import struct

from .draw import Bitmap, run_lengths
from .menu import SECOND, yuva

_PALETTE = {1: yuva(0, 0, 0, 160), 2: yuva(255, 255, 255)}


def _segment(pts, kind, payload):
    return b"PG" + struct.pack(">IIBH", pts, pts, kind, len(payload)) + payload


def encode(lines, y=900):
    """`lines` holds (start seconds, end seconds, text)."""
    out = b""
    for number, (start, end, text) in enumerate(lines):
        bitmap = Bitmap(36 * len(text) + 40, 72, 1).text(text, 6, 2)
        x = (1920 - bitmap.width) // 2
        window = struct.pack(">BBHHHH", 1, 0, x, y, bitmap.width, bitmap.height)
        show, hide = int(start * SECOND), int(end * SECOND)
        head = struct.pack(">HHBH", 1920, 1080, 1 << 4, 2 * number)
        out += _segment(show, 0x16, head + struct.pack(">BBBBHBBHH", 0x80, 0, 0, 1, 0, 0, 0, x, y))
        out += _segment(show, 0x17, window)
        out += _segment(show, 0x14, b"\0\0" + b"".join(bytes([i, *c]) for i, c in _PALETTE.items()))
        data = struct.pack(">HH", bitmap.width, bitmap.height) + run_lengths(bitmap)
        out += _segment(show, 0x15, struct.pack(">HBB", 0, 0, 0xC0) + struct.pack(">I", len(data))[1:] + data)
        out += _segment(show, 0x80, b"")
        head = struct.pack(">HHBH", 1920, 1080, 1 << 4, 2 * number + 1)
        out += _segment(hide, 0x16, head + bytes(4)) + _segment(hide, 0x17, window) + _segment(hide, 0x80, b"")
    return out
