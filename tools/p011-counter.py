#!/usr/bin/env python3
"""Matched cost of counter alignment only, independent from the 60-sample gate."""
import importlib.util
import json
from pathlib import Path
import shutil
import sys
import zipfile

import numpy as np
from PIL import Image

spec = importlib.util.spec_from_file_location("cost", Path(__file__).with_name("p011-cost.py"))
cost = importlib.util.module_from_spec(spec)
spec.loader.exec_module(cost)
a, require = cost.a, cost.require
out = Path("counter")
OLD = "7bf2dbc97d6ac583b442cc86365a02023b1021ceb114324a9ce1886cbc911c8b"
PROBE = "8deb9c9fa376f3c1098de391eadcff86f58b2d3800bd6efbb50e0570027a0871"
ZIP = "887f4aca51ed324c2a50536000e6d834213f77e198bfa7e9a229d4ea9a2d3778"


def setup(root):
    package = root/"frozen.zip"
    require(a.digest(package) == ZIP, "wrong cost artifact")
    with zipfile.ZipFile(package) as z:
        require(z.testzip() is None and len(z.namelist()) == len(set(z.namelist())), "ZIP integrity")
        require(z.read("head.txt").decode().strip() == "165289b5594a28a6aba90234aab6134bf67ede5d", "wrong cost run")
        require(z.read("rustc.txt") == (out/"rustc.txt").read_bytes(), "different compiler")
        require(json.loads(z.read("refined-source/instrumentation.json")) ==
                json.loads((out/"compact-source/instrumentation.json").read_bytes()), "different instrumentation")
        for kind, expected in (("control", OLD), ("probe", PROBE)):
            name = "refined-"+kind
            data = z.read(name)
            require(a.digest_bytes(data) == expected, name)
            (root/name).write_bytes(data)
            (root/name).chmod(0o755)
    hashes = {}
    for name in ("refined", "compact"):
        for kind in ("control", "probe"):
            filename = name+"-"+kind
            path = root/filename
            cost.elf(path.read_bytes())
            hashes[filename] = a.digest(path)
            shutil.copy2(path,out/filename)
        shutil.copy2(root/(name+"-control"),root/name)
    require(len(set(hashes.values())) == 4, "unexpected binary collision")
    a.write_json(out/"builds.json", hashes)
    print(hashes)


def regression():
    def read(phase, block, name, file):
        return np.array(Image.open(out/phase/str(block)/name/(file+".png")))

    results = []
    for mode in ("Engine","TwoPlayers"):
        for block in range(4):
            for shot in ("initial","first--1",*(f"first-{i}" for i in range(8))):
                old,new = [read("timing",block,n+"-"+mode,shot) for n in ("refined","compact")]
                delta = np.any(old!=new,axis=2)
                ys,xs = np.where(delta)
                require(len(xs) > 0 and ys.min() >= 201 and ys.max() < 232 and
                        xs.min() >= 875 and xs.max() < 1150, "unexpected non-counter change")
                # Check the ink of the unchanged numerical text at its two locations.
                def extent(img):
                    ink = np.all(img[201:232,875:1150] == (232,246,255),axis=2)
                    xx = np.where(ink)[1]
                    require(len(xx)>10, "missing numerical counter")
                    return [int(xx.min()+875),int(xx.max()+875)]
                before,after = extent(old),extent(new)
                require(before[0]>1080 and 940<after[0]<980 and after[1]<1020, "counter location")
                results.append([mode,block,shot,before,after,int(len(xs))])
        for n in ("refined","compact"):
            for b in range(8):
                for i in (-1,0,1):
                    pair = [read("native",b,n+"-"+kind+"-"+mode,f"first-{i}") for kind in ("control","probe")]
                    require(np.array_equal(*pair), "native probe pixels")
    a.write_json(out/"counter-regression.json",results)
    print("80 isolated counter comparisons and 96 probe pairs including warmups passed")


def main(root):
    setup(root)
    cost.OUT = out
    # This module instance is private. Neither previous schedule nor source changes.
    cost.PINS = {n:(a.digest(root/n),) for n in ("refined","compact")}
    for phase in ("timing","native"):
        a.write_json(out/(phase+"-plan.json"),cost.plan(phase))
    for phase in ("timing","native"):
        cost.measure(phase,root)
    regression()


if __name__ == "__main__":
    main(Path(sys.argv[1]))
