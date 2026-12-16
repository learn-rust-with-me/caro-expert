#!/usr/bin/env python3
"""Metadata rejection tests with no binary launch; run after inventory generation."""
import copy
import importlib.util
import json
from pathlib import Path
import sys

spec = importlib.util.spec_from_file_location("p010", Path(__file__).with_name("p010-inventory.py"))
m = importlib.util.module_from_spec(spec)
spec.loader.exec_module(m)
report = json.loads(Path(sys.argv[1]).read_text(encoding="utf-8"))
assert report["inventory_status"] == "VERIFIED_METADATA_ONLY" and report["distribution_status"] == "BLOCKED"
assert report["union"] == len(report["rows"]) == 275 and report["shared"] == 216
assert report["windows_only"] == 7 and report["linux_only"] == 52 and report["lock_only"] == 96
assert report["root_license"] == "NOT_DECLARED" and report["advisory_scan"] == "NOT_RUN"
assert all(row["notice_review"] == "NOT_RUN" for row in report["rows"])
platform, _, data = m.p009.verified_package(Path(sys.argv[2]))
assert platform == "windows-x64"
metadata = json.loads(data["DEPENDENCIES.json"])
lock = {m.identity(row) for row in report["rows"]}
assert len(m.validate(metadata, platform, lock)) == 223

def reject(mutator, expected):
    bad = copy.deepcopy(metadata)
    mutator(bad)
    try:
        m.validate(bad, platform, lock)
    except ValueError as exc:
        assert str(exc) == expected, str(exc)
    else:
        raise AssertionError("invalid metadata accepted")

reject(lambda d: d["packages"].append(d["packages"][0]), "duplicate dependency identity")
reject(lambda d: d["packages"][0].update(version="0.0.invalid"), "dependency identity not in frozen lock")
reject(lambda d: d.update(target="wrong"), "metadata schema/target mismatch")
reject(lambda d: d.update(status="LICENSE_CLEARANCE_PASS"), "metadata scope mismatch")
reject(lambda d: d["packages"][0].update(license=""), "invalid license metadata")
assert m.flags(None) == ["MISSING_LICENSE_METADATA"]
assert "GPL_ALTERNATIVE_OR_TERM_REVIEW" in m.flags("Apache-2.0 OR GPL-2.0-only")
assert "LEGACY_SLASH_EXPRESSION" in m.flags("MIT/Apache-2.0")
print("8/8 inventory assertions/rejection groups PASS; release BLOCKED; runtime UAT not executed")
