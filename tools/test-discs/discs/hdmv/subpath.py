"""A menu that is not in the film's own stream but preloaded through a sub-path."""

from testdiscs import navigation as nav
from testdiscs import subclip
from testdiscs.media import Recipe
from testdiscs.menu import Group, Page
from testdiscs.playlist import PlayItem, SubPath, menu as menu_stream
from testdiscs.theme import Theme


def menu():
    theme = Theme(preloaded=True)
    theme.menu.pages = [
        Page(0, [
            Group([theme.button(1, 200, 800, "FIRST", [nav.link_item(0)], right=2)]),
            Group([theme.button(2, 700, 800, "SECOND", [nav.link_item(1)], left=1, right=3)]),
            Group([theme.button(3, 1200, 800, "MORE", [nav.set_page(1)], left=2)]),
        ], selected=1),
        Page(1, [Group([theme.button(11, 700, 800, "BACK", [nav.set_page(0, button=3)])])], selected=11),
    ]
    return theme.menu.encode()


def build(disc):
    films = [disc.clip(f"0000{i}", Recipe(6, picture)) for i, picture in enumerate(("testsrc2", "smptehdbars"))]
    graphics = disc.clip("00002", Recipe(2, "smptebars", menu=menu()))
    path = disc.bdmv / "STREAM/00002.m2ts"
    stripped = subclip.strip_to_menu(path.read_bytes())
    path.write_bytes(stripped)
    (disc.bdmv / "CLIPINF/00002.clpi").write_bytes(subclip.clip_info(stripped, graphics.start, graphics.end))
    streams = [menu_stream(0x1400, sub_path=0)]
    items = [PlayItem(c.number, c.start, c.end, c.streams() + streams) for c in films]
    disc.playlist("00000", items, marks=[(i, c.start) for i, c in enumerate(films)],
                  sub_paths=[SubPath("00002", graphics.start, graphics.end)])
    disc.navigation(nav.Index(nav.Hdmv(0), nav.Hdmv(0), [nav.Hdmv(0)], 6, 1),
                    [nav.MovieObject([nav.play(0), nav.goto(0)])])
