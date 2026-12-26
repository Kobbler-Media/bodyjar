"""A second video in the same stream, shown, hidden and enlarged from a menu."""

from testdiscs import media
from testdiscs import navigation as nav
from testdiscs.menu import Group, Page
from testdiscs.theme import Theme


def menu():
    theme = Theme()
    choices = (("INSET ON", nav.set_secondary_video(True, 1, 0)), ("INSET OFF", nav.set_secondary_video(False)),
               ("FULL SIZE", nav.set_secondary_video(True, 1, 15)))
    theme.menu.pages = [Page(0, [
        Group([theme.button(i, 200, 500 + 120 * i, label, [command], up=max(1, i - 1), down=min(3, i + 1))])
        for i, (label, command) in enumerate(choices, 1)
    ], selected=1)]
    return theme.menu.encode()


def build(disc):
    # tsMuxer writes the playlist too, with the window's place in its picture-in-picture metadata.
    media.author(media.Recipe(10, secondary="smptehdbars", menu=menu()), disc.root)
    disc.navigation(nav.Index(nav.Hdmv(0), nav.Hdmv(0), [nav.Hdmv(0)], 6, 1),
                    [nav.MovieObject([nav.play(0), nav.goto(0)])])
