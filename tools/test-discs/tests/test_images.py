import random
import struct
import tempfile
import unittest
import zlib
from pathlib import Path

from testdiscs import images


def _filtered(kind, row, above):
    out = bytearray([kind])
    for i, value in enumerate(row):
        left, corner = (row[i - 4], above[i - 4]) if i >= 4 else (0, 0)
        up, straight = above[i], left + above[i] - corner
        nearest = min((left, up, corner), key=lambda c: abs(straight - c))
        out.append((value - [0, left, up, (left + up) // 2, nearest][kind]) & 255)
    return bytes(out)


class PngTest(unittest.TestCase):
    def test_reads_every_row_filter(self):
        stride = images.WIDTH * 4
        rows = [random.Random(y).randbytes(stride) for y in range(5)] + [bytes(stride)] * (images.HEIGHT - 5)
        above = [bytes(stride)] + rows
        packed = b"".join(_filtered(y, rows[y], above[y]) for y in range(5))
        packed += b"".join(b"\0" + row for row in rows[5:])
        header = struct.pack(">IIBBBBB", images.WIDTH, images.HEIGHT, 8, 6, 0, 0, 0)
        chunks = images._chunk(b"IHDR", header) + images._chunk(b"IDAT", zlib.compress(packed)) + images._chunk(b"IEND", b"")
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "picture.png"
            path.write_bytes(b"\x89PNG\r\n\x1a\n" + chunks)
            self.assertEqual(images.read_png(path), b"".join(rows))


if __name__ == "__main__":
    unittest.main()
