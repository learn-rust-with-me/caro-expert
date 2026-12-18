use caro_tools::{Result, inventory, p008, p009, require};
use serde_json::{Value, json};
use std::{collections::BTreeSet, env, fs, path::PathBuf};

fn main() -> Result<()> {
    let [report, archive]: [PathBuf; 2] = env::args_os()
        .skip(1)
        .map(PathBuf::from)
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| "usage: test-p010 REPORT WINDOWS_ARCHIVE")?;
    let report: Value = serde_json::from_slice(&fs::read(report)?)?;
    let rows = report["rows"].as_array().ok_or("missing report rows")?;
    for (name, expected) in [
        ("inventory_status", json!("VERIFIED_METADATA_ONLY")),
        ("distribution_status", json!("BLOCKED")),
        ("union", json!(275)),
        ("shared", json!(216)),
        ("windows_only", json!(7)),
        ("linux_only", json!(52)),
        ("lock_only", json!(96)),
        ("root_license", json!("NOT_DECLARED")),
        ("advisory_scan", json!("NOT_RUN")),
    ] {
        require(
            report[name] == expected,
            format!("unexpected report field {name}"),
        )?;
    }
    require(
        rows.len() == 275 && rows.iter().all(|row| row["notice_review"] == "NOT_RUN"),
        "unexpected report scope",
    )?;
    let package = p009::verified_package(&archive)?;
    require(package.platform == "windows-x64", "wrong package platform")?;
    let metadata = p008::strict_json(&package.data["DEPENDENCIES.json"])?;
    let lock = rows
        .iter()
        .map(inventory::identity)
        .collect::<Result<BTreeSet<_>>>()?;
    require(
        inventory::validate(&metadata, package.platform, &lock)?.len() == 223,
        "invalid package count",
    )?;
    let mut duplicate = metadata.clone();
    duplicate["packages"]
        .as_array_mut()
        .unwrap()
        .push(metadata["packages"][0].clone());
    let mut unknown = metadata.clone();
    unknown["packages"][0]["version"] = json!("0.0.invalid");
    let mut target = metadata.clone();
    target["target"] = json!("wrong");
    let mut status = metadata.clone();
    status["status"] = json!("LICENSE_CLEARANCE_PASS");
    let mut license = metadata.clone();
    license["packages"][0]["license"] = json!("");
    for (bad, reason) in [
        (duplicate, "duplicate dependency identity"),
        (unknown, "dependency identity not in frozen lock"),
        (target, "metadata schema/target mismatch"),
        (status, "metadata scope mismatch"),
        (license, "invalid license metadata"),
    ] {
        let error = inventory::validate(&bad, package.platform, &lock)
            .expect_err("invalid metadata accepted");
        require(
            error.to_string() == reason,
            format!("unexpected error {error}"),
        )?;
    }
    require(
        inventory::flags(None) == ["MISSING_LICENSE_METADATA"],
        "missing license flag",
    )?;
    require(
        inventory::flags(Some("Apache-2.0 OR GPL-2.0-only"))
            .contains(&"GPL_ALTERNATIVE_OR_TERM_REVIEW"),
        "GPL flag",
    )?;
    require(
        inventory::flags(Some("MIT/Apache-2.0")).contains(&"LEGACY_SLASH_EXPRESSION"),
        "legacy slash flag",
    )?;
    println!(
        "8/8 inventory assertions/rejection groups PASS; release BLOCKED; runtime UAT not executed"
    );
    Ok(())
}
