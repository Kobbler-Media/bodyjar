"""External programs and pinned sources the build depends on."""

import os
import re
import shutil
import subprocess
import tomllib
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUTPUT = Path(os.environ.get("BODYJAR_TEST_DISCS", Path.home() / ".cache/bodyjar-scratch/test-discs"))
LIBBLURAY_JAR_DIR = Path("/usr/share/java")


class Missing(Exception):
    pass


def run(*command, cwd=None, env=None, quiet=True):
    result = subprocess.run(
        [str(c) for c in command], cwd=cwd, env=env, text=True, errors="replace",
        stdout=subprocess.PIPE if quiet else None, stderr=subprocess.STDOUT if quiet else None,
    )
    if result.returncode:
        raise RuntimeError(f"{' '.join(map(str, command))}\nexit {result.returncode}\n{(result.stdout or '')[-4000:]}")
    return result.stdout or ""


def jdk(*accepted):
    """The first installed JDK whose major version is acceptable."""
    homes = [Path(os.environ["JAVA_HOME"])] if "JAVA_HOME" in os.environ else []
    homes += sorted(Path("/usr/lib/jvm").glob("*")) + sorted(Path.home().glob(".jdks/*"))
    found = {}
    for home in homes:
        release = home / "release"
        if release.exists() and (home / "bin/javac").exists():
            match = re.search(r'JAVA_VERSION="(\d+)', release.read_text())
            if match:
                found.setdefault(int(match[1]), home)
    for version in accepted:
        if version in found:
            return found[version]
    raise Missing(f"a JDK, one of versions {accepted} (found {sorted(found)})")


def compiler_jdk():
    # 11 still writes class version 50; 17 and 21 can only go down to 52.
    return jdk(11, 17, 21, 8)


def platform_jar():
    jars = [j for j in LIBBLURAY_JAR_DIR.glob("libbluray-j2se-*.jar")]
    if not jars:
        raise Missing("libbluray's BD-J classes (libbluray-j2se-*.jar in /usr/share/java)")
    return max(jars)


def check():
    problems = []
    for tool, why in {
        "git": "fetch pinned sources", "c++": "build tsMuxer", "cc": "build the reference driver",
        "ffmpeg": "encode the clips", "pkg-config": "find freetype, zlib and libbluray", "7z": "check the images",
    }.items():
        if not shutil.which(tool):
            problems.append(f"{tool} (to {why})")
    for package in ("freetype2", "zlib", "libbluray"):
        if subprocess.run(["pkg-config", "--exists", package], check=False).returncode:
            problems.append(f"{package} development files")
    if shutil.which("ffmpeg"):
        encoders = run("ffmpeg", "-hide_banner", "-encoders")
        problems += [f"ffmpeg with {e}" for e in ("libx264", "libx265", "ac3") if not re.search(rf" {e} ", encoders)]
    for probe in (compiler_jdk, platform_jar):
        try:
            probe()
        except Missing as missing:
            problems.append(str(missing))
    if problems:
        raise Missing("\n  ".join(["missing:"] + problems))


def source(name):
    """A pinned checkout, in its own directory under the output tree."""
    pin = tomllib.loads((ROOT / "sources.toml").read_text())[name]
    target = OUTPUT / "sources" / f"{name}-{pin['commit'][:12]}"
    if not (target / ".complete").exists():
        shutil.rmtree(target, ignore_errors=True)
        target.mkdir(parents=True)
        run("git", "init", "-q", target)
        run("git", "-C", target, "fetch", "-q", "--depth", "1", pin["url"], pin["commit"])
        run("git", "-C", target, "checkout", "-q", "FETCH_HEAD")
        head = run("git", "-C", target, "rev-parse", "HEAD").strip()
        if head != pin["commit"]:
            raise RuntimeError(f"{name}: fetched {head}, expected {pin['commit']}")
        for patch in sorted((ROOT / "patches").glob(f"{name}-*.patch")):
            run("git", "-C", target, "apply", patch)
        (target / ".complete").touch()
    return target


def tsmuxer():
    """Compiled directly: the project's CMake files add nothing for one Linux binary."""
    checkout = source("tsmuxer")
    binary = OUTPUT / "tools" / checkout.name
    if binary.exists():
        return binary
    objects = binary.with_suffix(".objects")
    objects.mkdir(parents=True, exist_ok=True)
    media = checkout / "libmediation"
    files = [*(checkout / "tsMuxer").glob("*.cpp"), checkout / "tsMuxer/osdep/textSubtitlesRenderFT.cpp"]
    files += [p for p in media.rglob("*.cpp") if "win32" not in str(p).lower()]
    flags = ["-std=c++17", "-O2", "-w", f"-I{media}", f"-I{checkout / 'tsMuxer'}"]
    flags.append('-DTSMUXER_VERSION="pinned"')
    flags += run("pkg-config", "--cflags", "freetype2", "zlib").split()

    def compile_one(path):
        target = objects / (path.relative_to(checkout).as_posix().replace("/", "_") + ".o")
        run("c++", *flags, "-c", path, "-o", target)
        return target

    with ThreadPoolExecutor(max(1, os.cpu_count() // 2)) as pool:
        linked = list(pool.map(compile_one, sorted(files)))
    run("c++", "-o", binary, *linked, *run("pkg-config", "--libs", "freetype2", "zlib").split(), "-lpthread")
    shutil.rmtree(objects)
    return binary
