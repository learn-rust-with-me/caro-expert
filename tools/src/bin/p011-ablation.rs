use caro_tools::{
    Flags, Result, file_sha, require,
    visual::{self, POSITIONS},
    x11_capture::Display,
};
use serde_json::json;
use std::{collections::BTreeMap, fs};

const PINS: [(&str, &str); 9] = [
    (
        "single",
        "56037aedbada35e0c692bb6edff2dda1babd347daad7d0619cea3be78b901c3f",
    ),
    (
        "wrapped",
        "fe4005a697733809e50f7f20bd82c0a28f7d5ef51c285688555acacea6ffd27c",
    ),
    (
        "compact",
        "c0e9571177d2408cf8321f68c46628953615b8ddfc95deffd86e2feb255c71d5",
    ),
    (
        "refined",
        "7bf2dbc97d6ac583b442cc86365a02023b1021ceb114324a9ce1886cbc911c8b",
    ),
    (
        "panel",
        "fdb098067025d86ec0e93250409b2573fae9ff9d286ae44dbd21d2777fac651d",
    ),
    (
        "cache",
        "b93b663ac92782f1bc779b5c51660100f8416c102a35963751fc4712b41a02af",
    ),
    (
        "overdraw",
        "85617123854442f06d86c6143ba4ea3add29b0d67aa32891a8974772215d74d2",
    ),
    (
        "solid",
        "bd7240d8c1d6a8e5451b02143bd2ed5c600628d4baa23e16c5303f74e6724f3a",
    ),
    (
        "raster",
        "0eb722aac2338246b1f7a81d08e26a4d4ec93e09f45c74a835cb49d9a0d1ce72",
    ),
];

fn main() -> Result<()> {
    let mut args = Flags::parse()?;
    let reference = args.path("--reference")?;
    let optimized = args.path("--optimized")?;
    let out = args.path("--out")?;
    let kind = args
        .optional_path("--reference-kind")
        .map_or(Ok("solid".to_owned()), |value| {
            value
                .into_os_string()
                .into_string()
                .map_err(|_| "invalid reference kind")
        })?;
    args.finish()?;
    let expected = PINS
        .into_iter()
        .find_map(|(k, pin)| (k == kind).then_some(pin))
        .ok_or("unknown reference kind")?;
    require(
        file_sha(&reference)? == expected,
        "wrong frozen reference executable",
    )?;
    let new_sha = file_sha(&optimized)?;
    require(
        new_sha != expected,
        "identical reference and optimized executable",
    )?;
    fs::create_dir_all(&out)?;
    let mut report =
        visual::report("controlled diagnostic only; original baseline acceptance is separate");
    report["reference_kind"] = json!(kind);
    report["reference_sha256"] = json!(expected);
    report["optimized_sha256"] = json!(new_sha);
    let result = (|| {
        let display = Display::connect()?;
        let first = &POSITIONS[..5];
        let second = &POSITIONS[15..20];
        let schedule = [
            ("reference", &reference, 0, first),
            ("optimized", &optimized, 0, first),
            ("optimized", &optimized, 1, second),
            ("reference", &reference, 1, second),
        ];
        let mut samples = BTreeMap::<&str, Vec<(u64, u64, f64)>>::new();
        for (label, binary, lane, positions) in schedule {
            let dir = out.join(label);
            fs::create_dir_all(&dir)?;
            let strict = label == "optimized" || kind != "solid";
            let mut row =
                visual::run_lane(&display, "candidate", binary, &dir, lane, positions, strict)?;
            let raw = row["raw"].as_array().unwrap();
            require(
                raw.len() == 5
                    && row["empty_grid_checks"] == 8
                    && row["hover_transitions"] == 3
                    && row["captures"]
                        .as_array()
                        .is_some_and(|caps| caps.len() == 5),
                "ablation coverage mismatch",
            )?;
            require(
                row["strict_empty_trace_checks"] == if strict { 12 } else { 0 },
                "strict trace coverage mismatch",
            )?;
            require(
                row["full_hover_restore"] == strict,
                "strict restore flag mismatch",
            )?;
            let evidence = &row["hover_restore_evidence"];
            require(
                if strict {
                    evidence["changed_pixels"] == 0 && evidence["max_channel_delta"] == 0
                } else {
                    evidence.is_null()
                },
                "restoration evidence mismatch",
            )?;
            require(
                row["binary_sha256"]
                    == if label == "reference" {
                        expected
                    } else {
                        &new_sha
                    },
                "ablation binary mismatch",
            )?;
            samples
                .entry(label)
                .or_default()
                .extend(raw.iter().map(|r| {
                    (
                        r["row"].as_u64().unwrap(),
                        r["col"].as_u64().unwrap(),
                        r["click_to_x11_visible_ms"].as_f64().unwrap(),
                    )
                }));
            row["label"] = json!(label);
            report["lanes"].as_array_mut().unwrap().push(row);
        }
        require(
            samples.values().all(|v| v.len() == 10),
            "wrong sample count",
        )?;
        require(
            samples["reference"]
                .iter()
                .map(|(r, c, _)| (r, c))
                .eq(samples["optimized"].iter().map(|(r, c, _)| (r, c))),
            "unpaired positions",
        )?;
        report["summary"] = json!(
            samples
                .into_iter()
                .map(|(name, values)| (
                    name,
                    visual::stats(values.into_iter().map(|(_, _, ms)| ms).collect())
                ))
                .collect::<BTreeMap<_, _>>()
        );
        report["status"] = json!("DIAGNOSTIC_COMPLETE");
        Ok(())
    })();
    visual::save_report(&out.join("ablation.json"), report, result)
}
