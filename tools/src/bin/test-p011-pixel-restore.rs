use caro_tools::{
    Result,
    frame::{self, CANDIDATE, Grid},
    require, sha,
};
use serde_json::Value;
use std::{env, path::Path};

fn main() -> Result<()> {
    let path = env::args_os()
        .nth(1)
        .ok_or("usage: test-p011-pixel-restore ARCHIVE")?;
    let mut zip = frame::zip(
        Path::new(&path),
        "48be007076971ff3704968766e91e738feef1303b8de8ed08179aa1c083bafd8",
    )?;
    let report: Value = serde_json::from_slice(&frame::member(&mut zip, "report.json")?)?;
    require(
        report["head"] == "745528f43631ed757ab0f05e3cd5020300616a5d"
            && report["run"] == "49591972322"
            && report["attempt"] == "1"
            && report["status"] == "INCOMPLETE",
        "run mismatch",
    )?;
    let lane: Value =
        serde_json::from_slice(&frame::member(&mut zip, "candidate-0-partial.json")?)?;
    let capture = &lane["captures"][0];
    let name = "candidate-0-1200x840-empty.png";
    require(capture["file"] == name, "unexpected capture file")?;
    let before = frame::member(&mut zip, name)?;
    let after = frame::member(&mut zip, "candidate-0-failure.png")?;
    require(
        sha(&before) == capture["sha256"]
            && sha(&after) == "12bdf499150eef2614fe1897c507a4bee114c1f077683c99c38581ad2bae29fb",
        "frame digest",
    )?;
    let before = frame::png(&before)?;
    let after = frame::png(&after)?;
    let grid: Grid = serde_json::from_value(capture["grid"].clone())?;
    require(
        before.grid(CANDIDATE) == Some(grid) && after.grid(CANDIDATE) == Some(grid),
        "grid mismatch",
    )?;
    require(
        before.cyan(grid)? == 0 && after.cyan(grid)? == 0,
        "unexpected cyan residual",
    )?;
    let (xs, ys) = before.roi(grid)?;
    after.roi(grid)?;
    let mut bounds = [usize::MAX, usize::MAX, 0, 0];
    let (mut count, mut max) = (0, 0);
    for y in ys {
        for x in xs.clone() {
            let delta = before
                .at(x, y)
                .into_iter()
                .zip(after.at(x, y))
                .map(|(u, v)| u.abs_diff(v))
                .max()
                .unwrap();
            if delta != 0 {
                count += 1;
                max = max.max(delta);
                bounds = [
                    bounds[0].min(x),
                    bounds[1].min(y),
                    bounds[2].max(x),
                    bounds[3].max(y),
                ];
            }
        }
    }
    require(
        count == 78 && max == 2 && bounds == [461, 415, 462, 453],
        "adjacent-hover replay mismatch",
    )?;
    println!(
        "1/1 pinned full-board pixel replay PASS: equality rejects {count} changed pixels; max delta {max}; bbox {bounds:?}"
    );
    Ok(())
}
