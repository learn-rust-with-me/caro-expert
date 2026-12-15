#!/usr/bin/env python3
"""Fetch original Actions ZIPs, verify server digests, then independently inspect packages."""
import argparse
import importlib.util
import json
from pathlib import Path
import stat
import subprocess
import zipfile

spec = importlib.util.spec_from_file_location("verifier", Path(__file__).with_name("verify-p008.py"))
v = importlib.util.module_from_spec(spec)
spec.loader.exec_module(v)

def gh_json(path):
    return json.loads(subprocess.check_output(["gh", "api", path]))

def main():
    p = argparse.ArgumentParser()
    p.add_argument("--repo", required=True)
    p.add_argument("--head", required=True)
    p.add_argument("--run", required=True)
    p.add_argument("--attempt", type=int, required=True)
    p.add_argument("--out", type=Path, required=True)
    a = p.parse_args()
    v.require(v.git("rev-parse", "HEAD") == a.head, "review checkout mismatch")
    base = f"repos/{a.repo}/actions"
    run = gh_json(f"{base}/runs/{a.run}")
    v.require(str(run["id"]) == a.run and run["head_sha"] == a.head and run["run_attempt"] == a.attempt, "run identity")
    data = gh_json(f"{base}/runs/{a.run}/artifacts?per_page=100")
    v.require(data["total_count"] == len(data["artifacts"]), "artifact pagination")
    a.out.mkdir(parents=True, exist_ok=False)
    results = []
    for platform, (_, _, ext) in v.TARGETS.items():
        name = f"p008-{platform}-a{a.attempt}"
        matches = [x for x in data["artifacts"] if x["name"] == name]
        v.require(len(matches) == 1, f"missing/duplicate artifact {name}")
        r = matches[0]
        v.require(not r["expired"] and str(r["workflow_run"]["id"]) == a.run
                  and r["workflow_run"]["head_sha"] == a.head, "mixed artifact identity")
        raw = a.out / (name + ".original.zip")
        with raw.open("xb") as f:
            subprocess.run(["gh", "api", f"{base}/artifacts/{r['id']}/zip"], stdout=f, check=True)
        digest = v.file_sha(raw)
        v.require(r["digest"] == "sha256:" + digest, "original Actions ZIP digest mismatch")
        v.require(0 < raw.stat().st_size <= v.MAX_TOTAL, "outer ZIP size")
        dst = a.out / name
        dst.mkdir()
        inner = f"caro-iced-0.2.0-{platform}-{a.head[:12]}{ext}"
        expected, seen, total = {inner, inner+".sha256"}, set(), 0
        with zipfile.ZipFile(raw) as z:
            for i in z.infolist():
                v.require(i.filename in expected and i.filename not in seen and not i.is_dir()
                          and not i.flag_bits & 1 and stat.S_IFMT(i.external_attr >> 16) in (0,stat.S_IFREG),
                          "unsafe outer ZIP member")
                seen.add(i.filename)
                total += i.file_size
                v.require(0 < i.file_size <= v.MAX_TOTAL and total <= v.MAX_TOTAL, "outer member limit")
                (dst / i.filename).write_bytes(z.read(i))
        v.require(seen == expected, "outer membership")
        result = v.verify(dst, platform, a.head, a.run, a.attempt)
        result["original_actions_zip"] = {"id":r["id"],"name":name,"sha256":digest,"size":raw.stat().st_size}
        results.append(result)
        (a.out/"summary.json").write_text(json.dumps(results, indent=2,sort_keys=True)+"\n",encoding="utf-8")
        print(json.dumps(result, sort_keys=True))
    v.require(len(results) == 2, "incomplete platform review")

if __name__ == "__main__":
    main()
