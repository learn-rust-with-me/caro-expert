"""P010.4f. Independently check section spans and resolve direct x64 relocation references.

Only compare bytes from the frozen images. File offsets differ from virtual addresses.
The relocation result is a candidate address, never a historical linker attestation.
"""
from collections import Counter, defaultdict
import csv
import hashlib
import io
import json
import os
from pathlib import Path
import re
from struct import unpack_from
import subprocess
import tarfile

REF = Path(__file__).resolve().parents[1] / "docs/evidence/p0104e"
TABLE = "959b77f8da0ce1d22792214fe407ee2b2083deac562c072097616d5836ad8c69"
CRATE = "a4689e6c2294d81e88dc6261c768b63bc4fcdb852be6d1352498b114f61383b7"
WIN, LIN = "windows-x64", "linux-x64"


def check(value, message):
    if not value:
        raise ValueError(message)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def read_csv(raw):
    return list(csv.DictReader(io.StringIO(raw.decode("utf-8"))))


def frozen_rows(raw):
    check(digest(raw) == TABLE, "section identity, offsets or outcome changed")
    rows = read_csv(raw)
    check(len(rows) == 108 and len({(r["platform"], r["member"], r["section"]) for r in rows}) == 108,
          "section coverage")
    return rows


def cstr(data, offset):
    return data[offset:data.index(0, offset)].decode()


def elf(data):
    check(data[:6] == b"\x7fELF\x02\x01" and unpack_from("<H", data, 18)[0] == 62, "ELF machine")
    start, = unpack_from("<Q", data, 40)
    stride, size, idx = unpack_from("<HHH", data, 58)
    check(stride == 64 and idx < size, "section headers")
    headers = [unpack_from("<IIQQQQIIQQ", data, start+i*64) for i in range(size)]
    sections, symbols, fixups = {}, {}, defaultdict(list)
    for i, (name, kind, flags, address, at, n, link, _, _, step) in enumerate(headers):
        if flags & 2 and n:
            sections[i] = (cstr(data, headers[idx][4]+name), address, at, n, bool(flags & 4), kind != 8)
        if kind == 2:
            check(step == 24, "ELF symbols")
            for j in range(0, n, step):
                off, _, _, section, value, _ = unpack_from("<IBBHQQ", data, at+j)
                symbols[i, j//step] = (cstr(data, headers[link][4]+off), section, value)
    for _, kind, _, _, at, n, link, target, _, step in headers:
        if target not in sections or not sections[target][4] or kind not in (4, 9):
            continue
        check(kind == 4 and step == 24, "expected ELF64 RELA")
        for j in range(0, n, step):
            pos, code, symbol, addend = unpack_from("<QIIq", data, at+j)
            fixups[target].append((pos, code, symbols[link, symbol], addend))
    return sections, symbols, fixups


def coff(data, image):
    off = 0
    if image:
        pe, = unpack_from("<I", data, 60)
        check(data[:2] == b"MZ" and data[pe:pe+4] == b"PE\0\0", "PE")
        off = pe+4
    machine, n, _, table, count, opt = unpack_from("<HHIIIH", data, off)
    check(machine == 0x8664 and bool(opt) == image, "COFF machine")
    names = table+18*count
    sections, symbols, fixups = {}, {}, defaultdict(list)
    i = 0
    while i < count:
        label, value, index, _, _, aux = unpack_from("<8sIhHBB", data, table+18*i)
        name = (cstr(data, names+int.from_bytes(label[4:], "little")) if label[:4] == bytes(4)
                else label.rstrip(b"\0").decode())
        symbols[i] = (name, index, value)
        i += 1 + aux
    for j in range(1, n+1):
        label, vsize, va, size, at, rel, _, number, _, flags = unpack_from(
            "<8sIIIIIIHHI", data, off+20+opt+40*(j-1))
        sections[j] = (label.rstrip(b"\0").decode(), va, at, vsize if image else size,
                       bool(flags & 0x20000000), bool(size))
        if not image and sections[j][4]:
            for k in range(number):
                pos, symbol, kind = unpack_from("<IIH", data, rel+10*k)
                addend, = unpack_from("<i", data, at+pos)
                fixups[j].append((pos, kind, symbols[symbol], addend))
    return sections, symbols, fixups


def destination(platform, kind, location, encoded, addend):
    # COFF uses the next instruction and an in-place addend. ELF uses P and explicit A.
    if platform == WIN:
        check(kind == 4, "expected AMD64 REL32")
        return location + 4 + encoded - addend
    if kind in (2, 4):
        return location + encoded - addend
    if kind in (10, 11):
        return ((encoded & 0xffffffff) if kind == 10 else encoded) - addend
    check(kind in (9, 41, 42), "unexpected ELF relocation")
    return None  # GOT or relaxation needs separate treatment


def fixed_spans(body, positions):
    spans, start = [], 0
    for pos in sorted(positions):
        check(start <= pos <= len(body)-4, "relocation bounds")
        if start < pos:
            spans.append((start, body[start:pos]))
        start = pos+4
    if start < len(body):
        spans.append((start, body[start:]))
    return spans


def locate(body, targets, positions):
    spans = fixed_spans(body, positions)
    if sum(len(s) for _, s in spans) < 64 or not any(len(s) >= (32 if positions else 64)
                                                    and len(set(s)) >= 12 for _, s in spans):
        return "LOW_SPECIFICITY", None
    offset, pattern = max(spans, key=lambda p: len(p[1]))
    found = []
    for start, data in targets:
        for m in re.finditer(b"(?="+re.escape(pattern)+b")", data):
            pos = m.start()-offset
            if 0 <= pos <= len(data)-len(body) and all(data[pos+a:pos+a+len(s)] == s for a, s in spans):
                found.append(start+pos)
                check(len(found) == 1, "ambiguous section")
    return ("HIT", found[0]) if found else ("MISS", None)

def file_at(regions, address, size):
    offsets = [at+address-va for _, va, at, n, _, stored in regions.values()
               if stored and va <= address and address+size <= va+n]
    check(len(offsets) == 1, "ambiguous or missing address")
    return offsets[0]


def import_slots(image, regions):
    # PE32+ DataDirectory[IMPORT] -> lookup names and their corresponding FirstThunk slots.
    pe, = unpack_from("<I", image, 60)
    check(unpack_from("<H", image, pe+24)[0] == 0x20b, "PE32+")
    rva, size = unpack_from("<II", image, pe+24+120)
    start = file_at(regions, rva, size)
    slots = defaultdict(set)
    for off in range(start, start+size-19, 20):
        lookup, _, _, dll, iat = unpack_from("<5I", image, off)
        if not dll:
            return slots
        for j in range(65536):
            thunk, = unpack_from("<Q", image, file_at(regions, (lookup or iat)+8*j, 8))
            if not thunk:
                break
            if not thunk >> 63:
                name = cstr(image, file_at(regions, thunk, 3)+2)
                slots["__imp_"+name].add(iat+8*j)
        else:
            raise ValueError("unterminated import list")
    raise ValueError("unterminated import descriptor")


def plt_slots(image, regions, text):
    # Link an x86-64 indirect PLT jump to its dynamic JUMP_SLOT relocation by GOT address.
    slots = defaultdict(set)
    names = {}
    for line in text.splitlines():
        parts = line.split()
        if len(parts) >= 5 and parts[2] == "R_X86_64_JUMP_SLOT":
            names[int(parts[0], 16)] = parts[4].split("@")[0]
    for label, va, at, n, _, _ in regions.values():
        if label not in (".plt", ".plt.sec"):
            continue
        for i in range(0, n-5, 16):
            p = at+i
            if image[p:p+4] == b"\xf3\x0f\x1e\xfa":
                p += 4
            if image[p:p+2] == b"\xff\x25":
                disp, = unpack_from("<i", image, p+2)
                cell = va+p-at+6+disp
                if cell in names:
                    slots[names[cell]].add(va+i)
    return slots


def referenced_block(raw, sections, section, offset):
    if section not in sections:
        return b""
    label, _, start, size, code, stored = sections[section]
    if code or not stored or not label.startswith(".rodata") or not 0 <= offset < size:
        return b""
    base, = unpack_from("<Q", raw, 40)
    flags, = unpack_from("<Q", raw, base+64*section+8)
    stride, = unpack_from("<Q", raw, base+64*section+56)
    if flags & 16:  # SHF_MERGE. Only one complete non-string element is comparable.
        if flags & 32 or not stride or offset % stride or offset+stride > size:
            return b""
        size = offset+stride
    if size-offset < 4:
        return b""
    return raw[start+offset:start+size]


def compare_block(image, regions, target, block):
    if target is None or not block:
        return "", "", "UNTESTED"
    size = len(block)
    valid = any(label == ".rodata" and stored and va <= target and target+size <= va+n
                for label, va, _, n, _, stored in regions.values())
    if not valid:
        return size, digest(block), "OUT_OF_RANGE"
    at = file_at(regions, target, size)
    return size, digest(block), "EQUAL" if image[at:at+size] == block else "DIFFERENT"

def replay(platform, objects, image, rows):
    windows = platform == WIN
    regions, symbols, _ = coff(image, True) if windows else elf(image)
    targets = [(at, image[at:at+size]) for _, _, at, size, code, stored in regions.values()
               if code and stored]
    defined = defaultdict(set)
    for name, index, va in symbols.values():
        if name and index in regions:
            defined[name].add(va)
    slots = (import_slots(image, regions) if windows else
             plt_slots(image, regions, subprocess.check_output(
                 ["readelf", "-rW", "linux-x64.bin"], text=True)))
    object_symbols = defaultdict(set)
    layouts = {}
    indexed = {(r["member"], r["section"]): r for r in rows if r["platform"] == platform}
    matches, pending = {}, []
    data_bases = {}
    data_regions = [(at, image[at:at+size], va) for _, va, at, size, code, stored in regions.values()
                    if stored and not code and size]
    for member, data in objects.items():
        sections, table, relocations = coff(data, False) if windows else elf(data)
        layouts[member] = sections
        # An unchanged data block supplies a second basis for checking a relocation target.
        for index in {sym[1] for fields in relocations.values() for _, _, sym, _ in fields}:
            if index not in sections:
                continue
            _, _, at, size, code, stored = sections[index]
            if code or not stored or size < 32:
                continue
            block = data[at:at+size]
            if len(block) != size or len(set(block)) < 12:
                continue
            hits = []
            ambiguous = False
            for _, segment, va in data_regions:
                i = segment.find(block)
                if i >= 0:
                    hits.append(va+i)
                    if segment.find(block, i+1) >= 0:
                        ambiguous = True
            if len(hits) == 1 and not ambiguous:
                data_bases[member, index] = hits[0]
        for index, (label, _, start, size, code, stored) in sections.items():
            if not (code and stored and size):
                continue
            r = indexed.pop((member, label))
            body = data[start:start+size]
            fields = relocations[index]
            check(digest(data) == r["member_sha256"] and digest(body) == r["code_sha256"]
                  and len(body) == size == int(r["size"]) and len(fields) == int(r["relocations"]),
                  "member or section drift " + member)
            if r["status"] == "LOW_SPECIFICITY":
                at = int(r["file_offset"])
                check(size < 64 and image[at:at+size] == body and
                      any(a <= at and at+size <= a+len(b) for a, b in targets), "short control")
                continue
            if fields:
                check(all(body not in s for _, s in targets), "unexpected full span")
            state, at = locate(body, targets, [f[0] for f in fields])
            if at is None:
                check((state, r["relocation_review"]) in
                      (("LOW_SPECIFICITY", "LOW_SPECIFICITY"), ("MISS", "NO_FIXED_MATCH")), "negative drift")
                continue
            check(at == int(r["fixed_offset" if fields else "file_offset"]), "section position")
            va, = (v+at-a for _, v, a, n, code, stored in regions.values()
                   if stored and code and a <= at and at+size <= a+n)
            matches[member, index] = va
            for pos, kind, symbol, addend in fields:
                encoded, = unpack_from("<i", image, at+pos)
                dest = destination(platform, kind, va+pos, encoded, addend)
                pending.append((member, label, pos, kind, symbol, va+pos, encoded, addend, dest))
        for symbol, section, value in table.values():
            if symbol and (member, section) in matches:
                object_symbols[symbol].add(matches[member, section]+value)
    check(not indexed, "missing sections")
    results = []
    for member, label, pos, kind, (name, section, value), place, encoded, addend, dest in pending:
        expected = set()
        if (member, section) in matches:
            expected.add(matches[member, section]+value)
            basis = "SECTION"
        elif (member, section) in data_bases:
            expected.add(data_bases[member, section]+value)
            basis = "DATA"
        elif name and len(defined[name]) == 1:
            expected = defined[name]
            basis = "SYMBOL"
        elif name and len(slots.get(name, ())) == 1 and (windows or kind == 4):
            expected = slots[name]
            basis = "IAT" if windows else "PLT"
        elif (windows and section == 0 and name.startswith("ring_core_") and
              len(object_symbols.get(name, ())) == 1):
            expected = object_symbols[name]
            basis = "EXTERNAL"
        elif not windows and not name and section in layouts[member]:
            section_label = layouts[member][section][0]
            if section_label.startswith(".text."):
                symbol = section_label[len(".text."):]
                if len(defined.get(symbol, ())) == 1:
                    expected = {next(iter(defined[symbol]))+value}
                    basis = "SECTION_NAME"
        block = (referenced_block(objects[member], layouts[member], section, value)
                 if not windows and not expected and kind == 2 else b"")
        width, block_hash, comparison = compare_block(image, regions, dest, block)
        landing = ""
        if dest is None:
            outcome = "GOT_OR_RELAXATION_OPEN"
        else:
            landing = "|".join(s for s, va, _, n, *_ in regions.values() if va <= dest < va+n)
            outcome = ("MAPPED_ONLY" if landing else "UNMAPPED_OPEN")
            if expected:
                outcome = basis + ("_MATCH" if dest in expected else "_CONFLICT_OPEN")
        results.append(dict(platform=platform, member=member, section=label, offset=pos, kind=kind,
                            symbol=name, place=place, encoded=encoded, addend=addend, candidate=dest,
                            expected=next(iter(expected), ""), region=landing, outcome=outcome,
                            block_size=width, block_sha256=block_hash, block_check=comparison))
    print(platform, "section matches", len(matches), "relocations", len(results),
          dict(Counter(r["outcome"] for r in results)), flush=True)
    check((len(matches), len(results)) == ((12, 518) if windows else (73, 821)), "relocation scope")
    return results


def verify_relocations(rows, records):
    expected = {(r["platform"], r["member"], r["section"]): int(r["relocations"])
                for r in rows if r["relocation_review"] == "UNIQUE_FIXED_BYTES"}
    by_section = defaultdict(list)
    for x in records:
        key = (x["platform"], x["member"], x["section"])
        check(key in expected, "unmatched input")
        place, encoded, addend = (int(x[k]) for k in ("place", "encoded", "addend"))
        addr = destination(x["platform"], int(x["kind"]), place, encoded, addend)
        check(x["candidate"] == ("" if addr is None else str(addr)), "candidate arithmetic")
        if addr is None:
            check(x["outcome"] == "GOT_OR_RELAXATION_OPEN", "unsupported target")
        elif x["expected"]:
            tag = "_MATCH" if addr == int(x["expected"]) else "_CONFLICT_OPEN"
            check(x["outcome"] in {k+tag for k in
                  ("SECTION", "SYMBOL", "DATA", "PLT", "IAT", "EXTERNAL", "SECTION_NAME")}, "false comparison")
        else:
            check(x["outcome"] == ("MAPPED_ONLY" if x["region"] else "UNMAPPED_OPEN"), "unverified target")
        if x["block_check"] == "UNTESTED":
            check(not x["block_size"] and not x["block_sha256"], "unexpected block")
        else:
            check(x["outcome"] == "MAPPED_ONLY" and x["block_check"] in ("EQUAL", "DIFFERENT", "OUT_OF_RANGE")
                  and int(x["block_size"]) >= 4 and re.fullmatch("[0-9a-f]{64}", x["block_sha256"]), "block")
        by_section[key].append(int(x["offset"]))
    check({k: len(v) for k, v in by_section.items()} == expected, "field counts")
    for r in rows:
        k = r["platform"], r["member"], r["section"]
        if k in by_section:
            fixed_spans(bytes(int(r["size"])), by_section[k])

def main():
    data = Path("static-review")
    reference = json.loads((REF / "native.json").read_bytes())["object_scope"]
    scope = json.loads((REF / "scope.json").read_bytes())
    rows = frozen_rows((data / "ring-sections.csv").read_bytes())
    original = frozen_rows((REF / "ring-sections.csv").read_bytes())
    check(original == rows, "prior records")
    source, = (Path(os.environ["CARGO_HOME"]) / "registry/cache").glob("*/ring-0.17.14.crate")
    check(digest(source.read_bytes()) == CRATE, "locked source")
    mapping = read_csv((REF / "ring-notices.csv").read_bytes())
    with tarfile.open(source, "r:gz") as archive:
        inputs = {e.name.split("/", 1)[1]: archive.extractfile(e).read() for e in archive if e.isfile()}
    for r in mapping:
        for field in ("candidate", "generator", "notice"):
            path = r[field+"_path"]
            check((digest(inputs[path]) if path else "") == r[field+"_sha256"], "source map drift")
    libs = list(Path("ring-probe").rglob("libring_core_0_17_14_.a"))
    check(len(libs) == 1 and digest(libs[0].read_bytes()) == reference["linux_probe_archive"],
          "isolated Linux probe archive changed")
    library = libs[0]
    names = subprocess.check_output(["ar", "t", library], text=True).splitlines()
    check(names == reference["linux_members"], "member manifest")
    linux = {n: subprocess.check_output(["ar", "p", library, n]) for n in names}
    win = {k: v for k, v in inputs.items() if k.startswith("pregenerated/") and
           "x86_64" in k and k.endswith("-nasm.o")}
    seen = {(LIN, n) for n in linux} | {(WIN, n) for n in win}
    check(len(seen) == len(mapping) == 41 and seen == {(r["platform"], r["object"]) for r in mapping},
          "object coverage")
    records = []
    for platform, objects in ((WIN, win), (LIN, linux)):
        image = Path(platform+".bin").read_bytes()
        check(digest(image) == scope["packages"][platform]["binary_sha"], "P008 image")
        records.extend(replay(platform, objects, image, rows))
    with (data / "relocations.csv").open("w", newline="", encoding="utf-8") as f:
        writer = csv.DictWriter(f, fieldnames=list(records[0]))
        writer.writeheader()
        writer.writerows(records)
    print("Referenced blocks", dict(Counter(r["block_check"] for r in records)))
    print("P010.4f replay completed. 41 objects, 108 sections and 1339 fields. Link history OPEN.")


if __name__ == "__main__":
    main()
