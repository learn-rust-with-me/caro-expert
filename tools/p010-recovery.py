#!/usr/bin/env python3
"""Recover exact-revision upstream notice candidates, never grant clearance."""
import argparse, hashlib, importlib.util, io, json, pathlib, re, subprocess, tarfile, tempfile, tomllib
from collections import Counter
import csv, urllib.error, urllib.request, zipfile

P=pathlib.Path
spec=importlib.util.spec_from_file_location("notice",P(__file__).with_name("p010-notices.py"))
m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m)
def sha(b): return hashlib.sha256(b).hexdigest()
def need(ok,msg):
    if not ok: raise ValueError(msg)
def git(*a):
    return subprocess.check_output(["git",*map(str,a)],stderr=subprocess.PIPE,timeout=90)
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
HEXF_REV = "4225763d744183d720f575ae96d04161b4d08ea0"
HEXF_SOURCE = "511b164642efe470e88323b8afe0274e797805ff2441f0173b5b005ad4b4d1b1"
def package_path(row,repo,commit,sub,read):
    # Correct only the evidenced monorepo mapping; never guess other paths.
    if (row["name"],row["version"],repo,commit,sub)==("hexf-parse","0.2.1","https://github.com/lifthrasiir/hexf",HEXF_REV,""):
        candidate=tomllib.loads(read("parse/Cargo.toml").decode())["package"]
        need(candidate["name"]==row["name"] and candidate["version"]==row["version"] and candidate["license"]=="CC0-1.0","hexf subpackage manifest mismatch")
        need(sha(read("parse/src/lib.rs"))==HEXF_SOURCE,"hexf upstream source pin mismatch")
        return "parse"
    return sub
def commit_probe(repo,commit):
    # Diagnostic only; never substitute a different commit or use a returned archive.
    url="https://api.github.com/repos/"+repo.removeprefix("https://github.com/").rstrip("/")+"/commits/"+commit
    request=urllib.request.Request(url,headers={"Accept":"application/vnd.github+json","User-Agent":"caro-p010-audit"})
    try:
        with urllib.request.urlopen(request,timeout=20) as response:
            body=json.load(response)
            return {"http_status":response.status,"returned_sha":body.get("sha"),"exact_match":body.get("sha")==commit}
    except urllib.error.HTTPError as e:
        return {"http_status":e.code,"message":e.read(2048).decode("utf-8",errors="replace")}
    except (OSError,ValueError) as e:
        return {"error":str(e)}
def exact_byte_matches(resource,binary):
    need(bool(resource),"empty resource cannot establish inclusion")
    offsets=[];start=0
    while len(offsets)<16:
        offset=binary.find(resource,start)
        if offset<0:break
        offsets.append(offset);start=offset+1
    return {"status":"EXACT_CONTIGUOUS_BYTES_PRESENT" if offsets else "NO_EXACT_CONTIGUOUS_MATCH",
            "offsets":offsets,"more_matches":bool(offsets and binary.find(resource,start)>=0),
            "scope":"raw byte search only; absence is not proof of exclusion; presence is not proof of execution"}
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
        result.update(repository=repo,commit=commit,path_in_vcs=sub,
                      vcs_metadata=store(out,data[".cargo_vcs_info.json"]))
        need(manifest["name"]==row["name"] and str(manifest["version"])==row["version"],"crate manifest identity mismatch")
        with tempfile.TemporaryDirectory() as tmp:
            git("init","-q",tmp)
            git("-C",tmp,"-c","protocol.file.allow=never","fetch","--depth=1",repo,commit)
            need(git("-C",tmp,"rev-parse","FETCH_HEAD").decode().strip()==commit,"wrong upstream commit")
            paths=git("-C",tmp,"ls-tree","-r","--name-only",commit).decode().splitlines()
            def read(path):return git("-C",tmp,"show",commit+":"+path)
            effective=package_path(row,repo,commit,sub,read)
            result["effective_package_path"]=effective
            if effective!=sub:
                result["upstream_manifest"]={"path":effective+"/Cargo.toml",**store(out,read(effective+"/Cargo.toml"))}
            sub=effective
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
            corroborated=bool(samples) and all(x["match"] for x in samples)
            if result["texts"] and corroborated:
                result["status"]="EXACT_REVISION_TEXT_CANDIDATES"
            elif corroborated and result.get("upstream_manifest"):
                result["status"]="UPSTREAM_DECLARATION_AND_SOURCE_MATCH_TEXT_MISSING"
            else:
                result["status"]="OPEN_INSUFFICIENT_CORROBORATION"
    except (KeyError,ValueError,subprocess.CalledProcessError,subprocess.TimeoutExpired,OSError) as e:
        result["reason"]=str(e)[:1000]
        if isinstance(e,subprocess.CalledProcessError):
            result["git_stderr"]=(e.stderr or b"").decode("utf-8",errors="replace")[:4096]
        if result.get("repository") and result.get("commit") and isinstance(e,(subprocess.CalledProcessError,subprocess.TimeoutExpired)):
            result["exact_commit_api_probe"]=commit_probe(result["repository"],result["commit"])
    return result
def resources(row,data,out,binaries):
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
                        "binary_byte_search":{platform:exact_byte_matches(b,binary) for platform,binary in binaries.items()} if b else {},
                        "binary_inclusion":"EXACT_BYTES_PRESENT" if b and any(b in binary for binary in binaries.values()) else "NOT_ESTABLISHED"})
    return {"name":row["name"],"version":row["version"],"resources":records,"obligations":"REVIEW_REQUIRED"}
def verified_zip(path,pin):
    need(sha(path.read_bytes())==pin,"wrong original artifact: "+str(path))
    z=zipfile.ZipFile(path)
    need(z.testzip() is None and len(z.namelist())==len(set(z.namelist())),"ZIP CRC or duplicate member")
    return z
def graph(path,pin,platform):
    with verified_zip(path,pin) as z:
        report=json.loads(z.read("feature-reachability.json"))
        need(report["platform"]==platform,"wrong feature platform")
        result={}
        for scope in ("normal","normal_build"):
            raw=z.read(scope+"-tree.txt").decode()
            need("\x1b" not in raw,"unexpected ANSI")
            result[scope]=set(m.parse_tree(raw))
            need(len(result[scope])==report["graph_sizes"][scope],"feature graph count mismatch")
        return result
def matrix(rows,missing,assets,graphs,out):
    gap={(x["name"],x["version"]):x for x in missing}
    res={(x["name"],x["version"]):x for x in assets}
    fields=["name","version","source","crate_sha256","license_expression","inventory_platforms","normal_graph_platforms","normal_build_graph_platforms",
            "archive_text_count","upstream_text_count","text_status","upstream_revision","resource_count","exact_byte_hit_paths","obligation_review","additional_review","license_selection","legal_clearance"]
    with (out/"obligation-review.csv").open("w",encoding="utf-8",newline="") as f:
        writer=csv.writer(f);writer.writerow(fields)
        for r in rows:
            k=(r["name"],r["version"]);u=gap.get(k,{});a=res.get(k,{});notes=[]
            if r["name"] in {"lyon","lyon_algorithms","lyon_geom","lyon_path","lyon_tessellation"}:notes.append("Apache upstream file is a short notice/link; full terms and alternative remain unresolved")
            if r["name"]=="svg_fmt":notes.append("MIT text recovered; legacy dual declaration unresolved")
            if r["name"]=="iced_graphics":notes.append("Fira Sans OFL metadata; Iced Icons origin/license and attribution unresolved")
            if r["name"]=="sctk-adwaita":notes.append("Cantarell OFL metadata; full terms and attribution review")
            if a:notes.append("Resource obligations remain open; no-match does not prove exclusion")
            hits=[p+":"+v["path"] for v in a.get("resources",[]) for p,b in v.get("binary_byte_search",{}).items() if b["status"]=="EXACT_CONTIGUOUS_BYTES_PRESENT"]
            writer.writerow([*k,r["source"],r["crate_sha256"],r["package_license"],";".join(r["platforms"]),
                ";".join(p for p,g in graphs.items() if k in g["normal"]),";".join(p for p,g in graphs.items() if k in g["normal_build"]),
                len(r["legal_text_candidates"]),len(u.get("texts",[])),u.get("status","ARCHIVE_NAMED_TEXT_CANDIDATES"),
                u.get("commit",""),len(a.get("resources",[])),";".join(hits),";".join(r["obligation_review"]),";".join(notes),"NOT_SELECTED","NOT_ESTABLISHED"])
def main():
    a=argparse.ArgumentParser();a.add_argument("--notices",type=P,required=True);a.add_argument("--cache",type=P,required=True);a.add_argument("--out",type=P,required=True)
    for option in ("windows","linux","windows-graph","linux-graph","previous"):a.add_argument("--"+option,type=P,required=True)
    args=a.parse_args()
    args.out.mkdir(parents=True,exist_ok=True)
    lock=m.security.frozen_lock()
    locked={(x["name"],x["version"],x.get("source")):x.get("checksum") for x in lock}
    with __import__("zipfile").ZipFile(args.notices) as z:
        need(sha(args.notices.read_bytes())=="8e86ecc9e36bc6369716aada77065995f1084092f4d71b2a36d3d68fabe28b3f","wrong notice artifact")
        report=json.loads(z.read("notice-index.json"))
    with verified_zip(args.previous,"60fe27cc0547d4678b2a1c67215aba7f3d2281b75095eb1c301afe47db334494") as previous:
        prior=json.loads(previous.read("recovery.json"))
    need(prior["head"]=="43c83b86b3841b3721e1231bc6ecc10655bc58ff","wrong recovery baseline")
    prior_rows={(x["name"],x["version"]):x for x in prior["missing_text"]}
    binaries={}
    for platform,path in (("windows-x64",args.windows),("linux-x64",args.linux)):
        p,pin,files=m.p009.verified_package(path);need(p==platform,"wrong package platform");binaries[p]=files[pin["binary"]]
    graphs={"windows-x64":graph(args.windows_graph,"277213467eed64064e4c84f3f084d9145b6542b0cee37dce1bc6e8daef5b064f","windows-x64"),
            "linux-x64":graph(args.linux_graph,"f357ec6619f8d95881249379f2ccd2dafe706497bfff6d934640ea0a897088e3","linux-x64")}
    missing=[]; assets=[]
    for row in report["rows"]:
        need(locked[(row["name"],row["version"],row["source"])]==row["crate_sha256"],"lock mismatch")
        gap="NO_NONEMPTY_NAMED_LEGAL_TEXT_FOUND" in row["evidence_flags"]
        if not gap and not row["resource_review_paths"]:continue
        data=read_archive(args.cache,row)
        if gap:
            recovered=recover(row,data,args.out)
            old=prior_rows[(row["name"],row["version"])]
            need(recovered.get("commit")==old.get("commit") and recovered.get("repository")==old.get("repository") and recovered["crate_sha256"]==old["crate_sha256"],"recovery baseline identity drift")
            recovered["prior_status"]=old["status"];missing.append(recovered)
        if row["resource_review_paths"]:assets.append(resources(row,data,args.out,binaries))
    need(len(missing)==20 and len(assets)==11,"queue mismatch")
    need(len(report["rows"])==274,"matrix identity count mismatch")
    matrix(report["rows"],missing,assets,graphs,args.out)
    result={"schema":2,"head":m.security.git("rev-parse","HEAD").decode().strip(),"missing_text":missing,"resources":assets,
            "counts":dict(Counter(x["status"] for x in missing)),"root_license":"NOT_DECLARED","distribution":"BLOCKED"}
    result["matrix_sha256"]=sha((args.out/"obligation-review.csv").read_bytes())
    result["exact_byte_hits"]=sum(v["status"]=="EXACT_CONTIGUOUS_BYTES_PRESENT" for x in assets for a in x["resources"] for v in a.get("binary_byte_search",{}).values())
    result["binary_sha256"]={p:sha(b) for p,b in binaries.items()}
    (args.out/"recovery.json").write_text(json.dumps(result,indent=2,sort_keys=True)+"\n")
    print("Resource binary byte hits:",result["exact_byte_hits"],"; 274 obligation rows")
    print(json.dumps(result["counts"]));print("20 recovery records; 11 resource records; distribution BLOCKED")
if __name__=="__main__":main()
