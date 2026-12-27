"""Our own xlets: one small disc per BD-J feature, all with the same two playlists."""

import shutil
from pathlib import Path

from testdiscs import bdj, images, subtitles, tools
from testdiscs.bdjo import Application
from testdiscs.media import Recipe

HERE = Path(__file__).resolve().parent
FONTS = tools.ROOT.parent.parent / "crates/bdj-graphics/fonts"

# disc id: source folder and the applications of its first title
DISCS = {
    "bdj-havi": ("havi", [Application("havi.HaviMenu")]),
    "bdj-awt": ("awt", [Application("awt.DoubleBuffer")]),
    "bdj-blend": ("blend", [Application("blend.Blend")]),
    "bdj-fonts": ("fonts", [Application("fonts.Fonts")]),
    "bdj-media": ("media", [Application("media.MediaControl")]),
    "bdj-scaled": ("scaled", [Application("scaled.ScaledVideo")]),
    "bdj-background": ("background", [Application("background.Background")]),
    "bdj-popup": ("popup", [Application("popup.PopupMenu")]),
    "bdj-transport": ("transport", [Application("transport.Transport")]),
    "bdj-keys": ("keys", [Application("keys.Keys")]),
    "bdj-mouse": ("mouse", [Application("mouse.Mouse")]),
    "bdj-storage": ("storage", [Application("storage.Storage")]),
    "bdj-ixc": ("ixc", [
        Application("ixc.Client", app_id=0x4000), Application("ixc.Server", app_id=0x4001, name="server")]),
    "bdj-titles": ("titles", [Application("titles.Titles")]),
    "bdj-registers": ("registers", [Application("registers.Registers")]),
    "bdj-threads": ("threads", [Application("threads.Threads")]),
    "bdj-lifecycle": ("lifecycle", [Application("lifecycle.Watcher")] + [
        Application("lifecycle.Faulty", app_id=0x4001 + i, autostart=False, parameters=[fault], name=f"faulty{i}")
        for i, fault in enumerate(["init", "init unchecked", "start", "start unchecked", "destroy", "none"])]),
}


def background_picture(path, width=960, height=540):
    """Smaller than the screen, and different in every part of it."""
    rows = []
    for y in range(height):
        for x in range(width):
            dark = (x // 60 + y // 60) % 2
            rows.append(bytes([40 + 180 * x // width, 60 + 120 * y // height, 90 if dark else 160, 255]))
    images.write_png(path, b"".join(rows), width, height)


def film(folder):
    if folder != "transport":
        return Recipe(12)
    captions = {language: subtitles.encode([(s, s + 0.9, text) for s in range(1, 29)]) for language, text in
                (("eng", "ENGLISH"), ("fra", "FRENCH"))}
    return Recipe(30, audio={"eng": 440, "fra": 660}, subtitles=captions)


def build(disc):
    folder, applications = DISCS[disc.name]
    classes = bdj.compile_java(bdj.java_files(HERE / "common", HERE / folder), tools.OUTPUT / "work/classes" / disc.name)
    if folder == "storage":
        text = bdj.PERMISSIONS.format(organisation=0x7FFF0001, application=0x4000)
        (classes / "storage/bluray.Storage.perm").write_text(text)
    if folder == "fonts":
        bdj.font_index(disc, ("Test Sans", "PLAIN", FONTS / "LiberationSans-Regular.ttf"),
                       ("Test Sans", "BOLD", FONTS / "LiberationSans-Bold.ttf"))
        shutil.copyfile(FONTS / "LiberationSerif-Regular.ttf", classes / "serif.ttf")
    if folder == "background":
        background_picture(classes / "background/picture.png")
    bdj.pack(disc.bdmv / "JAR/00000.jar", classes)
    if folder == "storage":
        bdj.sign(disc, "00000")
    disc.simple_playlist("00000", disc.clip("00000", film(folder)), chapters=(0, 2, 6))
    disc.simple_playlist("00001", disc.clip("00001", Recipe(3, "smptehdbars")))
    titles = ["00000"]
    disc.bdjo("00000", applications)
    if folder == "titles":
        titles = ["00000", "00001", "00000"]
        disc.bdjo("00001", applications, menu_call_masked=True)
    disc.identity()
    bdj.navigate(disc, *titles)
