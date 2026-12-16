#!/usr/bin/env python3
"""P010.2 audit original bytes and frozen lock; never launch or grant clearance."""
import argparse
from collections import Counter
import datetime
import hashlib
import importlib.util
import json
from pathlib import Path
import re
import subprocess
import sys
import tomllib

ROOT = Path(__file__).resolve().parent.parent
DB = "e6a4960f44887d97ef7978baf51dbfcb12c89ef2"
REGISTRY = "registry+https://github.com/rust-lang/crates.io-index"
spec = importlib.util.spec_from_file_location("inventory", Path(__file__).with_name("p010-inventory.py"))
inventory = importlib.util.module_from_spec(spec)
spec.loader.exec_module(inventory)
p009 = inventory.p009


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def git(*args):
    return subprocess.check_output(["git", "-C", str(ROOT), *args])


def put(out, name, value):
    (out / name).write_text(json.dumps(value, indent=2, sort_keys=True) + "\n", encoding="utf-8")


def frozen_lock():
    for name, expected in p009.SOURCES.items():
        raw = git("show", "HEAD:" + name)
        require(sha(raw) == expected and (ROOT / name).read_bytes() == raw,
                "frozen source/checkout mismatch: " + name)
    lock = tomllib.loads((ROOT / "Cargo.lock").read_text(encoding="utf-8"))["package"]
    ids = {inventory.identity(p) for p in lock}
    require(len(lock) == len(ids) == 371, "lock identity count/duplicate mismatch")
    root = [p for p in lock if p.get("source") is None]
    require(len(root) == 1 and inventory.identity(root[0]) == ("caro-iced", "0.2.0", None),
            "unexpected local source")
    registry = [p for p in lock if p.get("source") is not None]
    require(len(registry) == 370 and all(p["source"] == REGISTRY and
            re.fullmatch(r"[0-9a-f]{64}", p.get("checksum", "")) for p in registry),
            "unexpected registry or checksum")
    return lock


def archive_checks(lock, cache):
    rows = []
    for p in lock:
        if not p.get("source"):
            continue
        filename = p["name"] + "-" + p["version"] + ".crate"
        candidates = sorted(cache.glob("*/" + filename))
        actual = [sha(x.read_bytes()) for x in candidates if x.is_file()]
        status = ("MATCH" if len(actual) == 1 and actual[0] == p["checksum"] else
                  "MISSING" if not actual else "MISMATCH_OR_AMBIGUOUS")
        rows.append({"name":p["name"], "version":p["version"], "source":p["source"],
                     "expected_sha256":p["checksum"], "archive_sha256":actual, "status":status})
    return rows


def scan_workflows():
    workflows = []
    for path in sorted((ROOT / ".github/workflows").glob("*")):
        if path.suffix not in (".yml", ".yaml") or not path.is_file():
            continue
        lines = path.read_text(encoding="utf-8").splitlines()
        actions = []
        for n, line in enumerate(lines, 1):
            m = re.match(r"^\s*(?:-\s*)?uses:\s*['\"]?([^'\"#\s]+)", line)
            if m:
                action = m.group(1)
                pinned = bool(re.fullmatch(r"[^@]+@[0-9a-fA-F]{40}", action))
                actions.append({"line":n, "uses":action, "immutable_git_ref":pinned})
        workflows.append({"path":str(path.relative_to(ROOT)), "sha256":sha(path.read_bytes()),
                          "uses":actions,
                          "permissions_lines":[{"line":n,"text":line.strip()} for n,line in enumerate(lines,1)
                                                if re.match(r"^\s*permissions:",line)],
                          "checkout_credential_disable_lines":[n for n,line in enumerate(lines,1)
                                                                if re.match(r"^\s*persist-credentials:\s*false\b",line)],
                          "runner_lines":[line.strip() for line in lines if re.match(r"^\s*runs-on:",line)],
                          "scope":"line-based static inventory; not a complete trust or YAML semantic proof"})
    return workflows


def inspect_native(platform, pin, files, out):
    # Never execute either accepted binary (including via ldd).
    binary = out / ("inspect-" + pin["binary"])
    binary.write_bytes(files[pin["binary"]])
    def inspect(name, command):
        content = subprocess.check_output(command, text=True, stderr=subprocess.STDOUT)
        (out / (platform + "-" + name + ".txt")).write_text(content, encoding="utf-8")
        return content
    try:
        if platform == "windows-x64":
            header = inspect("pe", ["objdump", "-p", str(binary)])
            imports = sorted(set(x.lower() for x in re.findall(r"DLL Name:\s*(\S+)", header)))
            require(imports, "PE import enumeration empty")
            return {"platform":platform, "binary_sha256":pin["binary_sha"], "direct_imports":imports,
                    "delay_import_directory":next((x.strip() for x in header.splitlines() if "Delay Import Directory" in x), None),
                    "certificate_directory":next((x.strip() for x in header.splitlines() if "Security Directory" in x), None),
                    "runtime_dependency_closure":"NOT_RUN"}
        dynamic = inspect("dynamic", ["readelf", "-d", str(binary)])
        versions = inspect("versions", ["readelf", "-V", str(binary)])
        headers = inspect("headers", ["readelf", "-l", "-h", str(binary)])
        deps = sorted(set(re.findall(r"Shared library: \[([^\]]+)\]", dynamic)))
        require(deps, "ELF needed enumeration empty")
        glibc = sorted(set(re.findall(r"GLIBC_[0-9]+(?:\.[0-9]+)+", versions)),
                       key=lambda x:tuple(map(int,x.split("_")[1].split("."))))
        return {"platform":platform, "binary_sha256":pin["binary_sha"], "dt_needed":deps,
                "glibc_versions":glibc, "highest_glibc":glibc[-1] if glibc else None,
                "interpreter":next((x.strip() for x in headers.splitlines() if "Requesting program interpreter" in x), None),
                "runtime_dependency_closure":"NOT_RUN"}
    finally:
        binary.unlink(missing_ok=True)


def validate_scan(report, rc, db_head, lock_count):
    require(db_head == DB, "RustSec database HEAD mismatch")
    require(rc in (0,1), "scanner execution error")
    require(report["lockfile"]["dependency-count"] == lock_count, "scan coverage mismatch")
    settings = report["settings"]
    require(settings["ignore"] == [] and settings["target_arch"] == [] and
            settings["target_os"] == [] and settings["severity"] is None,
            "filtered scan/ignored advisory")
    classes = settings["informational_warnings"]
    require(isinstance(classes, list) and sorted(classes) == ["notice", "unmaintained", "unsound"],
            "partial or invalid informational coverage")
    database = report["database"]
    require(database["advisory-count"] > 0 and database["last-commit"] in (None, DB),
            "empty or inconsistent advisory database")
    # --no-fetch opens the on-disk DB, so last-commit may be null in RustSec JSON;
    # independently record the verified git HEAD in the evidence.
    vulns = report["vulnerabilities"]
    require(vulns["count"] == len(vulns["list"]) and vulns["found"] == bool(vulns["list"]),
            "inconsistent vulnerability count")
    require(isinstance(report["warnings"], dict) and all(isinstance(v,list) for v in report["warnings"].values()),
            "invalid warnings")
    warnings = {k:len(v) for k,v in report["warnings"].items()}
    require(rc == 1 or not vulns["found"], "vulnerabilities with zero exit")
    return {"scan_execution":"COMPLETED", "database_commit":DB,
            "advisory_count":database["advisory-count"], "lock_identities":lock_count,
            "affected_advisory_entries":vulns["count"], "informational_warning_entries":warnings,
            "exit_code":rc,
            "advisory_disposition":"REVIEW_REQUIRED" if vulns["found"] or any(warnings.values()) or rc
                                   else "NO_KNOWN_ADVISORIES_IN_PINNED_SNAPSHOT",
            "yanked_registry_check":"UNVERIFIED_SEPARATELY", "distribution":"BLOCKED"}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=["static", "provenance", "scan"])
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--windows", type=Path)
    parser.add_argument("--linux", type=Path)
    parser.add_argument("--cache", type=Path)
    parser.add_argument("--db", type=Path)
    args = parser.parse_args()
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    lock = frozen_lock()
    if args.mode == "static":
        report = inventory.collect(args.windows, args.linux, {inventory.identity(p) for p in lock})
        put(out, "inventory-recheck.json", report)
        native = []
        for path in (args.windows, args.linux):
            platform,pin,files = p009.verified_package(path)
            native.append(inspect_native(platform,pin,files,out))
        put(out, "native-runtime.json", {"binaries":native, "actual_runtime":"DEFERRED",
                                        "dynamically_loaded_and_transitive_libraries":"UNVERIFIED"})
        workflows = scan_workflows()
        put(out, "ci-supply-chain.json", {"workflows":workflows,
             "mutable_external_action_refs":sum(not a["immutable_git_ref"] for w in workflows for a in w["uses"]),
             "runner_toolchain_OS_package_resolution":"NOT_HERMETIC",
             "build_attestation":"NOT_ESTABLISHED","distribution":"BLOCKED"})
        print("Original package static inspection complete; no runtime execution")
    elif args.mode == "provenance":
        rows = archive_checks(lock,args.cache)
        counts = dict(Counter(r["status"] for r in rows))
        put(out, "crate-provenance.json", {"lock_identities":len(lock), "registry_count":len(rows),
             "counts":counts,"rows":rows,"local_root":"FROZEN_GIT_SOURCE",
             "scope":"fresh registry crate archives compared to lock; not publisher identity or historical build attestation"})
        print("Crate archive checks:",counts)
        require(counts == {"MATCH":370}, "crate provenance incomplete or mismatch")
    else:
        db_head = subprocess.check_output(["git","-C",str(args.db),"rev-parse","HEAD"],text=True).strip()
        report = json.loads((out / "rustsec.json").read_text(encoding="utf-8"))
        rc = int((out / "rustsec-exit.txt").read_text())
        summary = validate_scan(report,rc,db_head,len(lock))
        summary.update({"audit_head":git("rev-parse","HEAD").decode().strip(),
                        "utc":datetime.datetime.now(datetime.timezone.utc).isoformat(),
                        "lock_sha256":p009.LOCK,
                        "scanner":(out/"scanner-version.txt").read_text().strip()})
        put(out,"rustsec-disposition.json",summary)
        print(json.dumps(summary,indent=2))


if __name__ == "__main__":
    main()
