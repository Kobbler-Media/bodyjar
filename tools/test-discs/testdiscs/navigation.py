"""HDMV navigation commands, MovieObject.bdmv and index.bdmv."""

import struct
from dataclasses import dataclass, field

BRANCH, COMPARE, SET = 0, 1, 2
GOTO, JUMP, PLAY = 0, 1, 2
ASSIGN, SYSTEM = 0, 1


@dataclass(frozen=True)
class Reg:
    raw: int


def gpr(number):
    return Reg(number)


def psr(number):
    return Reg(0x80000000 | number)


def _command(group, sub, dst=None, src=None, branch=0, compare=0, setter=0):
    operands = 2 if src is not None else 1 if dst is not None else 0
    immediate, values = 0, []
    for flag, operand in ((0x80, dst), (0x40, src)):
        if isinstance(operand, Reg):
            values.append(operand.raw)
        else:
            immediate |= flag if operand is not None else 0
            values.append(operand or 0)
    head = operands << 5 | group << 3 | sub
    return struct.pack(">BBBBII", head, immediate | branch, compare, setter, *values)


def _branch(sub, option):
    return lambda dst=None, src=None: _command(BRANCH, sub, dst, src, branch=option)


nop, goto, stop = (_branch(GOTO, n) for n in range(3))
jump_object, jump_title, call_object, call_title, resume = (_branch(JUMP, n) for n in range(5))
play, play_item, play_mark, terminate_playlist, link_item, link_mark = (_branch(PLAY, n) for n in range(6))

_COMPARE = {"bc": 1, "eq": 2, "ne": 3, "ge": 4, "gt": 5, "le": 6, "lt": 7}


def when(left, operator, right):
    """Skips the next command unless the comparison holds."""
    return _command(COMPARE, 0, left, right, compare=_COMPARE[operator])


_SET = ["move", "swap", "add", "sub", "mul", "div", "mod", "rnd", "and", "or", "xor", "bitset", "bitclr", "shl", "shr"]


def assign(operator, dst, src):
    return _command(SET, ASSIGN, dst, src, setter=1 + _SET.index(operator))


def _system(number, dst=None, src=None):
    return _command(SET, SYSTEM, dst, src, setter=number)


def set_stream(audio=None, subtitle=None, subtitle_on=False, menu=None, angle=None):
    dst = 0x4000 if subtitle_on else 0
    src = 0
    if audio is not None:
        dst |= 0x80000000 | audio << 16
    if subtitle is not None:
        dst |= 0x8000 | subtitle
    if menu is not None:
        src |= 0x80000000 | menu << 16
    if angle is not None:
        src |= 0x8000 | angle
    return _system(1, dst, src)


def set_page(page=None, button=None, effects=True):
    dst = 0 if button is None else 0x80000000 | button
    src = 0 if page is None else 0x80000000 | page
    return _system(3, dst, src if effects else src | 0x40000000)


def enable_button(button):
    return _system(4, button)


def disable_button(button):
    return _system(5, button)


def set_secondary_video(shown, stream=None, size=None):
    """Size 0 leaves the window to the playlist's metadata; 15 is full screen."""
    dst = 0x40000000 if shown else 0
    if stream is not None:
        dst |= 0x80000000 | stream
    if size is not None:
        dst |= 0x800000 | size << 16
    return _system(6, dst, 0)


def popup_off():
    return _system(7)


@dataclass
class MovieObject:
    commands: list
    resume_intention: bool = False
    menu_call_masked: bool = False
    title_search_masked: bool = False

    def encode(self):
        flags = self.resume_intention << 15 | self.menu_call_masked << 14 | self.title_search_masked << 13
        return struct.pack(">HH", flags, len(self.commands)) + b"".join(self.commands)


def movie_objects(objects, version=b"0200"):
    body = struct.pack(">IH", 0, len(objects)) + b"".join(o.encode() for o in objects)
    return b"MOBJ" + version + bytes(32) + struct.pack(">I", len(body)) + body


@dataclass(frozen=True)
class Hdmv:
    movie_object: int
    interactive: bool = False


@dataclass(frozen=True)
class Bdj:
    name: str
    interactive: bool = False


NOTHING = Hdmv(0xFFFF)


def _index_entry(target):
    if isinstance(target, Bdj):
        return struct.pack(">IBx5sx", 2 << 30, (3 if target.interactive else 2) << 6, target.name.encode())
    return struct.pack(">IBxHI", 1 << 30, target.interactive << 6, target.movie_object, 0)


@dataclass
class Index:
    first_play: object = NOTHING
    top_menu: object = NOTHING
    titles: list = field(default_factory=list)
    video_format: int = 0
    frame_rate: int = 0
    version: bytes = b"0200"
    uhd: bool = False

    def encode(self):
        dynamic_range = 1 if self.uhd else 0
        app_info = struct.pack(">IBB32s", 34, dynamic_range, self.video_format << 4 | self.frame_rate, b"bodyjar test disc")
        entries = _index_entry(self.first_play) + _index_entry(self.top_menu)
        entries += struct.pack(">H", len(self.titles)) + b"".join(_index_entry(t) for t in self.titles)
        indexes_at = 40 + len(app_info)
        indexes = struct.pack(">I", len(entries)) + entries
        extension_at, extension = 0, b""
        if self.uhd:
            # Extension 3.1: UHD disc type 5, 2160p present, HDR10 present.
            payload = struct.pack(">IBBBBI", 8, 0x51, 0, 0x01, 0, 0)
            head = 24
            extension = struct.pack(">IIxxxBHHII", head - 4 + len(payload), head, 1, 3, 1, head, len(payload)) + payload
            indexes += bytes(-len(indexes) % 4)
            extension_at = indexes_at + len(indexes)
        header = b"INDX" + self.version + struct.pack(">II", indexes_at, extension_at) + bytes(24)
        return header + app_info + indexes + extension
