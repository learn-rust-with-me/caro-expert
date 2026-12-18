use caro_tools::{
    Flags, Result, command, inventory, json_bytes,
    notice_audit::{self, Features},
    p008, p009, require, security_audit, text,
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    path::Path,
};

const SCOPES: [(&str, &str); 3] = [
    ("normal", "normal"),
    ("normal_build", "normal,build"),
    ("normal_build_dev", "normal,build,dev"),
];

fn strings(value: &Value) -> Result<Vec<&str>> {
    value
        .as_array()
        .ok_or("missing text list")?
        .iter()
        .map(|v| v.as_str().ok_or_else(|| "invalid text list".into()))
        .collect()
}

fn collect(root: &Path, out: &Path, windows: &Path, linux: &Path, cache: &Path) -> Result<()> {
    let lock = security_audit::frozen_lock(root)?;
    let index: BTreeMap<_, _> = lock
        .iter()
        .map(|p| Ok((inventory::identity(p)?, p)))
        .collect::<Result<_>>()?;
    let all = inventory::collect(windows, linux, &index.keys().cloned().collect())?;
    let mut rows = Vec::new();
    let store = out.join("texts");
    fs::create_dir(&store)?;
    let dirs = fs::read_dir(cache)?
        .map(|entry| entry.map(|e| e.path()))
        .collect::<std::io::Result<Vec<_>>>()?;
    for row in all["rows"].as_array().ok_or("missing inventory rows")? {
        if row["source"].is_null() {
            require(row["name"] == "caro-iced", "unexpected local package")?;
            continue;
        }
        let id = inventory::identity(row)?;
        let locked = index.get(&id).ok_or("missing dependency lock entry")?;
        require(
            locked["source"] == security_audit::REGISTRY,
            "unexpected registry",
        )?;
        let filename = format!("{}-{}.crate", id.0, id.1);
        let candidates: Vec<_> = dirs
            .iter()
            .map(|d| d.join(&filename))
            .filter(|path| path.is_file())
            .collect();
        require(
            candidates.len() == 1,
            format!("missing/ambiguous crate: {}", id.0),
        )?;
        rows.push(notice_audit::scan_archive(
            &fs::read(&candidates[0])?,
            row,
            locked["checksum"].as_str().ok_or("missing checksum")?,
            &store,
        )?);
    }
    let mut report = json!({"schema":1,"audit_head":p008::git(root,&["rev-parse","HEAD"])?,"app_head":p009::APP_HEAD,
        "package_head":p009::HEAD,"package_run":p009::RUN,"attempt":1,"lock_sha256":p009::LOCK,"distribution":"BLOCKED",
        "root_license":"NOT_DECLARED","scope":"locked registry archives, named legal text candidates and normalized manifests; not a legal clearance or complete resource/header inventory",
        "rows":rows});
    report["unique_text_and_manifest_blobs"] = json!(notice_audit::verify_bundle(out, &report)?);
    let mut flags = BTreeMap::<&str, usize>::new();
    let mut candidates = 0;
    let mut nonempty = 0;
    let mut resources = 0;
    let csv_fields = [
        "name",
        "version",
        "source",
        "platforms",
        "crate_sha256",
        "package_license",
        "archive_license",
        "declared_license_file",
        "legal_text_count",
        "evidence_flags",
        "obligation_review",
        "license_selection",
        "legal_clearance",
    ];
    let mut csv = csv::WriterBuilder::new()
        .terminator(csv::Terminator::CRLF)
        .from_path(out.join("license-obligation-matrix.csv"))?;
    csv.write_record(csv_fields)?;
    for row in &rows {
        let legal = row["legal_text_candidates"].as_array().unwrap();
        candidates += legal.len();
        nonempty += usize::from(legal.iter().any(|n| n["nonempty"] == true));
        resources += usize::from(!row["resource_review_paths"].as_array().unwrap().is_empty());
        let terms = strings(&row["evidence_flags"])?;
        for term in &terms {
            *flags.entry(term).or_default() += 1;
        }
        let field = |name: &str| row[name].as_str().unwrap_or("").to_owned();
        csv.write_record([
            field("name"),
            field("version"),
            field("source"),
            strings(&row["platforms"])?.join(";"),
            field("crate_sha256"),
            field("package_license"),
            field("archive_manifest_license"),
            field("archive_manifest_license_file"),
            legal.len().to_string(),
            terms.join(";"),
            strings(&row["obligation_review"])?.join(";"),
            field("license_selection"),
            field("legal_clearance"),
        ])?;
    }
    csv.flush()?;
    report["coverage"] = json!({"identities":rows.len(),"with_nonempty_named_legal_text":nonempty,"legal_text_file_memberships":candidates,
        "review_flags":flags,"resource_review_identities":resources});
    notice_audit::put(&out.join("notice-index.json"), &report)?;
    fs::write(
        out.join("README.txt"),
        concat!(
            "INTERNAL REVIEW ONLY; DISTRIBUTION BLOCKED.\n",
            "notice-index.json maps original archive paths to byte-identical SHA-256-addressed files in texts/.\n",
            "The CSV is a review queue, not a grant of rights. No OR branch is selected.\n",
            "Named text capture does not prove completeness; source headers, bundled assets, actual scope and missing notices require review.\n",
            "Project root license is not declared. No public release or application binary in this bundle.\n"
        ),
    )?;
    println!("{}", report["coverage"]);
    println!(
        "Notice candidate bundle rehashed: {} unique blobs; distribution BLOCKED",
        report["unique_text_and_manifest_blobs"]
    );
    Ok(())
}

fn cargo(root: &Path, out: &Path, name: &str, args: &[&str]) -> Result<String> {
    let result = command(root, "cargo")
        .args(["--color", "never"])
        .args(args)
        .output()?;
    let stderr = String::from_utf8(result.stderr)?;
    require(
        result.status.success(),
        format!("cargo command failed: {}\n{stderr}", args.join(" ")),
    )?;
    let raw = String::from_utf8(result.stdout)?;
    fs::write(out.join(format!("{name}.stderr.txt")), stderr)?;
    fs::write(
        out.join(if name == "cargo-metadata" {
            format!("{name}.json")
        } else {
            format!("{name}.txt")
        }),
        &raw,
    )?;
    Ok(raw)
}

fn features(root: &Path, out: &Path, platform: &str, original: &Path) -> Result<()> {
    let lock = security_audit::frozen_lock(root)?;
    let package = p009::verified_package(original)?;
    require(
        package.platform == platform,
        "wrong original for feature analysis",
    )?;
    let target = p008::Target::named(platform)?.triple;
    let build = p008::strict_json(&package.data["BUILD.json"])?;
    let rustc = text(command(root, "rustc").arg("-Vv"))?;
    let cv = text(command(root, "cargo").arg("-V"))?;
    require(
        build["rustc"].as_str().map(str::trim) == Some(&rustc)
            && build["cargo"].as_str().map(str::trim) == Some(&cv),
        "native toolchain differs from P008 builder",
    )?;
    cargo(
        root,
        out,
        "cargo-metadata",
        &[
            "metadata",
            "--locked",
            "--offline",
            "--format-version",
            "1",
            "--filter-platform",
            target,
        ],
    )?;
    let ids = lock
        .iter()
        .map(|row| {
            let (n, v, _) = inventory::identity(row)?;
            Ok((n, v))
        })
        .collect::<Result<BTreeSet<_>>>()?;
    let mut tables = BTreeMap::<&str, Features>::new();
    for (scope, edges) in SCOPES {
        let raw = cargo(
            root,
            out,
            &format!("{scope}-tree"),
            &[
                "tree",
                "--locked",
                "--offline",
                "--target",
                target,
                "--edges",
                edges,
                "--prefix",
                "none",
                "--format",
                "{p}|{f}",
                "--charset",
                "ascii",
            ],
        )?;
        let table = notice_audit::parse_tree(&raw)?;
        require(
            table.contains_key(&("caro-iced".to_owned(), "0.2.0".to_owned()))
                && table.keys().all(|k| ids.contains(k)),
            "tree identity mismatch",
        )?;
        tables.insert(scope, table);
    }
    let mut findings = BTreeMap::new();
    for (name, version) in [("lru", "0.16.4"), ("ttf-parser", "0.25.1")] {
        let mut entry = json!({"name":name,"version":version,"historical_binary_reachability":"NOT_ESTABLISHED","compiled_or_called":"NOT_ESTABLISHED"});
        for (scope, edges) in SCOPES {
            let features = tables[scope].get(&(name.to_owned(), version.to_owned()));
            entry[scope] = json!({"in_resolved_tree":features.is_some(),"features":features.cloned().unwrap_or_default()});
            if features.is_some() {
                cargo(
                    root,
                    out,
                    &format!("{name}-{scope}-inverse"),
                    &[
                        "tree",
                        "--locked",
                        "--offline",
                        "--target",
                        target,
                        "--edges",
                        edges,
                        "--invert",
                        &format!("{name}@{version}"),
                        "--format",
                        "{p}|{f}",
                        "--charset",
                        "ascii",
                    ],
                )?;
            }
        }
        findings.insert(name, entry);
    }
    let graph_sizes: BTreeMap<_, _> = tables.iter().map(|(k, v)| (*k, v.len())).collect();
    let result = json!({"schema":1,"audit_head":p008::git(root,&["rev-parse","HEAD"])?,"platform":platform,
        "target":target,"original_sha256":package.pin["outer_sha"],"binary_sha256":package.pin["binary_sha"],
        "rustc":rustc,"cargo":cv,"lock_sha256":p009::LOCK,"graph_sizes":graph_sizes,"findings":findings,
        "scope":"native target Cargo resolution, default root features, normal/build/dev compared; not compiler/linker or runtime attestation",
        "advisory_disposition":"REVIEW_REQUIRED","distribution":"BLOCKED"});
    notice_audit::put(&out.join("feature-reachability.json"), &result)?;
    println!("{}", serde_json::to_string_pretty(&result)?);
    Ok(())
}

fn workflows(root: &Path, out: &Path) -> Result<()> {
    let current = security_audit::scan_workflows(root)?;
    let plan: Value = serde_json::from_slice(&fs::read(
        root.join("docs/evidence/p0103-action-pins.json"),
    )?)?;
    let changes = plan["changes"]
        .as_array()
        .ok_or("missing action pin inventory")?;
    let mut old = BTreeMap::<String, String>::new();
    let mut unique = BTreeSet::new();
    for row in changes {
        let path = row["path"].as_str().ok_or("invalid action path")?;
        let line = row["line"].as_u64().ok_or("invalid action line")? as usize;
        require(
            line > 0 && unique.insert((path, line)),
            "action pin inventory mismatch",
        )?;
        if !old.contains_key(path) {
            old.insert(
                path.to_owned(),
                String::from_utf8(p008::git_blob(
                    root,
                    "bd497f23422071318ff7dc113ab72381339194e8",
                    path,
                )?)?,
            );
        }
        let expected = row["pinned"].as_str().ok_or("invalid pinned action")?;
        let literal = old[path]
            .lines()
            .nth(line - 1)
            .and_then(|line| line.split_once("uses:"))
            .map(|(_, value)| value.trim());
        require(
            literal == Some(expected),
            "historical action pin replacement mismatch",
        )?;
    }
    require(unique.len() == 58, "action pin inventory mismatch")?;
    let mut count = 0;
    for workflow in &current {
        for action in workflow["uses"].as_array().unwrap() {
            require(
                action["immutable_git_ref"] == true,
                "mutable action refs remain",
            )?;
            count += 1;
        }
    }
    fs::write(
        out.join("workflow-audit.json"),
        json_bytes(
            &json!({"workflows":current,"references":count,"mutable_refs":0,
        "replaced_refs":58,"historical_workflow_execution":"NOT_RUN","scope":"static literal action ref audit; no upstream security attestation or hermetic runner claim"}),
        )?,
    )?;
    println!(
        "58 historical mutable references replaced; zero mutable literal refs in current tree"
    );
    Ok(())
}

fn main() -> Result<()> {
    let mut args = env::args_os().skip(1);
    let mode = args.next().ok_or("missing notice audit mode")?;
    let mut args = Flags::from_args(args)?;
    let out = args.path("--out")?;
    let root = env::current_dir()?;
    fs::create_dir_all(&out)?;
    let result = match mode.to_str() {
        Some("collect") => collect(
            &root,
            &out,
            &args.path("--windows")?,
            &args.path("--linux")?,
            &args.path("--cache")?,
        ),
        Some("features") => features(
            &root,
            &out,
            &args.string("--platform")?,
            &args.path("--original")?,
        ),
        Some("workflows") => workflows(&root, &out),
        Some("verify") => {
            let report = serde_json::from_slice(&fs::read(out.join("notice-index.json"))?)?;
            println!(
                "Independent bundle read: {} unique blobs",
                notice_audit::verify_bundle(&out, &report)?
            );
            Ok(())
        }
        _ => Err("unknown notice audit mode".into()),
    };
    result?;
    args.finish()
}
