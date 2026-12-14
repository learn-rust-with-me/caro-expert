#!/usr/bin/env python3
"""Independent P006.5 replay, fixed-suite regeneration, integrity and descriptive strength gates."""
import argparse
import collections
import csv
import hashlib
import json
import math
from pathlib import Path
import random
import statistics
import tempfile
import unittest

SEED = 6502026
N = 15
AREA = 225
BASE = "ac6feb398c1d3580d5f0801d4ef320e15ba10caf"
OPPONENTS = {"p0063": "445512883ae1f802afc6706aaaf061b095d5f08f",
             "p000": "174c920a1eb9321ef1a03da05cef7256d3232223"}
PINS = {
    "src/engine.rs": "9232adb759e11f45cf7f14b9d8b30aeae04d7b05",
    "examples/support/engine_p0063.rs": "e8fe59a6cd95a7895a3755736978e58b6d3d0dfe",
    "examples/support/engine_v02.rs": "14e9997f2b4b446eb57b77964a3ce697bbcce159",
    "src/board.rs": "0ae2d67fd24059df387801155d4df5136fa69e2d",
    "Cargo.lock": "f63d2ccd5e15fe72a0353f2d6d9ad4a217efd3e8",
    "examples/support/p0065_openings.csv": "9d3f2a63af70c4ccabede6d80182247cf36fd528",
    "examples/support/p0062_openings.csv": "c2fa2b8ad9a378ed25bfe67d2b0fe90b04fd56e9",
    "docs/evidence/p0062-ee023f6/games-0.csv": "27f0501f6ac56a9e939c9992efac82d07710278f",
    "docs/evidence/p0062-ee023f6/games-1.csv": "ad325bfcca6842cefe43cf3f249bf7664f659d96",
    "docs/evidence/p0062-ee023f6/games-2.csv": "42b22c35c11443691e9f6e33cb524fb5c407397e",
    "docs/evidence/p0062-ee023f6/games-3.csv": "f81101ee65887bf6717dc03e2ace4c8c9247f0e4",
}
PIN_FILES = {"engine_blob.txt": "src/engine.rs", "p0063_blob.txt": "examples/support/engine_p0063.rs",
             "p000_blob.txt": "examples/support/engine_v02.rs", "board_blob.txt": "src/board.rs",
             "lock_blob.txt": "Cargo.lock", "opening_blob.txt": "examples/support/p0065_openings.csv"}
FILES = set(PIN_FILES) | {"games.csv", "head.txt", "run.txt", "cpu.txt", "toolchain.txt"}
DIRS = ((0, 1), (1, 0), (1, 1), (1, -1))
LENGTHS = (4, 5, 6, 7, 8, 9, 4, 5, 6, 7)
STRATA = ("central-compact", "central-wide", "edge", "split-cluster")
FIELDS = ("pair", "candidate_side", "result", "plies", "opening_len", "game_wall_us", "moves",
          "wall_us", "engine_ms", "depth", "nodes", "qnodes", "tactical_nodes", "proof", "kind")

def need(ok, msg):
    if not ok:
        raise ValueError(msg)

def blob(path):
    b = path.read_bytes()
    return hashlib.sha1(f"blob {len(b)}\0".encode() + b).hexdigest()

def check_pins():
    for path, expected in PINS.items():
        need(blob(Path(path)) == expected, f"source pin mismatch: {path}")

def winner(cells, q, color):
    y, x = divmod(q, N)
    for dy, dx in DIRS:
        length = 1
        for sign in (-1, 1):
            for step in range(1, 5):
                yy, xx = y + dy * step * sign, x + dx * step * sign
                if not (0 <= yy < N and 0 <= xx < N) or cells[yy * N + xx] != color:
                    break
                length += 1
        if length >= 5:
            return True
    return False

def play(cells, q, color):
    need(0 <= q < AREA and cells[q] == 0, "illegal move")
    cells[q] = color
    if winner(cells, q, color):
        return "X" if color == 1 else "O"
    return "draw" if all(cells) else None

def replay(moves):
    cells = [0] * AREA
    terminal = None
    for i, q in enumerate(moves):
        need(terminal is None, "move after terminal")
        terminal = play(cells, q, 1 + i % 2)
    return cells, terminal

def immediate(cells, color):
    return {q for q in range(AREA) if not cells[q] and winner(cells, q, color)}

def canonical(moves):
    keys = []
    for mirror in (False, True):
        for rotation in range(4):
            colors = [[], []]
            for i, q in enumerate(moves):
                y, x = divmod(q, N)
                y, x = y - 7, x - 7
                if mirror:
                    x = -x
                for _ in range(rotation):
                    x, y = -y, x
                colors[i % 2].append((y + 7) * N + x + 7)
            keys.append(tuple(tuple(sorted(c)) for c in colors))
    return min(keys)

def read_openings(path):
    return [[int(x) for x in line.split(",")] for line in Path(path).read_text().splitlines() if line]

def nums(s):
    return [int(x) for x in s.split(";")] if s else []

def historical():
    keys = {canonical(m) for m in read_openings("examples/support/p0062_openings.csv")}
    count = 0
    for i in range(4):
        with Path(f"docs/evidence/p0062-ee023f6/games-{i}.csv").open(newline="") as f:
            f.readline()
            for row in csv.DictReader(f):
                m = nums(row["moves"])
                _, terminal = replay(m)
                need(terminal is not None, "historical game not terminal")
                count += 1
                keys.update(canonical(m[:n]) for n in range(4, min(9, len(m)) + 1))
    need(count == 40 and len(keys) == 153, "historical corpus coverage")
    return keys

def rect(a, b, c, d):
    return [r * N + s for r in range(a, b + 1) for s in range(c, d + 1)]

def regenerate(old):
    pools = [rect(5, 9, 5, 9), rect(3, 11, 3, 11), rect(0, 4, 4, 10),
             rect(2, 5, 2, 5) + rect(9, 12, 9, 12)]
    state = SEED
    def rng(n):
        nonlocal state
        state = (state * 1664525 + 1013904223) & 0xffffffff
        return state % n
    seen = set(old)
    result = []
    for g in range(4):
        for length in LENGTHS:
            for _ in range(10000):
                cells = [0] * AREA
                moves = []
                for j in range(length):
                    pool = pools[g] if g != 3 else pools[g][(j // 2 % 2) * 16:(j // 2 % 2 + 1) * 16]
                    available = [q for q in pool if not cells[q]]
                    q = 112 if j == 0 and g == 0 else available[rng(len(available))]
                    cells[q] = 1 + j % 2
                    moves.append(q)
                if any(winner(cells, q, 1 + i % 2) for i, q in enumerate(moves)):
                    continue
                if immediate(cells, 1) or immediate(cells, 2) or canonical(moves) in seen:
                    continue
                seen.add(canonical(moves))
                result.append(moves)
                break
            else:
                raise ValueError("opening rejection limit")
    return result

def validate_suite(openings, old):
    need(len(openings) == 40, "opening count")
    seen = set(old)
    for i, m in enumerate(openings):
        need(len(m) == LENGTHS[i % 10], "opening length/stratum")
        cells, terminal = replay(m)
        need(terminal is None and not immediate(cells, 1) and not immediate(cells, 2), "terminal/immediate-win opening")
        key = canonical(m)
        need(key not in seen, "D4 duplicate (new or historical)")
        seen.add(key)
    need(sum(len(m) % 2 == 0 for m in openings) == 20, "side-to-move balance")

def suite():
    check_pins()
    old = historical()
    openings = read_openings("examples/support/p0065_openings.csv")
    validate_suite(openings, old)
    need(openings == regenerate(old), "suite differs from preregistered generator")
    return openings

def verify_manifest(folder):
    need(folder.is_dir(), f"missing artifact {folder}")
    need({p.name for p in folder.iterdir()} == FILES | {"manifest.sha256"}, "unexpected/missing artifact files")
    names = set()
    for line in (folder / "manifest.sha256").read_text().splitlines():
        digest, name = line.split(maxsplit=1)
        name = name.lstrip("*")
        need(name in FILES and name not in names and len(digest) == 64, "manifest entry")
        need(hashlib.sha256((folder / name).read_bytes()).hexdigest() == digest, f"SHA-256 mismatch: {name}")
        names.add(name)
    need(names == FILES, "incomplete manifest")

def new_stats():
    return {"wall": [], "depth": collections.Counter(), "nodes": 0, "qnodes": 0, "tactical_nodes": 0,
            "positive_proof_claims": 0, "immediate_proof_verified": 0, "long_proof_claims_unverified": 0,
            "tactical_violations": [], "kind": collections.Counter(), "telemetry_turns": 0}

def audit_row(row, opening, opponent, stats, key):
    pair, color = key
    moves = nums(row["moves"])
    need(int(row["opening_len"]) == len(opening) and moves[:len(opening)] == opening, "opening mismatch")
    need(int(row["plies"]) == len(moves) and len(opening) < len(moves) <= AREA, "ply trace")
    traces = {k: row[k].split(";") for k in FIELDS[7:]}
    need(all(len(v) == len(moves) - len(opening) for v in traces.values()), "turn trace length")
    cells, terminal = replay(opening)
    total_wall = 0
    for j, q in enumerate(moves[len(opening):]):
        need(terminal is None and 0 <= q < AREA and cells[q] == 0, "illegal or post-terminal move")
        idx = len(opening) + j
        side = 1 + idx % 2
        ours = ("X" if side == 1 else "O") == color
        st = stats["candidate" if ours else "opponent"]
        wall, elapsed, depth, nodes = (int(traces[k][j]) for k in ("wall_us", "engine_ms", "depth", "nodes"))
        need(wall >= 0 and 0 <= elapsed * 1000 <= wall + 1000 and 0 <= depth <= 12 and nodes >= 0, "invalid timing/depth/nodes")
        total_wall += wall
        own, other = immediate(cells, side), immediate(cells, 3 - side)
        if (own and q not in own) or (not own and len(other) == 1 and q not in other):
            st["tactical_violations"].append({"pair": pair, "candidate_side": color, "ply": idx, "move": q})
        kind = traces["kind"][j]
        if ours or opponent == "p0063":
            qnodes, tactical, proof = (int(traces[k][j]) for k in ("qnodes", "tactical_nodes", "proof"))
            need(0 <= qnodes <= nodes and tactical >= 0, "node accounting")
            need(proof == 0 or (0 < proof <= 24 and proof % 2 == 1 and depth == 0), "proof/depth accounting")
            need(kind in ("Immediate", "VCF", "VCT", "PVS"), "search kind")
            need(kind not in ("VCF", "VCT") or proof > 0, "tactical kind without proof")
            if proof == 1:
                need(q in own, "false one-ply proof")
                st["immediate_proof_verified"] += 1
            if proof > 1:
                st["long_proof_claims_unverified"] += 1
            st["positive_proof_claims"] += proof > 0
            st["qnodes"] += qnodes
            st["tactical_nodes"] += tactical
            st["telemetry_turns"] += 1
        else:
            need(all(traces[k][j] == "-" for k in ("qnodes", "tactical_nodes", "proof")) and kind == "NA", "P000 unavailable telemetry fabricated")
        st["kind"][kind] += 1
        st["wall"].append(wall)
        st["depth"][depth] += 1
        st["nodes"] += nodes
        terminal = play(cells, q, side)
    need(int(row["game_wall_us"]) >= total_wall, "invalid total game wall")
    actual = "cap" if terminal is None else "draw" if terminal == "draw" else "win" if terminal == color else "loss"
    need(row["result"] == actual, "incorrect terminal result")
    return actual

def stats_out(st):
    values = sorted(st["wall"])
    need(bool(values), "empty timing data")
    out = {k: v for k, v in st.items() if k != "wall"}
    out["timing"] = {"moves": len(values), "p50_ms": statistics.median(values) / 1000,
                     "p95_ms": values[math.ceil(.95 * len(values)) - 1] / 1000,
                     "p99_ms": values[math.ceil(.99 * len(values)) - 1] / 1000,
                     "max_ms": values[-1] / 1000, "over_2000_ms": sum(v > 2_000_000 for v in values)}
    if not st["telemetry_turns"]:
        for key in ("qnodes", "tactical_nodes", "positive_proof_claims", "immediate_proof_verified", "long_proof_claims_unverified"):
            out[key] = None
    return out

def count(rows):
    return {k: sum(v == k for v in rows) for k in ("win", "loss", "draw", "cap")}

def bootstrap(pairs):
    need(len(pairs) == 40, "paired sample count")
    rng = random.Random(SEED)
    groups = [pairs[i:i+10] for i in range(0, 40, 10)]
    samples = sorted(sum(rng.choice(g) for g in groups for _ in range(10)) / 40 for _ in range(10000))
    return [samples[249], samples[9749]]

def verify(args):
    openings = suite()
    expected_dirs = {f"p0065-games-{opp}-{s}-a{args.attempt}" for opp in OPPONENTS for s in range(8)}
    need({p.name for p in args.root.iterdir()} == expected_dirs, "missing/extra shards or mixed attempts")
    summary = {"head": args.sha, "run_id": args.run, "attempt": args.attempt, "candidate_source": BASE,
               "opening_blob": PINS["examples/support/p0065_openings.csv"], "seed": SEED, "openings": 40,
               "historical_keys_excluded": 153, "games_expected": 160, "matchups": {},
               "strength_note": "predeclared descriptive stratified paired bootstrap; finite synthetic suite; not Elo",
               "promotion": "NOT_ACCEPTED_PHYSICAL_UAT_REQUIRED"}
    for opp, opp_sha in OPPONENTS.items():
        rows = {}
        stats = {k: new_stats() for k in ("candidate", "opponent")}
        for shard in range(8):
            folder = args.root / f"p0065-games-{opp}-{shard}-a{args.attempt}"
            verify_manifest(folder)
            for name, path in PIN_FILES.items():
                need((folder / name).read_text().strip() == PINS[path], f"pin mismatch {name}")
            need((folder / "head.txt").read_text().strip() == args.sha, "head mismatch")
            need((folder / "run.txt").read_text().strip() == f"{args.run}:{args.attempt}", "run/attempt mismatch")
            for name in ("cpu.txt", "toolchain.txt"):
                need(bool((folder / name).read_text().strip()), f"missing {name}")
            with (folder / "games.csv").open(newline="") as f:
                line = f.readline().strip().split(",")
                need(line[0] == "meta" and len(line) == 10, "missing metadata")
                meta = dict(kv.split("=", 1) for kv in line[1:])
                need(meta == {"head": args.sha, "candidate": BASE, "opponent": opp, "opponent_sha": opp_sha,
                              "seed": str(SEED), "shard": str(shard), "budget_ms": "1700", "max_plies": "225",
                              "mode": "single"}, "metadata mismatch")
                reader = csv.DictReader(f)
                need(tuple(reader.fieldnames or ()) == FIELDS, "unexpected CSV schema")
                data = list(reader)
            need(len(data) == 10, "incomplete shard")
            for i, row in enumerate(data):
                need(None not in row and all(v is not None for v in row.values()), "malformed CSV")
                pair, color = int(row["pair"]), row["candidate_side"]
                ep = shard * 5 + 1 + i // 2
                ec = (("X", "O") if ep % 2 else ("O", "X"))[i % 2]
                key = pair, color
                need(key == (ep, ec) and key not in rows, "pair/order/color mismatch")
                rows[key] = audit_row(row, openings[pair - 1], opp, stats, key)
        need(len(rows) == 80, "missing games")
        counts = count(rows.values())
        report = {"opponent_sha": opp_sha, "games_replayed": len(rows), "counts": counts,
                  "by_color": {c: count(v for (p, s), v in rows.items() if s == c) for c in ("X", "O")},
                  "by_stratum": {name: count(v for (p, s), v in rows.items() if (p-1)//10 == i) for i, name in enumerate(STRATA)},
                  "candidate": stats_out(stats["candidate"]), "opponent": stats_out(stats["opponent"]),
                  "losses": [{"pair": p, "candidate_side": s} for (p, s), v in sorted(rows.items()) if v == "loss"]}
        report["latency_gate"] = "PASS" if all(not st["timing"]["over_2000_ms"] for st in (report["candidate"], report["opponent"])) else "FAIL"
        report["tactical_gate"] = "PASS" if not report["candidate"]["tactical_violations"] else "FAIL"
        report["score"] = None
        report["paired_bootstrap_95_interval"] = None
        report["strength_gate"] = "NOT_ESTABLISHED"
        if not counts["cap"]:
            weights = {"win": 1, "loss": 0, "draw": .5}
            pair_scores = [(weights[rows[p, "X"]] + weights[rows[p, "O"]]) / 2 for p in range(1, 41)]
            score = sum(pair_scores) / 40
            interval = bootstrap(pair_scores)
            report.update({"pair_scores": pair_scores, "score": score, "paired_bootstrap_95_interval": interval})
            ok = (score >= .50 and interval[0] >= .45) if opp == "p0063" else interval[0] > .50
            if ok:
                report["strength_gate"] = "PASS"
        summary["matchups"][opp] = report
    summary["games_replayed"] = sum(r["games_replayed"] for r in summary["matchups"].values())
    summary["execution_gate"] = "PASS" if all(not r["counts"]["cap"] and r["latency_gate"] == r["tactical_gate"] == "PASS"
                                                  for r in summary["matchups"].values()) else "FAIL"
    summary["strength_gate"] = "PASS" if summary["execution_gate"] == "PASS" and all(r["strength_gate"] == "PASS" for r in summary["matchups"].values()) else "NOT_ESTABLISHED"
    return summary

class Regression(unittest.TestCase):
    def test_suite(self):
        self.assertEqual(len(suite()), 40)
    def test_symmetry_and_historical_rejection(self):
        a = [112, 113, 97, 98]
        self.assertEqual(canonical(a), canonical([112, 127, 113, 128]))
        self.assertNotEqual(canonical(a), canonical([113, 112, 98, 97]))
        openings = suite()
        with self.assertRaises(ValueError):
            validate_suite(openings, {canonical(openings[0])})
        duplicate = [list(m) for m in openings]
        duplicate[6] = duplicate[0]
        with self.assertRaises(ValueError):
            validate_suite(duplicate, set())
    def test_illegal_and_post_terminal(self):
        with self.assertRaises(ValueError):
            replay([0, 0])
        with self.assertRaises(ValueError):
            replay([225])
        with self.assertRaises(ValueError):
            replay([0, 15, 1, 16, 2, 17, 3, 18, 4, 19])
    def test_manifest_detects_corruption(self):
        with tempfile.TemporaryDirectory() as d:
            folder = Path(d)
            for name in FILES:
                (folder / name).write_bytes(b"test")
            (folder / "manifest.sha256").write_text("".join(f"{hashlib.sha256(b'test').hexdigest()}  {n}\n" for n in sorted(FILES)))
            verify_manifest(folder)
            (folder / "games.csv").write_bytes(b"corrupt")
            with self.assertRaises(ValueError):
                verify_manifest(folder)
    def test_bootstrap_pairs(self):
        self.assertEqual(bootstrap([.5] * 40), [.5, .5])
        self.assertEqual(bootstrap([1.] * 40), [1., 1.])

def main():
    p = argparse.ArgumentParser()
    p.add_argument("--self-test", action="store_true")
    p.add_argument("--check-suite", action="store_true")
    p.add_argument("--root", type=Path)
    p.add_argument("--sha")
    p.add_argument("--run")
    p.add_argument("--attempt")
    p.add_argument("--output", type=Path)
    args = p.parse_args()
    if args.self_test:
        result = unittest.TextTestRunner(verbosity=2).run(unittest.defaultTestLoader.loadTestsFromTestCase(Regression))
        raise SystemExit(0 if result.wasSuccessful() else 1)
    if args.check_suite:
        print(f"validated {len(suite())} deterministic openings; 153 historical D4 keys excluded")
        return
    need(all((args.root, args.sha, args.run, args.attempt, args.output)), "missing arguments")
    result = verify(args)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    content = json.dumps(result, indent=2, sort_keys=True) + "\n"
    args.output.write_text(content, encoding="utf-8")
    print(content)

if __name__ == "__main__":
    main()
