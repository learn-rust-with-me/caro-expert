use caro_tools::{
    Flags, Result, file_sha, require,
    visual::{self, BASELINE_SHA, POSITIONS},
    x11_capture::Display,
};
use serde_json::{Value, json};
use std::{collections::BTreeMap, env, fs};

fn main() -> Result<()> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let smoke = args.iter().filter(|arg| *arg == "--smoke").count();
    require(smoke <= 1, "duplicate --smoke")?;
    let smoke = smoke == 1;
    let mut args = Flags::from_args(args.into_iter().filter(|arg| arg != "--smoke"))?;
    let baseline = args.path("--baseline")?;
    let candidate = args.optional_path("--candidate");
    let out = args.path("--out")?;
    args.finish()?;
    require(
        file_sha(&baseline)? == BASELINE_SHA,
        "wrong accepted baseline binary",
    )?;
    let schedule = if smoke {
        vec![("baseline", baseline.as_path(), 0, &POSITIONS[..2])]
    } else {
        let candidate = candidate.as_deref().ok_or("candidate required")?;
        vec![
            ("baseline", baseline.as_path(), 0, &POSITIONS[..15]),
            ("candidate", candidate, 0, &POSITIONS[..15]),
            ("candidate", candidate, 1, &POSITIONS[15..]),
            ("baseline", baseline.as_path(), 1, &POSITIONS[15..]),
        ]
    };
    fs::create_dir_all(&out)?;
    let mut report =
        visual::report("Xvfb X11 framebuffer technical observation, not physical display/UAT");
    report["frame_intervals"] = json!("NOT_MEASURED");
    report["measurement"] = json!(
        "XTest input to first matching saturated mark pixels; includes polling/ROI read; no display scanout"
    );
    report["display"] = json!({"resolution":[1600,1200],"scale":1,"depth":24});
    let result = (|| {
        let display = Display::connect()?;
        let mut samples = BTreeMap::<&str, Vec<f64>>::new();
        for (variant, binary, lane, positions) in schedule {
            println!("Lane {variant} {lane}");
            let data = visual::run_lane(
                &display,
                variant,
                binary,
                &out,
                lane,
                positions,
                variant == "candidate",
            )?;
            samples.entry(variant).or_default().extend(
                data["raw"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter_map(|r| r["click_to_x11_visible_ms"].as_f64()),
            );
            report["lanes"].as_array_mut().unwrap().push(data);
        }
        let summary: BTreeMap<_, Value> = samples
            .into_iter()
            .map(|(v, ms)| (v, visual::stats(ms)))
            .collect();
        if !smoke {
            require(
                summary.len() == 2 && summary.values().all(|s| s["count"] == 30),
                "sample count mismatch",
            )?;
            let b = summary["baseline"]["p95_ms"].as_f64().unwrap();
            let c = summary["candidate"]["p95_ms"].as_f64().unwrap();
            report["performance_proxy"] = json!(if c <= 50.0 && c <= (b * 1.25).max(b + 5.0) {
                "WITHIN_REVIEW_TARGET"
            } else {
                "REVIEW_REQUIRED"
            });
        }
        report["summary"] = json!(summary);
        report["status"] = json!(if smoke {
            "BASELINE_SMOKE_COMPLETE"
        } else {
            "TECHNICAL_OBSERVATION_COMPLETE"
        });
        Ok(())
    })();
    visual::save_report(&out.join("report.json"), report, result)
}
