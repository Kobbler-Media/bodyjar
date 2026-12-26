#!/usr/bin/env python3
"""Turns the log of gt.c into a .trace file: normalize.py <log> <trace> <first play|the top menu>. See ../README.md."""
import re, sys

CMD = re.compile(r"hdmv_vm\.c:997: (\d{4}):\s+([0-9a-f]{8}) ([0-9a-f]{8}),([0-9a-f]{8})\s+(\S+)\s*(.*)$")
PIN = re.compile(r"hdmv_vm\.c:1017:\s+:  \[\s*dst 0x([0-9a-f]+) <== 0x([0-9a-f]+)\s*(src 0x([0-9a-f]+) <== 0x([0-9a-f]+)\s*)?\]")
JUMP_O = re.compile(r"hdmv_vm\.c:575: _jump_object\(\): jumping to object (\d+)")
JUMP_T = re.compile(r"hdmv_vm\.c:594: _jump_title\((\d+)\)")

def normalize(path, out, header, entry):
    obj = None
    lines = []
    seen_first_step = False
    pending_jump0 = []
    for line in open(path):
        line = line.rstrip("\n")
        m = JUMP_O.search(line)
        if m:
            n = int(m.group(1))
            if not seen_first_step:
                pending_jump0.append(n)
                continue
            lines.append(f"J {n}")
            obj = n
            continue
        m = JUMP_T.search(line)
        if m:
            t = int(m.group(1))
            lines.append(f"T {t}")
            # libbluray writes the title register here, but does not log it.
            lines.append(f"W 4 {t:x}")
            continue
        m = PIN.search(line)
        if m:
            od, nd = int(m.group(1), 16), int(m.group(2), 16)
            lines.append(f"R {od:x} {nd:x}")
            if m.group(4):
                lines.append(f"Rs {int(m.group(4),16):x} {int(m.group(5),16):x}")
            continue
        m = CMD.search(line)
        if m:
            pc, word, dst, src, op, ops = m.groups()
            ops = " ".join(ops.split())
            seen_first_step = True
            lines.append(f"S {obj} {int(pc)} {dst} {src} {op}" + (f" {ops}" if ops else ""))
            continue
    # With the top menu, gt.c jumps to object 0 twice before a command runs. Keep one.
    firsts = [l for l in pending_jump0]
    keep = firsts[-1] if firsts else None
    if keep is not None:
        obj = keep
        lines = [re.sub(r"^S None ", f"S {keep} ", l) if l.startswith("S None ") else l for l in lines]
    body = (entry or []) + ([f"J {keep}"] if keep is not None else []) + lines
    with open(out, "w") as f:
        f.write(header)
        f.write("\n".join(body) + "\n")
    steps = sum(1 for l in body if l.startswith("S "))
    pins = sum(1 for l in body if l.startswith("R"))
    print(f"{out}: {steps} steps, {pins} pins, {len(body)} lines")

log, out, start = sys.argv[1:]
normalize(log, out, f"# What the HDMV machine of libbluray 1.5.1 did from {start}. See README.md for the format.\n",
          ["W 4 ffff" if start == "first play" else "W 4 0"])
