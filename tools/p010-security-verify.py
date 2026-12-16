"""Check independent downloads and audit scope. Never infer legal or security clearance."""
import json
import os
from pathlib import Path
from runpy import run_path
import subprocess
import zlib

base = run_path(str(Path(__file__).with_name("p010-static.py")))
check, sha, unzip = base["check"], base["sha"], base["unzip"]
security = base["security"]
head = os.environ["GITHUB_SHA"]
db = security["DB"]
old = unzip(Path("previous.zip").read_bytes(),
            "0069c780193f95038253a5fc73826cb50a4a274d2c905bd5edbd1e652c05631c")
check(set(old) == {"native.json", "scope.json", "resources.csv", "registry.csv",
                   "obligations.csv", "ring-sections.csv"}, "P010.4e scope")
for name, data in sorted(old.items()):
    path = "docs/evidence/p0104e/" + name
    for rev in ("f3bc6ed402f3e278e4411aaf4378bfadad79b2d5", "HEAD"):
        check(data == subprocess.check_output(["git", "show", rev + ":" + path]), "mirror " + name)
    print("16961519661", name, sha(data), len(data), hex(zlib.crc32(data)))
check(json.loads(old["scope.json"])["head"] == "4ecb6abeb39a9b38541a47fc110206d7fca0b0c3", "prior head")

raw = Path("security.zip").read_bytes()
files = unzip(raw, os.environ["EXPECTED"].removeprefix("sha256:"))
print("Security artifact", os.environ["ARTIFACT"], sha(raw), len(raw), len(files))
for path, data in sorted(files.items()):
    print("CRC PASS", path, len(data), hex(zlib.crc32(data)), sha(data))
summary = json.loads(files["rustsec-disposition.json"])
report = json.loads(files["rustsec.json"])
check(files["audit-head.txt"].decode().strip() == head == summary["audit_head"], "head")
check(files["rustsec-db.txt"].decode().splitlines()[0] == db == summary["database_commit"], "DB")
check(summary["lock_sha256"] == security["p009"].LOCK and summary["distribution"] == "BLOCKED", "scope")
check("0.23.0" in summary["scanner"] and "0.23.0" in files["scanner-version.txt"].decode(), "scanner")
rc = int(files["rustsec-exit.txt"])
actual = security["validate_scan"](report, rc, db, 371)
check(all(summary[k] == v for k, v in actual.items()), "report mismatch")
lock = security["frozen_lock"]()
pins = {(p["name"], p["version"], p["source"]): p["checksum"] for p in lock if "checksum" in p}
rows = json.loads(files["crate-provenance.json"])["rows"]
seen = {(r["name"], r["version"], r["source"]): r["expected_sha256"] for r in rows}
check(len(rows) == len(pins) == 370 and seen == pins and
      all(r["status"] == "MATCH" and r["archive_sha256"] == [r["expected_sha256"]] for r in rows),
      "registry coverage")
print("Scanner digest", files["scanner-sha256.txt"].decode().split()[0])
print("Summary", json.dumps(summary, sort_keys=True))
print("Settings", json.dumps(report["settings"], sort_keys=True))
for category, records in [("vulnerability", report["vulnerabilities"]["list"]), *report["warnings"].items()]:
    for item in records:
        package = item["package"]
        check(pins[package["name"], package["version"], package["source"]] == package["checksum"],
              "finding outside lock")
        print("Finding", category, item["advisory"]["id"], package["name"], package["version"])
