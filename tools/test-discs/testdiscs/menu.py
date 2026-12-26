"""Interactive Graphics streams, written as the PG-framed segments tsMuxer reads."""

import struct
from dataclasses import dataclass, field

from .draw import run_lengths

PALETTE, OBJECT, COMPOSITION, END = 0x14, 0x15, 0x18, 0x80
NONE = 0xFFFF
SECOND = 90000


@dataclass
class Button:
    id: int
    x: int
    y: int
    normal: object
    selected: object
    activated: object = None
    commands: list = field(default_factory=list)
    up: int = None
    down: int = None
    left: int = None
    right: int = None
    number: int = NONE
    auto: bool = False
    repeat: bool = False
    selected_sound: int = 0xFF
    activated_sound: int = 0xFF

    @staticmethod
    def _range(objects):
        if objects is None:
            return NONE, NONE
        return objects if isinstance(objects, tuple) else (objects, objects)

    def encode(self):
        neighbours = [self.id if n is None else n for n in (self.up, self.down, self.left, self.right)]
        repeat = self.repeat << 7
        out = struct.pack(">HHBHH4H", self.id, self.number, self.auto << 7, self.x, self.y, *neighbours)
        out += struct.pack(">HHB", *self._range(self.normal), repeat)
        out += struct.pack(">BHHB", self.selected_sound, *self._range(self.selected), repeat)
        out += struct.pack(">BHH", self.activated_sound, *self._range(self.activated))
        return out + struct.pack(">H", len(self.commands)) + b"".join(self.commands)


@dataclass
class Group:
    """A button overlap group: at most one of its buttons is valid at a time."""

    buttons: list
    default: int = None

    def encode(self):
        default = self.buttons[0].id if self.default is None else self.default
        return struct.pack(">HB", default, len(self.buttons)) + b"".join(b.encode() for b in self.buttons)


@dataclass
class Effect:
    seconds: float
    objects: list
    palette: int = 0

    def encode(self):
        out = struct.pack(">I", int(self.seconds * SECOND))[1:] + bytes([self.palette, len(self.objects)])
        return out + b"".join(struct.pack(">HBBHH", o, 0, 0, x, y) for o, x, y in self.objects)


@dataclass
class Page:
    id: int
    groups: list
    selected: int = NONE
    activated: int = NONE
    effects_in: list = field(default_factory=list)
    effects_out: list = field(default_factory=list)
    window: tuple = (0, 0, 0, 0)
    animation: int = 0
    palette: int = 0
    uo_mask: int = 0

    def _sequence(self, effects):
        if not effects:
            return bytes(2)
        return struct.pack(">BB4HB", 1, 0, *self.window, len(effects)) + b"".join(e.encode() for e in effects)

    def encode(self):
        out = struct.pack(">BBQ", self.id, 0, self.uo_mask)
        out += self._sequence(self.effects_in) + self._sequence(self.effects_out)
        out += struct.pack(">BHHBB", self.animation, self.selected, self.activated, self.palette, len(self.groups))
        return out + b"".join(g.encode() for g in self.groups)


@dataclass
class Menu:
    pages: list = field(default_factory=list)
    objects: list = field(default_factory=list)
    palettes: list = field(default_factory=list)
    popup: bool = False
    preloaded: bool = False
    user_timeout: float = 0
    size: tuple = (1920, 1080)
    rate: int = 1

    def add(self, bitmap):
        self.objects.append(bitmap)
        return len(self.objects) - 1

    def _composition(self):
        body = bytes([self.preloaded << 7 | self.popup << 6])
        if not self.preloaded:
            body += bytes(10)
        body += struct.pack(">I", int(self.user_timeout * SECOND))[1:]
        body += bytes([len(self.pages)]) + b"".join(p.encode() for p in self.pages)
        head = struct.pack(">HHBHBB", *self.size, self.rate << 4, 0, 0x80, 0xC0)
        return head + struct.pack(">I", len(body))[1:] + body

    def segments(self, present=SECOND // 2):
        """(pts, dts, type, payload); the composition decodes first and shows at `present`."""
        clock = 900
        yield present, clock, COMPOSITION, self._composition()
        for number, palette in enumerate(self.palettes):
            entries = b"".join(bytes([i, *yuva]) for i, yuva in sorted(palette.items()))
            yield clock, clock, PALETTE, bytes([number, 0]) + entries
        for number, bitmap in enumerate(self.objects):
            data = struct.pack(">HH", bitmap.width, bitmap.height) + run_lengths(bitmap)
            data = struct.pack(">I", len(data))[1:] + data
            chunks = [data[i:i + 65000] for i in range(0, len(data), 65000)]
            for i, chunk in enumerate(chunks):
                sequence = (i == 0) << 7 | (i == len(chunks) - 1) << 6
                yield clock + 90, clock, OBJECT, struct.pack(">HBB", number, 0, sequence) + chunk
            clock += 90
        yield clock, clock, END, b""

    def encode(self):
        out = b""
        for pts, dts, kind, payload in self.segments():
            out += b"PG" + struct.pack(">IIBH", pts, dts, kind, len(payload)) + payload
        return out


def yuva(red, green, blue, alpha=255):
    """BT.709 limited range, in the Y, Cr, Cb, T order palettes use."""
    luma = 0.2126 * red + 0.7152 * green + 0.0722 * blue
    cr, cb = (red - luma) / 1.5748, (blue - luma) / 1.8556
    return round(16 + luma * 219 / 255), round(128 + cr * 224 / 255), round(128 + cb * 224 / 255), alpha
