"""One title per picture format, chained, with no menu."""

from testdiscs import navigation as nav
from testdiscs.media import FORMATS, Recipe


def build(disc):
    names = [name for name, form in FORMATS.items() if not form.hdr]
    objects = []
    for number, name in enumerate(names):
        clip = disc.clip(f"{number:05}", Recipe(3, format=FORMATS[name]))
        disc.simple_playlist(f"{number:05}", clip, chapters=(0, 1.5))
        objects.append(nav.MovieObject([nav.play(number), nav.jump_title(number + 2)]))
    objects[-1] = nav.MovieObject([nav.play(len(names) - 1)])
    titles = [nav.Hdmv(i) for i in range(len(names))]
    disc.navigation(nav.Index(nav.Hdmv(0), nav.NOTHING, titles, 6, 1), objects)
