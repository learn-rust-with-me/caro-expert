use crate::{Result, file_sha, inventory, json_bytes, require, sha};
use flate2::read::GzDecoder;
use regex::Regex;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Read,
    path::Path,
    sync::LazyLock,
};

const MAX_LEGAL: u64 = 16 * 1024 * 1024;
static NOTICE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?:licen[cs]e|copying|copyright|notice|unlicense|ofl|patents?|authors?|third[-_ .]?party|legal|exceptions?|licences?)(?:$|[._ -].*|s$)").unwrap()
});
static PERMISSIVE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b(?:MIT|ISC|BSD-[23]-Clause|Zlib|BSL-1\.0)\b").unwrap());

pub fn obligations(expression: Option<&str>) -> Vec<&'static str> {
    let e = expression.unwrap_or("");
    let mut tasks = vec![
        "REVIEW_ORIGINAL_TEXT_AND_COPYRIGHT",
        "REVIEW_BUNDLED_RESOURCE_AND_BINARY_SCOPE",
    ];
    for (needed, task) in [
        (
            PERMISSIVE.is_match(e),
            "ATTRIBUTION_AND_LICENSE_CONDITIONS_REVIEW",
        ),
        (
            e.contains("Apache-2.0"),
            "APACHE_NOTICE_PATENT_AND_MODIFICATION_REVIEW",
        ),
        (e.contains("GPL-"), "COPYLEFT_AND_SOURCE_OBLIGATION_REVIEW"),
        (
            e.contains("Unicode-") || e.contains("CDLA-"),
            "DATA_AND_UNICODE_TERMS_REVIEW",
        ),
        (
            e.contains("CC0-") || e.contains("Unlicense"),
            "WAIVER_AND_FALLBACK_TERMS_REVIEW",
        ),
        (
            e.contains(" OR ") || e.contains('/'),
            "ALTERNATIVE_SELECTION_UNRESOLVED",
        ),
        (e.contains(" AND "), "COMBINED_OBLIGATIONS_REVIEW"),
        (e.contains(" WITH "), "EXCEPTION_SCOPE_REVIEW"),
        (e.contains('/'), "LEGACY_EXPRESSION_REVIEW"),
        (e.is_empty(), "MISSING_DECLARATION"),
    ] {
        if needed {
            tasks.push(task);
        }
    }
    tasks.sort_unstable();
    tasks
}

fn safe(name: &str, prefix: &str) -> Result<String> {
    let parts: Vec<_> = name.split('/').collect();
    require(
        !name.contains('\\')
            && parts[0] == prefix
            && parts.iter().all(|p| !matches!(*p, "" | "." | "..")),
        format!("unsafe archive member: {name}"),
    )?;
    Ok(parts[1..].join("/"))
}

fn normalized(name: &str) -> Option<String> {
    if name.starts_with('/') || name.contains('\\') {
        return None;
    }
    let mut parts = Vec::new();
    for part in name.split('/') {
        match part {
            "" | "." => (),
            ".." => {
                parts.pop()?;
            }
            _ => parts.push(part),
        }
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

fn read_blob(file: &mut impl Read, size: u64, name: &str) -> Result<Vec<u8>> {
    let mut content = Vec::new();
    file.take(size + 1).read_to_end(&mut content)?;
    require(
        content.len() as u64 == size,
        format!("truncated crate member: {name}"),
    )?;
    Ok(content)
}

fn store(directory: &Path, content: &[u8]) -> Result<String> {
    let digest = sha(content);
    let blob = directory.join(&digest);
    if blob.exists() {
        require(fs::read(&blob)? == content, "content-store collision")?;
    } else {
        fs::write(blob, content)?;
    }
    Ok(digest)
}

struct Member {
    kind: tar::EntryType,
    size: u64,
}

pub fn scan_archive(raw: &[u8], row: &Value, expected: &str, directory: &Path) -> Result<Value> {
    let (name, version, _) = inventory::identity(row)?;
    require(
        sha(raw) == expected,
        format!("crate checksum mismatch: {name}"),
    )?;
    let prefix = format!("{name}-{version}");
    let mut files = BTreeMap::new();
    let mut manifest = None;
    let mut archive = tar::Archive::new(GzDecoder::new(raw));
    for member in archive.entries()? {
        let mut member = member?;
        let kind = member.header().entry_type();
        let name = std::str::from_utf8(&member.path_bytes())?.to_owned();
        let path = safe(
            if kind.is_dir() {
                name.trim_end_matches('/')
            } else {
                &name
            },
            &prefix,
        )?;
        if path.is_empty() {
            require(kind.is_dir(), "invalid archive root")?;
            continue;
        }
        let size = member.size();
        if path == "Cargo.toml" {
            require(
                kind.is_file() && size <= MAX_LEGAL,
                "not a bounded regular text candidate: Cargo.toml",
            )?;
            manifest = Some(read_blob(&mut member, size, &path)?);
        }
        require(
            files.insert(path.clone(), Member { kind, size }).is_none(),
            format!("duplicate crate archive path: {path}"),
        )?;
    }
    let manifest = manifest.ok_or_else(|| format!("missing crate manifest: {prefix}"))?;
    let package: toml::Value = toml::from_str(std::str::from_utf8(&manifest)?)?;
    let package = package.get("package").ok_or("missing package manifest")?;
    require(
        package.get("name").and_then(toml::Value::as_str) == Some(&name)
            && package.get("version").and_then(toml::Value::as_str) == Some(&version),
        "crate identity mismatch",
    )?;
    let declared = package.get("license").and_then(toml::Value::as_str);
    let declared_file = package
        .get("license-file")
        .map(|v| v.as_str().ok_or("invalid license-file type"))
        .transpose()?;
    let mut issues = BTreeSet::new();
    if declared != row["license"].as_str() {
        issues.insert("MANIFEST_LICENSE_DIFFERS_FROM_PACKAGED_METADATA");
    }
    if declared_file.is_some_and(|v| !v.is_empty())
        != row["license_file_declared"]
            .as_bool()
            .ok_or("invalid license file flag")?
    {
        issues.insert("MANIFEST_LICENSE_FILE_FLAG_DIFFERS");
    }
    let explicit = declared_file
        .filter(|v| !v.is_empty())
        .and_then(normalized)
        .filter(|path| files.contains_key(path));
    if declared_file.is_some_and(|v| !v.is_empty()) && explicit.is_none() {
        issues.insert("DECLARED_LICENSE_FILE_UNRESOLVED");
    }
    let named = |path: &str| {
        path.split('/').any(|part| NOTICE.is_match(part)) || explicit.as_deref() == Some(path)
    };
    let mut notices = BTreeMap::new();
    let mut nonregular = Vec::new();
    for (path, v) in &files {
        if !named(path) || v.kind.is_dir() {
            continue;
        }
        if !v.kind.is_file() || v.size > MAX_LEGAL {
            nonregular.push(json!({"path":path,"type":"NONREGULAR_OR_OVERSIZE","size":v.size}));
        }
    }
    let mut archive = tar::Archive::new(GzDecoder::new(raw));
    for member in archive.entries()? {
        let mut member = member?;
        let kind = member.header().entry_type();
        if !kind.is_file() || member.size() > MAX_LEGAL {
            continue;
        }
        let name = std::str::from_utf8(&member.path_bytes())?.to_owned();
        let path = safe(&name, &prefix)?;
        if !named(&path) {
            continue;
        }
        let size = member.size();
        let bytes = read_blob(&mut member, size, &path)?;
        let digest = store(directory, &bytes)?;
        let nonempty = bytes
            .iter()
            .any(|b| !matches!(b, b' ' | b'\t' | b'\r' | b'\n' | 11 | 12));
        notices.insert(
            path.clone(),
            json!({"path":path,"sha256":digest,"size":bytes.len(),"blob":format!("texts/{digest}"),
            "explicit_license_file":explicit.as_deref()==Some(&path),"nonempty":nonempty}),
        );
    }
    if !notices.values().any(|n| n["nonempty"] == true) {
        issues.insert("NO_NONEMPTY_NAMED_LEGAL_TEXT_FOUND");
    }
    if explicit
        .as_ref()
        .is_some_and(|name| notices.get(name).is_none_or(|n| n["nonempty"] != true))
    {
        issues.insert("DECLARED_LICENSE_FILE_NOT_CAPTURED");
    }
    if !nonregular.is_empty() {
        issues.insert("NONREGULAR_OR_OVERSIZE_CANDIDATE_REVIEW");
    }
    let digest = store(directory, &manifest)?;
    let resources: Vec<_> = files
        .iter()
        .filter(|(name, v)| {
            let path = Path::new(name);
            v.kind.is_file()
                && (path
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .is_some_and(|ext| {
                        matches!(
                            ext.to_ascii_lowercase().as_str(),
                            "ttf"
                                | "otf"
                                | "woff"
                                | "woff2"
                                | "a"
                                | "lib"
                                | "dll"
                                | "so"
                                | "dylib"
                                | "wasm"
                        )
                    })
                    || path.parent().is_some_and(|parent| {
                        parent.components().any(|part| {
                            matches!(
                                part.as_os_str().to_str(),
                                Some("assets" | "fonts" | "vendor" | "third_party" | "third-party")
                            )
                        })
                    }))
        })
        .map(|(name, _)| name)
        .collect();
    Ok(
        json!({"name":name,"version":version,"source":row["source"],"platforms":row["platforms"],"crate_sha256":expected,
        "package_license":row["license"],"archive_manifest_license":declared,"archive_manifest_license_file":declared_file,
        "manifest":{"path":"Cargo.toml","sha256":digest,"size":manifest.len(),"blob":format!("texts/{digest}")},
        "legal_text_candidates":notices.into_values().collect::<Vec<_>>(),"nonregular_or_oversize":nonregular,"resource_review_paths":resources,
        "evidence_flags":issues,"obligation_review":obligations(row["license"].as_str()),"license_selection":"NOT_SELECTED",
        "legal_clearance":"NOT_ESTABLISHED","source_headers_and_embedded_resources":"REVIEW_REQUIRED"}),
    )
}

pub fn verify_bundle(out: &Path, report: &Value) -> Result<usize> {
    let rows = report["rows"].as_array().ok_or("missing notice rows")?;
    let identities = rows
        .iter()
        .map(inventory::identity)
        .collect::<Result<BTreeSet<_>>>()?;
    require(
        rows.len() == 274 && identities.len() == 274,
        "coverage mismatch",
    )?;
    let mut expected = BTreeSet::new();
    for row in rows {
        require(
            row["legal_clearance"] == "NOT_ESTABLISHED"
                && row["license_selection"] == "NOT_SELECTED",
            "premature clearance",
        )?;
        for record in [&row["manifest"]].into_iter().chain(
            row["legal_text_candidates"]
                .as_array()
                .ok_or("invalid legal text list")?,
        ) {
            let digest = record["sha256"].as_str().ok_or("invalid content address")?;
            let blob = format!("texts/{digest}");
            require(
                digest.len() == 64
                    && digest
                        .bytes()
                        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
                    && record["blob"] == blob,
                "invalid content address",
            )?;
            let path = out.join(blob);
            require(
                record["size"] == path.metadata()?.len() && file_sha(&path)? == digest,
                "notice bundle rehash mismatch",
            )?;
            expected.insert(digest);
        }
    }
    let files = crate::loss_replay::directory_names(&out.join("texts"))?;
    require(
        expected.into_iter().eq(files.iter().map(String::as_str)),
        "unindexed text blob",
    )?;
    Ok(files.len())
}

pub type Features = BTreeMap<(String, String), BTreeSet<String>>;

pub fn parse_tree(raw: &str) -> Result<Features> {
    let sgr = Regex::new(r"\x1b\[[0-?]*[ -/]*m")?;
    let package = Regex::new(r"^(\S+) v(\S+)(?:\s.*)?$")?;
    let raw = sgr.replace_all(raw, "");
    require(
        !raw.contains('\x1b'),
        "unsupported ANSI escape in cargo tree",
    )?;
    let mut rows = Features::new();
    for line in raw.lines().filter(|line| !line.trim().is_empty()) {
        let (identity, features) = line
            .split_once('|')
            .ok_or_else(|| format!("unexpected cargo tree format: {line}"))?;
        let package = package
            .captures(identity)
            .ok_or_else(|| format!("unexpected cargo package: {identity}"))?;
        let clean = features.trim();
        let clean = if clean == "(*)" {
            ""
        } else {
            clean.strip_suffix(" (*)").unwrap_or(clean).trim()
        };
        let entry = rows
            .entry((package[1].to_owned(), package[2].to_owned()))
            .or_default();
        for token in clean.split(',').filter(|token| !token.is_empty()) {
            require(
                !token.contains(char::is_whitespace) && !token.contains("(*)"),
                "invalid cargo feature token",
            )?;
            entry.insert(token.to_owned());
        }
    }
    Ok(rows)
}

pub fn put(path: &Path, value: &Value) -> Result<()> {
    fs::write(path, json_bytes(value)?)?;
    Ok(())
}
