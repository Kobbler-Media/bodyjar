"""BDJO files: which xlets a BD-J title runs and what they may touch."""

import struct
from dataclasses import dataclass, field


def _padded(text):
    data = bytes([len(text)]) + text.encode()
    return data + bytes(len(data) % 2)


@dataclass
class Application:
    initial_class: str
    jar: str = "00000"
    app_id: int = 0x4000
    organisation: int = 0x7FFF0001
    autostart: bool = True
    parameters: list = field(default_factory=list)
    name: str = "test"
    priority: int = 3

    def encode(self):
        descriptor = struct.pack(">HHBBBx", 1 << 12, 1, 1, 0, 0)
        descriptor += struct.pack(">BB", self.priority, 3 << 6 | 3 << 4)
        names = b"eng" + bytes([len(self.name)]) + self.name.encode()
        descriptor += struct.pack(">H", len(names)) + names + bytes(len(names) % 2)
        descriptor += _padded("") + struct.pack(">H", 0)
        descriptor += _padded(self.jar) + _padded("") + _padded(self.initial_class)
        parameters = b"".join(bytes([len(p)]) + p.encode() for p in self.parameters)
        descriptor += bytes([len(parameters)]) + parameters + bytes((len(parameters) + 1) % 2)
        head = struct.pack(">BBIH", 1 if self.autostart else 2, 1 << 4, self.organisation, self.app_id)
        return head + struct.pack(">BxI4x", 0, len(descriptor)) + descriptor


def bdjo(applications, playlists=None, autostart_playlist=False, jars=("00000",), font=None,
         key_interest=0, menu_call_masked=False, version=b"0200"):
    """`playlists=None` leaves every playlist accessible."""
    terminal = (font or "*****").encode() + struct.pack(">BI", 1 << 4 | menu_call_masked << 3, 0)
    cache = struct.pack(">BB", len(jars), 0)
    cache += b"".join(struct.pack(">B5s3s3x", 1, jar.encode(), b"*.*") for jar in jars)
    names = playlists or []
    flags = len(names) << 21 | (playlists is None) << 20 | autostart_playlist << 19
    access = struct.pack(">I", flags) + b"".join(n.encode() + b"\0" for n in names)
    table = struct.pack(">BB", len(applications), 0) + b"".join(a.encode() for a in applications)
    sections = [struct.pack(">I", len(s)) + s for s in (terminal, cache, access, table)]
    sections.append(struct.pack(">I", key_interest))
    sections.append(struct.pack(">H", 1) + b".\0")
    offsets, position = [], 48
    for section in sections:
        offsets.append(position)
        position += len(section)
    return b"BDJO" + version + struct.pack(">6I", *offsets) + bytes(16) + b"".join(sections)
