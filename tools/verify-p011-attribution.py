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
def check_field(b,a,n,i):
    require(b.shape==a.shape==(24,152,3),"field shape")
    # Compare ink in the last placeholder glyph. A blinking caret cannot
    # erase and restore all of those columns.
    left=20 if n=="original" else 24
    empty,typed=(b,a) if i%2==0 else (a,b)
    def ink(frame):
        return np.any(frame!=frame[:,100:101],axis=(0,2))
    require(ink(empty)[left:left+8].sum()>=5 and not ink(typed)[left:left+8].any()
            and ink(typed)[4:left].sum()>=3,"wrong coordinate transition")
    return int(np.any(b!=a,axis=2).sum())

def check_sched(s):
    start,end,diff=(s["sched_"+k] for k in ("before","after","delta"))
    for key in ("voluntary_ctxt_switches","nonvoluntary_ctxt_switches","schedstat"):
        if key not in start or key not in end:
            require(key not in diff,"unsupported counter")
            continue
        def values(v):return v[key] if key=="schedstat" else {key:v[key]}
        a,b,c=map(values,(start,end,diff))
        require(a.keys()==b.keys()==c.keys() and all(b[k]-a[k]==c[k]>=0 for k in a),"scheduling counter mismatch")

def check_profile(pr):
    order=[(s,i) for s,count in zip(STAGES,(12,64,12,12,8,12)) for i in range(count) for _ in range(4)]
    raw=pr["raw"]
    require([(x["stage"],x["event"]) for x in raw]==order[:len(raw)],"wrong sample order")
    require(all(x["monotonic_ns"]<y["monotonic_ns"] for x,y in zip(raw,raw[1:])),"sample clock")
    require(pr["status"]!="COMPLETE" or (len(raw)==len(order) and not pr["error"]),"incomplete trace")
    for x in raw:
        if x["elf_address"] is None:continue
        matches=[(start,off) for start,end,off,name in pr["mappings"]
                 if start<=x["ip"]<end and name==x["mapping"]]
        require(len(matches)==1,"missing executable map")
        start,off=matches[0]
        require(x["ip"]-start+off+pr["elf_load_delta"]==x["elf_address"],"incorrect ELF address")

def regression():
    empty=np.zeros((24,152,3),dtype=np.uint8);empty[5:15,24:32]=1
    typed=np.zeros_like(empty);typed[5:15,10:16]=1
    blink=empty.copy();blink[:,4]=1
    require(check_field(empty,typed,"cache",0)==check_field(typed,empty,"cache",1)>0,"field transition")
    for fn in (lambda:check_field(empty,blink,"cache",0),lambda:check_field(typed,empty,"cache",0),
               lambda:check_profile({"raw":[],"status":"COMPLETE","error":None}),
               lambda:check_sched({"sched_"+key:{"voluntary_ctxt_switches":v}
                                   for key,v in zip(("before","after","delta"),(2,5,2))})):
        try:fn()
        except ValueError:continue
        raise ValueError("invalid diagnostic evidence accepted")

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
        regression()
        print("percentile, field, counter and trace regression PASS");return
    r=json.loads((a.root/"report.json").read_text())
    require(r["schema"]==3,"diagnostic schema")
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
                check_sched(s)
                require(s["wall_window_ns"]>0,"bad stage window")
                if name in ("empty_hover","dense_empty_hover","occupied_hover"):
                    strict=n!="original"
                    require(s["strict_required"]==strict,"changed restoration scope")
                    diff=restore(d,s["restoration_files"],strict)
                    require(s["restoration"]["changed_pixels"]==diff and s["events"]==12,"hover integrity")
                    require(s["restoration_status"]==("EXACT" if diff==0 else "REFERENCE_DIFFERENCE_OBSERVED"),"restoration status")
                    prior=png(d,s["restoration_files"][0]);active=png(d,s["active_file"])
                    require(prior.shape==active.shape,"hover dimensions")
                    changed=int(np.any(prior!=active,axis=2).sum())
                    require(changed==s["changed_board"]["changed_pixels"] and (changed==0)==(name=="occupied_hover"),"active hover")
                    leave=s["leave"]
                    require(leave==json.loads((d/(name+"-leave.json")).read_text()),"leave journal")
                    initial=png(d,leave["initial_file"]);final=png(d,s["restoration_files"][1])
                    require(initial.shape==prior.shape and leave["restoration"]==s["restoration"],"leave record")
                    require(int(np.any(initial!=prior,axis=2).sum())==leave["at_120ms_delta"]["changed_pixels"],"initial diff")
                    if leave["reads"]==1:
                        require(np.array_equal(initial,final),"first changed frame skipped")
                    else:
                        require(leave["reads"]>1 and name!="occupied_hover" and np.array_equal(initial,active),
                                "polled after a changed frame")
                    if name!="occupied_hover":require(not np.array_equal(active,final),"hover never exited")
                    if strict:restores+=1
                    else:reference_restoration.append({"kind":kind,"block":e["block"],"stage":name,"changed_pixels":diff})
                if name=="populate_64":require(s["positions"]==r["fixture"][:64] and s["stone_count_after"]==64,"density fixture")
                if name=="dense_moves":require(s["positions"]==r["fixture"][64:] and s["stone_count_after"]==72,"density fixture")
                if name=="panel_edit":
                    require(s["events"]==len(s["edits"])==12 and s["board_changed_pixels"]==0,"panel integrity")
                    restore(d,s["board_files"])
                    require(json.loads((d/"panel-events.json").read_text())==s["edits"],"event journal")
                    for i,event in enumerate(s["edits"]):
                        key,expected=("1","typed") if i%2==0 else ("BackSpace","empty")
                        require((event["index"],event["key"],event["observed"])==(i,key,expected)
                                and event["polls"]>=1,"key sequence")
                        for side in ("before","after"):
                            require(event[side]["file"]=="panel-%02d-%s.png"%(i,side),"field filename")
                        count=check_field(png(d,event["before"]),png(d,event["after"]),n,i)
                        require(count==event["delta"]["changed_pixels"]>0,"field diff mismatch")
                values=s.get("latency_ms",[])
                if kind=="profile":require(not values,"intrusive latency leaked")
                else:
                    count={"empty_hover":12,"populate_64":64,"dense_empty_hover":12,"occupied_hover":0,"dense_moves":8,"panel_edit":0}[name]
                    require(len(values)==count,"untraced sample coverage")
                    if values:dense_summary[n].setdefault(name,[]).extend(values)
            if kind=="profile":
                pr=l["profile"];require(pr["status"] in ("COMPLETE","UNAVAILABLE_OR_PARTIAL"),"profile status")
                check_profile(pr)
                require(all(x["stage"] in STAGES and x["ip"]>0 for x in pr["raw"]),"invalid IP")
                profile_status.append({"name":n,"block":e["block"],"status":pr["status"],"samples":len(pr["raw"]),"error":pr["error"]})
    print(json.dumps({"scope":"DIAGNOSTIC_ONLY","first_move":summary,
        "dense_untraced":{n:{k:stats(x) for k,x in v.items()} for n,v in dense_summary.items()},
        "verified_captures":captures,"verified_required_restoration_pairs":restores,"reference_restoration":reference_restoration,"profile_status":profile_status,
        "performance_acceptance":"NOT_RUN","physical_uat":"NOT_RUN"},indent=2))
if __name__=="__main__":main()
