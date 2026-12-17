"""Summarize completed color-swapped games from depth-match.ps1."""
import csv
import math
import sys
from collections import defaultdict
from pathlib import Path


def summarize(path):
    games = defaultdict(list)
    with path.open(encoding="utf-16" if path.read_bytes()[:2] == b"\xff\xfe" else "utf-8-sig") as stream:
        for move in csv.DictReader(stream):
            games[move["opponent"], move["opening"], move["candidate_color"]].append(move)
    if not games or any(moves[-1]["result"] == "Playing" for moves in games.values()):
        raise ValueError("Wait for the tournament to complete")
    rows, losses = [], []
    for opponent in sorted({key[0] for key in games}):
        scores = []
        moves_by_role = defaultdict(list)
        for (other, opening, color), moves in games.items():
            if other != opponent:
                continue
            result = moves[-1]["result"]
            score = "draw" if result == "Draw" else "win" if result == f"Won({color})" else "loss"
            scores.append(score)
            if score == "loss":
                defense = next(turn for turn in reversed(moves) if turn["player"] == color)
                losses.append([opponent, opening, color, defense["ply"], defense["move"],
                               defense["depth"], defense["ms"], moves[-1]["move"]])
            for move in moves:
                moves_by_role["20ply" if move["player"] == color else other].append(move)
        for role, turns in moves_by_role.items():
            times = sorted(int(turn["ms"]) for turn in turns)
            depths = [int(turn["depth"]) for turn in turns if int(turn["depth"]) > 0]
            rows.append([opponent, role, len(scores), scores.count("win"), scores.count("draw"),
                         scores.count("loss"), len(times), times[math.ceil(.5*len(times))-1],
                         times[math.ceil(.95*len(times))-1], min(depths,default=0), max(depths,default=0),
                         sum(turn["missed_win_or_block"] == "true" for turn in turns)])
    for name, header, data in [
        ("summary", "opponent role games wins20 draws losses20 turns p50_ms p95_ms depth_min depth_max missed", rows),
        ("losses", "opponent opening candidate_color last_defense_ply last_defense_move depth ms winning_move", losses),
    ]:
        with path.with_name(name + ".csv").open("w", newline="", encoding="utf-8") as stream:
            writer = csv.writer(stream)
            writer.writerow(header.split())
            writer.writerows(data)


if __name__ == "__main__":
    summarize(Path(sys.argv[1]))
