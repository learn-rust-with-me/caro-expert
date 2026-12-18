use caro_tools::{
    Flags, Result, file_sha,
    frame::{self, Grid},
    json_bytes, require,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

const BASELINE_SHA: &str = "9076c35a6dd1a23b60e25b131297bc6489b22aaa217f8004dd1f5b3a97b1222a";

#[derive(Deserialize)]
struct Evidence {
    head: String,
    run: String,
    attempt: String,
    status: String,
    physical_uat: String,
    frame_intervals: String,
    lanes: Vec<Lane>,
    summary: BTreeMap<String, Value>,
    performance_proxy: String,
}
#[derive(Deserialize)]
struct Lane {
    variant: String,
    lane: usize,
    binary_sha256: String,
    actual_physical_uat: String,
    hover_transitions: usize,
    warmup_excluded: usize,
    empty_grid_checks: usize,
    strict_empty_trace_checks: usize,
    full_hover_restore: bool,
    hover_restore_evidence: Option<Restore>,
    raw: Vec<Turn>,
    captures: Vec<Capture>,
}
#[derive(Deserialize)]
struct Restore {
    changed_pixels: usize,
    max_channel_delta: usize,
    before: String,
    after: String,
    before_sha256: String,
    after_sha256: String,
}
#[derive(Deserialize)]
struct Turn {
    row: usize,
    col: usize,
    click_to_x11_visible_ms: f64,
}
#[derive(Deserialize)]
struct Capture {
    file: String,
    sha256: String,
    size: (usize, usize),
    grid: Grid,
    counts: Option<Value>,
}

fn image(root: &Path, name: &str, digest: &str) -> Result<Vec<u8>> {
    require(
        Path::new(name).file_name().and_then(|v| v.to_str()) == Some(name)
            && !name.contains('\\')
            && name.ends_with(".png"),
        "unsafe image path",
    )?;
    let path = root.join(name);
    require(file_sha(&path)? == digest, "image digest mismatch")?;
    Ok(fs::read(path)?)
}

fn restore(root: &Path, lane: &Lane, candidate: bool) -> Result<()> {
    if !candidate {
        return require(
            lane.hover_restore_evidence.is_none(),
            "unexpected reference restoration evidence",
        );
    }
    let r = lane
        .hover_restore_evidence
        .as_ref()
        .ok_or("missing exact restoration evidence")?;
    require(
        r.changed_pixels == 0 && r.max_channel_delta == 0,
        "missing exact restoration evidence",
    )?;
    let before = frame::png(&image(root, &r.before, &r.before_sha256)?)?;
    let after = frame::png(&image(root, &r.after, &r.after_sha256)?)?;
    require(before == after, "restoration pixel mismatch")
}

fn verify(root: &Path, head: &str, run: &str, attempt: &str) -> Result<Value> {
    let report: Evidence = serde_json::from_slice(&fs::read(root.join("report.json"))?)?;
    require(
        (
            report.head.as_str(),
            report.run.as_str(),
            report.attempt.as_str(),
        ) == (head, run, attempt),
        "wrong exact run",
    )?;
    require(
        report.status == "TECHNICAL_OBSERVATION_COMPLETE"
            && report.physical_uat == "NOT_RUN"
            && report.frame_intervals == "NOT_MEASURED",
        "scope/status mismatch",
    )?;
    let schedule = [
        ("baseline", 0),
        ("candidate", 0),
        ("candidate", 1),
        ("baseline", 1),
    ];
    require(
        report
            .lanes
            .iter()
            .map(|lane| (lane.variant.as_str(), lane.lane))
            .eq(schedule),
        "lane schedule mismatch",
    )?;
    let candidate_pin = fs::read_to_string(root.join("candidate-sha256.txt"))?;
    let candidate = candidate_pin
        .split_whitespace()
        .next()
        .ok_or("missing candidate executable digest")?;
    require(
        file_sha(&root.join("candidate-linux-x64"))? == candidate,
        "candidate executable digest mismatch",
    )?;
    let mut positions = BTreeMap::<&str, Vec<(usize, usize)>>::new();
    let mut times = BTreeMap::<&str, Vec<f64>>::new();
    let mut files = BTreeSet::new();
    for lane in &report.lanes {
        let variant = lane.variant.as_str();
        let is_candidate = variant == "candidate";
        require(
            lane.binary_sha256
                == if is_candidate {
                    candidate
                } else {
                    BASELINE_SHA
                },
            "binary hash mismatch",
        )?;
        require(
            lane.actual_physical_uat == "NOT_RUN"
                && lane.hover_transitions == 3
                && lane.warmup_excluded == 1
                && lane.raw.len() == 15,
            "lane coverage mismatch",
        )?;
        require(
            lane.empty_grid_checks == 18,
            "empty grid integrity coverage mismatch",
        )?;
        require(
            lane.strict_empty_trace_checks == if is_candidate { 22 } else { 0 },
            "strict empty trace coverage mismatch",
        )?;
        require(
            lane.full_hover_restore == is_candidate,
            "unexpected full hover restore status",
        )?;
        restore(root, lane, is_candidate)?;
        positions
            .entry(variant)
            .or_default()
            .extend(lane.raw.iter().map(|t| (t.row, t.col)));
        times
            .entry(variant)
            .or_default()
            .extend(lane.raw.iter().map(|t| t.click_to_x11_visible_ms));
        require(lane.captures.len() == 5, "screenshot coverage mismatch")?;
        require(
            lane.captures
                .iter()
                .map(|cap| cap.size)
                .collect::<BTreeSet<_>>()
                == BTreeSet::from([(900, 620), (1200, 840), (1408, 1056)]),
            "missing window size",
        )?;
        require(
            lane.captures
                .iter()
                .any(|cap| cap.counts == Some(json!({"x":4,"o":4}))),
            "missing eight-stone capture",
        )?;
        for cap in &lane.captures {
            require(files.insert(&cap.file), "duplicate capture")?;
            let bytes = image(root, &cap.file, &cap.sha256)?;
            require(
                bytes.starts_with(b"\x89PNG\r\n\x1a\n")
                    && bytes.get(12..16) == Some(b"IHDR")
                    && bytes.len() >= 24,
                "invalid PNG",
            )?;
            let dimension =
                |start| u32::from_be_bytes(bytes[start..start + 4].try_into().unwrap()) as usize;
            require(
                cap.size == (dimension(16), dimension(20)),
                "PNG size mismatch",
            )?;
            if is_candidate && cap.file.ends_with("-empty.png") {
                require(
                    frame::png(&bytes)?.cyan(cap.grid)? == 0,
                    "residual cyan trace in candidate screenshot",
                )?;
            }
        }
    }
    require(
        positions["baseline"] == positions["candidate"]
            && positions["baseline"].iter().collect::<BTreeSet<_>>().len() == 30,
        "paired positions mismatch",
    )?;
    for (variant, mut values) in times {
        require(
            values.len() == 30 && values.iter().all(|v| v.is_finite() && *v > 0.0),
            "invalid samples",
        )?;
        values.sort_by(f64::total_cmp);
        let round = |v| format!("{v:.3}").parse::<f64>();
        let summary = json!({"count":30,"p50_ms":round(values[14])?,"p95_ms":round(values[28])?,"p99_ms":round(values[29])?,"max_ms":round(values[29])?});
        require(summary == report.summary[variant], "summary mismatch")?;
    }
    let b = report.summary["baseline"]["p95_ms"]
        .as_f64()
        .ok_or("missing baseline p95")?;
    let c = report.summary["candidate"]["p95_ms"]
        .as_f64()
        .ok_or("missing candidate p95")?;
    require(
        report.performance_proxy
            == if c <= 50.0 && c <= (b * 1.25).max(b + 5.0) {
                "WITHIN_REVIEW_TARGET"
            } else {
                "REVIEW_REQUIRED"
            },
        "disposition mismatch",
    )?;
    Ok(
        json!({"verified_captures":files.len(),"paired_samples":30,"performance_proxy":report.performance_proxy,"physical_uat":"NOT_RUN"}),
    )
}

fn main() -> Result<()> {
    let mut env = env::args_os().skip(1);
    let root = PathBuf::from(
        env.next()
            .ok_or("usage: verify-p011-visual ROOT --head SHA --run ID --attempt NUM")?,
    );
    let mut args = Flags::from_args(env)?;
    let head = args.string("--head")?;
    let run = args.string("--run")?;
    let attempt = args.string("--attempt")?;
    args.finish()?;
    io::stdout().write_all(&json_bytes(&verify(&root, &head, &run, &attempt)?)?)?;
    Ok(())
}
