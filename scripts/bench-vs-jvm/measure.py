#!/usr/bin/env python3
"""The measurement core of scripts/bench-vs-jvm (run by run.sh).

Every scenario: one discarded warm-up run, then `--runs` sequential
synchronous runs. Per run we record:

  - wall clock of the child process (exec -> exit), via a monotonic
    clock around Popen/wait;
  - the child's peak RSS, via os.wait4's per-child rusage
    (ru_maxrss, KiB on Linux);
  - any in-process markers the fixture prints (PHASE/READY/NS/
    CHECKSUM lines), medians of which go into the table.

Outputs a markdown table on stdout and the raw samples to
results/latest.json. Also records /proc/loadavg at start and end (the
honesty note: this machine is shared).

Usage: run.sh startup [--runs N] [--frames F]
"""

import argparse
import json
import os
import statistics
import subprocess
import time

HERE = os.path.dirname(os.path.abspath(__file__))
DRIVER = os.path.join(HERE, "driver", "target", "release", "bench-vs-jvm-driver")

# The JVM options libbluray passes when it JNI_CreateJavaVMs for BD-J
# (thirdparty/libbluray/src/libbluray/bdj/bdj.c, _create_jvm). The
# -Dawt.toolkit/-Djava.awt.graphicsenv pairs need libbluray's own
# java.awt.BD* classes, which are not on a stock JVM's path, so the
# memory/signal-shape flags are what transfers:
LB_FLAGS = ["-Xms256M", "-Xmx256M", "-Xss2048k", "-Xrs"]


def run_once(argv):
    """Run one child synchronously; return (wall_s, peak_rss_kib,
    stdout, stderr, rc)."""
    t0 = time.monotonic()
    proc = subprocess.Popen(argv, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    # Read the pipes to EOF (output is small — no deadlock) WITHOUT
    # reaping, then os.wait4 gives this child's own rusage (peak RSS).
    out = proc.stdout.read()
    err = proc.stderr.read()
    _, status, ru = os.wait4(proc.pid, 0)
    wall = time.monotonic() - t0
    return (wall, ru.ru_maxrss, out.decode(errors="replace"),
            err.decode(errors="replace"), os.waitstatus_to_exitcode(status))


def markers(stdout):
    """Pull the numeric in-process markers out of a fixture's stdout.
    Returns {key: [values]} — one value per occurrence (there is one
    occurrence per run)."""
    got = {}

    def add(k, v):
        got.setdefault(k, []).append(v)

    for line in stdout.splitlines():
        parts = line.split()
        if len(parts) >= 3 and parts[0] == "PHASE":
            add("phase:" + parts[1], float(parts[2]))
        elif len(parts) >= 2 and parts[0] == "READY":
            try:
                add("ready_internal_ms", float(parts[1]))
            except ValueError:
                pass
        elif len(parts) == 2 and parts[0] == "NS":
            add("loop_ns", int(parts[1]))
        elif len(parts) == 2 and parts[0] == "CHECKSUM":
            add("checksum", parts[1])
    return got


def measure(name, argv, runs):
    """Warm-up + `runs` measured runs; returns a summary dict."""
    run_once(argv)  # warm-up (page cache, CDS touch, first link)
    samples = []
    for _ in range(runs):
        wall, rss, out, err, rc = run_once(argv)
        if rc != 0:
            raise SystemExit(
                f"{name}: exit {rc}\n{argv}\nstdout:\n{out}\nstderr:\n{err}"
            )
        samples.append({"wall_ms": wall * 1e3, "peak_rss_mib": rss / 1024.0,
                        "marks": markers(out)})
    walls = [s["wall_ms"] for s in samples]
    rss = [s["peak_rss_mib"] for s in samples]
    per_key = {}
    for s in samples:
        for k, vs in s["marks"].items():
            per_key.setdefault(k, []).extend(vs)
    summary = {
        "name": name,
        "argv": argv,
        "runs": runs,
        "wall_ms_median": statistics.median(walls),
        "wall_ms_min": min(walls),
        "wall_ms_max": max(walls),
        "wall_ms_first": walls[0],
        "peak_rss_mib_median": statistics.median(rss),
        "marks_median": {k: statistics.median(v) for k, v in per_key.items()},
        "checksum_stable": len(set(per_key.get("checksum", []))) <= 1,
        "samples": samples,
    }
    return summary


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--runs", type=int, default=7)
    ap.add_argument("--frames", type=int, default=50000,
                    help="BenchWork frame count (choose so bodyjar "
                         "takes ~1-3 s)")
    args = ap.parse_args()

    if not os.path.exists(DRIVER):
        raise SystemExit(f"driver binary missing: {DRIVER} (run run.sh)")

    load0 = open("/proc/loadavg").read().split()[:3]
    java = "java"
    cp_menu = "classes/wrappers:classes/basics:classes/stubs"
    cp_bench = "classes"

    scenarios = [
        # --- floors: what does starting a process cost, by runtime? ---
        ("java -version (JVM init, no main)", [java, "-version"]),
        ("java -Xshare:off -version (no CDS)", [java, "-Xshare:off", "-version"]),
        ("java Empty (bare main, CDS default)",
         [java, "-cp", "classes/wrappers", "Empty"]),
        ("java -Xshare:off Empty",
         [java, "-Xshare:off", "-cp", "classes/wrappers", "Empty"]),
        ("java +libbluray-flags Empty",
         [java, *LB_FLAGS, "-cp", "classes/wrappers", "Empty"]),
        # --- xlet ready: the deployment-shaped comparison ---
        ("bodyjar: process -> MenuXlet ready", [DRIVER, "startup"]),
        ("HotSpot: process -> MenuXlet ready (stubs, +LB flags)",
         [java, *LB_FLAGS, "-Djava.awt.headless=true", "-cp", cp_menu, "MenuStart"]),
        # --- sustained workload: the like-for-like pair ---
        (f"bodyjar: BenchWork.run({args.frames})",
         [DRIVER, "workload", str(args.frames)]),
        (f"HotSpot JIT: BenchWork {args.frames}",
         [java, "-cp", cp_bench, "bench.BenchWork", str(args.frames)]),
        (f"HotSpot -Xint: BenchWork {args.frames}",
         [java, "-Xint", "-cp", cp_bench, "bench.BenchWork", str(args.frames)]),
    ]

    results = [measure(name, argv, args.runs) for name, argv in scenarios]
    load1 = open("/proc/loadavg").read().split()[:3]

    os.makedirs(os.path.join(HERE, "results"), exist_ok=True)
    with open(os.path.join(HERE, "results", "latest.json"), "w") as f:
        json.dump({"loadavg_start": load0, "loadavg_end": load1,
                   "frames": args.frames, "runs": args.runs,
                   "lb_flags": LB_FLAGS, "results": results}, f, indent=2)

    # ---- markdown ----
    print()
    print("| scenario | wall median (ms) | wall min–max | peak RSS (MiB) | in-process markers (median) |")
    print("|---|---|---|---|---|")
    for r in results:
        mark_str = ", ".join(
            f"{k}={v:g}" if isinstance(v, (int, float)) else f"{k}={v}"
            for k, v in sorted(r["marks_median"].items())
        )
        print(f"| {r['name']} | {r['wall_ms_median']:.1f} | "
              f"{r['wall_ms_min']:.1f}–{r['wall_ms_max']:.1f} | "
              f"{r['peak_rss_mib_median']:.1f} | {mark_str or '—'} |")
    print()
    print(f"runs per scenario: {args.runs} (+1 warm-up each); frames: {args.frames}")
    print(f"loadavg start {load0} / end {load1}")

    # parity check: bodyjar and HotSpot must agree on the checksum
    bodyjar = next(r for r in results if r["name"].startswith("bodyjar: BenchWork"))
    hotspot = next(r for r in results if "HotSpot JIT" in r["name"])
    bj = bodyjar["marks_median"].get("checksum")
    hj = hotspot["marks_median"].get("checksum")
    if bj is not None and hj is not None and bj != hj:
        print(f"WARNING: checksum mismatch bodyjar={bj} hotspot={hj}")
    elif bj is not None:
        print(f"parity: checksum {bj} agrees across runtimes")
    print("checksum stable across runs:",
          {r["name"]: r["checksum_stable"] for r in results if r["checksum_stable"] is not None}
          if any(r["marks_median"].get("checksum") for r in results) else "n/a")


if __name__ == "__main__":
    main()