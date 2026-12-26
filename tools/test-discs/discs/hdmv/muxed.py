"""A disc tsMuxer authors end to end, image included, so nothing on it comes from our own writers."""

from testdiscs import media

WRITES_IMAGE = True


def build(disc):
    recipe = media.Recipe(6, audio={"eng": 440, "deu": 550})
    media.author(recipe, disc.root, "--auto-chapters=1")
    image = disc.root.with_suffix(".iso")
    image.unlink(missing_ok=True)
    media.author(recipe, image, "--auto-chapters=1", "--label=TSMUXER")
