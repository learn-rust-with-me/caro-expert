#!/usr/bin/env python3
"""Replay the actual failed adjacent-hover frame without relaxing exact equality."""
import argparse, hashlib, io, json, zipfile
from pathlib import Path
import numpy as np
from PIL import Image
from p011_grid import board_pixels, grid_box, cyan_trace_pixels

p=argparse.ArgumentParser()
p.add_argument("archive",type=Path)
args=p.parse_args()
raw=args.archive.read_bytes()
assert hashlib.sha256(raw).hexdigest()=="48be007076971ff3704968766e91e738feef1303b8de8ed08179aa1c083bafd8"
with zipfile.ZipFile(io.BytesIO(raw)) as z:
    assert z.testzip() is None
    r=json.loads(z.read("report.json"))
    assert (r["head"],r["run"],r["attempt"],r["status"])==(
        "745528f43631ed757ab0f05e3cd5020300616a5d","49591972322","1","INCOMPLETE")
    c=json.loads(z.read("candidate-0-partial.json"))["captures"][0]
    assert c["file"]=="candidate-0-1200x840-empty.png"
    before=z.read(c["file"])
    after=z.read("candidate-0-failure.png")
    assert hashlib.sha256(before).hexdigest()==c["sha256"]
    assert hashlib.sha256(after).hexdigest()=="12bdf499150eef2614fe1897c507a4bee114c1f077683c99c38581ad2bae29fb"
    a,b=[np.asarray(Image.open(io.BytesIO(x)).convert("RGB")) for x in (before,after)]
    grid=c["grid"]
    assert grid_box(a,(14,27,49))==tuple(grid)
    assert grid_box(b,(14,27,49))==tuple(grid)
    assert cyan_trace_pixels(a,grid)==cyan_trace_pixels(b,grid)==0
    u,v=board_pixels(a,grid),board_pixels(b,grid)
    d=np.any(u!=v,axis=2)
    ys,xs=np.where(d)
    x,y=int(grid[0])+1,int(grid[1])+1
    bbox=[int(xs.min()+x),int(ys.min()+y),int(xs.max()+x),int(ys.max()+y)]
    assert not np.array_equal(u,v)
    assert int(d.sum())==78
    assert int(np.abs(u.astype(np.int16)-v.astype(np.int16)).max())==2
    assert bbox==[461,415,462,453]
    print("1/1 pinned full-board pixel replay PASS: equality rejects 78 changed pixels; max delta 2; bbox",bbox)
