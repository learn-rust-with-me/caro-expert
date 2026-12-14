#!/usr/bin/env python3
"""P006.7 independent paired hot-path A/B verifier; no strength inference."""
import argparse, csv, hashlib, json, pathlib, runpy, statistics, collections
V=runpy.run_path(str(pathlib.Path(__file__).with_name("verify-p0066.py")))
need=V["need"]; corpus=V["corpus"]; holes=V["holes"]; mandatory=V["mandatory"]; danger=V["after_danger"]
BASE="ac6feb398c1d3580d5f0801d4ef320e15ba10caf"
CORPUS="403b06b904246d12cc046985e1b823a7b363964d"
FIELDS="case,opponent,pair,side,ply,played,order,old_move,new_move,old_us,new_us,old_kind,new_kind,old_depth,new_depth,old_proof,new_proof,old_nodes,new_nodes,old_qnodes,new_qnodes,old_tactical,new_tactical,old_danger,new_danger,escape_count,old_fixed,new_fixed,x_code,x_old_ns,x_new_ns,o_code,o_old_ns,o_new_ns".split(",")
def classify(b,s):
    h=holes(b,s)
    return 225 if not h else next(iter(h)) if len(h)==1 else 226
def timing(v):
    x=sorted(v)
    need(bool(x),"empty timing")
    return dict(samples=len(x),p50_ms=statistics.median(x)/1000,p95_ms=x[(95*len(x)+99)//100-1]/1000,max_ms=x[-1]/1000,over_2000_ms=sum(y>2000000 for y in x))
def fixed(s):
    if not s:return []
    a=[tuple(map(int,v.split(":"))) for v in s.split(";")]
    need(len(a)==3 and all(len(v)==5 and 0<=v[1]<225 and 0<=v[3]<=v[2] and v[4]>0 for v in a),"fixed tuple")
    return a
def main():
    p=argparse.ArgumentParser();p.add_argument("--root",type=pathlib.Path,required=True);p.add_argument("--sha",required=True)
    p.add_argument("--run",required=True);p.add_argument("--attempt",required=True);p.add_argument("--output",type=pathlib.Path,required=True)
    a=p.parse_args();cases=corpus();rows=[];shards=[];ratios=[];fixed_count=0;fixed_comparisons=0
    old_us=[];new_us=[];oldbad=[];newbad=[];oldnodes=newnodes=oldq=newq=0;same=0
    micros={k:[0,0,0] for k in ("none","one","multiple")}
    dirs={f"p0067-ab-{s}-a{a.attempt}" for s in range(8)}
    need({x.name for x in a.root.iterdir()}==dirs,"shard inventory")
    for sh in range(8):
        f=a.root/f"p0067-ab-{sh}-a{a.attempt}"
        files={"ab.csv","head.txt","run.txt","cpu.txt","toolchain.txt"}
        need({x.name for x in f.iterdir()}==files|{"manifest.sha256"},"artifact membership")
        seen=set()
        for line in (f/"manifest.sha256").read_text().splitlines():
            h,n=line.split();need(n in files and n not in seen,"manifest entry");seen.add(n)
            need(hashlib.sha256((f/n).read_bytes()).hexdigest()==h,"file hash")
        need(seen==files and (f/"head.txt").read_text().strip()==a.sha and (f/"run.txt").read_text().strip()==f"{a.run}:{a.attempt}","run/manifest")
        need((f/"cpu.txt").read_text().strip() and (f/"toolchain.txt").read_text().strip(),"host metadata")
        with (f/"ab.csv").open() as z:
            m=z.readline().strip().split(",")
            need(m[0]=="meta" and dict(x.split("=",1) for x in m[1:])==dict(head=a.sha,corpus=CORPUS,baseline=BASE,shard=str(sh),budget_ms="1700",mode="single",fixed_depth="4",fixed_repeats="3",micro_repeats="2048"),"meta")
            reader=csv.DictReader(z);need(reader.fieldnames==FIELDS,"schema");data=list(reader)
        ids=list(range(sh,len(cases),8));need(len(ids)==len(data),"shard count")
        fa=fb=0;eligible=0
        for i,r in zip(ids,data):
            opp,pair,color,ply,played,_,_,_,b,s=cases[i]
            need(int(r["case"])==i and (r["opponent"],int(r["pair"]),r["side"],int(r["ply"]),int(r["played"]))==(opp,pair,color,ply,played),"case provenance")
            need(r["order"]==("AB" if i//8%2==0 else "BA"),"paired order")
            x,y=int(r["old_move"]),int(r["new_move"]);mandatory(b,s,x);mandatory(b,s,y)
            xd,yd=danger(b,s,x),danger(b,s,y);need((int(r["old_danger"]),int(r["new_danger"]))==(xd,yd),"bounded danger")
            if xd or yd:
                esc=sum(not danger(b,s,q) for q in range(225) if not b[q]);need(int(r["escape_count"])==esc,"bounded escape count")
                if xd and esc:oldbad.append(i)
                if yd and esc:newbad.append(i)
            else:need(r["escape_count"]=="-","escape NA")
            for pre,q in (("old",x),("new",y)):
                n,qn,t,d=(int(r[f"{pre}_{k}"]) for k in ("nodes","qnodes","tactical","depth"))
                need(n>=0 and 0<=qn<=n and t>=0 and 0<=d<=12,"node/depth accounting")
                k=r[f"{pre}_kind"];pr=r[f"{pre}_proof"]
                need(k in ("Win/block","VCF","VCT","PVS"),"kind")
                if pr!="-":
                    need(0<int(pr)<=24 and int(pr)%2==1 and d==0,"proof bound")
                    if pr=="1":need(q in holes(b,s),"false immediate proof")
            ou,nu=int(r["old_us"]),int(r["new_us"]);need(min(ou,nu)>=0,"wall time")
            old_us.append(ou);new_us.append(nu);same+=x==y
            oldnodes+=int(r["old_nodes"]);newnodes+=int(r["new_nodes"]);oldq+=int(r["old_qnodes"]);newq+=int(r["new_qnodes"])
            old,new=fixed(r["old_fixed"]),fixed(r["new_fixed"])
            if not holes(b,s) and not holes(b,3-s):
                need(len(old)==len(new)==3 and all(v[:4]==w[:4] for v,w in zip(old,new)) and len({v[:4] for v in old})==1,"fixed-work equivalence")
                mandatory(b,s,old[0][1]);oa=sum(v[4] for v in old);nb=sum(v[4] for v in new)
                fa+=oa;fb+=nb;ratios.append(oa/nb);eligible+=1;fixed_count+=1;fixed_comparisons+=3
            else:need(not old and not new,"fixed work eligibility")
            for c,side in (("x",1),("o",2)):
                code=classify(b,side);need(int(r[f"{c}_code"])==code,"micro classifier")
                oa,nb=int(r[f"{c}_old_ns"]),int(r[f"{c}_new_ns"]);need(min(oa,nb)>0,"micro timing")
                group="none" if code==225 else "multiple" if code==226 else "one"
                micros[group][0]+=1;micros[group][1]+=oa;micros[group][2]+=nb
            rows.append(i)
        need(eligible>0 and fb>0,"fixed-work samples per shard")
        shards.append(dict(shard=sh,cases=len(ids),fixed_cases=eligible,old_ns=fa,new_ns=fb,speedup=fa/fb))
    need(sorted(rows)==list(range(1353)) and fixed_comparisons==fixed_count*3,"full case coverage")
    aggregate=sum(s["old_ns"] for s in shards)/sum(s["new_ns"] for s in shards);median=statistics.median(ratios)
    performance=aggregate>=1.03 and median>=1.0 and sum(s["speedup"]>1 for s in shards)>=6 and all(s["new_ns"]<=s["old_ns"]*1.05 for s in shards)
    ot,nt=timing(old_us),timing(new_us)
    execution=not ot["over_2000_ms"] and not nt["over_2000_ms"] and not newbad
    result=dict(head=a.sha,corpus=CORPUS,baseline=BASE,cases=len(rows),full_turn_calls=2*len(rows),fixed_cases=fixed_count,
        fixed_comparisons=fixed_comparisons,aggregate_speedup=aggregate,median_case_speedup=median,shards=shards,
        micro={k:dict(queries=v[0]*2048,positions=v[0],old_ns=v[1],new_ns=v[2],speedup=v[1]/v[2] if v[2] else None) for k,v in micros.items()},
        old_timing=ot,new_timing=nt,old_nodes=oldnodes,new_nodes=newnodes,old_qnodes=oldq,new_qnodes=newq,
        old_avoidable_bounded_cases=oldbad,new_avoidable_bounded_cases=newbad,same_move=same,
        execution_gate="PASS" if execution else "FAIL",performance_gate="PASS" if performance else "NOT_ESTABLISHED",
        strength="NOT_RETESTED",promotion="NOT_ACCEPTED")
    a.output.parent.mkdir(parents=True,exist_ok=True);t=json.dumps(result,indent=2,sort_keys=True)+"\n";a.output.write_text(t);print(t)
if __name__=="__main__":main()
