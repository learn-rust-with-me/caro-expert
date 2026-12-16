#!/usr/bin/env python3
"""Independent CI replay/aggregation; not an application dependency."""
import argparse
import csv
import json
import math
import pathlib
import random
import statistics

BASELINE = "174c920a1eb9321ef1a03da05cef7256d3232223"
ENGINE_BLOB = "3e6a276195f3b17b0a9af903ffbed7831cfa8562"
BOARD_BLOB = "0ae2d67fd24059df387801155d4df5136fa69e2d"
BASELINE_BLOB = "14e9997f2b4b446eb57b77964a3ce697bbcce159"
LOCK_BLOB = "f63d2ccd5e15fe72a0353f2d6d9ad4a217efd3e8"
N = 15
AREA = N * N
DIRS = ((0, 1), (1, 0), (1, 1), (1, -1))


def need(condition, message):
    if not condition:
        raise ValueError(message)


def nums(s):
    return [] if not s else [int(x) for x in s.split(";")]


def winner(cells, p, color):
    r, c = divmod(p, N)
    for dr, dc in DIRS:
        count = 1
        for sign in (-1, 1):
            for k in range(1, 5):
                rr, cc = r + dr * k * sign, c + dc * k * sign
                if not (0 <= rr < N and 0 <= cc < N):
                    break
                if cells[rr * N + cc] != color:
                    break
                count += 1
        if count >= 5:
            return True
    return False


def replay(moves):
    cells = [0] * AREA
    result = None
    for i, p in enumerate(moves):
        need(result is None, "move after terminal result")
        need(0 <= p < AREA and cells[p] == 0, "illegal move")
        color = 1 + i % 2
        cells[p] = color
        if winner(cells, p, color):
            result = "X" if color == 1 else "O"
        elif i + 1 == AREA:
            result = "draw"
    return cells, result


def canonical(moves):
    keys = []
    for mirror in (False, True):
        for rotation in range(4):
            colors = [[], []]
            for i, p in enumerate(moves):
                y, x = divmod(p, N)
                y, x = y - 7, x - 7
                if mirror:
                    x = -x
                for _ in range(rotation):
                    x, y = -y, x
                colors[i % 2].append((y + 7) * N + x + 7)
            keys.append(tuple(tuple(sorted(c)) for c in colors))
    return min(keys)


def suite(path):
    openings = [[int(x) for x in line.split(",")] for line in path.read_text().splitlines() if line]
    need(len(openings) == 20, "opening count")
    unique = set()
    for moves in openings:
        need(len(moves) in (4, 6, 8), "opening size")
        cells, result = replay(moves)
        need(result is None, "terminal opening")
        need(not any(winner(cells, q, s) for q in range(AREA) if not cells[q] for s in (1, 2)),
             "opening already has an immediate win")
        key = canonical(moves)
        need(key not in unique, "duplicate under board symmetry")
        unique.add(key)
    return openings


def percentile(values, p):
    return sorted(values)[max(0, math.ceil(p * len(values)) - 1)] / 1000


def timing(values):
    need(bool(values), "empty timings")
    return {"moves": len(values), "p50_ms": statistics.median(values) / 1000,
            "p95_ms": percentile(values, .95), "p99_ms": percentile(values, .99),
            "max_ms": max(values) / 1000, "over_2000_ms": sum(x > 2_000_000 for x in values)}


def verify(args):
    openings = suite(args.openings)
    rows = {}
    c_times, b_times, c_depths = [], [], []
    proofs = 0
    for shard in range(4):
        folder = args.root / ("p0062-games-" + str(shard))
        expected = {"head.txt": args.sha, "engine_blob.txt": ENGINE_BLOB,
                    "board_blob.txt": BOARD_BLOB, "baseline_blob.txt": BASELINE_BLOB,
                    "lock_blob.txt": LOCK_BLOB}
        for file, value in expected.items():
            need((folder / file).read_text().strip() == value, f"mismatched {folder}/{file}")
        for file in ("cpu.txt", "toolchain.txt"):
            need(bool((folder / file).read_text().strip()), f"missing {file}")
        with (folder / "games.csv").open(newline="") as f:
            meta_line = f.readline().strip().split(",")
            need(meta_line[0] == "meta", "missing metadata")
            meta = dict(kv.split("=", 1) for kv in meta_line[1:])
            need(meta == {"baseline": BASELINE, "candidate": args.sha, "seed": "42",
                          "start_pair": str(shard * 5 + 1), "pairs": "5",
                          "budget_ms": "1700", "max_plies": "225", "mode": "single"},
                 f"unexpected metadata {meta}")
            data = list(csv.DictReader(f))
        need(len(data) == 10, f"incomplete shard {shard}")
        for i, row in enumerate(data):
            pair, color = int(row["pair"]), row["candidate_side"]
            expected_pair = shard * 5 + 1 + i // 2
            expected_color = ("X", "O")[i % 2] if expected_pair % 2 else ("O", "X")[i % 2]
            need((pair, color) == (expected_pair, expected_color), "pair order/color mismatch")
            key = pair, color
            need(key not in rows, "duplicate game")
            moves = nums(row["moves"])
            times = nums(row["move_wall_us"])
            opening = openings[pair - 1]
            need(int(row["opening_len"]) == len(opening) and moves[:len(opening)] == opening, "opening mismatch")
            need(int(row["plies"]) == len(moves) and len(times) == len(moves) - len(opening), "trace length")
            need(len(moves) <= AREA and len(times) > 0 and min(times) >= 0, "invalid trace")
            need(int(row["game_wall_us"]) >= sum(times), "invalid total time")
            need(int(row["candidate_nodes"]) >= 0 and int(row["baseline_nodes"]) >= 0, "invalid nodes")
            _, terminal = replay(moves)
            actual = "cap" if terminal is None else "draw" if terminal == "draw" else "win" if terminal == color else "loss"
            need(row["result"] == actual, f"incorrect result {key}")
            c_turns, b_turns = [], []
            for idx, us in enumerate(times, start=len(opening)):
                (c_turns if ("X" if idx % 2 == 0 else "O") == color else b_turns).append(us)
            depths, plys, other = nums(row["candidate_depths"]), nums(row["candidate_proofs"]), nums(row["baseline_depths"])
            need(len(depths) == len(plys) == len(c_turns) and len(other) == len(b_turns), "depth trace mismatch")
            need(all(0 <= d <= 12 for d in depths + other), "depth limit")
            need(all(0 <= p <= 24 and (p == 0 or d == 0) for d, p in zip(depths, plys)), "proof/depth limit")
            c_times.extend(c_turns); b_times.extend(b_turns); c_depths.extend(depths)
            proofs += sum(p > 0 for p in plys)
            rows[key] = {"result": actual, "plies": len(moves), "max_candidate_ms": max(c_turns, default=0) / 1000,
                         "max_baseline_ms": max(b_turns, default=0) / 1000}
    need(len(rows) == 40, "missing games")
    counts = {k: sum(row["result"] == k for row in rows.values()) for k in ("win", "loss", "draw", "cap")}
    out = {"candidate_sha": args.sha, "engine_source_blob": ENGINE_BLOB, "baseline_sha": BASELINE,
           "seed": 42, "pairs": 20, "games": 40, "distinct_openings_modulo_d4": 20,
           "replay_verified": len(rows), "counts": counts, "candidate_timing": timing(c_times),
           "baseline_timing": timing(b_times), "candidate_depth_counts": {str(d): c_depths.count(d) for d in sorted(set(c_depths))},
           "candidate_positive_proof_moves": proofs, "by_color": {},
           "losses": [{"pair": k[0], "side": k[1], **v} for k, v in sorted(rows.items()) if v["result"] == "loss"],
           "promotion": "NOT_ACCEPTED_PHYSICAL_UAT_REQUIRED"}
    for color in ("X", "O"):
        out["by_color"][color] = {k: sum(row["result"] == k for (p, s), row in rows.items() if s == color)
                                 for k in counts}
    if counts["cap"] == 0:
        score = {"win": 1, "loss": 0, "draw": .5}
        pairs = [(score[rows[p, "X"]["result"]] + score[rows[p, "O"]["result"]]) / 2 for p in range(1, 21)]
        rng = random.Random(42)
        boot = sorted(sum(rng.choice(pairs) for _ in pairs) / len(pairs) for _ in range(10000))
        out["pair_scores"] = pairs
        out["candidate_score"] = sum(pairs) / len(pairs)
        out["paired_bootstrap_95_interval"] = [boot[249], boot[9749]]
        out["strength_note"] = "descriptive paired bootstrap; finite opening suite, shared CI runner variation; not Elo"
    else:
        out["candidate_score"] = None
        out["strength_note"] = "censored games; no score"
    out["tournament_status"] = "COMPLETE" if not counts["cap"] else "CENSORED"
    out["candidate_wall_target"] = "PASS" if not out["candidate_timing"]["over_2000_ms"] else "FAIL"
    return out


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--root", type=pathlib.Path, required=True)
    parser.add_argument("--sha", required=True)
    parser.add_argument("--openings", type=pathlib.Path, default=pathlib.Path("examples/support/p0062_openings.csv"))
    parser.add_argument("--output", type=pathlib.Path, required=True)
    args = parser.parse_args()
    result = verify(args)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    text = json.dumps(result, indent=2, sort_keys=True)
    args.output.write_text(text + "\n", encoding="utf-8")
    print(text)
    need(result["tournament_status"] == "COMPLETE", "tournament incomplete")
    need(result["candidate_wall_target"] == "PASS", "candidate move exceeded 2 seconds")


if __name__ == "__main__":
    main()
