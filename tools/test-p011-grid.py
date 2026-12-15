#!/usr/bin/env python3
"""Synthetic detector rejection tests, not visual runtime evidence."""
import numpy as np
from p011_grid import grid_box

COLOR = (14, 27, 49)


def fixture(rows=15, cols=15, cell=28):
    img = np.zeros((840, 1200, 3), dtype=np.uint8)
    for y in range(rows):
        for x in range(cols):
            img[121+y*cell:121+(y+1)*cell-2, 131+x*cell:131+(x+1)*cell-2] = COLOR
    return img


for cell in (28, 40, 48):
    img = fixture(cell=cell)
    # Exact same RGB as grid in the side-panel gradient; not a board cell.
    img[440:443, 875:959] = COLOR
    box = grid_box(img, COLOR)
    assert box == (130, 120, float(cell*15)), (cell, box)
assert grid_box(fixture(rows=14), COLOR) is None
assert grid_box(fixture(cols=14), COLOR) is None
img = np.zeros((840,1200,3),dtype=np.uint8)
img[120:540,130:550] = COLOR
assert grid_box(img,COLOR) is None
img = fixture(); img[121:147,131:157] = 0
assert grid_box(img,COLOR) is None
img = fixture(); img[121:539,850:875] = COLOR
assert grid_box(img,COLOR) is None
print('8/8 P011 grid detector regression groups PASS (synthetic only)')

# Optional exact-byte replay of the archived CI failure (not a new run).
if __name__ == '__main__':
    import argparse
    import hashlib
    import io
    from pathlib import Path
    import zipfile
    from PIL import Image
    p = argparse.ArgumentParser()
    p.add_argument('--replay', type=Path)
    p.add_argument('--resize-replay', type=Path)
    args = p.parse_args()
    if args.replay:
        raw = args.replay.read_bytes()
        assert hashlib.sha256(raw).hexdigest() == '4a6ad55c1b21d0def132f7e49cadf0301c730d770b79b680b771e6062680a41d'
        fixtures = {
            'baseline-0-1200x840-empty.png': ((23,35,52), (117,117,656.0)),
            'baseline-0-900x620-empty.png': ((23,35,52), (77,117,436.0)),
            'baseline-0-1408x1056-empty.png': ((23,35,52), (113,117,872.0)),
            'candidate-0-failure.png': (COLOR, (129,122,624.5)),
        }
        with zipfile.ZipFile(io.BytesIO(raw)) as z:
            assert z.testzip() is None
            for name, (color, expected) in fixtures.items():
                img = np.asarray(Image.open(io.BytesIO(z.read(name))).convert('RGB'))
                got = grid_box(img, color)
                assert got == expected, (name, got, expected)
                print('Actual archived screenshot replay:', name, got)
        print('4/4 archived screenshot detector replays PASS (not live runtime)')
    if args.resize_replay:
        raw = args.resize_replay.read_bytes()
        assert hashlib.sha256(raw).hexdigest() == '8b06bcd7fc0e95ce7ed69fb3227edf89ef763881c014ce99396cb68390c635fb'
        fixtures = {
            'candidate-0-1200x840-empty.png': (129,122,624.5),
            'candidate-0-900x620-empty.png': (89,122,404.5),
            'candidate-0-failure.png': None,
        }
        with zipfile.ZipFile(io.BytesIO(raw)) as z:
            assert z.testzip() is None
            for name, expected in fixtures.items():
                img = np.asarray(Image.open(io.BytesIO(z.read(name))).convert('RGB'))
                got = grid_box(img, COLOR)
                assert got == expected, (name, got, expected)
                print('Archived resize screenshot replay:', name, got)
        print('3/3 resize screenshot detector replays PASS (corrupted framebuffer rejected)')
