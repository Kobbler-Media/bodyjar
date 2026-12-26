"""Small Blu-ray compliant clips: ffmpeg encodes, tsMuxer muxes."""

import hashlib
import shutil
import struct
from dataclasses import dataclass, field

from . import playlist, tools


@dataclass(frozen=True)
class Format:
    size: str
    rate: str
    video_format: int
    rate_code: int
    coding: int = playlist.AVC
    interlaced: bool = False

    @property
    def hdr(self):
        return self.coding == playlist.HEVC

    @property
    def tsmuxer_rate(self):
        numerator, _, denominator = self.rate.partition("/")
        return f"{int(numerator) / int(denominator or 1):.3f}"


FILM = Format("1920x1080", "24000/1001", 6, 1)
FORMATS = {
    "1080p24": FILM,
    # tsMuxer mistimes x264's MBAFF, so AVC carries 25p the way discs do: progressive frames in a 1080i stream.
    "1080i50": Format("1920x1080", "25", 4, 3, interlaced=True),
    "1080i60": Format("1920x1080", "30000/1001", 4, 4, playlist.MPEG2, interlaced=True),
    "720p50": Format("1280x720", "50", 5, 6),
    "720p60": Format("1280x720", "60000/1001", 5, 7),
    "2160p24hdr": Format("3840x2160", "24000/1001", 8, 1, playlist.HEVC),
}


@dataclass(frozen=True)
class Clip:
    """What a playlist needs to know about a muxed clip; times are on the 45 kHz clock."""

    number: str
    format: Format
    start: int
    end: int
    audio: tuple = ()
    subtitles: tuple = ()
    menu: bool = False

    def at(self, seconds):
        return self.start + round(seconds * 45000)

    def streams(self):
        form = self.format
        out = [playlist.video(0x1011, form.video_format, form.rate_code, form.coding, form.hdr)]
        out += [playlist.audio(0x1100 + i, language) for i, language in enumerate(self.audio)]
        out += [playlist.subtitle(0x1200 + i, language) for i, language in enumerate(self.subtitles)]
        return out + ([playlist.menu(0x1400)] if self.menu else [])


@dataclass
class Recipe:
    seconds: float
    picture: str = "testsrc2"
    format: Format = FILM
    audio: dict = field(default_factory=lambda: {"eng": 440})
    subtitles: dict = field(default_factory=dict)
    menu: bytes = b""
    secondary: str = ""


_HDR10 = "G(13250,34500)B(7500,3000)R(34000,16000)WP(15635,16450)L(10000000,1)"


def _video(recipe, path):
    form = recipe.format
    group = round(float(form.tsmuxer_rate))
    source = f"{recipe.picture}=size={form.size}:rate={form.rate}:duration={recipe.seconds}"
    if form.coding == playlist.MPEG2:
        # Draw at twice the rate, then weave, so the two fields of a frame really differ.
        numerator, _, denominator = form.rate.partition("/")
        source = source.replace(f"rate={form.rate}", f"rate={2 * int(numerator)}/{denominator or 1}") + ",interlace=scan=tff"
    command = ["ffmpeg", "-y", "-hide_banner", "-loglevel", "error", "-f", "lavfi", "-i", source, "-threads", "1"]
    if form.hdr:
        parameters = (
            f"log-level=error:profile=main10:level-idc=5.1:high-tier=1:keyint={group}:min-keyint=1:open-gop=0:aud=1:"
            "repeat-headers=1:hrd=1:vbv-maxrate=40000:vbv-bufsize=40000:hdr10=1:colorprim=bt2020:transfer=smpte2084:"
            f"colormatrix=bt2020nc:chromaloc=2:master-display={_HDR10}:max-cll=1000,400:frame-threads=1:pools=1"
        )
        command += ["-pix_fmt", "yuv420p10le", "-c:v", "libx265", "-preset", "veryfast", "-crf", "34"]
        command += ["-x265-params", parameters, "-f", "hevc", path]
    elif form.coding == playlist.MPEG2:
        command += ["-pix_fmt", "yuv420p", "-c:v", "mpeg2video", "-flags", "+ildct+ilme", "-g", "15"]
        command += ["-b:v", "8M", "-maxrate", "15M", "-bufsize", "9M", "-f", "mpeg2video", path]
    else:
        parameters = (
            f"bluray-compat=1:level=4.1:keyint={group}:min-keyint=1:open-gop=1:slices=4:aud=1:nal-hrd=vbr:"
            "vbv-maxrate=15000:vbv-bufsize=15000:colorprim=bt709:transfer=bt709:colormatrix=bt709:threads=1"
        )
        if form.interlaced:
            parameters += ":fake-interlaced=1:pic-struct=1"
        command += ["-pix_fmt", "yuv420p", "-c:v", "libx264", "-profile:v", "high", "-preset", "veryfast"]
        command += ["-crf", "32", "-x264-params", parameters, "-f", "h264", path]
    tools.run(*command)


def _tone(seconds, frequency, path):
    source = f"sine=frequency={frequency}:sample_rate=48000:duration={seconds}"
    tools.run("ffmpeg", "-y", "-hide_banner", "-loglevel", "error", "-f", "lavfi", "-i", source,
              "-ac", "2", "-c:a", "ac3", "-b:a", "192k", "-f", "ac3", path)


def _elementary(kind, key, extension, make):
    digest = hashlib.sha256(repr(key).encode()).hexdigest()[:16]
    path = tools.OUTPUT / "work/elementary" / f"{kind}-{digest}.{extension}"
    if not path.exists():
        path.parent.mkdir(parents=True, exist_ok=True)
        partial = path.with_suffix(".partial")
        make(partial)
        partial.rename(path)
    return path


def _inset(recipe):
    form = Format("1280x720", FILM.rate, 5, FILM.rate_code)
    inset = Recipe(recipe.seconds, recipe.secondary, form)
    video = _elementary("video", (inset.seconds, inset.picture, form), "264", lambda p: _video(inset, p))
    placement = "pipCorner=TopRight, pipHOffset=80, pipVOffset=60, pipScale=1/2"
    return f'V_MPEG4/ISO/AVC, "{video}", fps={form.tsmuxer_rate}, secondary, {placement}'


def _tracks(recipe):
    form = recipe.format
    coding, extension = {
        playlist.AVC: ("V_MPEG4/ISO/AVC", "264"), playlist.HEVC: ("V_MPEGH/ISO/HEVC", "hevc"), playlist.MPEG2: ("V_MPEG-2", "m2v"),
    }[form.coding]
    key = (recipe.seconds, recipe.picture, form)
    video = _elementary("video", key, extension, lambda p: _video(recipe, p))
    yield f'{coding}, "{video}", fps={form.tsmuxer_rate}'
    if recipe.secondary:
        yield _inset(recipe)
    for language, frequency in recipe.audio.items():
        tone = _elementary("tone", (recipe.seconds, frequency), "ac3", lambda p: _tone(recipe.seconds, frequency, p))
        yield f'A_AC3, "{tone}", lang={language}'
    for language, data in recipe.subtitles.items():
        path = _elementary("subtitle", data, "sup", lambda p: p.write_bytes(data))
        yield f'S_HDMV/PGS, "{path}", lang={language}'
    if recipe.menu:
        path = _elementary("menu", recipe.menu, "sup", lambda p: p.write_bytes(recipe.menu))
        yield f'S_HDMV/IGS, "{path}", lang=eng'


def author(recipe, target, *options):
    """Runs tsMuxer; `target` is a directory, or an image when it ends in .iso."""
    meta = "\n".join([" ".join(["MUXOPT --blu-ray --vbr --vbv-len=500", *options]), *_tracks(recipe)])
    path = tools.OUTPUT / "work" / "current.meta"
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(meta + "\n")
    tools.run(tools.tsmuxer(), path, target)


def first_item_times(mpls):
    """In and out time of the first play item of a playlist file."""
    at = struct.unpack_from(">I", mpls, 8)[0]
    return struct.unpack_from(">II", mpls, at + 10 + 2 + 9 + 2 + 1)


def mux(recipe, number, bdmv):
    key = hashlib.sha256(repr((recipe, tools.source("tsmuxer").name)).encode()).hexdigest()[:16]
    made = tools.OUTPUT / "work/clips" / key
    if not (made / "BDMV/PLAYLIST/00000.mpls").exists():
        shutil.rmtree(made, ignore_errors=True)
        author(recipe, made)
    for folder, extension in (("STREAM", "m2ts"), ("CLIPINF", "clpi")):
        shutil.copyfile(made / f"BDMV/{folder}/00000.{extension}", bdmv / folder / f"{number}.{extension}")
    start, end = first_item_times((made / "BDMV/PLAYLIST/00000.mpls").read_bytes())
    return Clip(number, recipe.format, start, end, tuple(recipe.audio), tuple(recipe.subtitles), bool(recipe.menu))
