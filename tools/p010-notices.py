#!/usr/bin/env python3
"""Collect actual locked crate legal-text candidates, not license clearance."""
import argparse
from collections import Counter
import csv
import hashlib
import importlib.util
import io
import json
from pathlib import Path, PurePosixPath
import posixpath
import re
import subprocess
import tarfile
import tomllib

spec = importlib.util.spec_from_file_location("security", Path(__file__).with_name("p010-security.py"))
security = importlib.util.module_from_spec(spec)
spec.loader.exec_module(security)
inventory, p009 = security.inventory, security.p009
MAX_LEGAL = 16 * 1024 * 1024
NOTICE_NAME = re.compile(r"^(?:licen[cs]e|copying|copyright|notice|unlicense|ofl|patents?|authors?|third[-_ .]?party|legal|exceptions?|licences?)(?:$|[._ -].*|s$)", re.I)
ISSUES = ("lru", "ttf-parser")
TARGETS = inventory.TARGETS
REGISTRY = security.REGISTRY


def require(condition, message):
    if not condition:
        raise ValueError(message)


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def put(path, value):
    path.write_text(json.dumps(value, indent=2, sort_keys=True) + "\n", encoding="utf-8")


def safe_path(name, prefix):
    # Read members directly; never extract a tar path or follow links.
    parts = name.split("/")
    require(not name.startswith("/") and "\\" not in name and all(p not in ("", ".", "..") for p in parts)
            and parts[0] == prefix, "unsafe archive member: " + name)
    return "/".join(parts[1:])


def legal_candidate(path):
    return any(NOTICE_NAME.match(part) for part in PurePosixPath(path).parts)


def obligations(expression):
    # Non-binding triage categories, NOT legal interpretation or branch selection.
    e = expression or ""
    tasks = {"REVIEW_ORIGINAL_TEXT_AND_COPYRIGHT", "REVIEW_BUNDLED_RESOURCE_AND_BINARY_SCOPE"}
    if re.search(r"\b(?:MIT|ISC|BSD-[23]-Clause|Zlib|BSL-1\.0)\b", e):
        tasks.add("ATTRIBUTION_AND_LICENSE_CONDITIONS_REVIEW")
    if "Apache-2.0" in e:
        tasks.add("APACHE_NOTICE_PATENT_AND_MODIFICATION_REVIEW")
    if "GPL-" in e or "LGPL-" in e or "AGPL-" in e:
        tasks.add("COPYLEFT_AND_SOURCE_OBLIGATION_REVIEW")
    if "Unicode-" in e or "CDLA-" in e:
        tasks.add("DATA_AND_UNICODE_TERMS_REVIEW")
    if "CC0-" in e or "Unlicense" in e:
        tasks.add("WAIVER_AND_FALLBACK_TERMS_REVIEW")
    if " OR " in e or "/" in e:
        tasks.add("ALTERNATIVE_SELECTION_UNRESOLVED")
    if " AND " in e:
        tasks.add("COMBINED_OBLIGATIONS_REVIEW")
    if " WITH " in e:
        tasks.add("EXCEPTION_SCOPE_REVIEW")
    if "/" in e:
        tasks.add("LEGACY_EXPRESSION_REVIEW")
    if not e:
        tasks.add("MISSING_DECLARATION")
    return sorted(tasks)


def scan_archive(raw, row, expected_checksum, store):
    require(sha(raw) == expected_checksum, "crate checksum mismatch: " + row["name"])
    prefix = row["name"] + "-" + row["version"]
    files, nonregular, notices, issues = {}, [], [], []
    with tarfile.open(fileobj=io.BytesIO(raw), mode="r:gz") as tar:
        for member in tar.getmembers():
            path = safe_path(member.name.rstrip("/") if member.isdir() else member.name, prefix)
            if not path:
                require(member.isdir(), "invalid archive root")
                continue
            require(path not in files, "duplicate crate archive path: " + path)
            files[path] = member
        def read_file(path):
            m = files[path]
            require(m.isfile() and m.size <= MAX_LEGAL, "not a bounded regular text candidate: " + path)
            with tar.extractfile(m) as f:
                content = f.read()
            require(len(content) == m.size, "truncated crate member: " + path)
            return content
        require("Cargo.toml" in files, "missing crate manifest: " + prefix)
        manifest = read_file("Cargo.toml")
        package = tomllib.loads(manifest.decode("utf-8"))["package"]
        require(package["name"] == row["name"] and str(package["version"]) == row["version"], "crate identity mismatch")
        declared_license = package.get("license")
        declared_file = package.get("license-file")
        # Cargo normalizes legacy slash expressions in some metadata APIs; preserve both
        # values and flag differences, never silently pick a license.
        if declared_license != row["license"]:
            issues.append("MANIFEST_LICENSE_DIFFERS_FROM_PACKAGED_METADATA")
        if bool(declared_file) != row["license_file_declared"]:
            issues.append("MANIFEST_LICENSE_FILE_FLAG_DIFFERS")
        explicit = None
        if declared_file:
            require(isinstance(declared_file, str), "invalid license-file type")
            candidate = posixpath.normpath(declared_file)
            if (not candidate.startswith(("/", "../")) and candidate not in ("..", ".")
                    and "\\" not in candidate and candidate in files):
                explicit = candidate
            else:
                issues.append("DECLARED_LICENSE_FILE_UNRESOLVED")
        for path, member in sorted(files.items()):
            if not (legal_candidate(path) or path == explicit):
                continue
            if member.isdir():
                continue
            if not member.isfile() or member.size > MAX_LEGAL:
                nonregular.append({"path":path, "type":"NONREGULAR_OR_OVERSIZE", "size":member.size})
                continue
            content = read_file(path)
            digest = sha(content)
            blob = store / digest
            if blob.exists():
                require(blob.read_bytes() == content, "content-store collision")
            else:
                blob.write_bytes(content)
            notices.append({"path":path,"sha256":digest,"size":len(content),"blob":"texts/"+digest,
                            "explicit_license_file":path==explicit,"nonempty":bool(content.strip())})
        if not notices or not any(n["nonempty"] for n in notices):
            issues.append("NO_NONEMPTY_NAMED_LEGAL_TEXT_FOUND")
        if explicit and not any(n["path"]==explicit and n["nonempty"] for n in notices):
            issues.append("DECLARED_LICENSE_FILE_NOT_CAPTURED")
        if nonregular:
            issues.append("NONREGULAR_OR_OVERSIZE_CANDIDATE_REVIEW")
        # Preserve the exact normalized Cargo.toml too, distinct from legal text.
        digest = sha(manifest)
        blob = store / digest
        if blob.exists():
            require(blob.read_bytes() == manifest, "content-store collision")
        else:
            blob.write_bytes(manifest)
        resources = sorted(path for path, member in files.items() if member.isfile() and
                           (PurePosixPath(path).suffix.lower() in {".ttf",".otf",".woff",".woff2",".a",".lib",".dll",".so",".dylib",".wasm"}
                            or any(x in {"assets","fonts","vendor","third_party","third-party"} for x in PurePosixPath(path).parts[:-1])))
    return {"name":row["name"],"version":row["version"],"source":row["source"],
            "platforms":row["platforms"],"crate_sha256":expected_checksum,"package_license":row["license"],
            "archive_manifest_license":declared_license,"archive_manifest_license_file":declared_file,
            "manifest":{"path":"Cargo.toml","sha256":digest,"size":len(manifest),"blob":"texts/"+digest},
            "legal_text_candidates":notices,"nonregular_or_oversize":nonregular,"resource_review_paths":resources,
            "evidence_flags":sorted(set(issues)),"obligation_review":obligations(row["license"]),
            "license_selection":"NOT_SELECTED","legal_clearance":"NOT_ESTABLISHED",
            "source_headers_and_embedded_resources":"REVIEW_REQUIRED"}


def verify_bundle(out, report):
    rows = report["rows"]
    require(len(rows) == 274 and len({inventory.identity(r) for r in rows}) == 274, "coverage mismatch")
    expected = set()
    for row in rows:
        require(row["legal_clearance"] == "NOT_ESTABLISHED" and row["license_selection"] == "NOT_SELECTED",
                "premature clearance")
        for record in [row["manifest"]] + row["legal_text_candidates"]:
            require(record["blob"] == "texts/" + record["sha256"] and re.fullmatch(r"[0-9a-f]{64}", record["sha256"]),
                    "invalid content address")
            raw = (out / record["blob"]).read_bytes()
            require(len(raw) == record["size"] and sha(raw) == record["sha256"], "notice bundle rehash mismatch")
            expected.add(record["sha256"])
    require(expected == {p.name for p in (out/"texts").iterdir()}, "unindexed text blob")
    return len(expected)


def collect(args):
    lock = security.frozen_lock()
    indexed = {inventory.identity(p):p for p in lock}
    inv = inventory.collect(args.windows, args.linux, set(indexed))
    report = {"schema":1,"audit_head":security.git("rev-parse","HEAD").decode().strip(),
              "app_head":p009.APP_HEAD,"package_head":p009.HEAD,"package_run":p009.RUN,"attempt":1,
              "lock_sha256":p009.LOCK,"distribution":"BLOCKED","root_license":"NOT_DECLARED",
              "scope":"locked registry archives, named legal text candidates and normalized manifests; not a legal clearance or complete resource/header inventory",
              "rows":[]}
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    store = out/"texts"
    store.mkdir(exist_ok=False)
    for row in inv["rows"]:
        if row["source"] is None:
            require(row["name"] == "caro-iced", "unexpected local package")
            continue
        p = indexed[inventory.identity(row)]
        require(p["source"] == REGISTRY, "unexpected registry")
        matches = [f for f in args.cache.glob("*/"+row["name"]+"-"+row["version"]+".crate") if f.is_file()]
        require(len(matches) == 1, "missing/ambiguous crate: "+row["name"])
        report["rows"].append(scan_archive(matches[0].read_bytes(),row,p["checksum"],store))
    report["unique_text_and_manifest_blobs"] = verify_bundle(out,report)
    report["coverage"] = {"identities":len(report["rows"]),
                          "with_nonempty_named_legal_text":sum(any(x["nonempty"] for x in r["legal_text_candidates"]) for r in report["rows"]),
                          "legal_text_file_memberships":sum(len(r["legal_text_candidates"]) for r in report["rows"]),
                          "review_flags":dict(Counter(f for r in report["rows"] for f in r["evidence_flags"])),
                          "resource_review_identities":sum(bool(r["resource_review_paths"]) for r in report["rows"])}
    # CSV is an indexed review matrix; raw expressions are never rewritten or resolved.
    with (out/"license-obligation-matrix.csv").open("w",encoding="utf-8",newline="") as f:
        writer = csv.writer(f)
        writer.writerow(["name","version","source","platforms","crate_sha256","package_license","archive_license",
                         "declared_license_file","legal_text_count","evidence_flags","obligation_review",
                         "license_selection","legal_clearance"])
        for r in report["rows"]:
            writer.writerow([r["name"],r["version"],r["source"],";".join(r["platforms"]),r["crate_sha256"],
                             r["package_license"],r["archive_manifest_license"],r["archive_manifest_license_file"],
                             len(r["legal_text_candidates"]),";".join(r["evidence_flags"]),";".join(r["obligation_review"]),
                             r["license_selection"],r["legal_clearance"]])
    put(out/"notice-index.json",report)
    (out/"README.txt").write_text("INTERNAL REVIEW ONLY; DISTRIBUTION BLOCKED.\n"
        "notice-index.json maps original archive paths to byte-identical SHA-256-addressed files in texts/.\n"
        "The CSV is a review queue, not a grant of rights. No OR branch is selected.\n"
        "Named text capture does not prove completeness; source headers, bundled assets, actual scope and missing notices require review.\n"
        "Project root license is not declared. No public release or application binary in this bundle.\n",encoding="utf-8")
    print(json.dumps(report["coverage"],sort_keys=True))
    print("Notice candidate bundle rehashed:",report["unique_text_and_manifest_blobs"],"unique blobs; distribution BLOCKED")


def cargo_text(args):
    result = subprocess.run(["cargo", "--color", "never", *args],capture_output=True,encoding="utf-8",errors="strict",check=False)
    require(result.returncode == 0, "cargo command failed: "+" ".join(args)+"\n"+result.stderr)
    return result.stdout, result.stderr


def parse_tree(raw):
    rows = {}
    # Cargo may color deduplication markers even when stdout is captured.
    # Strip only SGR formatting; unknown escape sequences fail closed.
    raw = re.sub(r"\x1b\[[0-?]*[ -/]*m", "", raw)
    require("\x1b" not in raw, "unsupported ANSI escape in cargo tree")
    for line in raw.splitlines():
        if not line.strip():
            continue
        package, sep, features = line.partition("|")
        require(sep == "|", "unexpected cargo tree format: "+line)
        m = re.match(r"^(\S+) v(\S+)(?:\s.*)?$", package)
        require(m is not None, "unexpected cargo package: "+package)
        clean = features.strip()
        clean = "" if clean == "(*)" else clean.removesuffix(" (*)").strip()
        tokens = [s for s in clean.split(",") if s]
        require(all(not re.search(r"\s|\(\*\)", s) for s in tokens), "invalid cargo feature token: "+clean)
        rows.setdefault((m.group(1),m.group(2)),set()).update(tokens)
    return rows


def features(args):
    lock = security.frozen_lock()
    platform,pin,files = p009.verified_package(args.original)
    require(args.platform == platform, "wrong original for feature analysis")
    target = TARGETS[platform]
    build = json.loads(files["BUILD.json"])
    rv = subprocess.check_output(["rustc","-Vv"],text=True).strip()
    cv = subprocess.check_output(["cargo","-V"],text=True).strip()
    require(rv == build["rustc"].strip() and cv == build["cargo"].strip(), "native toolchain differs from P008 builder")
    out = args.out.resolve()
    out.mkdir(parents=True,exist_ok=True)
    meta,stderr = cargo_text(["metadata","--locked","--offline","--format-version","1","--filter-platform",target])
    (out/"cargo-metadata.json").write_text(meta,encoding="utf-8")
    (out/"cargo-metadata.stderr.txt").write_text(stderr,encoding="utf-8")
    ids = {(r["name"],r["version"]) for r in lock}
    tables = {}
    findings = {}
    for scope,edges in (("normal","normal"),("normal_build","normal,build"),("normal_build_dev","normal,build,dev")):
        base = ["tree","--locked","--offline","--target",target,"--edges",edges,"--prefix","none","--format","{p}|{f}","--charset","ascii"]
        raw, stderr = cargo_text(base)
        (out/(scope+"-tree.txt")).write_text(raw,encoding="utf-8")
        (out/(scope+"-tree.stderr.txt")).write_text(stderr,encoding="utf-8")
        tables[scope] = parse_tree(raw)
        require(("caro-iced","0.2.0") in tables[scope] and set(tables[scope]) <= ids, "tree identity mismatch")
    for name,version in (("lru","0.16.4"),("ttf-parser","0.25.1")):
        k=(name,version)
        entry={"name":name,"version":version,"historical_binary_reachability":"NOT_ESTABLISHED",
               "compiled_or_called":"NOT_ESTABLISHED"}
        for scope,edges in (("normal","normal"),("normal_build","normal,build"),("normal_build_dev","normal,build,dev")):
            present = k in tables[scope]
            entry[scope]={"in_resolved_tree":present,"features":sorted(tables[scope].get(k,set()))}
            if present:
                raw, stderr = cargo_text(["tree","--locked","--offline","--target",target,"--edges",edges,"--invert",name+"@"+version,
                                          "--format","{p}|{f}","--charset","ascii"])
                (out/(name+"-"+scope+"-inverse.txt")).write_text(raw,encoding="utf-8")
                (out/(name+"-"+scope+"-inverse.stderr.txt")).write_text(stderr,encoding="utf-8")
        findings[name]=entry
    result={"schema":1,"audit_head":security.git("rev-parse","HEAD").decode().strip(),"platform":platform,
            "target":target,"original_sha256":pin["outer_sha"],"binary_sha256":pin["binary_sha"],
            "rustc":rv,"cargo":cv,"lock_sha256":p009.LOCK,"graph_sizes":{k:len(v) for k,v in tables.items()},
            "findings":findings,"scope":"native target Cargo resolution, default root features, normal/build/dev compared; not compiler/linker or runtime attestation",
            "advisory_disposition":"REVIEW_REQUIRED","distribution":"BLOCKED"}
    put(out/"feature-reachability.json",result)
    print(json.dumps(result,indent=2))


def workflow_audit(args):
    workflows = security.scan_workflows()
    mutable = [a for w in workflows for a in w["uses"] if not a["immutable_git_ref"]]
    plan = json.loads((security.ROOT/"docs/evidence/p0103-action-pins.json").read_text(encoding="utf-8"))
    require(len(plan["changes"])==58 and len({(r["path"],r["line"]) for r in plan["changes"]})==58,
            "action pin inventory mismatch")
    lookup = {(w["path"],a["line"]):a["uses"] for w in workflows for a in w["uses"]}
    require(all(lookup.get((r["path"],r["line"]))==r["pinned"] for r in plan["changes"]), "action pin replacement mismatch")
    require(not mutable, "mutable action refs remain")
    put(args.out/"workflow-audit.json",{"workflows":workflows,"references":sum(len(w["uses"]) for w in workflows),
        "mutable_refs":len(mutable),"replaced_refs":58,"historical_workflow_execution":"NOT_RUN",
        "scope":"static literal action ref audit; no upstream security attestation or hermetic runner claim"})
    print("58 historical mutable references replaced; zero mutable literal refs in current tree")


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode",choices=["collect","features","workflows","verify"])
    parser.add_argument("--out",type=Path,required=True)
    parser.add_argument("--windows",type=Path)
    parser.add_argument("--linux",type=Path)
    parser.add_argument("--cache",type=Path)
    parser.add_argument("--platform",choices=list(TARGETS))
    parser.add_argument("--original",type=Path)
    args=parser.parse_args()
    if args.mode=="collect":
        collect(args)
    elif args.mode=="features":
        features(args)
    elif args.mode=="workflows":
        args.out.mkdir(parents=True,exist_ok=True)
        workflow_audit(args)
    else:
        report=json.loads((args.out/"notice-index.json").read_text(encoding="utf-8"))
        print("Independent bundle read:",verify_bundle(args.out,report),"unique blobs")


if __name__=="__main__":
    main()
