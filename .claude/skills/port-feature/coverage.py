#!/usr/bin/env python3
"""Lists what the Java emulator's clients may ask, and whether the server here reads it.

    coverage.py <path to the Polaris-Emulator checkout> > docs/PORTING.md

A header that is read is not always a feature that is finished: what a subject leaves out is said under
"Not here yet" in docs/ARCHITECTURE.md.
"""

import re
import sys
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parents[3]
java = Path(sys.argv[1]) / "Emulator/src/main/java/polaris/messages"

incoming = (java / "incoming/Incoming.java").read_text()
numbers = {
    name: int(number)
    for name, number in re.findall(r"static final int (\w+)\s*=\s*(-?\d+);", incoming)
}
manager = (java / "PacketManager.java").read_text()
registered = re.findall(
    r"registerHandler\(\s*Incoming\.(\w+)\s*,\s*([\w.]+?)(?:\.class|::new)", manager
)
packages = {
    path.stem: path.parent.relative_to(java / "incoming").as_posix()
    for path in (java / "incoming").rglob("*.java")
}

read_here = set()
for source in (HERE / "crates/server/src/session").glob("*.rs"):
    read_here |= {int(n) for n in re.findall(r"Header::new\((\d[\d_]*)\)", source.read_text().split("#[cfg(test)]")[0])}

subjects = defaultdict(dict)
for constant, handler in registered:
    if constant not in numbers:
        sys.exit(f"{constant} has no number")
    name = handler.split(".")[-1]
    subjects[packages.get(name, "elsewhere")][numbers[constant]] = name

asked = {number for handlers in subjects.values() for number in handlers}
done = asked & read_here
print("# How far the port is\n")
print("Written by `.claude/skills/port-feature/coverage.py` from the emulator's own list of handlers. Do")
print("not edit it by hand.\n")
print("A header that is read here is not always a feature that is finished: what a subject leaves out is")
print('under "Not here yet" in [ARCHITECTURE.md](ARCHITECTURE.md). Nor does this count what no client asks')
print("for, such as wired, games and what happens by the clock.\n")
print(f"**{len(done)} of {len(asked)}** headers a client may send are read.\n")
print("| Subject | Read | Of | Still to do |\n|---|---:|---:|---|")
for subject, handlers in sorted(subjects.items(), key=lambda s: (-len(s[1]), s[0])):
    left = sorted(name.removesuffix("Event") for number, name in handlers.items() if number not in read_here)
    shown = ", ".join(left[:6]) + (f" and {len(left) - 6} more" if len(left) > 6 else "")
    print(f"| {subject} | {len(handlers) - len(left)} | {len(handlers)} | {shown} |")
