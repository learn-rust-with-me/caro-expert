#!/usr/bin/env python3
"""Verify downloaded P011 technical evidence, never grant physical UAT."""
import argparse
import hashlib
import json
import math
from pathlib import Path
import struct
from PIL import Image
import numpy as np
from p011_grid import cyan_trace_pixels

BASELINE_SHA="9076c35a6dd1a23b60e25b131297bc6489b22aaa217f8004dd1f5b3a97b1222a"
def require(ok,msg):
    if not ok: raise ValueError(msg)
def sha(path):return hashlib.sha256(path.read_bytes()).hexdigest()
def percentile(v,p):return round(sorted(v)[math.ceil(len(v)*p)-1],3)
def verify_restore(root,lane,required):
    r=lane["hover_restore_evidence"]
    if not required:
        require(r is None,"unexpected reference restoration evidence")
        return
    require(r is not None and r["changed_pixels"]==r["max_channel_delta"]==0,
            "missing exact restoration evidence")
    images=[]
    for label in ("before","after"):
        name=r[label]
        require(Path(name).name==name and name.endswith(".png"),"unsafe restoration path")
        path=root/name
        require(sha(path)==r[label+"_sha256"],"restoration digest mismatch")
        images.append(np.asarray(Image.open(path).convert("RGB")))
    require(np.array_equal(*images),"restoration pixel mismatch")
def main():
    p=argparse.ArgumentParser();p.add_argument("root",type=Path);p.add_argument("--head",required=True);p.add_argument("--run",required=True);p.add_argument("--attempt",required=True);a=p.parse_args()
    r=json.loads((a.root/"report.json").read_text())
    require((r["head"],r["run"],r["attempt"])==(a.head,a.run,a.attempt),"wrong exact run")
    require(r["status"]=="TECHNICAL_OBSERVATION_COMPLETE" and r["physical_uat"]=="NOT_RUN" and r["frame_intervals"]=="NOT_MEASURED","scope/status mismatch")
    expected=[("baseline",0),("candidate",0),("candidate",1),("baseline",1)]
    require([(l["variant"],l["lane"]) for l in r["lanes"]]==expected,"lane schedule mismatch")
    candidate=(a.root/"candidate-sha256.txt").read_text().split()[0]
    require(sha(a.root/"candidate-linux-x64")==candidate,"candidate executable digest mismatch")
    positions={}; times={}; files=set()
    for l in r["lanes"]:
        v=l["variant"]
        require(l["binary_sha256"]==(BASELINE_SHA if v=="baseline" else candidate),"binary hash mismatch")
        require(l["actual_physical_uat"]=="NOT_RUN" and l["hover_transitions"]==3 and l["warmup_excluded"]==1 and len(l["raw"])==15,"lane coverage mismatch")
        require(l["empty_grid_checks"]==18,"empty grid integrity coverage mismatch")
        require(l["strict_empty_trace_checks"]==(22 if v=="candidate" else 0) and
                l["full_hover_restore"]==(v=="candidate"),"strict empty trace coverage mismatch")
        verify_restore(a.root,l,v=="candidate")
        raw=l["raw"];positions.setdefault(v,[]).extend((s["row"],s["col"]) for s in raw)
        times.setdefault(v,[]).extend(s["click_to_x11_visible_ms"] for s in raw)
        require(len(l["captures"])==5,"screenshot coverage mismatch")
        require({tuple(x["size"]) for x in l["captures"]}=={(900,620),(1200,840),(1408,1056)},"missing window size")
        require(any(x.get("counts")=={"x":4,"o":4} for x in l["captures"]),"missing eight-stone capture")
        for c in l["captures"]:
            name=c["file"];require(Path(name).name==name and name.endswith(".png") and name not in files,"unsafe/duplicate capture")
            files.add(name);path=a.root/name
            require(sha(path)==c["sha256"],"screenshot digest mismatch")
            raw=path.read_bytes();require(raw[:8]==b"\x89PNG\r\n\x1a\n" and raw[12:16]==b"IHDR","invalid PNG")
            require(tuple(c["size"])==struct.unpack(">II",raw[16:24]),"PNG size mismatch")
            if v=="candidate" and name.endswith("-empty.png"):
                require(cyan_trace_pixels(np.asarray(Image.open(path).convert("RGB")),c["grid"])==0,"residual cyan trace in candidate screenshot")
    require(positions["baseline"]==positions["candidate"] and len(set(positions["baseline"]))==30,"paired positions mismatch")
    for v,vals in times.items():
        require(len(vals)==30 and all(isinstance(x,(int,float)) and math.isfinite(x) and x>0 for x in vals),"invalid samples")
        s={"count":30,"p50_ms":percentile(vals,.5),"p95_ms":percentile(vals,.95),"p99_ms":percentile(vals,.99),"max_ms":round(max(vals),3)}
        require(s==r["summary"][v],"summary mismatch")
    b=r["summary"]["baseline"]["p95_ms"];c=r["summary"]["candidate"]["p95_ms"]
    require(r["performance_proxy"]==("WITHIN_REVIEW_TARGET" if c<=50 and c<=max(b*1.25,b+5) else "REVIEW_REQUIRED"),"disposition mismatch")
    print(json.dumps({"verified_captures":len(files),"paired_samples":30,"performance_proxy":r["performance_proxy"],"physical_uat":"NOT_RUN"},indent=2))
if __name__=="__main__":main()
