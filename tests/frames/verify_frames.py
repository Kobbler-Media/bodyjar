#!/usr/bin/env python3
"""Checks the frames in this folder without the engine: positions, colours, ink and checksums.

The expected values come from the Java sources of the test menus and from the fonts, never from a frame.

    python3 tests/frames/verify_frames.py            # all frames
    python3 tests/frames/verify_frames.py text       # those whose name starts so
"""

import hashlib
import re
import struct
import sys
import zlib
from pathlib import Path

HERE = Path(__file__).parent

SCENE_BG = (0, 0, 0, 255)
DEFAULT_FG = (255, 255, 255, 255)
FOCUS_RING = (255, 255, 0, 255)
# The picture of `MenuXlet.java`.
PATTERN = (0, 0, 7, 255)
# White on an HDR plane. The frames are SDR and must not have it.
HDR_WHITE = (148, 148, 148, 255)

# Component rectangles (x, y, width, height) from the test menus.
TEXT_LAYOUT = {
    "title": (100, 50, 200, 40),
    "play": (100, 150, 300, 60),
    "stop": (100, 250, 300, 60),
    "exit": (100, 350, 300, 60),
    "picture": (500, 150, 120, 120),
}
IMAGE_LAYOUT = {"picture": (600, 300, 16, 16), "banner": (900, 300, 16, 16)}
ACCEPTANCE_LAYOUT = {
    "title": (100, 50, 200, 40),
    "play": (100, 150, 300, 60),
    "stop": (100, 250, 300, 60),
    "exit": (100, 350, 300, 60),
    "art": (600, 300, 64, 64),
    "banner": (900, 300, 16, 16),
}

# Boxes (x0, y0, x1, y1), inclusive, around each letter. From label_ink() in drawing/acceptance.rs.
ACCEPTANCE_INK = {
    "MENU": [(103, 57, 120, 73), (123, 57, 136, 73), (139, 57, 153, 73), (156, 57, 170, 74)],
    "PLAY": [(103, 157, 116, 173), (119, 157, 130, 173), (131, 157, 146, 173), (147, 157, 162, 173)],
    "STOP": [(103, 257, 116, 274), (118, 257, 132, 273), (133, 257, 149, 274), (151, 257, 164, 273)],
    "EXIT": [(103, 357, 116, 373), (118, 357, 133, 373), (136, 357, 138, 373), (140, 357, 154, 373)],
}

# From art_px() in gen_acceptance_art.py, relative to the picture.
ART_SPOTS = {
    (0, 0): SCENE_BG,          # transparent border
    (63, 0): SCENE_BG,       
    (63, 63): SCENE_BG,
    (5, 5): (200, 0, 0, 255),  # the red ring
    (25, 25): (0, 200, 0, 255),  # the green core
    (32, 32): DEFAULT_FG,      # the white centre (SDR — not 148)
    (50, 50): (0, 0, 200, 255),  # the blue field
}
# The same for menu.png, 16x16, from gen.py.
MENU_PNG_SPOTS = {
    (0, 0): SCENE_BG,
    (5, 5): (0, 200, 0, 255),
    (10, 10): (0, 200, 0, 255),
    (2, 5): (200, 0, 0, 255),
    (11, 11): (200, 0, 0, 255),
}



def decode(path: Path):
    """Reads a PNG as the frame writer makes it: 8-bit RGBA, filter 0."""
    data = path.read_bytes()
    assert data[:8] == b"\x89PNG\r\n\x1a\n", f"{path}: not a PNG"
    off = 8
    idat = b""
    width = height = None
    while off < len(data):
        (length,) = struct.unpack(">I", data[off : off + 4])
        kind = data[off + 4 : off + 8]
        body = data[off + 8 : off + 8 + length]
        off += 12 + length
        if kind == b"IHDR":
            width, height, depth, colour, _, _, interlace = struct.unpack(">IIBBBBB", body)
            assert (depth, colour, interlace) == (8, 6, 0), (
                f"{path}: expected 8-bit RGBA non-interlaced, got "
                f"depth={depth} colour={colour} interlace={interlace}"
            )
        elif kind == b"IDAT":
            idat += body
    raw = zlib.decompress(idat)
    stride = width * 4
    rows = []
    for y in range(height):
        base = y * (stride + 1)
        filt = raw[base]
        assert filt == 0, f"{path}: row {y} carries filter {filt} (the encoder emits 0)"
        rows.append(raw[base + 1 : base + 1 + stride])
    return width, height, rows


def px(rows, width, x, y):
    r = rows[y]
    return tuple(r[x * 4 : x * 4 + 4])



class Report:
    def __init__(self, name: str):
        self.name = name
        self.passed = 0
        self.failures = []

    def check(self, label, actual, expected):
        if actual == expected:
            self.passed += 1
        else:
            self.failures.append(f"{label}: got {actual!r}, expected {expected!r}")

    def check_true(self, label, condition, detail=""):
        if condition:
            self.passed += 1
        else:
            self.failures.append(f"{label}: {detail}")

    def count_at_least(self, label, actual, minimum):
        if actual >= minimum:
            self.passed += 1
        else:
            self.failures.append(f"{label}: {actual} < {minimum}")

    def summary(self):
        status = "PASS" if not self.failures else "FAIL"
        print(f"[{status}] {self.name} — {self.passed} check(s) passed")
        for f in self.failures:
            print(f"       - {f}")
        return not self.failures



def corner(rect):
    return (rect[0], rect[1])


def common_checks(rows, width):
    """Size and empty background."""
    rep = REPORTS[-1]
    rep.check("the frame's width", width, 1920)
    rep.check("the frame's height", len(rows), 1080)
    for (x, y) in [(0, 0), (1500, 900), (1800, 1000)]:
        rep.check(f"the empty scene at ({x},{y})", px(rows, width, x, y), SCENE_BG)


def check_text_menu(rows, width):
    """Letters, focus ring and icon."""
    L = TEXT_LAYOUT
    common_checks(rows, width)
    rep = REPORTS[-1]
    rep.check(
        "the focus ring on PLAY",
        px(rows, width, *corner(L["play"])),
        FOCUS_RING,
    )
    for name in ("stop", "exit"):
        rep.check_true(
            f"no ring on {name.upper()}",
            px(rows, width, *corner(L[name])) != FOCUS_RING,
            f"the corner is {px(rows, width, *corner(L[name]))!r}",
        )
    rep.check(
        "the title's corner stays empty",
        px(rows, width, *corner(L["title"])),
        SCENE_BG,
    )
    fg = sum(
        1
        for y in range(52, 74)
        for x in range(100, 170)
        if px(rows, width, x, y) == DEFAULT_FG
    )
    rep.count_at_least("the title's ascent box carries foreground", fg, 8)
    brightest = max(
        (
            px(rows, width, x, y)
            for y in range(52, 74)
            for x in range(100, 170)
        ),
        key=lambda p: p[0],
    )
    rep.check_true(
        "the glyph ink is neutral (white source-over black)",
        abs(brightest[0] - brightest[1]) <= 1 and abs(brightest[1] - brightest[2]) <= 1,
        f"the brightest ink pixel is {brightest!r}",
    )
    rep.check(
        "the picture",
        px(rows, width, *corner(L["picture"])),
        PATTERN,
    )


def check_image_menu(rows, width):
    """A PNG icon and a JPEG button."""
    common_checks(rows, width)
    rep = REPORTS[-1]
    ox, oy = corner(IMAGE_LAYOUT["picture"])
    for (dx, dy), expected in MENU_PNG_SPOTS.items():
        rep.check(
            f"the PNG blit at (+{dx},+{dy})",
            px(rows, width, ox + dx, oy + dy),
            expected,
        )
    # JPEG is lossy, so only roughly blue.
    bx, by = corner(IMAGE_LAYOUT["banner"])
    field = px(rows, width, bx + 3, by + 3)
    rep.check_true(
        "the JPEG blit's field is blue-dominant",
        field[2] > field[0] and field[2] > 90,
        f"the field is {field!r}",
    )
    rep.check_true(
        "the graphic button is not the pattern stand-in",
        field != PATTERN,
        f"the blit is {field!r}",
    )


def check_acceptance(rows, width):
    """Text, buttons and pictures in one frame."""
    L = ACCEPTANCE_LAYOUT
    common_checks(rows, width)
    rep = REPORTS[-1]

    rep.check(
        "the focus ring on STOP (the driven walk landed)",
        px(rows, width, *corner(L["stop"])),
        FOCUS_RING,
    )
    for name in ("play", "exit"):
        rep.check_true(
            f"no ring on {name.upper()}",
            px(rows, width, *corner(L[name])) != FOCUS_RING,
            f"the corner is {px(rows, width, *corner(L[name]))!r}",
        )
    rep.check_true(
        "the ring is a border, not a fill",
        px(rows, width, L["stop"][0] + 200, L["stop"][1] + 30) != FOCUS_RING,
        f"the inner pixel is {px(rows, width, L['stop'][0] + 200, L['stop'][1] + 30)!r}",
    )

    for label, boxes in ACCEPTANCE_INK.items():
        for i, (x0, y0, x1, y1) in enumerate(boxes):
            inked = sum(
                1
                for y in range(y0, y1 + 1)
                for x in range(x0, x1 + 1)
                if px(rows, width, x, y) != SCENE_BG
            )
            rep.count_at_least(f"the glyph {i} of {label!r} carries ink", inked, 4)
    brightest = max(
        (
            px(rows, width, x, y)
            for (x0, y0, x1, y1) in ACCEPTANCE_INK["MENU"]
            for y in range(y0, y1 + 1)
            for x in range(x0, x1 + 1)
        ),
        key=lambda p: p[0],
    )
    rep.check_true(
        "the glyph ink is neutral",
        abs(brightest[0] - brightest[1]) <= 1 and abs(brightest[1] - brightest[2]) <= 1,
        f"the brightest ink pixel is {brightest!r}",
    )
    for y in (230, 330):
        rep.check(
            f"the gap between the labels at y={y}",
            px(rows, width, 200, y),
            SCENE_BG,
        )

    ox, oy = corner(L["art"])
    for (dx, dy), expected in ART_SPOTS.items():
        rep.check(
            f"the art at (+{dx},+{dy})",
            px(rows, width, ox + dx, oy + dy),
            expected,
        )
    rep.check_true(
        "the frame is SDR (the white centre is unencoded)",
        px(rows, width, ox + 32, oy + 32) != HDR_WHITE,
        f"the centre is {px(rows, width, ox + 32, oy + 32)!r}",
    )
    bx, by = corner(L["banner"])
    field = px(rows, width, bx + 3, by + 3)
    rep.check_true(
        "the JPEG blit's field is blue-dominant",
        field[2] > field[0] and field[2] > 90,
        f"the field is {field!r}",
    )
    rep.check_true(
        "the graphic button is not the pattern stand-in",
        field != PATTERN,
        f"the blit is {field!r}",
    )
    for (x, y) in [(600 + 100, 300 + 50), (1200, 800), (300, 700)]:
        rep.check(f"the empty scene at ({x},{y})", px(rows, width, x, y), SCENE_BG)



def manifest_rows():
    """The table of manifest.md: frame path to checksum prefix."""
    text = (HERE / "manifest.md").read_text()
    out = {}
    for line in text.splitlines():
        m = re.match(r"\|\s*`([^`]+\.png)`\s*\|.*\|\s*`([0-9a-f]{12})`\s*\|", line)
        if m:
            out[m.group(1)] = m.group(2)
    return out


def main(argv):
    only = argv[1] if len(argv) > 1 else None
    frames = [
        ("text-menu.png", check_text_menu),
        ("image-menu.png", check_image_menu),
        ("acceptance-scene.png", check_acceptance),
    ]
    global REPORTS
    REPORTS = []
    rows = manifest_rows()
    all_ok = True
    for rel, check in frames:
        if only and not rel.startswith(only):
            continue
        path = HERE / rel
        if not path.exists():
            print(f"[FAIL] {rel} — the frame is not in the tree")
            all_ok = False
            continue
        width, height, data = decode(path)
        rep = Report(rel)
        REPORTS.append(rep)
        check(data, width)
        digest = hashlib.sha256(path.read_bytes()).hexdigest()
        want = rows.get(rel)
        if want is None:
            rep.check_true(
                "the manifest carries a sha256 row", False, f"{rel} has no row"
            )
        else:
            rep.check(
                "the manifest's sha256 row", digest[:12], want
            )
        print(
            f"       sha256 {digest}  ({path.stat().st_size} bytes)"
        )
        all_ok &= rep.summary()
    print()
    print("ALL FRAMES PASS" if all_ok else "FAILURES ABOVE")
    return 0 if all_ok else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv))
