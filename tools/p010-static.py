"""Independent static replay. Never execute package content or choose a license."""
import csv
import gzip
import hashlib
import io
import json
import os
import re
import subprocess
import tarfile
import tomllib
import zipfile
import zlib
from collections import Counter
from pathlib import Path
from runpy import run_path

HERE = Path(__file__).resolve().parent
security = run_path(str(HERE / "p010-security.py"))
pins = security["p009"].PINS
out = Path("static-review")
recovery = "4de3cc0b9972c627ceb6adb0802b3ca6ab44bc8255ca834396b7e0e683289d51"
notices = "9f4ff5f0d345ee86536720b6f5727fbfe321f97a2f5a211a260c2b9fd7ef7d93"
matrix = "93dcd2ea11de50511a3ab8846a9aad34e8522b70c1141d1521fae91865291c90"


def check(ok, why):
    if not ok:
        raise ValueError(why)


def sha(b):
    return hashlib.sha256(b).hexdigest()


def unzip(b, digest):
    check(sha(b) == digest, "ZIP digest")
    with zipfile.ZipFile(io.BytesIO(b)) as z:
        result = {}
        for i in z.infolist():
            check(i.filename not in result, "duplicate member")
            data = z.read(i)
            check(zlib.crc32(data) == i.CRC and len(data) == i.file_size, "CRC/size")
            result[i.filename] = data
        return result


def package(platform):
    p = pins[platform]
    raw = Path(str(p["artifact_id"]) + ".zip").read_bytes()
    outer = unzip(raw, p["outer_sha"])
    key = p["archive"]
    inner = outer[key]
    check(len(outer) == 2 and sha(inner) == p["archive_sha"] and
          outer[key + ".sha256"].decode().split() == [sha(inner), key], "package sidecar")
    if platform == "windows-x64":
        files = unzip(inner, p["archive_sha"])
    else:
        # Read the gzip stream including its CRC trailer, beyond the tar end markers.
        with tarfile.open(fileobj=io.BytesIO(gzip.decompress(inner)), mode="r:") as tf:
            members = tf.getmembers()
            check(all(m.isfile() for m in members) and len(members) == 6, "tar layout")
            files = {m.name: tf.extractfile(m).read() for m in members}
    manifest = json.loads(files["MANIFEST.json"])
    check(len(files) == 6 and manifest["files"] == p["manifest"], "manifest")
    for item in p["manifest"]:
        b = files[item["name"]]
        check(len(b) == item["size"] and sha(b) == item["sha256"], "member")
    exe = files[p["binary"]]
    check(sha(exe) == p["binary_sha"], "binary")
    print(platform, sha(raw), sha(inner), sha(exe), "5 members PASS")
    print("runtime note", files["RUNTIME.txt"].decode().strip())
    return exe


def offsets(b, needle):
    check(len(needle) > 0, "empty resource")
    # Retain overlapping occurrences independently of the original capped find loop.
    return [m.start() for m in re.finditer(b"(?=" + re.escape(needle) + b")", b)]



def binding_groups(symbols):
    groups = {"WEAK": [], "GLOBAL": []}
    for line in symbols.splitlines():
        if " UND " in line and "@GLIBC_" in line:
            fields = line.split()
            check(fields[4] in groups and fields[6] == "UND", "unexpected ELF binding")
            groups[fields[4]].append(fields[7])
    return groups


def import_members(raw, pe):
    check(raw.startswith(b"!<arch>\n"), "import archive")
    i, count, exports = 8, 0, set()
    while i < len(raw):
        header = raw[i:i+60]
        check(header.endswith(b"\x60\n"), "member header")
        size = int(header[48:58])
        data = raw[i+60:i+60+size]
        check(len(data) == size, "archive length")
        count += 1
        if data.startswith(b"\0\0\xff\xff"):
            symbol, dll = data[20:].split(b"\0")[:2]
            exports.add((dll.decode().lower(), symbol.decode()))
        i += 60 + size + size % 2
    pairs = {(dll.lower(), line.split()[-1]) for dll, lines in pe.items()
             for line in lines if not line.startswith("vma:")}
    check(len(pairs) == 282 and len(exports & pairs) == 221, "unexpected import mapping")
    return dict(members=count, distinct_short_imports=len(exports), pairs=len(pairs),
                overlap=sorted(exports & pairs), archive_linkage="NOT_ESTABLISHED")


def trial_result(actual, body):
    check(actual and body, "empty symbol")
    return dict(sha256=sha(body), size=len(body), byte_equal=actual == body,
                equal_after_endbr64=actual == b"\xf3\x0f\x1e\xfa" + body)


def fiat_compare(source, path, binary, archive, crate):
    # Keep the first no-CET diagnostic and separately test the original headers.
    symbol = Path(path).stem
    check(symbol in ("fiat_curve25519_adx_mul", "fiat_curve25519_adx_square"), "unexpected fiat source")
    lines = subprocess.check_output(["readelf", "-Ws", "linux-x64.bin"], text=True).splitlines()
    row, = (s.split() for s in lines if s.endswith(" ring_core_0_17_14__" + symbol))
    address, size = int(row[1], 16), int(row[2])
    loads = subprocess.check_output(["readelf", "-Wl", "linux-x64.bin"], text=True).splitlines()
    offsets = []
    for s in loads:
        f = s.split()
        if f and f[0] == "LOAD":
            pos, va, length = [int(f[k], 16) for k in (1, 2, 4)]
            if va <= address and address + size <= va + length:
                offsets.append(address - va + pos)
    offset, = offsets
    actual = binary[offset:offset+size]
    check(len(actual) == size and size > 0, "symbol span")
    stub = Path("probe-headers/ring-core")
    stub.mkdir(parents=True, exist_ok=True)
    (stub / "asm_base.h").write_text("#define OPENSSL_X86_64 1\n#define _CET_ENDBR\n")
    subprocess.run(["gcc", "-c", "-x", "assembler-with-cpp", "-Iprobe-headers", "-o", "probe.o", "-"],
                   input=source, check=True)
    subprocess.run(["objcopy", "-O", "binary", "-j", ".text", "probe.o", "probe.text"], check=True)
    probe = Path("probe.text").read_bytes()
    trials = {"initial_stub": probe}
    headers = {}
    for name in ("asm_base.h", "target.h"):
        content = archive.extractfile(crate + "/include/ring-core/" + name).read()
        headers[name] = sha(content)
        (stub / name).write_bytes(content)
    generated = stub.parent / "ring_core_generated"
    generated.mkdir(exist_ok=True)
    (generated / "prefix_symbols_asm.h").write_text("#define " + symbol + " " + row[-1] + "\n")
    for mode in ("none", "branch"):
        subprocess.run(["gcc", "-c", "-x", "assembler-with-cpp", "-Iprobe-headers",
                        "-fcf-protection=" + mode, "-o", "probe.o", "-"], input=source, check=True)
        subprocess.run(["objcopy", "-O", "binary", "-j", ".text", "probe.o", "probe.text"], check=True)
        trials[mode] = Path("probe.text").read_bytes()
    result = dict(source=sha(source), symbol=row[-1], file_offset=offset, size=size, headers=headers,
                  observed=sha(actual), byte_equal=actual in trials.values(),
                  trials={key: trial_result(actual, body) for key, body in trials.items()},
                  assembler=subprocess.check_output(["gcc", "--version"], text=True).splitlines()[0],
                  historical_toolchain="NOT_ATTESTED")
    print("Fiat", result)
    return result


def font_names(raw):
    from struct import unpack_from
    for j in range(unpack_from(">H", raw, 4)[0]):
        tag, _, pos, size = unpack_from(">4sIII", raw, 12 + 16*j)
        if tag != b"name":
            continue
        buf = raw[pos:pos+size]
        _, count, strings = unpack_from(">3H", buf)
        found = {}
        for k in range(count):
            platform, _, _, key, length, start = unpack_from(">6H", buf, 6 + 12*k)
            if platform == 3 and key in (0, 1, 5, 13, 14):
                text = buf[strings+start:strings+start+length].decode("utf-16be")
                found[str(key)] = text if len(text) <= 400 else "long text sha256 " + sha(text.encode())
        return found
    raise ValueError("missing name table")

def pe_directories(report):
    return [s.strip() for s in report.splitlines()
            if re.match(r"^\s*Entry\s+[0-9a-fA-F]+\s+[0-9a-fA-F]+\s+[0-9a-fA-F]+\s+", s)]


def native(exes):
    data = {}
    for platform, raw in exes.items():
        path = Path(platform + ".bin")
        path.write_bytes(raw)
        def run(*args):
            return subprocess.check_output([*args, str(path)], text=True, errors="replace")
        if platform == "windows-x64":
            pe = run("objdump", "-p")
            imports = {}
            for block in pe.split("DLL Name: ")[1:]:
                dll, rest = block.split("\n", 1)
                imports.setdefault(dll.strip(), []).extend(
                    line.strip() for line in rest.split("\n\n", 1)[0].splitlines() if line.strip())
            check(any(d.lower() == "vcruntime140.dll" for d in imports), "missing CRT")
            data["pe_imports"] = imports
            data["pe_directories"] = pe_directories(pe)
            print("PE", list(imports), {d:v for d,v in imports.items() if d.lower().startswith("vcruntime")})
        else:
            data["needed"] = re.findall(r"Shared library: \[(.*?)\]", run("readelf", "-Wd"))
            data["interpreter"] = re.findall(r"Requesting program interpreter: (.*?)\]", run("readelf", "-Wl"))
            symbols = run("readelf", "-W", "--dyn-syms")
            data["bindings"] = binding_groups(symbols)
            print("ELF 2.35 and 2.39", {k:[s for s in v if s.endswith(("@GLIBC_2.39", "@GLIBC_2.35"))]
                                          for k,v in data["bindings"].items()})
            data["undefined"] = [s.split(" UND ")[1].strip() for s in symbols.splitlines() if " UND " in s]
            data["version_needs"] = run("readelf", "-WV").split("Version needs section")[-1].splitlines()
            print("ELF", data["needed"], data["interpreter"], [s for s in data["undefined"] if "@GLIBC_2.39" in s])
            check(any("@GLIBC_2.39" in s for s in data["undefined"]), "version needs")
            data["ring_symbol_candidates"] = [s.strip() for s in run("readelf", "-Ws").splitlines()
                                              if re.search(r"ring_core_|fiat_|curve25519|p256_mul", s)]
        data[platform] = sorted(set(s.decode() for s in re.findall(
            rb"(?:lib[A-Za-z0-9_.+-]{2,64}\.so(?:\.[0-9]+)*|[A-Za-z0-9_.-]{2,60}\.dll)\x00", raw, re.I)
            for s in [s[:-1]]))
    data["dynamic_closure"] = "NOT_RUN"
    data["host_vulnerabilities"] = "NOT_ASSESSED"
    data["literal_scope"] = "String candidates only, neither loaded nor exhaustive"
    return data


def registry_flag(entry):
    check(isinstance(entry, dict) and type(entry.get("yanked")) is bool, "missing or invalid yank flag")
    return entry["yanked"]


def index_snapshot(root, lock):
    index = {}
    for file in (root / "index").glob("*/.cache/**/*"):
        if not file.is_file():
            continue
        for entry in file.read_bytes().split(b"\0"):
            if entry.startswith(b'{"name":'):
                x = json.loads(entry)
                index[x["name"], x["vers"]] = x
    result = []
    for p in lock:
        if not p.get("source"):
            continue
        k = p["name"], p["version"]
        x = index.get(k)
        matches = list((root / "cache").glob("*/" + "-".join(k) + ".crate"))
        check(len(matches) == 1 and sha(matches[0].read_bytes()) == p["checksum"], "crate pin")
        if x:
            check(x["cksum"] == p["checksum"], "index checksum")
        result.append(dict(name=k[0], version=k[1], checksum=p["checksum"],
                           yanked=registry_flag(x)))
    print("registry snapshot", len(result), Counter(r["yanked"] for r in result),
          [(r["name"], r["version"]) for r in result if r["yanked"]])
    write("registry", result)
    return {(r["name"], r["version"]): r for r in result}


def write(name, rows):
    with (out / (name + ".csv")).open("w", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=list(rows[0]))
        writer.writeheader()
        writer.writerows(rows)


def analyze():
    out.mkdir(exist_ok=True)
    exes = {p: package(p) for p in pins}
    native_info = native(exes)
    root = Path(os.environ["CARGO_HOME"]) / "registry"
    registry = index_snapshot(root, security["frozen_lock"]())
    rec = unzip(Path("16953554806.zip").read_bytes(), recovery)
    notice = unzip(Path("16953644643.zip").read_bytes(), notices)
    original = json.loads(rec["recovery.json"])
    check(original["head"] == "baa0569ecbbcd867c493c8845a49bd8e36b53f41" and
          sha(rec["obligation-review.csv"]) == original["matrix_sha256"] == matrix, "recovery pin")
    rows = list(csv.DictReader(io.StringIO(rec["obligation-review.csv"].decode())))
    named = {(r["name"], r["version"]): r for r in json.loads(notice["notice-index.json"])["rows"]}
    resources = {(r["name"], r["version"]): r["resources"] for r in original["resources"]}
    gaps = {(r["name"], r["version"]): r for r in original["missing_text"]}
    check(len(rows) == len(named) == len({(r["name"], r["version"]) for r in rows}) == 274, "ledger")
    reviewed = []
    positives = 0
    for r in rows:
        k = r["name"], r["version"]
        n = named[k]
        check(r["source"] == n["source"] == security["REGISTRY"] and
              r["crate_sha256"] == registry[k]["checksum"] == n["crate_sha256"] and
              r["license_selection"] == "NOT_SELECTED" and r["legal_clearance"] == "NOT_ESTABLISHED", "identity")
        for t in n["legal_text_candidates"]:
            check(sha(notice[t["blob"]]) == t["sha256"], "notice digest")
        for t in gaps.get(k, {}).get("texts", []):
            check(sha(rec[t["blob"]]) == t["sha256"], "upstream digest")
        r.update(archive_candidates=json.dumps([[t["path"], t["sha256"]] for t in n["legal_text_candidates"]]),
                 upstream_candidates=json.dumps([[t["path"], t["sha256"]] for t in gaps.get(k, {}).get("texts", [])]),
                 registry_yanked=registry[k]["yanked"], exception="NOT_AUTHORIZED",
                 security_review={"lru": "GRAPH_EXCLUDED_REACHABILITY_OPEN",
                                  "ttf-parser": "UNMAINTAINED_ACTIVE_GRAPH"}.get(k[0], "NO_CLEARANCE_INFERRED"),
                 follow_up={"hexf-parse": "CC0-1.0 declaration, no upstream standalone text",
                            "iced_tiny_skia": "Exact VCS object OPEN",
                            "ring": "Compiled object and third-party terms review",
                            "windows_x86_64_msvc": "Import members and runtime rights review",
                            "iced_graphics": "Fira OFL and seven glyph rights review",
                            "sctk-adwaita": "Cantarell OFL review"}.get(k[0], "Review applicability and complete terms"))
        items = resources.get(k, [])
        check(sorted(n["resource_review_paths"]) == sorted(t["path"] for t in items), "resource paths")
        if not items:
            continue
        crate = "-".join(k)
        archive, = (root / "cache").glob("*/" + crate + ".crate")
        with tarfile.open(archive, "r:gz") as tf:
            for item in items:
                path = item["path"]
                member = tf.getmember(crate + "/" + path)
                check(member.isfile(), "resource type")
                raw = tf.extractfile(member).read()
                check(len(raw) == item["size"] and sha(raw) == item["sha256"], "resource digest")
                d = dict(name=k[0], version=k[1], path=path, sha256=sha(raw), size=len(raw),
                         scope=item["scope"], linked_or_transformed="NOT_ESTABLISHED", legal_clearance="NOT_ESTABLISHED")
                if path.endswith("Iced-Icons.ttf"):
                    check(hashlib.sha1(b"blob 5700\0" + raw).hexdigest() ==
                          "f6b5a4edf585e8118f8fd28644719be0beacb1a7", "icon blob")
                if path.endswith("windows.0.52.0.lib"):
                    native_info["import_library"] = import_members(raw, native_info["pe_imports"])
                    d["linked_or_transformed"] = "221_IMPORT_PAIR_OVERLAPS_ARCHIVE_ORIGIN_OPEN"
                if path.startswith("third_party/fiat/asm/") and path.endswith(".S"):
                    result = fiat_compare(raw, path, exes["linux-x64"], tf, crate)
                    native_info.setdefault("fiat", []).append(result)
                    d["linked_or_transformed"] = ("ELF_SYMBOL_BODY_BYTE_MATCH" if result["byte_equal"]
                                                   else "ELF_SYMBOL_PRESENT_PROBE_DIFFERS")
                if path.endswith(("Cantarell-Regular.ttf", "FiraSans-Regular.ttf", "Iced-Icons.ttf")):
                    native_info.setdefault("fonts", {})[path] = font_names(raw)
                for platform, binary in exes.items():
                    found = offsets(binary, raw)
                    prior = item["binary_byte_search"][platform]
                    check(found == prior["offsets"] and not prior["more_matches"] and
                          prior["status"] == ("EXACT_CONTIGUOUS_BYTES_PRESENT" if found else
                                              "NO_EXACT_CONTIGUOUS_MATCH"), "replay discrepancy")
                    d[platform] = json.dumps(found)
                    positives += bool(found)
                reviewed.append(d)
    check(len(reviewed) == 37 and positives == 5, "expected 5 hits and 69 negative comparisons")
    print("274 identities, 37 resources, 5 present, 69 no contiguous match. No exclusion inferred.")
    check(len(native_info["fiat"]) == 2 and len(native_info["fonts"]) == 3, "native scope")
    (out / "native.json").write_text(json.dumps(native_info, indent=2, sort_keys=True) + "\n")
    write("obligations", rows)
    write("resources", reviewed)
    (out / "scope.json").write_text(json.dumps(dict(head=os.environ["GITHUB_SHA"], packages=pins,
        recovery=recovery, notices=notices, matrix=matrix, root="NOT_DECLARED",
        legal_clearance="NOT_ESTABLISHED", distribution="BLOCKED"), sort_keys=True, indent=2) + "\n")
    for p in sorted(out.iterdir()):
        print("member", p.name, sha(p.read_bytes()))


if __name__ == "__main__":
    analyze()
