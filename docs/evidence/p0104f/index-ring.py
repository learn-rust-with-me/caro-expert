"""Create an internal ring review index from the exact crate without unpacking or running it."""
import csv
import hashlib
import json
from pathlib import Path
import re
import sys
import tarfile

path = Path(sys.argv[1])
reference = Path(__file__).resolve().parents[1] / "p0104e"
sha = lambda b: hashlib.sha256(b).hexdigest()
if sha(path.read_bytes()) != "a4689e6c2294d81e88dc6261c768b63bc4fcdb852be6d1352498b114f61383b7":
    raise ValueError("locked ring crate required")
with tarfile.open(path, "r:gz") as tf:
    data = {m.name.split("/", 1)[1]: tf.extractfile(m).read() for m in tf if m.isfile()}
mapping = list(csv.DictReader((reference / "ring-notices.csv").read_text(encoding="utf-8").splitlines()))
if len(mapping) != 41:
    raise ValueError("candidate manifest")
roles = {}
for r in mapping:
    for key in ("candidate", "generator", "notice"):
        p = r[key+"_path"]
        if not p:
            continue
        if sha(data[p]) != r[key+"_sha256"]:
            raise ValueError("candidate SHA")
        if key == "generator" and p.encode() not in data["build.rs"]:
            raise ValueError("generator absent from build script")
        roles.setdefault(p, set()).add(key)
for p in data:
    if p.endswith((".h", ".inl", ".inc")):
        roles.setdefault(p, set()).add("header_candidate")
    if Path(p).name.startswith(("LICENSE", "NOTICE")):
        roles.setdefault(p, set()).add("legal_text")
    if p in ("build.rs", "crypto/perlasm/x86_64-xlate.pl"):
        roles.setdefault(p, set()).add("build_input")

result = []
for p in sorted(roles):
    b = data[p]
    lines = b.decode("utf-8").splitlines()
    # Preserve all year-bearing credit lines and their original line numbers, not just the first.
    credits = [[i, s.strip(" \t/*#;@")] for i, s in enumerate(lines, 1)
               if re.search(r"(?i)(?:copyright|©).*?(?:19|20)\d\d", s)]
    references = [[i, s.strip()[:180]] for i, s in enumerate(lines, 1)
                  if re.match(r"^\s*(?:(?:#\s*|%)include\s+|\.include\s+)", s)]
    patterns = {"Apache-2.0": r"Apache License,? (?:Version )?2\.0|licenses/LICENSE-2\.0",
                "ISC-style": r"Permission to use, copy, modify",
                "MIT-style": r"Permission is hereby granted, free of charge",
                "BSD-style": r"Redistribution and use in source and binary forms",
                "third-party": r"third.party|third_party/|LICENSE-BoringSSL"}
    signals = [key for key, pat in patterns.items() if re.search(pat, "\n".join(lines), re.I)]
    result.append(dict(path=p, roles=sorted(roles[p]), sha256=sha(b), size=len(b), credit_lines=credits,
                       textual_signals=signals, include_directives=references))
print(json.dumps(dict(crate="ring-0.17.14", sha256=sha(path.read_bytes()),
                      scope="Review candidates only. Includes may be conditional. No linker or rights inference.",
                      legal_clearance="NOT_ESTABLISHED", files=result), indent=2, sort_keys=True))
