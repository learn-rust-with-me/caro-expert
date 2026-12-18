use caro_tools::{
    Result, archive::verified_members, inventory, p008, p009, require, security_audit, sha,
};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    path::Path,
};

fn main() -> Result<()> {
    let root = env::current_dir()?;
    let head = env::var("GITHUB_SHA")?;
    let expected = env::var("EXPECTED")?;
    let old = verified_members(
        Path::new("previous.zip"),
        "0069c780193f95038253a5fc73826cb50a4a274d2c905bd5edbd1e652c05631c",
    )?;
    require(
        old.keys().map(String::as_str).collect::<BTreeSet<_>>()
            == BTreeSet::from([
                "native.json",
                "scope.json",
                "resources.csv",
                "registry.csv",
                "obligations.csv",
                "ring-sections.csv",
            ]),
        "P010.4e scope",
    )?;
    for (name, (data, crc)) in &old {
        let path = format!("docs/evidence/p0104e/{name}");
        for rev in ["f3bc6ed402f3e278e4411aaf4378bfadad79b2d5", "HEAD"] {
            require(
                *data == p008::git_blob(&root, rev, &path)?,
                format!("mirror {name}"),
            )?;
        }
        println!("16961519661 {name} {} {} {crc:#x}", sha(data), data.len());
    }
    let prior: Value = serde_json::from_slice(&old["scope.json"].0)?;
    require(
        prior["head"] == "4ecb6abeb39a9b38541a47fc110206d7fca0b0c3",
        "prior head",
    )?;
    let path = Path::new("security.zip");
    let digest = expected.strip_prefix("sha256:").unwrap_or(&expected);
    let files = verified_members(path, digest)?;
    let artifact = env::var("ARTIFACT")?;
    println!(
        "Security artifact {artifact} {digest} {} {}",
        fs::metadata(path)?.len(),
        files.len()
    );
    let data = |name: &str| -> Result<&[u8]> {
        Ok(&files
            .get(name)
            .ok_or_else(|| format!("missing ZIP member {name}"))?
            .0)
    };
    let text = |name: &str| -> Result<&str> { Ok(std::str::from_utf8(data(name)?)?) };
    for (name, (bytes, crc)) in &files {
        println!("CRC PASS {name} {} {crc:#x} {}", bytes.len(), sha(bytes));
    }
    let summary: Value = serde_json::from_slice(data("rustsec-disposition.json")?)?;
    let report: Value = serde_json::from_slice(data("rustsec.json")?)?;
    require(
        text("audit-head.txt")?.trim() == head && summary["audit_head"] == head,
        "head",
    )?;
    let db = security_audit::DB;
    require(
        text("rustsec-db.txt")?.lines().next() == Some(db) && summary["database_commit"] == db,
        "DB",
    )?;
    require(
        summary["lock_sha256"] == p009::LOCK && summary["distribution"] == "BLOCKED",
        "scope",
    )?;
    require(
        summary["scanner"]
            .as_str()
            .is_some_and(|v| v.contains("0.23.0"))
            && text("scanner-version.txt")?.contains("0.23.0"),
        "scanner",
    )?;
    let actual =
        security_audit::validate_scan(&report, text("rustsec-exit.txt")?.trim().parse()?, db, 371)?;
    require(
        actual
            .as_object()
            .unwrap()
            .iter()
            .all(|(k, v)| summary[k] == *v),
        "report mismatch",
    )?;
    let lock = security_audit::frozen_lock(&root)?;
    let pins = lock
        .iter()
        .filter(|p| p["checksum"].is_string())
        .map(|p| Ok((inventory::identity(p)?, p["checksum"].clone())))
        .collect::<Result<BTreeMap<_, _>>>()?;
    let provenance: Value = serde_json::from_slice(data("crate-provenance.json")?)?;
    let rows = provenance["rows"]
        .as_array()
        .ok_or("missing provenance rows")?;
    let seen = rows
        .iter()
        .map(|r| Ok((inventory::identity(r)?, r["expected_sha256"].clone())))
        .collect::<Result<BTreeMap<_, _>>>()?;
    require(
        rows.len() == 370
            && pins.len() == 370
            && seen == pins
            && rows.iter().all(|r| {
                r["status"] == "MATCH"
                    && r["archive_sha256"] == serde_json::json!([r["expected_sha256"]])
            }),
        "registry coverage",
    )?;
    println!(
        "Scanner digest {}",
        text("scanner-sha256.txt")?
            .split_whitespace()
            .next()
            .ok_or("missing scanner digest")?
    );
    println!("Summary {summary}");
    println!("Settings {}", report["settings"]);
    for (category, entries) in [("vulnerability", &report["vulnerabilities"]["list"])]
        .into_iter()
        .chain(
            report["warnings"]
                .as_object()
                .unwrap()
                .iter()
                .map(|(k, v)| (k.as_str(), v)),
        )
    {
        for item in entries.as_array().ok_or("invalid findings")? {
            let p = &item["package"];
            require(
                pins.get(&inventory::identity(p)?) == Some(&p["checksum"]),
                "finding outside lock",
            )?;
            println!(
                "Finding {category} {} {} {}",
                item["advisory"]["id"].as_str().unwrap_or(""),
                p["name"].as_str().unwrap(),
                p["version"].as_str().unwrap()
            );
        }
    }
    Ok(())
}
