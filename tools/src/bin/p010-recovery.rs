//! Recover pinned upstream license candidates without granting clearance.
use caro_tools::{
    Flags, Result, archive, capture, file_sha, notice_audit, p009, require, root, security_audit,
    sha, text,
};
use memchr::memmem;
use regex::Regex;
use serde_json::{Value as V, json};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Read},
    path::Path,
    process::Command,
};
type Files = BTreeMap<String, Vec<u8>>;
fn s<'a>(v: &'a V, k: &str) -> Result<&'a str> {
    v[k].as_str().ok_or_else(|| format!("missing {k}").into())
}
fn list(v: &V) -> Result<&Vec<V>> {
    v.as_array().ok_or("expected list".into())
}
fn pinned(path: &Path, pin: &str) -> Result<Files> {
    require(file_sha(path)? == pin, "artifact digest mismatch")?;
    let mut z = archive::open_zip(path)?;
    let mut files = Files::new();
    for i in 0..z.len() {
        let mut f = z.by_index(i)?;
        if matches!(
            f.name(),
            "notice-index.json"
                | "recovery.json"
                | "feature-reachability.json"
                | "normal-tree.txt"
                | "normal_build-tree.txt"
        ) {
            f.read_to_end(files.entry(f.name().to_owned()).or_default())?;
        } else {
            io::copy(&mut f, &mut io::sink())?;
        }
    }
    Ok(files)
}
fn read_archive(cache: &Path, row: &V) -> Result<Files> {
    let id = format!("{}-{}", s(row, "name")?, s(row, "version")?);
    let mut paths = vec![];
    for dir in fs::read_dir(cache)? {
        let path = dir?.path().join(format!("{id}.crate"));
        if path.is_file() {
            paths.push(path)
        }
    }
    require(paths.len() == 1, "missing or ambiguous crate")?;
    let raw = fs::read(&paths[0])?;
    require(sha(&raw) == row["crate_sha256"], "crate checksum mismatch")?;
    let mut files = Files::new();
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(raw.as_slice()));
    for item in tar.entries()? {
        let mut file = item?;
        if !file.header().entry_type().is_file() {
            continue;
        }
        let path = file.path_bytes();
        let name = std::str::from_utf8(&path)?
            .strip_prefix(&format!("{id}/"))
            .ok_or("wrong archive prefix")?
            .to_owned();
        require(
            !name.contains('\\')
                && !name.split('/').any(|x| matches!(x, "" | "." | ".."))
                && !files.contains_key(&name),
            "unsafe member",
        )?;
        if file.size() <= 32 * 1024 * 1024 {
            file.read_to_end(files.entry(name).or_default())?;
        }
    }
    Ok(files)
}
fn store(out: &Path, b: &[u8]) -> Result<V> {
    let digest = sha(b);
    let blob = format!("texts/{digest}");
    let path = out.join(&blob);
    if path.exists() {
        require(fs::read(path)? == b, "blob conflict")?
    } else {
        fs::write(path, b)?
    }
    Ok(json!({"sha256":digest,"blob":blob,"size":b.len()}))
}
const REV: &str = "4225763d744183d720f575ae96d04161b4d08ea0";
const SOURCE: &str = "511b164642efe470e88323b8afe0274e797805ff2441f0173b5b005ad4b4d1b1";
fn manifest(b: &[u8]) -> Result<V> {
    let v: toml::Value = toml::from_str(std::str::from_utf8(b)?)?;
    Ok(serde_json::to_value(
        v.get("package").ok_or("missing package")?,
    )?)
}
fn package_path<'a>(
    r: &V,
    repo: &str,
    rev: &str,
    sub: &'a str,
    read: impl Fn(&str) -> Result<Vec<u8>>,
    pin: &str,
) -> Result<&'a str> {
    if (s(r, "name")?, s(r, "version")?, repo, rev, sub)
        == (
            "hexf-parse",
            "0.2.1",
            "https://github.com/lifthrasiir/hexf",
            REV,
            "",
        )
    {
        let m = manifest(&read("parse/Cargo.toml")?)?;
        require(
            m["name"] == r["name"] && m["version"] == r["version"] && m["license"] == "CC0-1.0",
            "hexf manifest mismatch",
        )?;
        require(
            sha(&read("parse/src/lib.rs")?) == pin,
            "hexf source mismatch",
        )?;
        return Ok("parse");
    }
    Ok(sub)
}
fn probe(repo: &str, rev: &str) -> Result<V> {
    let url = format!(
        "https://api.github.com/repos/{}/commits/{rev}",
        repo.trim_start_matches("https://github.com/")
            .trim_end_matches('/')
    );
    let raw = text(Command::new("curl").args([
        "-sS",
        "--max-time",
        "20",
        "-H",
        "Accept: application/vnd.github+json",
        "-w",
        "\n%{http_code}",
        &url,
    ]))?;
    let (body, status) = raw.rsplit_once('\n').ok_or("missing HTTP status")?;
    let code = status.parse::<u16>()?;
    if code != 200 {
        return Ok(
            json!({"http_status":code,"message":body.chars().take(2048).collect::<String>()}),
        );
    }
    let data: V = serde_json::from_str(body)?;
    Ok(json!({"http_status":code,"returned_sha":data["sha"],"exact_match":data["sha"]==rev}))
}
fn recover(r: &V, files: &Files, out: &Path) -> V {
    let mut result = json!({"name":r["name"],"version":r["version"],"crate_sha256":r["crate_sha256"],"status":"OPEN","texts":[]});
    let attempt = (|| -> Result<()> {
        let m = manifest(files.get("Cargo.toml").ok_or("missing manifest")?)?;
        let raw = files
            .get(".cargo_vcs_info.json")
            .ok_or("missing VCS metadata")?;
        let vcs: V = serde_json::from_slice(raw)?;
        let rev = s(&vcs["git"], "sha1")?;
        let repo = s(&m, "repository")?;
        let sub = vcs["path_in_vcs"].as_str().unwrap_or("");
        require(
            Regex::new(r"^https://github\.com/[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+/?$")?.is_match(repo),
            "repository not allowlisted",
        )?;
        require(
            Regex::new("^[a-f0-9]{40}$")?.is_match(rev)
                && vcs["git"].get("dirty").is_none_or(|x| x == false),
            "invalid revision",
        )?;
        require(
            !sub.starts_with('/')
                && !sub.contains('\\')
                && !sub.split('/').any(|x| matches!(x, "." | "..")),
            "unsafe VCS path",
        )?;
        result["repository"] = json!(repo);
        result["commit"] = json!(rev);
        result["path_in_vcs"] = json!(sub);
        result["vcs_metadata"] = store(out, raw)?;
        require(
            m["name"] == r["name"] && m["version"] == r["version"],
            "crate manifest identity mismatch",
        )?;
        let dir = tempfile::tempdir()?;
        let git = |args: &[&str]| {
            capture(
                Command::new("timeout")
                    .current_dir(dir.path())
                    .args(["90", "git"])
                    .args(args),
            )
        };
        git(&["init", "-q"])?;
        git(&[
            "-c",
            "protocol.file.allow=never",
            "fetch",
            "--depth=1",
            repo,
            rev,
        ])?;
        require(
            String::from_utf8(git(&["rev-parse", "FETCH_HEAD"])?)?.trim() == rev,
            "wrong commit",
        )?;
        let tree = String::from_utf8(git(&["ls-tree", "-r", "--name-only", rev])?)?;
        let read = |p: &str| git(&["show", &format!("{rev}:{p}")]);
        let effective = package_path(r, repo, rev, sub, read, SOURCE)?;
        result["effective_package_path"] = json!(effective);
        if effective != sub {
            let p = format!("{effective}/Cargo.toml");
            let mut blob = store(out, &read(&p)?)?;
            blob["path"] = json!(p);
            result["upstream_manifest"] = blob;
        }
        let sub = Path::new(effective);
        let re = Regex::new(r"(?i)^(licen[cs]e|copying|copyright|notice|unlicense|ofl)($|[._ -])")?;
        for path in tree.lines() {
            let (parent, name) = path.rsplit_once('/').unwrap_or(("", path));
            if !(sub.starts_with(parent)
                || (!effective.is_empty() && Path::new(path).starts_with(sub)))
                || !re.is_match(name)
            {
                continue;
            }
            let bytes = read(path)?;
            if !bytes.trim_ascii().is_empty() && bytes.len() <= 16 * 1024 * 1024 {
                let mut blob = store(out, &bytes)?;
                blob["path"] = json!(path);
                result["texts"].as_array_mut().unwrap().push(blob);
            }
        }
        let mut samples = vec![];
        for (name, b) in files {
            if !name.starts_with("src/") || !name.ends_with(".rs") {
                continue;
            }
            let p = if effective.is_empty() {
                name.clone()
            } else {
                format!("{effective}/{name}")
            };
            if !tree.lines().any(|x| x == p) {
                continue;
            }
            let data = read(&p)?;
            samples.push(json!({"path":p,"crate_sha256":sha(b),"upstream_sha256":sha(&data),"match":*b==data}));
            if samples.len() == 5 {
                break;
            }
        }
        let ok = !samples.is_empty() && samples.iter().all(|x| x["match"] == true);
        result["source_samples"] = json!(samples);
        result["status"] = json!(if ok && !list(&result["texts"])?.is_empty() {
            "EXACT_REVISION_TEXT_CANDIDATES"
        } else if ok && result.get("upstream_manifest").is_some() {
            "UPSTREAM_DECLARATION_AND_SOURCE_MATCH_TEXT_MISSING"
        } else {
            "OPEN_INSUFFICIENT_CORROBORATION"
        });
        Ok(())
    })();
    if let Err(err) = attempt {
        let msg = err.to_string();
        result["reason"] = json!(msg.chars().take(1000).collect::<String>());
        if msg.contains("failed (")
            && let (Ok(repo), Ok(rev)) = (s(&result, "repository"), s(&result, "commit"))
        {
            let diagnostic = probe(repo, rev).unwrap_or_else(|e| json!({"error":e.to_string()}));
            result["git_stderr"] = json!(msg.chars().take(4096).collect::<String>());
            result["exact_commit_api_probe"] = diagnostic;
        }
    }
    result
}

fn search(resource: &[u8], binary: &[u8]) -> Result<V> {
    require(!resource.is_empty(), "empty resource")?;
    let finder = memmem::Finder::new(resource);
    let mut start = 0;
    let mut offsets = vec![];
    while offsets.len() < 16 {
        let Some(i) = finder.find(&binary[start..]) else {
            break;
        };
        offsets.push(i + start);
        start += i + 1;
    }
    Ok(
        json!({"status":if offsets.is_empty(){"NO_EXACT_CONTIGUOUS_MATCH"}else{"EXACT_CONTIGUOUS_BYTES_PRESENT"},"offsets":offsets,"more_matches":offsets.len()==16&&finder.find(&binary[start..]).is_some(),"scope":"raw byte search only; absence is not proof of exclusion; presence is not proof of execution"}),
    )
}
fn resources(row: &V, files: &Files, binaries: &Files) -> Result<V> {
    let mut records = vec![];
    for path in list(&row["resource_review_paths"])? {
        let p = path.as_str().ok_or("bad path")?;
        let Some(data) = files.get(p) else {
            records.push(json!({"path":p,"status":"OPEN_NOT_CAPTURED"}));
            continue;
        };
        let name = p.rsplit('/').next().unwrap().as_bytes();
        let refs: Vec<_> = files
            .iter()
            .filter(|(n, b)| n.ends_with(".rs") && memmem::find(b, name).is_some())
            .map(|(n, b)| json!({"source_path":n,"source_sha256":sha(b)}))
            .collect();
        let mut matches = json!({});
        let mut hit = false;
        if !data.is_empty() {
            for (platform, bin) in binaries {
                let record = search(data, bin)?;
                hit |= record["status"] == "EXACT_CONTIGUOUS_BYTES_PRESENT";
                matches[platform] = record;
            }
        }
        records.push(json!({"path":p,"sha256":sha(data),"size":data.len(),"source_filename_references":refs,"scope":if p.starts_with("tests/")||p.starts_with("examples/"){"TEST_OR_EXAMPLE_PATH"}else{"POTENTIAL_PRODUCTION_RESOURCE"},"binary_byte_search":matches,"binary_inclusion":if hit{"EXACT_BYTES_PRESENT"}else{"NOT_ESTABLISHED"}}));
    }
    Ok(
        json!({"name":row["name"],"version":row["version"],"resources":records,"obligations":"REVIEW_REQUIRED"}),
    )
}
type Graphs = BTreeMap<(&'static str, &'static str), notice_audit::Features>;
fn same(a: &V, b: &V) -> bool {
    a["name"] == b["name"] && a["version"] == b["version"]
}
fn matrix(out: &Path, rows: &[V], missing: &[V], assets: &[V], graphs: &Graphs) -> Result<usize> {
    let mut csv = csv::WriterBuilder::new()
        .terminator(csv::Terminator::CRLF)
        .from_path(out.join("obligation-review.csv"))?;
    csv.write_record("name version source crate_sha256 license_expression inventory_platforms normal_graph_platforms normal_build_graph_platforms archive_text_count upstream_text_count text_status upstream_revision resource_count exact_byte_hit_paths obligation_review additional_review license_selection legal_clearance".split_whitespace())?;
    let mut total = 0;
    for row in rows {
        let name = s(row, "name")?;
        let version = s(row, "version")?;
        let u = missing.iter().find(|x| same(x, row)).unwrap_or(&V::Null);
        let a = assets.iter().find(|x| same(x, row)).unwrap_or(&V::Null);
        let mut notes = vec![];
        match name{
"lyon"|"lyon_algorithms"|"lyon_geom"|"lyon_path"|"lyon_tessellation"=>notes.push("Apache upstream file is a short notice/link; full terms and alternative remain unresolved"),
"svg_fmt"=>notes.push("MIT text recovered; legacy dual declaration unresolved"),
"iced_graphics"=>notes.push("Fira Sans OFL metadata; Iced Icons origin/license and attribution unresolved"),
"sctk-adwaita"=>notes.push("Cantarell OFL metadata; full terms and attribution review"),
_=>{}
}
        if !a.is_null() {
            notes.push("Resource obligations remain open; no-match does not prove exclusion")
        }
        let mut hits = vec![];
        for item in a["resources"].as_array().into_iter().flatten() {
            for (platform, record) in item["binary_byte_search"].as_object().into_iter().flatten() {
                if record["status"] == "EXACT_CONTIGUOUS_BYTES_PRESENT" {
                    hits.push(format!("{platform}:{}", s(item, "path")?));
                }
            }
        }
        total += hits.len();
        let platforms = |scope: &'static str| {
            ["windows-x64", "linux-x64"]
                .into_iter()
                .filter(|&p| graphs[&(p, scope)].contains_key(&(name.into(), version.into())))
                .collect::<Vec<_>>()
                .join(";")
        };
        let join = |key: &str| -> Result<String> {
            Ok(list(&row[key])?
                .iter()
                .map(|v| v.as_str().ok_or("invalid field"))
                .collect::<std::result::Result<Vec<_>, _>>()?
                .join(";"))
        };
        csv.write_record([
            name,
            version,
            s(row, "source")?,
            s(row, "crate_sha256")?,
            row["package_license"].as_str().unwrap_or(""),
            &join("platforms")?,
            &platforms("normal"),
            &platforms("normal_build"),
            &list(&row["legal_text_candidates"])?.len().to_string(),
            &u["texts"].as_array().map_or(0, Vec::len).to_string(),
            u["status"]
                .as_str()
                .unwrap_or("ARCHIVE_NAMED_TEXT_CANDIDATES"),
            u["commit"].as_str().unwrap_or(""),
            &a["resources"].as_array().map_or(0, Vec::len).to_string(),
            &hits.join(";"),
            &join("obligation_review")?,
            &notes.join(";"),
            "NOT_SELECTED",
            "NOT_ESTABLISHED",
        ])?;
    }
    csv.flush()?;
    Ok(total)
}
fn main() -> Result<()> {
    let mut args = Flags::parse()?;
    let out = args.path("--out")?;
    let cache = args.path("--cache")?;
    fs::create_dir_all(out.join("texts"))?;
    let lock = security_audit::frozen_lock(&root())?;
    let report: V = serde_json::from_slice(
        &pinned(
            &args.path("--notices")?,
            "8e86ecc9e36bc6369716aada77065995f1084092f4d71b2a36d3d68fabe28b3f",
        )?["notice-index.json"],
    )?;
    let prior: V = serde_json::from_slice(
        &pinned(
            &args.path("--previous")?,
            "60fe27cc0547d4678b2a1c67215aba7f3d2281b75095eb1c301afe47db334494",
        )?["recovery.json"],
    )?;
    require(
        prior["head"] == "43c83b86b3841b3721e1231bc6ecc10655bc58ff",
        "wrong recovery baseline",
    )?;
    let mut binaries = Files::new();
    let mut graphs = Graphs::new();
    let mut hashes = json!({});
    for (os, platform, pin) in [
        (
            "windows",
            "windows-x64",
            "277213467eed64064e4c84f3f084d9145b6542b0cee37dce1bc6e8daef5b064f",
        ),
        (
            "linux",
            "linux-x64",
            "f357ec6619f8d95881249379f2ccd2dafe706497bfff6d934640ea0a897088e3",
        ),
    ] {
        let mut pkg = p009::verified_package(&args.path(&format!("--{os}"))?)?;
        require(pkg.platform == platform, "wrong platform")?;
        let key = pkg.binary_name().to_owned();
        let bytes = pkg.data.remove(&key).ok_or("missing binary")?;
        hashes[platform] = json!(sha(&bytes));
        binaries.insert(platform.into(), bytes);
        let files = pinned(&args.path(&format!("--{os}-graph"))?, pin)?;
        let meta: V = serde_json::from_slice(&files["feature-reachability.json"])?;
        require(meta["platform"] == platform, "wrong graph")?;
        for scope in ["normal", "normal_build"] {
            let raw = std::str::from_utf8(&files[&format!("{scope}-tree.txt")])?;
            require(!raw.contains('\x1b'), "unexpected ANSI")?;
            let graph = notice_audit::parse_tree(raw)?;
            require(meta["graph_sizes"][scope] == graph.len(), "graph size")?;
            graphs.insert((platform, scope), graph);
        }
    }
    args.finish()?;
    let rows = list(&report["rows"])?;
    let mut missing = vec![];
    let mut assets = vec![];
    let mut counts = BTreeMap::<String, usize>::new();
    for r in rows {
        require(
            lock.iter().any(|x| {
                same(x, r) && x["source"] == r["source"] && x["checksum"] == r["crate_sha256"]
            }),
            "lock mismatch",
        )?;
        let gap = list(&r["evidence_flags"])?
            .iter()
            .any(|x| x == "NO_NONEMPTY_NAMED_LEGAL_TEXT_FOUND");
        let review = !list(&r["resource_review_paths"])?.is_empty();
        if !gap && !review {
            continue;
        }
        let files = read_archive(&cache, r)?;
        if gap {
            let old = list(&prior["missing_text"])?
                .iter()
                .find(|x| same(x, r))
                .ok_or("missing baseline")?;
            let mut u = recover(r, &files, &out);
            require(
                ["commit", "repository", "crate_sha256"]
                    .iter()
                    .all(|&k| old[k] == u[k]),
                "baseline identity drift",
            )?;
            u["prior_status"] = old["status"].clone();
            *counts.entry(s(&u, "status")?.into()).or_default() += 1;
            missing.push(u);
        }
        if review {
            assets.push(resources(r, &files, &binaries)?)
        }
    }
    require(
        rows.len() == 274 && missing.len() == 20 && assets.len() == 11,
        "queue mismatch",
    )?;
    let hits = matrix(&out, rows, &missing, &assets, &graphs)?;
    let head = text(Command::new("git").args(["rev-parse", "HEAD"]))?;
    security_audit::put(
        &out,
        "recovery.json",
        &json!({"schema":2,"head":head,"missing_text":missing,"resources":assets,"counts":counts,"root_license":"NOT_DECLARED","distribution":"BLOCKED","matrix_sha256":file_sha(&out.join("obligation-review.csv"))?,"exact_byte_hits":hits,"binary_sha256":hashes}),
    )?;
    println!("{hits} exact byte hits, {counts:?}, distribution BLOCKED");
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mapping() -> Result<()> {
        let row = json!({"name":"hexf-parse","version":"0.2.1"});
        let repo = "https://github.com/lifthrasiir/hexf";
        let read = |path: &str| -> Result<Vec<u8>> {
            Ok(match path {
                "parse/Cargo.toml" => {
                    b"[package]\nname='hexf-parse'\nversion='0.2.1'\nlicense='CC0-1.0'".to_vec()
                }
                "parse/src/lib.rs" => b"fixture source".to_vec(),
                _ => panic!(),
            })
        };
        let pin = sha(b"fixture source");
        assert_eq!(package_path(&row, repo, REV, "", read, &pin)?, "parse");
        assert_eq!(package_path(&row, repo, "other", "", read, &pin)?, "");
        assert_eq!(
            package_path(&row, repo, REV, "already-set", read, &pin)?,
            "already-set"
        );
        assert!(package_path(&row, repo, REV, "", read, SOURCE).is_err());
        Ok(())
    }
    #[test]
    fn byte_matches() -> Result<()> {
        assert_eq!(search(b"abc", b"xabcabc")?["offsets"], json!([1, 4]));
        assert_eq!(
            search(b"abc", b"ab")?["status"],
            "NO_EXACT_CONTIGUOUS_MATCH"
        );
        assert_eq!(search(b"aa", &[b'a'; 20])?["more_matches"], true);
        assert!(search(b"", b"abc").is_err());
        Ok(())
    }
}
