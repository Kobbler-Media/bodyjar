"""Fast checks of the hand-written encoders: python3 -m unittest discover -s tests"""

import struct
import sys
import tomllib
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))

from testdiscs import images, navigation as nav, playlist, subclip  # noqa: E402
from testdiscs.draw import Bitmap, run_lengths  # noqa: E402
from testdiscs.navigation import gpr, psr  # noqa: E402


def decode(data):
    rows, row, at = [], bytearray(), 0
    while at < len(data):
        if data[at]:
            row.append(data[at])
            at += 1
            continue
        flags = data[at + 1]
        if not flags:
            rows.append(row)
            row, at = bytearray(), at + 2
            continue
        length, at = flags & 63, at + 2
        if flags & 0x40:
            length, at = length << 8 | data[at], at + 1
        colour = 0
        if flags & 0x80:
            colour, at = data[at], at + 1
        row += bytes([colour]) * length
    return rows


class Encoders(unittest.TestCase):
    def test_run_lengths_survive_decoding(self):
        for width in (1, 2, 3, 63, 64, 300, 1920):
            for colour in (0, 1, 255):
                with self.subTest(width=width, colour=colour):
                    bitmap = Bitmap(width, 2, colour)
                    bitmap.rows[1][width // 2] = 7
                    self.assertEqual(decode(run_lengths(bitmap)), bitmap.rows)

    def test_commands_match_known_encodings(self):
        # The first is the one HD Cookbook's MovieObject.xml spells out in hex.
        for command, expected in (
            (nav.jump_title(1), "218100000000000100000000"),
            (nav.goto(0), "208100000000000000000000"),
            (nav.play(5), "228000000000000500000000"),
            (nav.play_mark(2, gpr(1)), "428200000000000200000001"),
            (nav.when(psr(4), "ne", 1), "484003008000000400000001"),
            (nav.assign("move", gpr(1), 7), "504000010000000100000007"),
            (nav.set_page(2, button=31), "51c000038000001f80000002"),
            (nav.popup_off(), "110000070000000000000000"),
            (nav.nop(), "000000000000000000000000"),
        ):
            with self.subTest(expected=expected):
                self.assertEqual(command.hex(), expected)

    def test_playlist_sections_point_at_each_other(self):
        streams = [playlist.video(0x1011, 6, 1), playlist.menu(0x1400, sub_path=0)]
        item = playlist.PlayItem("00000", 100, 200, streams, still=3, angles=["00001"])
        data = playlist.Playlist([item], [(0, 100)], [playlist.SubPath("00002", 1, 2)]).encode()
        items_at, marks_at = struct.unpack_from(">II", data, 8)
        self.assertEqual(marks_at, items_at + 4 + struct.unpack_from(">I", data, items_at)[0])
        self.assertEqual(len(data), marks_at + 4 + struct.unpack_from(">I", data, marks_at)[0])
        self.assertEqual(struct.unpack_from(">HH", data, items_at + 6), (1, 1))

    def test_program_map_checksum(self):
        section = subclip._program_map(bytes(8))[9:]
        length = 3 + (struct.unpack_from(">H", section, 1)[0] & 0xFFF)
        self.assertEqual(subclip._crc32(section[:length]), bytes(4))


class Manifest(unittest.TestCase):
    def setUp(self):
        self.discs = tomllib.loads((ROOT / "manifest.toml").read_text())["disc"]

    def test_every_disc_is_described_and_recorded(self):
        for disc in self.discs:
            with self.subTest(disc=disc["id"]):
                self.assertTrue((ROOT / "discs" / disc["recipe"]).exists())
                self.assertTrue((ROOT / "expected" / disc["id"] / "observed.json").exists())
                shots = {step.split()[1] for step in disc["input"] if step.startswith("shot ")}
                frames = {path.stem for path in (ROOT / "expected" / disc["id"]).glob("*.png")}
                self.assertEqual(shots, frames)

    def test_recorded_frames_read_back(self):
        path = next((ROOT / "expected").glob("*/*.png"))
        self.assertEqual(len(images.read_png(path)), images.WIDTH * images.HEIGHT * 4)


if __name__ == "__main__":
    unittest.main()
