use caro_tools::{Flags, Result, inventory, json_bytes, p008, p009, require};
use serde_json::json;
use std::{collections::BTreeSet, env, fs, path::PathBuf};

fn main() -> Result<()> {
    let mut args = env::args_os().skip(1);
    let windows = PathBuf::from(args.next().ok_or("missing Windows archive")?);
    let linux = PathBuf::from(args.next().ok_or("missing Linux archive")?);
    let mut args = Flags::from_args(args)?;
    let output = args.path("--output")?;
    args.finish()?;
    let root = env::current_dir()?;
    for path in p009::sources().as_object().unwrap().keys() {
        inventory::frozen_file(&root, path)?;
    }
    let data = inventory::frozen_file(&root, "Cargo.toml")?;
    let cargo: toml::Value = toml::from_str(std::str::from_utf8(&data)?)?;
    let package = cargo.get("package").ok_or("missing package metadata")?;
    require(
        ["license", "license-file"].into_iter().all(|key| {
            package
                .get(key)
                .and_then(toml::Value::as_str)
                .is_none_or(str::is_empty)
        }),
        "root license metadata changed; review required",
    )?;
    let files = p008::git(&root, &["ls-tree", "--name-only", "HEAD"])?;
    require(
        !files.lines().any(|line| {
            ["LICENSE", "LICENCE", "COPYING"]
                .into_iter()
                .any(|prefix| line.to_ascii_uppercase().starts_with(prefix))
        }),
        "root license file changed; review required",
    )?;
    let lock = inventory::lock(&root)?
        .iter()
        .map(inventory::identity)
        .collect::<Result<BTreeSet<_>>>()?;
    let mut report = inventory::collect(&windows, &linux, &lock)?;
    report["audit_head"] = json!(p008::git(&root, &["rev-parse", "HEAD"])?);
    report["canonical_lock_sha256"] = json!(p009::LOCK);
    fs::write(output, json_bytes(&report)?)?;
    report.as_object_mut().unwrap().remove("rows");
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}
