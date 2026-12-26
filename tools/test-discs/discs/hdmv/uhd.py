"""A 2160p HEVC HDR10 title on a version 0300 disc."""

from testdiscs import navigation as nav
from testdiscs.media import FORMATS, Recipe


def build(disc):
    clip = disc.clip("00000", Recipe(3, format=FORMATS["2160p24hdr"]))
    disc.simple_playlist("00000", clip, version=b"0300")
    index = nav.Index(nav.Hdmv(0), nav.NOTHING, [nav.Hdmv(0)], 8, 1, version=b"0300", uhd=True)
    disc.navigation(index, [nav.MovieObject([nav.play(0)])])
