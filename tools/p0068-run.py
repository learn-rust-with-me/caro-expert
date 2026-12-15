#!/usr/bin/env python3
"""Run preregistered P006.8 comparisons; no engine modifications or selective reruns."""
import argparse
import csv
import hashlib
import json
import os
import pathlib
import platform
import subprocess
import sys
import time

BASE = "a722e481a9ebca5658d616e54b5a68cf6a8db4da"
ARCHIVE = "a531119b5b1faad1a797295b1f4422afbdbbe19b"
ARCHIVE_BLOBS = (
    "967bf9a7f231c89d5d68b41b716141516c5b1a7a",
    "129de79608a3f9d8d12016c2d6698bef3cec221d",
    "2bb192b4f9d33c237cb313b694753327d807a7a4",
    "b2f0fd8243ee00f051cdc7599e87147ac39c6492",
    "bfd3aa46502fb29b4bc31fa33238048beb704458",
    "cb55379e3524684098127c10a5ba05f726f093b9",
    "cf5e0fb62de7c1768445a334d21b3c9f5a38322c",
    "6aa34bdce21361472d31a1937f7cdd42d88802f3",
)
PINS = {
    "src/engine.rs": "9232adb759e11f45cf7f14b9d8b30aeae04d7b05",
    "src/board.rs": "0ae2d67fd24059df387801155d4df5136fa69e2d",
    "Cargo.lock": "f63d2ccd5e15fe72a0353f2d6d9ad4a217efd3e8",
    "Cargo.toml": "cd0ef076810998195c2aade6ad77c8f2f268ae0f",
}
FLAGS = ["--edition=2024", "-C", "opt-level=3", "-C", "lto=thin", "-C", "codegen-units=1"]
FIELDS = ("comparison", "arm", "case", "rep", "mode", "score", "move", "nodes",
          "qnodes", "wall_ns", "cpu_ns", "mono_start_ns", "mono_end_ns", "kind",
          "depth", "proof", "tactical", "danger", "escape")

def need(ok, message):
    if not ok:
        raise RuntimeError(message)

def output(*cmd):
    return subprocess.check_output(cmd, text=True).strip()

def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

def git_blob(data):
    return hashlib.sha1(("blob %d\0" % len(data)).encode() + data).hexdigest()

def manifest(root):
    files = sorted(p for p in root.rglob("*") if p.is_file() and p.name != "manifest.sha256")
    (root / "manifest.sha256").write_text("".join(
        f"{sha(p)}  {p.relative_to(root).as_posix()}\n" for p in files))

def listing(binary):
    rows = list(csv.DictReader(output(str(binary), "--list").splitlines()))
    need([int(r["case"]) for r in rows] == list(range(1353)), "case order")
    need(all(r["eligible"] in ("0", "1") for r in rows), "eligibility")
    ids = {int(r["case"]) for r in rows if r["eligible"] == "1"}
    need(len(ids) == 1022, "fixed corpus")
    return ids

def probe(root, core):
    cmd = ["perf", "record", "-e", "cpu-clock", "-F", "499", "--call-graph", "fp",
           "--clockid", "mono", "-o", str(root / "probe.perf.data"), "--",
           "taskset", "-c", str(core), sys.executable, "-c", "sum(range(20000000))"]
    try:
        version = output("perf", "version")
        p = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, timeout=45)
        available, detail = p.returncode == 0, p.stdout
    except (OSError, subprocess.SubprocessError) as e:
        available, detail, version = False, repr(e), "unavailable"
    (root / "perf-version.txt").write_text(version + "\n")
    (root / "perf-probe.txt").write_text(detail + "\n")
    (root / "perf-status.txt").write_text(("AVAILABLE_PROBE_ONLY" if available else "BLOCKED") + "\n")
    return available

class Worker:
    def __init__(self, binary, root, tag, core, freq=None):
        cmd = ["taskset", "-c", str(core), str(binary), "--serve-profile"]
        self.data = root / (tag + ".perf.data") if freq else None
        if freq:
            cmd = ["perf", "record", "-e", "cpu-clock", "-F", str(freq), "--call-graph",
                   "fp", "--clockid", "mono", "-o", str(self.data), "--"] + cmd
        self.log = (root / (tag + ".stderr.txt")).open("w")
        self.p = subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                  stderr=self.log, text=True, bufsize=1, start_new_session=True)
        try:
            need(self.p.stdout.readline().strip() == "ready", f"{tag}: driver startup failed")
        except BaseException:
            self.abort()
            raise

    def call(self, comparison, arm, mode, case, rep):
        self.p.stdin.write(f"{mode} {case}\n")
        self.p.stdin.flush()
        v = self.p.stdout.readline().strip().split(",")
        need(v[:2] == [str(case), mode], f"driver response {case}/{rep}/{arm}")
        row = dict.fromkeys(FIELDS, "-")
        row.update(comparison=comparison, arm=arm, case=case, rep=rep, mode=mode)
        if mode == "fixed":
            need(len(v) == 10, "fixed response schema")
            keys = ("score", "move", "nodes", "qnodes", "wall_ns", "cpu_ns", "mono_start_ns", "mono_end_ns")
        else:
            need(len(v) == 15, "full response schema")
            keys = ("move", "kind", "depth", "proof", "nodes", "qnodes", "tactical", "wall_ns",
                    "danger", "escape", "cpu_ns", "mono_start_ns", "mono_end_ns")
        row.update(zip(keys, v[2:]))
        return row

    def close(self):
        self.p.stdin.write("quit\n")
        self.p.stdin.flush()
        self.p.stdin.close()
        need(self.p.wait(timeout=90) == 0, "worker/perf failed")
        self.log.close()

    def abort(self):
        import signal
        if self.p.poll() is None:
            os.killpg(self.p.pid, signal.SIGKILL)
            self.p.wait()
        self.log.close()

def compare(root, name, left, right, core, eligible, cases, mode, freq=None):
    tag = f"{name}-{mode}"
    path = root / (tag + ".csv")
    workers = []
    try:
        workers.append(Worker(left, root, tag+"-A", core))
        workers.append(Worker(right, root, tag+"-B", core, freq))
        with path.open("w", newline="") as f:
            w = csv.DictWriter(f, FIELDS)
            w.writeheader()
            for case in cases:
                if mode == "fixed" and case not in eligible:
                    continue
                for rep in range(3 if mode == "fixed" else 1):
                    order = (0, 1) if (case // 8 + rep) % 2 == 0 else (1, 0)
                    for arm in order:
                        w.writerow(workers[arm].call(name, "AB"[arm], mode, case, rep))
                        f.flush()
        for worker in workers:
            worker.close()
        if freq:
            # Preserve raw perf.data and symbolized stacks; never use inclusive report percentages.
            with (root / (tag + ".stacks.txt")).open("w") as f, (root / (tag + ".script.stderr.txt")).open("w") as err:
                subprocess.run(["perf", "script", "-i", str(workers[1].data), "--ns", "--inline", "--show-lost-events",
                                "-F", "time,period,event,ip,sym,dso"], stdout=f, stderr=err, check=True)
    finally:
        for worker in workers:
            if worker.p.poll() is None:
                worker.abort()

def main():
    p = argparse.ArgumentParser()
    p.add_argument("--out", type=pathlib.Path, required=True)
    p.add_argument("--shard", type=int, choices=range(8), required=True)
    p.add_argument("--head", required=True)
    p.add_argument("--run", required=True)
    p.add_argument("--attempt", type=int, required=True)
    p.add_argument("--profile", action="store_true", help="Require real perf permission; no privilege changes")
    a = p.parse_args()
    need(platform.system() == "Linux" and sys.maxsize > 2**32, "64-bit Linux required")
    root = a.out.resolve()
    root.mkdir(parents=True, exist_ok=False)
    try:
        need(output("git", "rev-parse", "HEAD") == a.head, "exact HEAD")
        subprocess.run(["git", "diff", "--exit-code", "HEAD", "--"], check=True)
        subprocess.run(["git", "diff", "--exit-code", BASE, "HEAD", "--", "src",
                        "Cargo.toml", "Cargo.lock", "docs/evidence/p0065-403b06b",
                        "examples/support/fixed_depth.inc.rs", "tools/verify-p0066.py",
                        "tools/check-p0066-proofs.py"], check=True)
        for path, expected in PINS.items():
            need(git_blob(pathlib.Path(path).read_bytes()) == expected, "frozen blob "+path)
        archive_path = f"docs/evidence/p0067-bfe556c/ab/p0067-ab-{a.shard}-a1/ab.csv"
        archived = subprocess.check_output(["git", "show", f"{ARCHIVE}:{archive_path}"])
        need(git_blob(archived) == ARCHIVE_BLOBS[a.shard], "archived tuple blob")
        (root / "archive.csv").write_bytes(archived)
        cores = sorted(os.sched_getaffinity(0))
        core = cores[0]
        meta = dict(head=a.head, run=a.run, attempt=a.attempt, shard=a.shard, worker=1,
                    budget_ms=1700, fixed_depth=4, fixed_repeats=3, corpus="403b06b904246d12cc046985e1b823a7b363964d",
                    base=BASE, archive=ARCHIVE, pins=PINS, affinity=cores, worker_cpu=core,
                    flags=FLAGS, symbol_flags=["-C", "debuginfo=2", "-C", "force-frame-pointers=yes"],
                    profile_requested=a.profile)
        (root / "meta.json").write_text(json.dumps(meta, indent=2)+"\n")
        for name, command in (("cpu", ("lscpu",)), ("kernel", ("uname", "-a")),
                              ("toolchain", ("rustc", "-Vv")), ("os", ("cat", "/etc/os-release"))):
            (root / (name+".txt")).write_text(output(*command)+"\n")
        available = probe(root, core)
        if a.profile:
            need(available, "BLOCKED: perf unavailable; use a host with existing permission")
        native, symbol = root / "native.bin", root / "symbol.bin"
        for binary, extra in ((native, []), (symbol, meta["symbol_flags"])):
            subprocess.run(["rustc", *FLAGS, *extra, "examples/p0068_profile.rs", "-o", str(binary)], check=True)
        (root / "binaries.sha256").write_text(f"{sha(native)}  native.bin\n{sha(symbol)}  symbol.bin\n")
        eligible = listing(native)
        need(eligible == listing(symbol), "native/symbol corpus mismatch")
        ids = list(range(a.shard, 1353, 8))
        for mode in ("fixed", "full"):
            compare(root, "flags", native, symbol, core, eligible, ids, mode)
        if a.profile:
            for freq in (499, 199):
                for mode in ("fixed", "full"):
                    compare(root, f"sample{freq}", symbol, symbol, core, eligible, ids, mode, freq)
        (root / "execution-status.txt").write_text("COMPLETE_RAW_ONLY\n")
    except BaseException as e:
        (root / "execution-status.txt").write_text("INCOMPLETE\n"+repr(e)+"\n")
        raise
    finally:
        manifest(root)

if __name__ == "__main__":
    main()
