#!/usr/bin/env python3
"""Aggregate P006.3a replay diagnostics; do not treat replays as self-play."""
import argparse
import collections
import csv
import json
import math
import pathlib
import statistics

FROZEN = "445512883ae1f802afc6706aaaf061b095d5f08f"
CORPUS_SOURCE = "ee023f6ba0c4308a3afe222cff4df87a95a4a4a5"
CORPUS = "614414570e8ee84cc8c82828e1356e751ed75926"
ENGINE = "e8fe59a6cd95a7895a3755736978e58b6d3d0dfe"
BOARD = "0ae2d67fd24059df387801155d4df5136fa69e2d"
LOCK = "f63d2ccd5e15fe72a0353f2d6d9ad4a217efd3e8"


def need(ok, message):
    if not ok:
        raise ValueError(message)


def seq(text):
    return [int(x) for x in text.split(";")] if text else []


def probe(text):
    if text == "-":
        return None
    elapsed, nodes, stop, pos, plies = text.split(":")
    need(stop in ("proof", "unknown", "deadline", "node_cap", "cancel"), "bad stop")
    p = (int(elapsed), int(nodes), stop, None if pos == "-" else int(pos),
         None if plies == "-" else int(plies))
    need(p[0] >= 0 and p[1] >= 0, "negative probe counts")
    need((stop == "proof") == (p[3] is not None) == (p[4] is not None), "proof fields")
    if p[4] is not None:
        need(0 <= p[3] < 225 and p[4] in range(1, 25, 2), "proof limits")
    return p


def expected_cases():
    cases = []
    for shard in range(4):
        with pathlib.Path(f"docs/evidence/p0062-ee023f6/games-{shard}.csv").open() as f:
            next(f)
            for row in csv.DictReader(f):
                if row["result"] != "loss":
                    continue
                moves = seq(row["moves"])
                for i in range(int(row["opening_len"]), len(moves)):
                    if ("X" if i % 2 == 0 else "O") == row["candidate_side"]:
                        cases.append((int(row["pair"]), row["candidate_side"], i + 1, moves[i], set(moves[:i])))
    need(len(cases) == 244, "frozen corpus size")
    return cases


def timing(values):
    if not values:
        return None
    x = sorted(values)
    return {"count": len(x), "p50_ms": statistics.median(x)/1000,
            "p95_ms": x[math.ceil(.95*len(x))-1]/1000,
            "p99_ms": x[math.ceil(.99*len(x))-1]/1000,
            "max_ms": max(x)/1000, "total_ms": sum(x)/1000}


def main():
    a = argparse.ArgumentParser()
    a.add_argument("--root", type=pathlib.Path, required=True)
    a.add_argument("--sha", required=True)
    a.add_argument("--engine-blob", required=True)
    a.add_argument("--output", type=pathlib.Path, required=True)
    args = a.parse_args()
    expected = expected_cases()
    rows = {}
    stages = collections.defaultdict(list)
    stop_counts = collections.Counter()
    defense_counts = collections.Counter()
    kinds = collections.Counter()
    depth = collections.Counter()
    fixed = []
    details = []
    for shard in range(4):
        folder = args.root / f"p0064-replay-{shard}"
        for name, want in {"head": args.sha, "engine_blob": args.engine_blob,
                           "frozen_blob": ENGINE, "board_blob": BOARD, "lock_blob": LOCK}.items():
            need((folder / f"{name}.txt").read_text().strip() == want, f"bad {name} shard {shard}")
        for name in ("cpu", "toolchain"):
            need(bool((folder / f"{name}.txt").read_text().strip()), f"missing {name}")
        with (folder / "replay.csv").open() as f:
            meta = next(f).strip().split(",")
            need(meta[0] == "meta", "missing metadata")
            need(dict(v.split("=", 1) for v in meta[1:]) == {
                "head": args.sha, "corpus": CORPUS, "source": FROZEN, "corpus_source": CORPUS_SOURCE,
                "shard": str(shard), "budget_ms": "1700", "mode": "single",
                "fixed_depth": "4", "fixed_repeats": "3"}, "metadata mismatch")
            data = list(csv.DictReader(f))
        need(len(data) == 61, f"shard {shard} size")
        for r in data:
            i = int(r["case"])
            need(0 <= i < len(expected) and i % 4 == shard and i not in rows, "case identity")
            pair, side, ply, played, occupied = expected[i]
            need((int(r["pair"]), r["side"], int(r["ply"]), int(r["played"])) ==
                 (pair, side, ply, played), "historical identity")
            need(r["order"] == ("AB" if (i//4)%2 == 0 else "BA"), "AB order")
            for key in ("old_move", "new_move"):
                q = int(r[key])
                need(0 <= q < 225 and q not in occupied, "illegal replay move")
            for key in ("old", "new"):
                need(0 <= int(r[key+"_depth"]) <= 12, "depth limit")
                need(0 <= int(r[key+"_qnodes"]) <= int(r[key+"_nodes"]), "node counts")
                need(int(r[key+"_us"]) >= 0 and int(r[key+"_tactical"]) >= 0, "negative stats")
                if r[key+"_proof"] != "-":
                    need(int(r[key+"_proof"]) in range(1,25,2), "proof limit")
            before, after = seq(r["root_before"]), seq(r["root_after"])
            need(len(set(before)) == len(before) and len(set(after)) == len(after), "duplicate root")
            need(all(0 <= q < 225 and q not in occupied for q in before+after), "illegal root")
            vcf, vct = probe(r["vcf"]), probe(r["vct"])
            defense = []
            for item in r["defense"].split(";") if r["defense"] else []:
                q, p = item.split("@", 1)
                defense.append((int(q), probe(p)))
            need(all(p is not None for _,p in defense), "missing defense probe")
            need([q for q,_ in defense] == before[:len(defense)], "defense order")
            proofs = {q for q,p in defense if p[2] == "proof"}
            all_probes = [p for p in (vcf,vct) if p is not None]+[p for _,p in defense]
            need(sum(p[1] for p in all_probes) == int(r["new_tactical"]), "tactical node accounting")
            kind = r["new_kind"]
            need(kind in ("PVS","VCF","VCT","Win/block"), "unknown kind")
            if kind == "PVS":
                want = before if len(proofs)==len(before) else [q for q in before if q not in proofs]
                need(after == want and int(r["new_move"]) in after, "root pruning")
                need(int(r["new_depth"]) <= int(r["attempted_depth"]) <= 12, "attempted depth")
                defense_counts.update({"root_candidates":len(before), "probed":len(defense),
                    "unprobed":len(before)-len(defense), "proved_losing":len(proofs),
                    "removed":len(before)-len(after), "all_proven_retained":int(bool(before) and len(proofs)==len(before))})
                for _,p in defense: stop_counts["defense_"+p[2]]+=1
                for stage in ("setup_us","defense_us","pvs_us"):
                    stages["PVS_"+stage].append(int(r[stage]))
                details.append({"case":i,"pair":pair,"side":side,"ply":ply,"defense_us":int(r["defense_us"]),
                                "root_count":len(before),"probed":len(defense),"removed":len(before)-len(after)})
            else:
                need(not after and not defense, "unexpected defense/root stage")
                if kind == "Win/block":
                    need(not before and vcf is None and vct is None, "unexpected shortcut stage")
                else:
                    p = vcf if kind == "VCF" else vct
                    need(p is not None and p[3] == int(r["new_move"]) and str(p[4]) == r["new_proof"], "proof result")
            for label,p in (("vcf",vcf),("vct",vct)):
                if p is not None:
                    stop_counts[label+"_"+p[2]]+=1
                    stages[label].append(p[0])
                    if kind=="PVS": stages["PVS_"+label].append(p[0])
            n_short = sum(p[4] is not None and p[4]<=5 for p in all_probes)
            n_long = sum(p[4] is not None and p[4]>5 for p in all_probes)
            n_short += int(kind=="Win/block" and r["new_proof"]=="1")
            need(n_short == int(r["short_proofs_verified"]) and n_long == int(r["long_proofs_unverified"]), "proof count")
            kinds[kind]+=1
            depth[r["new_depth"]]+=1
            if r["fixed_old_ns"] != "-":
                need(all(r[k]!="-" for k in ("fixed_new_ns","fixed_score","fixed_move","fixed_nodes","fixed_qnodes")), "partial fixed result")
                need(int(r["fixed_old_ns"])>0 and int(r["fixed_new_ns"])>0, "fixed timing")
                need(0 <= int(r["fixed_qnodes"]) <= int(r["fixed_nodes"]), "fixed nodes")
                fixed.append((int(r["fixed_old_ns"]),int(r["fixed_new_ns"]),shard))
            else:
                need(all(r[k]=="-" for k in ("fixed_new_ns","fixed_score","fixed_move","fixed_nodes","fixed_qnodes")), "partial fixed skip")
            rows[i] = r
    need(set(rows)==set(range(244)), "incomplete corpus")
    need(len(fixed)==174, "fixed-work position coverage")
    ratios = [x[0]/x[1] for x in fixed]
    aggregate = sum(x[0] for x in fixed)/sum(x[1] for x in fixed)
    per_shard = {str(sh):sum(x[0] for x in fixed if x[2]==sh)/sum(x[1] for x in fixed if x[2]==sh) for sh in range(4)}
    # A predeclared screening rule, not a statistical proof or strength gate.
    perf = aggregate>=1.03 and statistics.median(ratios)>=1.0 and sum(x>1.0 for x in per_shard.values())>=3 and min(per_shard.values())>=1/1.05
    old = [int(r["old_us"]) for r in rows.values()]
    new = [int(r["new_us"]) for r in rows.values()]
    out = {"head":args.sha,"frozen":FROZEN,"corpus":CORPUS,"cases":len(rows),"historical_losses":20,
           "old_turn":timing(old),"new_turn":timing(new),
           "old_over_2000_ms":sum(t>2_000_000 for t in old),"new_over_2000_ms":sum(t>2_000_000 for t in new),
           "old_new_move_matches":sum(r["old_move"]==r["new_move"] for r in rows.values()),
           "historical_new_move_matches":sum(r["played"]==r["new_move"] for r in rows.values()),
           "new_kinds":dict(kinds),"new_depth_counts":dict(depth),
           "q_horizon_checks":sum(int(r["q_horizon_checked"]) for r in rows.values()),
           "short_proofs_verified":sum(int(r["short_proofs_verified"]) for r in rows.values()),
           "long_proofs_unverified":sum(int(r["long_proofs_unverified"]) for r in rows.values()),
           "old_nodes":sum(int(r["old_nodes"]) for r in rows.values()),"new_nodes":sum(int(r["new_nodes"]) for r in rows.values()),
           "old_qnodes":sum(int(r["old_qnodes"]) for r in rows.values()),"new_qnodes":sum(int(r["new_qnodes"]) for r in rows.values()),
           "new_tactical_nodes":sum(int(r["new_tactical"]) for r in rows.values()),
           "aspiration_retries":sum(int(r["aspiration_retries"]) for r in rows.values()),
           "defense_counts":dict(defense_counts),"probe_stops":dict(stop_counts),
           "stages":{k:timing(v) for k,v in stages.items()},
           "largest_defense_stages":sorted(details,key=lambda x:x["defense_us"],reverse=True)[:10],
           "fixed_depth":{"depth":4,"positions":len(fixed),"repeats":3,"comparisons":len(fixed)*3,"exact_matches":len(fixed)*3,
                          "old_ns":sum(x[0] for x in fixed),"new_ns":sum(x[1] for x in fixed),
                          "aggregate_old_over_new":aggregate,"median_case_ratio":statistics.median(ratios),"per_shard_ratio":per_shard},
           "performance_screen":"PASS" if perf else "NOT_MET",
           "limitations":"Frozen historical boards; both full-turn engines traced. Independently verified positive proofs only <=5 plies. Fixed-work bypasses turn scheduler; each timing sums three repeats, exact equality asserted on each. Timing screen is descriptive, not significance or strength. No physical UAT or promotion verdict."}
    args.output.parent.mkdir(parents=True,exist_ok=True)
    report=json.dumps(out,indent=2,sort_keys=True)
    args.output.write_text(report+"\n")
    print(report)
    need(out["new_over_2000_ms"]==0,"candidate wall-clock gate failed")


if __name__=="__main__":
    main()
