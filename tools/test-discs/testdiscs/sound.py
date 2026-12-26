"""sound.bdmv: the click sounds menus trigger by number."""

import math
import struct


def sounds(frequencies, milliseconds=60):
    index, data = b"", b""
    for frequency in frequencies:
        count = 48 * milliseconds
        samples = [round(9000 * math.sin(2 * math.pi * frequency * n / 48000) * (1 - n / count)) for n in range(count)]
        pcm = b"".join(struct.pack(">hh", s, s) for s in samples)
        index += struct.pack(">BBII", 3 << 4 | 1, 1 << 6, len(data), len(pcm))
        data += pcm
    index = struct.pack(">IBB", 2 + len(index), 0, len(frequencies)) + index
    return b"BCLK0200" + struct.pack(">II", 40 + len(index), 0) + bytes(24) + index + data
