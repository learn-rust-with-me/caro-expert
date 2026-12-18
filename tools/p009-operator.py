#!/usr/bin/env python3
"""Package verification imported by Python audit tools pending migration."""
import hashlib
import io
import json
from pathlib import Path
import stat
import tarfile
import zipfile

HEAD = "53dbe31517e7b5b7e60859946e7fe6a073b27f91"
APP_HEAD = "dfc26332c9934bc8fd761e3bb1a03fd6e092e85a"
RUN = "49496358146"
LOCK = "0546ad58300f46e7097843a1b3a897c748b0c93a135f03cfc19ddb38b85e68e0"
# Exact accepted bytes; never substitute a newer run or rebuilt binary.
_RECORD = json.loads(Path(__file__).with_name("p009-pins.json").read_text(encoding="utf-8"))
PINS, SOURCES = _RECORD["pins"], _RECORD["sources"]


def require(condition, message):
    if not condition:
        raise ValueError(message)

def digest(data):
    return hashlib.sha256(data).hexdigest()

def read_zip(raw, expected):
    with zipfile.ZipFile(io.BytesIO(raw)) as z:
        entries = z.infolist()
        require(len(entries) == len(expected) and {i.filename for i in entries} == expected, "ZIP member mismatch")
        require(all(not i.is_dir() and not i.flag_bits & 1 and
                    stat.S_IFMT(i.external_attr >> 16) in (0, stat.S_IFREG)
                    for i in entries), "unsafe ZIP member")
        return {i.filename: z.read(i) for i in entries}

def verified_package(path):
    require(path.is_file() and path.stat().st_size in {p["outer_size"] for p in PINS.values()}, "unaccepted original ZIP size")
    raw = path.read_bytes()
    matches = [(name,p) for name,p in PINS.items() if digest(raw) == p["outer_sha"] and len(raw) == p["outer_size"]]
    require(len(matches) == 1, "original Actions ZIP SHA-256 mismatch")
    name, p = matches[0]
    archive = p["archive"]
    outer = read_zip(raw, {archive, archive+".sha256"})
    inner = outer[archive]
    require(len(inner) == p["archive_size"] and digest(inner) == p["archive_sha"], "inner archive mismatch")
    require(outer[archive+".sha256"].decode("ascii").split() == [p["archive_sha"], archive], "sidecar mismatch")
    expected = {x["name"] for x in p["manifest"]} | {"MANIFEST.json"}
    if name == "windows-x64":
        data = read_zip(inner, expected)
    else:
        with tarfile.open(fileobj=io.BytesIO(inner), mode="r:gz") as t:
            entries = t.getmembers()
            require(len(entries) == len(expected) and {i.name for i in entries} == expected and
                    all(i.isfile() for i in entries), "unsafe tar members")
            data = {i.name: t.extractfile(i).read() for i in entries}
    manifest = json.loads(data["MANIFEST.json"])
    require(manifest["schema"] == 1 and manifest["files"] == p["manifest"], "manifest pin mismatch")
    for row in p["manifest"]:
        value = data[row["name"]]
        require(len(value) == row["size"] and digest(value) == row["sha256"], "manifest digest mismatch")
    b = json.loads(data["BUILD.json"])
    require(b["head"] == HEAD and b["accepted_app_head"] == APP_HEAD and b["run"] == RUN and b["attempt"] == 1
            and b["platform"] == name and b["lock_sha256"] == LOCK and b["source_sha256"] == SOURCES
            and b["checkout_bytes_verified"] is True, "source/run pin mismatch")
    require(b["binary"] == {"name":p["binary"],"sha256":p["binary_sha"],"size":p["binary_size"]}, "binary pin mismatch")
    return name, p, data
