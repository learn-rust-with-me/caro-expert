"""Second job. Verify original Actions ZIP and expose review tables for independent replay."""
import csv
import hashlib
import io
import json
import os
import zipfile
import zlib
from runpy import run_path
from pathlib import Path

review = run_path(str(Path(__file__).with_name("p010-static-relocations.py")))
raw = Path("evidence.zip").read_bytes()
digest = hashlib.sha256(raw).hexdigest()
if digest != os.environ["EXPECTED"].removeprefix("sha256:"):
    raise ValueError("artifact digest mismatch")
print("Original Actions ZIP", digest, len(raw))
with zipfile.ZipFile(io.BytesIO(raw)) as z:
    if sorted(z.namelist()) != ["native.json", "obligations.csv", "registry.csv", "relocations.csv", "resources.csv", "ring-sections.csv", "scope.json"]:
        raise ValueError("unexpected evidence")
    reference = review["frozen_rows"](z.read("ring-sections.csv"))
    review["verify_relocations"](reference, review["read_csv"](z.read("relocations.csv")))
    for item in z.infolist():
        b = z.read(item)
        if zlib.crc32(b) != item.CRC:
            raise ValueError("CRC")
        print("verified", item.filename, hashlib.sha256(b).hexdigest(), len(b), hex(item.CRC))
        if item.filename.endswith(".csv"):
            rows = list(csv.DictReader(io.StringIO(b.decode())))
            if item.filename == "ring-sections.csv":
                if {r["platform"] for r in rows} != {"windows-x64", "linux-x64"}:
                    raise ValueError("platform coverage")
            elif len(rows) != {"relocations.csv": 1339, "obligations.csv": 274, "registry.csv": 370, "resources.csv": 37}[item.filename]:
                raise ValueError("row count")
        if item.filename == "scope.json" and json.loads(b)["head"] != os.environ["GITHUB_SHA"]:
            raise ValueError("head")
        # Lossless textual evidence only. No executables, source assets or license text.
        for line in b.decode().splitlines(keepends=True):
            print("AUDIT", item.filename, json.dumps(line, ensure_ascii=True))
