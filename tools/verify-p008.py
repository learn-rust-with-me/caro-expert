#!/usr/bin/env python3
"""P008 independent package validation; no producer imports and no GUI launch."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import stat
import struct
import subprocess
import tarfile
import tempfile
import tomllib
import zipfile

APP = "dfc26332c9934bc8fd761e3bb1a03fd6e092e85a"
TARGETS = {
    "windows-x64": ("x86_64-pc-windows-msvc", "caro-iced.exe", ".zip"),
    "linux-x64": ("x86_64-unknown-linux-gnu", "caro-iced", ".tar.gz"),
}
MAX_FILE = 128 * 1024 * 1024
MAX_TOTAL = 256 * 1024 * 1024
COMMON = {"QUICKSTART.md", "BUILD.json", "DEPENDENCIES.json", "RUNTIME.txt", "MANIFEST.json"}

def require(ok, reason):
    if not ok:
        raise ValueError(reason)

def sha(data):
    return hashlib.sha256(data).hexdigest()

def file_sha(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()

def git(*args):
    return subprocess.check_output(["git", *args], text=True).strip()

def git_blob(ref, path, root=Path(".")):
    # Use the repository object bytes, independent of the review host's checkout
    # settings. Never normalize a producer's claimed checksum to make it pass.
    return subprocess.check_output(["git", "-C", str(root), "cat-file", "blob", f"{ref}:{path}"])

def pins(ref):
    result = {}
    for line in git("ls-tree", "-r", ref, "--", "src", "Cargo.toml", "Cargo.lock").splitlines():
        mode, kind, object_id, name = re.split(r"[\t ]+", line, maxsplit=3)
        require(mode == "100644" and kind == "blob", "unexpected source entry")
        result[name] = object_id
    return result

def strict_json(data):
    def pairs(items):
        d = {}
        for k, v in items:
            require(k not in d, "duplicate JSON key")
            d[k] = v
        return d
    return json.loads(data, object_pairs_hook=pairs)

def allowed_entry(name, size, names, expected):
    require(name in expected and name not in names, f"unexpected/duplicate member {name}")
    require(0 < size <= MAX_FILE, f"invalid size {name}")
    names.add(name)

def read_archive(path, expected):
    require(0 < path.stat().st_size <= MAX_TOTAL, "invalid archive size")
    result, modes, seen, total = {}, {}, set(), 0
    if path.suffix == ".zip":
        with zipfile.ZipFile(path) as z:
            for item in z.infolist():
                name = item.filename
                allowed_entry(name, item.file_size, seen, expected)
                mode = item.external_attr >> 16
                require(not item.is_dir() and stat.S_IFMT(mode) == stat.S_IFREG and not item.flag_bits & 1,
                        "not an unencrypted regular file")
                total += item.file_size
                require(total <= MAX_TOTAL, "archive uncompressed size limit")
                result[name] = z.read(item) # CRC verified by zipfile
                modes[name] = mode & 0o7777
    else:
        require(path.name.endswith(".tar.gz"), "unknown archive format")
        # Stream mode: check each entry before reading, do not extract links/paths.
        with tarfile.open(path, "r|gz") as t:
            for item in t:
                name = item.name
                allowed_entry(name, item.size, seen, expected)
                require(item.type in (tarfile.REGTYPE, tarfile.AREGTYPE) and not item.issparse(), "not a regular tar member")
                total += item.size
                require(total <= MAX_TOTAL, "archive uncompressed size limit")
                with t.extractfile(item) as stream:
                    result[name] = stream.read()
                modes[name] = item.mode
    require(seen == expected, "missing package members")
    return result, modes

def check_binary(blob, platform):
    if platform == "windows-x64":
        require(len(blob) >= 0x40 and blob[:2] == b"MZ", "missing PE DOS header")
        offset = struct.unpack_from("<I", blob, 0x3c)[0]
        require(0x40 <= offset <= len(blob)-94 and blob[offset:offset+4] == b"PE\0\0", "invalid PE signature")
        require(struct.unpack_from("<H", blob, offset+4)[0] == 0x8664, "not AMD64 PE")
        optional_size = struct.unpack_from("<H", blob, offset+20)[0]
        require(optional_size >= 70 and offset+24+optional_size <= len(blob), "invalid optional header")
        require(struct.unpack_from("<H", blob, offset+24)[0] == 0x20b, "not PE32+")
        require(struct.unpack_from("<H", blob, offset+24+68)[0] == 2, "not Windows GUI subsystem")
        return "PE32+ AMD64 GUI"
    require(len(blob) >= 64 and blob[:7] == b"\x7fELF\x02\x01\x01", "not little-endian ELF64")
    kind, machine = struct.unpack_from("<HH", blob, 16)
    require(kind in (2,3) and machine == 62, "not x86-64 executable ELF")
    return "ELF64 x86-64"

def verify(directory, platform, head, run, attempt):
    target, exe, ext = TARGETS[platform]
    name = f"caro-iced-0.2.0-{platform}-{head[:12]}{ext}"
    require(directory.is_dir(), "missing package directory")
    require({p.name for p in directory.iterdir()} == {name, name+".sha256"}, "unexpected package directory contents")
    archive = directory / name
    sidecar = directory / (name+".sha256")
    require(not archive.is_symlink() and not sidecar.is_symlink() and sidecar.stat().st_size <= 512, "invalid sidecar/package")
    digest = file_sha(archive)
    require(sidecar.read_text(encoding="ascii").splitlines() == [f"{digest}  {name}"], "outer package digest mismatch")
    contents, modes = read_archive(archive, COMMON | {exe})
    manifest = strict_json(contents["MANIFEST.json"])
    require(manifest["schema"] == 1 and isinstance(manifest["files"], list), "manifest schema")
    expected = set(contents) - {"MANIFEST.json"}
    found = set()
    for row in manifest["files"]:
        n = row["name"]
        require(n in expected and n not in found, "manifest membership")
        found.add(n)
        require(row["size"] == len(contents[n]) and row["sha256"] == sha(contents[n]), f"payload digest {n}")
        require(row["mode"] == ("0755" if n == exe else "0644"), "manifest mode")
    require(found == expected, "manifest coverage")
    require(all(m == (0o755 if n == exe else 0o644) for n,m in modes.items()), "archive permission mismatch")
    meta = strict_json(contents["BUILD.json"])
    require(meta["schema"] == 1 and meta["head"] == head and meta["accepted_app_head"] == APP, "wrong source head")
    require(meta["run"] == run and meta["attempt"] == attempt, "wrong CI run/attempt")
    require(meta["platform"] == platform and meta["target"] == target and meta["version"] == "0.2.0", "wrong target/version")
    require(meta["package"] == "caro-iced" and meta["source_pins"] == pins(APP) == pins(head), "accepted app tree mismatch")
    canonical = {path: sha(git_blob(head, path)) for path in meta["source_pins"]}
    require(meta.get("checkout_bytes_verified") is True and meta.get("source_sha256") == canonical,
            "producer raw source digest mismatch")
    lock_bytes = git_blob(head, "Cargo.lock")
    require(meta["lock_sha256"] == canonical["Cargo.lock"] == sha(lock_bytes), "lock SHA-256 mismatch")
    require(meta["engine"] == {"budget_ms":1700,"max_depth":12,"default_workers":1}, "engine config mismatch")
    require(meta["runtime_uat"] == "NOT_RUN" and meta["distribution"] == "INTERNAL_CANDIDATE_ONLY"
            and meta["license_clearance"] == "NOT_ESTABLISHED", "invalid acceptance claim")
    require(meta["binary"] == {"name":exe,"size":len(contents[exe]),"sha256":sha(contents[exe])}, "binary metadata mismatch")
    inventory = strict_json(contents["DEPENDENCIES.json"])
    require(inventory["schema"] == 1 and inventory["target"] == target and inventory["status"] == "METADATA_ONLY_NOT_LICENSE_CLEARANCE", "license metadata contract")
    require(isinstance(inventory["packages"], list) and len(inventory["packages"]) > 1
            and any(p["name"] == "caro-iced" and p["version"] == "0.2.0" for p in inventory["packages"]), "dependency inventory")
    # Inventory is resolved metadata (not a binary linkage SBOM). Independently
    # require each recorded package identity to exist in the exact frozen lock.
    lock = tomllib.loads(lock_bytes.decode("utf-8"))
    locked = {(p["name"], p["version"], p.get("source")) for p in lock["package"]}
    recorded = set()
    for p in inventory["packages"]:
        identity = (p["name"], p["version"], p["source"])
        require(identity in locked and identity not in recorded, "unlocked/duplicate dependency identity")
        require((p["license"] is None or isinstance(p["license"], str))
                and isinstance(p["license_file_declared"], bool), "dependency metadata schema")
        recorded.add(identity)
    require(contents["QUICKSTART.md"] == git_blob(head, "docs/P008_PACKAGE_QUICKSTART.md"), "quickstart source mismatch")
    require(b"NOT_RUN" in contents["RUNTIME.txt"], "runtime claim missing")
    if platform == "linux-x64":
        require(b"ldd:\n" in contents["RUNTIME.txt"] and b"not found" not in contents["RUNTIME.txt"], "missing loader evidence")
    architecture = check_binary(contents[exe], platform)
    # Independently extract verified bytes to a fresh path, then rehash files.
    # No zip/tar extractall and no execution of the packaged application.
    with tempfile.TemporaryDirectory(prefix="p008-extract-") as d:
        root = Path(d)
        for n, data in contents.items():
            dest = root / n
            with dest.open("xb") as f:
                f.write(data)
            if os.name != "nt":
                dest.chmod(modes[n])
                require(stat.S_IMODE(dest.stat().st_mode) == modes[n], "extracted permission mismatch")
            require(file_sha(dest) == sha(data), "extraction digest mismatch")
        require({p.name for p in root.iterdir()} == set(contents), "extraction membership")
    return {"platform":platform,"head":head,"run":run,"attempt":attempt,"archive":name,
            "archive_sha256":digest,"archive_size":archive.stat().st_size,"binary":meta["binary"],
            "architecture":architecture,"manifest_entries":len(found),"dependency_records":len(inventory["packages"]),
            "lock_sha256":canonical["Cargo.lock"],"source_sha256":canonical,"dependency_lock_membership":"PASS",
            "root_license_present":inventory["root_license_present"],"rustc":meta["rustc"],
            "static_package_verification":"PASS","runtime_uat":"NOT_RUN","license_clearance":"NOT_ESTABLISHED"}

def main():
    p = argparse.ArgumentParser()
    p.add_argument("--directory", type=Path, required=True)
    p.add_argument("--platform", choices=TARGETS, required=True)
    p.add_argument("--head", required=True)
    p.add_argument("--run", required=True)
    p.add_argument("--attempt", type=int, required=True)
    p.add_argument("--output", type=Path)
    a = p.parse_args()
    require(git("rev-parse", "HEAD") == a.head, "review checkout mismatch")
    result = verify(a.directory, a.platform, a.head, a.run, a.attempt)
    text = json.dumps(result, indent=2, sort_keys=True) + "\n"
    if a.output:
        a.output.write_text(text, encoding="utf-8")
    print(text)

if __name__ == "__main__":
    main()
