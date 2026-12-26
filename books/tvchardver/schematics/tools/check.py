#!/usr/bin/env python3
"""Consistency checks for the netlist/*.md transcriptions.

Reads every ```text block, takes `REF.PIN NET` pairs, and reports:
- a pin given two different nets,
- a pin number outside the part's pin count (from the Parts table type),
- nets used by only one pin on the sheet that have no cross-sheet reference `(n)`.
A line `R12 NETA NETB value` (also `C`, `TB`) joins two nets. Nets on lines carrying a `?` are not reported as single-pin.
"""
import re, sys, pathlib, collections

PINS = {
    "z80": 40, "74ls245": 20, "74ls244": 20, "74ls75": 16, "74ls74": 14, "74157": 16,
    "74ls157": 16, "74ls00": 14, "74ls08": 14, "74ls10": 14, "74ls20": 14, "74ls32": 14,
    "74ls139": 16, "74ls175": 16, "74ls109": 16, "74ls02": 14, "74ls04": 14, "74ls123": 16, "mc6845": 40, "2732": 24, "2764": 28, "27128": 28,
}
PAIR = re.compile(r"\b([A-Z]+\d+)\.(\d+)\s+([^\s#]+)")
POWER = {"GND", "+5V", "+12V", "-12V", "-5V", "nc"}

def part_types(text):
    types = {}
    for line in text.splitlines():
        m = re.match(r"\|\s*([A-Z0-9, ]+?)\s*\|\s*([^|]+)\|", line)
        if not m or m.group(1) in ("Ref",):
            continue
        t = m.group(2).lower()
        n = None
        for k, v in PINS.items():
            if k in t.replace(" ", ""):
                n = max(n or 0, v)
        for ref in re.split(r"[ ,]+", m.group(1)):
            if ref and n:
                types[ref] = n
    return types

def check(path):
    text = path.read_text()
    types = part_types(text)
    blocks = re.findall(r"```text\n(.*?)```", text, re.S)
    pins, nets, xref, unsure = {}, collections.defaultdict(set), set(), set()
    problems = []
    for block in blocks:
        for line in block.splitlines():
            line = line.split("#")[0]
            m = re.match(r"\s*((?:R|C|TB)\d+)\s+(\S+)\s+(\S+)", line)
            if m:  # passive or jumper: two nets, value ignored
                for i, net in enumerate(m.group(2, 3)):
                    if re.search(r"\(\d", net):
                        xref.add(re.sub(r"[?(].*", "", net))
                    base = re.sub(r"[?(].*", "", net).rstrip("?")
                    nets[base].add(f"{m.group(1)}.{i + 1}")
                    if "?" in net:
                        unsure.add(base)
                continue
            for ref, pin, net in PAIR.findall(line):
                if re.search(r"\(\d", net):
                    xref.add(re.sub(r"[?(].*", "", net))
                base = re.sub(r"[?(].*", "", net).rstrip("?")
                if "?" in net or "?" in line:
                    unsure.add(base)
                key = f"{ref}.{pin}"
                if key in pins and pins[key] != base:
                    problems.append(f"{key}: {pins[key]} vs {base}")
                pins[key] = base
                nets[base].add(key)
                if ref in types and not 1 <= int(pin) <= types[ref]:
                    problems.append(f"{key}: pin outside 1-{types[ref]}")
    for net, members in sorted(nets.items()):
        if len(members) == 1 and net not in POWER | xref | unsure:
            problems.append(f"single-pin net {net}: {next(iter(members))}")
    return len(pins), problems

if __name__ == "__main__":
    root = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else pathlib.Path(__file__).parent.parent / "netlist")
    for path in sorted(root.glob("*.md")):
        n, problems = check(path)
        print(f"{path.name}: {n} pins, {len(problems)} findings")
        for p in problems:
            print("  " + p)
