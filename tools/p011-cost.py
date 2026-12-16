#!/usr/bin/env python3
"""P011.2c.1. Three independent frozen schedules plus isolated control/probe builds."""
import itertools
import json
import os
from pathlib import Path
import runpy
import struct
import subprocess
import sys
import time
import zipfile

from Xlib import X, display
from Xlib.ext import xtest

base = runpy.run_path(str(Path(__file__).with_name("p011-first-move.py")))
a, v, require = (base[k] for k in ("a", "v", "require"))
clock = time.monotonic_ns
LOCK = "0546ad58300f46e7097843a1b3a897c748b0c93a135f03cfc19ddb38b85e68e0"
PINS = {
    "panel": ("0c869d6982e7b1ee9b00be672d70053e330dc202", "78a2a415a8932876b36450a8f5f2a70f79e29d26",
              "49712661547", 16959304657, "a4d170975b7286925c2bb8230f290f9abb2d777335e5fe0964369218cdd3e45e",
              "fdb098067025d86ec0e93250409b2573fae9ff9d286ae44dbd21d2777fac651d"),
    "refined": ("93ee5de03e0a180f9cb7cc96d506bfb7c8111895", "68934137c8befce6fb9794687d08c985ab40c21b",
                "49715047883", 16962785064, "3b658cc340b9704135ab9123c7c5746fdc55dd0d7e2389b439b849c976f0a9f8",
                "7bf2dbc97d6ac583b442cc86365a02023b1021ceb114324a9ce1886cbc911c8b")
}
CELLS = v.POSITIONS + [(2, 6), (12, 8)]
DELAYS = {"roi3": .003, "roi1": .001}
OUT = Path("p011-cost")


def git(ref):
    return subprocess.check_output(["git", "rev-parse", ref], text=True).strip()


def elf(data):
    require(data[:6] == b"\x7fELF\x02\x01" and struct.unpack_from("<H", data, 18)[0] == 62, "ELF64 x86-64")


def prepare(temp):
    require(git("HEAD") == os.environ["GITHUB_SHA"] and git("HEAD:src") == PINS["refined"][1], "checkout")
    require(a.digest("Cargo.lock") == LOCK, "lock")
    result = {}
    for name, (rev, tree, run, artifact, archive, binary) in PINS.items():
        for ref in (rev, "HEAD"):
            require(git(ref+":Cargo.toml") == "cd0ef076810998195c2aade6ad77c8f2f268ae0f", "manifest")
            require(git(ref+":Cargo.lock") == "f63d2ccd5e15fe72a0353f2d6d9ad4a217efd3e8", "lock object")
        require(git(rev+":src") == tree, "source tree")
        source = temp/(name+".zip")
        require(a.digest(source) == archive, "ZIP SHA")
        with zipfile.ZipFile(source) as z:
            entries = z.namelist()
            require(len(entries) == len(set(entries)) and z.testzip() is None, "CRC/duplicates")
            report = json.loads(z.read("report.json"))
            require((report["head"], report["run"], report["attempt"]) == (rev, run, "1"), "identity")
            require(z.read("head.txt").decode().strip() == rev, "build head")
            require(report["performance_proxy"] == "WITHIN_REVIEW_TARGET", "wrong evidence")
            require(z.read("lock-sha256.txt").decode().split()[0] == LOCK, "archive lock")
            require(z.read("candidate-sha256.txt").decode().split()[0] == binary, "build digest")
            data = z.read("candidate-linux-x64")
            require(a.digest_bytes(data) == binary, "binary digest")
            elf(data)
            frozen = temp/name
            frozen.write_bytes(data)
            frozen.chmod(0o755)
            result[name] = dict(head=rev, src=tree, run=run, artifact=artifact, archive=archive, binary=binary,
                                rustc=z.read("rustc.txt").decode(), entries=len(entries), size=source.stat().st_size,
                                lock=LOCK, crc="PASS", architecture="ELF64 x86-64")
        print(name, result[name], flush=True)
    a.write_json(OUT/"identity.json", result)


def plan(phase):
    native = phase == "native"
    names = [n+"-"+b for n in PINS for b in ("control", "probe")] if native else list(PINS)
    labels = list(itertools.product(names, base["MODES"]))
    order = base["schedule"](labels)
    base["balanced"](order, labels)
    width = 2 if native else 8
    require(len(set(CELLS)) == 32 and (0, 0) not in CELLS, "cell schedule")
    return [(b, n, mode, CELLS[b*width:(b+1)*width]) for b, block in enumerate(order) for n, mode in block]


def check_reads(row):
    reads = row["reads"]
    require(len(reads) == row["poll_count"] > 0, "poll count")
    prev = row["sync_ns"]
    for i, (start, end, tested, duration, hit) in enumerate(reads):
        require(prev <= start <= end <= tested <= row["detected_ns"] and end-start == duration, "read clock")
        require(hit is (i == len(reads)-1), "first hit")
        prev = tested
    require(row["first_hit"] == reads[-1] and row["last_miss"] == (reads[-2] if len(reads)>1 else None), "bracket")


class Session(base["First"]):
    def move_once(self, p, mode, phase, index):
        box = v.region(self.grid, *p)
        self.move(*v.center(self.grid, *p))
        dwell = clock()
        time.sleep(.035)
        require(not self.has(p, "x") and not self.has(p, "o"), "occupied before input")
        offset = os.fstat(self.stderr.fileno()).st_size
        pre = a.snap_sched(self.proc.pid)
        reads = []
        t = clock()
        for event in (X.ButtonPress, X.ButtonRelease):
            xtest.fake_input(self.conn, event, detail=1)
        self.conn.sync()
        sync = clock()
        if phase in DELAYS:
            while True:
                start = clock()
                roi = self.pix(box)
                end = clock()
                hit = v.matches(roi, self.pal["x"])
                tested = clock()
                reads.append([start, end, tested, end-start, hit])
                if hit:
                    break
                if tested-t > 5_000_000_000:
                    a.write_json(self.out/"timeout.json", dict(input_ns=t, sync_ns=sync, reads=reads))
                    raise RuntimeError("ROI timeout")
                time.sleep(DELAYS[phase])
        else:
            v.wait_for(lambda: v.matches(self.pix(box), self.pal["x"]), "first X", 5)
        visible = clock()
        post = a.snap_sched(self.proc.pid)
        stop = os.fstat(self.stderr.fileno()).st_size
        self.away()
        frame = base["image"](self.out, f"first-{index}", self.pix())
        row = dict(index=index, position=p, box=box, before=pre, after=post, delta=a.sched_delta(pre, post),
                   hover_ns=dwell, input_ns=t, sync_ns=sync, detected_ns=visible,
                   frame=frame, log_offsets=[offset, stop])
        base["check_sched"](row)
        if phase == "timing":
            row["latency_ms"] = (visible-t)/1e6
        if reads:
            row.update(reads=reads, poll_count=len(reads), last_miss=reads[-2] if len(reads)>1 else None,
                       first_hit=reads[-1])
            check_reads(row)
        a.write_json(self.out/f"input-{index}.json", row)
        if mode == "TwoPlayers":
            self.require_board([p])
            self.click(*v.center(self.grid, 0, 0))
            self.away()
            v.wait_for(lambda: self.has((0, 0), "o"), "manual O", 5)
            self.require_board([p, (0, 0)])
        else:
            v.wait_for(lambda: v.counts(self.pix(), self.grid, self.pal) == {"x":1, "o":1}, "automatic O", 12)
        if index == -1:
            row["reply"] = base["image"](self.out, "mode-proof", self.pix())
        row["reset"] = self.reset(index)
        return row


def measure(phase, temp):
    root = OUT/phase
    root.mkdir()
    lanes = []
    report = dict(phase=phase, scope="DIAGNOSTIC_ONLY", head=git("HEAD"), run=os.environ["GITHUB_RUN_ID"],
                  attempt=os.environ["GITHUB_RUN_ATTEMPT"], lanes=lanes, status="INCOMPLETE")
    conn = display.Display()
    try:
        for block, name, mode, positions in plan(phase):
            path = f"{block}/{name}-{mode}"
            print(phase, path, flush=True)
            d = root/path
            binary = temp/name
            digest = a.digest(binary)
            if phase != "native":
                require(digest == PINS[name][-1], "frozen digest")
            else:
                require(digest == a.digest(OUT/name), "native digest")
            rows = []
            lane = dict(name=name, mode=mode, block=block, sha256=digest, rows=rows, status="INCOMPLETE")
            with Session(conn, binary, name, d) as s:
                try:
                    lane.update(initial=s.configure(mode), grid=s.grid, pid=s.proc.pid)
                    lane["warmup"] = s.move_once((7, 7), mode, "warmup", -1)
                    for i, p in enumerate(positions):
                        rows.append(s.move_once(p, mode, phase, i))
                        a.write_json(d/"lane.json", lane)
                    lane["status"] = "COMPLETE"
                except Exception as exc:
                    lane["error"] = repr(exc)
                    base["image"](d, "failure", s.pix())
                    raise
                finally:
                    a.write_json(d/"lane.json", lane)
            lanes.append(dict(path=path, sha256=a.digest(d/"lane.json"), stderr=a.digest(d/"stderr.txt")))
            a.write_json(root/"report.json", report)
        report["status"] = "OBSERVED"
    finally:
        conn.close()
        a.write_json(root/"report.json", report)


def instrument(app, crate, scratch, evidence):
    # Reuse the accepted private copy and wrapper. Time snapshot synchronization,
    # geometry construction and mark encoding separately from CPU raster calls.
    helper = runpy.run_path(str(Path(__file__).with_name("p011-first-build.py")))
    replace = helper["replace"]
    board = helper["board"]

    def extra(source):
        source = board(source)
        for kind, token in (("snapshot_sync", "state.sync(self);"), ("mark_encode", "mark(f,g.center(p),g.cell,side,c);")):
            source = replace(source, token, "let p11_clock=std::time::Instant::now();"+token+
                             'eprintln!("P11 '+kind+' {}",p11_clock.elapsed().as_nanos());')
        source = replace(source, "rebuilt=true;", "rebuilt=true; let build_clock=std::time::Instant::now();")
        token = '});\n            eprintln!("P11 piece_lookup'
        return replace(source, token, 'eprintln!("P11 geometry {}",build_clock.elapsed().as_nanos());\n            '+token)

    helper["main"].__globals__["board"] = extra
    sys.argv[1:] = list(map(str, (app, crate, scratch, evidence)))
    helper["main"]()
    for path in [app/"src/ui_board.rs", scratch/"renderer/src/lib.rs", scratch/"renderer/src/engine.rs"]:
        (evidence/path.name).write_bytes(path.read_bytes())


if __name__ == "__main__":
    action, *args = sys.argv[1:]
    if action == "prepare":
        prepare(Path(args[0]))
        for phase in ("timing", *DELAYS, "native"):
            a.write_json(OUT/(phase+"-plan.json"), plan(phase))
    elif action == "instrument":
        instrument(*map(Path, args))
    else:
        require(action in ("timing", "native", *DELAYS), "phase")
        measure(action, Path(args[0]))
