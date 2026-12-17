"""Build an internal native release candidate from a clean checkout."""
import hashlib
import json
import platform
import subprocess
import sys
import zipfile
from pathlib import Path


def run(*args):
    return subprocess.check_output(args, text=True).strip()


def main():
    if run("git", "status", "--porcelain"):
        sys.exit("Commit the candidate source before packaging.")
    system = platform.system().lower()
    if system not in {"windows", "linux"} or platform.machine().lower() not in {"amd64", "x86_64"}:
        sys.exit("This packager supports native Windows/Linux x64 builds.")
    metadata = json.loads(run("cargo", "metadata", "--locked", "--offline", "--no-deps", "--format-version", "1"))
    package = next(p for p in metadata["packages"] if p["name"] == "caro-iced")
    sha = run("git", "rev-parse", "HEAD")
    subprocess.run(["cargo", "build", "--locked", "--release", "--bin", "caro-iced"], check=True)
    target = Path(metadata["target_directory"])
    executable = target / "release" / ("caro-iced.exe" if system == "windows" else "caro-iced")
    out = target / "candidates"
    out.mkdir(exist_ok=True)
    archive = out / f"CARO-{package['version']}-{system}-x64-{sha[:12]}.zip"
    with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED) as bundle:
        bundle.write(executable, executable.name)
        for name in ["LICENSE", "RELEASE-NOTES.md"]:
            bundle.write(name)
        bundle.writestr("revision.txt", sha + "\n")
    digest = hashlib.sha256(archive.read_bytes()).hexdigest()
    archive.with_suffix(".zip.sha256").write_text(f"{digest}  {archive.name}\n", encoding="ascii")
    print(archive, digest)


if __name__ == "__main__":
    main()
