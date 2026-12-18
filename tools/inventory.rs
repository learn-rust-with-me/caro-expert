use crate::{Result, p008, p009, require, sha};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

pub type Identity = (String, String, Option<String>);
pub type Inventory = BTreeMap<Identity, Value>;
const TARGETS: [(&str, &str, usize); 2] = [
    ("windows-x64", "x86_64-pc-windows-msvc", 223),
    ("linux-x64", "x86_64-unknown-linux-gnu", 268),
];

pub fn identity(row: &Value) -> Result<Identity> {
    let name = row["name"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or("invalid package identity")?;
    let version = row["version"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or("invalid package identity")?;
    let source = if row["source"].is_null() {
        None
    } else {
        Some(
            row["source"]
                .as_str()
                .ok_or("invalid package source")?
                .to_owned(),
        )
    };
    Ok((name.to_owned(), version.to_owned(), source))
}

pub fn frozen_file(root: &Path, path: &str) -> Result<Vec<u8>> {
    let data = p008::git_blob(root, "HEAD", path)?;
    require(
        p009::sources()[path] == sha(&data),
        format!("frozen source digest mismatch: {path}"),
    )?;
    Ok(data)
}

pub fn lock(root: &Path) -> Result<Vec<Value>> {
    let data = frozen_file(root, "Cargo.lock")?;
    let value: toml::Value = toml::from_str(std::str::from_utf8(&data)?)?;
    Ok(value["package"]
        .as_array()
        .ok_or("missing lock packages")?
        .iter()
        .map(|row| serde_json::to_value(row))
        .collect::<serde_json::Result<_>>()?)
}

pub fn flags(expression: Option<&str>) -> Vec<&'static str> {
    let Some(expression) = expression else {
        return vec!["MISSING_LICENSE_METADATA"];
    };
    [
        ("/", "LEGACY_SLASH_EXPRESSION"),
        (" AND ", "AND_EXPRESSION"),
        (" WITH ", "EXCEPTION_EXPRESSION"),
        ("GPL-", "GPL_ALTERNATIVE_OR_TERM_REVIEW"),
        ("Unicode", "UNICODE_NOTICE_REVIEW"),
        ("CDLA-", "CDLA_NOTICE_REVIEW"),
    ]
    .into_iter()
    .filter_map(|(token, label)| expression.contains(token).then_some(label))
    .collect()
}

pub fn validate(data: &Value, platform: &str, lock: &BTreeSet<Identity>) -> Result<Inventory> {
    let (_, triple, count) = TARGETS
        .into_iter()
        .find(|(name, _, _)| *name == platform)
        .ok_or("unknown package platform")?;
    require(
        data["schema"] == 1 && data["target"] == triple,
        "metadata schema/target mismatch",
    )?;
    require(
        data["status"] == "METADATA_ONLY_NOT_LICENSE_CLEARANCE"
            && data["root_license_present"] == false,
        "metadata scope mismatch",
    )?;
    let mut rows = Inventory::new();
    for row in data["packages"]
        .as_array()
        .ok_or("invalid dependency list")?
    {
        let fields = row.as_object().ok_or("row schema mismatch")?;
        require(
            fields.keys().map(String::as_str).eq([
                "license",
                "license_file_declared",
                "name",
                "source",
                "version",
            ]),
            "row schema mismatch",
        )?;
        let key = identity(row)?;
        require(
            row["license"].is_null()
                || row["license"]
                    .as_str()
                    .is_some_and(|s| !s.trim().is_empty()),
            "invalid license metadata",
        )?;
        require(
            row["license_file_declared"].is_boolean(),
            "invalid license file flag",
        )?;
        require(
            lock.contains(&key),
            "dependency identity not in frozen lock",
        )?;
        require(
            rows.insert(key, row.clone()).is_none(),
            "duplicate dependency identity",
        )?;
    }
    require(rows.len() == count, "dependency count mismatch")?;
    Ok(rows)
}

pub fn collect(windows: &Path, linux: &Path, lock: &BTreeSet<Identity>) -> Result<Value> {
    require(lock.len() == 371, "frozen lock count mismatch")?;
    let mut tables = Vec::new();
    let mut packages = Vec::new();
    for ((expected, _, _), path) in TARGETS.into_iter().zip([windows, linux]) {
        let p = p009::verified_package(path)?;
        require(p.platform == expected, "unexpected package platform")?;
        let raw = p008::strict_json(&p.data["DEPENDENCIES.json"])?;
        tables.push(validate(&raw, p.platform, lock)?);
        packages.push(json!({"platform":p.platform,"artifact_id":p.pin["artifact_id"],"original_sha256":p.pin["outer_sha"]}));
    }
    let w = &tables[0];
    let l = &tables[1];
    let mut shared = 0;
    for (key, row) in w {
        if let Some(other) = l.get(key) {
            require(other == row, "cross-platform metadata conflict")?;
            shared += 1;
        }
    }
    let union: BTreeMap<_, _> = w.iter().chain(l).collect();
    require(union.len() == 275, "union count mismatch")?;
    let (mut licenses, mut flags_count) = (BTreeMap::new(), BTreeMap::new());
    let mut rows = Vec::new();
    for (key, row) in &union {
        let mut row = (*row).clone();
        let license = row["license"].as_str();
        let review = flags(license);
        *licenses
            .entry(license.unwrap_or("<missing>").to_owned())
            .or_insert(0usize) += 1;
        for flag in &review {
            *flags_count.entry(*flag).or_insert(0usize) += 1;
        }
        let platforms: Vec<_> = tables
            .iter()
            .zip(TARGETS)
            .filter(|(t, _)| t.contains_key(*key))
            .map(|(_, (platform, _, _))| platform)
            .collect();
        row["platforms"] = json!(platforms);
        row["review_flags"] = json!(review);
        row["notice_review"] = json!("NOT_RUN");
        rows.push(row);
    }
    Ok(
        json!({"schema":1,"package_head":p009::HEAD,"app_head":p009::APP_HEAD,"package_run":p009::RUN,"attempt":1,
        "packages":packages,"inventory_status":"VERIFIED_METADATA_ONLY","distribution_status":"BLOCKED","lock_identities":lock.len(),
        "platform_counts":{"windows-x64":223,"linux-x64":268},"union":union.len(),"shared":shared,"windows_only":w.len()-shared,
        "linux_only":l.len()-shared,"lock_only":lock.len()-union.len(),"license_expressions":licenses,"review_flags":flags_count,
        "root_license":"NOT_DECLARED","third_party_notice_review":"NOT_RUN","advisory_scan":"NOT_RUN","runtime_uat":"DEFERRED","rows":rows}),
    )
}
