#!/usr/bin/env python3
"""docs.py: does docs/API.md name each public function, type and case, and nothing that isn't there? Do the links between the
files lead somewhere? Is the code of docs/OPERATION.md the one that is tested?"""
import re, sys
from pathlib import Path
root = Path(__file__).resolve().parent.parent; wrong = []
source = "\n".join((root / f).read_text() for f in ("src/lib.rt", "src/writes.rt", "client/src/lib.rt", "client/src/writer.rt"))
api = (root / "docs/API.md").read_text()
names = set(re.findall(r"^\s*pub (?:fn|struct|enum) (\w+)", source, re.M))
for name in re.findall(r"^    ([A-Z]\w+)(?:,$|\(\w+\),$| \{)", source, re.M): names.add(name)
named = set(re.findall(r"\w+", api))
wrong += [f"docs/API.md doesn't name {n}" for n in sorted(names - named) if not n.endswith("_and_back") and n not in
          ("Good", "Read", "Bits", "Registers", "Coil", "Register", "Coils", "Done")]
for call in re.findall(r"`(\w+)\([^`]*\)`", api):
    if call not in names and call not in ("Exception", "NotSent", "Unknown"): wrong.append(f"docs/API.md names {call}, which isn't there")
for page in sorted(root.glob("*.md")) + sorted((root / "docs").glob("*.md")) + [root / "checks/README.md"]:
    for link in re.findall(r"\]\(([^)#]+)\)", page.read_text()):
        if "://" not in link and not (page.parent / link).exists(): wrong.append(f"{page.relative_to(root)}: no file {link}")
ready = re.search(r"```rust\n(.*?)```", (root / "docs/OPERATION.md").read_text(), re.S)[1]
if ready not in (root / "tests/client.rs").read_text(): wrong.append("docs/OPERATION.md: `ready` is not the one of tests/client.rs")
print("\n".join(wrong) or f"{len(names)} names, all links lead to a file"); sys.exit(bool(wrong))
