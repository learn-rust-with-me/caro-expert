#!/usr/bin/env python3
"""Replay exact six large empty frames; known corruption must be detected."""
import argparse, hashlib, io, json, zipfile
from pathlib import Path
import numpy as np
from PIL import Image
from p011_grid import cyan_trace_pixels, grid_box

p=argparse.ArgumentParser()
p.add_argument("zip",type=Path)
a=p.parse_args()
raw=a.zip.read_bytes()
assert hashlib.sha256(raw).hexdigest()=="47b281286e9c1d91a37da26bf5f97317ec34f1aa9ad084397a739330ed2b80ea"
expected={
    "candidate-0-1408x1056-empty.png":0,
    "candidate-1-1408x1056-empty.png":164,
    "ablation/reference/candidate-0-1408x1056-empty.png":164,
    "ablation/reference/candidate-1-1408x1056-empty.png":164,
    "ablation/optimized/candidate-0-1408x1056-empty.png":164,
    "ablation/optimized/candidate-1-1408x1056-empty.png":0,
}
with zipfile.ZipFile(io.BytesIO(raw)) as z:
    assert z.testzip() is None
    reports=[("report.json",""),("ablation/ablation.json","ablation/")]
    seen=set()
    for report,prefix in reports:
        r=json.loads(z.read(report))
        for lane in r["lanes"]:
            for capture in lane["captures"]:
                name=prefix+(lane["label"]+"/" if prefix else "")+capture["file"]
                if name not in expected:continue
                data=z.read(name)
                assert hashlib.sha256(data).hexdigest()==capture["sha256"]
                image=np.asarray(Image.open(io.BytesIO(data)).convert("RGB"))
                assert grid_box(image,(14,27,49)) is not None
                assert cyan_trace_pixels(image,capture["grid"])==expected[name],name
                seen.add(name)
                print(name,expected[name],"cyan-like pixels")
    assert seen==set(expected)
print("6/6 archived hover-edge replay groups PASS; 4 residuals detected, 2 clean frames")
