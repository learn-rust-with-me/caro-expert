#!/usr/bin/env python3
"""Negative replay of the failed counter experiment. Never execute archived code."""
import argparse
from io import BytesIO
import json
from pathlib import Path
import runpy

import numpy as np
from PIL import Image

review = runpy.run_path(str(Path(__file__).with_name("verify-p011-cost.py")))
check = review["check"]
PIN = "f8ef2f254ffc3ebc956246ee355098762f75db3476a4dd6f4252612ab4dc088f"
ROOT = Path(__file__).resolve().parents[1]
MODES = ("Engine", "TwoPlayers")
VERSIONS = ("refined", "compact")


def rgb(data):
    with Image.open(BytesIO(data)) as image:
        check(image.format == "PNG" and image.mode == "RGB" and image.size == (1200, 840), "frame")
        return np.array(image)


def difference(before, after, *, outside_counter=False):
    delta = np.abs(before.astype(np.int16) - after).max(axis=2)
    if outside_counter:
        delta[201:232, 875:1150] = 0
    y, x = np.nonzero(delta)
    if not len(x):
        return None
    values, counts = np.unique(delta[y, x], return_counts=True)
    return dict(pixels=len(x), bounds=list(map(int, (x.min(), y.min(), x.max(), y.max()))),
                max_channel_delta=int(values[-1]), hist=dict(zip(map(str, values), map(int, counts))))


def replay(path):
    record = json.loads((ROOT/"docs/evidence/p011-cost/counter-review.json").read_bytes())["counter"]
    with review["archive"](path, PIN) as z:
        check(z.read("head.txt").decode().strip() == record["head"], "commit")
        for name, expected in record["sha"].items():
            check(review["elf"](z.read(name)) == expected, name)
        for phase in ("timing", "native"):
            report = json.loads(z.read(phase+"/report.json"))
            check((report["head"], report["run"], report["attempt"], report["status"]) ==
                  (record["head"], "49725863457", "1", "OBSERVED"), "run")
        for mode in MODES:
            outside, unequal = [], []
            for block in range(4):
                for shot in ["initial"] + [f"first-{i}" for i in range(-1, 8)]:
                    old, new = [rgb(z.read(f"timing/{block}/{v}-{mode}/{shot}.png")) for v in VERSIONS]
                    check(not np.array_equal(old, new), "missing counter movement")
                    diff = difference(old, new, outside_counter=True)
                    if diff:
                        outside.append(dict(block=block, image=shot, **diff))
            for version in VERSIONS:
                for block in range(8):
                    for i in (-1, 0, 1):
                        shot = f"first-{i}"
                        pair = [rgb(z.read(f"native/{block}/{version}-{k}-{mode}/{shot}.png"))
                                for k in ("control", "probe")]
                        diff = difference(*pair)
                        if diff:
                            unequal.append(dict(version=version, block=block, image=shot, **diff))
            expected = record["modes"][mode]
            check(len(outside) == 36 and outside == expected["outside_count"], "non-counter replay")
            check(len(unequal) == (9 if mode == "Engine" else 0) and
                  unequal == expected["control_probe_mismatches"], "native replay")
            print(mode, "reproduced", len(outside), "outside-count and", len(unequal), "probe failures")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("archive", type=Path)
    replay(parser.parse_args().archive)
