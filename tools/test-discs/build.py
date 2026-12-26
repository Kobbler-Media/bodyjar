#!/usr/bin/env python3
"""Builds the legal test discs and records or checks reference behaviour.

    build.py                    build every disc (folder and ISO)
    build.py ID...              build some discs
    build.py --list             list the discs
    build.py --record [ID...]   play with the system libbluray and store expected/
    build.py --verify [ID...]   play again and compare with expected/
    build.py --library SO       with --verify: play with our libbluray replacement instead

Output goes to ~/.cache/bodyjar-scratch/test-discs, or $BODYJAR_TEST_DISCS."""

import argparse
import importlib.util
import re
import subprocess
import sys
import tomllib
from pathlib import Path

from testdiscs import reference, tools
from testdiscs.disc import Disc


def manifest():
    return tomllib.loads((tools.ROOT / "manifest.toml").read_text())["disc"]


def check_image(root, image):
    """Every file must be there, at its size, for a UDF reader we did not write."""
    # 7-Zip exits non-zero because it does not expect a metadata mirror before the end anchor.
    listing = subprocess.run(["7z", "l", "-slt", "-ba", image], capture_output=True, text=True, check=False).stdout
    listed = dict(re.findall(r"^Path = (.+)\n(?:.*\n)*?Size = (\d*)$", listing, re.MULTILINE))
    for path in root.rglob("*"):
        if path.is_file() and listed.get(str(path.relative_to(root))) != str(path.stat().st_size):
            raise RuntimeError(f"{image}: {path.relative_to(root)} is missing or has the wrong size")


def build(entry):
    path = tools.ROOT / "discs" / entry["recipe"]
    spec = importlib.util.spec_from_file_location(path.stem, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    disc = Disc(entry["id"])
    module.build(disc)
    if not getattr(module, "WRITES_IMAGE", False):
        disc.finish()
    image = disc.root.with_suffix(".iso")
    check_image(disc.root, image)
    print(f"built {entry['id']}: {image.stat().st_size / 1e6:.1f} MB")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("ids", nargs="*")
    action = parser.add_mutually_exclusive_group()
    for name in ("list", "record", "verify"):
        action.add_argument(f"--{name}", action="store_true")
    parser.add_argument("--library", type=Path)
    options = parser.parse_args()
    if options.library and not options.verify:
        parser.error("--library needs --verify")
    entries = manifest()
    unknown = set(options.ids) - {e["id"] for e in entries}
    if unknown:
        parser.error(f"unknown disc: {', '.join(sorted(unknown))}")
    entries = [e for e in entries if not options.ids or e["id"] in options.ids]
    if options.list:
        for entry in entries:
            print(f"{entry['id']:18} {entry['kind']:5} {entry['title']}")
        return 0
    try:
        tools.check()
    except tools.Missing as missing:
        print(missing, file=sys.stderr)
        return 2
    failures = 0
    player = reference.driver(options.library) if options.library else None
    for entry in entries:
        image = tools.OUTPUT / "discs" / f"{entry['id']}.iso"
        if not image.exists() or not (options.record or options.verify):
            build(entry)
        if options.record:
            problems = reference.record(entry, image)
        elif options.verify:
            problems = reference.compare(entry, image, player)
        else:
            continue
        failures += bool(problems)
        print("FAIL" if problems else "ok  ", entry["id"], *(f"\n     {p}" for p in problems), flush=True)
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
