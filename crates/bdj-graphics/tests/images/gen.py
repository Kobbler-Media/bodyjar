#!/usr/bin/env python3
"""Write the pictures the decoder tests load. Their expected pixels are written by hand in
decode.rs. Usage: python3 gen.py [name ...] writes all of them or only those named."""

import io
import struct
import sys
import zlib
from pathlib import Path

from PIL import Image

HERE = Path(__file__).parent


def save(name, data):
    if len(sys.argv) == 1 or name in sys.argv:
        (HERE / name).write_bytes(data)
        print(f"wrote {name} ({len(data)} bytes)")


def chunk(name, data):
    return struct.pack(">I", len(data)) + name + data + struct.pack(">I", zlib.crc32(name + data))


def png(name, width, height, color_type, bit_depth, rows, extra=b"", interlace=0):
    header = struct.pack(">IIBBBBB", width, height, bit_depth, color_type, 0, 0, interlace)
    data = zlib.compress(b"".join(b"\0" + row for row in rows), 9)
    save(name, b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + extra + chunk(b"IDAT", data) + chunk(b"IEND", b""))


def pillow(name, image, **options):
    data = io.BytesIO()
    image.save(data, **options)
    save(name, data.getvalue())


# Entry 1 of the palette is transparent.
palette = bytes([255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 0])
png("palette8-trns.png", 4, 2, 3, 8, [bytes([0, 1, 2, 3]), bytes([3, 0, 1, 2])],
    chunk(b"PLTE", palette) + chunk(b"tRNS", bytes([255, 0, 255, 255])))
png("palette2.png", 4, 1, 3, 2, [bytes([0b00011011])], chunk(b"PLTE", palette))
png("gray8-trns.png", 4, 1, 0, 8, [bytes([0, 128, 255, 128])], chunk(b"tRNS", struct.pack(">H", 128)))
png("graya8.png", 4, 1, 4, 8, [bytes([10, 255, 80, 128, 160, 64, 255, 0])])
png("rgba8.png", 2, 2, 6, 8, [bytes([255, 0, 0, 255, 0, 255, 0, 128]), bytes([0, 0, 255, 64, 255, 255, 255, 0])])
png("gray4.png", 4, 1, 0, 4, [bytes([0x05, 0xAF])])
png("sixteen-bit.png", 2, 1, 2, 16, [struct.pack(">6H", 0xFF80, 0, 0x1234, 0, 0xFFFF, 0x7F00)])
# Adam7 passes 1, 6 and 7 of a 2x2 picture; the others are empty.
png("interlaced.png", 2, 2, 2, 8, [bytes([9, 9, 9]), bytes([20, 20, 20]), bytes([30, 30, 30, 40, 40, 40])], interlace=1)

BLOCKS = [(220, 30, 30), (30, 200, 60), (40, 60, 220), (240, 240, 40)]
blocks = Image.new("RGB", (8, 8))
for y in range(8):
    for x in range(8):
        blocks.putpixel((x, y), BLOCKS[y // 4 * 2 + x // 4])
pillow("jpeg-baseline.jpg", blocks, format="JPEG", quality=90, subsampling=0)
pillow("jpeg-progressive.jpg", blocks, format="JPEG", quality=90, subsampling=0, progressive=True)
pillow("jpeg-gray.jpg", Image.new("L", (8, 8), 100), format="JPEG", quality=90)
pillow("jpeg-cmyk.jpg", Image.new("CMYK", (8, 8), (0, 255, 255, 0)), format="JPEG", quality=90)

# Two frames; the first covers columns 1-2 of a 4x2 screen and index 0 is transparent.
frame = bytes([0x2C, 1, 0, 0, 0, 2, 0, 2, 0, 0, 2, 3, 0x44, 0x34, 0x05, 0])
control = bytes([0x21, 0xF9, 4, 1, 0, 0, 0, 0])
save("offset.gif", b"GIF89a" + struct.pack("<HHBBB", 4, 2, 0x81, 0, 0) + palette + control + frame + control + frame + b";")

# The pictures the platform tests draw.
menu = Image.new("RGB", (16, 16))
for y in range(16):
    for x in range(16):
        if 4 <= x < 12 and 4 <= y < 12:
            menu.putpixel((x, y), (0, 200, 0))
        elif x % 2 == 0 and y % 2 == 0:
            menu.putpixel((x, y), (200, 0, 0))
        else:
            menu.putpixel((x, y), (0, 0, 200))
pillow("menu.jpg", menu, format="JPEG", quality=95, subsampling=0)

def menu_px(x, y):
    if x < 2 or y < 2 or x > 13 or y > 13:
        return (0, 0, 255, 0)
    if 5 <= x <= 10 and 5 <= y <= 10:
        return (0, 200, 0, 255)
    return (200, 0, 0, 255)


rows = []
for y in range(16):
    rows.append(b"".join(bytes(menu_px(x, y)) for x in range(16)))
png("menu.png", 16, 16, 6, 8, rows)

bands = []
for y in range(1080):
        c = (y * 7) % 256
        bands.append(bytes([c, (c * 3) % 256, 255 - c]) * 1920)
png("hd1080.png", 1920, 1080, 2, 8, bands)