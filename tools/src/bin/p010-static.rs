//! Replay pinned P010 evidence without executing either packaged image.
use caro_tools::{
    Result,
    archive::verified_members,
    capture, file_sha, p009, require, run,
    security_audit::{self, put},
    sha, text,
};
use regex::Regex;
use serde_json::{Value as V, json};
use std::{
    collections::{BTreeMap as Map, BTreeSet as Set},
    env, fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::Command,
};
#[path = "static_review/fonts.rs"]
mod fonts;
#[path = "static_review/native.rs"]
mod native;
#[path = "static_review/objects.rs"]
mod objects;
#[cfg(test)]
#[path = "static_review/tests.rs"]
mod tests;
const OUT: &str = "static-review";
const WIN: &str = "windows-x64";
const LIN: &str = "linux-x64";
const REC: &str = "4de3cc0b9972c627ceb6adb0802b3ca6ab44bc8255ca834396b7e0e683289d51";
const NOTICE: &str = "9f4ff5f0d345ee86536720b6f5727fbfe321f97a2f5a211a260c2b9fd7ef7d93";
const MATRIX: &str = "93dcd2ea11de50511a3ab8846a9aad34e8522b70c1141d1521fae91865291c90";
const HEAD: &str = "baa0569ecbbcd867c493c8845a49bd8e36b53f41";
type Row = Map<String, String>;
type Files = Map<String, Vec<u8>>;
fn csv_rows(data: &[u8]) -> Result<Vec<Row>> {
    Ok(csv::Reader::from_reader(data)
        .deserialize()
        .collect::<csv::Result<_>>()?)
}
fn writer(name: &str) -> Result<csv::Writer<fs::File>> {
    Ok(csv::WriterBuilder::new()
        .terminator(csv::Terminator::CRLF)
        .from_path(Path::new(OUT).join(name))?)
}
fn parse(b: &[u8]) -> Result<V> {
    Ok(serde_json::from_slice(b)?)
}
fn rows(v: &V) -> Result<&[V]> {
    v.as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| "expected array".into())
}
fn s(v: &V) -> Result<&str> {
    v.as_str().ok_or_else(|| "expected string".into())
}
fn zip(id: &str, pin: &str) -> Result<Files> {
    Ok(verified_members(Path::new(&format!("{id}.zip")), pin)?
        .into_iter()
        .map(|(k, (v, _))| (k, v))
        .collect())
}
fn single<T>(mut items: impl Iterator<Item = T>) -> Result<T> {
    let item = items.next().ok_or("missing result")?;
    require(items.next().is_none(), "ambiguous result")?;
    Ok(item)
}
fn registry() -> Result<PathBuf> {
    Ok(PathBuf::from(env::var_os("CARGO_HOME").ok_or("CARGO_HOME")?).join("registry"))
}
fn cached(dir: &str, name: &str) -> Result<PathBuf> {
    single(
        fs::read_dir(registry()?.join(dir))?
            .map(|d| d.unwrap().path().join(name))
            .filter(|p| p.is_file()),
    )
}
fn unpack(name: &str, pin: &str) -> Result<Files> {
    let data = fs::read(cached("cache", &format!("{name}.crate"))?)?;
    require(sha(&data) == pin, "archive hash")?;
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(&data[..]));
    let mut files = Files::new();
    for e in tar.entries()? {
        let mut e = e?;
        if e.header().entry_type().is_file() {
            let path = e
                .path()?
                .strip_prefix(name)?
                .to_str()
                .ok_or("crate path")?
                .to_string();
            let mut b = vec![];
            e.read_to_end(&mut b)?;
            require(files.insert(path, b).is_none(), "duplicate file")?
        }
    }
    Ok(files)
}
fn yank(v: &V) -> Result<&'static str> {
    match v["yanked"].as_bool() {
        Some(true) => Ok("True"),
        Some(false) => Ok("False"),
        _ => Err("missing yank flag".into()),
    }
}
fn snapshot() -> Result<Map<String, (String, &'static str)>> {
    let lock = security_audit::frozen_lock(Path::new("."))?;
    let mut result = Map::new();
    let mut w = writer("registry.csv")?;
    w.write_record(["name", "version", "checksum", "yanked"])?;
    for p in lock.iter().filter(|p| !p["source"].is_null()) {
        let (n, v, h) = (s(&p["name"])?, s(&p["version"])?, s(&p["checksum"])?);
        let lower = n.to_ascii_lowercase();
        let prefix = match lower.len() {
            1 | 2 => lower.len().to_string(),
            3 => format!("3/{}", &lower[..1]),
            _ => format!("{}/{}", &lower[..2], &lower[2..4]),
        };
        let bytes = fs::read(cached("index", &format!(".cache/{prefix}/{lower}"))?)?;
        let entries = bytes
            .split(|&b| b == 0)
            .filter(|x| x.starts_with(b"{"))
            .map(parse)
            .collect::<Result<Vec<_>>>()?;
        let item = single(entries.iter().filter(|x| x["name"] == n && x["vers"] == v))?;
        let key = format!("{n}-{v}");
        require(
            item["cksum"] == h && file_sha(&cached("cache", &format!("{key}.crate"))?)? == h,
            "registry hash",
        )?;
        let y = yank(item)?;
        w.write_record([n, v, h, y])?;
        result.insert(key, (h.to_string(), y));
    }
    w.flush()?;
    Ok(result)
}
fn offsets(data: &[u8], needle: &[u8]) -> Result<Vec<usize>> {
    require(!needle.is_empty(), "empty needle")?;
    let mut hits = vec![];
    let mut at = 0;
    let search = memchr::memmem::Finder::new(needle);
    while let Some(i) = search.find(&data[at..]) {
        hits.push(at + i);
        at += i + 1;
    }
    Ok(hits)
}
fn historical() -> Result<Files> {
    for (id, pin) in [
        (
            "16953577447",
            "1d0d7b04cb2207af01c816165e101614f8c9f89ae6bedff9c318c853a9071e1c",
        ),
        (
            "16954425235",
            "b5df2222f146d4fb922af4fc7df5d62735c734c2f5cbeb921723d0d539a39edb",
        ),
    ] {
        require(
            parse(&zip(id, pin)?["feature-reachability.json"])?["audit_head"] == HEAD,
            "graph head",
        )?;
    }
    let prior = zip(
        "16960610893",
        "5b9ec4afbb98f08f2f655af1a040e8776d572914b4cb54fc820659cf1b82d51d",
    )?;
    require(
        prior.keys().map(String::as_str).eq([
            "native.json",
            "obligations.csv",
            "registry.csv",
            "resources.csv",
            "scope.json",
        ]),
        "historical scope",
    )?;
    for (name, b) in &prior {
        require(
            &capture(
                Command::new("git").args(["show", &format!("HEAD:docs/evidence/p0104d/{name}")]),
            )? == b,
            "Git mirror",
        )?
    }
    let scope = parse(&prior["scope.json"])?;
    require(
        scope["head"] == "c6bad67bff3510daa42ec3b4b3991c3c9efdb69c"
            && scope["packages"] == json!(p009::pins()),
        "package pins",
    )?;
    Ok(prior)
}
fn analyze() -> Result<()> {
    let out = Path::new(OUT);
    fs::create_dir_all(out)?;
    let prior = historical()?;
    let mut images = Files::new();
    for platform in [WIN, LIN] {
        let pin = &p009::pins()[platform];
        let package = p009::verified_package(Path::new(&format!("{}.zip", pin["artifact_id"])))?;
        require(package.platform == platform, "package platform")?;
        let image = &package.data[package.binary_name()];
        fs::write(format!("{platform}.bin"), image)?;
        images.insert(platform.to_string(), image.clone());
    }
    let mut native = native::inspect(&images)?;
    let registry = snapshot()?;
    let rec = zip("16953554806", REC)?;
    let notices = zip("16953644643", NOTICE)?;
    let orig = parse(&rec["recovery.json"])?;
    let notice = parse(&notices["notice-index.json"])?;
    require(
        orig["head"] == HEAD
            && orig["matrix_sha256"] == MATRIX
            && sha(&rec["obligation-review.csv"]) == MATRIX,
        "matrix pin",
    )?;
    let matrix = csv_rows(&rec["obligation-review.csv"])?;
    let mut old = csv::Reader::from_reader(&prior["obligations.csv"][..]);
    let mut header = old.headers()?.clone();
    for field in [
        "checked_utc",
        "previous_yanked",
        "advisory",
        "evidence_scope",
    ] {
        header.push_field(field)
    }
    let mut ledger = writer("obligations.csv")?;
    ledger.write_record(&header)?;
    let mut resources = writer("resources.csv")?;
    resources.write_record([
        "name",
        "version",
        "path",
        "sha256",
        "size",
        "scope",
        "linked_or_transformed",
        "legal_clearance",
        WIN,
        LIN,
    ])?;
    let mut seen = Set::new();
    let mut hits = 0;
    let mut count = 0;
    let day = time::OffsetDateTime::now_utc().date().to_string();
    let old = old.deserialize::<Row>().collect::<csv::Result<Vec<_>>>()?;
    require(
        old.len() == 274 && matrix.len() == 274 && rows(&notice["rows"])?.len() == 274,
        "ledger size",
    )?;
    for (r, mut baseline) in matrix.iter().zip(old) {
        let (n, v) = (r["name"].as_str(), r["version"].as_str());
        let key = format!("{n}-{v}");
        let matches = |x: &&V| x["name"] == n && x["version"] == v;
        let named = single(rows(&notice["rows"])?.iter().filter(matches))?;
        let (h, y) = &registry[&key];
        require(
            seen.insert(key.clone())
                && r.iter().all(|(k, t)| &baseline[k] == t)
                && r["source"] == security_audit::REGISTRY
                && named["source"] == r["source"]
                && named["crate_sha256"] == *h
                && r["crate_sha256"] == *h
                && r["license_selection"] == "NOT_SELECTED"
                && r["legal_clearance"] == "NOT_ESTABLISHED",
            "ledger identity",
        )?;
        let gaps = rows(&orig["missing_text"])?.iter().find(matches);
        for (field, list, files) in [
            (
                "archive_candidates",
                rows(&named["legal_text_candidates"])?,
                &notices,
            ),
            (
                "upstream_candidates",
                match gaps {
                    Some(g) => rows(&g["texts"])?,
                    None => &[],
                },
                &rec,
            ),
        ] {
            let mut ids = vec![];
            for t in list {
                require(sha(&files[s(&t["blob"])?]) == t["sha256"], "notice hash")?;
                ids.push(json!([t["path"], t["sha256"]]))
            }
            require(
                parse(baseline[field].as_bytes())? == json!(ids),
                "candidate drift",
            )?;
        }
        baseline.insert(
            "previous_yanked".into(),
            baseline["registry_yanked"].clone(),
        );
        baseline.insert("registry_yanked".into(), y.to_string());
        baseline.insert("checked_utc".into(), day.clone());
        baseline.insert(
            "advisory".into(),
            match n {
                "lru" => "RUSTSEC-2026-0253",
                "ttf-parser" => "RUSTSEC-2026-0192",
                _ => "",
            }
            .into(),
        );
        baseline.insert(
            "evidence_scope".into(),
            match n {
                "ring" => "ring-sections.csv and native.json",
                "iced_graphics" => "Fira Sans and Iced Icons notice review",
                "sctk-adwaita" => "Cantarell notice review",
                "windows_x86_64_msvc" => "static import pairs only",
                _ => "candidate texts only",
            }
            .into(),
        );
        ledger.write_record(header.iter().map(|k| &baseline[k]))?;
        let items = match rows(&orig["resources"])?.iter().find(matches) {
            Some(x) => rows(&x["resources"])?,
            None => &[],
        };
        let mut paths = items
            .iter()
            .map(|x| s(&x["path"]))
            .collect::<Result<Vec<_>>>()?;
        paths.sort();
        let mut expected = rows(&named["resource_review_paths"])?
            .iter()
            .map(s)
            .collect::<Result<Vec<_>>>()?;
        expected.sort();
        require(paths == expected, "resource paths")?;
        if items.is_empty() {
            continue;
        }
        let files = unpack(&key, h)?;
        for item in items {
            let path = s(&item["path"])?;
            let raw = &files[path];
            let digest = sha(raw);
            require(
                item["size"] == raw.len() && item["sha256"] == digest,
                "resource pin",
            )?;
            let linked = native::resource(&mut native, path, &files, &images[LIN])?;
            let mut cols = vec![];
            for platform in [WIN, LIN] {
                let found = offsets(&images[platform], raw)?;
                let before = &item["binary_byte_search"][platform];
                require(
                    before["offsets"] == json!(found)
                        && before["more_matches"] == false
                        && before["status"]
                            == if found.is_empty() {
                                "NO_EXACT_CONTIGUOUS_MATCH"
                            } else {
                                "EXACT_CONTIGUOUS_BYTES_PRESENT"
                            },
                    "resource discrepancy",
                )?;
                hits += usize::from(!found.is_empty());
                cols.push(format!("{found:?}"));
            }
            resources.write_record([
                n,
                v,
                path,
                &digest,
                &raw.len().to_string(),
                s(&item["scope"])?,
                linked,
                "NOT_ESTABLISHED",
                &cols[0],
                &cols[1],
            ])?;
            count += 1;
        }
    }
    ledger.flush()?;
    resources.flush()?;
    require(
        count == 37 && hits == 5 && fs::read(out.join("resources.csv"))? == prior["resources.csv"],
        "resources",
    )?;
    native::accept(&native)?;
    let old = parse(&prior["native.json"])?;
    for k in [
        "bindings",
        "fonts",
        "pe_imports",
        "import_library",
        "needed",
    ] {
        require(native[k] == old[k], format!("native drift {k}"))?
    }
    native["font_sources"] = fonts::sources()?;
    put(out, "native.json", &native)?;
    put(
        out,
        "scope.json",
        &json!({"head":env::var("GITHUB_SHA")?,"packages":p009::pins(),"recovery":REC,"notices":NOTICE,"matrix":MATRIX,"root":"NOT_DECLARED","legal_clearance":"NOT_ESTABLISHED","distribution":"BLOCKED"}),
    )
}
fn verify() -> Result<()> {
    let raw = verified_members(
        Path::new("evidence.zip"),
        env::var("EXPECTED")?.trim_start_matches("sha256:"),
    )?;
    require(
        raw.keys().map(String::as_str).eq([
            "native.json",
            "obligations.csv",
            "registry.csv",
            "relocations.csv",
            "resources.csv",
            "ring-sections.csv",
            "scope.json",
        ]),
        "evidence scope",
    )?;
    let sections = objects::frozen(&raw["ring-sections.csv"].0)?;
    objects::verify(&sections, &csv_rows(&raw["relocations.csv"].0)?)?;
    for (name, count) in [
        ("registry.csv", 370),
        ("obligations.csv", 274),
        ("resources.csv", 37),
        ("relocations.csv", 1339),
    ] {
        require(csv_rows(&raw[name].0)?.len() == count, "row count")?
    }
    require(
        parse(&raw["scope.json"].0)?["head"] == env::var("GITHUB_SHA")?,
        "head",
    )?;
    for (name, (b, crc)) in raw {
        println!("verified {name} {} {} {crc:x}", sha(&b), b.len());
        for line in std::str::from_utf8(&b)?.split_inclusive('\n') {
            println!("AUDIT {name} {}", json!(line))
        }
    }
    Ok(())
}
fn main() -> Result<()> {
    match env::args().nth(1).as_deref() {
        Some("analyze") => analyze(),
        Some("objects") => objects::review(),
        Some("glyphs") => fonts::compare(),
        Some("verify") => verify(),
        _ => Err("expected analyze, objects, glyphs or verify".into()),
    }
}
