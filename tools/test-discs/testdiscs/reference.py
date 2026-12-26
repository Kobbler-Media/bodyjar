"""Plays a disc with the system libbluray and records, or checks, what it did."""

import hashlib
import json
import os
import shutil
import subprocess

from . import images, tools

EXPECTED = tools.ROOT / "expected"
OWN = tools.ROOT / "own"


SOURCE = tools.ROOT / "reference/player.c"
OUR_HEADERS = tools.ROOT.parents[1] / "crates/bodyjar-bluray/include"


def driver(library=None):
    """The player linked to the system libbluray, or to a library of ours."""
    if library:
        folder = tools.OUTPUT / "tools" / "bodyjar"
        folder.mkdir(parents=True, exist_ok=True)
        # Replaced rather than overwritten: another run may have it mapped.
        shutil.copy2(library, folder / "libbluray.new")
        (folder / "libbluray.new").replace(folder / "libbluray.so.4")
        binary = folder / "player"
        flags = ["-I", OUR_HEADERS, folder / "libbluray.so.4", f"-Wl,-rpath,{folder}"]
        tools.run("cc", "-O2", "-Wall", "-Wextra", "-o", binary, SOURCE, *flags, "-lpthread")
        return binary
    digest = hashlib.sha256(SOURCE.read_bytes()).hexdigest()[:12]
    binary = tools.OUTPUT / "tools" / f"player-{digest}"
    if not binary.exists():
        binary.parent.mkdir(parents=True, exist_ok=True)
        flags = tools.run("pkg-config", "--cflags", "--libs", "libbluray").split()
        tools.run("cc", "-O2", "-Wall", "-Wextra", "-o", binary, SOURCE, *flags, "-lpthread")
    return binary


def version():
    return "libbluray " + tools.run("pkg-config", "--modversion", "libbluray").strip()


def _environment(work, needs_java):
    environment = dict(os.environ, HOME=str(work), LIBBLURAY_PERSISTENT_ROOT=f"{work}/persistent/",
                       LIBBLURAY_CACHE_ROOT=f"{work}/cache/")
    if needs_java:
        environment["JAVA_HOME"] = str(tools.jdk(17, 21, 11, 8))
        # The BD-J trace level is what lets the xlet's own System.out lines through.
        environment["BD_DEBUG_MASK"] = "0x2800"
        environment["JAVA_TOOL_OPTIONS"] = f"-Djava.io.tmpdir={work}/tmp"
    return environment


def play(entry, image, player=None):
    """Runs the scripted input; returns the trace lines, the xlet's own lines and the frames."""
    work = tools.OUTPUT / "work" / ("bodyjar" if player else "reference") / entry["id"]
    shutil.rmtree(work, ignore_errors=True)
    (work / "tmp").mkdir(parents=True)
    script = work / "script.txt"
    script.write_text("\n".join(entry["input"]) + "\n")
    with open(work / "output.log", "wb") as log:
        result = subprocess.run([player or driver(), image, script, work], stdout=log, stderr=subprocess.STDOUT,
                                env=_environment(work, entry["kind"] == "bdj"), timeout=300, check=False)
    trace = (work / "trace.txt").read_text().splitlines() if (work / "trace.txt").exists() else []
    output = (work / "output.log").read_text(errors="replace").splitlines()
    xlet = [line[line.index("TRACE ") + 6:] for line in output if "TRACE " in line]
    frames = {path.stem: path.read_bytes() for path in sorted(work.glob("*.rgba"))}
    for path in work.glob("*.rgba"):
        path.unlink()
    shutil.rmtree(work / "tmp")
    return {"ok": result.returncode == 0, "trace": trace, "xlet": xlet, "frames": frames}


def record(entry, image):
    seen = play(entry, image)
    folder = EXPECTED / entry["id"]
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    hashes = {}
    for name, rgba in seen["frames"].items():
        hashes[name] = hashlib.sha256(rgba).hexdigest()
        images.write_png(folder / f"{name}.png", rgba)
    problems = [] if seen["ok"] else ["the script did not finish"]
    problems += _unmet(entry, seen)
    observed = {"reference": version(), "completed": seen["ok"], "events": seen["trace"], "xlet": seen["xlet"], "frames": hashes}
    (folder / "observed.json").write_text(json.dumps(observed, indent=1) + "\n")
    return problems


def _in_order(wanted, got):
    remaining = iter(got)
    return [line for line in wanted if line not in remaining]


def _corrected(entry):
    """What to expect of a player that does better than libbluray where the manifest says so."""
    authored = entry.get("authored_pixels", [])
    settled = {tuple(pixel[:3]) for pixel in authored}
    expected = [pixel for pixel in entry.get("expect_pixels", []) if tuple(pixel[:3]) not in settled]
    return dict(entry, expect_pixels=expected + authored)


def _unmet(entry, seen):
    """Manifest expectations, which hold for any player, that this run did not meet."""
    problems = []
    for line in _in_order(entry.get("expect_events", []), seen["trace"]):
        problems.append(f"event missing or out of order: {line}")
    for line in _in_order(entry.get("expect_xlet", []), seen["xlet"]):
        problems.append(f"xlet line missing or out of order: {line}")
    for name, x, y, colour in entry.get("expect_pixels", []):
        at = 4 * (y * images.WIDTH + x)
        found = seen["frames"].get(name, b"")[at:at + 4]
        if not images.near(found, bytes.fromhex(colour), 3):
            problems.append(f"frame {name} at {x},{y}: {found.hex() or 'no frame'}, expected {colour}")
    # Authored expectations describe a correct player where libbluray is known to fall short.
    checked = {pixel[0] for pixel in entry.get("expect_pixels", []) + entry.get("authored_pixels", [])}
    for name, rgba in seen["frames"].items():
        if not any(rgba) and name not in checked:
            problems.append(f"frame {name} is blank and the manifest does not say it should be")
    return problems


def compare(entry, image, player=None):
    """Problems found when playing again; empty when the recorded behaviour repeats."""
    folder = EXPECTED / entry["id"]
    wanted = json.loads((folder / "observed.json").read_text())
    seen = play(entry, image, player)
    problems = [] if seen["ok"] else ["the script did not finish"]
    problems += _unmet(_corrected(entry) if player else entry, seen)
    authored = {pixel[0] for pixel in entry.get("authored_pixels", [])} if player else set()
    for line in _in_order(entry.get("authored_xlet", []), seen["xlet"]) if player else []:
        problems.append(f"xlet line missing or out of order: {line}")
    for name in wanted["frames"]:
        if name in entry.get("unstable_frames", []) or name in authored:
            continue
        if name not in seen["frames"]:
            problems.append(f"no frame {name}")
            continue
        own = player and name in entry.get("own_frames", [])
        kept = (OWN / entry["id"] if own else folder) / f"{name}.png"
        share = images.difference(images.read_png(kept), seen["frames"][name], 3)
        if share > (0.0 if own else entry.get("frame_tolerance", 0.0)):
            problems.append(f"frame {name}: {share:.2%} of pixels differ")
    return problems
