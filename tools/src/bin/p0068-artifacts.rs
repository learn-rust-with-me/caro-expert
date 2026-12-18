use caro_tools::{
    Flags, Result, archive::open_zip, capture, command, file_sha, json_bytes, require, run,
};
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    env, fs, io,
    path::{Component, Path},
    process::Stdio,
};

fn extract(path: &Path, destination: &Path) -> Result<BTreeSet<String>> {
    let mut zip = open_zip(path)?;
    let mut names = BTreeSet::new();
    for index in 0..zip.len() {
        let mut file = zip.by_index(index)?;
        let name = std::str::from_utf8(file.name_raw())?.to_owned();
        let relative = Path::new(&name);
        require(
            !name.is_empty()
                && !name.contains(['\\', ':'])
                && !relative.is_absolute()
                && relative
                    .components()
                    .all(|part| matches!(part, Component::Normal(_) | Component::CurDir))
                && !file.is_symlink()
                && names.insert(name.clone()),
            "ZIP member",
        )?;
        let output = destination.join(relative);
        if file.is_dir() {
            fs::create_dir_all(output)?;
            require(file.size() == 0, "unexpected ZIP directory payload")?;
            io::copy(&mut file, &mut io::sink())?;
        } else {
            fs::create_dir_all(output.parent().ok_or("ZIP member has no parent")?)?;
            let count = io::copy(&mut file, &mut fs::File::create_new(output)?)?;
            require(count == file.size(), "ZIP member size mismatch")?;
        }
    }
    Ok(names)
}

fn main() -> Result<()> {
    let mut flags = Flags::parse()?;
    let output = flags.path("--out")?;
    let destination = flags.path("--root")?;
    let repo = flags.string("--repo")?;
    let head = flags.string("--head")?;
    let run_id = flags.string("--run")?;
    let attempt: u32 = flags.string("--attempt")?.parse()?;
    flags.finish()?;
    let root = env::current_dir()?;
    let base = format!("repos/{repo}/actions");
    let data: Value = serde_json::from_slice(&capture(command(&root, "gh").args([
        "api",
        &format!("{base}/runs/{run_id}/artifacts?per_page=100"),
    ]))?)?;
    let artifacts = data["artifacts"]
        .as_array()
        .ok_or("invalid artifact list")?;
    require(
        data["total_count"] == artifacts.len(),
        "artifact pagination",
    )?;
    if let Some(parent) = destination.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    fs::create_dir(&destination)?;
    let mut audit = Vec::new();
    for shard in 0..8 {
        let name = format!("p0068-{shard}-a{attempt}");
        let matches: Vec<_> = artifacts
            .iter()
            .filter(|value| value["name"] == name)
            .collect();
        require(
            matches.len() == 1,
            format!("missing/duplicate artifact {name}"),
        )?;
        let artifact = matches[0];
        require(
            artifact["expired"] == false
                && artifact["workflow_run"]["id"].to_string() == run_id
                && artifact["workflow_run"]["head_sha"] == head,
            "mixed run/head",
        )?;
        let id = artifact["id"].as_u64().ok_or("invalid artifact ID")?;
        let temp = tempfile::tempdir()?;
        let raw = temp.path().join("raw.zip");
        run(command(&root, "gh")
            .args(["api", &format!("{base}/artifacts/{id}/zip")])
            .stdout(Stdio::from(fs::File::create_new(&raw)?)))?;
        let digest = file_sha(&raw)?;
        require(
            artifact["digest"] == format!("sha256:{digest}"),
            "ZIP digest mismatch",
        )?;
        let directory = destination.join(&name);
        fs::create_dir(&directory)?;
        let files = extract(&raw, &directory)?;
        audit.push(json!({"name": name, "id": id, "sha256": digest, "size": raw.metadata()?.len(), "files": files}));
        fs::write(&output, json_bytes(&audit)?)?;
    }
    Ok(())
}
