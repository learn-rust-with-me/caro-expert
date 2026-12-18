use caro_tools::{
    Flags, Result, inventory, p008, p009, require,
    security_audit::{self, put},
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

fn main() -> Result<()> {
    let mut args = env::args_os().skip(1);
    let mode = args
        .next()
        .ok_or("usage: p010-security static|provenance|scan --out DIRECTORY")?
        .into_string()
        .map_err(|_| "invalid audit mode")?;
    let mut args = Flags::from_args(args)?;
    let out = args.path("--out")?;
    let windows = args.optional_path("--windows");
    let linux = args.optional_path("--linux");
    let cache = args.optional_path("--cache");
    let db = args.optional_path("--db");
    args.finish()?;
    let root = env::current_dir()?;
    fs::create_dir_all(&out)?;
    let lock = security_audit::frozen_lock(&root)?;
    match mode.as_str() {
        "static" => {
            let (windows, linux) = (
                windows.ok_or("missing --windows")?,
                linux.ok_or("missing --linux")?,
            );
            let identities = lock
                .iter()
                .map(inventory::identity)
                .collect::<Result<BTreeSet<_>>>()?;
            put(
                &out,
                "inventory-recheck.json",
                &inventory::collect(&windows, &linux, &identities)?,
            )?;
            let native = [windows, linux]
                .iter()
                .map(|path| security_audit::native(&root, &out, &p009::verified_package(path)?))
                .collect::<Result<Vec<_>>>()?;
            put(
                &out,
                "native-runtime.json",
                &json!({"binaries":native,"actual_runtime":"DEFERRED","dynamically_loaded_and_transitive_libraries":"UNVERIFIED"}),
            )?;
            let workflows = security_audit::scan_workflows(&root)?;
            let mutable = workflows
                .iter()
                .flat_map(|w| w["uses"].as_array().unwrap())
                .filter(|a| a["immutable_git_ref"] == false)
                .count();
            put(
                &out,
                "ci-supply-chain.json",
                &json!({"workflows":workflows,"mutable_external_action_refs":mutable,
                "runner_toolchain_OS_package_resolution":"NOT_HERMETIC","build_attestation":"NOT_ESTABLISHED","distribution":"BLOCKED"}),
            )?;
            println!("Original package static inspection complete; no runtime execution");
        }
        "provenance" => {
            let rows = security_audit::archives(&lock, &cache.ok_or("missing --cache")?)?;
            let mut counts = BTreeMap::new();
            for row in &rows {
                *counts
                    .entry(row["status"].as_str().unwrap())
                    .or_insert(0usize) += 1;
            }
            put(
                &out,
                "crate-provenance.json",
                &json!({"lock_identities":lock.len(),"registry_count":rows.len(),
                "counts":counts,"rows":rows,"local_root":"FROZEN_GIT_SOURCE",
                "scope":"fresh registry crate archives compared to lock; not publisher identity or historical build attestation"}),
            )?;
            println!("Crate archive checks: {counts:?}");
            require(
                counts == BTreeMap::from([("MATCH", 370)]),
                "crate provenance incomplete or mismatch",
            )?;
        }
        "scan" => {
            let db_head = p008::git(&db.ok_or("missing --db")?, &["rev-parse", "HEAD"])?;
            let report: Value = serde_json::from_slice(&fs::read(out.join("rustsec.json"))?)?;
            let rc = fs::read_to_string(out.join("rustsec-exit.txt"))?
                .trim()
                .parse()?;
            let mut summary = security_audit::validate_scan(&report, rc, &db_head, lock.len())?;
            summary["audit_head"] = json!(p008::git(&root, &["rev-parse", "HEAD"])?);
            summary["utc"] = json!(OffsetDateTime::now_utc().format(&Rfc3339)?);
            summary["lock_sha256"] = json!(p009::LOCK);
            summary["scanner"] = json!(fs::read_to_string(out.join("scanner-version.txt"))?.trim());
            put(&out, "rustsec-disposition.json", &summary)?;
            println!("{}", serde_json::to_string_pretty(&summary)?);
        }
        _ => return Err("unknown P010.2 audit mode".into()),
    }
    Ok(())
}
