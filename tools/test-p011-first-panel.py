#!/usr/bin/env python3
"""First-X layout regression at 1200x840, outside all acceptance timings."""
import json
from pathlib import Path
import runpy
import sys

import numpy as np
from PIL import Image
from Xlib import display

first = runpy.run_path(str(Path(__file__).with_name("p011-first-move.py")))
a = first["a"]


def layout(initial, frame):
    a.require(initial.shape == frame.shape == (840, 1200, 3), "unexpected viewport")
    # The opponent label below the action buttons is static in Engine mode.
    label = np.s_[290:311, 875:1022]
    a.require(np.all(initial[label] == (65,233,255), axis=2).sum() > 100, "missing initial label")
    delta = a.pixel_delta(initial[label], frame[label])
    pink = np.all(frame[118:219, 874:1160] == (255,126,236), axis=2)
    rows = np.flatnonzero(pink.any(axis=1)) + 118
    a.require(len(rows) >= 10, "missing O turn heading")
    return {"heading_last_row":int(rows[-1]), "label_changed_pixels":delta["changed_pixels"],
            "stable":bool(rows[-1]<175 and delta["changed_pixels"]==0)}


def main(reference, candidate, out):
    control_sha = a.PINS["cache"]["binary_sha256"]
    candidate_sha = (out/"candidate-sha256.txt").read_text().split()[0]
    a.require(a.digest(reference)==control_sha and a.digest(candidate)==candidate_sha!=control_sha,
              "wrong layout A/B executables")
    root = out/"panel-check"
    results = {}
    conn = display.Display()
    try:
        for name,path in (("reference",reference),("candidate",candidate)):
            d = root/name
            with first["First"](conn,path,"cache",d) as session:
                initial = session.configure("Engine")
                def read(entry):
                    a.require(a.digest(d/entry["file"])==entry["sha256"], "image digest")
                    return np.asarray(Image.open(d/entry["file"]).convert("RGB"))
                before = read(initial)
                rows = []
                results[name] = dict(sha256=a.digest(path),initial=initial,observations=rows)
                for i,p in enumerate(first["v"].POSITIONS[:3]):
                    row = session.move_once(p,"Engine","layout",i)
                    frame = read(row["frame"])
                    check = layout(before,frame)
                    x,y,w,h = first["v"].region(session.grid,*p)
                    a.require(first["v"].matches(frame[y:y+h,x:x+w],session.pal["x"]), "missing X")
                    rows.append(dict(position=p,frame=row["frame"],reset=row["reset"],**check))
        a.require(all(not x["stable"] for x in results["reference"]["observations"]),"control did not reproduce")
        a.require(all(x["stable"] for x in results["candidate"]["observations"]),"panel shifted")
    finally:
        conn.close()
        root.mkdir(parents=True,exist_ok=True)
        a.write_json(root/"layout.json",results)
    print("Engine first X: 3 shifted control frames, 3 stable candidate frames")


if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
