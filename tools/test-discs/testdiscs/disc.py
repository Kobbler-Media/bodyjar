"""A disc under construction: a BDMV tree, then a folder and an image."""

import shutil

from . import bdjo, navigation, playlist, tools, udf
from .media import mux
from .sound import sounds

FOLDERS = ("AUXDATA", "BACKUP", "BDJO", "CLIPINF", "JAR", "META", "PLAYLIST", "STREAM")


class Disc:
    def __init__(self, name):
        self.name = name
        self.root = tools.OUTPUT / "discs" / name
        shutil.rmtree(self.root, ignore_errors=True)
        self.bdmv = self.root / "BDMV"
        for folder in FOLDERS:
            (self.bdmv / folder).mkdir(parents=True)
        (self.root / "CERTIFICATE").mkdir()

    def clip(self, number, recipe):
        return mux(recipe, number, self.bdmv)

    def playlist(self, number, items, **options):
        data = playlist.Playlist(items, **options).encode()
        (self.bdmv / "PLAYLIST" / f"{number}.mpls").write_bytes(data)

    def simple_playlist(self, number, clip, chapters=(0,), version=b"0200", **options):
        """One clip end to end, with chapter marks given in seconds."""
        item = playlist.PlayItem(clip.number, clip.start, clip.end, clip.streams(), **options)
        self.playlist(number, [item], marks=[(0, clip.at(s)) for s in chapters], version=version)

    def navigation(self, index, objects):
        for folder in (self.bdmv, self.bdmv / "BACKUP"):
            (folder / "index.bdmv").write_bytes(index.encode())
            (folder / "MovieObject.bdmv").write_bytes(navigation.movie_objects(objects, index.version))

    def sounds(self, *frequencies):
        (self.bdmv / "AUXDATA/sound.bdmv").write_bytes(sounds(frequencies))

    def bdjo(self, number, applications, **options):
        (self.bdmv / "BDJO" / f"{number}.bdjo").write_bytes(bdjo.bdjo(applications, **options))

    def identity(self, organisation=0x7FFF0001):
        data = b"BDID0200" + bytes(32) + organisation.to_bytes(4, "big") + bytes(15) + b"\1"
        (self.root / "CERTIFICATE/id.bdmv").write_bytes(data)

    def finish(self):
        for path in self.bdmv.iterdir():
            if path.is_dir() and not any(path.iterdir()):
                path.rmdir()
        if not any((self.root / "CERTIFICATE").iterdir()):
            (self.root / "CERTIFICATE").rmdir()
        udf.write(self.root, self.root.with_suffix(".iso"), self.name.upper().replace("-", "_")[:30])
