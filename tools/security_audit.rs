use crate::{Result, command, file_sha, inventory, json_bytes, p009, require, run, sha};
use regex::Regex;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
    process::Stdio,
};

pub const DB: &str = "e6a4960f44887d97ef7978baf51dbfcb12c89ef2";
pub const REGISTRY: &str = "registry+https://github.com/rust-lang/crates.io-index";

pub fn put(out: &Path, name: &str, value: &Value) -> Result<()> {
    fs::write(out.join(name), json_bytes(value)?)?;
    Ok(())
}

pub fn frozen_lock(root: &Path) -> Result<Vec<Value>> {
    for path in p009::sources().as_object().unwrap().keys() {
        let raw = inventory::frozen_file(root, path)?;
        require(
            fs::read(root.join(path))? == raw,
            format!("frozen source/checkout mismatch: {path}"),
        )?;
    }
    let lock = inventory::lock(root)?;
    let ids = lock
        .iter()
        .map(inventory::identity)
        .collect::<Result<BTreeSet<_>>>()?;
    require(
        lock.len() == 371 && ids.len() == lock.len(),
        "lock identity count/duplicate mismatch",
    )?;
    let local: Vec<_> = ids.iter().filter(|p| p.2.is_none()).collect();
    require(
        local.len() == 1 && local[0].0 == "caro-iced" && local[0].1 == "0.2.0",
        "unexpected local source",
    )?;
    require(
        lock.iter().filter(|p| !p["source"].is_null()).all(|p| {
            p["source"] == REGISTRY
                && p["checksum"].as_str().is_some_and(|s| {
                    s.len() == 64
                        && s.bytes()
                            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
                })
        }),
        "unexpected registry or checksum",
    )?;
    Ok(lock)
}

pub fn archives(lock: &[Value], cache: &Path) -> Result<Vec<Value>> {
    let mut dirs = if cache.is_dir() {
        fs::read_dir(cache)?
            .map(|entry| entry.map(|entry| entry.path()))
            .collect::<std::io::Result<Vec<_>>>()?
    } else {
        Vec::new()
    };
    dirs.sort();
    lock.iter().filter(|p|!p["source"].is_null()).map(|p|{
        let (name,version,source)=inventory::identity(p)?;
        let filename=format!("{name}-{version}.crate");
        require(!filename.contains(['/', '\\']),"invalid crate archive name")?;
        let actual=dirs.iter().map(|dir|dir.join(&filename)).filter(|path|path.is_file()).map(|path|file_sha(&path)).collect::<Result<Vec<_>>>()?;
        let status=if actual.len()==1&&p["checksum"]==actual[0]{"MATCH"}else if actual.is_empty(){"MISSING"}else{"MISMATCH_OR_AMBIGUOUS"};
        Ok(json!({"name":name,"version":version,"source":source,"expected_sha256":p["checksum"],"archive_sha256":actual,"status":status}))
    }).collect()
}

pub fn scan_workflows(root: &Path) -> Result<Vec<Value>> {
    let directory = root.join(".github/workflows");
    let mut entries = fs::read_dir(directory)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<std::io::Result<Vec<_>>>()?;
    entries.sort();
    let uses = Regex::new(r##"^\s*(?:-\s*)?uses:\s*['"]?([^'"#\s]+)"##)?;
    let exact = Regex::new(r"^[^@]+@[0-9a-fA-F]{40}$")?;
    let permissions = Regex::new(r"^\s*permissions:")?;
    let disable = Regex::new(r"^\s*persist-credentials:\s*false\b")?;
    let runner = Regex::new(r"^\s*runs-on:")?;
    let mut workflows = Vec::new();
    for path in entries {
        if !path.is_file()
            || !matches!(
                path.extension().and_then(|v| v.to_str()),
                Some("yml" | "yaml")
            )
        {
            continue;
        }
        let bytes = fs::read(&path)?;
        let mut actions = Vec::new();
        let mut permissions_lines = Vec::new();
        let mut checkout = Vec::new();
        let mut runner_lines = Vec::new();
        for (index, line) in std::str::from_utf8(&bytes)?.lines().enumerate() {
            let number = index + 1;
            if let Some(c) = uses.captures(line) {
                let action = &c[1];
                actions.push(
                    json!({"line":number,"uses":action,"immutable_git_ref":exact.is_match(action)}),
                );
            }
            if permissions.is_match(line) {
                permissions_lines.push(json!({"line":number,"text":line.trim()}));
            }
            if disable.is_match(line) {
                checkout.push(number);
            }
            if runner.is_match(line) {
                runner_lines.push(line.trim());
            }
        }
        workflows.push(json!({"path":path.strip_prefix(root)?.to_string_lossy(),"sha256":sha(&bytes),"uses":actions,
            "permissions_lines":permissions_lines,"checkout_credential_disable_lines":checkout,"runner_lines":runner_lines,
            "scope":"line-based static inventory; not a complete trust or YAML semantic proof"}));
    }
    Ok(workflows)
}

pub fn native(root: &Path, out: &Path, package: &p009::Package) -> Result<Value> {
    let scratch = tempfile::tempdir_in(out)?;
    let binary = scratch
        .path()
        .join(format!("inspect-{}", package.binary_name()));
    fs::write(&binary, &package.data[package.binary_name()])?;
    let inspect = |name: &str, exe: &str, args: &[&str]| -> Result<String> {
        let file = out.join(format!("{}-{name}.txt", package.platform));
        let log = fs::File::create(&file)?;
        run(command(root, exe)
            .args(args)
            .arg(&binary)
            .stdout(Stdio::from(log.try_clone()?))
            .stderr(Stdio::from(log)))?;
        Ok(fs::read_to_string(file)?)
    };
    if package.platform == "windows-x64" {
        let header = inspect("pe", "objdump", &["-p"])?;
        let imports: BTreeSet<_> = Regex::new(r"DLL Name:\s*(\S+)")?
            .captures_iter(&header)
            .map(|capture| capture[1].to_lowercase())
            .collect();
        require(!imports.is_empty(), "PE import enumeration empty")?;
        Ok(
            json!({"platform":package.platform,"binary_sha256":package.pin["binary_sha"],"direct_imports":imports,
            "delay_import_directory":header.lines().find(|s|s.contains("Delay Import Directory")).map(str::trim),
            "certificate_directory":header.lines().find(|s|s.contains("Security Directory")).map(str::trim),
            "runtime_dependency_closure":"NOT_RUN"}),
        )
    } else {
        let dynamic = inspect("dynamic", "readelf", &["-d"])?;
        let versions = inspect("versions", "readelf", &["-V"])?;
        let headers = inspect("headers", "readelf", &["-l", "-h"])?;
        let deps: BTreeSet<_> = Regex::new(r"Shared library: \[([^\]]+)\]")?
            .captures_iter(&dynamic)
            .map(|capture| capture[1].to_owned())
            .collect();
        require(!deps.is_empty(), "ELF needed enumeration empty")?;
        let mut glibc: Vec<_> = Regex::new(r"GLIBC_[0-9]+(?:\.[0-9]+)+")?
            .find_iter(&versions)
            .map(|m| m.as_str())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        glibc.sort_by_key(|name| {
            name[6..]
                .split('.')
                .map(|n| n.parse::<usize>().unwrap())
                .collect::<Vec<_>>()
        });
        Ok(
            json!({"platform":package.platform,"binary_sha256":package.pin["binary_sha"],"dt_needed":deps,
            "glibc_versions":glibc,"highest_glibc":glibc.last(),
            "interpreter":headers.lines().find(|s|s.contains("Requesting program interpreter")).map(str::trim),
            "runtime_dependency_closure":"NOT_RUN"}),
        )
    }
}

pub fn validate_scan(report: &Value, rc: i32, db_head: &str, lock_count: usize) -> Result<Value> {
    require(db_head == DB, "RustSec database HEAD mismatch")?;
    require(matches!(rc, 0 | 1), "scanner execution error")?;
    require(
        report["lockfile"]["dependency-count"] == lock_count,
        "scan coverage mismatch",
    )?;
    let settings = &report["settings"];
    require(
        settings["ignore"] == json!([])
            && settings["target_arch"] == json!([])
            && settings["target_os"] == json!([])
            && settings.get("severity") == Some(&Value::Null),
        "filtered scan/ignored advisory",
    )?;
    let mut classes = settings["informational_warnings"]
        .as_array()
        .ok_or("partial or invalid informational coverage")?
        .iter()
        .map(Value::as_str)
        .collect::<Option<Vec<_>>>()
        .ok_or("partial or invalid informational coverage")?;
    classes.sort_unstable();
    require(
        classes == ["notice", "unmaintained", "unsound"],
        "partial or invalid informational coverage",
    )?;
    let db = &report["database"];
    require(
        db["advisory-count"].as_u64().is_some_and(|n| n > 0)
            && (db.get("last-commit") == Some(&Value::Null) || db["last-commit"] == DB),
        "empty or inconsistent advisory database",
    )?;
    let vulns = &report["vulnerabilities"];
    let count = vulns["list"]
        .as_array()
        .ok_or("invalid vulnerability list")?
        .len();
    require(
        vulns["count"] == count && vulns["found"] == (count > 0),
        "inconsistent vulnerability count",
    )?;
    let warning = report["warnings"]
        .as_object()
        .ok_or("invalid warnings")?
        .iter()
        .map(|(key, value)| Ok((key, value.as_array().ok_or("invalid warnings")?.len())))
        .collect::<Result<BTreeMap<_, _>>>()?;
    require(rc == 1 || count == 0, "vulnerabilities with zero exit")?;
    let review = count > 0 || warning.values().any(|&value| value > 0) || rc != 0;
    Ok(
        json!({"scan_execution":"COMPLETED","database_commit":DB,"advisory_count":db["advisory-count"],"lock_identities":lock_count,
        "affected_advisory_entries":count,"informational_warning_entries":warning,"exit_code":rc,
        "advisory_disposition":if review{"REVIEW_REQUIRED"}else{"NO_KNOWN_ADVISORIES_IN_PINNED_SNAPSHOT"},
        "yanked_registry_check":"UNVERIFIED_SEPARATELY","distribution":"BLOCKED"}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scan_rejects_incomplete_reports() -> Result<()> {
        let report = json!({"database":{"advisory-count":1,"last-commit":null},"lockfile":{"dependency-count":371},
            "settings":{"ignore":[],"target_arch":[],"target_os":[],"severity":null,"informational_warnings":["unmaintained","unsound","notice"]},
            "vulnerabilities":{"count":0,"found":false,"list":[]},"warnings":{}});
        assert_eq!(
            validate_scan(&report, 0, DB, 371)?["advisory_disposition"],
            "NO_KNOWN_ADVISORIES_IN_PINNED_SNAPSHOT"
        );
        let mut findings = report.clone();
        findings["vulnerabilities"] = json!({"count":1,"found":true,"list":[{}]});
        assert_eq!(
            validate_scan(&findings, 1, DB, 371)?["advisory_disposition"],
            "REVIEW_REQUIRED"
        );
        assert!(validate_scan(&findings, 0, DB, 371).is_err());
        assert!(validate_scan(&report, 2, DB, 371).is_err());
        assert!(validate_scan(&report, 0, &"0".repeat(40), 371).is_err());
        assert!(validate_scan(&report, 0, DB, 370).is_err());
        let mut filtered = report.clone();
        filtered["settings"]["ignore"] = json!(["RUSTSEC-X"]);
        assert!(validate_scan(&filtered, 0, DB, 371).is_err());
        for classes in [
            json!(["unmaintained"]),
            json!(["notice", "unsound"]),
            json!(["notice", "notice", "unsound"]),
            json!("notice"),
        ] {
            let mut partial = report.clone();
            partial["settings"]["informational_warnings"] = classes;
            assert!(validate_scan(&partial, 0, DB, 371).is_err());
        }
        Ok(())
    }

    #[test]
    fn archive_states() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let index = temp.path().join("index");
        fs::create_dir(&index)?;
        let rows = [
            json!({"name":"fixture","version":"1.0.0","source":REGISTRY,"checksum":sha(b"original")}),
        ];
        assert_eq!(archives(&rows, temp.path())?[0]["status"], "MISSING");
        let file = index.join("fixture-1.0.0.crate");
        fs::write(&file, b"original")?;
        assert_eq!(archives(&rows, temp.path())?[0]["status"], "MATCH");
        fs::write(&file, b"changed")?;
        assert_eq!(
            archives(&rows, temp.path())?[0]["status"],
            "MISMATCH_OR_AMBIGUOUS"
        );
        Ok(())
    }
}
