"""Stage the project license and notice files from the locked Rust dependency graph."""

import csv
import json
from pathlib import Path
import re
import shutil
import subprocess
import sys


NOTICE = re.compile(r"^(license|licence|copying|copyright|notice|ofl|authors|patents|unlicense)(?:$|[._ -])", re.I)


def dependency_packages(metadata):
    nodes = {node["id"]: node for node in metadata["resolve"]["nodes"]}
    root = metadata["resolve"]["root"]
    pending = [root]
    seen = {root}
    while pending:
        for dep in nodes[pending.pop()]["deps"]:
            if dep["pkg"] not in seen and any(kind["kind"] != "dev" for kind in dep["dep_kinds"]):
                pending.append(dep["pkg"])
                seen.add(dep["pkg"])
    return sorted(
        (pkg for pkg in metadata["packages"] if pkg["id"] in seen and pkg["id"] != root),
        key=lambda pkg: (pkg["name"], pkg["version"]),
    )


def stage(destination, platform):
    root = Path(__file__).resolve().parents[1]
    metadata = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", platform],
        cwd=root,
    ))
    docs = destination / "usr/share/doc/caro-expert"
    docs.mkdir(parents=True, exist_ok=True)
    for name in ("LICENSE", "RELEASE-NOTES.md"):
        shutil.copyfile(root / name, docs / name)

    third_party = docs / "third-party"
    third_party.mkdir(exist_ok=True)
    shutil.copytree(root / "snap/notices", third_party, dirs_exist_ok=True)
    with (third_party / "index.tsv").open("w", encoding="utf-8", newline="") as index:
        rows = csv.writer(index, delimiter="\t", lineterminator="\n")
        rows.writerow(["package", "version", "declared license", "upstream", "local notice files"])
        for pkg in dependency_packages(metadata):
            crate = Path(pkg["manifest_path"]).parent
            output = third_party / f'{pkg["name"]}-{pkg["version"]}'
            notices = []
            for path in sorted(crate.rglob("*")):
                relative = path.relative_to(crate)
                if not path.is_file() or path.is_symlink():
                    continue
                if str(relative) != pkg["license_file"] and not any(NOTICE.match(part) for part in relative.parts):
                    continue
                target = output / relative
                target.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(path, target)
                notices.append(str(target.relative_to(third_party)))
            rows.writerow([
                pkg["name"], pkg["version"], pkg["license"] or "",
                pkg["repository"] or pkg["homepage"] or "", ", ".join(notices),
            ])


if __name__ == "__main__":
    stage(Path(sys.argv[1]), sys.argv[2])
