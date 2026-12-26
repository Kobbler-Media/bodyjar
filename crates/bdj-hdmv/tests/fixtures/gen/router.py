#!/usr/bin/env python3
"""Writes the control files of a disc whose first play and top menu find their way to a BD-J title: router.py <folder>."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[5] / "tools/test-discs"))

from discs.hdmv.logic import checks
from testdiscs import navigation as nav
from testdiscs.navigation import gpr, psr

CALLER, ROUNDS, SUM, TARGET = gpr(4075), gpr(20), gpr(21), gpr(4000)
FROM_MENU = 0


def countdown(first, rounds):
    """Adds rounds, rounds - 1 ... 1. The object's commands before it number `first`."""
    return [
        nav.assign("move", ROUNDS, rounds), nav.assign("move", SUM, 0),
        nav.assign("add", SUM, ROUNDS), nav.assign("sub", ROUNDS, 1), nav.when(ROUNDS, "gt", 0), nav.goto(first + 2),
    ]


def route():
    out = [nav.assign("move", CALLER, psr(4)), nav.when(CALLER, "eq", FROM_MENU), nav.jump_title(4)]
    out += checks()
    out += countdown(len(out), 60)
    return out + [nav.assign("move", TARGET, 4), nav.jump_title(TARGET)]


def land():
    out = [nav.when(CALLER, "eq", FROM_MENU), nav.assign("bitset", TARGET, 7), nav.assign("swap", TARGET, SUM)]
    return out + countdown(len(out), 12) + [nav.jump_title(3)]


out = Path(sys.argv[1])
index = nav.Index(nav.Hdmv(0), nav.Hdmv(0), [nav.Hdmv(1), nav.Hdmv(1), nav.Bdj("11110", True), nav.Hdmv(2)], 6, 1)
(out / "index.bdmv").write_bytes(index.encode())
(out / "MovieObject.bdmv").write_bytes(nav.movie_objects([
    nav.MovieObject(route(), menu_call_masked=True, title_search_masked=True),
    nav.MovieObject([nav.stop()]),
    nav.MovieObject(land()),
]))
