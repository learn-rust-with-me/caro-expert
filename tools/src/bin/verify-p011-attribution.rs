//! Validate the complete attribution journal without running a game.
#[path = "../../attribution_checks.rs"]
mod checks;
use caro_tools::{
    Flags, Result,
    attribution::{NAMES, pins, sched_delta},
    frame::{self, Frame},
    require, sha,
};
use checks::*;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    path::Path,
};
fn list(v: &Value) -> Result<&[Value]> {
    Ok(v.as_array().ok_or("list")?)
}
fn num(v: &Value) -> Result<u64> {
    Ok(v.as_u64().ok_or("integer")?)
}
fn read(path: &Path) -> Result<Value> {
    Ok(serde_json::from_slice(&fs::read(path)?)?)
}
fn png(d: &Path, v: &Value) -> Result<Frame> {
    let file = v["file"].as_str().ok_or("file")?;
    require(
        file.ends_with(".png") && !file.contains(['/', '\\', ':']),
        "unsafe file",
    )?;
    let data = fs::read(d.join(file))?;
    require(v["sha256"] == sha(&data), "PNG hash")?;
    let f = frame::png(&data)?;
    require(
        v.get("size").is_none() || v["size"] == json!([f.width, f.height]),
        "PNG size",
    )?;
    Ok(f)
}
fn pair(d: &Path, v: &Value, strict: bool) -> Result<(Frame, Frame)> {
    require(
        list(v)?.len() == 2 && v[0]["file"] != v[1]["file"],
        "restoration files",
    )?;
    let a = png(d, &v[0])?;
    let b = png(d, &v[1])?;
    require(!strict || a == b, "nonzero restoration")?;
    Ok((a, b))
}
fn trace(pr: &Value) -> Result<()> {
    let raw = list(&pr["raw"])?;
    require(
        matches!(
            pr["status"].as_str(),
            Some("COMPLETE" | "UNAVAILABLE_OR_PARTIAL")
        ) && (pr["status"] != "COMPLETE" || raw.len() == 480 && pr["error"].is_null()),
        "trace status",
    )?;
    let mut last = 0;
    let mut order = STAGES
        .into_iter()
        .zip(EVENTS)
        .flat_map(|(s, count)| (0..count).flat_map(move |i| [(s, i); 4]));
    for x in raw {
        let (s, i) = order.next().ok_or("too many samples")?;
        let ip = num(&x["ip"])?;
        let t = num(&x["monotonic_ns"])?;
        require(
            x["stage"] == s && x["event"] == i && ip > 0 && t > last,
            "sample order",
        )?;
        last = t;
        if x["elf_address"].is_null() {
            continue;
        }
        let mut found = 0;
        for m in list(&pr["mappings"])? {
            let start = num(&m[0])?;
            if start <= ip && ip < num(&m[1])? && m[3] == x["mapping"] {
                found += 1;
                require(
                    (ip - start)
                        .checked_add(num(&m[2])?)
                        .and_then(|addr| addr.checked_add_signed(pr["elf_load_delta"].as_i64()?))
                        == Some(num(&x["elf_address"])?),
                    "incorrect ELF address",
                )?;
            }
        }
        require(found == 1, "executable map")?;
    }
    Ok(())
}
fn hover(d: &Path, s: &Value, label: &str, strict: bool) -> Result<Value> {
    let (a, b) = pair(d, &s["restoration_files"], strict)?;
    let diff = delta(&a, &b)?;
    let active = png(d, &s["active_file"])?;
    let occupied = label == "occupied_hover";
    require(
        s["strict_required"] == strict
            && s["restoration"]["changed_pixels"] == diff["changed_pixels"]
            && s["restoration_status"]
                == if a == b {
                    "EXACT"
                } else {
                    "REFERENCE_DIFFERENCE_OBSERVED"
                },
        "restoration",
    )?;
    require(
        s["changed_board"]["changed_pixels"] == delta(&a, &active)?["changed_pixels"]
            && (active == a) == occupied,
        "active hover",
    )?;
    let l = &s["leave"];
    require(
        l == &read(&d.join(format!("{label}-leave.json")))? && l["restoration"] == s["restoration"],
        "leave journal",
    )?;
    let initial = png(d, &l["initial_file"])?;
    let reads = num(&l["reads"])?;
    require(
        l["at_120ms_delta"]["changed_pixels"] == delta(&a, &initial)?["changed_pixels"]
            && (reads == 1 && initial == b || reads > 1 && !occupied && initial == active)
            && (occupied || active != b),
        "skipped first change",
    )?;
    Ok(diff["changed_pixels"].clone())
}
fn panel(d: &Path, s: &Value, n: &str) -> Result<()> {
    pair(d, &s["board_files"], true)?;
    let edits = list(&s["edits"])?;
    require(
        edits.len() == 12
            && s["board_changed_pixels"] == 0
            && s["edits"] == read(&d.join("panel-events.json"))?,
        "panel journal",
    )?;
    for (i, e) in edits.iter().enumerate() {
        let (k, p, t) = if i % 2 == 0 {
            ("1", "empty", "typed")
        } else {
            ("BackSpace", "typed", "empty")
        };
        require(
            e["index"] == i && e["key"] == k && e["observed"] == t && num(&e["polls"])? != 0,
            "key sequence",
        )?;
        for side in ["before", "after"] {
            require(
                e[side]["file"] == format!("panel-{i:02}-{side}.png"),
                "field filename",
            )?;
        }
        let a = png(d, &e["before"])?;
        let b = png(d, &e["after"])?;
        require(
            field(&a, n)? == p
                && field(&b, n)? == t
                && e["delta"]["changed_pixels"] == delta(&a, &b)?["changed_pixels"],
            "field transition",
        )?;
    }
    Ok(())
}
fn main() -> Result<()> {
    if env::args().nth(1).as_deref() == Some("--self-test") {
        regression()?;
        require(
            trace(&json!({"status":"COMPLETE","raw":[]})).is_err(),
            "partial accepted",
        )?;
        println!("Attribution checks passed");
        return Ok(());
    }
    let root = env::args().nth(1).ok_or("root")?;
    let root = Path::new(&root);
    let mut args = Flags::from_args(env::args_os().skip(2))?;
    let r = read(&root.join("report.json"))?;
    for k in ["head", "run", "attempt"] {
        require(r[k] == args.string(&format!("--{k}"))?, "run")?;
    }
    args.finish()?;
    require(
        r["schema"] == 3
            && r["status"] == "DIAGNOSTIC_OBSERVATION_COMPLETE"
            && r["scope"] == "DIAGNOSTIC_ONLY"
            && r["performance_acceptance"] == "NOT_RUN"
            && r["physical_uat"] == "NOT_RUN",
        "scope",
    )?;
    let pins = pins();
    let seq = fixture()?;
    require(
        r["pins"].as_object().ok_or("pins")?.len() == 3
            && NAMES
                .iter()
                .all(|n| r["pins"][*n]["binary_sha256"] == pins[*n]["binary_sha256"])
            && r["fixture"] == json!(seq),
        "pins or fixture",
    )?;
    let mut captures = 0;
    let mut restores = 0;
    let mut refs = vec![];
    let mut profiles = vec![];
    let mut measurements: BTreeMap<_, Vec<Value>> = BTreeMap::new();
    let mut positions = BTreeSet::new();
    for (kind, orders) in [
        ("first_move", &ORDERS[..]),
        ("dense", &DENSE[..]),
        ("profile", &DENSE[..]),
    ] {
        let entries = list(&r[kind])?;
        require(entries.len() == orders.len() * 3, "lane count")?;
        for (j, e) in entries.iter().enumerate() {
            let b = j / 3;
            let n = orders[b][j % 3];
            let strict = n != "original";
            require(e["name"] == n && e["block"] == b, "lane order")?;
            let d = root
                .join(kind.replace('_', "-"))
                .join(b.to_string())
                .join(n);
            let pin = &pins[n]["binary_sha256"];
            if kind == "first_move" {
                require(
                    e["binary_sha256"] == *pin
                        && list(&e["raw"])?.len() == 5
                        && e["warmup_excluded"] == 1
                        && list(&e["captures"])?.len() == 3,
                    "first move",
                )?;
                for c in list(&e["captures"])? {
                    png(&d, c)?;
                    captures += 1;
                }
                if strict {
                    let z = &e["hover_restore_evidence"];
                    require(
                        z["changed_pixels"] == 0 && z["max_channel_delta"] == 0,
                        "hover",
                    )?;
                    pair(
                        &d,
                        &json!(
                            ["before", "after"]
                                .map(|k| json!({"file":z[k],"sha256":z[format!("{k}_sha256")]}))
                        ),
                        true,
                    )?;
                    restores += 1;
                }
                for (i, x) in list(&e["raw"])?.iter().enumerate() {
                    let p = (num(&x["row"])?, num(&x["col"])?);
                    let (row, col) = caro_tools::visual::POSITIONS[b * 5 + i];
                    require(p == ((row + 1) as u64, (col + 1) as u64), "position")?;
                    positions.insert(p);
                    measurements
                        .entry((n, kind))
                        .or_default()
                        .push(x["click_to_x11_visible_ms"].clone());
                }
                continue;
            }
            let raw = fs::read(d.join("lane.json"))?;
            require(e["lane_sha256"] == sha(&raw), "lane hash")?;
            let l: Value = serde_json::from_slice(&raw)?;
            let profile = kind == "profile";
            require(
                l["status"] == "OBSERVATION_COMPLETE"
                    && l["binary_sha256"] == *pin
                    && l["mode"] == if profile { "intrusive" } else { "untraced" }
                    && list(&l["captures"])?.len() == 2
                    && list(&l["stages"])?.len() == 6,
                "dense identity",
            )?;
            png(&d, &l["mode_capture"])?;
            captures += 1;
            for c in list(&l["captures"])? {
                png(&d, c)?;
                captures += 1;
            }
            for (i, s) in list(&l["stages"])?.iter().enumerate() {
                let label = STAGES[i];
                require(
                    s["stage"] == label
                        && s["events"] == EVENTS[i]
                        && num(&s["wall_window_ns"])? != 0
                        && s["sched_delta"] == sched_delta(&s["sched_before"], &s["sched_after"])?,
                    "stage or counters",
                )?;
                match label {
                    "populate_64" => require(
                        s["positions"] == json!(&seq[..64]) && s["stone_count_after"] == 64,
                        "64 positions",
                    )?,
                    "dense_moves" => require(
                        s["positions"] == json!(&seq[64..]) && s["stone_count_after"] == 72,
                        "72 positions",
                    )?,
                    "panel_edit" => panel(&d, s, n)?,
                    _ => {
                        let count = hover(&d, s, label, strict)?;
                        if strict {
                            restores += 1;
                        } else {
                            refs.push(
                                json!({"kind":kind,"block":b,"stage":label,"changed_pixels":count}),
                            );
                        }
                    }
                }
                let values = s
                    .get("latency_ms")
                    .map(list)
                    .transpose()?
                    .unwrap_or_default();
                require(
                    values.len() == if profile { 0 } else { [12, 64, 12, 0, 8, 0][i] },
                    "mixed timings",
                )?;
                if !values.is_empty() {
                    measurements
                        .entry((n, label))
                        .or_default()
                        .extend_from_slice(values);
                }
            }
            if profile {
                let pr = &l["profile"];
                trace(pr)?;
                profiles.push(json!({"name":n,"block":b,"status":pr["status"],"samples":list(&pr["raw"])?.len(),"error":pr["error"]}));
            }
        }
    }
    let mut first = json!({});
    let mut dense = json!({});
    for ((n, label), values) in measurements {
        if label == "first_move" {
            first[n] = latency(&values)?;
        } else {
            dense[n][label] = latency(&values)?;
        }
    }
    require(
        positions.len() == 30 && r["first_move_summary"] == first,
        "summary",
    )?;
    println!(
        "{:#}",
        json!({"scope":"DIAGNOSTIC_ONLY","first_move":first,"dense_untraced":dense,"verified_captures":captures,"verified_required_restoration_pairs":restores,"reference_restoration":refs,"profile_status":profiles,"performance_acceptance":"NOT_RUN","physical_uat":"NOT_RUN"})
    );
    Ok(())
}
