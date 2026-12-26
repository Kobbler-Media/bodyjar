"""A UDF 2.50 image writer with a metadata partition, as pressed discs use."""

import struct
from binascii import crc_hqx
from pathlib import Path

BLOCK = 2048
PARTITION_START = 288
STAMP = struct.pack("<HHBBBBBBBB", 1 << 12, 2026, 1, 1, 0, 0, 0, 0, 0, 0)
FILE_ENTRY, METADATA_FILE, METADATA_MIRROR, DIRECTORY = 266, 250, 251, 4


def _tagged(number, location, body):
    tag = struct.pack("<HHBBHHHI", number, 3, 0, 0, 1, crc_hqx(body, 0), len(body), location)
    return tag[:4] + bytes([sum(tag) & 255]) + tag[5:] + body


def _entity(name, suffix=b""):
    return b"\0" + name.encode().ljust(23, b"\0") + suffix.ljust(8, b"\0")


_DOMAIN = _entity("*OSTA UDF Compliant", struct.pack("<HB", 0x0250, 3))
_WRITER = _entity("*bodyjar test discs")
_UDF_SUFFIX = struct.pack("<H", 0x0250)
_CHARSET = b"\0" + b"OSTA Compressed Unicode".ljust(63, b"\0")


def _dstring(text, size):
    data = b"\x08" + text.encode("latin-1")
    return data.ljust(size - 1, b"\0") + bytes([len(data)])


def _long_ad(length, block, partition):
    return struct.pack("<IIH6x", length, block, partition)


def _blocks(size):
    return (size + BLOCK - 1) // BLOCK


class _Node:
    def __init__(self, path, name):
        self.path, self.name = path, name
        self.children = [_Node(p, p.name) for p in sorted(path.iterdir())] if path.is_dir() else None
        self.size = 0 if self.children is not None else path.stat().st_size

    def walk(self):
        yield self
        for child in self.children or []:
            yield from child.walk()


def _file_entry(location, kind, size, extents, unique, links=1, long_form=True):
    allocation = b"".join(_long_ad(*e) if long_form else struct.pack("<II", *e[:2]) for e in extents)
    icb_tag = struct.pack("<IHHHBBIHH", 0, 4, 0, 1, 0, kind, 0, 0, 1 if long_form else 0)
    body = icb_tag + struct.pack("<IIIHBBI", 0xFFFFFFFF, 0xFFFFFFFF, 0x14A5, links, 0, 0, 0)
    body += struct.pack("<QQQ", size, size, _blocks(size)) + STAMP * 4
    body += struct.pack("<II", 1, 0) + bytes(16) + bytes(16) + _WRITER
    body += struct.pack("<QII", unique, 0, len(allocation)) + allocation
    return _tagged(FILE_ENTRY, location, body)


def _directory_data(node, parent, location):
    out = b""
    entries = [(parent, "", 0x0A)] + [(c, c.name, 2 if c.children is not None else 0) for c in node.children]
    for target, name, flags in entries:
        identifier = b"\x08" + name.encode("latin-1") if name else b""
        icb = struct.pack("<IIHHI", BLOCK, target.entry, 1, 0, target.unique)
        body = struct.pack("<HBB", 1, flags, len(identifier)) + icb + struct.pack("<H", 0) + identifier
        body += bytes(-(16 + len(body)) % 4)
        out += _tagged(257, location + len(out) // BLOCK, body)
    return out


def _volume_descriptors(label, start, partition_blocks, metadata_blocks, mirror_entry):
    file_set = _long_ad(BLOCK, 0, 1)
    physical = struct.pack("<BBHH", 1, 6, 1, 0)
    metadata = struct.pack("<BBH", 2, 64, 0) + _entity("*UDF Metadata Partition", _UDF_SUFFIX)
    metadata += struct.pack("<HHIIIIHBx", 1, 0, 0, mirror_entry, 0xFFFFFFFF, 32, 32, 1)
    maps = physical + metadata.ljust(64, b"\0")
    primary = struct.pack("<II", 1, 0) + _dstring(label, 32) + struct.pack("<HHHHII", 1, 1, 2, 2, 1, 1)
    primary += _dstring("0000000000000000" + label, 128) + _CHARSET * 2 + bytes(16) + bytes(32) + STAMP
    primary += _WRITER + bytes(64) + struct.pack("<IH", 0, 0) + bytes(22)
    implementation = struct.pack("<I", 2) + _entity("*UDF LV Info", _UDF_SUFFIX)
    implementation += (_CHARSET + _dstring(label, 128) + bytes(108) + _WRITER).ljust(460, b"\0")
    partition = struct.pack("<IHH", 3, 1, 0) + _entity("+NSR03") + bytes(128)
    partition += struct.pack("<III", 1, PARTITION_START, partition_blocks) + _WRITER + bytes(284)
    logical = struct.pack("<I", 4) + _CHARSET + _dstring(label, 128) + struct.pack("<I", BLOCK) + _DOMAIN + file_set
    logical += struct.pack("<II", len(maps), 2) + _WRITER + bytes(128) + struct.pack("<II", 2 * BLOCK, 64) + maps
    unallocated = struct.pack("<II", 5, 0)
    bodies = [(1, primary), (4, implementation), (5, partition), (6, logical), (7, unallocated), (8, bytes(496))]
    return [_tagged(number, start + i, body) for i, (number, body) in enumerate(bodies)]


def write(tree, image, label):
    root = _Node(Path(tree), "")
    nodes = list(root.walk())
    directories = [n for n in nodes if n.children is not None]
    files = [n for n in nodes if n.children is None]
    # Metadata partition: file set, terminator, entries, then directory contents.
    block = 2
    for number, node in enumerate(nodes):
        node.entry, node.unique = block, 0 if node is root else 16 + number
        block += 1
    for node in directories:
        node.parent = getattr(node, "parent", root)
        for child in node.children:
            child.parent = node
        node.start = block
        block += _blocks(len(_directory_data(node, node.parent, 0)))
    metadata_blocks = (block + 31) // 32 * 32
    # Physical partition: metadata entry, metadata, file contents, mirror entry, mirror.
    metadata_start, position = 32, 32 + metadata_blocks
    for node in files:
        node.start = position
        position += (_blocks(node.size) + 31) // 32 * 32
    mirror_entry, mirror_start = position, position + 32
    partition_blocks = mirror_start + metadata_blocks

    metadata = bytearray(metadata_blocks * BLOCK)

    def put(at, data):
        metadata[at * BLOCK:at * BLOCK + len(data)] = data

    file_set = STAMP + struct.pack("<HHIIII", 3, 3, 1, 1, 0, 0) + _CHARSET + _dstring(label, 128) + _CHARSET
    file_set += _dstring(label, 32) + bytes(64) + _long_ad(BLOCK, root.entry, 1) + _DOMAIN + bytes(16 + 16 + 32)
    put(0, _tagged(256, 0, file_set))
    put(1, _tagged(8, 1, bytes(496)))
    for node in directories:
        data = _directory_data(node, node.parent, node.start)
        put(node.start, data)
        links = 1 + sum(c.children is not None for c in node.children)
        extents = [(len(data), node.start)]
        put(node.entry, _file_entry(node.entry, DIRECTORY, len(data), extents, node.unique, links, long_form=False))
    for node in files:
        extents = [(node.size, node.start, 0)] if node.size else []
        put(node.entry, _file_entry(node.entry, 5, node.size, extents, node.unique))

    last = PARTITION_START + partition_blocks
    total = last + 1
    with open(image, "wb") as out:
        def at(sector, data):
            out.seek(sector * BLOCK)
            out.write(data)

        out.truncate(total * BLOCK)
        for i, name in enumerate((b"BEA01", b"NSR03", b"TEA01")):
            at(16 + i, b"\0" + name + b"\1")
        for start in (32, 48):
            for i, data in enumerate(
                _volume_descriptors(label, start, partition_blocks, metadata_blocks, mirror_entry)
            ):
                at(start + i, data)
        integrity = STAMP + struct.pack("<III", 1, 0, 0) + struct.pack("<Q", 16 + len(nodes)) + bytes(24)
        integrity += struct.pack("<II", 2, 46) + struct.pack("<4I", 0, 0, partition_blocks, metadata_blocks)
        integrity += _WRITER + struct.pack("<IIHHH", len(files), len(directories), 0x0250, 0x0250, 0x0250)
        at(64, _tagged(9, 64, integrity))
        at(65, _tagged(8, 65, bytes(496)))
        anchor = struct.pack("<IIII", 16 * BLOCK, 32, 16 * BLOCK, 48) + bytes(480)
        for sector in (256, last):
            at(sector, _tagged(2, sector, anchor))
        size = len(metadata)
        for entry, start, kind in ((0, metadata_start, METADATA_FILE), (mirror_entry, mirror_start, METADATA_MIRROR)):
            data = _file_entry(entry, kind, size, [(size, start)], 0, long_form=False)
            at(PARTITION_START + entry, data)
            at(PARTITION_START + start, metadata)
        for node in files:
            out.seek((PARTITION_START + node.start) * BLOCK)
            with open(node.path, "rb") as source:
                while chunk := source.read(1 << 20):
                    out.write(chunk)
