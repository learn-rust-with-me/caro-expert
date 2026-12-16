"""P010.4e. Compare native code sections to frozen P008 executables without loading them."""
import csv
from datetime import datetime, timezone
import hashlib
import io
import json
import os
from pathlib import Path
from runpy import run_path
from struct import unpack_from
import subprocess
import tarfile

base = run_path(str(Path(__file__).with_name("p010-static.py")))
check, sha, out = base["check"], base["sha"], base["out"]
PREVIOUS = "5b9ec4afbb98f08f2f655af1a040e8776d572914b4cb54fc820659cf1b82d51d"
RING = "a4689e6c2294d81e88dc6261c768b63bc4fcdb852be6d1352498b114f61383b7"


def chunk(data, offset, size):
    check(offset >= 0 and 0 < size <= len(data) - offset, "truncated section")
    return data[offset:offset+size]


def elf(data, image):
    check(data[:6] == b"\x7fELF\x02\x01" and unpack_from("<H", data, 18)[0] == 62, "ELF64 x86")
    check(unpack_from("<H", data, 16)[0] in ((2, 3) if image else (1,)), "ELF type")
    start, = unpack_from("<Q", data, 40)
    stride, count, strings = unpack_from("<3H", data, 58)
    check(stride == 64 and 0 < strings < count, "section table")
    table = [unpack_from("<IIQQQQIIQQ", data, start + stride*i) for i in range(count)]
    names = chunk(data, *table[strings][4:6])
    for i, (name, kind, flags, _, pos, size, *_) in enumerate(table):
        if kind == 1 and flags & 6 == 6 and size:
            label = names[name:names.index(0, name)].decode()
            nrel = sum(r[5] // r[9] for r in table if r[1] in (4, 9) and r[7] == i)
            yield label, pos, chunk(data, pos, size), nrel


def coff(data, image):
    start = 0
    if image:
        check(data[:2] == b"MZ", "DOS header")
        pe, = unpack_from("<I", data, 60)
        check(chunk(data, pe, 4) == b"PE\0\0", "PE signature")
        start = pe + 4
    machine, n, _, _, _, opt, _ = unpack_from("<HHIIIHH", data, start)
    check(machine == 0x8664 and n and bool(opt) == image, "COFF type")
    for i in range(n):
        name, virtual, _, size, pos, _, _, nrel, _, flags = unpack_from(
            "<8sIIIIIIHHI", data, start + 20 + opt + 40*i)
        if flags & 0x20000000 and size:
            extent = min(size, virtual) if image and virtual else size
            yield name.rstrip(b"\0").decode(), pos, chunk(data, pos, extent), nrel


def classify(body, targets):
    check(body and targets, "missing section")
    hits = []
    for _, pos, segment, _ in targets:
        i = segment.find(body)
        while i >= 0:
            hits.append(pos+i)
            if len(hits) == 2:
                return "AMBIGUOUS", None
            i = segment.find(body, i+1)
    if not hits:
        return "NO_FULL_SPAN", None
    # Small helpers, thunks and padding do not establish attribution.
    if len(body) < 64 or len(set(body)) < 12:
        return "LOW_SPECIFICITY", hits[0]
    return "UNIQUE_FULL_SPAN", hits[0]



def coff_fields(data, offset):
    for i in range(unpack_from("<H", data, 2)[0]):
        fields = unpack_from("<8sIIIIIIHHI", data, 20 + 40*i)
        if fields[4] == offset:
            relocs = [unpack_from("<IIH", data, fields[5]+10*j) for j in range(fields[7])]
            # AMD64 IMAGE_REL_AMD64_REL32. Do not mask unknown kinds.
            check(all(kind == 4 for _, _, kind in relocs), "unsupported COFF relocation")
            return [(pos, 4) for pos, _, _ in relocs]
    raise ValueError("COFF section missing")


def elf_fields(data, offset):
    start, = unpack_from("<Q", data, 40)
    stride, count = unpack_from("<HH", data, 58)
    sections = [unpack_from("<IIQQQQIIQQ", data, start + stride*i) for i in range(count)]
    idx, = (i for i, row in enumerate(sections) if row[4] == offset and row[1] == 1 and row[5])
    result = []
    for row in sections:
        if row[1] not in (4, 9) or row[7] != idx:
            continue
        for at in range(row[4], row[4]+row[5], row[9]):
            pos, info = unpack_from("<QQ", data, at)
            # x86-64 PC32, PLT32, GOTPCREL, 32, 32S, GOTPCRELX, REX_GOTPCRELX.
            if info & 0xffffffff not in (2, 4, 9, 10, 11, 41, 42):
                return None
            result.append((pos, 4))
    return result


def compare_fixed_bytes(body, targets, fields):
    if fields is None:
        return "UNSUPPORTED_RELOCATION", None, None
    if not fields:
        return "NO_RELOCATIONS", None, None
    intervals = []
    begin = 0
    for pos, width in sorted(fields):
        check(begin <= pos and width == 4 and pos+width <= len(body), "invalid relocation field")
        if pos > begin:
            intervals.append((begin, pos))
        begin = pos + width
    if begin < len(body):
        intervals.append((begin, len(body)))
    count = sum(b-a for a,b in intervals)
    if count < 64 or not any(b-a >= 32 and len(set(body[a:b])) >= 12 for a,b in intervals):
        return "LOW_SPECIFICITY", None, count
    a, b = max(intervals, key=lambda x: x[1]-x[0])
    anchor = body[a:b]
    hits = []
    for _, pos, segment, _ in targets:
        cursor = segment.find(anchor)
        while cursor >= 0:
            start = cursor-a
            if start >= 0 and start+len(body) <= len(segment) and all(
                    segment[start+lo:start+hi] == body[lo:hi] for lo,hi in intervals):
                hits.append(pos+start)
                if len(hits) > 1:
                    return "AMBIGUOUS", None, count
            cursor = segment.find(anchor, cursor+1)
    if not hits:
        return "NO_FIXED_MATCH", None, count
    return "UNIQUE_FIXED_BYTES", hits[0], count

def scan(platform, members, reader, binary):
    target = list(reader(binary, True))
    check(target, "no executable sections")
    records = []
    for name, raw in members:
        for section, offset, body, relocations in reader(raw, False):
            status, pos = classify(body, target)
            if pos is not None:
                check(sha(chunk(binary, pos, len(body))) == sha(body), "span")
            fields = [] if not relocations else (
                coff_fields(raw, offset) if platform == "windows-x64" else elf_fields(raw, offset))
            check(fields is None or len(fields) == relocations, "field coverage")
            fixed, fixed_at, compared = compare_fixed_bytes(body, target, fields)
            if fixed_at is not None:
                # Independent check at the chosen offset. Only declared fields may differ.
                span = chunk(binary, fixed_at, len(body))
                allowed = {i for lo, width in fields for i in range(lo, lo + width)}
                check(len(span) - len(allowed) == compared and
                      all(a == b or i in allowed for i,(a,b) in enumerate(zip(span, body))), "fixed byte drift")
            records.append(dict(platform=platform, member=name, member_sha256=sha(raw), section=section,
                                size=len(body), relocations=relocations, code_sha256=sha(body),
                                status=status, file_offset=pos, relocation_review=fixed,
                                fixed_offset=fixed_at, bytes_compared=compared))
    check(records, "no object code")
    return records


def historical():
    for artifact, digest in (
        (16953577447, "1d0d7b04cb2207af01c816165e101614f8c9f89ae6bedff9c318c853a9071e1c"),
        (16954425235, "b5df2222f146d4fb922af4fc7df5d62735c734c2f5cbeb921723d0d539a39edb"),
    ):
        features = base["unzip"](Path(f"{artifact}.zip").read_bytes(), digest)
        check(json.loads(features["feature-reachability.json"])["audit_head"] ==
              "baa0569ecbbcd867c493c8845a49bd8e36b53f41", "historical graph")
        print("Historical features SHA and CRC PASS", artifact)
    prior = base["unzip"](Path("16960610893.zip").read_bytes(), PREVIOUS)
    check(set(prior) == {"native.json", "scope.json", "obligations.csv", "registry.csv", "resources.csv"},
          "original scope")
    for name, b in prior.items():
        stored = subprocess.check_output(["git", "show", "HEAD:docs/evidence/p0104d/" + name])
        check(b == stored, "historical bytes " + name)
    scope = json.loads(prior["scope.json"])
    check(scope["head"] == "c6bad67bff3510daa42ec3b4b3991c3c9efdb69c" and
          scope["packages"] == base["pins"], "historical identity")
    check(prior["resources.csv"] == (out / "resources.csv").read_bytes(), "resource replay drift")
    print("16960610893 original digest, CRC and all five Git mirrors confirmed")
    return prior


def accepted_native(data):
    fiat = data["fiat"]
    expected = {"ring_core_0_17_14__fiat_curve25519_adx_mul": 691,
                "ring_core_0_17_14__fiat_curve25519_adx_square": 504}
    check(len(fiat) == 2 and {v["symbol"]: v["size"] for v in fiat} == expected, "Fiat shape")
    for v in fiat:
        control = v["trials"]["branch"]
        check(v["byte_equal"] and control["byte_equal"] and control["sha256"] == v["observed"]
              and control["size"] == v["size"], "Fiat full span")
    check({v for v in data["bindings"]["WEAK"] if v.endswith("@GLIBC_2.39")} ==
          {"pidfd_getpid@GLIBC_2.39", "pidfd_spawnp@GLIBC_2.39"} and
          "hypotf@GLIBC_2.35" in data["bindings"]["GLOBAL"] and
          not any(v.endswith("@GLIBC_2.39") for v in data["bindings"]["GLOBAL"]), "binding drift")


def enrich(prior, day):
    def rows(b):
        return list(csv.DictReader(io.StringIO(b.decode())))
    old = rows(prior["obligations.csv"])
    new = rows((out / "obligations.csv").read_bytes())
    check(len(old) == len(new) == 274, "matrix")
    for a, b in zip(old, new, strict=True):
        check(all(a[k] == b[k] for k in a if k != "registry_yanked"), "ledger identity or terms drift")
        b.update(checked_utc=day, previous_yanked=a["registry_yanked"],
                 advisory={"lru": "RUSTSEC-2026-0253", "ttf-parser": "RUSTSEC-2026-0192"}.get(b["name"], ""),
                 evidence_scope={"ring": "ring-sections.csv and native.json",
                                 "iced_graphics": "Fira Sans and Iced Icons notice review",
                                 "sctk-adwaita": "Cantarell notice review",
                                 "windows_x86_64_msvc": "static import pairs only"}.get(b["name"], "candidate texts only"))
    base["write"]("obligations", new)



def font_sources():
    glyph = run_path(str(Path(__file__).with_name("p010-static-glyphs.py")))
    fetch, tables = glyph["fetch"], glyph["tables"]
    catalog = fetch("fontello/awesome-uni.font", glyph["FONT"], "config.yml",
                    "6ad82cd0ff274d80c19acb5ad4c888d0704a7fec").decode()
    import re
    uids = {}
    for key in glyph["CANDIDATES"]:
        if key != "logo":
            record, = re.findall(r"(?m)^  - css: " + key + r"\n((?:    .*\n)+)", catalog)
            uids[key], = re.findall(r"uid: ([a-f0-9]{32})", record)
    check(len(set(uids.values())) == 6, "catalog identities")
    rev = "1bac4ae1b449617f6db961da7b2fa9d1297d5c94"
    cant = fetch("GNOME/cantarell-fonts", rev, "ttf/Cantarell-Regular.ttf",
                 "0d4fd9add3eba3cf0a038b22f5a54dee72eb647c")
    terms = fetch("GNOME/cantarell-fonts", rev, "COPYING",
                  "1c603c58746e8f83f2cc112dc17765ace7e3af2e")
    check(sha(cant) == "d15f25bcdaba2e25f54c32d4e29e68fedeb1b7a1d8fbc83f7c4475916e93b55f"
          and b"SIL OPEN FONT LICENSE Version 1.1" in terms, "Cantarell provenance")
    actual = fetch("iced-rs/iced", glyph["ICED"], "graphics/fonts/FiraSans-Regular.ttf",
                   "6f806474948b2cfc5f8fb3fcea4b49e67c49031a")
    check(sha(actual) == "3dabf3d48bf4599f95cffd92f99ea426a014d5311f52a5eb5ec3af265e97cd97", "Fira")
    sources = [
        ("bBoxType/FiraSans", "60345166f6d51597264bed5b5570a895e951c45e",
         "Fira_Sans_4_2/Fonts/FiraSans_WEB_4203/Normal/Roman/FiraSans-Regular.ttf",
         "c93f9fcd2166dc4f7c23341874f9b95bb951654f"),
        ("google/fonts", "ed7143b8f0c9587f9dcfbcdf5b34ec1a7bc07fca",
         "ofl/firasans/FiraSans-Regular.ttf", "7544de9cc8d102e1597dac2fb71951c2019a08cd")]
    comparison = []
    for repo, rev2, path, pin in sources:
        candidate = fetch(repo, rev2, path, pin)
        a, b = tables(actual), tables(candidate)
        same = sorted(k for k in a if a[k] == b.get(k))
        comparison.append(dict(repo=repo, commit=rev2, path=path, git_blob=pin, sha256=sha(candidate),
                               exact=candidate == actual, same_tables=same, different_or_missing=sorted((set(a)|set(b))-set(same))))
    result = dict(catalog_candidates=uids, rights="OPEN", cantarell_commit=rev,
                  cantarell_sha256=sha(cant), copying_sha256=sha(terms), fira_candidates=comparison)
    print("Font evidence", result)
    return result


def core_archive(events):
    # Cargo owns build directory layout. Resolve only the declared core archive.
    key = "ring_core_0_17_14_"
    matches = [e for e in events if e.get("reason") == "build-script-executed"
               and "static=" + key in e.get("linked_libs", [])]
    check(len(matches) == 1, "missing or ambiguous core build script")
    output = Path(matches[0]["out_dir"])
    expected = output / ("lib" + key + ".a")
    print("ring OUT_DIR", output, "archives", [p.name for p in output.glob("*.a")])
    check(expected.is_file() and expected.read_bytes().startswith(b"!<arch>\n"), "wrong core archive")
    return expected

def main():
    prior = historical()
    native = json.loads((out / "native.json").read_bytes())
    accepted_native(native)
    native['font_sources'] = font_sources()
    for key in ("bindings", "fonts", "pe_imports", "import_library", "needed"):
        check(native[key] == json.loads(prior["native.json"])[key], "native drift " + key)
    day = datetime.now(timezone.utc).date().isoformat()
    enrich(prior, day)
    source, = (Path(os.environ["CARGO_HOME"]) / "registry/cache").glob("*/ring-0.17.14.crate")
    check(sha(source.read_bytes()) == RING, "ring archive")
    with tarfile.open(source, "r:gz") as tf:
        win = [(m.name.split("/", 1)[1], tf.extractfile(m).read()) for m in tf if m.isfile()
               and "/pregenerated/" in m.name and "x86_64" in m.name and m.name.endswith("-nasm.o")]
    check(len(win) == len({n for n, _ in win}) == 12, "x64 COFF scope")
    events = [json.loads(s) for s in Path("ring-build.jsonl").read_text().splitlines()]
    lib = core_archive(events)
    print("legacy matches", list(Path("ring-probe/release/build").glob("ring-*/out/libring_core_0_17_14*.a")))
    names = subprocess.check_output(["ar", "t", lib], text=True).splitlines()
    check(names and len(names) == len(set(names)), "archive member identity")
    linux = [(n, subprocess.check_output(["ar", "p", lib, n])) for n in names]
    records = []
    for platform, inputs, parser in (("windows-x64", win, coff), ("linux-x64", linux, elf)):
        binary = Path(platform + ".bin").read_bytes()
        check(sha(binary) == base["pins"][platform]["binary_sha"], "wrong binary")
        result = scan(platform, inputs, parser, binary)
        records.extend(result)
        fixed = [r for r in result if r["relocation_review"] == "UNIQUE_FIXED_BYTES"]
        print(platform, len(fixed), "unique relocation-aware sections", sum(r["bytes_compared"] for r in fixed),
              "unchanged bytes compared. Relocated fields not attributed.")
        hits = [r for r in result if r["status"] == "UNIQUE_FULL_SPAN"]
        print(platform, len(inputs), "objects", len(result), "executable sections",
              len(hits), "unique full spans from", len({r["member"] for r in hits}), "objects")
    base["write"]("ring-sections", records)
    native["object_scope"] = dict(checked_utc=day, ring_crate_sha256=RING, windows_locked_coff=len(win),
        linux_probe_archive=sha(lib.read_bytes()), linux_members=names, historical_linker="NOT_ATTESTED",
        scope="Compare full executable sections and separately record fixed-byte correspondence excluding typed relocation fields. A unique occurrence is not a unique source or proof of execution.")
    (out / "native.json").write_text(json.dumps(native, indent=2, sort_keys=True) + "\n")
    for p in sorted(out.iterdir()):
        print("final member", p.name, sha(p.read_bytes()))


if __name__ == "__main__":
    main()
