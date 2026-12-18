use caro_tools::{
    Flags, Result, command, json_bytes, metadata, p008, package, require, run, sha, sidecar, text,
};
use flate2::{Compression, GzBuilder};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    io::Write,
    path::Path,
};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

fn archive(path: &Path, contents: &BTreeMap<&str, Vec<u8>>, target: p008::Target) -> Result<()> {
    let file = fs::File::create_new(path)?;
    if target.extension == ".zip" {
        let mut zip = ZipWriter::new(file);
        for (name, bytes) in contents {
            let options = SimpleFileOptions::default()
                .compression_method(CompressionMethod::Deflated)
                .compression_level(Some(6))
                .unix_permissions(target.member_mode(name));
            zip.start_file(*name, options)?;
            zip.write_all(bytes)?;
        }
        zip.finish()?;
    } else {
        let gzip = GzBuilder::new()
            .mtime(0)
            .write(file, Compression::default());
        let mut tar = tar::Builder::new(gzip);
        for (name, bytes) in contents {
            let mut header = tar::Header::new_ustar();
            header.set_mode(target.member_mode(name));
            header.set_size(bytes.len() as u64);
            header.set_uid(0);
            header.set_gid(0);
            header.set_mtime(0);
            tar.append_data(&mut header, name, bytes.as_slice())?;
        }
        tar.into_inner()?.finish()?;
    }
    Ok(())
}

fn main() -> Result<()> {
    let mut flags = Flags::parse()?;
    let target = p008::Target::named(&flags.string("--platform")?)?;
    let head = flags.string("--head")?;
    let run_id = flags.string("--run")?;
    let attempt: u32 = flags.string("--attempt")?.parse()?;
    let out = flags.path("--out")?;
    flags.finish()?;
    let name = target.archive(&head)?;
    require(
        attempt > 0 && !run_id.is_empty() && run_id.bytes().all(|byte| byte.is_ascii_digit()),
        "invalid CI identity",
    )?;
    require(
        (cfg!(windows) && target.name == "windows-x64")
            || (cfg!(target_os = "linux") && target.name == "linux-x64"),
        "native host required",
    )?;

    let root = env::current_dir()?;
    let rustc = text(command(&root, "rustc").arg("-Vv"))?;
    require(
        rustc
            .lines()
            .any(|line| line.strip_prefix("host: ") == Some(target.triple)),
        "unexpected native toolchain host",
    )?;
    require(
        p008::git(&root, &["rev-parse", "HEAD"])? == head,
        "HEAD mismatch",
    )?;
    run(command(&root, "git").args(["diff", "--exit-code", "HEAD", "--"]))?;
    let pins = p008::pins(&root, &head)?;
    require(
        pins == p008::pins(&root, p008::APP)?,
        "accepted application source or dependencies changed",
    )?;
    let source = p008::checkout_digests(&root, &head, pins.keys())?;
    let quickstart = p008::git_blob(&root, &head, p008::QUICKSTART)?;
    require(
        fs::read(root.join(p008::QUICKSTART))? == quickstart,
        "quickstart checkout bytes mismatch",
    )?;
    let manifest: toml::Value = toml::from_str(&fs::read_to_string(root.join("Cargo.toml"))?)?;
    require(
        manifest["package"]["name"].as_str() == Some("caro-iced"),
        "unexpected package",
    )?;
    require(
        manifest["package"]["version"].as_str() == Some("0.2.0"),
        "unexpected version (update protocol explicitly)",
    )?;

    let build_dir = root.join("target/p008");
    run(command(&root, "cargo")
        .args([
            "build",
            "--locked",
            "--release",
            "--target",
            target.triple,
            "--target-dir",
        ])
        .arg(&build_dir)
        .args(["--bin", "caro-iced"]))?;
    let binary = build_dir
        .join(target.triple)
        .join("release")
        .join(target.exe);
    let info = binary.symlink_metadata()?;
    require(
        info.is_file() && (1..=p008::MAX_FILE).contains(&info.len()),
        "missing/oversize release binary",
    )?;
    let blob = fs::read(&binary)?;
    let meta = metadata(&root, &["--filter-platform", target.triple])?;
    require(
        package(&meta)?["version"] == "0.2.0",
        "unexpected resolved version",
    )?;
    let nodes = meta["resolve"]["nodes"]
        .as_array()
        .ok_or("missing resolved nodes")?;
    let resolved: BTreeSet<_> = nodes
        .iter()
        .filter_map(|node| node["id"].as_str())
        .collect();
    let mut packages: Vec<_> = meta["packages"]
        .as_array()
        .ok_or("missing packages")?
        .iter()
        .filter(|package| {
            package["id"]
                .as_str()
                .is_some_and(|id| resolved.contains(id))
        })
        .collect();
    let sort_key = |pkg: &&Value| {
        [
            pkg["name"].as_str().unwrap_or(""),
            pkg["version"].as_str().unwrap_or(""),
            pkg["source"].as_str().unwrap_or(""),
        ]
        .map(str::to_owned)
    };
    packages.sort_by_key(sort_key);
    let packages: Vec<_> = packages.into_iter().map(|dep| json!({
        "name": dep["name"], "version": dep["version"], "source": dep["source"], "license": dep["license"],
        "license_file_declared": dep["license_file"].as_str().is_some_and(|path| !path.is_empty())
    })).collect();
    require(
        p008::checkout_digests(&root, &head, pins.keys())? == source,
        "source changed during build/metadata",
    )?;
    let inventory = json!({
        "schema": 1, "target": target.triple, "status": "METADATA_ONLY_NOT_LICENSE_CLEARANCE",
        "root_license_present": root.join("LICENSE").is_file() || root.join("LICENSE.md").is_file(), "packages": packages
    });
    let runtime = if target.name == "linux-x64" {
        let ldd = text(command(&root, "ldd").arg(&binary))?;
        require(
            !ldd.contains("not found"),
            "unresolved native loader dependency",
        )?;
        let versions = text(command(&root, "readelf").arg("--version-info").arg(&binary))?;
        format!(
            "Native Linux builder only; clean-machine GUI runtime NOT_RUN.\nldd:\n{ldd}\n\nreadelf version info:\n{versions}\n"
        )
    } else {
        "Native Windows MSVC build. PE architecture/subsystem independently checked.\nWindows dynamic runtime dependency closure and clean-machine GUI runtime NOT_RUN.\n".to_owned()
    };
    let host = if cfg!(windows) {
        text(command(&root, "cmd").args(["/C", "ver"]))?
    } else {
        text(command(&root, "uname").arg("-srm"))?
    };
    let binary_hash = sha(&blob);
    let binary_size = blob.len();
    let build = json!({
        "schema": 1, "distribution": "INTERNAL_CANDIDATE_ONLY", "package": "caro-iced",
        "version": "0.2.0", "platform": target.name, "target": target.triple, "head": head,
        "accepted_app_head": p008::APP, "source_pins": pins, "run": run_id, "attempt": attempt,
        "rustc": rustc, "cargo": text(command(&root, "cargo").arg("-V"))?, "host": host,
        "lock_sha256": source["Cargo.lock"], "source_sha256": source, "checkout_bytes_verified": true,
        "binary": {"name": target.exe, "size": binary_size, "sha256": binary_hash},
        "engine": {"budget_ms": 1700, "max_depth": 12, "default_workers": 1},
        "runtime_uat": "NOT_RUN", "license_clearance": "NOT_ESTABLISHED"
    });
    let mut contents = BTreeMap::from([
        (target.exe, blob),
        ("QUICKSTART.md", quickstart),
        ("BUILD.json", json_bytes(&build)?),
        ("DEPENDENCIES.json", json_bytes(&inventory)?),
        ("RUNTIME.txt", runtime.into_bytes()),
    ]);
    let entries: Vec<_> = contents.iter().map(|(name, data)| json!({
        "name": name, "size": data.len(), "sha256": sha(data), "mode": format!("{:04o}", target.member_mode(name))
    })).collect();
    contents.insert(
        "MANIFEST.json",
        json_bytes(&json!({"schema": 1, "files": entries}))?,
    );
    require(
        contents
            .values()
            .all(|data| (1..=p008::MAX_FILE).contains(&(data.len() as u64))),
        "invalid package member size",
    )?;
    if let Some(parent) = out.parent().filter(|path| !path.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    fs::create_dir(&out)?;
    let path = out.join(&name);
    archive(&path, &contents, target)?;
    println!(
        "{}",
        json!({"archive": name, "sha256": sidecar(&path)?, "size": path.metadata()?.len(),
        "binary_sha256": binary_hash, "binary_size": binary_size})
    );
    Ok(())
}
