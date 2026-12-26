"""MPLS playlists: play items, angles, stills, sub-paths and marks."""

import struct
from dataclasses import dataclass, field

MPEG2, AVC, HEVC, AC3, PG, IG = 0x02, 0x1B, 0x24, 0x81, 0x90, 0x91


@dataclass(frozen=True)
class Stream:
    coding: int
    pid: int
    attributes: bytes
    sub_path: int = None

    def encode(self):
        if self.sub_path is None:
            entry = struct.pack(">BH6x", 1, self.pid)
        else:
            entry = struct.pack(">BBBH4x", 2, self.sub_path, 0, self.pid)
        attributes = (bytes([self.coding]) + self.attributes).ljust(5, b"\0")
        return bytes([len(entry)]) + entry + bytes([len(attributes)]) + attributes


def video(pid, video_format, rate, coding=AVC, hdr10=False):
    return Stream(coding, pid, bytes([video_format << 4 | rate, 0x12 if hdr10 else 0]))


def audio(pid, language, layout=3):
    return Stream(AC3, pid, bytes([layout << 4 | 1]) + language.encode())


def subtitle(pid, language):
    return Stream(PG, pid, language.encode())


def menu(pid, language="eng", sub_path=None):
    return Stream(IG, pid, language.encode(), sub_path)


@dataclass
class PlayItem:
    clip: str
    start: int
    end: int
    streams: list
    still: object = None
    angles: list = field(default_factory=list)
    connection: int = 1
    uo_mask: int = 0

    def encode(self):
        still_mode, still_time = {None: (0, 0), "infinite": (2, 0)}.get(self.still, (1, self.still))
        out = self.clip.encode() + b"M2TS"
        out += struct.pack(">HBII", bool(self.angles) << 4 | self.connection, 0, self.start, self.end)
        out += struct.pack(">QBBH", self.uo_mask, 0, still_mode, still_time)
        if self.angles:
            out += bytes([1 + len(self.angles), 0])
            out += b"".join(a.encode() + b"M2TS\0" for a in self.angles)
        kinds = [(MPEG2, AVC, HEVC), (AC3,), (PG,), (IG,)]
        grouped = [[s for s in self.streams if s.coding in kind] for kind in kinds]
        table = bytes(2) + bytes(len(g) for g in grouped) + bytes(8)
        table += b"".join(s.encode() for group in grouped for s in group)
        out += struct.pack(">H", len(table)) + table
        return struct.pack(">H", len(out)) + out


@dataclass
class SubPath:
    """One single-clip sub-path; kind 3 is an out-of-mux interactive graphics menu."""

    clip: str
    start: int
    end: int
    sync_item: int = 0
    sync_time: int = 0
    kind: int = 3

    def encode(self):
        item = self.clip.encode() + b"M2TS"
        item += struct.pack(">IBIIHI", 1 << 1, 0, self.start, self.end, self.sync_item, self.sync_time)
        body = struct.pack(">BBHBBH", 0, self.kind, 0, 0, 1, len(item)) + item
        return struct.pack(">I", len(body)) + body


@dataclass
class Playlist:
    items: list
    marks: list = field(default_factory=list)
    sub_paths: list = field(default_factory=list)
    uo_mask: int = 0
    version: bytes = b"0200"

    def encode(self):
        app = struct.pack(">IBBHQH", 14, 0, 1, 0, self.uo_mask, 0)
        body = struct.pack(">HHH", 0, len(self.items), len(self.sub_paths))
        body += b"".join(x.encode() for x in self.items + self.sub_paths)
        body = struct.pack(">I", len(body)) + body
        marks = struct.pack(">H", len(self.marks))
        for item, time in self.marks:
            marks += struct.pack(">BBHIHI", 0, 1, item, time, 0xFFFF, 0)
        marks = struct.pack(">I", len(marks)) + marks
        list_at = 40 + len(app)
        header = b"MPLS" + self.version + struct.pack(">III", list_at, list_at + len(body), 0) + bytes(20)
        return header + app + body + marks


_OPERATIONS = ["menu_call", "title_search", "chapter_search", "time_search", "skip_next", "skip_back"]


def forbid(*operations):
    return sum(1 << 63 - _OPERATIONS.index(name) for name in operations)
