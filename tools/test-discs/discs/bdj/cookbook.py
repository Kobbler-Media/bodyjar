"""Discs built from the HD Cookbook sources (BSD-3-Clause, fetched, never committed)."""

import shutil

from testdiscs import bdj, tools
from testdiscs.bdjo import Application
from testdiscs.media import Recipe

ORGANISATION = 0x56789ABC


def _grin_compiler():
    """The GRIN show compiler, which runs on the build machine."""
    grin = tools.source("hdcookbook") / "AuthoringTools/grin"
    classes = tools.OUTPUT / "work/classes/grin-compiler"
    if not (classes / ".complete").exists():
        sources = bdj.java_files(grin / "library/src", *(grin / f"jdktools/{p}/src" for p in ("library", "binaryconverter", "mosaic")))
        bdj.compile_java(sources, classes, release=8)
        (classes / ".complete").touch()
    return classes


def _convert(output, assets, options, *scripts, classpath=()):
    java = tools.compiler_jdk() / "bin/java"
    path = ":".join(str(p) for p in [*classpath, _grin_compiler()])
    tools.run(java, "-Djava.awt.headless=true", "-cp", path, "com.hdcookbook.grin.binaryconverter.Main",
              "-asset_dir", assets, "-out", output, *options, *scripts)


def _install(source, target):
    target.parent.mkdir(parents=True, exist_ok=True)
    source.replace(target)


def hello(disc):
    source = tools.source("hdcookbook") / "xlets/HelloWorldXlet/src"
    classes = bdj.compile_java(bdj.java_files(source), tools.OUTPUT / "work/classes" / disc.name)
    bdj.pack(disc.bdmv / "JAR/00000.jar", classes)
    disc.bdjo("00000", [Application("helloworld.HelloTVXlet")])
    disc.identity()
    bdj.navigate(disc, "00000")


def cube(disc):
    """The GRIN "SimpleGame": a compiled show whose picture moves with the arrow keys."""
    book = tools.source("hdcookbook")
    game = book / "xlets/grin_samples/SimpleGame/src"
    work = tools.OUTPUT / "work/generated" / disc.name
    shutil.rmtree(work, ignore_errors=True)
    out = work / "out"
    out.mkdir(parents=True)
    _convert(out, game, ["-optimize"], "cube_show.txt")
    _install(out / "cube_show.xlet.java", work / "java/CubeCommands.java")
    (out / "cube_show.grinview.java").unlink()
    library = [p for p in bdj.java_files(book / "AuthoringTools/grin/library/src") if p.name != "Debug.java"]
    sources = library + bdj.java_files(book / "xlets/GrinXlet/src/deploy", game, work / "java")
    classes = bdj.compile_java(sources, tools.OUTPUT / "work/classes" / disc.name)
    bdj.pack(disc.bdmv / "JAR/00000.jar", classes)
    shutil.copytree(out, disc.bdmv / "JAR/00000")
    parameters = ["cube_show.grin", "S:Initialize", "CubeDirector", "-nofonts", "BDMV/JAR/00000/"]
    disc.bdjo("00000", [Application("com.hdcookbook.grinxlet.GrinXlet", parameters=parameters)])
    disc.identity()
    bdj.navigate(disc, "00000")


def _menu_assets(disc, image, work):
    assets = work / "assets"
    shutil.copytree(image / "bookmenu/src/com/hdcookbook/bookmenu/assets", assets)
    parser = bdj.compile_java(bdj.java_files(image / "tools/jdk/src", image / "tools/shared/src"),
                              work / "parser", [_grin_compiler()], release=8)
    options = ["-extension_parser", "com.hdcookbook.bookmenu.menu.MenuExtensionParser"]
    _convert(assets, assets, options, "menu.txt", "mosaics.txt", classpath=[parser])
    _install(assets / "menu.xlet.java", work / "java/com/hdcookbook/bookmenu/menu/commands/MenuShowCommands.java")
    (assets / "menu.grinview.java").unlink()
    _install(assets / "sound.bdmv", disc.bdmv / "AUXDATA/sound.bdmv")
    _install(assets / "Font/Lisa.ttf", disc.bdmv / "AUXDATA/00000.otf")
    _install(assets / "Font/dvb.fontindex", disc.bdmv / "AUXDATA/dvb.fontindex")
    shutil.rmtree(assets / "Graphics")
    bdj.pack(disc.bdmv / "JAR/00004.jar", assets)


def menu(disc):
    """The whole HD Cookbook disc: a monitor xlet, a GRIN menu, the Gun Bunny game and five playlists."""
    book = tools.source("hdcookbook")
    image = book / "xlets/hdcookbook_discimage"
    library = book / "AuthoringTools/grin/library/src"
    work = tools.OUTPUT / "work/generated" / disc.name
    shutil.rmtree(work, ignore_errors=True)
    work.mkdir(parents=True)
    _menu_assets(disc, image, work)
    pages = "com/hdcookbook/bookmenu"
    sources = image / "bookmenu/src"

    monitor = bdj.java_files(sources / pages / "monitor", library / "com/hdcookbook/grin/util")
    monitor.append(sources / pages / "MonitorIXCInterface.java")
    monitor = bdj.compile_java(monitor, work / "monitor")
    shutil.copy(sources / pages / "monitor/bluray.MonitorXlet.perm", monitor / pages / "monitor")

    listed = [p for p in bdj.java_files(sources) if "monitor" not in p.parts]
    listed += bdj.java_files(library, work / "java", image / "tools/shared/src")
    listing = bdj.compile_java(listed, work / "menu")
    shutil.copy(sources / pages / "menu/bluray.MenuXlet.perm", listing / pages / "menu")

    bunny = image / "gunbunny/src"
    game = bdj.compile_java(bdj.java_files(bunny), work / "game")
    bdj.pack(disc.bdmv / "JAR/00001.jar", monitor)
    bdj.pack(disc.bdmv / "JAR/00002.jar", listing)
    bdj.pack(disc.bdmv / "JAR/00003.jar", game, bunny / "com/hdcookbook/gunbunny/assets")
    bdj.sign(disc, "00001", "00002", organisation=ORGANISATION)

    background = disc.clip("00000", Recipe(10, "smptehdbars"))
    film = disc.clip("00001", Recipe(24))
    disc.simple_playlist("00000", background)
    disc.simple_playlist("00001", film, chapters=(0, 2, 6, 10, 14, 18, 22))
    disc.simple_playlist("00002", film, chapters=(0, 12))
    disc.simple_playlist("00003", background)
    disc.simple_playlist("00004", background)

    def application(xlet, jar, app_id, **options):
        return Application(f"com.hdcookbook.{xlet}", jar, app_id, ORGANISATION, priority=128, **options)

    disc.bdjo("00000", [
        application("bookmenu.monitor.MonitorXlet", "00001", 0x4001, name="monitor"),
        application("bookmenu.menu.MenuXlet", "00002", 0x4002, name="menu"),
        application("gunbunny.GunBunnyXlet", "00003", 0x0003, autostart=False, name="bunny"),
    ], jars=("00001", "00002", "00003", "00004"), font="00000")
    disc.identity(ORGANISATION)
    bdj.navigate(disc, "00000")


def bunny(disc):
    """Gun Bunny on its own: direct drawing against the clock, sounds and video behind."""
    source = tools.source("hdcookbook") / "xlets/hdcookbook_discimage"
    game = source / "gunbunny/src"
    classes = bdj.compile_java(bdj.java_files(game), tools.OUTPUT / "work/classes" / disc.name)
    bdj.pack(disc.bdmv / "JAR/00000.jar", classes, game / "com/hdcookbook/gunbunny/assets")
    shutil.copy(source / "bookmenu/src/com/hdcookbook/bookmenu/assets/sound.bdmv", disc.bdmv / "AUXDATA/sound.bdmv")
    disc.simple_playlist("00003", disc.clip("00000", Recipe(10, "smptehdbars")))
    disc.bdjo("00000", [Application("com.hdcookbook.gunbunny.GunBunnyXlet")])
    disc.identity()
    bdj.navigate(disc, "00000")


DISCS = {"cookbook-hello": hello, "cookbook-cube": cube, "cookbook-menu": menu, "cookbook-bunny": bunny}


def build(disc):
    DISCS[disc.name](disc)
