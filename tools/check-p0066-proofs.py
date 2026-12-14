"""Extra defense certificate checks for the archived f4d55aa run. Run from repo root."""
import csv
import hashlib
import json
import pathlib
import runpy
from collections import Counter
from functools import lru_cache

ref = runpy.run_path("tools/verify-p0066.py")
holes, play, win3, need = (ref[k] for k in ("holes", "play", "win3", "need"))
directory = pathlib.Path("docs/evidence/p0066-f4d55aa")


@lru_cache(None)
def proves(board, attacker, move, bound):
    after = list(board)
    if play(after, move, attacker):
        return True
    position = tuple(after)
    defender = 3 - attacker
    if bound == 1 or holes(position, defender) or 0 not in position:
        return False
    targets = holes(position, attacker)
    if len(targets) >= 2:
        return True
    if bound == 3:
        return False
    # With a single immediate target, every non-block permits a win in one.
    replies = targets or [i for i, v in enumerate(position) if not v]
    for reply in replies:
        child = list(position)
        if play(child, reply, defender) or not win3(tuple(child), attacker):
            return False
    return True


def main():
    cases = ref["corpus"]()
    review = json.loads((directory / "independent.json").read_text())
    distribution = Counter()
    seen = set()
    for shard in range(8):
        name = f"p0066-replay-{shard}-a1"
        artifact = next(a for a in review["artifacts"] if a["name"] == name)
        digest = next(line.split()[0] for line in artifact["files"] if line.endswith("replay.csv"))
        path = directory / f"replay-{shard}.csv"
        need(hashlib.sha256(path.read_bytes()).hexdigest() == digest, "trace digest")
        with path.open() as stream:
            next(stream)
            for row in csv.DictReader(stream):
                i, t = int(row["case"]), int(row["trial"])
                need(i % 8 == shard and (i, t) not in seen, "trial identity")
                seen.add((i, t))
                board, side = cases[i][-2:]
                root = ref["nums"](row["root_before"])
                probes = list(filter(None, row["defense"].split(";")))
                need(tuple(int(p.split("@")[0]) for p in probes) == root, "root coverage")
                for probe in probes:
                    q, data = probe.split("@")
                    _, _, stop, move, length = ref["probe"](data)
                    if stop != "proof":
                        continue
                    bound = int(length)
                    distribution[bound] += 1
                    if bound > 5:
                        continue
                    child = list(board)
                    need(not play(child, int(q), side), "terminal root")
                    need(proves(tuple(child), 3-side, int(move), bound), f"case {i}/{t} {probe}")
    need(seen == {(i, t) for i in range(1353) for t in range(2)}, "coverage")
    need(distribution == {1:290, 3:11296, 5:1334, 7:740, 9:788}, "distribution")
    print("12920 short certificates verified, 1528 longer certificates unverified")


if __name__ == "__main__":
    main()
