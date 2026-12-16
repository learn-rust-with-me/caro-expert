"""Generate candidate source and notice mappings from the locked ring crate, never select terms."""
import csv
from pathlib import Path
import hashlib
import json
import re
import sys
import tarfile

folder = Path(__file__).resolve().parent
source = Path(sys.argv[1])
digest = lambda b: hashlib.sha256(b).hexdigest()
if digest(source.read_bytes()) != "a4689e6c2294d81e88dc6261c768b63bc4fcdb852be6d1352498b114f61383b7":
    raise ValueError("expected locked ring 0.17.14")
with tarfile.open(source, "r:gz") as archive:
    entries = {m.name.split("/",1)[1]:archive.extractfile(m).read() for m in archive if m.isfile()}
native = json.loads((folder / "native.json").read_bytes())
sections = list(csv.DictReader((folder / "ring-sections.csv").read_text().splitlines()))
members = [("linux-x64", member) for member in native["object_scope"]["linux_members"]]
members += [("windows-x64", p) for p in sorted(entries) if "x86_64" in p and p.endswith("-nasm.o")]
if len(set(members)) != len(members) or len(members) != 41:
    raise ValueError("member scope")
writer = csv.writer(sys.stdout, lineterminator="\n")
writer.writerow(["platform","object","exec_sections","unique_whole","unique_fixed","mapping_basis",
                 "candidate_path","candidate_sha256","generator_path","generator_sha256",
                 "notice_path","notice_sha256","leading_credit","header_signal","legal_clearance"])
for platform, name in members:
    rows = [r for r in sections if r["member"] == name and r["platform"] == platform]
    key = re.sub(r"^[a-f0-9]{16}-", "", Path(name).stem)
    generator = ""
    if key.endswith(("-elf", "-nasm")):
        path = "pregenerated/" + key + (".S" if key.endswith("-elf") else ".asm")
        genkey = key.rsplit("-", 1)[0].replace("sha256-x86_64", "sha512-x86_64")
        generator, = (s for s in entries if s.endswith("/" + genkey + ".pl"))
        notice = generator
        basis = "PREGENERATED_BASENAME_AND_BUILD_SCRIPT"
    elif key.startswith("fiat_"):
        path = "third_party/fiat/asm/" + key + ".S"
        notice = "third_party/fiat/LICENSE"
        basis = "FIAT_SEPARATE_ASSEMBLY_PROBE"
    else:
        path, = (s for s in entries if s.startswith("crypto/") and s.endswith("/" + key + ".c"))
        notice = path
        basis = "UNIQUE_C_BASENAME_IN_CRATE"
    if platform == "windows-x64" and not all(r["member_sha256"] == digest(entries[name]) for r in rows):
        raise ValueError("COFF identity")
    header = entries[notice].decode()[:2000]
    credit = next((line[line.index("Copyright"):].strip(" */") for line in header.splitlines()
                   if "Copyright" in line), "REVIEW")
    signal = ("APACHE_2_REFERENCE" if "Apache License, Version 2.0" in header else
              "ISC_STYLE_NOTICE" if "Permission to use, copy" in header else "REVIEW")
    writer.writerow([platform, name, len(rows), sum(r["status"] == "UNIQUE_FULL_SPAN" for r in rows),
                     sum(r["relocation_review"] == "UNIQUE_FIXED_BYTES" for r in rows),
                     basis, path, digest(entries[path]), generator, digest(entries[generator]) if generator else "",
                     notice, digest(entries[notice]), credit, signal, "NOT_ESTABLISHED"])
