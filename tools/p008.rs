use crate::{Result, capture, command, file_sha, require, sha, text};
use flate2::read::GzDecoder;
use serde::de::{self, DeserializeSeed, MapAccess, SeqAccess, Visitor};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt, fs,
    io::{Read, Write},
    path::Path,
};

pub const APP: &str = "dfc26332c9934bc8fd761e3bb1a03fd6e092e85a";
pub const QUICKSTART: &str = "docs/P008_PACKAGE_QUICKSTART.md";
pub const MAX_FILE: u64 = 128 * 1024 * 1024;
pub const MAX_TOTAL: u64 = 256 * 1024 * 1024;
const COMMON: [&str; 5] = [
    "QUICKSTART.md",
    "BUILD.json",
    "DEPENDENCIES.json",
    "RUNTIME.txt",
    "MANIFEST.json",
];

#[derive(Clone, Copy)]
pub struct Target {
    pub name: &'static str,
    pub triple: &'static str,
    pub exe: &'static str,
    pub extension: &'static str,
}

pub const TARGETS: [Target; 2] = [
    Target {
        name: "windows-x64",
        triple: "x86_64-pc-windows-msvc",
        exe: "caro-iced.exe",
        extension: ".zip",
    },
    Target {
        name: "linux-x64",
        triple: "x86_64-unknown-linux-gnu",
        exe: "caro-iced",
        extension: ".tar.gz",
    },
];

impl Target {
    pub fn named(name: &str) -> Result<Self> {
        TARGETS
            .into_iter()
            .find(|target| target.name == name)
            .ok_or_else(|| format!("unsupported platform {name}").into())
    }

    pub fn archive(self, head: &str) -> Result<String> {
        let short = head.get(..12).ok_or("head is too short")?;
        require(
            head.len() == 40 && head.bytes().all(|byte| byte.is_ascii_hexdigit()),
            "invalid head SHA",
        )?;
        Ok(format!(
            "caro-iced-0.2.0-{}-{short}{}",
            self.name, self.extension
        ))
    }

    pub fn member_mode(self, name: &str) -> u32 {
        if self.exe == name { 0o755 } else { 0o644 }
    }
}

pub fn git(root: &Path, args: &[&str]) -> Result<String> {
    text(command(root, "git").args(args))
}

pub fn git_blob(root: &Path, reference: &str, path: &str) -> Result<Vec<u8>> {
    capture(command(root, "git").args(["cat-file", "blob", &format!("{reference}:{path}")]))
}

pub fn pins(root: &Path, reference: &str) -> Result<BTreeMap<String, String>> {
    let listing = git(
        root,
        &[
            "ls-tree",
            "-r",
            reference,
            "--",
            "src",
            "Cargo.toml",
            "Cargo.lock",
        ],
    )?;
    listing
        .lines()
        .map(|line| {
            let (entry, path) = line.split_once('\t').ok_or("invalid git tree line")?;
            let fields: Vec<_> = entry.split_whitespace().collect();
            require(
                fields.len() == 3 && fields[..2] == ["100644", "blob"],
                "unexpected source entry",
            )?;
            Ok((path.to_owned(), fields[2].to_owned()))
        })
        .collect()
}

pub fn checkout_digests<'a>(
    root: &Path,
    reference: &str,
    paths: impl IntoIterator<Item = &'a String>,
) -> Result<BTreeMap<String, String>> {
    paths
        .into_iter()
        .map(|path| {
            let bytes = git_blob(root, reference, path)?;
            let local = root.join(path);
            require(
                local.symlink_metadata()?.is_file() && fs::read(local)? == bytes,
                format!("checkout bytes differ from pinned Git blob: {path}"),
            )?;
            Ok((path.clone(), sha(&bytes)))
        })
        .collect()
}

struct UniqueValue;

impl<'de> DeserializeSeed<'de> for UniqueValue {
    type Value = Value;

    fn deserialize<D: serde::Deserializer<'de>>(
        self,
        deserializer: D,
    ) -> std::result::Result<Value, D::Error> {
        deserializer.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for UniqueValue {
    type Value = Value;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("JSON without duplicate keys")
    }

    fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> std::result::Result<Value, M::Error> {
        let mut result = serde_json::Map::new();
        while let Some(key) = map.next_key::<String>()? {
            let value = map.next_value_seed(UniqueValue)?;
            if result.insert(key, value).is_some() {
                return Err(de::Error::custom("duplicate JSON key"));
            }
        }
        Ok(Value::Object(result))
    }

    fn visit_seq<S: SeqAccess<'de>>(self, mut seq: S) -> std::result::Result<Value, S::Error> {
        let mut result = Vec::new();
        while let Some(value) = seq.next_element_seed(UniqueValue)? {
            result.push(value);
        }
        Ok(Value::Array(result))
    }

    fn visit_str<E: de::Error>(self, value: &str) -> std::result::Result<Value, E> {
        Ok(json!(value))
    }
    fn visit_bool<E: de::Error>(self, value: bool) -> std::result::Result<Value, E> {
        Ok(json!(value))
    }
    fn visit_i64<E: de::Error>(self, value: i64) -> std::result::Result<Value, E> {
        Ok(json!(value))
    }
    fn visit_u64<E: de::Error>(self, value: u64) -> std::result::Result<Value, E> {
        Ok(json!(value))
    }
    fn visit_f64<E: de::Error>(self, value: f64) -> std::result::Result<Value, E> {
        Ok(json!(value))
    }
    fn visit_unit<E: de::Error>(self) -> std::result::Result<Value, E> {
        Ok(Value::Null)
    }
}

pub fn strict_json(bytes: &[u8]) -> Result<Value> {
    let mut input = serde_json::Deserializer::from_slice(bytes);
    let value = UniqueValue.deserialize(&mut input)?;
    input.end()?;
    Ok(value)
}

pub type Members = BTreeMap<String, (Vec<u8>, u32)>;

pub fn read_archive(path: &Path, expected: &BTreeSet<&str>, outer: bool) -> Result<Members> {
    let file = fs::File::open(path)?;
    require(
        (1..=MAX_TOTAL).contains(&file.metadata()?.len()),
        "invalid archive size",
    )?;
    let mut result = Members::new();
    let mut total = 0;
    let mut record = |name: &str, size: u64, mode, reader: &mut dyn Read| -> Result<()> {
        require(
            expected.contains(name) && !result.contains_key(name),
            format!("unexpected/duplicate member {name}"),
        )?;
        let limit = if outer { MAX_TOTAL } else { MAX_FILE };
        require(
            (1..=limit).contains(&size) && total + size <= MAX_TOTAL,
            "archive uncompressed size limit",
        )?;
        let mut data = Vec::new();
        reader.take(size + 1).read_to_end(&mut data)?;
        require(data.len() as u64 == size, format!("wrong size for {name}"))?;
        result.insert(name.to_owned(), (data, mode));
        total += size;
        Ok(())
    };
    if path.extension().is_some_and(|ext| ext == "zip") {
        let mut zip = crate::archive::open_zip(path)?;
        for index in 0..zip.len() {
            let mut item = zip.by_index(index)?;
            let name = std::str::from_utf8(item.name_raw())?.to_owned();
            let mode = item.unix_mode().unwrap_or(0);
            let kind = mode & 0o170000;
            require(
                !item.is_dir() && !item.encrypted() && (kind == 0o100000 || (outer && kind == 0)),
                "not an unencrypted regular ZIP file",
            )?;
            record(&name, item.size(), mode & 0o7777, &mut item)?;
        }
    } else {
        require(
            !outer && path.to_string_lossy().ends_with(".tar.gz"),
            "unknown archive format",
        )?;
        let mut archive = tar::Archive::new(GzDecoder::new(file));
        for entry in archive.entries()? {
            let mut item = entry?;
            let name = std::str::from_utf8(&item.path_bytes())?.to_owned();
            require(
                item.header().entry_type().is_file(),
                "not a regular tar member",
            )?;
            record(&name, item.size(), item.header().mode()?, &mut item)?;
        }
    }
    require(result.len() == expected.len(), "missing package members")?;
    Ok(result)
}

fn u16_at(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes(bytes[offset..offset + 2].try_into().unwrap())
}

pub fn check_binary(bytes: &[u8], target: Target) -> Result<&'static str> {
    if target.name == "windows-x64" {
        require(
            bytes.len() >= 0x40 && bytes.starts_with(b"MZ"),
            "missing PE DOS header",
        )?;
        let offset = u32::from_le_bytes(bytes[0x3c..0x40].try_into()?) as usize;
        require(
            offset >= 0x40
                && offset <= bytes.len().saturating_sub(94)
                && &bytes[offset..offset + 4] == b"PE\0\0",
            "invalid PE signature",
        )?;
        require(u16_at(bytes, offset + 4) == 0x8664, "not AMD64 PE")?;
        let size = u16_at(bytes, offset + 20) as usize;
        require(
            size >= 70 && size <= bytes.len() - offset - 24,
            "invalid optional header",
        )?;
        require(u16_at(bytes, offset + 24) == 0x20b, "not PE32+")?;
        require(
            u16_at(bytes, offset + 24 + 68) == 2,
            "not Windows GUI subsystem",
        )?;
        Ok("PE32+ AMD64 GUI")
    } else {
        require(
            bytes.len() >= 64 && bytes.starts_with(b"\x7fELF\x02\x01\x01"),
            "not little-endian ELF64",
        )?;
        require(
            matches!(u16_at(bytes, 16), 2 | 3) && u16_at(bytes, 18) == 62,
            "not x86-64 executable ELF",
        )?;
        Ok("ELF64 x86-64")
    }
}

pub fn verify(
    root: &Path,
    directory: &Path,
    target: Target,
    head: &str,
    run: &str,
    attempt: u32,
) -> Result<Value> {
    let name = target.archive(head)?;
    let sidecar_name = format!("{name}.sha256");
    let entries = fs::read_dir(directory)?
        .map(|entry| Ok(entry?.file_name()))
        .collect::<std::io::Result<BTreeSet<_>>>()?;
    require(
        entries == BTreeSet::from([name.clone().into(), sidecar_name.clone().into()]),
        "unexpected package directory contents",
    )?;
    let archive = directory.join(&name);
    let sidecar = directory.join(sidecar_name);
    require(
        archive.symlink_metadata()?.is_file()
            && sidecar.symlink_metadata()?.is_file()
            && sidecar.metadata()?.len() <= 512,
        "invalid sidecar/package",
    )?;
    let digest = file_sha(&archive)?;
    require(
        fs::read_to_string(sidecar)?
            .lines()
            .eq([format!("{digest}  {name}")]),
        "outer package digest mismatch",
    )?;
    let expected = COMMON.into_iter().chain([target.exe]).collect();
    let members = read_archive(&archive, &expected, false)?;
    let bytes = |name: &str| members[name].0.as_slice();

    let manifest = strict_json(bytes("MANIFEST.json"))?;
    require(manifest["schema"] == 1, "manifest schema")?;
    let mut found = BTreeSet::new();
    for row in manifest["files"]
        .as_array()
        .ok_or("manifest files not an array")?
    {
        let key = row["name"].as_str().ok_or("missing manifest name")?;
        require(
            key != "MANIFEST.json" && members.contains_key(key) && found.insert(key),
            "manifest membership",
        )?;
        require(
            row["size"] == bytes(key).len() && row["sha256"] == sha(bytes(key)),
            format!("payload digest {key}"),
        )?;
        require(
            row["mode"] == format!("{:04o}", target.member_mode(key)),
            "manifest mode",
        )?;
    }
    require(found.len() == members.len() - 1, "manifest coverage")?;
    require(
        members
            .iter()
            .all(|(name, (_, mode))| *mode == target.member_mode(name)),
        "archive permission mismatch",
    )?;

    let build = strict_json(bytes("BUILD.json"))?;
    require(
        build["schema"] == 1 && build["head"] == head && build["accepted_app_head"] == APP,
        "wrong source head",
    )?;
    require(
        build["run"] == run && build["attempt"] == attempt,
        "wrong CI run/attempt",
    )?;
    require(
        build["platform"] == target.name
            && build["target"] == target.triple
            && build["version"] == "0.2.0",
        "wrong target/version",
    )?;
    let pins_at_head = pins(root, head)?;
    require(
        build["package"] == "caro-iced"
            && build["source_pins"] == json!(pins_at_head)
            && pins_at_head == pins(root, APP)?,
        "accepted app tree mismatch",
    )?;
    let canonical: BTreeMap<_, _> = pins_at_head
        .keys()
        .map(|path| Ok((path, sha(&git_blob(root, head, path)?))))
        .collect::<Result<_>>()?;
    require(
        build["checkout_bytes_verified"] == true && build["source_sha256"] == json!(canonical),
        "producer raw source digest mismatch",
    )?;
    let lock = git_blob(root, head, "Cargo.lock")?;
    require(build["lock_sha256"] == sha(&lock), "lock SHA-256 mismatch")?;
    require(
        build["engine"] == json!({"budget_ms":1700,"max_depth":12,"default_workers":1}),
        "engine config mismatch",
    )?;
    require(
        build["runtime_uat"] == "NOT_RUN"
            && build["distribution"] == "INTERNAL_CANDIDATE_ONLY"
            && build["license_clearance"] == "NOT_ESTABLISHED",
        "invalid acceptance claim",
    )?;
    require(
        build["binary"]
            == json!({"name":target.exe,"size":bytes(target.exe).len(),"sha256":sha(bytes(target.exe))}),
        "binary metadata mismatch",
    )?;

    let inventory = strict_json(bytes("DEPENDENCIES.json"))?;
    require(
        inventory["schema"] == 1
            && inventory["target"] == target.triple
            && inventory["status"] == "METADATA_ONLY_NOT_LICENSE_CLEARANCE",
        "license metadata contract",
    )?;
    let packages = inventory["packages"]
        .as_array()
        .ok_or("invalid dependency inventory")?;
    require(
        packages.len() > 1
            && packages
                .iter()
                .any(|p| p["name"] == "caro-iced" && p["version"] == "0.2.0"),
        "dependency inventory",
    )?;
    let lock: toml::Value = toml::from_str(std::str::from_utf8(&lock)?)?;
    let locked: BTreeSet<_> = lock["package"]
        .as_array()
        .ok_or("missing lock packages")?
        .iter()
        .map(|p| {
            (
                p["name"].as_str(),
                p["version"].as_str(),
                p.get("source").and_then(toml::Value::as_str),
            )
        })
        .collect();
    let mut recorded = BTreeSet::new();
    for entry in packages {
        let identity = (
            entry["name"].as_str(),
            entry["version"].as_str(),
            entry["source"].as_str(),
        );
        require(
            locked.contains(&identity) && recorded.insert(identity),
            "unlocked/duplicate dependency identity",
        )?;
        require(
            (entry["license"].is_null() || entry["license"].is_string())
                && entry["license_file_declared"].is_boolean(),
            "dependency metadata schema",
        )?;
    }
    require(
        bytes("QUICKSTART.md") == git_blob(root, head, QUICKSTART)?,
        "quickstart source mismatch",
    )?;
    let runtime = std::str::from_utf8(bytes("RUNTIME.txt"))?;
    require(runtime.contains("NOT_RUN"), "runtime claim missing")?;
    if target.name == "linux-x64" {
        require(
            runtime.contains("ldd:\n") && !runtime.contains("not found"),
            "missing loader evidence",
        )?;
    }
    let architecture = check_binary(bytes(target.exe), target)?;
    let temp = tempfile::TempDir::with_prefix("p008-extract-")?;
    for (name, (data, _mode)) in &members {
        let dest = temp.path().join(name);
        fs::File::create_new(&dest)?.write_all(data)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&dest, fs::Permissions::from_mode(*_mode))?;
            require(
                dest.metadata()?.permissions().mode() & 0o7777 == *_mode,
                "extracted permission mismatch",
            )?;
        }
        require(file_sha(&dest)? == sha(data), "extraction digest mismatch")?;
    }
    require(
        fs::read_dir(temp.path())?.count() == members.len(),
        "extraction membership",
    )?;
    Ok(json!({
        "platform": target.name, "head": head, "run": run, "attempt": attempt, "archive": name,
        "archive_sha256": digest, "archive_size": archive.metadata()?.len(), "binary": build["binary"],
        "architecture": architecture, "manifest_entries": found.len(), "dependency_records": packages.len(),
        "lock_sha256": build["lock_sha256"], "source_sha256": canonical, "dependency_lock_membership": "PASS",
        "root_license_present": inventory["root_license_present"], "rustc": build["rustc"],
        "static_package_verification": "PASS", "runtime_uat": "NOT_RUN", "license_clearance": "NOT_ESTABLISHED"
    }))
}
