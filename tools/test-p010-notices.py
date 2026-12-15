#!/usr/bin/env python3
"""Synthetic archive rejection and classifier regression; never actual UAT."""
import copy
import importlib.util
import io
from pathlib import Path
import tarfile
import tempfile

spec=importlib.util.spec_from_file_location("notice",Path(__file__).with_name("p010-notices.py"))
m=importlib.util.module_from_spec(spec)
spec.loader.exec_module(m)

def require_rejected(fn):
    try:
        fn()
    except (ValueError,KeyError,TypeError):
        return
    raise AssertionError("invalid fixture accepted")

def fixture(extra=(), license_file=""):
    manifest=b'[package]\nname="fixture"\nversion="1.0.0"\nlicense="MIT OR Apache-2.0"\n'
    if license_file:
        manifest+=('license-file="'+license_file+'"\n').encode()
    f=io.BytesIO()
    with tarfile.open(fileobj=f,mode="w:gz") as tar:
        for name,raw in [("fixture-1.0.0/Cargo.toml",manifest),("fixture-1.0.0/LICENSE-MIT",b"example fixture only"),("fixture-1.0.0/licenses/NOTICE.txt",b"notice fixture only"),*extra]:
            t=tarfile.TarInfo(name);t.size=len(raw);tar.addfile(t,io.BytesIO(raw))
    return f.getvalue()

row={"name":"fixture","version":"1.0.0","source":m.REGISTRY,"license":"MIT OR Apache-2.0",
     "license_file_declared":False,"platforms":["linux-x64"]}
with tempfile.TemporaryDirectory() as tmp:
    store=Path(tmp)
    raw=fixture()
    result=m.scan_archive(raw,row,m.sha(raw),store)
    assert len(result["legal_text_candidates"])==2 and result["legal_clearance"]=="NOT_ESTABLISHED"
    assert result["license_selection"]=="NOT_SELECTED" and not result["evidence_flags"]
    require_rejected(lambda:m.scan_archive(raw,row,"0"*64,store))
    raw=fixture([("fixture-1.0.0/../escape",b"x")])
    require_rejected(lambda:m.scan_archive(raw,row,m.sha(raw),store))
    raw=fixture([("fixture-1.0.0/LICENSE-MIT",b"duplicate")])
    require_rejected(lambda:m.scan_archive(raw,row,m.sha(raw),store))
    raw=fixture([("fixture-1.0.0/terms/custom.txt",b"custom fixture")],"terms/custom.txt")
    r=copy.deepcopy(row);r["license_file_declared"]=True
    assert any(x["explicit_license_file"] for x in m.scan_archive(raw,r,m.sha(raw),store)["legal_text_candidates"])
    raw=fixture(license_file="../missing")
    assert "DECLARED_LICENSE_FILE_UNRESOLVED" in m.scan_archive(raw,r,m.sha(raw),store)["evidence_flags"]
assert "ALTERNATIVE_SELECTION_UNRESOLVED" in m.obligations("MIT/Apache-2.0")
assert "EXCEPTION_SCOPE_REVIEW" in m.obligations("Apache-2.0 WITH LLVM-exception")
assert "COPYLEFT_AND_SOURCE_OBLIGATION_REVIEW" in m.obligations("Apache-2.0 OR GPL-2.0-only")
assert m.parse_tree("fixture v1.0.0 (/tmp/fixture)|a,b\nlru v0.16.4| (*)\nlru v0.16.4|foo\n")[("lru","0.16.4")]=={"foo"}
# Reproduced SGR sequence from the original Linux feature artifact.
assert m.parse_tree("ttf-parser v0.25.1|variable-fonts \x1b[33m\x1b[2m(*)\x1b[39m\x1b[22m\n")=={("ttf-parser","0.25.1"):{"variable-fonts"}}
assert m.parse_tree("foo v1.0.0| (*)\nfoo v1.0.0|\n")=={("foo","1.0.0"):set()}
require_rejected(lambda:m.parse_tree("foo v1.0.0|a\x1b[2J"))
print("13/13 notice archive, obligation and feature parser assertion groups PASS")
