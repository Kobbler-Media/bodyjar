"""A popup menu over a film, with chapters, tracks, a user timeout, a menu call and resume."""

from testdiscs import navigation as nav
from testdiscs import subtitles
from testdiscs.media import Recipe
from testdiscs.menu import Group, Page
from testdiscs.theme import Theme


def popup():
    theme = Theme(width=360, popup=True, user_timeout=4)
    bar = [
        ("CHAPTER 3", [nav.popup_off(), nav.link_mark(2)]),
        ("SUBS ON", [nav.set_stream(subtitle=2, subtitle_on=True), nav.popup_off()]),
        ("AUDIO 2", [nav.set_stream(audio=2, subtitle_on=True)]),
        ("CLOSE", [nav.popup_off()]),
    ]
    buttons = [
        Group([theme.button(i, 140 + 420 * (i - 1), 940, label, commands, left=max(1, i - 1), right=min(4, i + 1))])
        for i, (label, commands) in enumerate(bar, 1)
    ]
    theme.menu.pages = [Page(0, buttons, selected=1)]
    return theme.menu.encode()


def top():
    theme = Theme()
    theme.menu.pages = [Page(0, [
        Group([theme.button(1, 750, 400, "PLAY", [nav.jump_title(1)], down=2)]),
        Group([theme.button(2, 750, 520, "RESUME", [nav.resume()], up=1)]),
    ], selected=2)]
    return theme.menu.encode()


def build(disc):
    captions = {
        "eng": subtitles.encode([(1, 4, "ENGLISH ONE"), (9, 13, "ENGLISH TWO"), (17, 22, "ENGLISH THREE")]),
        "fra": subtitles.encode([(1, 4, "FRENCH ONE"), (9, 13, "FRENCH TWO"), (17, 22, "FRENCH THREE")]),
    }
    film = disc.clip("00000", Recipe(24, audio={"eng": 440, "fra": 660}, subtitles=captions, menu=popup()))
    menu = disc.clip("00001", Recipe(12, "smptehdbars", menu=top()))
    disc.simple_playlist("00000", film, chapters=(0, 8, 16))
    disc.simple_playlist("00001", menu)
    disc.navigation(nav.Index(nav.Hdmv(0), nav.Hdmv(1, interactive=True), [nav.Hdmv(0)], 6, 1), [
        nav.MovieObject([nav.play(0), nav.jump_object(1)], resume_intention=True),
        nav.MovieObject([nav.play(1), nav.goto(0)]),
    ])
