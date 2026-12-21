//! Reproduce the archived P010.4e/f notice evidence without running crate code.
use caro_tools::{Result, require, root, sha};
use regex::Regex;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    io::{self, Read},
    path::Path,
};
const PIN: &str = "a4689e6c2294d81e88dc6261c768b63bc4fcdb852be6d1352498b114f61383b7";
type Files = BTreeMap<String, Vec<u8>>;
fn archive(raw: &[u8]) -> Result<Files> {
    require(sha(raw) == PIN, "locked ring 0.17.14 required")?;
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(raw));
    let mut data = Files::new();
    for file in tar.entries()? {
        let mut file = file?;
        if file.header().entry_type().is_file() {
            let p = std::str::from_utf8(&file.path_bytes())?
                .strip_prefix("ring-0.17.14/")
                .ok_or("prefix")?
                .to_owned();
            file.read_to_end(data.entry(p).or_default())?;
        }
    }
    Ok(data)
}
fn rows(dir: &Path, name: &str) -> Result<Vec<BTreeMap<String, String>>> {
    Ok(csv::Reader::from_path(dir.join(name))?
        .deserialize()
        .collect::<csv::Result<_>>()?)
}
fn unique(data: &Files, prefix: &str, suffix: &str) -> Result<String> {
    let mut matches = data
        .keys()
        .filter(|k| k.starts_with(prefix) && k.ends_with(suffix));
    let name = matches.next().ok_or("missing source")?;
    require(matches.next().is_none(), "ambiguous source")?;
    Ok(name.clone())
}
fn mapping(dir: &Path, data: &Files) -> Result<()> {
    let native: Value = serde_json::from_slice(&fs::read(dir.join("native.json"))?)?;
    let sections = rows(dir, "ring-sections.csv")?;
    let mut members = vec![];
    for name in native["object_scope"]["linux_members"]
        .as_array()
        .ok_or("members")?
    {
        members.push(("linux-x64", name.as_str().ok_or("object name")?));
    }
    for name in data
        .keys()
        .filter(|p| p.contains("x86_64") && p.ends_with("-nasm.o"))
    {
        members.push(("windows-x64", name.as_str()));
    }
    require(
        members.len() == 41 && members.iter().collect::<BTreeSet<_>>().len() == 41,
        "member scope",
    )?;
    let mut csv = csv::Writer::from_writer(io::stdout());
    csv.write_record("platform object exec_sections unique_whole unique_fixed mapping_basis candidate_path candidate_sha256 generator_path generator_sha256 notice_path notice_sha256 leading_credit header_signal legal_clearance".split_whitespace())?;
    let prefix = Regex::new("^[a-f0-9]{16}-")?;
    for (platform, name) in members {
        let rows: Vec<_> = sections
            .iter()
            .filter(|r| r["member"] == name && r["platform"] == platform)
            .collect();
        let stem = Path::new(name)
            .file_stem()
            .and_then(|x| x.to_str())
            .ok_or("object stem")?;
        let key = prefix.replace(stem, "");
        let (path, generator, notice, basis) = if key.ends_with("-elf") || key.ends_with("-nasm") {
            let ext = if key.ends_with("-elf") { "S" } else { "asm" };
            let genkey = key
                .rsplit_once('-')
                .unwrap()
                .0
                .replace("sha256-x86_64", "sha512-x86_64");
            let generator = unique(data, "", &format!("/{genkey}.pl"))?;
            (
                format!("pregenerated/{key}.{ext}"),
                generator.clone(),
                generator,
                "PREGENERATED_BASENAME_AND_BUILD_SCRIPT",
            )
        } else if key.starts_with("fiat_") {
            (
                format!("third_party/fiat/asm/{key}.S"),
                String::new(),
                "third_party/fiat/LICENSE".into(),
                "FIAT_SEPARATE_ASSEMBLY_PROBE",
            )
        } else {
            let source = unique(data, "crypto/", &format!("/{key}.c"))?;
            (
                source.clone(),
                String::new(),
                source,
                "UNIQUE_C_BASENAME_IN_CRATE",
            )
        };
        if platform == "windows-x64" {
            require(
                rows.iter().all(|r| r["member_sha256"] == sha(&data[name])),
                "COFF identity",
            )?
        }
        let header: String = std::str::from_utf8(&data[&notice])?
            .chars()
            .take(2000)
            .collect();
        let credit = header
            .lines()
            .find_map(|line| {
                line.find("Copyright")
                    .map(|i| line[i..].trim_matches([' ', '*', '/']))
            })
            .unwrap_or("REVIEW");
        let signal = if header.contains("Apache License, Version 2.0") {
            "APACHE_2_REFERENCE"
        } else if header.contains("Permission to use, copy") {
            "ISC_STYLE_NOTICE"
        } else {
            "REVIEW"
        };
        let count =
            |key: &str, value: &str| rows.iter().filter(|r| r[key] == value).count().to_string();
        csv.write_record([
            platform,
            name,
            &rows.len().to_string(),
            &count("status", "UNIQUE_FULL_SPAN"),
            &count("relocation_review", "UNIQUE_FIXED_BYTES"),
            basis,
            &path,
            &sha(&data[&path]),
            &generator,
            &data.get(&generator).map(|b| sha(b)).unwrap_or_default(),
            &notice,
            &sha(&data[&notice]),
            credit,
            signal,
            "NOT_ESTABLISHED",
        ])?;
    }
    csv.flush()?;
    Ok(())
}
fn index(dir: &Path, data: &Files) -> Result<Value> {
    let mapping = rows(dir, "ring-notices.csv")?;
    require(mapping.len() == 41, "candidate manifest")?;
    let mut roles = BTreeMap::<String, BTreeSet<&str>>::new();
    for r in mapping {
        for key in ["candidate", "generator", "notice"] {
            let p = &r[&format!("{key}_path")];
            if p.is_empty() {
                continue;
            }
            require(
                sha(data.get(p).ok_or("missing candidate")?) == r[&format!("{key}_sha256")],
                "candidate SHA",
            )?;
            if key == "generator" {
                require(
                    memchr::memmem::find(&data["build.rs"], p.as_bytes()).is_some(),
                    "missing generator",
                )?
            }
            roles.entry(p.clone()).or_default().insert(key);
        }
    }
    for p in data.keys() {
        let name = p.rsplit('/').next().unwrap();
        if [".h", ".inl", ".inc"].iter().any(|s| p.ends_with(s)) {
            roles
                .entry(p.clone())
                .or_default()
                .insert("header_candidate");
        }
        if name.starts_with("LICENSE") || name.starts_with("NOTICE") {
            roles.entry(p.clone()).or_default().insert("legal_text");
        }
        if matches!(p.as_str(), "build.rs" | "crypto/perlasm/x86_64-xlate.pl") {
            roles.entry(p.clone()).or_default().insert("build_input");
        }
    }
    let credit = Regex::new(r"(?i)(?:copyright|©).*?(?:19|20)\d\d")?;
    let include = Regex::new(r"^\s*(?:(?:#\s*|%)include\s+|\.include\s+)")?;
    let patterns = [
        (
            "Apache-2.0",
            r"Apache License,? (?:Version )?2\.0|licenses/LICENSE-2\.0",
        ),
        ("ISC-style", "Permission to use, copy, modify"),
        ("MIT-style", "Permission is hereby granted, free of charge"),
        (
            "BSD-style",
            "Redistribution and use in source and binary forms",
        ),
        ("third-party", "third.party|third_party/|LICENSE-BoringSSL"),
    ]
    .map(|(key, p)| (key, Regex::new(&format!("(?i){p}")).unwrap()));
    let mut files = vec![];
    for (path, roles) in roles {
        let b = &data[&path];
        let text = std::str::from_utf8(b)?;
        let mut credits = vec![];
        let mut refs = vec![];
        // The Perl generator uses a form feed as a page separator. The archived
        // evidence counts that boundary as a new line.
        let normalized = text.replace("\r\n", "\n");
        for (i, line) in normalized
            .split([
                '\n', '\r', '\x0b', '\x0c', '\x1c', '\x1d', '\x1e', '\u{85}', '\u{2028}',
                '\u{2029}',
            ])
            .enumerate()
        {
            if credit.is_match(line) {
                credits.push(json!([
                    i + 1,
                    line.trim_matches([' ', '\t', '/', '*', '#', ';', '@'])
                ]));
            }
            if include.is_match(line) {
                refs.push(json!([
                    i + 1,
                    line.trim().chars().take(180).collect::<String>()
                ]));
            }
        }
        let signals: Vec<_> = patterns
            .iter()
            .filter_map(|(name, re)| re.is_match(text).then_some(name))
            .collect();
        files.push(json!({"path":path,"roles":roles,"sha256":sha(b),"size":b.len(),"credit_lines":credits,"textual_signals":signals,"include_directives":refs}));
    }
    Ok(
        json!({"crate":"ring-0.17.14","sha256":PIN,"scope":"Review candidates only. Includes may be conditional. No linker or rights inference.","legal_clearance":"NOT_ESTABLISHED","files":files}),
    )
}
fn check(raw: &[u8]) -> Result<usize> {
    require(
        sha(raw) == "7bb92a19f8f5485713f6e96a8331289b3aae49e8e44e7cad58b567e03be16d76",
        "expected original Cantarell COPYING",
    )?;
    let text = std::str::from_utf8(raw)?;
    for s in [
        "Understanding Limited",
        "Jakub Steiner",
        "SIL OPEN FONT LICENSE Version 1.1",
        "PERMISSION & CONDITIONS",
        "TERMINATION",
        "DISCLAIMER",
    ] {
        require(text.contains(s), "missing notice sections")?
    }
    Ok(text.lines().count())
}
fn exercise(raw: &[u8]) -> Result<Value> {
    let lines = check(raw)?;
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("THIRD-PARTY-NOTICES/Cantarell-OFL-1.1.txt");
    fs::create_dir(path.parent().unwrap())?;
    fs::write(&path, raw)?;
    let copy = fs::read(path)?;
    require(check(&copy)? == lines && copy == raw, "round trip")?;
    let mut changed = copy;
    changed[0] ^= 1;
    require(
        check(&raw[..raw.len() - 1]).is_err() && check(&changed).is_err(),
        "changed terms accepted",
    )?;
    Ok(
        json!({"bytes":raw.len(),"sha256":sha(raw),"utf8_lines":lines,"negative_controls":2,"offline_text_roundtrip":"PASS","original_package_modified":false,"actual_delivery":"NOT_ESTABLISHED","user_accessibility_test":"NOT_RUN","distribution":"BLOCKED"}),
    )
}
fn main() -> Result<()> {
    let mut args = env::args_os().skip(1);
    let mode = args.next().ok_or("expected mode")?;
    let raw = fs::read(args.next().ok_or("expected file")?)?;
    let dir = root().join("docs/evidence/p0104e");
    let result = match mode.to_str() {
        Some("ring-notice-map") => return mapping(&dir, &archive(&raw)?),
        Some("index-ring") => index(&dir, &archive(&raw)?)?,
        Some("test-notice") => exercise(&raw)?,
        _ => return Err("expected ring-notice-map, index-ring or test-notice".into()),
    };
    println!("{result:#}");
    Ok(())
}
#[test]
fn reject_modified() {
    assert!(archive(b"bad").is_err());
    assert!(exercise(b"bad").is_err());
}
