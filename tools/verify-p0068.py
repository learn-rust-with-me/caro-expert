#!/usr/bin/env python3
"""Independent raw-evidence audit. Reject incomplete/mixed attempts; no target from calibration alone."""
import argparse
import bisect
import collections
import csv
import hashlib
import json
import pathlib
import re
import runpy
import statistics
import subprocess
import tempfile
import sys
from functools import lru_cache

# Reuse only frozen independent board/window oracle, not Rust driver decisions.
V = runpy.run_path(str(pathlib.Path(__file__).with_name("verify-p0066.py")))
P = runpy.run_path(str(pathlib.Path(__file__).with_name("check-p0066-proofs.py")))
need, corpus, holes, mandatory, danger = (V[k] for k in ("need", "corpus", "holes", "mandatory", "after_danger"))
proves = P["proves"]
ARCHIVE = "a531119b5b1faad1a797295b1f4422afbdbbe19b"
BLOBS = ("967bf9a7f231c89d5d68b41b716141516c5b1a7a", "129de79608a3f9d8d12016c2d6698bef3cec221d",
         "2bb192b4f9d33c237cb313b694753327d807a7a4", "b2f0fd8243ee00f051cdc7599e87147ac39c6492",
         "bfd3aa46502fb29b4bc31fa33238048beb704458", "cb55379e3524684098127c10a5ba05f726f093b9",
         "cf5e0fb62de7c1768445a334d21b3c9f5a38322c", "6aa34bdce21361472d31a1937f7cdd42d88802f3")
PINS = {"src/engine.rs": "9232adb759e11f45cf7f14b9d8b30aeae04d7b05", "src/board.rs": "0ae2d67fd24059df387801155d4df5136fa69e2d",
        "Cargo.lock": "f63d2ccd5e15fe72a0353f2d6d9ad4a217efd3e8", "Cargo.toml": "cd0ef076810998195c2aade6ad77c8f2f268ae0f"}
FIELDS = "comparison arm case rep mode score move nodes qnodes wall_ns cpu_ns mono_start_ns mono_end_ns kind depth proof tactical danger escape".split()
def sha(p):
    h = hashlib.sha256()
    with p.open("rb") as f:
        for block in iter(lambda: f.read(1024*1024), b""):
            h.update(block)
    return h.hexdigest()

def verify_manifest(root):
    found = {}
    for line in (root/"manifest.sha256").read_text().splitlines():
        digest, name = line.split("  ", 1)
        p = pathlib.PurePosixPath(name)
        need(not p.is_absolute() and ".." not in p.parts and name not in found and p.as_posix()==name, "unsafe manifest path")
        f = root/name
        need(f.is_file() and not f.is_symlink() and sha(f)==digest, "manifest mismatch "+name)
        found[name] = digest
    actual = {p.relative_to(root).as_posix() for p in root.rglob("*") if p.is_file() and p.name != "manifest.sha256"}
    need(set(found)==actual, "manifest completeness")
    need((root/"execution-status.txt").read_text().strip()=="COMPLETE_RAW_ONLY", "incomplete execution")
    binaries=set()
    for line in (root/"binaries.sha256").read_text().splitlines():
        digest, name = line.split("  ")
        need(name in ("native.bin","symbol.bin") and name not in binaries and found.get(name)==digest, "binary hash")
        binaries.add(name)
    need(binaries=={"native.bin","symbol.bin"}, "missing binary")
    return found

@lru_cache(maxsize=4096)
def escapes(board, side):
    return sum(not danger(board, side, q) for q in range(225) if not board[q])

@lru_cache(maxsize=32768)
def tactical(board, side, q, proof):
    mandatory(board, side, q)
    bad = danger(board, side, q)
    count = escapes(board, side) if bad else None
    if proof != "-":
        bound = int(proof)
        need(0 < bound <= 24 and bound % 2 == 1, "invalid proof length")
        if bound <= 5:
            need(proves(board, side, q, bound), "false bounded proof")
    return bad, count

def archive(root, sh, cases):
    data = (root/"archive.csv").read_bytes()
    blob = hashlib.sha1(("blob %d\0" % len(data)).encode()+data).hexdigest()
    need(blob==BLOBS[sh], "wrong P006.7 archive")
    lines = data.decode().splitlines()
    need("head=bfe556cc54385dece4c6b2fcf27286b420c4c1ca" in lines[0] and "fixed_repeats=3" in lines[0], "archive provenance")
    old = {}
    rows = list(csv.DictReader(lines[1:]))
    ids = list(range(sh, 1353, 8))
    need([int(r["case"]) for r in rows]==ids, "archive case coverage")
    for i,r in zip(ids,rows):
        opp,pair,color,ply,played,_,_,_,board,side = cases[i]
        need((r["opponent"],int(r["pair"]),r["side"],int(r["ply"]),int(r["played"]))==(opp,pair,color,ply,played), "historical identity")
        eligible = not holes(board,side) and not holes(board,3-side)
        if eligible:
            values=[tuple(map(int,x.split(":"))) for x in r["old_fixed"].split(";")]
            need(len(values)==3 and all(len(x)==5 for x in values) and len({x[:4] for x in values})==1, "archive tuple")
            old[i]=values[0][:4]
        else:
            need(not r["old_fixed"], "archive eligibility")
    return old

def rows(root, name, mode, ids, old, cases):
    expected = []
    for i in ids:
        if mode=="fixed" and i not in old:
            continue
        for rep in range(3 if mode=="fixed" else 1):
            order="AB" if (i//8+rep)%2==0 else "BA"
            expected.extend((i,rep,arm) for arm in order)
    with (root/f"{name}-{mode}.csv").open() as f:
        reader=csv.DictReader(f)
        need(reader.fieldnames==FIELDS, "schema")
        data=list(reader)
    need(len(data)==len(expected), "coverage")
    result={}
    last_end={}
    for r,key in zip(data,expected):
        i,rep,arm=key
        need((int(r["case"]),int(r["rep"]),r["arm"])==key and r["mode"]==mode and r["comparison"]==name, "pair/order")
        board,side=cases[i][-2:]
        wall,cpu,start,end=(int(r[k]) for k in ("wall_ns","cpu_ns","mono_start_ns","mono_end_ns"))
        need(wall>0 and cpu>0 and end>start>=last_end.get(arm,0) and end-start>=wall, "invalid clocks")
        last_end[arm]=end
        move,n,qn=(int(r[k]) for k in ("move","nodes","qnodes"))
        need(0<=qn<=n, "node accounting")
        mandatory(board,side,move)
        if mode=="fixed":
            need((int(r["score"]),move,n,qn)==old[i], f"archived fixed tuple mismatch {i}/{rep}/{arm}")
            need(all(r[k]=="-" for k in ("kind","depth","proof","tactical","danger","escape")), "fixed fields")
        else:
            need(r["score"]=="-" and r["kind"] in ("Win/block","VCF","VCT","PVS") and 0<=int(r["depth"])<=12 and int(r["tactical"])>=0,"full fields")
            if r["proof"]!="-":
                need(int(r["depth"])==0 and r["kind"]!="PVS", "proof kind")
            bad,count=tactical(board,side,move,r["proof"])
            need(r["danger"]==str(int(bad)) and r["escape"]==("-" if count is None else str(count)), "independent bounded oracle")
            need(not bad or count==0, f"avoidable bounded loss {i}/{arm}")
            need(wall<=2_000_000_000, f"latency >2s {i}/{arm}")
        result[key]=r
    return result

# perf script --ns -F time,period,event,ip,sym,dso. Any unsupported format
# fails closed; each on-window sample is assigned exactly one leaf bucket.
HEADER=re.compile(r"^\s*(\d+)\.(\d{9}):\s+(\d+)\s+cpu-clock(?::[A-Za-z]+)?:\s*$")
FRAME=re.compile(r"^\s*[0-9a-fA-F]+\s+(.+?)\s+\(([^()]*)\)(?:\s+\(inlined\))?\s*$")
INLINE=re.compile(r"^\s*[0-9a-fA-F]+\s+(.+?)\s+\(inlined\)\s*$")
BUCKETS=("play_undo","rescore_line","threat_lookup","q_candidates","ordered_root","ordering_sort",
         "winning_holes","tt","evaluation","deadline_cancel","allocator","other_unresolved")
def leaf_bucket(symbol):
    # Do not attribute an unresolved leaf to a hot ancestor.
    if re.search(r"Position.*::(?:play|undo)(?:::|[<(+]|$)|board.*Board.*::(?:put|remove)(?:::|[<(+]|$)",symbol): return "play_undo"
    if re.search(r"::(?:rescore|line_score|line_tactics|side_tactics|pack_line|count_line_tactics)(?:::|[<(+]|$)",symbol): return "rescore_line"
    if re.search(r"::(?:threats|pattern|patterns)(?:::|[<(+]|$)",symbol): return "threat_lookup"
    if "::q_candidates" in symbol: return "q_candidates"
    if re.search(r"::(?:ordered|rank|candidates)(?:::|[<(+]|$)",symbol): return "ordered_root"
    if re.search(r"::(?:order|remember|sort|sort_unstable|select_nth_unstable)(?:::|[<(+]|$)|sort::",symbol): return "ordering_sort"
    if re.search(r"::(?:winning_moves|has_win|can_make_four|would_win)(?:::|[<(+]|$)",symbol): return "winning_holes"
    if re.search(r"::(?:tt_index|pack_score|unpack_score|take_table|return_table|reset_bound_depths)(?:::|[<(+]|$)",symbol): return "tt"
    if re.search(r"::eval(?:::|[<(+]|$)",symbol): return "evaluation"
    if re.search(r"::stopped|clock_gettime|Instant::now|atomic_load",symbol): return "deadline_cancel"
    if re.search(r"(?:^|::|__)(?:malloc|calloc|realloc|free|alloc|dealloc)(?:\b|_)|alloc::alloc",symbol): return "allocator"
    return "other_unresolved"

def context(frames):
    if any("Search" in x and "::quiescence" in x for x in frames): return "qsearch"
    if any("Search" in x and ("::negamax" in x or "::root_iteration" in x) for x in frames): return "pvs"
    if any("ProofSearch" in x for x in frames): return "tactical_combined"
    if any("Position" in x and "::new" in x or "::forced" in x or "::geometry" in x for x in frames): return "setup"
    if any("::search_turn" in x or "::fixed_depth" in x for x in frames): return "setup_or_stage_unresolved"
    return "context_unresolved"

def stack_records(path):
    current=None
    frames=[]
    with path.open(errors="strict") as stream:
        yield from parse_lines(stream)

def parse_lines(stream):
    current=None
    frames=[]
    for raw in stream:
        raw=raw.rstrip("\n")
        if not raw.strip(): continue
        need("PERF_RECORD_LOST" not in raw and "LOST_SAMPLES" not in raw,"perf lost samples")
        m=HEADER.fullmatch(raw)
        if m:
            if current is not None: yield (*current,frames)
            current=(int(m[1])*10**9+int(m[2]),int(m[3]))
            frames=[]
        else:
            need(current is not None, "unexpected perf header")
            f=FRAME.fullmatch(raw) or INLINE.fullmatch(raw)
            # Unsupported frame syntax remains unresolved, not silently dropped.
            frames.append(f[1] if f else "[unresolved]")
    if current is not None: yield (*current,frames)

def recheck_perf(root, name, mode):
    # Independently replay raw perf.data on the recording host; do not trust
    # only a producer's text dump. Unsupported versions fail closed.
    tag=f"{name}-{mode}"
    raw=root/f"{tag}-B.perf.data"
    evlist=subprocess.check_output(["perf","evlist","-i",str(raw),"-v"],text=True)
    frequency=int(name.removeprefix("sample"))
    need("cpu-clock" in evlist and re.search(r"\bfreq:\s*1\b",evlist) and
         re.search(r"\bsample_(?:freq|period):\s*"+str(frequency)+r"\b",evlist),"perf event/frequency metadata")
    with tempfile.TemporaryFile() as f:
        subprocess.run(["perf","script","-i",str(raw),"--ns","--inline","--show-lost-events",
                        "-F","time,period,event,ip,sym,dso"],stdout=f,check=True)
        f.seek(0)
        need(hashlib.file_digest(f,"sha256").hexdigest()==sha(root/f"{tag}.stacks.txt"),"raw perf re-symbolization mismatch")

def attribute(root, name, mode, data):
    b=sorted((int(r["mono_start_ns"]),int(r["mono_end_ns"])) for k,r in data.items() if k[2]=="B")
    starts=[x[0] for x in b]
    need(all(b[i-1][1]<=b[i][0] for i in range(1,len(b))), "overlapping windows")
    counts=collections.Counter()
    weights=collections.Counter()
    outside=0
    outside_weight=0
    last=-1
    for stamp,period,frames in stack_records(root/f"{name}-{mode}.stacks.txt"):
        need(period>0 and stamp>=last,"invalid sample time/period")
        last=stamp
        idx=bisect.bisect_right(starts,stamp)-1
        if idx<0 or stamp>=b[idx][1]:
            outside+=1
            outside_weight+=period
            continue
        key=(context(frames),leaf_bucket(frames[0]) if frames else "other_unresolved")
        counts[key]+=1
        weights[key]+=period
    need(sum(counts.values())>0, "no on-window perf samples")
    return dict(counts={"/".join(k):v for k,v in counts.items()},weights={"/".join(k):v for k,v in weights.items()},
                outside_count=outside,outside_weight=outside_weight)

def overhead(pairs):
    # Registered median is per-position ratio of three-repeat totals, not a median of shards.
    per=collections.defaultdict(lambda:[0,0,0,0])
    for key,r in pairs.items():
        i,_,arm=key
        j="AB".index(arm)
        per[i][j]+=int(r["wall_ns"])
        per[i][j+2]+=int(r["cpu_ns"])
    return dict(a_wall=sum(v[0] for v in per.values()),b_wall=sum(v[1] for v in per.values()),
                a_cpu=sum(v[2] for v in per.values()),b_cpu=sum(v[3] for v in per.values()),
                case_wall_ratios=[v[1]/v[0] for v in per.values()],case_cpu_ratios=[v[3]/v[2] for v in per.values()])

def combine(values):
    a=sum(v["a_wall"] for v in values); b=sum(v["b_wall"] for v in values)
    wall=b/a
    med=statistics.median(x for v in values for x in v["case_wall_ratios"])
    shard=[v["b_wall"]/v["a_wall"] for v in values]
    return dict(aggregate_wall_ratio=wall,median_case_wall_ratio=med,shard_wall_ratios=shard,
                aggregate_cpu_ratio=sum(v["b_cpu"] for v in values)/sum(v["a_cpu"] for v in values),
                median_case_cpu_ratio=statistics.median(x for v in values for x in v["case_cpu_ratios"]),
                gate="PASS" if wall<=1.05 and med<=1.05 and max(shard)<=1.10 else "FAIL")

def attribution_summary(shards):
    counts=collections.Counter()
    weights=collections.Counter()
    for a in shards:
        counts.update(a["counts"]); weights.update(a["weights"])
    total=sum(counts.values())
    def resolved(k):
        phase,bucket=k.split("/")
        return phase in ("pvs","qsearch","tactical_combined","setup") and bucket!="other_unresolved"
    usable=sum(v for k,v in counts.items() if resolved(k))
    attributable_weight=sum(v for k,v in weights.items() if resolved(k))
    share=usable/total
    weight_share=attributable_weight/sum(weights.values())
    per_shard_usable=[sum(v for k,v in a["counts"].items() if resolved(k)) for a in shards]
    per_shard=[dict(shard=i,samples=sum(a["counts"].values()),usable=per_shard_usable[i],
                    exclusive_counts=a["counts"],exclusive_period_weights=a["weights"],
                    exclusive_weight_fractions={k:v/sum(a["weights"].values()) for k,v in a["weights"].items()})
               for i,a in enumerate(shards)]
    return dict(samples=total,usable_samples=usable,usable_per_shard=per_shard_usable,
                attributable_count_fraction=share,attributable_weight_fraction=weight_share,
                exclusive_counts=dict(counts),exclusive_period_weights=dict(weights),per_shard=per_shard,
                outside_counts=[a["outside_count"] for a in shards],
                outside_weights=[a["outside_weight"] for a in shards],
                gate="PASS" if min(per_shard_usable)>=1000 and usable>=10000 and min(share,weight_share)>=.85 else "NOT_ESTABLISHED")

def candidates(primary,sensitivity,shards_primary,shards_sensitivity):
    def bucket_weights(a):
        return collections.Counter({b:sum(a["weights"].get(c+"/"+b,0) for c in ("pvs","qsearch"))
                                    for b in BUCKETS if b!="other_unresolved"})
    def qualified(s):
        w=bucket_weights(s)
        den=sum(w.values())
        return w,den
    a={"weights":primary["exclusive_period_weights"]};z={"weights":sensitivity["exclusive_period_weights"]}
    aw,ad=qualified(a);zw,zd=qualified(z)
    result=[]
    if not ad or not zd: return result
    def top(shards,b):
        # Ties at the boundary do not silently grant top-three membership.
        return sum(1 for s in shards if bucket_weights(s)[b]>0 and
                   sum(v>=bucket_weights(s)[b] for v in bucket_weights(s).values())<=3)
    for b in aw:
        sa,sz=aw[b]/ad,zw[b]/zd
        ta,tz=top(shards_primary,b),top(shards_sensitivity,b)
        all_a=aw[b]/sum(a["weights"].values());all_z=zw[b]/sum(z["weights"].values())
        # Explicit conservative scenario, not demonstrated speedup: 25% bucket cost reduction.
        potential=1/(1-.25*min(all_a,all_z))
        if min(sa,sz)>=.10 and min(ta,tz)>=6 and potential>=1.03:
            result.append(dict(bucket=b,primary_pvs_share=sa,sensitivity_pvs_share=sz,
                               primary_all_share=all_a,sensitivity_all_share=all_z,
                               primary_top3_shards=ta,sensitivity_top3_shards=tz,
                               assumed_bucket_cost_reduction=.25,conservative_scenario_speedup=potential))
    return result

def verify(a):
    cases=corpus()
    need(len(cases)==1353,"corpus")
    comparisons=["flags"]+(["sample499","sample199"] if a.profile else [])
    timing={n:[] for n in comparisons}
    turns={n:[] for n in comparisons}
    attr={(n,m):[] for n in comparisons[1:] for m in ("fixed","full")}
    fixed=full=0
    probes=[]
    need({x.name for x in a.root.iterdir()}=={f"p0068-{s}-a{a.attempt}" for s in range(8)}, "shard inventory")
    for sh in range(8):
        root=a.root/f"p0068-{sh}-a{a.attempt}"
        manifest=verify_manifest(root)
        m=json.loads((root/"meta.json").read_text())
        need((m["head"],m["run"],m["attempt"],m["shard"],m["worker"],m["budget_ms"],m["fixed_depth"],m["fixed_repeats"],m["profile_requested"])==
             (a.head,a.run,a.attempt,sh,1,1700,4,3,a.profile),"run/attempt/parameters")
        need(m["pins"]==PINS and m["archive"]==ARCHIVE and m["base"]=="a722e481a9ebca5658d616e54b5a68cf6a8db4da" and m["corpus"]=="403b06b904246d12cc046985e1b823a7b363964d", "pins")
        need(m["worker_cpu"] in m["affinity"] and m["flags"]==["--edition=2024","-C","opt-level=3","-C","lto=thin","-C","codegen-units=1"] and m["symbol_flags"]==["-C","debuginfo=2","-C","force-frame-pointers=yes"],"build flags")
        for name in ("cpu.txt","kernel.txt","toolchain.txt","os.txt","perf-version.txt","perf-probe.txt"):
            need((root/name).read_text().strip(), "missing host metadata "+name)
        status=(root/"perf-status.txt").read_text().strip()
        need(status in ("BLOCKED","AVAILABLE_PROBE_ONLY") and (not a.profile or status=="AVAILABLE_PROBE_ONLY"),"perf probe")
        probes.append(status)
        old=archive(root,sh,cases);fixed+=len(old);ids=list(range(sh,1353,8));full+=len(ids)
        for name in comparisons:
            f=rows(root,name,"fixed",ids,old,cases)
            t=rows(root,name,"full",ids,old,cases)
            timing[name].append(overhead(f))
            turns[name].extend(t.values())
            if name!="flags":
                for mode,r in (("fixed",f),("full",t)):
                    need((root/f"{name}-{mode}-B.perf.data").stat().st_size>0,"raw perf.data")
                    recheck_perf(root,name,mode)
                    attr[name,mode].append(attribute(root,name,mode,r))
    need(fixed==1022 and full==1353,"complete corpus")
    overheads={k:combine(v) for k,v in timing.items()}
    summaries={n+"/"+m:attribution_summary(v) for (n,m),v in attr.items()}
    def latency(data,arm):
        selected=[r for r in data if r["arm"]==arm]
        wall=sorted(int(r["wall_ns"])/1e6 for r in selected)
        cpu=sorted(int(r["cpu_ns"])/1e6 for r in selected)
        return dict(calls=len(wall),wall_p50_ms=statistics.median(wall),wall_p95_ms=wall[(95*len(wall)+99)//100-1],
                    wall_max_ms=wall[-1],cpu_p50_ms=statistics.median(cpu),over_2000_ms=sum(x>2000 for x in wall),
                    short_verified=sum(r["proof"]!="-" and int(r["proof"])<=5 for r in selected),
                    long_unverified=sum(r["proof"]!="-" and int(r["proof"])>5 for r in selected))
    full_latency={name:{arm:latency(data,arm) for arm in "AB"} for name,data in turns.items()}
    flag_pass=overheads["flags"]["gate"]=="PASS"
    calibrated=a.profile and all(v["gate"]=="PASS" for v in overheads.values())
    attributed=calibrated and all(v["gate"]=="PASS" for v in summaries.values())
    targets=candidates(summaries["sample499/full"],summaries["sample199/full"],attr["sample499","full"],attr["sample199","full"]) if attributed else []
    return dict(head=a.head,run=a.run,attempt=a.attempt,shards=8,positions=full,fixed_positions=fixed,
                fixed_pairs_per_comparison=3*fixed,full_calls_per_comparison=2*full,
                exact_tuple_and_tactical_gate="PASS",flag_calibration="PASS" if flag_pass else "FAIL",
                full_calibration="PASS" if calibrated else ("FAIL" if a.profile or not flag_pass else "PENDING_SAMPLER"),
                perf_probes=probes,overheads=overheads,full_latency=full_latency,attribution=summaries,
                attribution_gate="PASS" if attributed else ("NOT_ESTABLISHED" if a.profile else "PENDING_OPERATOR"),
                targets=targets,remediation="REVIEW_ONLY" if targets else "NO_SUPPORTED_PATCH",
                strength="NOT_RETESTED",promotion="PROHIBITED")

def main():
    p=argparse.ArgumentParser()
    p.add_argument("--root",type=pathlib.Path,required=True)
    p.add_argument("--head",required=True);p.add_argument("--run",required=True);p.add_argument("--attempt",type=int,required=True)
    p.add_argument("--profile",action="store_true")
    p.add_argument("--output",type=pathlib.Path,required=True)
    a=p.parse_args()
    try:
        result=verify(a)
    except Exception as e:
        result=dict(head=a.head,run=a.run,attempt=a.attempt,execution="FAIL",reason=repr(e),promotion="PROHIBITED")
        a.output.write_text(json.dumps(result,indent=2)+"\n")
        raise
    a.output.write_text(json.dumps(result,indent=2,sort_keys=True)+"\n")
    print(json.dumps(result,indent=2,sort_keys=True))
    need(result["flag_calibration"]=="PASS","flag overhead gate")
    if a.profile:
        need(result["full_calibration"]=="PASS" and result["attribution_gate"]=="PASS","sampling/attribution gates")

if __name__=="__main__":
    main()
