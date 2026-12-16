#!/usr/bin/env python3
"""Observe panel pixels through a first move, reply, reset and next hover."""
import itertools
import os
from pathlib import Path
import runpy
import sys
import time

import numpy as np
from Xlib import X, display
from Xlib.ext import xtest

first = runpy.run_path(str(Path(__file__).with_name("p011-first-move.py")))
a, v, require = (first[key] for key in ("a", "v", "require"))
out = Path("pixel-trace")
variants = ("refined", "compact")
cells = [(7,7), (6,6), (8,8), (6,8)]


def build(crate, private):
    helper = runpy.run_path(str(Path(__file__).with_name("p011-first-build.py")))
    # Use the original digest checks before touching the private renderer.
    import shutil
    require(a.digest(crate/"src/lib.rs") == helper["LIB"] and
            a.digest(crate/"src/engine.rs") == helper["ENGINE"], "renderer pin")
    shutil.copytree(crate, private)
    path = private/"src/lib.rs"
    source = path.read_text()
    replace = helper["replace"]
    source = replace(source, "    pub fn draw(", "    fn paint(")
    signature = "        damage: &[Rectangle],\n        background_color: Color,"
    source = replace(source, signature, signature+"\n        trace: bool,")
    source = replace(source, "let damage_bounds = damage_bounds * scale_factor;",
                     'let damage_bounds = damage_bounds * scale_factor;\n'
                     '            if trace { watch(pixels, "before", damage_bounds); }')
    source = replace(source, "for layer in self.layers.iter() {",
                     'if trace { watch(pixels, "clear", damage_bounds); }\n'
                     '            for layer in self.layers.iter() {')
    for primitive in ("quad", "text"):
        start = source.index("self.engine.draw_"+primitive+"(")
        end = source.index(");", start)+2
        bounds = "quad.bounds" if primitive == "quad" else "text.visible_bounds().unwrap_or_default()"
        source = source[:end] + f"""
                        if trace {{
                            let bounds = {bounds};
                            if bounds.intersects(&layer_bounds) && bounds.y < 278.0 &&
                                bounds.y + bounds.height > 178.0 && bounds.x + bounds.width > 1000.0 {{
                                watch(pixels, "{primitive}", bounds);
                            }}
                        }}""" + source[end:]
    path.write_text(source + Path(__file__).with_name("p011-pixel-probe.rs").read_text())
    shutil.copyfile(path, out/"probe.rs")
    wrapper = private/"wrap.py"
    wrapper.write_text("""#!/usr/bin/env python3
import os
from pathlib import Path
import sys
args = sys.argv[1:]
if '--crate-name' in args and args[args.index('--crate-name')+1] == 'iced_tiny_skia':
    idx, = [i for i,v in enumerate(args) if v.endswith('/iced_tiny_skia-0.14.1/src/lib.rs')]
    args[idx] = str(Path(__file__).parent/'src/lib.rs')
os.execv(args[0], args)
""")
    wrapper.chmod(0o755)


def observe(conn, root, name, mode, block):
    lane = out/str(block)/(name+"-"+mode)
    os.environ["P011_STRIPS"] = str((lane/"strips.bgra").resolve())
    binary = root/name
    records = []
    with first["First"](conn, binary, name, lane) as s:
        s.configure(mode)

        def capture(stage):
            frame = s.pix()
            entry = first["image"](lane, f"{index}-{stage}", frame)
            entry["log_end"] = os.fstat(s.stderr.fileno()).st_size
            records.append(entry)
            a.write_json(lane/"frames.json", records)
            return frame

        for index, cell in enumerate(cells):
            s.move(*v.center(s.grid, *cell))
            time.sleep(.15)
            s.require_board([])
            capture("hover")
            for event in (X.ButtonPress, X.ButtonRelease):
                xtest.fake_input(conn, event, detail=1)
            conn.sync()
            v.wait_for(lambda: s.has(cell, "x"), "first X")
            capture("first")
            s.away()
            time.sleep(.2)
            s.require_board([cell])
            capture("settled")
            if mode == "TwoPlayers":
                s.click(*v.center(s.grid, 0, 0))
                s.away()
            v.wait_for(lambda: v.counts(s.pix(), s.grid, s.pal) == {"x":1, "o":1}, "reply", 12)
            capture("reply")
            s.reset(index)
            time.sleep(.2)
            frame = capture("empty")
            require(np.array_equal(a.board_pixels(frame, s.grid), s.empty), "board reset")
    print(block, name, mode, len(records), flush=True)


def measure(root):
    arms = list(itertools.product(variants, ("control","probe"), first["MODES"]))
    plan = [list(arms), list(reversed(arms))]
    hashes = {v+"-"+k:a.digest(root/(v+"-"+k)) for v,k,_ in arms}
    require(len(set(hashes.values())) == 4, "binary collision")
    a.write_json(out/"plan.json", dict(cells=cells, blocks=plan, binaries=hashes,
                 head=os.environ["GITHUB_SHA"], run=os.environ["GITHUB_RUN_ID"],
                 attempt=os.environ["GITHUB_RUN_ATTEMPT"]))
    conn = display.Display()
    try:
        for block, runs in enumerate(plan):
            for version, kind, mode in runs:
                observe(conn, root, version+"-"+kind, mode, block)
    finally:
        conn.close()


if __name__ == "__main__":
    if sys.argv[1] == "build":
        build(*map(Path, sys.argv[2:]))
    else:
        measure(Path(sys.argv[1]))
