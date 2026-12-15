#!/usr/bin/env python3
"""P008.1 internal candidate package producer. No signing, installer or release."""
import argparse
import gzip
import hashlib
import io
import json
import os
from pathlib import Path
import platform
import subprocess
import tarfile
import tomllib
import zipfile

APP = "dfc26332c9934bc8fd761e3bb1a03fd6e092e85a"
TARGETS = {
    "windows-x64": ("x86_64-pc-windows-msvc", "caro-iced.exe", ".zip"),
    "linux-x64": ("x86_64-unknown-linux-gnu", "caro-iced", ".tar.gz"),
}
MAX_FILE = 128 * 1024 * 1024

def need(ok, message):
    if not ok:
        raise RuntimeError(message)

def command(*args):
    return subprocess.check_output(args, text=True, encoding="utf-8", errors="strict").strip()

def write_json(value):
    return (json.dumps(value, indent=2, sort_keys=True, ensure_ascii=True) + "\n").encode()

def digest(data):
    return hashlib.sha256(data).hexdigest()

def source_pins(ref):
    lines = command("git", "ls-tree", "-r", ref, "--", "src", "Cargo.toml", "Cargo.lock").splitlines()
    return {line.split("\t", 1)[1]: line.split("\t", 1)[0].split()[2] for line in lines}

def git_blob(ref, path, root=Path(".")):
    return subprocess.check_output(["git", "-C", str(root), "cat-file", "blob", f"{ref}:{path}"])

def checkout_digests(ref, paths, root=Path(".")):
    result = {}
    for path in sorted(paths):
        data = git_blob(ref, path, root)
        local = root / path
        need(local.is_file() and not local.is_symlink() and local.read_bytes() == data,
             f"checkout bytes differ from pinned Git blob: {path}")
        result[path] = digest(data)
    return result

def archive(path, contents, exe):
    if path.suffix == ".zip":
        with zipfile.ZipFile(path, "x", compression=zipfile.ZIP_DEFLATED, compresslevel=6) as z:
            for name, data in sorted(contents.items()):
                i = zipfile.ZipInfo(name, (1980, 1, 1, 0, 0, 0))
                i.create_system = 3
                i.external_attr = (0o100755 if name == exe else 0o100644) << 16
                i.compress_type = zipfile.ZIP_DEFLATED
                z.writestr(i, data)
    else:
        with path.open("xb") as f, gzip.GzipFile(filename="", fileobj=f, mode="wb", mtime=0) as gz:
            with tarfile.open(fileobj=gz, mode="w", format=tarfile.USTAR_FORMAT) as t:
                for name, data in sorted(contents.items()):
                    i = tarfile.TarInfo(name)
                    i.size = len(data)
                    i.mode = 0o755 if name == exe else 0o644
                    i.uid = i.gid = i.mtime = 0
                    i.uname = i.gname = ""
                    t.addfile(i, io.BytesIO(data))

def main():
    p = argparse.ArgumentParser()
    p.add_argument("--platform", choices=TARGETS, required=True)
    p.add_argument("--head", required=True)
    p.add_argument("--run", required=True)
    p.add_argument("--attempt", type=int, required=True)
    p.add_argument("--out", type=Path, required=True)
    a = p.parse_args()
    target, exe, ext = TARGETS[a.platform]
    expected_system = "Windows" if a.platform == "windows-x64" else "Linux"
    need(platform.system() == expected_system, "native host required")
    rustc = command("rustc", "-Vv")
    need(f"host: {target}" in rustc.splitlines(), "unexpected native toolchain host")
    need(command("git", "rev-parse", "HEAD") == a.head, "HEAD mismatch")
    subprocess.run(["git", "diff", "--exit-code", "HEAD", "--"], check=True)
    pins = source_pins(a.head)
    need(pins == source_pins(APP), "accepted application source or dependencies changed")
    # git diff can hide EOL conversion. Require the exact raw Git blob bytes
    # before compiling, not merely the same index/normalized Git object ID.
    source_sha256 = checkout_digests(a.head, pins)
    quickstart_path = "docs/P008_PACKAGE_QUICKSTART.md"
    quickstart = git_blob(a.head, quickstart_path)
    need(Path(quickstart_path).read_bytes() == quickstart, "quickstart checkout bytes mismatch")
    need(a.attempt > 0 and a.run.isdigit(), "invalid CI identity")
    package = tomllib.loads(Path("Cargo.toml").read_text(encoding="utf-8"))["package"]
    need(package["name"] == "caro-iced", "unexpected package")
    version = package["version"]
    need(version == "0.2.0", "unexpected version (update protocol explicitly)")
    # Fixed target path, so an inherited target dir cannot substitute a binary.
    build_dir = Path("target") / "p008"
    subprocess.run(["cargo", "build", "--locked", "--release", "--target", target,
                    "--target-dir", str(build_dir), "--bin", "caro-iced"], check=True)
    binary = build_dir / target / "release" / exe
    need(binary.is_file() and not binary.is_symlink() and 0 < binary.stat().st_size <= MAX_FILE,
         "missing/oversize release binary")
    blob = binary.read_bytes()
    # Metadata inventory is NOT a redistribution/license clearance.
    meta = json.loads(command("cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", target))
    resolved = {n["id"] for n in meta["resolve"]["nodes"]}
    packages = []
    for dep in meta["packages"]:
        if dep["id"] in resolved:
            packages.append({
                "name": dep["name"], "version": dep["version"], "source": dep["source"],
                "license": dep["license"], "license_file_declared": bool(dep["license_file"]),
            })
    packages.sort(key=lambda x: (x["name"], x["version"], x["source"] or ""))
    need(checkout_digests(a.head, pins) == source_sha256, "source changed during build/metadata")
    inventory = {"schema": 1, "target": target, "status": "METADATA_ONLY_NOT_LICENSE_CLEARANCE",
                 "root_license_present": Path("LICENSE").is_file() or Path("LICENSE.md").is_file(),
                 "packages": packages}
    if a.platform == "linux-x64":
        ldd = command("ldd", str(binary.resolve()))
        need("not found" not in ldd, "unresolved native loader dependency")
        versions = command("readelf", "--version-info", str(binary.resolve()))
        runtime = ("Native Linux builder only; clean-machine GUI runtime NOT_RUN.\n"
                   "ldd:\n" + ldd + "\n\nreadelf version info:\n" + versions + "\n")
    else:
        runtime = ("Native Windows MSVC build. PE architecture/subsystem independently checked.\n"
                   "Windows dynamic runtime dependency closure and clean-machine GUI runtime NOT_RUN.\n")
    build = {
        "schema": 1, "distribution": "INTERNAL_CANDIDATE_ONLY", "package": package["name"],
        "version": version, "platform": a.platform, "target": target, "head": a.head,
        "accepted_app_head": APP, "source_pins": pins, "run": a.run, "attempt": a.attempt,
        "rustc": rustc, "cargo": command("cargo", "-V"), "host": platform.platform(),
        "lock_sha256": source_sha256["Cargo.lock"],
        "source_sha256": source_sha256, "checkout_bytes_verified": True,
        "binary": {"name": exe, "size": len(blob), "sha256": digest(blob)},
        "engine": {"budget_ms": 1700, "max_depth": 12, "default_workers": 1},
        "runtime_uat": "NOT_RUN", "license_clearance": "NOT_ESTABLISHED",
    }
    contents = {
        exe: blob,
        "QUICKSTART.md": quickstart,
        "BUILD.json": write_json(build),
        "DEPENDENCIES.json": write_json(inventory),
        "RUNTIME.txt": runtime.encode("utf-8"),
    }
    entries = [{"name": name, "size": len(data), "sha256": digest(data),
                "mode": "0755" if name == exe else "0644"}
               for name, data in sorted(contents.items())]
    contents["MANIFEST.json"] = write_json({"schema": 1, "files": entries})
    need(all(0 < len(v) <= MAX_FILE for v in contents.values()), "invalid package member size")
    a.out.mkdir(parents=True, exist_ok=False)
    path = a.out / f"caro-iced-{version}-{a.platform}-{a.head[:12]}{ext}"
    archive(path, contents, exe)
    with path.open("rb") as f:
        outer = hashlib.file_digest(f, "sha256").hexdigest()
    path.with_name(path.name + ".sha256").write_text(f"{outer}  {path.name}\n", encoding="ascii", newline="\n")
    print(json.dumps({"archive": path.name, "sha256": outer, "size": path.stat().st_size,
                      "binary_sha256": digest(blob), "binary_size": len(blob)}, sort_keys=True))

if __name__ == "__main__":
    main()
