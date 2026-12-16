#!/usr/bin/env python3
"""Fail-closed checks for P010.2 report parsing and crate digests."""
import copy
import importlib.util
from pathlib import Path
import tempfile

spec=importlib.util.spec_from_file_location("security",Path(__file__).with_name("p010-security.py"))
m=importlib.util.module_from_spec(spec)
spec.loader.exec_module(m)

def reject(fn):
    try:
        fn()
    except (ValueError, KeyError, TypeError):
        return
    raise AssertionError("invalid evidence accepted")

report={"database":{"advisory-count":1,"last-commit":None},"lockfile":{"dependency-count":371},
        "settings":{"ignore":[],"target_arch":[],"target_os":[],"severity":None,"informational_warnings":["unmaintained","unsound","notice"]},
        "vulnerabilities":{"count":0,"found":False,"list":[]},"warnings":{}}
assert m.validate_scan(report,0,m.DB,371)["advisory_disposition"]=="NO_KNOWN_ADVISORIES_IN_PINNED_SNAPSHOT"
v=copy.deepcopy(report)
v["vulnerabilities"]={"count":1,"found":True,"list":[{}]}
assert m.validate_scan(v,1,m.DB,371)["advisory_disposition"]=="REVIEW_REQUIRED"
reject(lambda:m.validate_scan(v,0,m.DB,371))
reject(lambda:m.validate_scan(report,2,m.DB,371))
reject(lambda:m.validate_scan(report,0,"0"*40,371))
reject(lambda:m.validate_scan(report,0,m.DB,370))
v=copy.deepcopy(report); v["settings"]["ignore"]=["RUSTSEC-X"]
reject(lambda:m.validate_scan(v,0,m.DB,371))
with tempfile.TemporaryDirectory() as tmp:
    root=Path(tmp); d=root/"index"; d.mkdir()
    p={"name":"fixture","version":"1.0.0","source":m.REGISTRY,"checksum":m.sha(b"original")}
    assert m.archive_checks([p],root)[0]["status"]=="MISSING"
    f=d/"fixture-1.0.0.crate"; f.write_bytes(b"original")
    assert m.archive_checks([p],root)[0]["status"]=="MATCH"
    f.write_bytes(b"tampered")
    assert m.archive_checks([p],root)[0]["status"]=="MISMATCH_OR_AMBIGUOUS"
for classes in (["unmaintained"], ["notice", "unsound"], ["notice", "notice", "unsound"], "notice"):
    partial = copy.deepcopy(report)
    partial["settings"]["informational_warnings"] = classes
    reject(lambda: m.validate_scan(partial, 0, m.DB, 371))
print("10 P010.2 assertion groups and 4 partial warning controls PASS")
