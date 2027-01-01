#!/usr/bin/env python3
"""release.py COMPILER FOLDER: makes busframe-VERSION.zip twice and compares, then writes SBOM and SHA256SUMS beside it.

Run it in a clean checkout: everything in the folder but what git ignores goes in the archive. The same files give the same bytes.
COMPILER is the folder that replay.py unpacked or checked (see its SHA-256 there): the SBOM names that release, and this script doesn't
check the folder again."""
import hashlib, json, re, shutil, subprocess, sys, tempfile
from pathlib import Path

root = Path(__file__).resolve().parent.parent; kit, out = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve()
ignored = shutil.ignore_patterns("target", ".git", "replay-work", "replay-results", "dist", "__pycache__", ".DS_Store")
manifest = json.loads((root / "Rattle.json").read_text()); name, version = manifest["name"], manifest["version"]
replay = (root / "checks/replay.py").read_text(); compiler = {k: re.search(rf'^{k} = "([^"]+)"', replay, re.M)[1] for k in ("VERSION", "ARCHIVE")}
made = []
for _ in range(2):
    with tempfile.TemporaryDirectory() as folder:
        copy = Path(folder) / "copy"; shutil.copytree(root, copy, ignore=ignored)
        subprocess.run([sys.executable, str(kit / "cargo-rattle"), "pack", str(copy)], cwd=folder, check=True, stdout=subprocess.DEVNULL)
        made.append([p.read_bytes() for p in Path(folder).rglob(f"{name}-{version}.zip")][0])
if made[0] != made[1]: sys.exit("two packs of the same files differ")
out.mkdir(parents=True, exist_ok=True); archive = out / f"{name}-{version}.zip"; archive.write_bytes(made[0])
digest = hashlib.sha256(made[0]).hexdigest()
package = lambda id, name, version, licence, sha: {
    "SPDXID": f"SPDXRef-{id}", "name": name, "versionInfo": version, "downloadLocation": "NOASSERTION", "filesAnalyzed": False,
    "licenseConcluded": "NOASSERTION", "licenseDeclared": licence, "copyrightText": "NOASSERTION",
    "checksums": [{"algorithm": "SHA256", "checksumValue": sha}]}
sbom = {"spdxVersion": "SPDX-2.3", "dataLicense": "CC0-1.0", "SPDXID": "SPDXRef-DOCUMENT", "name": f"{name}-{version}",
        "documentNamespace": f"urn:sha256:{digest}", "creationInfo": {"created": "1980-01-01T00:00:00Z", "creators": ["Tool: checks/release.py"]},
        "packages": [package("busframe", name, version, "Apache-2.0", digest) | {"comment": "The crates busframe and busframe_client"},
                     package("rattle", "rattle-x86_64-linux", compiler["VERSION"], "NOASSERTION", compiler["ARCHIVE"])],
        "relationships": [
            {"spdxElementId": "SPDXRef-DOCUMENT", "relationshipType": "DESCRIBES", "relatedSpdxElement": "SPDXRef-busframe"},
            {"spdxElementId": "SPDXRef-rattle", "relationshipType": "BUILD_TOOL_OF", "relatedSpdxElement": "SPDXRef-busframe"}]}
(out / f"{name}-{version}.spdx.json").write_text(json.dumps(sbom, indent=1) + "\n")
files = [archive, out / f"{name}-{version}.spdx.json"]
(out / "SHA256SUMS").write_text("".join(f"{hashlib.sha256(f.read_bytes()).hexdigest()}  {f.name}\n" for f in files))
print((out / "SHA256SUMS").read_text(), end="")
