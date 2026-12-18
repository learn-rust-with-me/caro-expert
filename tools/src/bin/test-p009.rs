use caro_tools::{Result, file_sha, p009, require, run};
use serde_json::Value;
use std::{
    collections::BTreeSet,
    env, fs, io,
    path::{Path, PathBuf},
    process::Command,
};

fn evidence(work: &Path) -> Result<BTreeSet<PathBuf>> {
    Ok(fs::read_dir(work)?
        .filter_map(|entry| match entry {
            Ok(e)
                if e.file_name()
                    .to_string_lossy()
                    .starts_with("P009-evidence-") =>
            {
                Some(Ok(e.path()))
            }
            Ok(_) => None,
            Err(e) => Some(Err(e)),
        })
        .collect::<io::Result<_>>()?)
}

fn verify_case(work: &Path, binary: &Path, path: &Path, error: Option<&str>) -> Result<Value> {
    let before = evidence(work)?;
    let status = Command::new(binary)
        .current_dir(work)
        .arg(path)
        .arg("--verify-only")
        .status()?;
    require(
        status.code() == Some(i32::from(error.is_some())),
        "operator exit code mismatch",
    )?;
    let after = evidence(work)?;
    let created: Vec<_> = after.difference(&before).collect();
    require(created.len() == 1, "expected exactly one evidence folder")?;
    let folder = created[0];
    let report: Value = serde_json::from_slice(&fs::read(folder.join("report.json"))?)?;
    require(
        report["runtime_uat"] == "NOT_RUN"
            && report["launch"] == "NOT_RUN"
            && report["exit_code"].is_null()
            && report["verify_only"] == true,
        "verify-only claimed runtime observations",
    )?;
    require(
        report["static_verification"] == if error.is_some() { "FAIL" } else { "PASS" },
        "unexpected static status",
    )?;
    require(
        report["error"].as_str() == error,
        "unexpected operator error",
    )?;
    require(
        fs::read_to_string(folder.join("operator.md"))? == p009::CHECKLIST,
        "checklist mismatch",
    )?;
    require(
        !folder.join("stdout.log").exists() && !folder.join("stderr.log").exists(),
        "verify-only launched process",
    )?;
    if error.is_none() {
        let platform = report["package_platform"]
            .as_str()
            .ok_or("missing platform")?;
        let p = &p009::pins()[platform];
        for (name, pin) in [
            ("artifact_id", "artifact_id"),
            ("original_sha256", "outer_sha"),
            ("archive_sha256", "archive_sha"),
            ("binary_sha256", "binary_sha"),
        ] {
            require(report[name] == p[pin], format!("wrong report field {name}"))?;
        }
        let mut expected = BTreeSet::from(["report.json", "operator.md", "MANIFEST.json"]);
        for entry in p["manifest"].as_array().ok_or("missing manifest")? {
            let name = entry["name"].as_str().unwrap();
            if entry["name"] == p["binary"] {
                continue;
            }
            let path = folder.join(name);
            require(
                entry["size"] == path.metadata()?.len() && entry["sha256"] == file_sha(&path)?,
                format!("mismatched evidence copy {name}"),
            )?;
            expected.insert(name);
        }
        let manifest: Value = serde_json::from_slice(&fs::read(folder.join("MANIFEST.json"))?)?;
        require(
            manifest["files"] == p["manifest"],
            "copied manifest mismatch",
        )?;
        let actual = fs::read_dir(folder)?
            .map(|x| x.map(|x| x.file_name().to_string_lossy().into_owned()))
            .collect::<io::Result<BTreeSet<_>>>()?;
        require(
            actual.iter().map(String::as_str).eq(expected),
            "unexpected retained file",
        )?;
    }
    Ok(report)
}

fn main() -> Result<()> {
    let original = PathBuf::from(
        env::args_os()
            .nth(1)
            .ok_or("usage: test-p009 ORIGINAL_ZIP")?,
    )
    .canonicalize()?;
    let binary = if let Some(arg) = env::args_os().nth(2) {
        PathBuf::from(arg).canonicalize()?
    } else {
        let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
        run(Command::new("cargo")
            .args(["build", "--locked", "--manifest-path"])
            .arg(manifest)
            .args(["--bin", "p009-operator"]))?;
        let filename = format!("p009-operator{}", env::consts::EXE_SUFFIX);
        let current = env::current_exe()?;
        let dir = current.parent().ok_or("missing executable directory")?;
        let binary = if dir.ends_with("release") {
            dir.parent().unwrap().join("debug").join(filename)
        } else {
            dir.join(filename)
        };
        binary.canonicalize()?
    };
    let work = tempfile::tempdir()?;
    let good = verify_case(work.path(), &binary, &original, None)?;
    require(
        matches!(
            good["artifact_id"].as_u64(),
            Some(16857644345 | 16858296275)
        ),
        "unrecognized artifact",
    )?;
    let tampered = work.path().join("tampered.zip");
    let mut bytes = fs::read(&original)?;
    let middle = bytes.len() / 2;
    bytes[middle] ^= 1;
    fs::write(&tampered, bytes)?;
    verify_case(
        work.path(),
        &binary,
        &tampered,
        Some("original Actions ZIP SHA-256 mismatch"),
    )?;
    verify_case(
        work.path(),
        &binary,
        &work.path().join("missing.zip"),
        Some("unaccepted original ZIP size"),
    )?;
    let package = p009::verified_package(&original)?;
    require(
        package
            .extract(&work.path().join("missing-app-dir"), work.path())
            .is_err(),
        "extraction I/O failure accepted",
    )?;
    println!("4/4 technical cases PASS; actual runtime UAT NOT_RUN");
    Ok(())
}
