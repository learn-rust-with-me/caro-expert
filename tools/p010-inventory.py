#!/usr/bin/env python3
"""Inventory helpers imported by Python audit tools pending migration."""
from collections import Counter
import importlib.util
import json
from pathlib import Path

spec = importlib.util.spec_from_file_location("p009", Path(__file__).with_name("p009-operator.py"))
p009 = importlib.util.module_from_spec(spec)
spec.loader.exec_module(p009)
TARGETS = {"windows-x64": "x86_64-pc-windows-msvc", "linux-x64": "x86_64-unknown-linux-gnu"}
COUNTS = {"windows-x64": 223, "linux-x64": 268}


def require(condition, message):
    if not condition:
        raise ValueError(message)


def identity(row):
    return row["name"], row["version"], row.get("source")


def validate(data, platform, lock):
    require(data["schema"] == 1 and data["target"] == TARGETS[platform], "metadata schema/target mismatch")
    require(data["status"] == "METADATA_ONLY_NOT_LICENSE_CLEARANCE" and data["root_license_present"] is False, "metadata scope mismatch")
    result = {}
    for row in data["packages"]:
        require(set(row) == {"name", "version", "source", "license", "license_file_declared"}, "row schema mismatch")
        require(all(isinstance(row[k], str) and row[k] for k in ("name", "version")), "invalid package identity")
        require(row["source"] is None or isinstance(row["source"], str), "invalid package source")
        require(row["license"] is None or (isinstance(row["license"], str) and bool(row["license"].strip())), "invalid license metadata")
        require(type(row["license_file_declared"]) is bool, "invalid license file flag")
        k = identity(row)
        require(k in lock, "dependency identity not in frozen lock")
        require(k not in result, "duplicate dependency identity")
        result[k] = row
    require(len(result) == COUNTS[platform], "dependency count mismatch")
    return result


def flags(license_text):
    if license_text is None:
        return ["MISSING_LICENSE_METADATA"]
    rules = [("/", "LEGACY_SLASH_EXPRESSION"), (" AND ", "AND_EXPRESSION"),
             (" WITH ", "EXCEPTION_EXPRESSION"), ("GPL-", "GPL_ALTERNATIVE_OR_TERM_REVIEW"),
             ("Unicode", "UNICODE_NOTICE_REVIEW"), ("CDLA-", "CDLA_NOTICE_REVIEW")]
    return [label for term, label in rules if term in license_text]


def collect(windows, linux, lock):
    require(len(lock) == 371, "frozen lock count mismatch")
    tables = {}
    packages = []
    for expected, path in [("windows-x64", windows), ("linux-x64", linux)]:
        platform, pin, files = p009.verified_package(path)
        require(platform == expected, "unexpected package platform")
        tables[platform] = validate(json.loads(files["DEPENDENCIES.json"]), platform, lock)
        packages.append({"platform": platform, "artifact_id": pin["artifact_id"], "original_sha256": pin["outer_sha"]})
    w, l = tables["windows-x64"], tables["linux-x64"]
    common = w.keys() & l.keys()
    require(all(w[k] == l[k] for k in common), "cross-platform metadata conflict")
    union = w | l
    require(len(union) == 275, "union count mismatch")
    rows = []
    for k, row in sorted(union.items(), key=lambda item: (item[0][0], item[0][1], item[0][2] or "")):
        rows.append({**row, "platforms": [p for p, t in tables.items() if k in t],
                     "review_flags": flags(row["license"]), "notice_review": "NOT_RUN"})
    return {"schema": 1, "package_head": p009.HEAD, "app_head": p009.APP_HEAD,
            "package_run": p009.RUN, "attempt": 1, "packages": packages,
            "inventory_status": "VERIFIED_METADATA_ONLY", "distribution_status": "BLOCKED",
            "lock_identities": len(lock), "platform_counts": COUNTS, "union": len(union),
            "shared": len(common), "windows_only": len(w.keys() - l.keys()),
            "linux_only": len(l.keys() - w.keys()), "lock_only": len(lock - union.keys()),
            "license_expressions": dict(sorted(Counter(r["license"] or "<missing>" for r in rows).items())),
            "review_flags": dict(sorted(Counter(flag for r in rows for flag in r["review_flags"]).items())),
            "root_license": "NOT_DECLARED", "third_party_notice_review": "NOT_RUN",
            "advisory_scan": "NOT_RUN", "runtime_uat": "DEFERRED", "rows": rows}
