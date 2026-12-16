#!/usr/bin/env python3
"""Download exact-attempt original ZIPs and verify GitHub's advertised digest before extraction."""
import argparse
import hashlib
import json
import pathlib
import subprocess
import tempfile
import zipfile

def need(ok, message):
    if not ok:
        raise RuntimeError(message)

def main():
    p=argparse.ArgumentParser()
    p.add_argument("--root",type=pathlib.Path,required=True)
    p.add_argument("--out",type=pathlib.Path,required=True)
    p.add_argument("--repo",required=True);p.add_argument("--head",required=True);p.add_argument("--run",required=True);p.add_argument("--attempt",type=int,required=True)
    a=p.parse_args()
    base=f"repos/{a.repo}/actions"
    data=json.loads(subprocess.check_output(["gh","api",f"{base}/runs/{a.run}/artifacts?per_page=100"]))
    need(data["total_count"]==len(data["artifacts"]), "artifact pagination")
    a.root.mkdir(parents=True,exist_ok=False)
    audit=[]
    for sh in range(8):
        name=f"p0068-{sh}-a{a.attempt}"
        matches=[x for x in data["artifacts"] if x["name"]==name]
        need(len(matches)==1, f"missing/duplicate artifact {name}")
        r=matches[0]
        need(not r["expired"] and str(r["workflow_run"]["id"])==a.run and r["workflow_run"]["head_sha"]==a.head, "mixed run/head")
        with tempfile.TemporaryDirectory() as td:
            path=pathlib.Path(td)/"raw.zip"
            with path.open("wb") as f:
                subprocess.run(["gh","api",f"{base}/artifacts/{r['id']}/zip"],stdout=f,check=True)
            with path.open("rb") as f:
                digest=hashlib.file_digest(f,"sha256").hexdigest()
            need(r["digest"]=="sha256:"+digest, "ZIP digest mismatch")
            dst=a.root/name;dst.mkdir()
            with zipfile.ZipFile(path) as z:
                seen=set()
                for f in z.infolist():
                    q=pathlib.PurePosixPath(f.filename)
                    need(not q.is_absolute() and ".." not in q.parts and "\\" not in f.filename and f.filename not in seen,"ZIP member")
                    need((f.external_attr>>16)&0o170000!=0o120000,"symlink member")
                    seen.add(f.filename)
                need(z.testzip() is None,"ZIP CRC")
                z.extractall(dst)
            audit.append(dict(name=name,id=r["id"],sha256=digest,size=path.stat().st_size,files=sorted(seen)))
            a.out.write_text(json.dumps(audit,indent=2)+"\n")
if __name__=="__main__":
    main()
