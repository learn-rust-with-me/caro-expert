#!/usr/bin/env python3
"""Technical harness regression only; no GUI or provider execution."""
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
from unittest.mock import patch

root=Path(__file__).resolve().parent
script=root/"p009-operator.py"
original=Path(sys.argv[1]).resolve()
spec=importlib.util.spec_from_file_location("operator_p009",script)
m=importlib.util.module_from_spec(spec)
spec.loader.exec_module(m)

with tempfile.TemporaryDirectory() as d:
    work=Path(d)
    def new_evidence(before, expect, error=None):
        created=set(work.glob("P009-evidence-*"))-before
        assert len(created)==1
        folder=created.pop()
        report=json.loads((folder/"report.json").read_text())
        assert report["runtime_uat"]=="NOT_RUN" and report["launch"]=="NOT_RUN"
        assert report["exit_code"] is None and report["verify_only"] is True
        assert report["static_verification"]==expect, report
        assert report.get("error")==error, report
        assert (folder/"operator.md").read_text(encoding="utf-8")==m.CHECKLIST
        assert not (folder/"stdout.log").exists() and not (folder/"stderr.log").exists()
        if expect=="PASS":
            p=m.PINS[report["package_platform"]]
            assert report["artifact_id"]==p["artifact_id"]
            assert report["original_sha256"]==p["outer_sha"]
            assert report["archive_sha256"]==p["archive_sha"]
            assert report["binary_sha256"]==p["binary_sha"]
            expected={"report.json","operator.md","MANIFEST.json"}
            for entry in p["manifest"]:
                if entry["name"]==p["binary"]:
                    continue
                value=(folder/entry["name"]).read_bytes()
                assert len(value)==entry["size"] and hashlib.sha256(value).hexdigest()==entry["sha256"]
                expected.add(entry["name"])
            assert json.loads((folder/"MANIFEST.json").read_text())["files"]==p["manifest"]
            assert {f.name for f in folder.iterdir()}==expected
        return report

    def run(path, expect, error=None):
        before=set(work.glob("P009-evidence-*"))
        proc=subprocess.run([sys.executable,str(script),str(path),"--verify-only"],cwd=work)
        assert proc.returncode==expect, proc.returncode
        return new_evidence(before,"PASS" if expect==0 else "FAIL",error)

    good=run(original,0)
    assert good["artifact_id"] in (16857644345,16858296275)
    tampered=work/"tampered.zip"
    payload=bytearray(original.read_bytes())
    payload[len(payload)//2]^=1
    tampered.write_bytes(payload)
    run(tampered,1,"original Actions ZIP SHA-256 mismatch")
    run(work/"missing.zip",1,"unaccepted original ZIP size")

    # Controlled I/O fault, not a simulated app launch or runtime UAT.
    before=set(work.glob("P009-evidence-*"))
    cwd=Path.cwd()
    try:
        os.chdir(work)
        with patch.object(sys,"argv",[str(script),str(original),"--verify-only"]), \
             patch.object(m.tempfile,"TemporaryDirectory",side_effect=OSError("injected extraction directory failure")):
            assert m.main()==1
    finally:
        os.chdir(cwd)
    new_evidence(before,"FAIL","injected extraction directory failure")
    print("Extraction failure report is FAIL; no launch attempted")
print("4/4 technical cases PASS; actual runtime UAT NOT_RUN")
