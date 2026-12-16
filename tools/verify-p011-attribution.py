#!/usr/bin/env python3
"""Fail closed on incomplete diagnostic evidence; does not grant performance PASS."""
import argparse, hashlib, itertools, json, math
from pathlib import Path
import numpy as np
from PIL import Image
NAMES=("original","overdraw","cache")
ORDERS=list(itertools.permutations(NAMES))
DENSE=[("original","overdraw","cache"),("overdraw","cache","original"),("cache","original","overdraw")]
PINS={
  "original": "9076c35a6dd1a23b60e25b131297bc6489b22aaa217f8004dd1f5b3a97b1222a",
  "overdraw": "85617123854442f06d86c6143ba4ea3add29b0d67aa32891a8974772215d74d2",
  "cache": "b93b663ac92782f1bc779b5c51660100f8416c102a35963751fc4712b41a02af"
}
STAGES=["empty_hover","populate_64","dense_empty_hover","occupied_hover","dense_moves","panel_edit"]
def require(x,msg):
    if not x:raise ValueError(msg)
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def stats(a):
    require(a and all(type(x) in (float,int) and math.isfinite(x) and x>0 for x in a),"invalid latency")
    s=sorted(a)
    return {"count":len(s),"p50_ms":round(s[math.ceil(len(s)*.5)-1],3),
            "p95_ms":round(s[math.ceil(len(s)*.95)-1],3),"p99_ms":round(s[math.ceil(len(s)*.99)-1],3),
            "max_ms":round(max(s),3)}
def png(root,entry):
    name=entry["file"];require(Path(name).name==name and name.endswith(".png"),"unsafe image")
    p=root/name;require(sha(p)==entry["sha256"],"PNG digest")
    with Image.open(p) as im:
        require(im.format=="PNG","not PNG")
        if "size" in entry:require(list(im.size)==entry["size"],"PNG dimensions")
        return np.asarray(im.convert("RGB"))
def restore(root,files,strict=True):
    require(len(files)==2 and files[0]["file"]!=files[1]["file"],"missing before/after")
    a,b=[png(root,x) for x in files]
    require(a.shape==b.shape,"restoration dimensions")
    changed=int(np.any(a!=b,axis=2).sum())
    if strict:require(changed==0,"nonzero restoration pixels")
    return changed
def main():
    p=argparse.ArgumentParser();p.add_argument("root",nargs="?",type=Path)
    p.add_argument("--head");p.add_argument("--run");p.add_argument("--attempt")
    p.add_argument("--self-test",action="store_true");a=p.parse_args()
    if a.self_test:
        require(stats([1.,2.,3.,4.])["p95_ms"]==4.,"nearest rank")
        for vals in ([],[0.],[float("nan")]):
            try:stats(vals)
            except ValueError:continue
            raise ValueError("invalid sample accepted")
        print("percentile and invalid sample regression PASS");return
    r=json.loads((a.root/"report.json").read_text())
    require((r["head"],r["run"],r["attempt"])==(a.head,a.run,a.attempt),"wrong exact run")
    require(r["status"]=="DIAGNOSTIC_OBSERVATION_COMPLETE" and r["scope"]=="DIAGNOSTIC_ONLY" and
            r["performance_acceptance"]==r["physical_uat"]=="NOT_RUN","scope/status")
    require(set(r["pins"])==set(NAMES) and all(r["pins"][n]["binary_sha256"]==PINS[n] for n in NAMES),"binary pins")
    require([(x["block"],x["name"]) for x in r["first_move"]]==[(b,n) for b,o in enumerate(ORDERS) for n in o],"timing order")
    samples={n:[] for n in NAMES};positions={n:[] for n in NAMES}
    captures=0;restores=0;reference_restoration=[];profile_status=[];dense_summary={n:{} for n in NAMES}
    for l in r["first_move"]:
        n=l["name"];d=a.root/"first-move"/str(l["block"])/n
        require(l["binary_sha256"]==PINS[n] and len(l["raw"])==5 and l["warmup_excluded"]==1,"first lane")
        require(len(l["captures"])==3,"first capture coverage")
        for c in l["captures"]:png(d,c);captures+=1
        if n!="original":
            z=l["hover_restore_evidence"];require(z["changed_pixels"]==z["max_channel_delta"]==0,"first restore")
            restore(d,[{"file":z[k],"sha256":z[k+"_sha256"]} for k in ("before","after")]);restores+=1
        positions[n].extend((x["row"],x["col"]) for x in l["raw"])
        samples[n].extend(x["click_to_x11_visible_ms"] for x in l["raw"])
    require(len(set(positions["original"]))==30 and positions["original"]==positions["overdraw"]==positions["cache"],"unpaired first move")
    summary={n:stats(samples[n]) for n in NAMES}
    require(summary==r["first_move_summary"],"summary mismatch")
    for kind in ("dense","profile"):
        require([(x["block"],x["name"]) for x in r[kind]]==[(b,n) for b,o in enumerate(DENSE) for n in o],"dense/profile order")
        for e in r[kind]:
            n=e["name"];d=a.root/kind/str(e["block"])/n
            require(sha(d/"lane.json")==e["lane_sha256"],"lane digest")
            l=json.loads((d/"lane.json").read_text())
            require(l["status"]=="OBSERVATION_COMPLETE" and l["binary_sha256"]==PINS[n],"dense lane identity")
            require(l["mode"]==("intrusive" if kind=="profile" else "untraced"),"mixed profiling/timing")
            require([s["stage"] for s in l["stages"]]==STAGES,"missing stage")
            require(len(l["captures"])==2,"dense capture coverage")
            png(d,l["mode_capture"]);captures+=1
            for c in l["captures"]:png(d,c);captures+=1
            for s in l["stages"]:
                name=s["stage"]
                require(s["wall_window_ns"]>0,"bad stage window")
                if name in ("empty_hover","dense_empty_hover","occupied_hover"):
                    strict=n!="original"
                    require(s["strict_required"]==strict,"changed restoration scope")
                    diff=restore(d,s["restoration_files"],strict)
                    require(s["restoration"]["changed_pixels"]==diff and s["events"]==12,"hover integrity")
                    require(s["restoration_status"]==("EXACT" if diff==0 else "REFERENCE_DIFFERENCE_OBSERVED"),"restoration status")
                    if strict:restores+=1
                    else:reference_restoration.append({"kind":kind,"block":e["block"],"stage":name,"changed_pixels":diff})
                if name=="populate_64":require(s["positions"]==r["fixture"][:64] and s["stone_count_after"]==64,"density fixture")
                if name=="dense_moves":require(s["positions"]==r["fixture"][64:] and s["stone_count_after"]==72,"density fixture")
                if name=="panel_edit":
                    require(s["board_changed_pixels"]==0 and len(s["field_delta_per_event"])==12 and
                            all(x["changed_pixels"]>0 for x in s["field_delta_per_event"]),"panel integrity")
                    field=[png(d,x) for x in s["field_files"]]
                    require(len(field)==2 and field[0].shape==field[1].shape,"field proof")
                    require(int(np.any(field[0]!=field[1],axis=2).sum())==s["field_delta_per_event"][0]["changed_pixels"],"field diff mismatch")
                values=s.get("latency_ms",[])
                if kind=="profile":require(not values,"intrusive latency leaked")
                else:
                    count={"empty_hover":12,"populate_64":64,"dense_empty_hover":12,"occupied_hover":0,"dense_moves":8,"panel_edit":0}[name]
                    require(len(values)==count,"untraced sample coverage")
                    if values:dense_summary[n].setdefault(name,[]).extend(values)
            if kind=="profile":
                pr=l["profile"];require(pr["status"] in ("COMPLETE","UNAVAILABLE_OR_PARTIAL"),"profile status")
                require(pr["status"]!="COMPLETE" or len(pr["raw"])==480,"incomplete profile declared complete")
                require(all(x["stage"] in STAGES and x["ip"]>0 for x in pr["raw"]),"invalid IP")
                profile_status.append({"name":n,"block":e["block"],"status":pr["status"],"samples":len(pr["raw"]),"error":pr["error"]})
    print(json.dumps({"scope":"DIAGNOSTIC_ONLY","first_move":summary,
        "dense_untraced":{n:{k:stats(x) for k,x in v.items()} for n,v in dense_summary.items()},
        "verified_captures":captures,"verified_required_restoration_pairs":restores,"reference_restoration":reference_restoration,"profile_status":profile_status,
        "performance_acceptance":"NOT_RUN","physical_uat":"NOT_RUN"},indent=2))
if __name__=="__main__":main()
