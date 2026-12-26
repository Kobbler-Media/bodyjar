"""Clips holding only an interactive graphics stream, for menus loaded through a sub-path.

tsMuxer needs a video or audio track, so the menu is muxed with one and the other packets are then dropped."""

import struct

from .menu import SECOND

IG_PID, PMT_PID, PCR_PID = 0x1400, 0x0100, 0x1001
PACKET = 192


def _crc32(data):
    crc = 0xFFFFFFFF
    for byte in data:
        crc ^= byte << 24
        for _ in range(8):
            crc = (crc << 1 ^ 0x04C11DB7 if crc & 0x80000000 else crc << 1) & 0xFFFFFFFF
    return struct.pack(">I", crc)


def _pid(packet):
    return struct.unpack_from(">H", packet, 5)[0] & 0x1FFF


def _program_map(packet):
    registration = b"\x05\x04HDMV"
    streams = struct.pack(">BHH", 0x91, 0xE000 | IG_PID, 0xF000)
    body = struct.pack(">HBBBHH", 1, 0xC1, 0, 0, 0xE000 | PCR_PID, 0xF000 | len(registration)) + registration + streams
    section = struct.pack(">BH", 2, 0xB000 | len(body) + 4) + body
    section += _crc32(section)
    return packet[:8] + (b"\0" + section).ljust(184, b"\xff")


def strip_to_menu(stream):
    packets = [stream[i:i + PACKET] for i in range(0, len(stream), PACKET)]
    kept = [p for p in packets if _pid(p) in (0, 0x1F, PMT_PID, PCR_PID, IG_PID)]
    kept = [_program_map(p) if _pid(p) == PMT_PID and p[5] & 0x40 else p for p in kept]
    kept = [p for p in kept if _pid(p) != PMT_PID or p[5] & 0x40]
    filler = kept[-1][:4] + b"\x47\x1f\xff\x10" + b"\xff" * 184
    return b"".join(kept) + filler * (-len(kept) % 32)


def clip_info(stream, start, end):
    """A CLPI file for a stripped stream; times are on the 45 kHz clock."""
    count = len(stream) // PACKET
    first = next(i for i in range(count) if _pid(stream[i * PACKET:(i + 1) * PACKET]) == IG_PID)
    clip = struct.pack(">HBBIII", 0, 1, 7, 0, 48_000_000 // 8, count) + bytes(128)
    clip += struct.pack(">HB4s25x", 30, 0x80, b"HDMV")
    sequence = struct.pack(">BBIBB", 0, 1, 0, 1, 0) + struct.pack(">HIII", PCR_PID, 0, start, end)
    coding = bytes([0x91]) + b"eng" + bytes(17)
    program = struct.pack(">BBIHBB", 0, 1, 0, PMT_PID, 1, 0) + struct.pack(">HB", IG_PID, len(coding)) + coding
    pts = 2 * start + SECOND // 2
    coarse = struct.pack(">II", pts >> 19 & 0x3FFF, 0)
    fine = struct.pack(">I", 1 << 28 | (pts >> 9 & 0x7FF) << 17 | first & 0x1FFFF)
    # One entry point: the only display set. Fine entries follow the coarse table.
    header = struct.pack(">BBH", 0, 1, IG_PID) + (7 << 34 | 1 << 18 | 1).to_bytes(6, "big")
    header += struct.pack(">I", 2 + 12)
    entries = struct.pack(">H", 1) + header + struct.pack(">I", 4 + len(coarse)) + coarse + fine
    sections = [struct.pack(">I", len(s)) + s for s in (clip, sequence, program, entries)]
    sections.append(struct.pack(">I", 0))
    offsets, position = [], 40
    for section in sections:
        offsets.append(position)
        position += len(section)
    return b"HDMV0200" + struct.pack(">5I", *offsets[1:], 0) + bytes(12) + b"".join(sections)
