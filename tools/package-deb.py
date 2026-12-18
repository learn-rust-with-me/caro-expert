#!/usr/bin/env python3
"""Build CARO's Ubuntu 24.04 amd64 binary package."""

import hashlib
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
from tempfile import TemporaryDirectory

from stage_release_notices import stage


ROOT = Path(__file__).resolve().parents[1]
DEPENDENCIES = [
    "libc6 (>= 2.39)", "libgcc-s1", "libwayland-client0", "libwayland-cursor0",
    "libx11-6", "libx11-xcb1", "libxcb1", "libxcursor1", "libxi6", "libxrandr2",
    "libxkbcommon0", "libxkbcommon-x11-0",
]


def output(*command):
    return subprocess.check_output(command, cwd=ROOT, text=True).strip()


def main():
    if platform.system() != "Linux":
        raise SystemExit("Build this package on Ubuntu 24.04 amd64.")
    release = platform.freedesktop_os_release()
    if (release.get("ID"), release.get("VERSION_ID"), output("dpkg", "--print-architecture")) != (
        "ubuntu", "24.04", "amd64",
    ):
        raise SystemExit("Build this package on Ubuntu 24.04 amd64.")

    metadata = json.loads(output("cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"))
    package = next(pkg for pkg in metadata["packages"] if pkg["name"] == "caro-iced")
    version = f'{package["version"]}-1'
    target = Path(metadata["target_directory"])
    destination = target / "deb"
    destination.mkdir(parents=True, exist_ok=True)
    deb = destination / f"caro-expert_{version}_amd64.deb"
    revision = output("git", "rev-parse", "HEAD")
    subprocess.run(["cargo", "build", "--locked", "--release", "--bin", "caro-iced"], cwd=ROOT, check=True)

    with TemporaryDirectory(prefix="caro-deb-") as staging:
        tree = Path(staging)
        tree.chmod(0o755)
        binary = tree / "usr/bin/caro-expert"
        desktop = tree / "usr/share/applications/caro-expert.desktop"
        icon = tree / "usr/share/icons/hicolor/scalable/apps/caro-expert.svg"
        control = tree / "DEBIAN/control"
        for file in (binary, desktop, icon, control):
            file.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(target / "release/caro-iced", binary)
        binary.chmod(0o755)
        subprocess.run(["strip", "--strip-unneeded", binary], check=True)
        shutil.copyfile(ROOT / "snap/gui/caro-expert.svg", icon)
        desktop.write_text(
            (ROOT / "snap/gui/caro-expert.desktop").read_text(encoding="utf-8")
            .replace("Icon=${SNAP}/meta/gui/caro-expert.svg", "Icon=caro-expert"),
            encoding="utf-8",
        )
        stage(tree, "x86_64-unknown-linux-gnu")
        docs = tree / "usr/share/doc/caro-expert"
        (docs / "revision.txt").write_text(revision + "\n", encoding="ascii")
        (docs / "LICENSE").rename(docs / "copyright")

        control.write_text(
            "Package: caro-expert\n"
            f"Version: {version}\n"
            "Architecture: amd64\n"
            "Section: games\n"
            "Priority: optional\n"
            "Maintainer: Caro Expert maintainers <vhgcuong95@gmail.com>\n"
            f"Depends: {', '.join(DEPENDENCIES)}\n"
            "Homepage: https://github.com/learn-rust-with-me/caro-expert\n"
            "Description: Freestyle Caro board game\n"
            " Play on a 15 by 15 board against an offline Rust bot, a second\n"
            " player, or a compatible local AI provider. Save games and review\n"
            " or replay their move history.\n",
            encoding="utf-8",
        )
        env = dict(os.environ)
        env.setdefault("SOURCE_DATE_EPOCH", output("git", "show", "-s", "--format=%ct", "HEAD"))
        subprocess.run(["dpkg-deb", "--root-owner-group", "--build", tree, deb], env=env, check=True)

    digest = hashlib.sha256(deb.read_bytes()).hexdigest()
    deb.with_suffix(".deb.sha256").write_text(f"{digest}  {deb.name}\n", encoding="ascii")
    print(deb)


if __name__ == "__main__":
    main()
