#!/usr/bin/env python3
"""Offline audit of recorded Xvfb images and their per-draw panel strips."""
import argparse
from io import BytesIO
from PIL import Image
from collections import Counter
import itertools
import json
from pathlib import Path
import re
import runpy

import numpy as np

fixtures = runpy.run_path(str(Path(__file__).with_name("test-p011-counter-pixels.py")))
review = fixtures["review"]
check, difference = fixtures["check"], fixtures["difference"]
modes, versions = fixtures["MODES"], fixtures["VERSIONS"]
cells = [[7,7], [6,6], [8,8], [6,8]]
stages = ("hover", "first", "settled", "reply", "empty")
grid = [129,123,624.0]


def panel(frame):
    return frame[178:278,1000:1150]


def strip_delta(a, b):
    y, x = np.where(np.any(a != b, axis=2))
    if not len(x):
        return None
    return [len(x), int(x.min()+1000), int(y.min()+178), int(x.max()+1000), int(y.max()+178)]


def draw_history(z, prefix, log, counts, interventions):
    raw = z.read(prefix+"strips.bgra")
    strips = np.frombuffer(raw, np.uint8).reshape(-1, 5, 100, 150, 4)[:, :, :, :, 2::-1]
    frames = list(re.finditer(rb"PIX begin\n(.*?)PIX end\n", log, re.S))
    check(len(frames) == len(strips) > 0 and log.count(b"PIX begin") == len(frames), "trace coverage")
    counts["draws"] += len(frames)
    for index, (event, images) in enumerate(zip(frames, strips)):
        prior, live, replay, wide, full = images
        check(np.array_equal(live, replay), f"scratch replay {prefix}{index}")
        damage = [list(map(float, line.split()[2:6])) for line in event[1].splitlines()
                  if line.startswith(b"PIX before ")]
        targets = [r for r in damage if abs(r[1]-179.6)<.01 and r[0] == 876 and r[2]>240]
        if targets:
            interventions.append(dict(lane=prefix, draw=index, status_bounds=targets,
                live_full=strip_delta(live,full), wide_full=strip_delta(wide,full),
                live_wide=strip_delta(live,wide), previous_live=strip_delta(prior,live)))
        else:
            check(np.array_equal(replay,wide), "unexpected intervention")
    return frames, strips


def inspect(z, plan):
    counts = Counter()
    interventions, observations, comparisons = [], [], []
    expected_png = set()
    hashes = plan["binaries"]
    arms = list(itertools.product(versions, ("control", "probe"), modes))
    check(plan["cells"] == cells and plan["blocks"] == json.loads(json.dumps([arms, arms[::-1]])), "order")
    archived = json.loads((fixtures["ROOT"]/"docs/evidence/p011-cost/counter-review.json").read_bytes())
    for v in versions:
        check(hashes[v+"-control"] == archived["counter"]["sha"][v+"-control"], "control pin")
        check(hashes[v+"-probe"] == review["elf"](z.read(v+"-probe")), "probe ELF")
    check(len(set(hashes.values())) == 4, "distinct binaries")

    def read(prefix, name, digest=None):
        key = prefix+name+".png"
        expected_png.add(key)
        data = z.read(key)
        if digest:
            check(review["digest"](data) == digest, key)
        return fixtures["rgb"](data)

    for block, order in enumerate(plan["blocks"]):
        for version, kind, mode in order:
            prefix = f"{block}/{version}-{kind}-{mode}/"
            initial = read(prefix,"initial")
            original = review["empty"](initial,grid)
            log = z.read(prefix+"stderr.txt")
            probe = kind == "probe"
            check(probe == (b"PIX begin" in log), "trace isolation")
            if probe:
                frames, strips = draw_history(z,prefix,log,counts,interventions)
            entries = json.loads(z.read(prefix+"frames.json"))
            check(len(entries) == len(cells)*len(stages), "frame count")
            for index, entry in enumerate(entries):
                i, step = divmod(index,len(stages))
                stage = stages[step]
                name = f"{i}-{stage}"
                check(entry["file"] == name+".png", "capture order")
                image = read(prefix,name,entry["sha256"])
                stones = review["stones"](image,grid)
                if stage == "reply":
                    check(len(stones)==2 and stones[0][0]=="O" and stones[1]==["X",*cells[i]], "reply")
                    if mode == "TwoPlayers":
                        check(stones[0]==["O",0,0], "manual reply")
                elif stage in ("first","settled"):
                    check(stones == [["X",*cells[i]]], "first X")
                else:
                    check(not stones, "empty")
                    if stage == "empty":
                        check(np.array_equal(original,review["empty"](image, grid)), "reset pixels")
                counts[stage] += 1
                if probe:
                    draw = sum(f.end() <= entry["log_end"] for f in frames)-1
                    check(draw >= 0 and np.array_equal(panel(image), strips[draw,1]), "X11 strip "+prefix+name)
                    diff = strip_delta(strips[draw,1], strips[draw,4])
                    observations.append(dict(lane=prefix, frame=name, draw=draw, live_full=diff))
                    counts["matched_x11"] += 1
            for i in range(len(cells)):
                reset = prefix+f"reset-{i}.png"
                expected_png.add(reset)
                with Image.open(BytesIO(z.read(reset))) as im:
                    check(np.array_equal(np.asarray(im),original), reset)
                counts["reset"] += 1

        for mode in modes:
            for i, stage in itertools.product(range(len(cells)), ("hover","first","settled","empty")):
                name = f"{i}-{stage}"
                images = {(v,k):read(f"{block}/{v}-{k}-{mode}/",name)
                          for v,k in itertools.product(versions, ("control","probe"))}
                record = dict(block=block, mode=mode, frame=name)
                for v in versions:
                    record[v] = difference(images[v,"control"],images[v,"probe"])
                for k in ("control","probe"):
                    record[k] = difference(images["refined",k], images["compact",k], outside_counter=True)
                comparisons.append(record)
    check(expected_png == {p for p in z.namelist() if p.endswith(".png")}, "unreviewed PNG")
    counts["png"] = len(expected_png)
    return dict(counts=counts, interventions=interventions, observations=observations, comparisons=comparisons)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("archive", type=Path)
    parser.add_argument("--head", required=True)
    parser.add_argument("--run", required=True)
    parser.add_argument("--sha", required=True)
    parser.add_argument("--attempt", default="1")
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    with review["archive"](args.archive, args.sha) as z:
        plan = json.loads(z.read("plan.json"))
        check((plan["head"],plan["run"],plan["attempt"]) == (args.head,args.run,args.attempt), "run binding")
        check(z.read("head.txt").decode().strip()==args.head, "checkout")
        data = inspect(z,plan)
        data.update(plan=plan,sha256=args.sha,entries=len(z.namelist()))
        args.out.write_text(json.dumps(data,indent=2)+"\n")
        print(data["counts"])
        for k in ("refined","compact","control","probe"):
            print(k,Counter((r["mode"], r["frame"].split("-")[1])
                            for r in data["comparisons"] if r[k]))


if __name__ == "__main__":
    main()
