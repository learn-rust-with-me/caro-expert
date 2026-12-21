//! Offline cost replay. Reconstruct treatment order and timings from the ZIP.
#[path = "../../cost_inputs.rs"]
mod inputs;
use caro_tools::{
    Flags, Result,
    frame::{self, Frame, Grid},
    require, sha,
    visual::{self, Palette},
    x11_capture::Rect,
};
use inputs::*;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    path::Path,
};
fn arr(v: &Value) -> Result<&[Value]> {
    Ok(v.as_array().ok_or("array")?)
}
fn obj(v: &Value) -> Result<&serde_json::Map<String, Value>> {
    Ok(v.as_object().ok_or("object")?)
}
fn num(v: &Value) -> Result<u64> {
    Ok(v.as_u64().ok_or("integer")?)
}
fn float(v: &Value) -> Result<f64> {
    Ok(v.as_f64().ok_or("number")?)
}
fn inc(v: &mut Value, k: &str, n: usize) {
    v[k] = json!(v[k].as_u64().unwrap_or_default() + n as u64);
}
fn elf(data: &[u8]) -> Result<String> {
    require(
        data.starts_with(b"\x7fELF\x02\x01\x01") && data.get(16..20) == Some(&[3, 0, 62, 0]),
        "ELF header",
    )?;
    let word = |i: usize| -> Result<u64> {
        Ok(u64::from_le_bytes(
            data.get(i..i + 8).ok_or("ELF offset")?.try_into()?,
        ))
    };
    let offset = word(32)?;
    let header = word(54)?;
    let count = (header >> 16) & 65535;
    require(
        header & 65535 == 56
            && offset
                .checked_add(count * 56)
                .is_some_and(|end| end <= data.len() as u64),
        "program headers",
    )?;
    let mut exec = false;
    for i in 0..count {
        let at = (offset + i * 56) as usize;
        let ty = word(at)?;
        if ty as u32 == 1 {
            exec |= ty >> 32 & 1 != 0;
            let size = word(at + 32)?;
            require(
                size <= word(at + 40)?
                    && word(at + 8)?
                        .checked_add(size)
                        .is_some_and(|end| end <= data.len() as u64),
                "load segment",
            )?;
        }
    }
    require(exec, "no executable segment")?;
    Ok(sha(data))
}
fn stats(mut a: Vec<f64>) -> Result<Value> {
    require(!a.is_empty(), "empty timing")?;
    a.sort_by(f64::total_cmp);
    let n = a.len();
    Ok(json!([
        n,
        a[n.div_ceil(2) - 1],
        a[(n * 95).div_ceil(100) - 1],
        a[n - 1]
    ]))
}
fn rgb(bytes: &[u8]) -> Result<Frame> {
    require(bytes.get(24..26) == Some(&[8, 2]), "RGB PNG required")?;
    frame::png(bytes)
}
fn originals(folder: &Path, ids: &Value) -> Result<Value> {
    let mut results = json!({});
    for n in VERSIONS {
        let id = &ids[n];
        let pin = &pins()[n];
        let head = pin["head"].as_str().unwrap();
        let review: Value = serde_json::from_slice(&fs::read(format!(
            "docs/evidence/p011-{}/acceptance.json",
            &head[..7]
        ))?)?;
        let mut z = Archive::original(folder, n)?;
        require(
            obj(pin)?.iter().all(|(k, v)| id[k] == *v)
                && id["entries"] == z.0.len()
                && id["src"] == review["git_tree"]["src"]
                && id["binary"] == elf(&z.bytes("candidate-linux-x64")?)?
                && id["rustc"] == z.string("rustc.txt")?
                && id["lock"] == LOCK,
            "source pin",
        )?;
        let files: Vec<_> =
            z.0.file_names()
                .filter(|k| k.ends_with(".png"))
                .map(String::from)
                .collect();
        let mut images = json!({});
        let mut proof = json!({});
        for f in &files {
            let raw = z.bytes(f)?;
            images[f] = json!(sha(&raw));
            let before = rgb(&raw)?;
            if f.ends_with("hover-before.png") {
                require(
                    before == rgb(&z.bytes(&f.replace("hover-before", "hover-after"))?)?,
                    "hover restore",
                )?;
                inc(&mut proof, "hover", 1);
            }
            if f.starts_with("refinement/") && f.ends_with("-initial.png") {
                let frames = z.json("refinement/frames.json")?;
                let entry = arr(&frames["observations"])?
                    .iter()
                    .find(|v| v["size"][0] == before.width)
                    .ok_or("width")?;
                let grid = serde_json::from_value(entry["grid"].clone())?;
                let restored = rgb(&z.bytes(&f.replace("-initial", "-restored"))?)?;
                require(
                    visual::board(&before, grid)? == visual::board(&restored, grid)?,
                    "responsive restore",
                )?;
                inc(&mut proof, "responsive", 1);
            }
        }
        require(
            images == review["png_sha256"]
                && proof
                    == if n == "panel" {
                        json!({"hover":16})
                    } else {
                        json!({"hover":20,"responsive":3})
                    },
            "PNG index",
        )?;
        let mut groups = json!({});
        for (group, path) in [
            ("original", "report.json"),
            ("solid", "ablation/ablation.json"),
            ("raster", "overdraw-ablation/ablation.json"),
            ("overdraw", "cache-ablation/ablation.json"),
            ("cache", "isolated-ablation/ablation.json"),
            ("panel", "panel-ablation/ablation.json"),
        ] {
            if group == "panel" && n == "panel" {
                continue;
            }
            let data = z.json(path)?;
            let mut coords = vec![];
            for (arm, expected) in obj(&review["groups"][group]["raw_ms"])? {
                let mut points = vec![];
                let mut values = vec![];
                for lane in arr(&data["lanes"])? {
                    if lane.get("label").unwrap_or(&lane["variant"]) != arm {
                        continue;
                    }
                    for p in arr(&lane["raw"])? {
                        points.push((num(&p["row"])?, num(&p["col"])?));
                        values.push(float(&p["click_to_x11_visible_ms"])?);
                    }
                }
                require(
                    *expected == json!(values)
                        && values.len() == if group == "original" { 30 } else { 10 },
                    "raw timings",
                )?;
                coords.push(points);
                groups[group][arm] = stats(values)?;
            }
            require(coords.len() == 2 && coords[0] == coords[1], "coordinates")?;
        }
        let b = float(&groups["original"]["baseline"][2])?;
        let c = float(&groups["original"]["candidate"][2])?;
        let limit = (1.25 * b).max(b + 5.);
        require(c <= 50. && c <= limit, "historical gate")?;
        results[n] = json!({"images":files.len(),"strict":proof,"groups":groups,"limit":limit});
    }
    Ok(results)
}
fn hashes(s: &str) -> Result<Value> {
    let mut result = json!({});
    for line in s.lines() {
        let mut p = line.split_whitespace();
        let hash = p.next().ok_or("digest")?;
        let name = p.next().ok_or("name")?.rsplit('/').next().unwrap();
        require(
            p.next().is_none() && result.get(name).is_none(),
            "invalid manifest",
        )?;
        result[name] = json!(hash);
    }
    Ok(result)
}
fn sources(z: &mut Archive, ids: &Value) -> Result<(Value, Value)> {
    let mut sources = json!({});
    let mut builds = json!({});
    for n in VERSIONS {
        let tree = z.string(&format!("{}.tree", ids[n]["head"].as_str().ok_or("head")?))?;
        require(
            tree.contains(ids[n]["src"].as_str().ok_or("src")?)
                && tree.contains(MANIFEST)
                && tree.contains(LOCK_ID),
            "source tree",
        )?;
        let clean = hashes(&z.string(&format!("{n}-clean.txt"))?)?;
        let inst = z.json(&format!("{n}-source/instrumentation.json"))?;
        require(
            inst["ui_board.rs"][0].is_string()
                && inst["ui_board.rs"][0] == clean["ui_board.rs"]
                && inst["lib.rs"][0]
                    == "7e92fe50c473b57a433cb82fd9a866b0a5be11c2b79844c82fe26d816011a486"
                && inst["engine.rs"][0]
                    == "e127c9156b39ce8f355f81aeae2dba3417b60623ce48ceabd50367b3c3456f13",
            "instrumentation pin",
        )?;
        for (file, hash) in obj(&inst)? {
            require(
                hash[1] != hash[0] && hash[1] == sha(&z.bytes(&format!("{n}-source/{file}"))?),
                "source changes",
            )?;
        }
        sources[n] = json!({"clean":clean,"changes":inst});
        for kind in ["control", "probe"] {
            let k = format!("{n}-{kind}");
            builds[&k] = json!(elf(&z.bytes(&k)?)?);
        }
    }
    require(
        obj(&builds)?
            .values()
            .map(Value::as_str)
            .collect::<BTreeSet<_>>()
            .len()
            == 4
            && hashes(&z.string("builds.txt")?)? == builds,
        "builds",
    )?;
    for k in ["lib.rs", "board.rs", "engine.rs", "provider.rs"] {
        require(
            sources["panel"]["clean"][k].is_string()
                && sources["panel"]["clean"][k] == sources["refined"]["clean"][k],
            "logic",
        )?;
    }
    for k in ["lib.rs", "engine.rs"] {
        require(
            sources["panel"]["changes"][k] == sources["refined"]["changes"][k],
            "probe mismatch",
        )?;
    }
    for n in VERSIONS {
        builds[n] = pins()[n]["binary"].clone();
    }
    Ok((sources, builds))
}
type Cell = (usize, usize);
type Plan = Vec<(usize, &'static str, &'static str, Vec<Cell>)>;
fn schedule(phase: &str) -> Plan {
    let mut cells = visual::POSITIONS.to_vec();
    cells.extend([(2, 6), (12, 8)]);
    let (names, order, width): (&[&str], &[usize], usize) = if phase == "native" {
        (
            &[
                "panel-control",
                "panel-probe",
                "refined-control",
                "refined-probe",
            ],
            &[0, 1, 7, 2, 6, 3, 5, 4],
            2,
        )
    } else {
        (&VERSIONS, &[0, 1, 3, 2], 8)
    };
    let mut result = vec![];
    for b in 0..order.len() {
        for j in order {
            let k = (b + j) % order.len();
            result.push((
                b,
                names[k / 2],
                ["Engine", "TwoPlayers"][k % 2],
                cells[b * width..(b + 1) * width].to_vec(),
            ));
        }
    }
    result
}
fn timeline(row: &Value, phase: &str) -> Result<Vec<Value>> {
    let t = num(&row["input_ns"])?;
    let sync = num(&row["sync_ns"])?;
    let end = num(&row["detected_ns"])?;
    require(
        num(&row["hover_ns"])?
            .checked_add(35_000_000)
            .is_some_and(|h| h <= t)
            && t <= sync
            && sync <= end
            && end > t,
        "clock",
    )?;
    let measured = row["index"].as_i64().ok_or("index")? >= 0;
    require(
        row.get("latency_ms").is_some() == (phase == "timing" && measured)
            && row.get("reads").is_some() == (matches!(phase, "roi1" | "roi3") && measured),
        "phase separation",
    )?;
    if let Some(ms) = row.get("latency_ms") {
        require(float(ms)? == (end - t) as f64 / 1e6, "latency")?;
    }
    let mut data = vec![json!(end - t), json!(sync - t)];
    for k in [
        "/schedstat/runtime_ns",
        "/schedstat/runqueue_wait_ns",
        "/schedstat/timeslices",
        "/voluntary_ctxt_switches",
        "/nonvoluntary_ctxt_switches",
    ] {
        let get = |s: &str| num(row[s].pointer(k).ok_or("counter")?);
        let delta = get("delta")?;
        require(
            get("after")?.checked_sub(get("before")?) == Some(delta),
            "counter",
        )?;
        data.push(json!(delta));
    }
    if let Some(raw) = row.get("reads") {
        let reads = arr(raw)?;
        require(
            !reads.is_empty()
                && row["poll_count"] == reads.len()
                && row["first_hit"] == reads[reads.len() - 1]
                && row.get("last_miss") == Some(reads.iter().rev().nth(1).unwrap_or(&Value::Null)),
            "bracket",
        )?;
        let mut last = sync;
        let mut relative = vec![];
        for (i, r) in reads.iter().enumerate() {
            let a = num(&r[0])?;
            let b = num(&r[1])?;
            let c = num(&r[2])?;
            require(
                arr(r)?.len() == 5
                    && last <= a
                    && a <= b
                    && b <= c
                    && c <= end
                    && r[3] == b - a
                    && r[4] == (i + 1 == reads.len())
                    && (i == 0
                        || a - last
                            >= if phase == "roi3" {
                                3_000_000
                            } else {
                                1_000_000
                            }),
                "poll",
            )?;
            relative.push([a - t, b - t, c - t]);
            last = c;
        }
        data.push(json!(relative));
    }
    Ok(data)
}

fn round4(x: f64) -> f64 {
    (x * 10000.).round_ties_even() / 10000.
}
fn union(rects: &[[f64; 4]]) -> f64 {
    let mut edges: Vec<_> = rects.iter().flat_map(|[x, _, w, _]| [*x, x + w]).collect();
    edges.sort_by(f64::total_cmp);
    edges.dedup();
    let mut area = 0.;
    for pair in edges.windows(2) {
        let mut spans: Vec<_> = rects
            .iter()
            .filter(|[x, _, w, _]| *x < pair[1] && x + w > pair[0])
            .map(|[_, y, _, h]| (*y, y + h))
            .collect();
        spans.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut bottom = f64::NEG_INFINITY;
        for (a, b) in spans {
            area += (b - a.max(bottom)).max(0.) * (pair[1] - pair[0]);
            bottom = bottom.max(b);
        }
    }
    round4(area)
}
fn native(log: &[u8]) -> Result<Value> {
    let mut rects: Vec<[f64; 4]> = vec![];
    let mut strokes = vec![];
    let mut passes: Vec<Value> = vec![];
    let mut calls =
        json!({"panel":0,"right_text":0,"x_size_strokes":0,"right_damage":0,"rebuilds":0});
    let mut ns = json!({"panel":0,"right_text":0,"x_size_strokes":0});
    for line in log
        .split(|&b| b == b'\n')
        .filter(|s| s.starts_with(b"P11 "))
    {
        let mut p = std::str::from_utf8(line)?.split_whitespace().skip(1);
        let k = p.next().ok_or("kind")?;
        let t = p.next().ok_or("time")?.parse::<usize>()?;
        let r = p
            .map(str::parse::<f64>)
            .collect::<std::result::Result<Vec<_>, _>>()?;
        require(r.iter().all(|x| x.is_finite()), "bounds")?;
        inc(&mut calls, k, 1);
        inc(&mut ns, k, t);
        if matches!(k, "quad" | "texts" | "damage" | "stroke") {
            require(r.len() == 4, "rectangle")?;
        }
        let mut group = None;
        match k {
            "damage" => {
                require(r[2] > 0. && r[3] > 0., "damage")?;
                if r[0] >= 850. {
                    inc(&mut calls, "right_damage", 1);
                }
                rects.push(r.as_slice().try_into()?);
                passes.push(json!({}));
            }
            "piece_lookup" => inc(&mut calls, "rebuilds", *r.first().ok_or("lookup")? as usize),
            "quad" if r[0] >= 850. && r[2] >= 300. && r[3] >= 600. => group = Some("panel"),
            "texts" if r[0] >= 850. => group = Some("right_text"),
            "stroke" => {
                if (20.0..=33.).contains(&r[2]) && (20.0..=33.).contains(&r[3]) {
                    group = Some("x_size_strokes");
                }
                strokes.push(r);
            }
            _ => {}
        }
        if let Some(g) = group {
            inc(&mut calls, g, 1);
            inc(&mut ns, g, t);
        }
        if let Some(pass) = passes.last_mut() {
            if matches!(k, "adjust_clip" | "quad" | "texts" | "stroke" | "fill") {
                inc(pass, k, t);
            }
            if k == "adjust_clip" {
                inc(pass, "clips", 1);
            }
            if group == Some("panel") {
                inc(pass, "panel", t);
            }
        }
    }
    for k in [
        "draw",
        "damage",
        "adjust_clip",
        "quad",
        "texts",
        "piece_clear",
        "piece_lookup",
        "snapshot_sync",
        "geometry",
        "mark_encode",
        "stroke",
        "fill",
        "panel",
        "right_text",
    ] {
        require(num(&calls[k])? > 0, format!("missing {k}"))?;
    }
    Ok(
        json!({"ns":ns,"calls":calls,"rects":rects,"area_sum":round4(rects.iter().map(|r|r[2]*r[3]).sum()),"union":union(&rects),"passes":passes,"stroke_bounds":strokes}),
    )
}
fn inspect(
    f: &Frame,
    initial: &Frame,
    grid: Grid,
    p: Cell,
    label: &str,
    checks: &mut Value,
) -> Result<()> {
    let found = caro_tools::first_move::stones(f, grid, &Palette::new("candidate"))?;
    require(found == [vec![p], vec![]], "first-X")?;
    if label.ends_with("-Engine") {
        let rows: Vec<_> = (118..219)
            .filter(|&y| (874..1160).any(|x| f.at(x, y) == [255, 126, 236]))
            .collect();
        require(
            rows.len() >= 10
                && rows.last().unwrap() < &175
                && f.crop(875..1022, 290..311)? == initial.crop(875..1022, 290..311)?,
            "heading",
        )?;
        inc(checks, "stable_engine_headings", 1);
    }
    if label.starts_with("refined") {
        let (cx, cy) = visual::center(grid, p.0, p.1);
        let r = (grid.2 / 30.).round_ties_even() as usize;
        for x in [cx as usize - r, cx as usize + r - r / 2] {
            for y in [cy as usize - r, cy as usize + r - r / 2] {
                require(
                    f.crop(x..x + r / 2, y..y + r / 2)?
                        .pixels
                        .iter()
                        .filter(|&&p| p == [255, 202, 104])
                        .count()
                        >= 3,
                    "amber corner",
                )?;
            }
        }
        inc(checks, "amber_first_x", 1);
    }
    Ok(())
}
type Groups = BTreeMap<String, Vec<Value>>;
fn coverage(phase: &str, groups: &Groups) -> Result<()> {
    let mut expected = BTreeMap::new();
    for (_, name, mode, cells) in schedule(phase) {
        if !name.ends_with("-control") {
            *expected.entry(format!("{name}-{mode}")).or_insert(0usize) += cells.len();
        }
    }
    require(
        groups
            .iter()
            .map(|(k, v)| (k.clone(), v.len()))
            .collect::<BTreeMap<_, _>>()
            == expected,
        "group coverage",
    )
}
fn replay(z: &mut Archive, head: &str, run: &str, attempt: &str, builds: &Value) -> Result<Value> {
    let mut checks = json!({});
    let mut seen = BTreeSet::new();
    let mut pids = BTreeSet::new();
    let mut frames = BTreeMap::new();
    let mut results = json!({});
    let mut last = 0;
    let mut common = Value::Null;
    for phase in STAGES {
        let plan = schedule(phase);
        let mut groups = Groups::new();
        require(
            z.json(&format!("{phase}-plan.json"))? == json!(plan),
            "schedule",
        )?;
        let r = z.json(&format!("{phase}/report.json"))?;
        require(
            r["head"] == head
                && r["run"] == run
                && r["attempt"] == attempt
                && r["phase"] == phase
                && r["status"] == "OBSERVED"
                && r["scope"] == "DIAGNOSTIC_ONLY"
                && arr(&r["lanes"])?.len() == plan.len(),
            "report",
        )?;
        for ((b, n, m, cells), reference) in plan.into_iter().zip(arr(&r["lanes"])?) {
            let label = format!("{n}-{m}");
            let path = format!("{b}/{label}");
            let d = format!("{phase}/{path}");
            println!("replay {d}");
            let raw = z.bytes(&format!("{d}/lane.json"))?;
            let log = z.bytes(&format!("{d}/stderr.txt"))?;
            require(
                *reference == json!({"path":path,"sha256":sha(&raw),"stderr":sha(&log)}),
                "manifest",
            )?;
            let l: Value = serde_json::from_slice(&raw)?;
            let probe = n.ends_with("-probe");
            require(
                pids.insert(num(&l["pid"])?)
                    && l["status"] == "COMPLETE"
                    && l["name"] == n
                    && l["mode"] == m
                    && l["block"] == b
                    && l["sha256"] == builds[n]
                    && probe == log.windows(4).any(|s| s == b"P11 "),
                "lane identity",
            )?;
            if common.is_null() {
                common = l["grid"].clone();
            }
            require(common == l["grid"], "grid changed")?;
            let grid: Grid = serde_json::from_value(common.clone())?;
            let mut shot =
                |z: &mut Archive, e: &Value, file: &str, size: (usize, usize)| -> Result<Frame> {
                    let key = format!("{d}/{file}.png");
                    let bytes = z.bytes(&key)?;
                    require(
                        seen.insert(key)
                            && *e == json!({"file":format!("{file}.png"),"sha256":sha(&bytes)}),
                        "PNG index",
                    )?;
                    let f = rgb(&bytes)?;
                    require((f.width, f.height) == size, "PNG size")?;
                    Ok(f)
                };
            let size = (1200, 840);
            let initial = shot(z, &l["initial"], "initial", size)?;
            require(
                initial.grid(frame::CANDIDATE) == Some(grid)
                    && visual::counts(&initial, grid, &Palette::new("candidate"))? == [0, 0]
                    && initial.cyan(grid)? == 0,
                "empty grid",
            )?;
            let board = visual::board(&initial, grid)?;
            inc(&mut checks, "empty_centers", 225);
            require(arr(&l["rows"])?.len() == cells.len(), "rows")?;
            for (index, (p, row)) in std::iter::once((7, 7))
                .chain(cells)
                .zip(std::iter::once(&l["warmup"]).chain(arr(&l["rows"])?))
                .enumerate()
            {
                let i = index as i32 - 1;
                let Rect(x, y, w, h) = visual::region(grid, p.0, p.1);
                require(
                    row["position"] == json!(p)
                        && row["index"] == i
                        && row["box"] == json!([x, y, w, h])
                        && num(&row["hover_ns"])? > last,
                    "event order or ROI",
                )?;
                last = num(&row["detected_ns"])?;
                let data = timeline(row, phase)?;
                let mut input = row.clone();
                for k in ["reply", "reset"] {
                    input.as_object_mut().unwrap().remove(k);
                }
                require(
                    input == z.json(&format!("{d}/input-{i}.json"))?,
                    "input journal",
                )?;
                let f = shot(z, &row["frame"], &format!("first-{i}"), size)?;
                inspect(&f, &initial, grid, p, &label, &mut checks)?;
                require(
                    shot(
                        z,
                        &row["reset"],
                        &format!("reset-{i}"),
                        (board.width, board.height),
                    )? == board,
                    "reset",
                )?;
                inc(&mut checks, "exact_resets", 1);
                inc(&mut checks, "counter_windows", 1);
                if i < 0 {
                    let reply = shot(z, &row["reply"], "mode-proof", size)?;
                    let [xs, os] =
                        caro_tools::first_move::stones(&reply, grid, &Palette::new("candidate"))?;
                    require(
                        xs == [(7, 7)] && os.len() == 1 && (m != "TwoPlayers" || os == [(0, 0)]),
                        "reply",
                    )?;
                    inc(&mut checks, "mode_proofs", 1);
                }
                if phase == "native" {
                    let (version, _) = n.split_once('-').unwrap();
                    frames.insert((version, m, b, i, probe), sha(f.pixels.as_flattened()));
                }
                let offsets = arr(&row["log_offsets"])?;
                require(offsets.len() == 2, "offsets")?;
                let slice = log
                    .get(num(&offsets[0])? as usize..num(&offsets[1])? as usize)
                    .ok_or("log slice")?;
                if i < 0 {
                    continue;
                }
                inc(&mut checks, phase, 1);
                if phase != "native" {
                    if phase != "timing" {
                        inc(
                            &mut checks,
                            &format!("{phase}_reads"),
                            arr(&row["reads"])?.len(),
                        );
                    }
                    groups
                        .entry(label.clone())
                        .or_default()
                        .push(Value::Array(data));
                } else if probe {
                    groups
                        .entry(label.clone())
                        .or_default()
                        .push(native(slice)?);
                }
            }
        }
        coverage(phase, &groups)?;
        results[phase] = json!(groups);
    }
    for (&(n, m, b, i, probe), digest) in &frames {
        if probe {
            require(
                frames.get(&(n, m, b, i, false)) == Some(digest),
                "probe pixels",
            )?;
            inc(
                &mut checks,
                if i < 0 {
                    "matching_warmups"
                } else {
                    "matching_measured"
                },
                1,
            );
        }
    }
    checks["processes"] = json!(pids.len());
    checks["png"] = json!(seen.len());
    require(
        z.0.file_names()
            .filter(|f| f.ends_with(".png"))
            .all(|f| seen.contains(f))
            && STAGES.iter().all(|k| checks[*k] == 128)
            && checks["matching_measured"] == 64
            && pids.len() == 112
            && checks["exact_resets"] == 624
            && seen.len() == 1472,
        "incomplete experiment",
    )?;
    Ok(json!({"checks":checks,"grid":common,"raw":results}))
}

fn regression() -> Result<()> {
    require(
        stats((1..=32).map(f64::from).collect())? == json!([32, 16., 31., 32.])
            && union(&[[0., 0., 3., 2.], [1., 1., 4., 3.]]) == 16.,
        "rank or overlap",
    )?;
    for phase in STAGES {
        let plan = schedule(phase);
        require(
            plan.iter().map(|p| p.3.len()).sum::<usize>() == 128,
            "coverage",
        )?;
        let mut groups = Groups::new();
        for (_, n, m, cells) in plan {
            if !n.ends_with("-control") {
                groups
                    .entry(format!("{n}-{m}"))
                    .or_default()
                    .extend(cells.iter().map(|c| json!(c)));
            }
        }
        coverage(phase, &groups)?;
        let (_, rows) = groups.pop_first().unwrap();
        groups.insert("290,311,875,1022".into(), rows);
        require(coverage(phase, &groups).is_err(), "invalid group")?;
    }
    let zero = json!({"schedstat":{"runtime_ns":0,"runqueue_wait_ns":0,"timeslices":0},"voluntary_ctxt_switches":0,"nonvoluntary_ctxt_switches":0});
    let miss = json!([35000001, 35000002, 35000003, 1, false]);
    let hit = json!([38000003, 38000004, 38000005, 1, true]);
    let row = json!({"index":0,"input_ns":35000000,"hover_ns":0,"sync_ns":35000001,"detected_ns":38000006,"reads":[miss,hit],"last_miss":miss,"first_hit":hit,"poll_count":2,"before":zero,"after":zero,"delta":zero});
    timeline(&row, "roi3")?;
    for (k, v) in [
        ("poll_count", json!(1)),
        ("last_miss", Value::Null),
        ("latency_ms", json!(1)),
        ("reads", json!([hit, miss])),
        ("detected_ns", json!(38000004)),
        ("sync_ns", json!(35000002)),
        ("first_hit", miss),
    ] {
        let mut bad = row.clone();
        bad[k] = v;
        require(timeline(&bad, "roi3").is_err(), "accepted invalid timeline")?;
    }
    Ok(())
}
#[test]
fn offline() {
    regression().unwrap();
}
fn emit(name: &str, data: &[u8]) {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    println!("RECORD {name} {} {}", data.len(), sha(data));
    for (index, chunk) in data.chunks(3072).enumerate() {
        let mut block = String::new();
        for part in chunk.chunks(3) {
            let mut bytes = [0u8; 4];
            bytes[1..1 + part.len()].copy_from_slice(part);
            let word = u32::from_be_bytes(bytes);
            for i in 0..4 {
                block.push(if i > part.len() {
                    '='
                } else {
                    ALPHABET[((word >> (18 - i * 6)) & 63) as usize] as char
                });
            }
        }
        println!("PART {name} {} {block}", index * 4096);
    }
}
fn main() -> Result<()> {
    regression()?;
    println!("Offline cost regression checks passed");
    if env::args_os().len() == 1 {
        return Ok(());
    }
    let output = env::args_os().any(|s| s == "--emit");
    let mut args = Flags::from_args(env::args_os().skip(1).filter(|s| s != "--emit"))?;
    let path = args.path("--zip")?;
    let digest = args.string("--sha")?;
    let head = args.string("--head")?;
    let run = args.string("--run")?;
    let attempt = args
        .optional_path("--attempt")
        .map_or_else(|| "1".to_owned(), |p| p.to_string_lossy().into_owned());
    let folder = args.path("--originals")?;
    args.finish()?;
    let mut z = Archive::open(&path, &digest)?;
    require(z.string("head.txt")?.trim() == head, "head")?;
    let identity = z.json("identity.json")?;
    let historical = originals(&folder, &identity)?;
    let (sources, builds) = sources(&mut z, &identity)?;
    let mut data = replay(&mut z, &head, &run, &attempt, &builds)?;
    let extra = json!({"head":head,"run":run,"attempt":attempt,"sha256":digest,"entries":z.0.len(),"sources":sources,"builds":builds,"frozen":identity,"historical":historical,"schedstats":z.string("schedstats.txt")?.trim(),"rustc":z.string("rustc.txt")?,"cpu":z.string("cpu.txt")?,"kernel":z.string("kernel.txt")?});
    data.as_object_mut().unwrap().extend(obj(&extra)?.clone());
    println!("Independent replay {}", data["checks"]);
    let buf = serde_json::to_vec(&data)?;
    fs::write("replay.json", &buf)?;
    if output {
        emit("replay.json", &buf);
        for n in VERSIONS {
            emit(
                &format!("{n}.png"),
                &z.bytes(&format!("timing/0/{n}-Engine/first-0.png"))?,
            );
        }
    }
    Ok(())
}
