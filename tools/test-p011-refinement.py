#!/usr/bin/env python3
"""Visual-only checks on the actual candidate. No latency samples."""
from pathlib import Path
import runpy
import sys
import time

import numpy as np
from Xlib import X, display
from Xlib.ext import xtest

first = runpy.run_path(str(Path(__file__).with_name("p011-first-move.py")))
a, v = first["a"], first["v"]


def observe(session, out, w, h):
    session.win.configure(width=w, height=h)
    session.conn.sync()
    session.move(w-3, h-3)

    def ready():
        frame = session.pix()
        if frame.shape != (h, w, 3):
            return None
        grid = a.grid_box(frame, session.pal["grid"])
        if grid and not a.cyan_trace_pixels(frame, grid):
            return frame, grid
    time.sleep(.35)
    initial, grid = v.wait_for(ready, "clean resized board")
    board = a.board_pixels(initial, grid).copy()
    record = {"size": [w, h], "grid": grid}
    def snap(key, frame):
        record[key] = first["image"](out, f"{w}-{key}", frame)

    snap("initial", initial)
    # The last 10 px of scrollable width can be occupied by the thumb.
    # At least four panel-color pixels must separate controls from it.
    gutter = initial[110:390, w-50:w-46]
    a.require(np.all(gutter == (16,32,61)), "settings intrude into scrollbar gutter")

    x, y = v.center(grid, 7, 7)
    session.move(x, y)
    def visible():
        frame = session.pix()
        if np.any(np.all(frame[y-3:y+4, x-3:x+4] == session.pal["x"], axis=2)):
            return frame, True
    hovered, _ = v.wait_for(visible, "cyan hover dot")
    a.require(v.counts(hovered, grid, session.pal) == {"x":0, "o":0}, "hover counted as stone")
    snap("hover", hovered)
    session.move(w-3, h-3)
    def restored():
        frame = session.pix()
        if np.array_equal(board, a.board_pixels(frame, grid)):
            return frame, True
    after, _ = v.wait_for(restored, "exact hover restore")
    snap("restored", after)

    if w == 900:
        session.move(w-200, 420)
        time.sleep(.08)
        for _ in range(10):
            for event in (X.ButtonPress, X.ButtonRelease):
                xtest.fake_input(session.conn, event, detail=5)
            session.conn.sync()
            time.sleep(.04)
        session.move(w-3, h-3)
        def bottom():
            frame = session.pix()
            # The amber history label is below the fold at minimum height.
            label = frame[390:530, w-324:w-60]
            if np.all(label == (255,202,104), axis=2).sum() > 60:
                return frame, True
        scrolled, _ = v.wait_for(bottom, "history reachable by wheel")
        a.require(np.array_equal(board, a.board_pixels(scrolled, grid)), "scroll changed board")
        snap("scrolled", scrolled)
    return record


def main(binary, root):
    expected = (root/"candidate-sha256.txt").read_text().split()[0]
    a.require(a.digest(binary) == expected, "unexpected candidate")
    out = root/"refinement"
    out.mkdir(exist_ok=True)
    result = {"sha256":expected, "observations":[]}
    conn = display.Display()
    try:
        for w,h in v.SIZES:
            with first["First"](conn, binary, "cache", out/str(w)) as session:
                result["observations"].append(observe(session,out,w,h))
    finally:
        conn.close()
        a.write_json(out/"frames.json", result)
    print("Three hover restores, clear scrollbar gutters and minimum-size wheel scroll PASS")


if __name__ == "__main__":
    main(*map(Path, sys.argv[1:]))
