#!/usr/bin/env python3
"""P006.6 independent corpus/trace and bounded-win review. No tournament resampling."""
import argparse, collections, csv, hashlib, json, pathlib, statistics
from functools import lru_cache
from itertools import product

HEAD_SOURCE="ac6feb398c1d3580d5f0801d4ef320e15ba10caf"
CORPUS="403b06b904246d12cc046985e1b823a7b363964d"
ROOT=pathlib.Path("docs/evidence/p0065-403b06b")
N=15
AREA=225
DIRS=((0,1),(1,0),(1,1),(1,-1))
WINDOWS=tuple(tuple((y+i*dy)*N+x+i*dx for i in range(5))
 for y,x in product(range(N),repeat=2) for dy,dx in DIRS
 if 0<=y+4*dy<N and 0<=x+4*dx<N)
BY_CELL=tuple(tuple(w for w in WINDOWS if q in w) for q in range(AREA))

def need(ok,msg):
    if not ok: raise ValueError(msg)

def nums(s): return tuple(map(int,s.split(";"))) if s else ()
def winner(b,q,s):
    return any(all(b[p]==s for p in w) for w in BY_CELL[q])
def play(b,q,s):
    need(0<=q<AREA and b[q]==0,"illegal move")
    b[q]=s
    return winner(b,q,s)
def wins_at(b,q,s):
    return any(all(p==q or b[p]==s for p in w) for w in BY_CELL[q])
@lru_cache(maxsize=4096)
def holes(b,s):
    return frozenset(q for q in range(AREA) if not b[q] and wins_at(b,q,s))
@lru_cache(maxsize=4096)
def win3(b,s):
    if holes(b,s): return True
    enemy=holes(b,3-s)
    if len(enemy)>=2: return False
    forks={}
    for w in WINDOWS:
        values=[b[q] for q in w]
        if values.count(s)!=3 or values.count(0)!=2: continue
        a,z=(q for q in w if not b[q])
        for q,h in ((a,z),(z,a)):
            if enemy and q not in enemy: continue
            forks.setdefault(q,set()).add(h)
            if len(forks[q])>=2: return True
    return False
def played_win3(b,s,q):
    p=list(b); won=play(p,q,s);t=tuple(p)
    return won or (not holes(t,3-s) and len(holes(t,s))>=2)
def after_danger(b,s,q):
    p=list(b); won=play(p,q,s)
    return not won and 0 in p and win3(tuple(p),3-s)
def mandatory(b,s,q):
    need(0<=q<AREA and b[q]==0,"illegal replay")
    own,opp=holes(b,s),holes(b,3-s)
    need(not own or q in own,"missed immediate win")
    need(own or len(opp)!=1 or q in opp,"missed unique block")
def corpus():
    result=[];games=set();losses=0
    for opp in ("p000","p0063"):
        for sh in range(8):
            with (ROOT/f"games-{opp}-{sh}.csv").open() as f:
                f.readline(); rows=list(csv.DictReader(f))
            need(len(rows)==10,"archive shard count")
            for r in rows:
                pair=int(r["pair"]);color=r["candidate_side"];key=(opp,pair,color)
                need(key not in games,"duplicate game");games.add(key)
                moves=nums(r["moves"]);n=int(r["opening_len"]);b=[0]*AREA;terminal=None
                us=nums(r["wall_us"]);depth=nums(r["depth"]);kind=r["kind"].split(";")
                for i,q in enumerate(moves):
                    need(terminal is None,"post-terminal historical move")
                    s=1+i%2
                    if r["result"]=="loss" and i>=n and color==("X" if s==1 else "O"):
                        j=i-n;result.append((opp,pair,color,i+1,q,us[j],depth[j],kind[j],tuple(b),s))
                    if play(b,q,s):terminal="X" if s==1 else "O"
                    elif i==224:terminal="draw"
                actual="draw" if terminal=="draw" else "win" if terminal==color else "loss" if terminal else "cap"
                need(actual==r["result"] and actual!="cap","historical result")
                losses+=actual=="loss"
    need(len(games)==160 and losses==72 and len(result)==1353,"corpus coverage")
    return result
def probe(s):
    if s=="-":return None
    us,n,stop,q,plies=s.split(":");us=int(us);n=int(n)
    need(us>=0 and n>=0,"invalid probe metrics")
    if stop=="proof":
        need(q!="-" and plies!="-" and 1<=int(plies)<=24 and int(plies)%2==1,"bad proof fields")
    else:need(q==plies=="-","claim without proof")
    return us,n,stop,q,plies
def verify(args):
    cases=corpus();rows={};stage=collections.Counter();coverage=collections.Counter()
    artifact_dirs={f"p0066-replay-{i}-a{args.attempt}" for i in range(8)}
    need({p.name for p in args.root.iterdir()}==artifact_dirs,"missing or mixed shards")
    for sh in range(8):
        f=args.root/f"p0066-replay-{sh}-a{args.attempt}"
        names={"replay.csv","head.txt","run.txt","toolchain.txt","cpu.txt"}
        need({p.name for p in f.iterdir()}==names|{"manifest.sha256"},"artifact membership")
        seen=set()
        for line in (f/"manifest.sha256").read_text().splitlines():
            h,n=line.split();need(n in names and n not in seen,"manifest entry");seen.add(n)
            need(hashlib.sha256((f/n).read_bytes()).hexdigest()==h,"manifest mismatch")
        need(seen==names,"manifest completeness")
        need((f/"head.txt").read_text().strip()==args.sha and (f/"run.txt").read_text().strip()==f"{args.run}:{args.attempt}","mixed head/attempt")
        with (f/"replay.csv").open() as inp:
            meta=inp.readline().strip().split(",")
            need(meta[0]=="meta" and dict(x.split("=",1) for x in meta[1:])==
                dict(head=args.sha,corpus=CORPUS,source=HEAD_SOURCE,shard=str(sh),budget_ms="1700",mode="single",repeats="2"),"meta mismatch")
            data=list(csv.DictReader(inp))
        expected=[(i,t) for i in range(sh,len(cases),8) for t in range(2)]
        need(len(data)==len(expected),"shard length")
        for r,(i,t) in zip(data,expected):
            need((int(r["case"]),int(r["trial"]))==(i,t) and (i,t) not in rows,"duplicate/order")
            opp,pair,color,ply,played,recorded_us,recorded_depth,recorded_kind,b,s=cases[i]
            need((r["opponent"],int(r["pair"]),r["side"],int(r["ply"]),int(r["played"]),int(r["recorded_us"]),int(r["recorded_depth"]),r["recorded_kind"])==
                (opp,pair,color,ply,played,recorded_us,recorded_depth,recorded_kind),"historical mismatch")
            q=int(r["move"]);mandatory(b,s,played);mandatory(b,s,q)
            own,recordwin,replaywin=win3(b,s),played_win3(b,s,played),played_win3(b,s,q)
            oldbad,newbad=after_danger(b,s,played),after_danger(b,s,q)
            for k,v in (("own_win3",own),("recorded_win3",recordwin),("replay_win3",replaywin),("recorded_danger",oldbad),("replay_danger",newbad)):
                need(int(r[k])==int(v),f"bounded oracle mismatch case {i} {k}")
            if oldbad or newbad:
                count=sum(not after_danger(b,s,z) for z in range(AREA) if not b[z])
                need(int(r["escape_count"])==count,"escape count mismatch")
            else:
                need(r["escape_count"]=="-","unexpected escape count");count=0
            wall=int(r["wall_us"]);nodes=int(r["nodes"]);qn=int(r["qnodes"])
            need(wall>=0 and 0<=qn<=nodes and 0<=int(r["depth"])<=int(r["attempted_depth"])<=12,"search accounting")
            vcf=probe(r["vcf"]);vct=probe(r["vct"])
            root=nums(r["root_before"]);after=nums(r["root_after"])
            defense=[]
            for d in filter(None,r["defense"].split(";")):
                p,info=d.split("@",1);defense.append((int(p),probe(info)))
            need(len(set(root))==len(root) and all(b[z]==0 for z in root),"root set")
            need(tuple(p for p,_ in defense)==root[:len(defense)],"root probe coverage/order")
            proven={p for p,v in defense if v[2]=="proof"}
            expected_after=root if len(proven)==len(root) else tuple(p for p in root if p not in proven)
            if r["kind"]=="PVS":
                need(after==expected_after and q in after,"pruning/selection")
            else:need(not after and not defense,"shortcut root state")
            need(int(r["tactical_nodes"])==sum(v[1] for v in (vcf,vct) if v)+sum(v[1] for _,v in defense),"tactical nodes")
            short=sum(v[2]=="proof" and int(v[4])<=5 for v in (vcf,vct) if v)+sum(v[2]=="proof" and int(v[4])<=5 for _,v in defense)
            long=sum(v[2]=="proof" and int(v[4])>5 for v in (vcf,vct) if v)+sum(v[2]=="proof" and int(v[4])>5 for _,v in defense)
            short+=r["kind"]=="Win/block" and r["proof"]=="1"
            need(int(r["short_proofs_verified"])==short and int(r["long_proofs_unverified"])==long,"proof accounting")
            for key,val in (("setup_us",int(r["setup_us"])),("vcf_us",vcf[0] if vcf else 0),("vct_us",vct[0] if vct else 0),("defense_us",int(r["defense_us"])),("pvs_us",int(r["pvs_us"]))):need(val>=0,"negative stage");stage[key]+=val
            stage["wall_us"]+=wall;coverage["root_candidates"]+=len(root);coverage["root_probed"]+=len(defense)
            coverage["proven"]+=len(proven);coverage["removed"]+=len(root)-len(after) if r["kind"]=="PVS" else 0
            coverage["short_verified"]+=short;coverage["long_unverified"]+=long
            coverage["q_horizon_checked"]+=int(r["q_horizon_checked"])
            rows[i,t]=dict(move=q,wall_us=wall,nodes=nodes,qnodes=qn,depth=int(r["depth"]),oldbad=oldbad,newbad=newbad,
                escapes=count,own=own,recordwin=recordwin,replaywin=replaywin)
    need(len(rows)==2706,"replay coverage")
    groups={}
    for opp in ("p000","p0063"):
        indices=[i for i,c in enumerate(cases) if c[0]==opp]
        hist=[];repeat=[];one=[];miss=[];same=0
        for i in indices:
            a,z=rows[i,0],rows[i,1]
            if a["oldbad"] and a["escapes"]>0:hist.append(i)
            if a["newbad"] and z["newbad"] and a["escapes"]>0 and z["escapes"]>0:repeat.append(i)
            elif (a["newbad"] and a["escapes"]>0) or (z["newbad"] and z["escapes"]>0):one.append(i)
            if a["own"] and not a["recordwin"]:miss.append(i)
            same+=a["move"]==z["move"]
        timings=[rows[i,t]["wall_us"] for i in indices for t in range(2)]
        groups[opp]=dict(cases=len(indices),historical_avoidable_bounded_losses=hist,repeated_replay_avoidable_bounded_losses=repeat,
            one_trial_avoidable_bounded_losses=one,historical_missed_short_opportunities=miss,same_move_in_both_trials=same,
            p50_ms=statistics.median(timings)/1000,max_ms=max(timings)/1000,over_2000_ms=sum(v>2_000_000 for v in timings))
    return dict(head=args.sha,corpus=CORPUS,source=HEAD_SOURCE,cases=len(cases),trials=len(rows),stage_us=dict(stage),root_and_proof_counts=dict(coverage),
        matchups=groups,latency_gate="PASS" if not any(g["over_2000_ms"] for g in groups.values()) else "FAIL",
        strength="NOT_RETESTED",promotion="NOT_ACCEPTED")
def main():
    p=argparse.ArgumentParser();p.add_argument("--check-corpus",action="store_true");p.add_argument("--root",type=pathlib.Path)
    p.add_argument("--sha");p.add_argument("--run");p.add_argument("--attempt");p.add_argument("--output",type=pathlib.Path)
    a=p.parse_args()
    if a.check_corpus:
        c=corpus()
        # Independent bounded fork/escape reference on a small synthetic fixture.
        b=[0]*AREA
        for q in (111,112,113):b[q]=2
        need(after_danger(tuple(b),1,0) and not after_danger(tuple(b),1,110),"oracle regression")
        print(f"{len(c)} loss decisions, bounded oracle regression PASS");return
    need(all((a.root,a.sha,a.run,a.attempt,a.output)),"missing args")
    result=verify(a);a.output.parent.mkdir(parents=True,exist_ok=True)
    text=json.dumps(result,indent=2,sort_keys=True)+"\n";a.output.write_text(text);print(text)
    need(result["latency_gate"]=="PASS","latency gate")
if __name__=="__main__":main()
