#!/usr/bin/env python3
"""Technical harness regression only; no GUI or provider execution."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile

root=Path(__file__).resolve().parent
script=root/"p009-operator.py"
original=Path(sys.argv[1]).resolve()
with tempfile.TemporaryDirectory() as d:
    work=Path(d)
    def run(path, expect):
        before=set(work.glob("P009-evidence-*"))
        proc=subprocess.run([sys.executable,str(script),str(path),"--verify-only"],cwd=work)
        assert proc.returncode==expect, proc.returncode
        created=set(work.glob("P009-evidence-*"))-before
        assert len(created)==1
        report=json.loads((created.pop()/"report.json").read_text())
        assert report["runtime_uat"]=="NOT_RUN" and report["launch"]=="NOT_RUN"
        assert report["static_verification"]==("PASS" if expect==0 else "FAIL")
        return report
    good=run(original,0)
    assert good["artifact_id"] in (16857644345,16858296275)
    tampered=work/"tampered.zip"
    payload=bytearray(original.read_bytes())
    payload[len(payload)//2]^=1
    tampered.write_bytes(payload)
    run(tampered,1)
    run(work/"missing.zip",1)
print("3/3 technical cases PASS; actual runtime UAT NOT_RUN")
