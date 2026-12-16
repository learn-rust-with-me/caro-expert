#!/usr/bin/env python3
"""Same-host controls for canvas slots, status damage and counter placement."""
import itertools
import os
from pathlib import Path
import runpy
import sys

import numpy as np
from Xlib import display

trace = runpy.run_path(str(Path(__file__).with_name("p011-pixel-trace.py")))
fixtures = runpy.run_path(str(Path(__file__).with_name("test-p011-counter-pixels.py")))
a, out, cells = (trace[key] for key in ("a", "out", "cells"))
modes = fixtures["MODES"]
variants = ("compact-control", "wrapped", "previous", "fixed", "right", "probe")


def extent(frame):
    y, x = np.where(np.all(frame[201:232,875:1150] == (232,246,255), axis=2))
    fixtures["check"](len(x) > 10, "missing counter")
    return [int(x.min()+875), int(x.max()+875)]


def compare():
    results = []
    for block, mode in itertools.product((0,1), modes):
        for shot in ["initial"] + [f"{i}-{step}" for i in range(len(cells))
                                   for step in ("hover", "first", "settled", "empty")]:
            def read(name):
                return fixtures["rgb"]((out/str(block)/(name+"-"+mode)/(shot+".png")).read_bytes())

            compact, wrapped, previous, fixed, right, probe = map(read, variants)
            diff = fixtures["difference"]
            before, after = extent(right), extent(fixed)
            results.append(dict(block=block, mode=mode, shot=shot, before=before, after=after,
                outside=diff(right,fixed,outside_counter=True), instrumented=diff(fixed,probe),
                both_repairs=diff(compact,wrapped), result=diff(wrapped,previous),
                handoff=diff(previous,fixed)))
    a.write_json(out/"comparisons.json", results)
    for row in results:
        before, after = row["before"], row["after"]
        fixtures["check"](before[0]>1080 and 940<after[0]<980 and after[1]<1020, "counter location")
        fixtures["check"](not row["outside"] and not row["instrumented"], str(row))
    print(len(results), "exact outside-count pairs and clean/probe pairs")


def main(root):
    arms = list(itertools.product(variants,modes))
    plan = [arms, arms[::-1]]
    hashes = {name:a.digest(root/name) for name in variants}
    fixtures["check"](len(set(hashes.values())) == len(variants), "binary collision")
    a.write_json(out/"plan.json", dict(cells=cells, blocks=plan, binaries=hashes,
                 head=os.environ["GITHUB_SHA"], run=os.environ["GITHUB_RUN_ID"],
                 attempt=os.environ["GITHUB_RUN_ATTEMPT"]))
    conn = display.Display()
    try:
        for block, order in enumerate(plan):
            for name, mode in order:
                trace["observe"](conn,root,name,mode,block)
    finally:
        conn.close()
    compare()


if __name__ == "__main__":
    main(Path(sys.argv[1]))
