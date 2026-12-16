#!/usr/bin/env python3
"""P011.2b. First X at 1200x840. Never combine this experiment with acceptance."""
import argparse
from collections import Counter
import importlib.util
import itertools
import json
import math
import os
from pathlib import Path
import subprocess
import time

import numpy as np
from PIL import Image
from Xlib import X, display
from Xlib.ext import xtest


def load(file):
    spec = importlib.util.spec_from_file_location("p011", Path(__file__).with_name(file))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


a = load("p011-runtime-attribution.py")
v = a.v
require = a.require
SIZE = (1200, 840)
MODES = ("Engine", "TwoPlayers")
FROZEN = tuple(itertools.product(a.NAMES, MODES))
BUILDS = tuple(itertools.product(("control", "probe"), MODES))
WARMUP = (7, 7)


def schedule(treatments):
    # Williams design. Every treatment appears once in every slot and
    # every ordered pair occurs once as adjacent treatments.
    n = len(treatments)
    require(n % 2 == 0, "even treatment count required")
    seq = [0] + [k for i in range(1, n//2) for k in (i, n-i)] + [n//2]
    return [[treatments[(k+b) % n] for k in seq] for b in range(n)]


def balanced(blocks, conditions):
    require(len(blocks) == len(conditions), "missing block")
    for row in list(blocks) + list(zip(*blocks)):
        require(Counter(row) == Counter(conditions), "unbalanced order")
    require(Counter(pair for row in blocks for pair in zip(row, row[1:]))
            == Counter(itertools.permutations(conditions, 2)), "carryover imbalance")


def stats(xs):
    require(xs and all(math.isfinite(x) and x > 0 for x in xs), "invalid timing")
    return {k: sorted(xs)[math.ceil(q*len(xs))-1] for k,q in
            (("p50", .50), ("p95", .95), ("max", 1.0))} | {"n":len(xs)}


def check_sched(row):
    def flat(data):
        return [data["schedstat"][k] for k in ("runtime_ns", "runqueue_wait_ns", "timeslices")] + [
            data[k] for k in ("voluntary_ctxt_switches", "nonvoluntary_ctxt_switches")]
    before, after, delta = map(flat, (row["before"], row["after"], row["delta"]))
    require(all(y-x == z >= 0 for x,y,z in zip(before, after, delta)), "bad CPU counters")


def image(directory, name, pixels):
    file = directory/(name+".png")
    Image.fromarray(pixels).save(file)
    return {"file":file.name, "sha256":a.digest(file)}


def trace_rows(log, start, stop):
    rows = []
    for line in log[start:stop].decode("utf-8", errors="replace").splitlines():
        if not line.startswith("P11 "):
            continue
        _, kind, ns, *nums = line.split()
        rows.append([kind, int(ns), *map(float, nums)])
    return rows


class First(a.Session):
    def away(self):
        self.move(1197, 837)

    def __enter__(self):
        before = {w.id for w in self.root.query_tree().children}
        env = dict(os.environ, WINIT_UNIX_BACKEND="x11", WINIT_X11_SCALE_FACTOR="1")
        env.pop("WAYLAND_DISPLAY", None)
        self.stderr = (self.out/"stderr.txt").open("wb")
        try:
            self.proc = subprocess.Popen([str(self.binary.resolve())], env=env,
                                         stdout=subprocess.DEVNULL, stderr=self.stderr)
            def window():
                require(self.proc.poll() is None, "process exited")
                return next((w for w in self.root.query_tree().children if w.id not in before and
                             w.get_geometry().width >= 500 and w.get_attributes().map_state == X.IsViewable), None)
            self.win = v.wait_for(window, "mapped window", 20)
            self.win.configure(x=20, y=20, width=1200, height=840)
            self.win.set_input_focus(X.RevertToParent, X.CurrentTime)
            self.conn.sync()
            self.away()
            time.sleep(.35)
            self.grid = v.wait_for(lambda: a.grid_box(self.pix(), self.pal["grid"]), "empty 15x15")
            require(self.pix().shape == (840, 1200, 3), "wrong geometry")
            return self
        except BaseException:
            self.__exit__(None, None, None)
            raise

    def configure(self, mode):
        if mode == "TwoPlayers":
            original = self.name == "original"
            self.click(1012, 325 if original else 340)
            self.click(1012, 416 if original else 452)
        self.away()
        time.sleep(.25)
        self.require_board([])
        initial = self.pix()
        require(a.grid_box(initial, self.pal["grid"]) == self.grid, "mode geometry")
        self.empty = a.board_pixels(initial, self.grid).copy()
        if self.name != "original":
            require(a.cyan_trace_pixels(initial, self.grid) == 0, "empty cyan trace")
        return image(self.out, "initial", initial)

    def reset(self, index):
        self.click(1134, 42)
        self.away()
        def empty():
            frame = self.pix()
            if self.name == "original":
                if a.grid_box(frame, self.pal["grid"]) != self.grid or v.counts(frame, self.grid, self.pal) != {"x":0,"o":0}:
                    return None
            elif not np.array_equal(a.board_pixels(frame, self.grid), self.empty):
                return None
            return frame
        frame = v.wait_for(empty, "exact Neon reset or empty original board", 5)
        return image(self.out, f"reset-{index}", a.board_pixels(frame, self.grid))

    def move_once(self, p, mode, phase, index):
        # Same hover, 35 ms dwell, press/release pair and X ROI test in both modes.
        self.move(*v.center(self.grid, *p))
        time.sleep(.035)
        require(not self.has(p,"x") and not self.has(p,"o"), "occupied before input")
        offset = os.fstat(self.stderr.fileno()).st_size
        pre = a.snap_sched(self.proc.pid)
        t = time.monotonic_ns()
        for event in (X.ButtonPress, X.ButtonRelease):
            xtest.fake_input(self.conn, event, detail=1)
        self.conn.sync()
        sent = time.monotonic_ns()
        if phase == "profile":
            while not self.has(p,"x"):
                require(time.monotonic_ns()-t < 5_000_000_000, "profile timeout")
                self.sampler.sample("first_x", index)
                require(not self.sampler.error, str(self.sampler.error))
                time.sleep(.0006 + self.rng.random()*.0006)
        else:
            v.wait_for(lambda:self.has(p,"x"), "first X", 5)
        visible = time.monotonic_ns()
        post = a.snap_sched(self.proc.pid)
        end = os.fstat(self.stderr.fileno()).st_size
        self.away()
        seen = self.pix()
        row = {"position":list(p), "index":index, "before":pre, "after":post, "delta":a.sched_delta(pre,post),
               "input_ns":t, "sync_ns":sent, "detected_ns":visible,
               "frame":image(self.out, f"first-{index}",seen), "log_offsets":[offset,end]}
        if phase == "timing":
            row["latency_ms"] = (visible-t)/1e6
        # Prove mode independently of the selector. Engine must play O by
        # itself. Only TwoPlayers takes a manual O at a known free position.
        if mode == "TwoPlayers":
            self.require_board([p])
            self.click(*v.center(self.grid,0,0))
            self.away()
            v.wait_for(lambda:self.has((0,0),"o"), "manual O", 5)
            self.require_board([p,(0,0)])
        else:
            v.wait_for(lambda:v.counts(self.pix(),self.grid,self.pal)=={"x":1,"o":1}, "automatic O", 10)
        if index == -1:
            row["reply"] = image(self.out,"mode-proof",self.pix())
        row["reset"] = self.reset(index)
        return row


def lane(conn, binary, name, mode, phase, block, positions, out):
    result = dict(name=name, mode=mode, phase=phase, block=block, sha256=a.digest(binary),
                  rows=[], status="INCOMPLETE")
    s = First(conn,binary,name,out)
    path = out/"lane.json"
    try:
        with s:
            result["initial"] = s.configure(mode)
            result["grid"] = s.grid
            result["pid"] = s.proc.pid
            result["warmup"] = s.move_once(WARMUP, mode, "warmup", -1)
            if phase == "profile":
                s.sampler = a.Sampler(s.proc.pid,binary)
                require(s.sampler.attached, str(s.sampler.error))
            for i,p in enumerate(positions):
                result["rows"].append(s.move_once(p,mode,phase,i))
                a.write_json(path,result)
        result["status"] = "COMPLETE"
    except Exception as exc:
        result["error"] = repr(exc)
        raise
    finally:
        if s.sampler:
            ev = s.sampler.evidence()
            # The dense sampler's 480-IP count does not apply to this
            # variable-length window. Keep the original raw records.
            result["trace"] = {k:v for k,v in ev.items() if k!="status"}
        result["stderr_sha256"] = a.digest(out/"stderr.txt")
        a.write_json(path,result)


def verify(directory, meta):
    require(meta["scope"] == "DIAGNOSTIC_ONLY" and meta["status"] == "OBSERVED", "scope or coverage")
    require((meta["head"],meta["run"],meta["attempt"]) ==
            tuple(os.environ[k] for k in ("GITHUB_SHA","GITHUB_RUN_ID","GITHUB_RUN_ATTEMPT")), "identity")
    phase = meta["phase"]
    conditions = BUILDS if phase=="builds" else FROZEN
    order = schedule(conditions)
    balanced(order,conditions)
    timings = {}
    ip_count = 0
    pids = set()
    expected = [f"{i}/{n}-{m}" for i,b in enumerate(order) for n,m in b]
    require([item["path"] for item in meta["lanes"]] == expected, "lane order")
    for item in meta["lanes"]:
        d = directory/item["path"]
        require(a.digest(d/"lane.json")==item["sha256"], "lane digest")
        l = json.loads((d/"lane.json").read_bytes())
        n,mode,b = l["name"],l["mode"],l["block"]
        require(item["path"]==f"{b}/{n}-{mode}" and phase==l["phase"] and l["status"]=="COMPLETE","lane")
        require(l["pid"] not in pids, "reused process")
        pids.add(l["pid"])
        pin = meta["pins"][n]
        require(l["sha256"]==pin["binary_sha256"], "wrong executable")
        if phase!="builds":
            require(all(pin[k]==value for k,value in a.PINS[n].items()), "wrong frozen pin")
        require(a.digest(d/"stderr.txt")==l["stderr_sha256"],"stderr integrity")
        log = (d/"stderr.txt").read_bytes()
        def png(entry):
            file = d/entry["file"]
            require(file.parent==d and a.digest(file)==entry["sha256"], "screenshot digest")
            with Image.open(file) as im:
                require(im.format=="PNG" and im.mode=="RGB", "PNG")
                return np.array(im)
        initial = png(l["initial"])
        pal = v.PALETTES["baseline" if n=="original" else "candidate"]
        grid = a.grid_box(initial,pal["grid"])
        require(initial.shape==(840,1200,3) and list(grid)==l["grid"],"grid")
        if n!="original":
            require(a.cyan_trace_pixels(initial,grid)==0,"cyan")
        reply = png(l["warmup"]["reply"])
        require(v.counts(reply,grid,pal)=={"x":1,"o":1}, "mode reply")
        if mode=="TwoPlayers":
            x,y,w,h=v.region(grid,0,0)
            require(v.matches(reply[y:y+h,x:x+w],pal["o"]), "manual reply")
        positions = [WARMUP]+list(block_positions(phase,b))
        rows = [l["warmup"]]+l["rows"]
        require(len(rows)==len(positions), "row count")
        for i,(p,row) in enumerate(zip(positions,rows),start=-1):
            require(row["position"]==list(p) and row["index"]==i, "unpaired coordinate")
            check_sched(row)
            frame = png(row["frame"])
            require(frame.shape==initial.shape,"frame shape")
            x,y,w,h=v.region(grid,*p)
            require(v.matches(frame[y:y+h,x:x+w],pal["x"]), "X at target")
            reset = png(row["reset"])
            if n!="original":
                require(np.array_equal(reset,a.board_pixels(initial,grid)), "nonzero Neon residual")
            begin,sync,end=(row[k] for k in ("input_ns","sync_ns","detected_ns"))
            require(begin<=sync<=end and begin<end, "event timeline")
            if i>=0 and phase=="timing":
                require(row["latency_ms"]==(end-begin)/1e6, "incorrect latency")
                timings.setdefault(n+"-"+mode,[]).append(row["latency_ms"])
            else:
                require("latency_ms" not in row,"mixed timings")
            if n=="probe" and i>=0:
                events = trace_rows(log,*row["log_offsets"])
                require({"piece_clear","piece_lookup","damage","draw","adjust_clip","stroke","quad"} <=
                        {e[0] for e in events}, "missing native measurement")
        if phase=="profile":
            trace=l["trace"]
            require(not trace["error"] and {r["event"] for r in trace["raw"]}==set(range(len(l["rows"]))), "partial trace")
            for r in trace["raw"]:
                row=l["rows"][r["event"]]
                require(r["stage"]=="first_x" and row["sync_ns"]<=r["monotonic_ns"]<=row["detected_ns"], "out-of-window IP")
                maps=[m for m in trace["mappings"] if m[0]<=r["ip"]<m[1] and m[3]==r["mapping"]]
                require(len(maps)==1,"unmapped IP")
                if r["mapping"]==n:
                    require(r["elf_address"]==r["ip"]-maps[0][0]+maps[0][2]+trace["elf_load_delta"],"ELF IP")
                ip_count+=1
        else:
            require("trace" not in l,"traced timing")
    return {"timing_ms":{n:stats(xs) for n,xs in timings.items()}, "ips":ip_count, "processes":len(pids)}


def block_positions(phase,b):
    return v.POSITIONS[b*5:b*5+5] if phase!="builds" else v.POSITIONS[b*3:b*3+3]


def regress():
    for treatments in (FROZEN,BUILDS):
        blocks=schedule(treatments)
        balanced(blocks,treatments)
        blocks[0],blocks[1]=blocks[1],blocks[1]
        try:
            balanced(blocks,treatments)
        except RuntimeError:
            pass
        else:
            raise RuntimeError("duplicate block passed")
    require(stats(range(1,31))["p95"]==29,"nearest rank")
    require(len(set(v.POSITIONS))==30 and (0,0) not in v.POSITIONS,"fixture")
    require(trace_rows(b"P11 draw 16\n",0,12)==[["draw",16]],"native trace parser")


def main():
    parser=argparse.ArgumentParser()
    parser.add_argument("phase",choices=["self-test","timing","profile","builds"])
    parser.add_argument("inputs",type=Path,nargs="?")
    parser.add_argument("out",type=Path,nargs="?")
    args=parser.parse_args()
    regress()
    if args.phase=="self-test":
        print("schedule, coordinate, percentile and trace regression PASS")
        return
    phase=args.phase
    root=args.out/phase
    root.mkdir(parents=True,exist_ok=False)
    if phase=="builds":
        conditions=BUILDS
        paths={n:args.inputs/n for n in ("control","probe")}
        pins={n:{"binary_sha256":a.digest(p)} for n,p in paths.items()}
        require(pins["control"]!=pins["probe"],"probe identical to control")
    else:
        conditions=FROZEN
        paths,pins=a.binaries(args.inputs,args.out.parent/"p011-first-bin")
    report=dict(head=os.environ["GITHUB_SHA"],run=os.environ["GITHUB_RUN_ID"],
                attempt=os.environ["GITHUB_RUN_ATTEMPT"],status="INCOMPLETE",scope="DIAGNOSTIC_ONLY",
                phase=phase,pins=pins,lanes=[])
    conn=display.Display()
    try:
        for b,block in enumerate(schedule(conditions)):
            for n,mode in block:
                path=f"{b}/{n}-{mode}"
                print(phase,path,flush=True)
                lane(conn,paths[n],n,mode,phase,b,block_positions(phase,b),root/path)
                report["lanes"].append({"path":path,"sha256":a.digest(root/path/"lane.json")})
                a.write_json(root/"report.json",report)
        report["status"]="OBSERVED"
    finally:
        conn.close()
        a.write_json(root/"report.json",report)
    check=verify(root,report)
    a.write_json(root/"verification.json",check)
    print(check)


if __name__=="__main__":
    main()
