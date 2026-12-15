#!/usr/bin/env python3
"""Recover exact-revision upstream notice candidates, never grant clearance."""
import argparse, hashlib, importlib.util, io, json, pathlib, re, subprocess, tarfile, tempfile, tomllib
from collections import Counter

P=pathlib.Path
spec=importlib.util.spec_from_file_location("notice",P(__file__).with_name("p010-notices.py"))
m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m)
def sha(b): return hashlib.sha256(b).hexdigest()
def need(ok,msg):
    if not ok: raise ValueError(msg)
def git(*a):
    return subprocess.check_output(["git",*map(str,a)],stderr=subprocess.PIPE)
def read_archive(cache,row):
    files=list(cache.glob("*/"+row["name"]+"-"+row["version"]+".crate"))
    need(len(files)==1,"missing or ambiguous crate")
    raw=files[0].read_bytes();need(sha(raw)==row["crate_sha256"],"crate checksum mismatch")
    prefix=row["name"]+"-"+row["version"]+"/"
    data={}
    with tarfile.open(fileobj=io.BytesIO(raw),mode="r:gz") as t:
        for x in t:
            if not x.isfile(): continue
            need(x.name.startswith(prefix),"wrong archive prefix")
            name=x.name[len(prefix):]
            need(all(k not in ("",".","..") for k in name.split("/")) and "\\" not in name and name not in data,"unsafe member")
            if x.size<=32*1024*1024: data[name]=t.extractfile(x).read()
    return data
def store(out,b):
    h=sha(b);p=out/"texts"/h;p.parent.mkdir(exist_ok=True)
    if p.exists():need(p.read_bytes()==b,"blob conflict")
    else:p.write_bytes(b)
    return {"sha256":h,"size":len(b),"blob":"texts/"+h}
def recover(row,data,out):
    result={"name":row["name"],"version":row["version"],"crate_sha256":row["crate_sha256"],"status":"OPEN","texts":[]}
    try:
        manifest=tomllib.loads(data["Cargo.toml"].decode())["package"]
        vcs=json.loads(data[".cargo_vcs_info.json"])
        commit=vcs["git"]["sha1"]; sub=vcs.get("path_in_vcs","")
        repo=manifest["repository"]
        need(re.fullmatch(r"https://github\.com/[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+/?",repo) is not None,"repository not allowlisted")
        need(re.fullmatch(r"[a-f0-9]{40}",commit) is not None and not vcs["git"].get("dirty",False),"unusable VCS revision")
        need(not sub.startswith("/") and all(x not in (".","..") for x in sub.split("/")) and "\\" not in sub,"unsafe VCS path")
        result.update(repository=repo,commit=commit,path_in_vcs=sub)
        with tempfile.TemporaryDirectory() as tmp:
            git("init","-q",tmp)
            git("-C",tmp,"-c","protocol.file.allow=never","fetch","--depth=1",repo,commit)
            need(git("-C",tmp,"rev-parse","FETCH_HEAD").decode().strip()==commit,"wrong upstream commit")
            paths=git("-C",tmp,"ls-tree","-r","--name-only",commit).decode().splitlines()
            parents={""}; parts=sub.strip("/").split("/") if sub else []
            parents.update("/".join(parts[:i]) for i in range(1,len(parts)+1))
            # Only ancestor license files and exact package subtree candidates.
            for path in paths:
                parent,_,name=path.rpartition("/")
                if not (parent in parents or (sub and path.startswith(sub.rstrip("/")+"/"))):continue
                if not re.match(r"^(licen[cs]e|copying|copyright|notice|unlicense|ofl)(?:$|[._ -].*)",name,re.I):continue
                b=git("-C",tmp,"show",commit+":"+path)
                if b.strip() and len(b)<=16*1024*1024:result["texts"].append({"path":path,**store(out,b)})
            # Corroborate crate VCS metadata with matching published source files.
            samples=[]
            for name,b in sorted(data.items()):
                if not name.endswith(".rs") or not name.startswith("src/"):continue
                path=(sub.rstrip("/")+"/" if sub else "")+name
                if path not in paths:continue
                upstream=git("-C",tmp,"show",commit+":"+path)
                samples.append({"path":path,"crate_sha256":sha(b),"upstream_sha256":sha(upstream),"match":b==upstream})
                if len(samples)>=5:break
            result["source_samples"]=samples
            result["status"]="EXACT_REVISION_TEXT_CANDIDATES" if result["texts"] and any(x["match"] for x in samples) else "OPEN_INSUFFICIENT_CORROBORATION"
    except (KeyError,ValueError,subprocess.CalledProcessError,OSError) as e:
        result["reason"]=str(e)[:500]
    return result
def resources(row,data,out):
    paths=row["resource_review_paths"]; records=[]
    for path in paths:
        if path not in data:
            records.append({"path":path,"status":"OPEN_NOT_CAPTURED"});continue
        b=data[path]; matches=[]
        for name,raw in data.items():
            if name.endswith(".rs") and path.rsplit("/",1)[-1].encode() in raw:
                matches.append({"source_path":name,"source_sha256":sha(raw)})
        records.append({"path":path,"sha256":sha(b),"size":len(b),"source_filename_references":matches,
                        "scope":"TEST_OR_EXAMPLE_PATH" if path.startswith(("tests/","examples/")) else "POTENTIAL_PRODUCTION_RESOURCE",
                        "binary_inclusion":"NOT_ESTABLISHED"})
    return {"name":row["name"],"version":row["version"],"resources":records,"obligations":"REVIEW_REQUIRED"}
def main():
    a=argparse.ArgumentParser();a.add_argument("--notices",type=P,required=True);a.add_argument("--cache",type=P,required=True);a.add_argument("--out",type=P,required=True);args=a.parse_args()
    args.out.mkdir(parents=True,exist_ok=True)
    lock=m.security.frozen_lock()
    locked={(x["name"],x["version"],x.get("source")):x.get("checksum") for x in lock}
    with __import__("zipfile").ZipFile(args.notices) as z:
        need(sha(args.notices.read_bytes())=="8e86ecc9e36bc6369716aada77065995f1084092f4d71b2a36d3d68fabe28b3f","wrong notice artifact")
        report=json.loads(z.read("notice-index.json"))
    missing=[]; assets=[]
    for row in report["rows"]:
        need(locked[(row["name"],row["version"],row["source"])]==row["crate_sha256"],"lock mismatch")
        gap="NO_NONEMPTY_NAMED_LEGAL_TEXT_FOUND" in row["evidence_flags"]
        if not gap and not row["resource_review_paths"]:continue
        data=read_archive(args.cache,row)
        if gap:missing.append(recover(row,data,args.out))
        if row["resource_review_paths"]:assets.append(resources(row,data,args.out))
    need(len(missing)==20 and len(assets)==11,"queue mismatch")
    result={"schema":1,"head":m.security.git("rev-parse","HEAD").decode().strip(),"missing_text":missing,"resources":assets,
            "counts":dict(Counter(x["status"] for x in missing)),"root_license":"NOT_DECLARED","distribution":"BLOCKED"}
    (args.out/"recovery.json").write_text(json.dumps(result,indent=2,sort_keys=True)+"\n")
    print(json.dumps(result["counts"]));print("20 recovery records; 11 resource records; distribution BLOCKED")
if __name__=="__main__":main()
