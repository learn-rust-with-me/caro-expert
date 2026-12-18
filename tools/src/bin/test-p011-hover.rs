use caro_tools::{
    Result,
    frame::{self, CANDIDATE, Grid},
    require, sha,
};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    path::Path,
};

fn main() -> Result<()> {
    let path = env::args_os()
        .nth(1)
        .ok_or("usage: test-p011-hover ARCHIVE")?;
    let mut zip = frame::zip(
        Path::new(&path),
        "47b281286e9c1d91a37da26bf5f97317ec34f1aa9ad084397a739330ed2b80ea",
    )?;
    let expected = BTreeMap::from([
        ("candidate-0-1408x1056-empty.png", 0),
        ("candidate-1-1408x1056-empty.png", 164),
        ("ablation/reference/candidate-0-1408x1056-empty.png", 164),
        ("ablation/reference/candidate-1-1408x1056-empty.png", 164),
        ("ablation/optimized/candidate-0-1408x1056-empty.png", 164),
        ("ablation/optimized/candidate-1-1408x1056-empty.png", 0),
    ]);
    let mut seen = BTreeSet::new();
    for (report, prefix) in [("report.json", ""), ("ablation/ablation.json", "ablation/")] {
        let report: Value = serde_json::from_slice(&frame::member(&mut zip, report)?)?;
        for lane in report["lanes"].as_array().ok_or("missing lanes")? {
            let dir = if prefix.is_empty() {
                String::new()
            } else {
                format!("{}/", lane["label"].as_str().ok_or("missing lane label")?)
            };
            for capture in lane["captures"].as_array().ok_or("missing captures")? {
                let name = format!(
                    "{prefix}{dir}{}",
                    capture["file"].as_str().ok_or("missing capture filename")?
                );
                let Some(&count) = expected.get(name.as_str()) else {
                    continue;
                };
                let data = frame::member(&mut zip, &name)?;
                require(sha(&data) == capture["sha256"], "capture digest mismatch")?;
                let image = frame::png(&data)?;
                let grid: Grid = serde_json::from_value(capture["grid"].clone())?;
                require(
                    image.grid(CANDIDATE).is_some() && image.cyan(grid)? == count,
                    format!("unexpected hover-edge pixels {name}"),
                )?;
                seen.insert(name.clone());
                println!("{name} {count} cyan-like pixels");
            }
        }
    }
    require(
        seen.iter().map(String::as_str).eq(expected.keys().copied()),
        "incomplete archived hover-edge coverage",
    )?;
    println!("6/6 archived hover-edge replay groups PASS; 4 residuals detected, 2 clean frames");
    Ok(())
}
