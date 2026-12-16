"""Validate original sibling ZIPs, including the first static replay's notice/feature run."""
import io
import json
import os
from pathlib import Path
from runpy import run_path
import subprocess
import time

base = Path(__file__).resolve().parent
checks = run_path(str(base / "p010-static.py"))
check, unzip = checks["check"], checks["unzip"]
notice = run_path(str(base / "p010-notices.py"))
repo = os.environ["GITHUB_REPOSITORY"]
head = os.environ["GITHUB_SHA"]
prior = "bd497f23422071318ff7dc113ab72381339194e8"


def get(endpoint, raw=False):
    payload = subprocess.check_output(["gh", "api", "repos/" + repo + "/actions/" + endpoint])
    return payload if raw else json.loads(payload)


def inspect(sha, fixed=None):
    query = "workflows/p010-notices.yml/runs?event=push&head_sha=" + sha
    for i in range(48):
        runs = get(query)["workflow_runs"]
        check(len(runs) <= 1, "ambiguous sibling")
        if runs and runs[0]["status"] == "completed":
            break
        time.sleep(8)
    else:
        raise ValueError("missing or incomplete sibling")
    run = runs[0]
    check(run["run_attempt"] == 1 and run["head_sha"] == sha and
          run["conclusion"] == "success" and (fixed is None or run["id"] == fixed), "run")
    artifacts = get("runs/%d/artifacts" % run["id"])
    expected = {"p0103-notice-evidence", "p0103-features-windows-x64", "p0103-features-linux-x64"}
    check(artifacts["total_count"] == 3 and {a["name"] for a in artifacts["artifacts"]} == expected, "scope")
    for a in artifacts["artifacts"]:
        raw = get("artifacts/%d/zip" % a["id"], True)
        check(len(raw) == a["size_in_bytes"] and not a["expired"], "zip size")
        files = unzip(raw, a["digest"].removeprefix("sha256:"))
        if "notice-index.json" in files:
            report = json.loads(files["notice-index.json"])
            check(len(report["rows"]) == 274 and a["name"] == "p0103-notice-evidence", "notice")
            count = 0
            for row in report["rows"]:
                for blob in [row["manifest"], *row["legal_text_candidates"]]:
                    check(checks["sha"](files[blob["blob"]]) == blob["sha256"], "notice content")
                    count += 1
            check(count == 274 + 472 and json.loads(files["workflow-audit.json"])["mutable_refs"] == 0, "archive")
        else:
            report = json.loads(files["feature-reachability.json"])
            check(a["name"] == "p0103-features-" + report["platform"], "graph platform")
            for scope in ("normal", "normal_build", "normal_build_dev"):
                table = notice["parse_tree"](files[scope + "-tree.txt"].decode())
                check(len(table) == report["graph_sizes"][scope] and
                      ("lru", "0.16.4") not in table and ("ttf-parser", "0.25.1") in table, "graph")
        check(report["audit_head"] == sha and report["distribution"] == "BLOCKED" and
              report["lock_sha256"] == checks["security"]["p009"].LOCK, "head")
        print("sibling", run["id"], sha, a["id"], a["name"], a["digest"], len(files), "CRC PASS")


if __name__ == "__main__":
    inspect(prior, 49710217251)
    inspect("ec9c87345eff768ff6db78df4e96f69779058ebc", 49715216379)
    if os.environ.get("CHECK_CURRENT") == "true":
        inspect(head)
