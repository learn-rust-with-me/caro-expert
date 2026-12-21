use caro_tools::{
    Result,
    attribution::{binaries, sched_delta},
    file_sha,
    first_move::{balanced, lane, schedule, stones},
    frame::png,
    json_bytes, require,
    visual::{POSITIONS, Palette, board},
    x11_capture::Display,
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    path::Path,
};
const FROZEN: [&str; 3] = ["original", "overdraw", "cache"];
const BUILDS: [&str; 2] = ["control", "probe"];
fn stats(xs: &mut [f64]) -> Result<Value> {
    require(
        !xs.is_empty() && xs.iter().all(|x| x.is_finite() && *x > 0.),
        "invalid timing",
    )?;
    xs.sort_by(f64::total_cmp);
    let n = xs.len();
    Ok(json!({"n":n,"p50":xs[n.div_ceil(2)-1],"p95":xs[(95*n).div_ceil(100)-1],"max":xs[n-1]}))
}
fn events(log: &[u8]) -> Result<BTreeSet<&str>> {
    let mut kinds = BTreeSet::new();
    for line in std::str::from_utf8(log)?
        .lines()
        .filter_map(|s| s.strip_prefix("P11 "))
    {
        let mut fields = line.split_whitespace();
        kinds.insert(fields.next().ok_or("kind")?);
        fields.next().ok_or("time")?.parse::<u64>()?;
        for f in fields {
            f.parse::<f64>()?;
        }
    }
    Ok(kinds)
}
fn regress() -> Result<()> {
    for names in [&FROZEN[..], &BUILDS[..]] {
        let mut blocks = schedule(names);
        balanced(&blocks)?;
        blocks[0] = blocks[1].clone();
        require(balanced(&blocks).is_err(), "duplicate block")?;
    }
    require(
        stats(&mut (1..=30).map(f64::from).collect::<Vec<_>>())?["p95"] == 29.0,
        "nearest rank",
    )?;
    require(
        POSITIONS.iter().collect::<BTreeSet<_>>().len() == 30 && !POSITIONS.contains(&(0, 0)),
        "fixture",
    )?;
    require(events(b"P11 draw 16\n")?.contains("draw"), "trace parser")
}
fn num(v: &Value) -> Result<u64> {
    v.as_u64().ok_or("expected unsigned integer".into())
}
fn verify_trace(l: &Value) -> Result<usize> {
    let trace = &l["trace"];
    let mut seen = BTreeSet::new();
    let rows = l["rows"].as_array().ok_or("rows")?;
    let raw = trace["raw"].as_array().ok_or("samples")?;
    require(trace["error"].is_null(), "trace failure")?;
    for sample in raw {
        let i = num(&sample["event"])? as usize;
        seen.insert(i);
        let row = rows.get(i).ok_or("event")?;
        let t = num(&sample["monotonic_ns"])?;
        require(
            sample["stage"] == "first_x"
                && (num(&row["sync_ns"])?..=num(&row["detected_ns"])?).contains(&t),
            "sample window",
        )?;
        let ip = num(&sample["ip"])?;
        let mut maps = trace["mappings"]
            .as_array()
            .ok_or("maps")?
            .iter()
            .filter(|m| {
                m[3] == sample["mapping"]
                    && m[0].as_u64().is_some_and(|x| x <= ip)
                    && m[1].as_u64().is_some_and(|x| ip < x)
            });
        let m = maps.next().ok_or("unmapped IP")?;
        require(maps.next().is_none(), "duplicate map")?;
        if sample["mapping"] == l["name"] {
            let address = (ip - num(&m[0])? + num(&m[2])?) as i64
                + trace["elf_load_delta"].as_i64().ok_or("load delta")?;
            require(sample["elf_address"] == address, "ELF IP")?;
        }
    }
    require(seen.len() == rows.len(), "partial samples")?;
    Ok(raw.len())
}
fn verify(dir: &Path, report: &Value, phase: &str, names: &[&str], width: usize) -> Result<Value> {
    let mut timings = BTreeMap::<String, Vec<f64>>::new();
    let mut ips = 0;
    let mut pids = BTreeSet::new();
    let mut lanes = report["lanes"].as_array().ok_or("lanes")?.iter();
    for (block, order) in schedule(names).iter().enumerate() {
        for &(name, mode) in order {
            let item = lanes.next().ok_or("missing lane")?;
            let rel = format!("{block}/{name}-{mode}");
            let d = dir.join(&rel);
            require(
                item["path"] == rel && item["sha256"] == file_sha(&d.join("lane.json"))?,
                "lane order/digest",
            )?;
            let l: Value = serde_json::from_slice(&fs::read(d.join("lane.json"))?)?;
            require(
                l["phase"] == phase
                    && l["name"] == name
                    && l["block"] == block
                    && l["mode"] == mode
                    && l["status"] == "COMPLETE"
                    && pids.insert(num(&l["pid"])?),
                "lane identity",
            )?;
            require(
                l["sha256"] == report["pins"][name]["binary_sha256"]
                    && l["stderr_sha256"] == file_sha(&d.join("stderr.txt"))?,
                "binary/log digest",
            )?;
            let log = fs::read(d.join("stderr.txt"))?;
            let read = |entry: &Value| -> Result<_> {
                let path = d.join(entry["file"].as_str().ok_or("filename")?);
                require(
                    path.parent() == Some(&d) && file_sha(&path)? == entry["sha256"],
                    "image digest",
                )?;
                let bytes = fs::read(path)?;
                require(bytes.get(25) == Some(&2), "RGB PNG")?;
                png(&bytes)
            };
            let pal = Palette::new(if name == "original" {
                "baseline"
            } else {
                "candidate"
            });
            let initial = read(&l["initial"])?;
            let grid = initial.grid(pal.grid).ok_or("grid")?;
            require(
                (initial.width, initial.height) == (1200, 840)
                    && json!([grid.0, grid.1, grid.2]) == l["grid"]
                    && (name == "original" || initial.cyan(grid)? == 0),
                "initial grid",
            )?;
            let reply = stones(&read(&l["warmup"]["reply"])?, grid, &pal)?;
            require(
                reply[0].len() == 1
                    && reply[1].len() == 1
                    && (mode != "TwoPlayers" || reply[1][0] == (0, 0)),
                "mode reply",
            )?;
            let rows = l["rows"].as_array().ok_or("rows")?;
            require(rows.len() == width, "row count")?;
            for (idx, row) in std::iter::once(&l["warmup"]).chain(rows).enumerate() {
                let p = if idx == 0 {
                    (7, 7)
                } else {
                    POSITIONS[block * width + idx - 1]
                };
                require(
                    row["position"] == json!(p)
                        && row["index"] == idx as i64 - 1
                        && row["delta"] == sched_delta(&row["before"], &row["after"])?,
                    "position/counters",
                )?;
                let frame = read(&row["frame"])?;
                require(
                    (frame.width, frame.height) == (1200, 840)
                        && stones(&frame, grid, &pal)?[0].contains(&p),
                    "first X",
                )?;
                let reset = read(&row["reset"])?;
                require(
                    name == "original" || reset == board(&initial, grid)?,
                    "residual pixels",
                )?;
                let (t, s, e) = (
                    num(&row["input_ns"])?,
                    num(&row["sync_ns"])?,
                    num(&row["detected_ns"])?,
                );
                require(t <= s && s <= e && t < e, "event timeline")?;
                if idx > 0 && phase == "timing" {
                    let ms = (e - t) as f64 / 1e6;
                    require(
                        (row["latency_ms"].as_f64().ok_or("latency")? - ms).abs() < 1e-10,
                        "latency",
                    )?;
                    timings
                        .entry(format!("{name}-{mode}"))
                        .or_default()
                        .push(ms);
                } else {
                    require(row.get("latency_ms").is_none(), "mixed timings")?;
                }
                if idx > 0 && name == "probe" {
                    let offsets = &row["log_offsets"];
                    let kinds = events(
                        log.get(num(&offsets[0])? as usize..num(&offsets[1])? as usize)
                            .ok_or("log offsets")?,
                    )?;
                    for kind in [
                        "piece_clear",
                        "piece_lookup",
                        "damage",
                        "draw",
                        "adjust_clip",
                        "stroke",
                        "quad",
                    ] {
                        require(kinds.contains(kind), kind)?;
                    }
                }
            }
            if phase == "profile" {
                ips += verify_trace(&l)?;
            } else {
                require(l.get("trace").is_none(), "traced timing")?;
            }
        }
    }
    require(lanes.next().is_none(), "extra lanes")?;
    let mut summary = json!({});
    for (key, mut values) in timings {
        summary[key] = stats(&mut values)?;
    }
    Ok(json!({"timing_ms":summary,"ips":ips,"processes":pids.len()}))
}
fn main() -> Result<()> {
    regress()?;
    let args: Vec<_> = env::args().skip(1).collect();
    if args == ["self-test"] {
        println!("first move regressions PASS");
        return Ok(());
    }
    let [phase, input, out] = args.as_slice() else {
        return Err("phase INPUT OUTPUT".into());
    };
    require(
        matches!(phase.as_str(), "timing" | "profile" | "builds"),
        "phase",
    )?;
    let root = Path::new(out).join(phase);
    fs::create_dir(&root)?;
    let (names, dir, pins, width) = if phase == "builds" {
        let mut pins = json!({});
        for name in BUILDS {
            pins[name] = json!({"binary_sha256":file_sha(&Path::new(input).join(name))?});
        }
        require(pins["control"] != pins["probe"], "identical builds")?;
        (&BUILDS[..], Path::new(input).to_owned(), pins, 3)
    } else {
        let dir = root.parent().unwrap().with_file_name("p011-first-bin");
        let pins = binaries(Path::new(input), &dir)?;
        (&FROZEN[..], dir, pins, 5)
    };
    let mut report = json!({"head":env::var("GITHUB_SHA")?,"run":env::var("GITHUB_RUN_ID")?,"attempt":env::var("GITHUB_RUN_ATTEMPT")?,"status":"INCOMPLETE","scope":"DIAGNOSTIC_ONLY","phase":phase,"pins":pins,"lanes":[]});
    let display = Display::connect()?;
    fs::write(root.join("report.json"), json_bytes(&report)?)?;
    for (b, block) in schedule(names).into_iter().enumerate() {
        for (n, m) in block {
            let path = format!("{b}/{n}-{m}");
            println!("{phase} {path}");
            let out = root.join(&path);
            lane(
                &display,
                &dir.join(n),
                n,
                m,
                phase,
                b,
                &POSITIONS[b * width..(b + 1) * width],
                &out,
            )?;
            report["lanes"]
                .as_array_mut()
                .unwrap()
                .push(json!({"path":path,"sha256":file_sha(&out.join("lane.json"))?}));
            fs::write(root.join("report.json"), json_bytes(&report)?)?;
        }
    }
    report["status"] = json!("OBSERVED");
    fs::write(root.join("report.json"), json_bytes(&report)?)?;
    let result = verify(&root, &report, phase, names, width)?;
    fs::write(root.join("verification.json"), json_bytes(&result)?)?;
    println!("{result}");
    Ok(())
}
#[test]
fn regressions() {
    regress().unwrap();
}
