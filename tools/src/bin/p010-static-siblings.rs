use caro_tools::{
    Result, archive::verified_members, capture, command, notice_audit::parse_tree, p009, require,
    run, sha,
};
use serde_json::Value;
use std::{collections::BTreeSet, env, fs, path::Path, process::Stdio, thread, time::Duration};

fn get(root: &Path, base: &str, endpoint: &str) -> Result<Value> {
    Ok(serde_json::from_slice(&capture(
        command(root, "gh").args(["api", &format!("{base}/{endpoint}")]),
    )?)?)
}

fn inspect(root: &Path, base: &str, head: &str, fixed: Option<u64>) -> Result<()> {
    let query = format!("workflows/p010-notices.yml/runs?event=push&head_sha={head}");
    let mut workflow = None;
    for _ in 0..48 {
        let data = get(root, base, &query)?;
        let runs = data["workflow_runs"]
            .as_array()
            .ok_or("missing workflow runs")?;
        require(runs.len() <= 1, "ambiguous sibling")?;
        if let Some(r) = runs.first().filter(|r| r["status"] == "completed") {
            workflow = Some(r.clone());
            break;
        }
        thread::sleep(Duration::from_secs(8));
    }
    let workflow = workflow.ok_or("missing or incomplete sibling")?;
    let run_id = workflow["id"].as_u64().ok_or("invalid run ID")?;
    require(
        workflow["run_attempt"] == 1
            && workflow["head_sha"] == head
            && workflow["conclusion"] == "success"
            && fixed.is_none_or(|v| v == run_id),
        "run",
    )?;
    let listing = get(root, base, &format!("runs/{run_id}/artifacts"))?;
    let artifacts = listing["artifacts"].as_array().ok_or("missing artifacts")?;
    let expected = BTreeSet::from([
        "p0103-notice-evidence",
        "p0103-features-windows-x64",
        "p0103-features-linux-x64",
    ]);
    require(
        listing["total_count"] == 3
            && artifacts
                .iter()
                .filter_map(|a| a["name"].as_str())
                .collect::<BTreeSet<_>>()
                == expected,
        "scope",
    )?;
    for artifact in artifacts {
        let id = artifact["id"].as_u64().ok_or("invalid artifact ID")?;
        let name = artifact["name"].as_str().unwrap();
        let temp = tempfile::tempdir()?;
        let path = temp.path().join("raw.zip");
        run(command(root, "gh")
            .args(["api", &format!("{base}/artifacts/{id}/zip")])
            .stdout(Stdio::from(fs::File::create_new(&path)?)))?;
        require(
            artifact["expired"] == false && artifact["size_in_bytes"] == path.metadata()?.len(),
            "zip size",
        )?;
        let digest = artifact["digest"]
            .as_str()
            .ok_or("missing artifact digest")?;
        let files = verified_members(&path, digest.strip_prefix("sha256:").unwrap_or(digest))?;
        let data = |name: &str| -> Result<&[u8]> {
            Ok(&files
                .get(name)
                .ok_or_else(|| format!("missing archive member {name}"))?
                .0)
        };
        let report: Value;
        if files.contains_key("notice-index.json") {
            report = serde_json::from_slice(data("notice-index.json")?)?;
            let rows = report["rows"].as_array().ok_or("missing notice list")?;
            require(
                rows.len() == 274 && name == "p0103-notice-evidence",
                "notice",
            )?;
            let mut count = 0;
            for row in rows {
                for blob in [&row["manifest"]].into_iter().chain(
                    row["legal_text_candidates"]
                        .as_array()
                        .ok_or("missing legal texts")?,
                ) {
                    require(
                        sha(data(blob["blob"].as_str().ok_or("invalid notice path")?)?)
                            == blob["sha256"],
                        "notice content",
                    )?;
                    count += 1;
                }
            }
            let audit: Value = serde_json::from_slice(data("workflow-audit.json")?)?;
            require(count == 274 + 472 && audit["mutable_refs"] == 0, "archive")?;
        } else {
            report = serde_json::from_slice(data("feature-reachability.json")?)?;
            let platform = report["platform"]
                .as_str()
                .ok_or("missing graph platform")?;
            require(
                name == format!("p0103-features-{platform}"),
                "graph platform",
            )?;
            for scope in ["normal", "normal_build", "normal_build_dev"] {
                let tree = parse_tree(std::str::from_utf8(data(&format!("{scope}-tree.txt"))?)?)?;
                require(
                    report["graph_sizes"][scope] == tree.len()
                        && !tree.contains_key(&("lru".into(), "0.16.4".into()))
                        && tree.contains_key(&("ttf-parser".into(), "0.25.1".into())),
                    "graph",
                )?;
            }
        }
        require(
            report["audit_head"] == head
                && report["distribution"] == "BLOCKED"
                && report["lock_sha256"] == p009::LOCK,
            "head",
        )?;
        println!(
            "sibling {run_id} {head} {id} {name} {digest} {} CRC PASS",
            files.len()
        );
    }
    Ok(())
}

fn main() -> Result<()> {
    let root = env::current_dir()?;
    let repo = env::var("GITHUB_REPOSITORY")?;
    let head = env::var("GITHUB_SHA")?;
    let base = format!("repos/{repo}/actions");
    inspect(
        &root,
        &base,
        "bd497f23422071318ff7dc113ab72381339194e8",
        Some(49710217251),
    )?;
    inspect(
        &root,
        &base,
        "ec9c87345eff768ff6db78df4e96f69779058ebc",
        Some(49715216379),
    )?;
    if env::var("CHECK_CURRENT").as_deref() == Ok("true") {
        inspect(&root, &base, &head, None)?;
    }
    Ok(())
}
