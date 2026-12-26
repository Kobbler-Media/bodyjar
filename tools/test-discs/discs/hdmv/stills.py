"""Timed stills, an infinite still menu and a playlist with several play items."""

from testdiscs import navigation as nav
from testdiscs.media import Recipe
from testdiscs.menu import Group, Page
from testdiscs.playlist import PlayItem
from testdiscs.theme import Theme


def menu(label, commands):
    theme = Theme()
    theme.menu.pages = [Page(0, [
        Group([theme.button(1, 750, 400, label, commands, down=2)]),
        Group([theme.button(2, 750, 520, "AGAIN", [nav.link_item(0)], up=1)]),
    ], selected=1)]
    return theme.menu.encode()


def build(disc):
    slides = [disc.clip(f"0000{i}", Recipe(1, picture)) for i, picture in enumerate(("smptebars", "rgbtestsrc", "yuvtestsrc"))]
    first = disc.clip("00003", Recipe(1, "smptehdbars", menu=menu("NEXT", [nav.link_item(1)])))
    second = disc.clip("00004", Recipe(1, "smptebars", menu=menu("SLIDES", [nav.jump_title(1)])))
    items = [PlayItem(c.number, c.start, c.end, c.streams(), still=1) for c in slides]
    disc.playlist("00000", items, marks=[(i, c.start) for i, c in enumerate(slides)])
    items = [PlayItem(c.number, c.start, c.end, c.streams(), still="infinite") for c in (first, second)]
    disc.playlist("00001", items, marks=[(0, first.start), (1, second.start)])
    disc.navigation(nav.Index(nav.Hdmv(1, interactive=True), nav.Hdmv(1, interactive=True), [nav.Hdmv(0)], 6, 1), [
        nav.MovieObject([nav.play(0), nav.jump_object(1)]),
        nav.MovieObject([nav.play(1), nav.goto(0)]),
    ])
