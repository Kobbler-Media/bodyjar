#!/usr/bin/env python3
"""Interleaved bodyjar / HotSpot -Xint comparison over java/bench/Suite.java.

Usage: run.sh suite [--runs N] [--only a,b] [--driver PATH] [--base PATH]
--base adds a second bodyjar driver to the interleave (A/B of two builds).
Prints best-of-N loop times plus bodyjar's user-mode instructions for the loop;
checksums must agree across every runtime.
"""
import argparse
import os
import re
import subprocess

HERE = os.path.dirname(os.path.abspath(__file__))
DRIVER = os.path.join(HERE, "driver", "target", "release", "bench-vs-jvm-driver")
CLASSES = os.path.join(HERE, "classes")

# Iterations sized for roughly 50-300 ms under -Xint.
SUITE = [
    ("intloop", 5_000_000), ("longdouble", 4_000_000), ("fields", 3_000_000),
    ("statics", 5_000_000), ("virtual", 3_000_000), ("interface", 3_000_000),
    ("polymorphic", 2_000_000), ("calls", 2_000_000), ("recursion", 1_500),
    ("intarray", 8_000), ("bytearray", 8_000), ("refarray", 20_000), ("sieve", 800),
    ("switches", 4_000_000), ("alloc", 1_000_000), ("linkedlist", 20_000),
    ("strings", 60_000), ("stringscan", 30_000), ("hashtable", 300_000),
    ("hashmap", 300_000), ("vector", 40_000), ("exceptions", 100_000),
    ("synchronized", 1_000_000), ("casts", 2_000_000), ("matrix", 4_000), ("menu", 40_000),
    ("naps", 50_000),
]


def field(out, key):
    m = re.search(rf"^{key} (-?\d+)", out, re.M)
    if not m:
        raise SystemExit(f"no {key} in output:\n{out}")
    return int(m.group(1))


def run(argv):
    p = subprocess.run(argv, capture_output=True, text=True)
    if p.returncode:
        raise SystemExit(f"{argv} failed:\n{p.stdout}\n{p.stderr}")
    insns = field(p.stdout, "INSNS") if "INSNS" in p.stdout else 0
    return field(p.stdout, "CHECKSUM"), field(p.stdout, "NS") / 1e6, insns


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--runs", type=int, default=5)
    ap.add_argument("--only", default="")
    ap.add_argument("--driver", default=DRIVER)
    ap.add_argument("--base")
    a = ap.parse_args()
    only = [x for x in a.only.split(",") if x]
    geo, cnt = 1.0, 0
    head = "| bench | -Xint ms | bodyjar ms | ratio | bodyjar Minsn |"
    print(head + (" base ms | base Minsn |" if a.base else ""))
    print("|---|---|---|---|---|" + ("---|---|" if a.base else ""))
    for i, (name, n) in enumerate(SUITE):
        if only and name not in only:
            continue
        sides = {
            "x": lambda: run(["java", "-Xint", "-cp", CLASSES, "bench.Suite", str(i), str(n)]),
            "b": lambda: run([a.driver, "suite", str(i), str(n)]),
        }
        if a.base:
            sides["o"] = lambda: run([a.base, "suite", str(i), str(n)])
        got = {k: [] for k in sides}
        for _ in range(a.runs):
            for k, f in sides.items():
                got[k].append(f())
        sums = {s[0] for v in got.values() for s in v}
        if len(sums) != 1:
            raise SystemExit(f"{name}: checksums differ: {sums}")
        ms = {k: min(s[1] for s in v) for k, v in got.items()}
        ratio = ms["b"] / ms["x"]
        geo *= ratio
        cnt += 1
        row = f"| {name} | {ms['x']:.1f} | {ms['b']:.1f} | {ratio:.2f} | {min(s[2] for s in got['b']) / 1e6:.0f} |"
        if a.base:
            row += f" {ms['o']:.1f} | {min(s[2] for s in got['o']) / 1e6:.0f} |"
        print(row, flush=True)
    print(f"geomean ratio vs -Xint: {geo ** (1 / cnt):.2f} (below 1 is faster than -Xint)")


if __name__ == "__main__":
    main()
