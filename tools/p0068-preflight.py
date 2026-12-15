#!/usr/bin/env python3
"""P006.8 staged smoke and perf availability check; NOT calibration acceptance."""
import csv
import json
import pathlib
import subprocess
import sys

native, symbol, out = sys.argv[1:]
out = pathlib.Path(out)
out.mkdir(parents=True, exist_ok=True)

def listing(binary):
    data = subprocess.check_output([binary, "--list"], text=True)
    rows = list(csv.DictReader(data.splitlines()))
    assert [int(r["case"]) for r in rows] == list(range(1353))
    assert all(r["eligible"] in ("0", "1") for r in rows)
    eligible = [int(r["case"]) for r in rows if r["eligible"] == "1"]
    assert len(eligible) == 1022
    return eligible

ids = listing(native)
assert ids == listing(symbol)
selected = [next(i for i in ids if i % 8 == shard) for shard in range(8)]
workers = {}
try:
    for name, binary in [("native", native), ("symbol", symbol)]:
        p = subprocess.Popen([binary, "--serve"], stdin=subprocess.PIPE,
                             stdout=subprocess.PIPE, text=True, bufsize=1)
        workers[name] = p
        assert p.stdout.readline().strip() == "ready"
    with (out / "smoke.csv").open("w", encoding="utf-8") as f:
        for case in selected:
            tuples = []
            for rep in range(3):
                order = ["native", "symbol"] if (case // 8 + rep) % 2 == 0 else ["symbol", "native"]
                for name in order:
                    p = workers[name]
                    p.stdin.write(f"fixed {case}\n")
                    p.stdin.flush()
                    fields = p.stdout.readline().strip().split(",")
                    assert len(fields) == 7 and fields[:2] == [str(case), "fixed"]
                    assert int(fields[-1]) > 0
                    tuples.append(fields[:6])
                    print(name, rep, *fields, sep=",", file=f, flush=True)
            assert all(t == tuples[0] for t in tuples), (case, "fixed tuple mismatch")
            for name in ["native", "symbol"] if (case // 8) % 2 == 0 else ["symbol", "native"]:
                p = workers[name]
                p.stdin.write(f"full {case}\n")
                p.stdin.flush()
                fields = p.stdout.readline().strip().split(",")
                assert len(fields) == 12 and fields[:2] == [str(case), "full"]
                print(name, 0, *fields, sep=",", file=f, flush=True)
                assert 0 < int(fields[9]) <= 2_000_000_000
                assert fields[10] in ("0", "1")
                assert (fields[10] == "0" and fields[11] == "-") or (fields[10] == "1" and fields[11] == "0")
    for p in workers.values():
        p.stdin.write("quit\n")
        p.stdin.flush()
        p.stdin.close()
        assert p.wait(timeout=15) == 0
finally:
    for p in workers.values():
        if p.poll() is None:
            p.kill()
            p.wait()
(out / "smoke.json").write_text(json.dumps({
    "status": "SMOKE_PASS_ONLY", "cases": selected, "fixed_pairs": 24,
    "full_calls": 16, "eligible_total": len(ids), "calibration": "PENDING",
    "attribution": "PENDING", "promotion": "PROHIBITED"
}, indent=2) + "\n", encoding="utf-8")
