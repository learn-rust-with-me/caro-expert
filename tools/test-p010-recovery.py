#!/usr/bin/env python3
"""Targeted remediation regression cases; no real UAT or network."""
import hashlib, importlib.util, pathlib, tempfile
p=pathlib.Path(__file__).with_name("p010-recovery.py")
spec=importlib.util.spec_from_file_location("recovery",p);m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m)
def reject(fn):
    try:fn()
    except ValueError:return
    raise AssertionError("invalid fixture accepted")
row={"name":"hexf-parse","version":"0.2.1"}
repo="https://github.com/lifthrasiir/hexf"
# Synthetic bytes only; pin substituted temporarily to exercise the verified mapping.
source=b"fixture source"
old=m.HEXF_SOURCE;m.HEXF_SOURCE=hashlib.sha256(source).hexdigest()
data={"parse/Cargo.toml":b'[package]\nname="hexf-parse"\nversion="0.2.1"\nlicense="CC0-1.0"\n',"parse/src/lib.rs":source}
assert m.package_path(row,repo,m.HEXF_REV,"",data.__getitem__)=="parse"
assert m.package_path(row,repo,"0"*40,"",data.__getitem__)==""
assert m.package_path(row,repo,m.HEXF_REV,"already-set",data.__getitem__)=="already-set"
data["parse/src/lib.rs"]=b"wrong";reject(lambda:m.package_path(row,repo,m.HEXF_REV,"",data.__getitem__))
m.HEXF_SOURCE=old
assert m.exact_byte_matches(b"abc",b"xabcabc")["offsets"]==[1,4]
assert m.exact_byte_matches(b"abc",b"ab")["status"]=="NO_EXACT_CONTIGUOUS_MATCH"
assert m.exact_byte_matches(b"a",b"a"*20)["more_matches"] is True
reject(lambda:m.exact_byte_matches(b"",b"abc"))
print("8/8 targeted recovery mapping and binary byte-search regression groups PASS")
