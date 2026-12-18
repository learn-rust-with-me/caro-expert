use caro_tools::{Flags, Result, capture, command, file_sha, json_bytes, p008, require, run};
use serde_json::{Value, json};
use std::{collections::BTreeSet, env, fs, path::Path, process::Stdio};

fn api(root: &Path, endpoint: &str) -> Result<Value> {
    Ok(serde_json::from_slice(&capture(
        command(root, "gh").args(["api", endpoint]),
    )?)?)
}

fn main() -> Result<()> {
    let mut flags = Flags::parse()?;
    let repo = flags.string("--repo")?;
    let head = flags.string("--head")?;
    let run_id = flags.string("--run")?;
    let attempt: u32 = flags.string("--attempt")?.parse()?;
    let out = flags.path("--out")?;
    flags.finish()?;
    let root = env::current_dir()?;
    require(
        p008::git(&root, &["rev-parse", "HEAD"])? == head,
        "review checkout mismatch",
    )?;
    let base = format!("repos/{repo}/actions");
    let workflow = api(&root, &format!("{base}/runs/{run_id}"))?;
    require(
        workflow["id"].to_string() == run_id
            && workflow["head_sha"] == head
            && workflow["run_attempt"] == attempt,
        "run identity",
    )?;
    let list = api(
        &root,
        &format!("{base}/runs/{run_id}/artifacts?per_page=100"),
    )?;
    let artifacts = list["artifacts"]
        .as_array()
        .ok_or("invalid artifact list")?;
    require(
        list["total_count"] == artifacts.len(),
        "artifact pagination",
    )?;
    if let Some(parent) = out.parent().filter(|path| !path.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    fs::create_dir(&out)?;
    let mut results = Vec::new();
    for target in p008::TARGETS {
        let name = format!("p008-{}-a{attempt}", target.name);
        let matches: Vec<_> = artifacts
            .iter()
            .filter(|artifact| artifact["name"] == name)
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
            "mixed artifact identity",
        )?;
        let id = artifact["id"].as_u64().ok_or("missing artifact ID")?;
        let raw = out.join(format!("{name}.original.zip"));
        run(command(&root, "gh")
            .args(["api", &format!("{base}/artifacts/{id}/zip")])
            .stdout(Stdio::from(fs::File::create_new(&raw)?)))?;
        let digest = file_sha(&raw)?;
        require(
            artifact["digest"] == format!("sha256:{digest}"),
            "original Actions ZIP digest mismatch",
        )?;
        let directory = out.join(&name);
        fs::create_dir(&directory)?;
        let inner = target.archive(&head)?;
        let sidecar = format!("{inner}.sha256");
        let expected = BTreeSet::from([inner.as_str(), sidecar.as_str()]);
        for (name, (data, _)) in p008::read_archive(&raw, &expected, true)? {
            fs::write(directory.join(name), data)?;
        }
        let mut result = p008::verify(&root, &directory, target, &head, &run_id, attempt)?;
        result["original_actions_zip"] =
            json!({"id": id, "name": name, "sha256": digest, "size": raw.metadata()?.len()});
        println!("{result}");
        results.push(result);
        fs::write(out.join("summary.json"), json_bytes(&results)?)?;
    }
    Ok(())
}
