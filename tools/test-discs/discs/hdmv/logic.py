"""No menu: movie objects that check their own arithmetic, calls and registers, then play 1 (pass) or 2 (fail)."""

from testdiscs import navigation as nav
from testdiscs.media import Recipe
from testdiscs.navigation import gpr, psr
from testdiscs.playlist import forbid

A, B, FAILED, CALLS = gpr(10), gpr(11), gpr(100), gpr(12)
MAX = 0xFFFFFFFF

# operator, left, right, expected left, expected right
ARITHMETIC = [
    ("move", 7, 9, 9, 9), ("swap", 7, 9, 9, 7), ("add", 7, 9, 16, 9), ("add", MAX, 5, MAX, 5),
    ("sub", 9, 7, 2, 7), ("sub", 7, 9, 0, 9), ("mul", 6, 7, 42, 7), ("mul", 0x10000, 0x10000, MAX, 0x10000),
    ("div", 42, 5, 8, 5), ("div", 42, 0, MAX, 0), ("mod", 42, 5, 2, 5), ("mod", 42, 0, MAX, 0),
    ("and", 0xF0, 0x3C, 0x30, 0x3C), ("or", 0xF0, 0x0F, 0xFF, 0x0F), ("xor", 0xFF, 0x0F, 0xF0, 0x0F),
    ("bitset", 0, 4, 16, 4), ("bitclr", 31, 4, 15, 4), ("shl", 3, 4, 48, 4), ("shr", 48, 4, 3, 4),
]
COMPARISONS = [("bc", 12, 4, True), ("bc", 4, 12, False), ("eq", 3, 3, True), ("ne", 3, 3, False),
               ("ge", 3, 3, True), ("gt", 3, 3, False), ("le", 4, 3, False), ("lt", 2, 3, True)]


def expect(register, value, bit):
    return [nav.when(register, "ne", value), nav.assign("bitset", FAILED, bit)]


def checks():
    out = [nav.assign("move", FAILED, 0), nav.assign("move", CALLS, 0)]
    for number, (operator, left, right, new_left, new_right) in enumerate(ARITHMETIC):
        out += [nav.assign("move", A, left), nav.assign("move", B, right), nav.assign(operator, A, B)]
        out += expect(A, new_left, number) + expect(B, new_right, number)
    for number, (operator, left, right, holds) in enumerate(COMPARISONS, 20):
        out += [nav.assign("move", A, left), nav.assign("move", B, 0), nav.when(A, operator, right)]
        out += [nav.assign("move", B, 1)] + expect(B, int(holds), number)
    return out


def build(disc):
    warning = disc.clip("00000", Recipe(2, "smptebars"))
    passed = disc.clip("00001", Recipe(3, "smptehdbars"))
    failed = disc.clip("00002", Recipe(3, "rgbtestsrc"))
    disc.simple_playlist("00000", warning, uo_mask=forbid("menu_call", "title_search", "chapter_search", "skip_next"))
    disc.simple_playlist("00001", passed)
    disc.simple_playlist("00002", failed)
    verdict = [
        # libbluray resumes one command late, so a NOP keeps the check the same for every player.
        nav.call_object(1), nav.nop(), *expect(CALLS, 1, 30),
        nav.when(FAILED, "ne", 0), nav.jump_title(2), nav.jump_title(1),
    ]
    disc.navigation(nav.Index(nav.Hdmv(0), nav.NOTHING, [nav.Hdmv(2), nav.Hdmv(3)], 6, 1), [
        nav.MovieObject([nav.play(0), *checks(), *verdict], menu_call_masked=True, title_search_masked=True),
        nav.MovieObject([nav.assign("add", CALLS, 1), nav.resume()]),
        nav.MovieObject([nav.when(psr(4), "ne", 1), nav.jump_title(2), nav.play(1)]),
        nav.MovieObject([nav.play(2)]),
    ])
