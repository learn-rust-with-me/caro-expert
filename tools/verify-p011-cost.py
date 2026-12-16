#!/usr/bin/env python3
"""Offline ZIP-only reviewer for P011.2c.1. No imports from the observer or app."""
import argparse
import base64
from collections import Counter, defaultdict
import hashlib
from io import BytesIO
import itertools
import json
import math
from pathlib import Path
import struct
import zipfile

import numpy as np
from PIL import Image

MODE = ("Engine", "TwoPlayers")
VERSIONS = ("panel", "refined")
STAGES = ("timing", "roi3", "roi1", "native")
CELLS = [[int(c) for c in pair] for pair in
         "77 66 88 68 86 57 75 97 79 55 99 59 95 47 74".split()]
CELLS += [[10,7],[7,10],[4,4],[10,10],[4,10],[10,4],[3,7],[7,3],[11,7],[7,11],
          [3,3],[11,11],[3,11],[11,3],[7,8],[2,6],[12,8]]
LOCK = "0546ad58300f46e7097843a1b3a897c748b0c93a135f03cfc19ddb38b85e68e0"
PINS = {
    "panel": (16959304657, "49712661547", "0c869d6982e7b1ee9b00be672d70053e330dc202",
              "a4d170975b7286925c2bb8230f290f9abb2d777335e5fe0964369218cdd3e45e",
              "fdb098067025d86ec0e93250409b2573fae9ff9d286ae44dbd21d2777fac651d"),
    "refined": (16962785064, "49715047883", "93ee5de03e0a180f9cb7cc96d506bfb7c8111895",
                "3b658cc340b9704135ab9123c7c5746fdc55dd0d7e2389b439b849c976f0a9f8",
                "7bf2dbc97d6ac583b442cc86365a02023b1021ceb114324a9ce1886cbc911c8b")
}


def check(ok, message):
    if not ok:
        raise ValueError(message)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def archive(path, expected):
    check(digest(path.read_bytes()) == expected, f"SHA-256 {path.name}")
    z = zipfile.ZipFile(path)
    paths = z.namelist()
    check(len(set(paths)) == len(paths) and z.testzip() is None, "duplicate or CRC")
    return z


def elf(data):
    check(data[:7] == b"\x7fELF\x02\x01\x01" and struct.unpack_from("<HH", data, 16) == (3, 62), "ELF")
    offset = struct.unpack_from("<Q", data, 32)[0]
    width, count = struct.unpack_from("<HH", data, 54)
    check(width == 56 and offset+width*count <= len(data), "program headers")
    loads = 0
    for i in range(count):
        kind, flags, start, _, _, size, mem, _ = struct.unpack_from("<IIQQQQQQ", data, offset+i*width)
        if kind == 1:
            loads += int(bool(flags & 1))
            check(size <= mem and start+size <= len(data), "load segment")
    check(loads > 0, "executable segment")
    return digest(data)


def quantile(xs, q):
    return sorted(xs)[math.ceil(len(xs)*q)-1]


def stats(xs):
    return [len(xs), quantile(xs, .5), quantile(xs, .95), max(xs)]


def originals(folder, identities):
    result = {}
    for name, (identifier, run, head, sha, binary) in PINS.items():
        ident = identities[name]
        review = json.loads(Path("docs/evidence/p011-"+head[:7]+"/acceptance.json").read_bytes())
        with archive(folder/(name+".zip"), sha) as z:
            report = json.loads(z.read("report.json"))
            check((report["head"], report["run"], report["attempt"]) == (head, run, "1"), name)
            check(ident["entries"] == len(z.namelist()) and ident["artifact"] == identifier and
                  ident["src"] == review["git_tree"]["src"] and ident["archive"] == sha and
                  (ident["head"], ident["run"]) == (head, run), "source pin")
            check(ident["binary"] == elf(z.read("candidate-linux-x64")) == binary, "candidate")
            check(z.read("head.txt").decode().strip() == head and
                  z.read("rustc.txt").decode() == ident["rustc"] and
                  z.read("lock-sha256.txt").decode().split()[0] == ident["lock"] == LOCK, "build metadata")
            images = {p:digest(z.read(p)) for p in z.namelist() if p.endswith(".png")}
            check(images == review["png_sha256"], "frozen PNG index")
            for p in images:
                with Image.open(BytesIO(z.read(p))) as im:
                    im.load()
                    check(im.format == "PNG" and im.mode == "RGB", p)
            proof = Counter()
            def rgb(path):
                with Image.open(BytesIO(z.read(path))) as im:
                    return np.array(im)
            for file in images:
                if file.endswith("hover-before.png"):
                    check(np.array_equal(rgb(file), rgb(file.replace("hover-before","hover-after"))), "hover restoration")
                    proof["hover"] += 1
                if file.startswith("refinement/") and file.endswith("-initial.png"):
                    before = rgb(file)
                    grid = next(r["grid"] for r in json.loads(z.read("refinement/frames.json"))["observations"]
                                if r["size"][0] == before.shape[1])
                    x,y,span = map(int,grid)
                    area = np.s_[y+1:y+span-1,x+1:x+span-1]
                    check(np.array_equal(before[area],rgb(file.replace("-initial","-restored"))[area]), "responsive restore")
                    proof["responsive"] += 1
            check(proof["hover"] == (16 if name == "panel" else 20) and
                  proof["responsive"] == (0 if name == "panel" else 3), "hover pair count")
            groups = {}
            for group, loc in (("original","report.json"), ("solid","ablation/ablation.json"),
                               ("raster","overdraw-ablation/ablation.json"), ("overdraw","cache-ablation/ablation.json"),
                               ("cache","isolated-ablation/ablation.json"), ("panel","panel-ablation/ablation.json")):
                if group == "panel" and name == "panel":
                    continue
                data = json.loads(z.read(loc))
                expected = review["groups"][group]["raw_ms"]
                arms = {}
                coords = []
                for variant, raw in expected.items():
                    lanes = [lane for lane in data["lanes"] if lane.get("label", lane.get("variant")) == variant]
                    points = [pt for lane in lanes for pt in lane["raw"]]
                    coords.append([(pt["row"], pt["col"]) for pt in points])
                    xs = [pt["click_to_x11_visible_ms"] for pt in points]
                    check(xs == raw and len(xs) == (30 if group == "original" else 10), "raw "+group)
                    arms[variant] = stats(xs)
                check(coords[0] == coords[1], "coordinates")
                groups[group] = arms
            b = groups["original"]["baseline"][2]
            c = groups["original"]["candidate"][2]
            check(c <= 50 and c <= max(1.25*b, b+5), "historical gate")
            result[name] = dict(images=len(images), strict=proof, groups=groups, limit=max(1.25*b, b+5))
    return result


def schedule(phase):
    native = phase == "native"
    variants = ([n+"-"+k for n in VERSIONS for k in ("control","probe")] if native else VERSIONS)
    treatments = list(itertools.product(variants, MODE))
    order = [0,1,7,2,6,3,5,4] if native else [0,1,3,2]
    stride = 2 if native else 8
    return [[i, *treatments[(i+j)%len(order)], CELLS[i*stride:(i+1)*stride]]
            for i in range(len(order)) for j in order]


def region(grid, cell):
    x, y, side = grid
    row, col = cell
    r = max(3, round(side/15*.31))
    return [round(x+(col+.5)*(side/15))-r, round(y+(row+.5)*(side/15))-r, 2*r+1, 2*r+1]


def stones(frame, grid):
    found = []
    for row, col in itertools.product(range(15), repeat=2):
        x,y,w,h = region(grid, (row,col))
        patch = frame[y:y+h,x:x+w]
        r = max(2, round(w*.14))
        for name, rgb in (("X",(65,233,255)), ("O",(255,126,236))):
            mask = (patch == rgb).all(axis=2)
            mask[h//2-r:h//2+r+1,w//2-r:w//2+r+1] = False
            if mask.sum() >= 5:
                found.append([name,row,col])
    return sorted(found)


def empty(frame, grid):
    x,y,span = grid
    mask = (frame[:,:960] == (14,27,49)).all(axis=2)
    for axis, start in enumerate([x,y]):
        counts = mask.sum(axis=axis)
        hits = np.flatnonzero(2*counts >= counts.max())
        runs = np.split(hits, np.flatnonzero(np.diff(hits)>1)+1)
        check(len(runs) == 15 and hits[0]-1 == start and abs(hits[-1]-hits[0]+3-span)<=2, "grid")
    check(not stones(frame, grid), "empty board")
    w = int(span)-2
    board = frame[y+1:y+1+w,x+1:x+1+w]
    r,g,b = board.astype(np.int16).transpose(2,0,1)
    check(not np.any((g-r>65) & (b-r>60)), "cyan overpaint")
    return board


def counters(row):
    def values(data):
        return [data["schedstat"][k] for k in ("runtime_ns","runqueue_wait_ns","timeslices")] + [
            data[k] for k in ("voluntary_ctxt_switches","nonvoluntary_ctxt_switches")]
    x,y,d = (values(row[k]) for k in ("before","after","delta"))
    check(all(b-a == delta >= 0 for a,b,delta in zip(x,y,d)), "scheduling")
    return d


def timeline(row, phase):
    start, sync, end = [row[k] for k in ("input_ns","sync_ns","detected_ns")]
    check(row["hover_ns"]+35_000_000 <= start <= sync <= end and end > start, "input clock")
    measured = row["index"] >= 0
    check(("latency_ms" in row) == (phase == "timing" and measured), "timing separation")
    if "latency_ms" in row:
        check(row["latency_ms"] == (end-start)/1e6, "timing")
    data = [end-start, sync-start, *counters(row)]
    check(("reads" in row) == (phase in ("roi1","roi3") and measured), "ROI separation")
    if "reads" in row:
        reads = row["reads"]
        check(len(reads) == row["poll_count"] > 0 and row["first_hit"] == reads[-1] and
              row["last_miss"] == (reads[-2] if len(reads)>1 else None), "bracket")
        last = sync
        relative = []
        for i,(a,b,t,d,hit) in enumerate(reads):
            check(last <= a <= b <= t <= end and d == b-a and hit is (i == len(reads)-1), "poll")
            if i:
                check(a-last >= int(phase[-1])*1_000_000, "inter-poll delay")
            relative.append([a-start,b-start,t-start])
            last = t
        data.append(relative)
    return data


def union(rects):
    xs = sorted({edge for x,y,w,h in rects for edge in [x,x+w]})
    area = 0
    for left,right in zip(xs,xs[1:]):
        bottom = -math.inf
        for a,b in sorted((y,y+h) for x,y,w,h in rects if x < right and x+w > left):
            area += max(0,b-max(a,bottom))*(right-left)
            bottom = max(bottom,b)
    return round(area, 4)


def native(log):
    events = defaultdict(list)
    passes = []
    for line in log.splitlines():
        if line.startswith(b"P11 "):
            _, kind, ns, *bounds = line.split()
            val = list(map(float,bounds))
            check(int(ns) >= 0 and all(math.isfinite(x) for x in val), "native record")
            k = kind.decode()
            events[k].append([int(ns), val])
            if k == "damage":
                passes.append(Counter())
            elif k == "draw":
                continue
            elif passes:
                if k in ("adjust_clip", "quad", "texts", "stroke", "fill"):
                    passes[-1][k] += int(ns)
                if k == "adjust_clip":
                    passes[-1]["clips"] += 1
                if k == "quad" and val[0] >= 850 and val[2] >= 300 and val[3] >= 600:
                    passes[-1]["panel"] += int(ns)
    required = {"draw","damage","adjust_clip","quad","texts","piece_clear","piece_lookup",
                "snapshot_sync","geometry","mark_encode","stroke","fill"}
    check(required <= set(events), "incomplete probe "+str(required-set(events)))
    rects = [r for _,r in events["damage"]]
    check(all(w>0 and h>0 for x,y,w,h in rects), "damage area")
    panel = [(ns,r) for ns,r in events["quad"] if r[0]>=850 and r[2]>=300 and r[3]>=600]
    right = [(ns,r) for ns,r in events["texts"] if r[0]>=850]
    strokes = [(ns,r) for ns,r in events["stroke"] if 20 <= r[2] <= 33 and 20 <= r[3] <= 33]
    check(panel and right, "missing pane or text group")
    metrics = {kind:sum(ns for ns,_ in items) for kind,items in events.items()}
    metrics.update(panel=sum(ns for ns,_ in panel), right_text=sum(ns for ns,_ in right),
                   x_size_strokes=sum(ns for ns,_ in strokes))
    counts = {kind:len(items) for kind,items in events.items()}
    counts.update(panel=len(panel), right_text=len(right), x_size_strokes=len(strokes),
                  right_damage=sum(x>=850 for x,y,w,h in rects),
                  rebuilds=sum(int(r[0]) for _,r in events["piece_lookup"]))
    check(len(passes) == len(rects), 'per-rectangle trace')
    return dict(ns=metrics, calls=counts, rects=rects, area_sum=round(sum(w*h for x,y,w,h in rects),4),
                union=union(rects), passes=passes, stroke_bounds=[r for _,r in events["stroke"]])


def source_checks(z, identity):
    output = {}
    builds = {}
    for n in VERSIONS:
        ident = identity[n]
        data = z.read(ident["head"]+".tree").decode()
        check(ident["src"] in data and "f63d2ccd5e15fe72a0353f2d6d9ad4a217efd3e8" in data and
              "cd0ef076810998195c2aade6ad77c8f2f268ae0f" in data, "source/Cargo tree")
        sources = {Path(p).name:sha for sha,p in (line.split() for line in z.read(n+"-clean.txt").decode().splitlines())}
        inst = json.loads(z.read(n+"-source/instrumentation.json"))
        check(inst["ui_board.rs"][0] == sources["ui_board.rs"], "board pin")
        check(inst["lib.rs"][0] == "7e92fe50c473b57a433cb82fd9a866b0a5be11c2b79844c82fe26d816011a486" and
              inst["engine.rs"][0] == "e127c9156b39ce8f355f81aeae2dba3417b60623ce48ceabd50367b3c3456f13", "crate")
        for file, (old, new) in inst.items():
            check(digest(z.read(n+"-source/"+file)) == new != old, "instrumented source")
        output[n] = dict(clean=sources, changes=inst)
        for kind in ("control", "probe"):
            name = n+"-"+kind
            builds[name] = elf(z.read(name))
    check(len(set(builds.values())) == 4, "identical native builds")
    check({k:v for v,k in (line.split() for line in z.read("builds.txt").decode().splitlines())} == builds,
          "build list")
    check(all(output["panel"]["clean"][k] == output["refined"]["clean"][k] for k in
              ["lib.rs","board.rs","engine.rs","provider.rs"]), "frozen logic")
    for f in ("lib.rs", "engine.rs"):
        check(output["panel"]["changes"][f] == output["refined"]["changes"][f], "different probe")
    return output, builds


def check_export(phase, results):
    expected = Counter()
    for _, name, mode, cells in schedule(phase):
        if phase != "native" or name.endswith("-probe"):
            expected[name+"-"+mode] += len(cells)
    check({key:len(rows) for key,rows in results.items()} == expected, "export keys or coverage")
    json.dumps(results, allow_nan=False)


def replay(z, head, run, attempt, builds):
    checks = Counter()
    seen = set()
    pids = set()
    pixels = {}
    results = {}
    last_end = 0
    common = None
    for phase in STAGES:
        results[phase] = defaultdict(list)
        plan = schedule(phase)
        check(json.loads(z.read(phase+"-plan.json")) == plan, "schedule "+phase)
        report = json.loads(z.read(phase+"/report.json"))
        check((report["head"],report["run"],report["attempt"],report["phase"]) ==
              (head,run,attempt,phase) and report["status"] == "OBSERVED" and
              report["scope"] == "DIAGNOSTIC_ONLY", "run binding")
        check(len(report["lanes"]) == len(plan), "lane count")
        for (block, name, mode, cells), ref in zip(plan, report["lanes"]):
            label = name+"-"+mode
            path = f"{block}/{label}"
            d = f"{phase}/{path}/"
            print("replay", d, flush=True)
            raw = z.read(d+"lane.json")
            log = z.read(d+"stderr.txt")
            check(ref == dict(path=path,sha256=digest(raw),stderr=digest(log)), "manifest")
            lane = json.loads(raw)
            check(lane["pid"] not in pids and lane["status"] == "COMPLETE", "process")
            pids.add(lane["pid"])
            check([lane[k] for k in ("name","mode","block")] == [name,mode,block], "lane")
            check(lane["sha256"] == builds[name], "lane binary")
            probe = name.endswith("-probe")
            check(probe == (b"P11 " in log), "instrumentation isolation")
            grid = lane["grid"]
            if common is None:
                common = grid
            check(grid == common, "grid changed")

            def png(entry, file, shape=(840,1200,3)):
                key = d+file+".png"
                data = z.read(key)
                check(key not in seen and entry == dict(file=file+".png",sha256=digest(data)), "PNG identity")
                seen.add(key)
                with Image.open(BytesIO(data)) as im:
                    check(im.format == "PNG" and im.mode == "RGB", file)
                    arr = np.array(im)
                check(arr.shape == shape, "PNG dimensions")
                return arr

            initial = png(lane["initial"], "initial")
            board = empty(initial,grid)
            checks["empty_centers"] += 225
            check(len(lane["rows"]) == len(cells), "incomplete block")
            for i,(cell,row) in enumerate(zip([[7,7]]+cells, [lane["warmup"]]+lane["rows"]), -1):
                check(row["position"] == cell and row["index"] == i and row["box"] == region(grid,cell), "ROI")
                check(row["hover_ns"] > last_end, "event order")
                last_end = row["detected_ns"]
                data = timeline(row,phase)
                before_reset = json.loads(z.read(d+f"input-{i}.json"))
                check(before_reset == {k:v for k,v in row.items() if k not in ("reply","reset")}, "input record")
                frame = png(row["frame"], f"first-{i}")
                check(stones(frame,grid) == [["X",*cell]], "first-X target")
                if mode == "Engine":
                    opponent_roi = np.s_[290:311,875:1022]
                    pink = (frame[118:219,874:1160] == (255,126,236)).all(axis=2)
                    ink = np.flatnonzero(pink.any(axis=1))+118
                    check(len(ink) >= 10 and ink[-1]<175 and np.array_equal(initial[opponent_roi],frame[opponent_roi]),
                          "heading or opponent label shifted")
                    checks["stable_engine_headings"] += 1
                if name.startswith("refined"):
                    x,y,w,h = region(grid,cell)
                    cx,cy = x+w//2,y+h//2
                    radius = round(grid[2]/30)
                    amber = (frame[cy-radius:cy+radius,cx-radius:cx+radius] == (255,202,104)).all(axis=2)
                    for corner in (amber,amber[::-1],amber[:,::-1],amber[::-1,::-1]):
                        check(corner[:radius//2,:radius//2].sum() >= 3, "missing latest corner")
                    checks["amber_first_x"] += 1
                check(np.array_equal(png(row["reset"], f"reset-{i}",board.shape), board), "nonzero reset")
                checks["exact_resets"] += 1
                checks["counter_windows"] += 1
                if i == -1:
                    reply = stones(png(row["reply"],"mode-proof"),grid)
                    check(len(reply)==2 and reply[0][0]=="O" and reply[1] == ["X",7,7], "reply")
                    if mode == "TwoPlayers":
                        check(reply[0] == ["O",0,0], "manual O")
                    checks["mode_proofs"] += 1
                if phase == "native":
                    version, variant = name.split("-")
                    pixels[version,mode,block,i,variant] = digest(frame.tobytes())
                start, stop = row["log_offsets"]
                check(0 <= start <= stop <= len(log), "stderr slice")
                if i < 0:
                    continue
                checks[phase] += 1
                if phase != "native":
                    if phase != "timing":
                        checks[phase+"_reads"] += len(row["reads"])
                    results[phase][label].append(data)
                elif probe:
                    results[phase][label].append(native(log[start:stop]))
        check_export(phase, results[phase])
    for key, rgb in pixels.items():
        if key[-1] == "probe":
            check(pixels[(*key[:-1],"control")] == rgb, "control/probe pixels "+str(key))
            checks["matching_warmups" if key[-2] == -1 else "matching_measured"] += 1
    checks.update(processes=len(pids), png=len(seen))
    check({p for p in z.namelist() if p.endswith(".png")} == seen, "untracked PNG")
    check(all(checks[k] == 128 for k in STAGES) and checks["matching_measured"] == 64 and
          len(pids)==112 and checks["exact_resets"]==624 and len(seen)==1472, "incomplete experiment")
    return dict(checks=checks, grid=common, raw=results)


def regression():
    check(stats(list(range(1,33))) == [32,16,31,32], "nearest rank")
    check(union([[0,0,3,2],[1,1,4,3]]) == 16, "overlap")
    for phase in STAGES:
        check(sum(len(row[3]) for row in schedule(phase)) == 128, "coverage")
        groups = defaultdict(list)
        for _, name, mode, cells in schedule(phase):
            if phase != "native" or name.endswith("-probe"):
                groups[name+"-"+mode].extend(cells)
        check_export(phase, groups)
        key = next(k for k in groups if k.endswith("-Engine"))
        groups[(290,311,875,1022)] = groups.pop(key)
        try:
            check_export(phase, groups)
        except ValueError:
            continue
        raise ValueError("accepted a crop tuple as a treatment key")
    counters0 = dict(schedstat=dict(runtime_ns=0,runqueue_wait_ns=0,timeslices=0),
                     voluntary_ctxt_switches=0,nonvoluntary_ctxt_switches=0)
    miss = [35000001,35000002,35000003,1,False]
    hit = [38000003,38000004,38000005,1,True]
    row = dict(index=0,input_ns=35000000,hover_ns=0,sync_ns=35000001,detected_ns=38000006,
               reads=[miss,hit],last_miss=miss,first_hit=hit,poll_count=2,
               before=counters0,after=counters0,delta=counters0)
    timeline(row, "roi3")
    for edit in (dict(poll_count=1),dict(last_miss=None),dict(latency_ms=1),dict(reads=[hit,miss]),
                 dict(detected_ns=38000004),dict(sync_ns=35000002),dict(first_hit=miss)):
        try:
            timeline(row|edit, "roi3")
        except ValueError:
            continue
        raise ValueError("accepted invalid observation")
    print("Nearest rank, overlap, coverage, four invalid group keys and seven negative timeline checks passed")


def emit(name, data):
    # Allow offline review clients with access to logs only to reproduce the
    # statistics and inspect two non-sensitive original game screenshots.
    print("RECORD", name, len(data), digest(data))
    encoded = base64.b64encode(data).decode()
    for offset in range(0,len(encoded),4096):
        print("PART", name, offset, encoded[offset:offset+4096])


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--zip", type=Path)
    ap.add_argument("--sha")
    ap.add_argument("--head")
    ap.add_argument("--run")
    ap.add_argument("--attempt", default="1")
    ap.add_argument("--originals", type=Path)
    ap.add_argument("--emit", action="store_true")
    args = ap.parse_args()
    regression()
    if not args.zip:
        return
    with archive(args.zip,args.sha) as z:
        check(z.read("head.txt").decode().strip()==args.head, "head")
        identity = json.loads(z.read("identity.json"))
        old = originals(args.originals,identity)
        print("Rechecked both originals", old, flush=True)
        files, builds = source_checks(z,identity)
        for name in VERSIONS:
            builds[name] = PINS[name][-1]
        data = replay(z,args.head,args.run,args.attempt,builds)
        data.update(head=args.head, run=args.run, attempt=args.attempt, sha256=args.sha, entries=len(z.namelist()),
                    sources=files, builds=builds, frozen=identity, historical=old, schedstats=z.read("schedstats.txt").decode().strip(),
                    rustc=z.read("rustc.txt").decode(), cpu=z.read("cpu.txt").decode(), kernel=z.read("kernel.txt").decode())
        print("Independent replay", data["checks"])
        buf = json.dumps(data, allow_nan=False, separators=(",",":")).encode()
        Path("replay.json").write_bytes(buf)
        if args.emit:
            emit("replay.json",buf)
            for name in VERSIONS:
                emit(name+".png", z.read("timing/0/"+name+"-Engine/first-0.png"))


if __name__ == "__main__":
    main()
