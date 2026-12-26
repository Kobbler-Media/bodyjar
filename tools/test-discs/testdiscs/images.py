"""Reading the driver's raw frames and comparing PNGs, with the standard library only."""

import struct
import zlib

WIDTH, HEIGHT = 1920, 1080


def _chunk(kind, data):
    return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))


def write_png(path, rgba, width=WIDTH, height=HEIGHT):
    stride = width * 4
    rows, previous = [], bytes(stride)
    for y in range(height):
        row = rgba[y * stride:(y + 1) * stride]
        # Filter 2 (up) turns repeated rows into zeros, which is most of a menu.
        difference = (int.from_bytes(row, "big") ^ int.from_bytes(previous, "big"))
        if difference == 0:
            rows.append(b"\2" + bytes(stride))
        else:
            rows.append(b"\0" + row)
        previous = row
    header = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    data = zlib.compress(b"".join(rows), 9)
    path.write_bytes(b"\x89PNG\r\n\x1a\n" + _chunk(b"IHDR", header) + _chunk(b"IDAT", data) + _chunk(b"IEND", b""))


def _unfilter(kind, line, above, step=4):
    """Undoes one of PNG's row filters."""
    if kind == 0:
        return line
    if kind == 2 and not any(line):
        return above
    row = bytearray(line)
    for i, difference in enumerate(line):
        left, up, corner = (row[i - step], above[i], above[i - step]) if i >= step else (0, above[i], 0)
        if kind == 1:
            guess = left
        elif kind == 2:
            guess = up
        elif kind == 3:
            guess = (left + up) // 2
        else:
            guess = min((left, up, corner), key=lambda c: abs(left + up - corner - c))
        row[i] = (difference + guess) & 255
    return bytes(row)


def read_png(path):
    """RGBA pictures of the screen's size, not interlaced."""
    data = path.read_bytes()
    at, packed = 8, b""
    while at < len(data):
        length, kind = struct.unpack_from(">I4s", data, at)
        if kind == b"IDAT":
            packed += data[at + 8:at + 8 + length]
        at += 12 + length
    raw, stride, out, previous = zlib.decompress(packed), WIDTH * 4, [], bytes(WIDTH * 4)
    for y in range(HEIGHT):
        line = raw[y * (stride + 1):(y + 1) * (stride + 1)]
        previous = _unfilter(line[0], line[1:], previous)
        out.append(previous)
    return b"".join(out)


def near(left, right, tolerance):
    return len(left) == len(right) and all(abs(a - b) <= tolerance for a, b in zip(left, right))


def difference(left, right, tolerance):
    """The share of pixels with any channel further apart than the tolerance."""
    if left == right:
        return 0.0
    stride, wrong = WIDTH * 4, 0
    for y in range(HEIGHT):
        a, b = left[y * stride:(y + 1) * stride], right[y * stride:(y + 1) * stride]
        if a != b:
            far = {i // 4 for i in range(stride) if abs(a[i] - b[i]) > tolerance}
            wrong += len(far)
    return wrong / (WIDTH * HEIGHT)
