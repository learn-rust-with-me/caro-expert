"""Read-only x64 System32 import/export comparison. No DLL loads, package launch or loader emulation."""
from functools import lru_cache
import hashlib
import json
import os
from pathlib import Path
import re
import struct
import sys

root = Path(os.environ["SystemRoot"]) / "System32"


def read(fmt, buf, pos):
    return struct.unpack_from("<" + fmt, buf, pos)


def string(buf, pos):
    return buf[pos:buf.index(b"\0", pos)].decode("ascii")


def headers(name):
    if not re.fullmatch(r"[a-zA-Z0-9_.-]+\.dll", name):
        raise ValueError(name)
    b = (root / name).read_bytes()
    base, = read("I", b, 60)
    machine, n = read("HH", b, base+4)
    opt = base + 24
    if b[base:base+4] != b"PE\0\0" or machine != 0x8664 or read("H", b, opt)[0] != 523:
        raise ValueError(name)
    pos = opt + read("H", b, base+20)[0]
    sections = [read("8sIIII", b, pos + 40*i) for i in range(n)]
    return b, opt, sections


def contracts():
    b, _, secs = headers("apisetschema.dll")
    pos, = (p for k, _, _, _, p in secs if k.rstrip(b"\0") == b".apiset")
    v, size, _, count, start = read("5I", b, pos)
    if v != 6:
        raise ValueError("unsupported API set format")
    raw = b[pos:pos+size]
    def wide(off, length):
        return raw[off:off+length].decode("utf-16-le").lower()
    mapping = {}
    for i in range(count):
        _, off, length, hashed, values, n = read("6I", raw, start+24*i)
        key = wide(off, hashed)
        mapping[key] = {}
        for j in range(n):
            _, alias, alias_len, host, host_len = read("5I", raw, values+20*j)
            mapping[key][wide(alias,alias_len)] = wide(host,host_len)
    return mapping


api = contracts()


def resolve(dll, parent):
    dll = dll.lower()
    if not dll.endswith(".dll"):
        dll += ".dll"
    if not dll.startswith(("api-", "ext-")):
        return dll
    mapping = api.get(dll[:-4].rsplit("-", 1)[0], {})
    return mapping.get(parent, mapping.get(""))


@lru_cache(maxsize=None)
def parse(dll):
    b, opt, sections = headers(dll)
    def ptr(rva):
        for _, _, addr, size, pos in sections:
            if addr <= rva < addr + size:
                return rva - addr + pos
        raise ValueError((dll,rva))
    ex, length, imp, size = read("4I", b, opt+112)
    functions = {}
    if ex:
        first, slots, names, table, ids, ords = read("6I", b, ptr(ex)+16)
        for i, rva in enumerate(read(str(slots)+"I", b, ptr(table))):
            if rva:
                functions["#"+str(i+first)] = string(b,ptr(rva)) if ex <= rva < ex+length else ""
        for i in range(names):
            key = string(b, ptr(read("I", b, ptr(ids)+4*i)[0]))
            functions[key] = functions["#"+str(first+read("H", b, ptr(ords)+2*i)[0])]
    dependencies = []
    if imp:
        pos = ptr(imp)
        while True:
            thunk, _, _, name, iat = read("5I", b, pos)
            if not name:
                break
            dep = string(b,ptr(name)).lower()
            i = ptr(thunk or iat)
            while True:
                v, = read("Q", b, i)
                if not v:
                    break
                symbol = "#"+str(v & 65535) if v >> 63 else string(b,ptr(v)+2)
                dependencies.append((dep,symbol))
                i += 8
            pos += 20
    return functions, dependencies, hashlib.sha256(b).hexdigest()


def inspect(pairs):
    seen, failed, resolved, providers = set(), set(), set(), {}
    stack = [("caro-iced.exe", dll, name) for dll,name in pairs]
    forwards = 0
    while stack:
        parent, lib, key = stack.pop()
        if (parent,lib,key) in seen:
            continue
        seen.add((parent,lib,key))
        dll = resolve(lib,parent)
        if not dll or not (root/dll).is_file():
            failed.add((parent,lib,key))
            continue
        functions, deps, digest = parse(dll)
        if dll not in providers:
            providers[dll] = digest
            stack.extend((dll,d,k) for d,k in deps)
        if key not in functions:
            failed.add((parent,lib,key))
        elif functions[key]:
            d, k = functions[key].rsplit(".", 1)
            stack.append((dll,d.lower(),k))
            forwards += 1
        if parent == "caro-iced.exe" and key in functions:
            resolved.add((lib,key))
    return dict(requests=len(seen), direct=len(resolved), forwarders=forwards,
                unresolved_count=len(failed), unresolved=sorted(failed)[:30],
                api_hosts={k:resolve(k,"caro-iced.exe") for k,_ in pairs if k.startswith("api-")},
                system32_files=len(providers), sha256=providers)


if __name__ == "__main__":
    native = json.loads(Path(sys.argv[1]).read_bytes())
    pairs = [(d.lower(), row.split()[-1]) for d,v in native["pe_imports"].items()
             for row in v if not row.startswith("vma:")]
    print(json.dumps(inspect(pairs), indent=2, sort_keys=True))
