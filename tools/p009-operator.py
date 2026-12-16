#!/usr/bin/env python3
"""P009 internal package operator harness. No Rust, Git, admin, or build needed."""
import argparse
import datetime
import hashlib
import io
import json
import os
from pathlib import Path
import platform
import stat
import subprocess
import sys
import tarfile
import tempfile
import time
import zipfile

HEAD = "53dbe31517e7b5b7e60859946e7fe6a073b27f91"
APP_HEAD = "dfc26332c9934bc8fd761e3bb1a03fd6e092e85a"
RUN = "49496358146"
LOCK = "0546ad58300f46e7097843a1b3a897c748b0c93a135f03cfc19ddb38b85e68e0"
# Exact accepted bytes; never substitute a newer run or rebuilt binary.
PINS = json.loads(r'''{
  "windows-x64": {
    "artifact_id": 16857644345,
    "outer_sha": "09c3a32900ad007128bc3acdb1276785e2d7846894ccb22f0d33dfb4dfd317a8",
    "outer_size": 3329813,
    "archive": "caro-iced-0.2.0-windows-x64-53dbe31517e7.zip",
    "archive_sha": "6c86703f6342868ff2d4847ea6b35df59a9326140efd17cc7fc97175626426cc",
    "archive_size": 3329306,
    "binary": "caro-iced.exe",
    "binary_sha": "0e5b8bc43849da2e402c9687755e394c2eaa8fd58c0559a3b551381365c839ed",
    "binary_size": 7687168,
    "manifest": [
      {
        "name": "BUILD.json",
        "sha256": "3f1153cb431fd79fa73f97dcaabd509108cb471b94d99bc17727ff925e8ba9fe",
        "size": 2345,
        "mode": "0644"
      },
      {
        "name": "DEPENDENCIES.json",
        "sha256": "25a8a5a917fdaef4b56e74c88c4c61c07a1ad544e12b728f8446eab2ef02b3d6",
        "size": 47408,
        "mode": "0644"
      },
      {
        "name": "QUICKSTART.md",
        "sha256": "177ebea0d4e7d97bbc192fe37859ee655cf79ccc0f59fc8200b068b6efb37adb",
        "size": 2388,
        "mode": "0644"
      },
      {
        "name": "RUNTIME.txt",
        "sha256": "a5d1c8f9302004782cf5f9501dfac11459b79adc244b54f210056f569c60abc1",
        "size": 158,
        "mode": "0644"
      },
      {
        "name": "caro-iced.exe",
        "sha256": "0e5b8bc43849da2e402c9687755e394c2eaa8fd58c0559a3b551381365c839ed",
        "size": 7687168,
        "mode": "0755"
      }
    ]
  },
  "linux-x64": {
    "artifact_id": 16858296275,
    "outer_sha": "5c3b89f54c70d0d6eb7ffaff5dc76ab8646e6fc25e6d5d0107b9418dac3fc568",
    "outer_size": 5004611,
    "archive": "caro-iced-0.2.0-linux-x64-53dbe31517e7.tar.gz",
    "archive_sha": "b14e30e9bdab873a0dba8cf97e1d85e9cc4d02f62fa2da84fa54e0378d1ca54d",
    "archive_size": 5004099,
    "binary": "caro-iced",
    "binary_sha": "9076c35a6dd1a23b60e25b131297bc6489b22aaa217f8004dd1f5b3a97b1222a",
    "binary_size": 13134328,
    "manifest": [
      {
        "name": "BUILD.json",
        "sha256": "ad6d19eddf451d4d2f2fa8c06938ea4029fb591dbc22baae8bf0b051c0cfddfd",
        "size": 2355,
        "mode": "0644"
      },
      {
        "name": "DEPENDENCIES.json",
        "sha256": "bbee1dad3645ec0877ab273256982c823e5c75d432a86d56d96ae9da742bc972",
        "size": 57013,
        "mode": "0644"
      },
      {
        "name": "QUICKSTART.md",
        "sha256": "177ebea0d4e7d97bbc192fe37859ee655cf79ccc0f59fc8200b068b6efb37adb",
        "size": 2388,
        "mode": "0644"
      },
      {
        "name": "RUNTIME.txt",
        "sha256": "0f6ee97fcd9f754c1d7de414ce88732412931a90a3bc160aab56764ad84ef6e2",
        "size": 5600,
        "mode": "0644"
      },
      {
        "name": "caro-iced",
        "sha256": "9076c35a6dd1a23b60e25b131297bc6489b22aaa217f8004dd1f5b3a97b1222a",
        "size": 13134328,
        "mode": "0755"
      }
    ]
  }
}''')
SOURCES = json.loads(r'''{
  "Cargo.lock": "0546ad58300f46e7097843a1b3a897c748b0c93a135f03cfc19ddb38b85e68e0",
  "Cargo.toml": "a7c05983e2f3ef53429d91c694506dca95228d2142f90eda4e5fe182c95e3cc1",
  "src/board.rs": "05947341948f07ca6f51bc88b5e4383b5e1aa24745597aa14f9cd760f3e0c107",
  "src/engine.rs": "4643799ea78273116338dbc4334c515c0e567d909619ff50cd164d26c4d3e65e",
  "src/lib.rs": "df16c876a4ed066e88b50dfebab76809c945e7c4f44ab92d0edcef16e28cc93a",
  "src/main.rs": "d5c83afa27bb8e221ced630fd09cb81afc851597402d13d0aeb3681d53194994",
  "src/provider.rs": "36f73a5e61e9e6dd2bfd7a86d50b9e82a500b4428f23860d71f2ca79fe903eb3",
  "src/ui_board.rs": "cd4f25295ca71d55eda4c4496737c8ac18ec826060c67d1f3cb382b479fa6a63"
}''')

CHECKLIST = """# P009 operator observations — edit only after real interaction
Machine/OS, display/renderer, CPU/GPU, power mode:
Test date and operator (optional identifier):
Mark each PASS / FAIL / NOT_RUN, with observations and evidence filename.
- Desktop launched and visibly rendered, resize/hover/leave/reenter: NOT_RUN
- Two-player, coordinate input, wins/highlight, undo/reset/side swap: NOT_RUN
- Offline Expert: >=30 midgame turns, cold/warm timing and no stale moves after reset/undo/mode changes: NOT_RUN
- Real Ollama: model listed, actual model move (or recorded safe fallback), missing model, unavailable endpoint, timeout, reset/undo: NOT_RUN
- Real local OpenAI-compatible provider: model listed, actual model move (or recorded safe fallback), missing/unavailable/timeout and reset/undo: NOT_RUN
- Active frame interval p50/p95/p99 (target p95 <=33 ms), method/raw samples: NOT_MEASURED
- Click-to-visible p95 (target <=50 ms), synchronized method/raw samples: NOT_MEASURED
- Strict Expert wall-time <=2000 ms per sample, method/raw samples: NOT_MEASURED
- Paired P000 baseline on same machine/settings: NOT_RUN
- Clean-machine loader/dependency observations: NOT_RUN
- Failures, reproduction steps, actual model/server versions and timeout (no tokens or secrets):
A safe fallback is not proof of actual model-generated move. Process exit alone is not GUI UAT.
Do not replace unknown measurements with estimates. Review evidence/logs for private information before sharing.
"""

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

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("original_zip", type=Path, help="Original P008 Actions artifact ZIP (not the extracted inner archive)")
    parser.add_argument("--verify-only", action="store_true", help="Verify exact bytes, never launch or claim UAT")
    args = parser.parse_args()
    out = Path(tempfile.mkdtemp(prefix="P009-evidence-", dir=Path.cwd()))
    print("Evidence:", out, flush=True)
    (out/"operator.md").write_text(CHECKLIST, encoding="utf-8")
    report = {"schema":1, "head":HEAD, "accepted_app_head":APP_HEAD, "run":RUN, "attempt":1,
              "utc":datetime.datetime.now(datetime.timezone.utc).isoformat(),
              "system":platform.system(), "os_release":platform.release(), "machine":platform.machine(),
              "cpu_count":os.cpu_count(), "display":bool(os.environ.get("DISPLAY") or os.environ.get("WAYLAND_DISPLAY")),
              "verify_only":args.verify_only, "static_verification":"NOT_RUN",
              "launch":"NOT_RUN", "runtime_uat":"NOT_RUN", "exit_code":None}
    rc = 1
    try:
        name,p,data = verified_package(args.original_zip)
        report.update({"package_platform":name,"artifact_id":p["artifact_id"],"original_sha256":p["outer_sha"],
                       "archive_sha256":p["archive_sha"],"binary_sha256":p["binary_sha"]})
        with tempfile.TemporaryDirectory(prefix="caro-p009-") as tmp:
            app = Path(tmp)
            for filename, contents in data.items():
                target=app/filename
                target.write_bytes(contents)
                if filename == p["binary"]:
                    target.chmod(0o755)
                else:
                    (out/filename).write_bytes(contents)
                    require(digest((out/filename).read_bytes()) == digest(contents), "evidence copy rehash mismatch")
                require(digest(target.read_bytes()) == digest(contents), "extraction rehash mismatch")
            # Report PASS only after fresh extraction and retained evidence copies are rehashed.
            report["static_verification"] = "PASS"
            if args.verify_only:
                rc=0
            else:
                native = {"Windows":"windows-x64","Linux":"linux-x64"}.get(platform.system())
                require(native == name and platform.machine().lower() in ("amd64","x86_64"), "native OS/architecture mismatch")
                require(native != "linux-x64" or report["display"], "Linux desktop display unavailable")
                print("Close the app normally after the manual checklist. Do not enter secrets into logs.",flush=True)
                with (out/"stdout.log").open("wb") as stdout, (out/"stderr.log").open("wb") as stderr:
                    start=time.monotonic()
                    proc=subprocess.Popen([str(app/p["binary"])],cwd=str(app),stdout=stdout,stderr=stderr)
                    report["launch"]="PROCESS_STARTED"
                    try:
                        report["exit_code"]=proc.wait()
                    except KeyboardInterrupt:
                        proc.terminate()
                        proc.wait()
                        report["launch"]="INTERRUPTED"
                        raise
                    finally:
                        report["elapsed_seconds"]=round(time.monotonic()-start,3)
                    report["launch"]="PROCESS_EXITED"
                    rc=0 if report["exit_code"] == 0 else 1
                report["runtime_uat"]="OPERATOR_OBSERVATION_PENDING"
    except (Exception, KeyboardInterrupt) as exc:
        rc = 1
        report["error"]=str(exc) or type(exc).__name__
        if report["static_verification"] == "NOT_RUN":
            report["static_verification"]="FAIL"
        print("Blocked/error:", report["error"], file=sys.stderr)
    finally:
        (out/"report.json").write_text(json.dumps(report,indent=2,sort_keys=True)+"\n",encoding="utf-8")
        print(json.dumps(report,indent=2),flush=True)
        print("No runtime PASS asserted. Review evidence and complete operator.md after actual tests.",flush=True)
    return rc

if __name__ == "__main__":
    sys.exit(main())
