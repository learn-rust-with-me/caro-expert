use crate::{Result, file_sha, p008, require, sha};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Write,
    path::Path,
    sync::LazyLock,
};

pub const HEAD: &str = "53dbe31517e7b5b7e60859946e7fe6a073b27f91";
pub const APP_HEAD: &str = "dfc26332c9934bc8fd761e3bb1a03fd6e092e85a";
pub const RUN: &str = "49496358146";
pub const LOCK: &str = "0546ad58300f46e7097843a1b3a897c748b0c93a135f03cfc19ddb38b85e68e0";
pub const CHECKLIST: &str = include_str!("p009-checklist.md");
static RECORD: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("p009-pins.json")).unwrap());

pub fn pins() -> &'static serde_json::Map<String, Value> {
    RECORD["pins"].as_object().unwrap()
}
pub fn sources() -> &'static Value {
    &RECORD["sources"]
}

pub struct Package {
    pub platform: &'static str,
    pub pin: &'static Value,
    pub data: BTreeMap<String, Vec<u8>>,
}

impl Package {
    pub fn binary_name(&self) -> &str {
        self.pin["binary"].as_str().unwrap()
    }
    pub fn extract(&self, app: &Path, evidence: &Path) -> Result<()> {
        for (name, contents) in &self.data {
            let target = app.join(name);
            fs::File::create_new(&target)?.write_all(contents)?;
            if name == self.binary_name() {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    fs::set_permissions(&target, fs::Permissions::from_mode(0o755))?;
                }
            } else {
                let file = evidence.join(name);
                fs::File::create_new(&file)?.write_all(contents)?;
                require(
                    file_sha(&file)? == sha(contents),
                    "evidence copy rehash mismatch",
                )?;
            }
            require(
                file_sha(&target)? == sha(contents),
                "extraction rehash mismatch",
            )?;
        }
        Ok(())
    }
}

pub fn verified_package(path: &Path) -> Result<Package> {
    let size = path
        .metadata()
        .ok()
        .filter(|info| info.is_file())
        .map(|info| info.len());
    require(
        size.is_some_and(|size| pins().values().any(|p| p["outer_size"] == size)),
        "unaccepted original ZIP size",
    )?;
    let digest = file_sha(path)?;
    let matching: Vec<_> = pins()
        .iter()
        .filter(|(_, p)| p["outer_sha"] == digest && p["outer_size"] == size.unwrap())
        .collect();
    require(matching.len() == 1, "original Actions ZIP SHA-256 mismatch")?;
    let (platform, pin) = matching[0];
    let archive = pin["archive"].as_str().unwrap();
    let sidecar = format!("{archive}.sha256");
    let outer = p008::read_archive(path, &BTreeSet::from([archive, sidecar.as_str()]), true)?;
    let (inner, _) = &outer[archive];
    require(
        pin["archive_size"] == inner.len() && pin["archive_sha"] == sha(inner),
        "inner archive mismatch",
    )?;
    let expected = [pin["archive_sha"].as_str().unwrap(), archive];
    require(
        std::str::from_utf8(&outer[&sidecar].0)?
            .split_whitespace()
            .eq(expected),
        "sidecar mismatch",
    )?;
    let rows = pin["manifest"].as_array().unwrap();
    let expected = rows
        .iter()
        .map(|r| r["name"].as_str().unwrap())
        .chain(["MANIFEST.json"])
        .collect();
    let temporary = tempfile::tempdir()?;
    let inner_path = temporary.path().join(archive);
    fs::write(&inner_path, inner)?;
    let data: BTreeMap<_, _> = p008::read_archive(&inner_path, &expected, false)?
        .into_iter()
        .map(|(k, (v, _))| (k, v))
        .collect();
    let manifest = p008::strict_json(&data["MANIFEST.json"])?;
    require(
        manifest["schema"] == 1 && manifest["files"] == pin["manifest"],
        "manifest pin mismatch",
    )?;
    for row in rows {
        let bytes = &data[row["name"].as_str().unwrap()];
        require(
            row["size"] == bytes.len() && row["sha256"] == sha(bytes),
            "manifest digest mismatch",
        )?;
    }
    let meta = p008::strict_json(&data["BUILD.json"])?;
    require(
        meta["head"] == HEAD
            && meta["accepted_app_head"] == APP_HEAD
            && meta["run"] == RUN
            && meta["attempt"] == 1
            && meta["platform"] == *platform
            && meta["lock_sha256"] == LOCK
            && meta["source_sha256"] == *sources()
            && meta["checkout_bytes_verified"] == true,
        "source/run pin mismatch",
    )?;
    require(
        meta["binary"]
            == json!({"name":pin["binary"],"sha256":pin["binary_sha"],"size":pin["binary_size"]}),
        "binary pin mismatch",
    )?;
    Ok(Package {
        platform,
        pin,
        data,
    })
}
