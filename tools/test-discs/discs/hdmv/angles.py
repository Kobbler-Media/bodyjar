"""Three angles of one scene, switched from an always-on menu."""

from testdiscs import navigation as nav
from testdiscs.media import Recipe
from testdiscs.menu import Group, Page
from testdiscs.theme import Theme


def menu():
    theme = Theme()
    theme.menu.pages = [Page(0, [
        Group([theme.button(i, 1300, 300 + 120 * i, f"ANGLE {i}", [nav.set_stream(angle=i)],
                            up=max(1, i - 1), down=min(3, i + 1), number=i)])
        for i in (1, 2, 3)
    ], selected=1)]
    return theme.menu.encode()


def build(disc):
    pictures = ("testsrc2", "smptehdbars", "rgbtestsrc")
    clips = [disc.clip(f"0000{i}", Recipe(10, picture, menu=menu())) for i, picture in enumerate(pictures)]
    disc.simple_playlist("00000", clips[0], angles=[c.number for c in clips[1:]])
    disc.navigation(nav.Index(nav.Hdmv(0), nav.Hdmv(0), [nav.Hdmv(0)], 6, 1),
                    [nav.MovieObject([nav.play(0), nav.goto(0)])])
