//! Parent-only profiling of frozen X11 game builds.
#[path = "../../attribution_checks.rs"]
mod checks;
use caro_tools::{
    Result,
    attribution::*,
    file_sha,
    first_move::{Cell, image, pause, stones},
    frame::{Frame, Grid},
    json_bytes,
    python_random::PythonRandom,
    require,
    visual::{self, POSITIONS, Palette, board, center, matches, region},
    x11_capture::{App, Display, Rect, until, wait},
};
use checks::*;
use serde_json::{Value, json};
use std::{
    env, fs,
    path::Path,
    thread,
    time::{Duration, Instant},
};

fn save(path: &Path, v: &Value) -> Result<()> {
    fs::write(path, json_bytes(v)?)?;
    Ok(())
}
fn poll(
    mut read: impl FnMut() -> Result<Frame>,
    mut done: impl FnMut(&Frame) -> Result<bool>,
    timeout: u64,
) -> Result<(Frame, usize)> {
    let start = Instant::now();
    let mut reads = 0;
    loop {
        let f = read()?;
        reads += 1;
        if done(&f)? || start.elapsed() >= Duration::from_secs(timeout) {
            return Ok((f, reads));
        }
        pause(10);
    }
}
fn poll_test() -> Result<()> {
    let mut blank = Frame {
        width: 152,
        height: 24,
        pixels: vec![[0; 3]; 152 * 24],
    };
    let mut residue = blank.clone();
    residue.pixels[0] = [1; 3];
    let mut active = blank.clone();
    active.pixels[0..40].fill([1; 3]);
    for first in [&residue, &blank] {
        let mut frames = [&active, &active, first, &blank].into_iter();
        require(
            poll(
                || Ok(frames.next().unwrap().clone()),
                |f| Ok(f != &active),
                5,
            )? == (first.clone(), 3),
            "skipped changed frame",
        )?;
    }
    require(
        poll(|| Ok(active.clone()), |f| Ok(f != &active), 0)? == (active.clone(), 1),
        "timeout",
    )?;
    blank.pixels[8..14].fill([1; 3]);
    let mut frames = [&active, &active, &blank].into_iter();
    require(
        poll(
            || Ok(frames.next().unwrap().clone()),
            |f| Ok(field(f, "cache")? == "typed"),
            5,
        )? == (blank.clone(), 3),
        "stale field",
    )
}
struct Session<'a> {
    sampler: Option<Sampler>,
    app: App<'a>,
    name: &'a str,
    dir: &'a Path,
    pal: Palette,
    grid: Grid,
    rng: PythonRandom,
}
impl Session<'_> {
    fn observe(&mut self, label: &str, i: usize) {
        if let Some(s) = &mut self.sampler {
            for _ in 0..4 {
                thread::sleep(Duration::from_secs_f64(0.001 + self.rng.random() * 0.003));
                s.sample(label, i);
            }
        }
    }
    fn timing(&self, start: Instant, list: &mut Vec<f64>) {
        if self.sampler.is_none() {
            list.push((start.elapsed().as_secs_f64() * 1e7).round_ties_even() / 1e4);
        }
    }
    fn check(&self, seq: &[Cell]) -> Result<()> {
        let mut found = stones(&self.app.pixels(None)?, self.grid, &self.pal)?;
        for (i, v) in found.iter_mut().enumerate() {
            let mut expected: Vec<_> = seq.iter().skip(i).step_by(2).copied().collect();
            expected.sort();
            require(*v == expected, "wrong board or mode")?;
        }
        Ok(())
    }
    fn capture(&self, label: &str) -> Result<Value> {
        let mut shot = image(self.dir, label, &self.app.pixels(None)?)?;
        shot["size"] = json!([1408, 1056]);
        Ok(shot)
    }
    fn moves(&mut self, label: &str, seq: &[Cell], offset: usize) -> Result<Value> {
        let mut times = vec![];
        for (i, &(r, c)) in seq.iter().enumerate() {
            let rect = region(self.grid, r, c);
            let tile = self.app.pixels(Some(rect))?;
            require(
                !self.pal.marks.iter().any(|&k| matches(&tile, k)),
                "preoccupied",
            )?;
            let (x, y) = center(self.grid, r, c);
            self.app.pointer(x, y)?;
            pause(35);
            let t = Instant::now();
            self.app.button(1, true)?;
            self.app.button(1, false)?;
            self.observe(label, i);
            until("visible mark", 5, || {
                Ok(matches(
                    &self.app.pixels(Some(rect))?,
                    self.pal.marks[(offset + i) % 2],
                ))
            })?;
            self.timing(t, &mut times);
            self.app.pointer(1405, 1053)?;
            pause(50);
        }
        Ok(
            json!({"events":seq.len(),"positions":seq,"latency_ms":times,"stone_count_after":offset+seq.len()}),
        )
    }
    fn hover(&mut self, label: &str) -> Result<Value> {
        let occupied = label == "occupied_hover";
        self.app.pointer(1405, 1053)?;
        pause(120);
        let before = self.app.pixels(None)?;
        let roi = board(&before, self.grid)?;
        let mut times = vec![];
        for i in 0..12 {
            let (r, c) = if occupied { (0, i % 2) } else { (7, 7 + i % 2) };
            let rect = region(self.grid, r, c);
            let patch = self.app.pixels(Some(rect))?;
            let t = Instant::now();
            let (x, y) = center(self.grid, r, c);
            self.app.pointer(x, y)?;
            self.observe(label, i);
            if occupied {
                pause(50)
            } else {
                until("hover", 5, || Ok(self.app.pixels(Some(rect))? != patch))?;
                self.timing(t, &mut times);
            }
        }
        pause(120);
        let active = self.app.pixels(None)?;
        let active_roi = board(&active, self.grid)?;
        self.app.pointer(1405, 1053)?;
        pause(120);
        let read = || board(&self.app.pixels(None)?, self.grid);
        let initial = read()?;
        let mut first = Some(initial.clone());
        let (after, reads) = poll(
            || first.take().map_or_else(read, Ok),
            |f| Ok(occupied || f != &active_roi),
            5,
        )?;
        let restore = delta(&roi, &after)?;
        let shot = |k: &str, img: &Frame| image(self.dir, &format!("{label}-{k}"), img);
        let leave = json!({"reads":reads,"at_120ms_delta":delta(&roi,&initial)?,"initial_file":shot("at-120ms",&initial)?,"restoration":restore});
        save(&self.dir.join(format!("{label}-leave.json")), &leave)?;
        let strict = self.name != "original";
        let result = json!({"events":12,"leave":leave,"latency_ms":times,"changed_frame":delta(&before,&active)?,"changed_board":delta(&roi,&active_roi)?,
 "active_file":shot("active",&active_roi)?,"restoration":restore,"strict_required":strict,"restoration_status":if roi==after{"EXACT"}else{"REFERENCE_DIFFERENCE_OBSERVED"},
 "restoration_files":[shot("before",&roi)?,shot("after",&after)?]});
        require(
            (roi == active_roi) == occupied
                && (occupied || after != active_roi)
                && (!strict || roi == after),
            "hover restoration",
        )?;
        Ok(result)
    }
    fn panel(&mut self) -> Result<Value> {
        let (x, y) = if self.name == "original" {
            (1210, 395)
        } else {
            (1180, 426)
        };
        self.app.focus()?;
        self.app.click(x, y)?;
        pause(190);
        let before = self.app.pixels(None)?;
        let roi = board(&before, self.grid)?;
        let rect = Rect(x - 97, y - 12, 152, 24);
        let mut edits = json!([]);
        let journal = self.dir.join("panel-events.json");
        for i in 0..12 {
            let (key, sym, prior, target) = if i % 2 == 0 {
                ("1", 49, "empty", "typed")
            } else {
                ("BackSpace", 0xff08, "typed", "empty")
            };
            let b = self.app.pixels(Some(rect))?;
            let mut event = json!({"index":i,"key":key,"before":image(self.dir,&format!("panel-{i:02}-before"),&b)?});
            event["before"]["size"] = json!([152, 24]);
            edits.as_array_mut().unwrap().push(event);
            save(&journal, &edits)?;
            require(field(&b, self.name)? == prior, "field state")?;
            self.app.key(sym)?;
            self.observe("panel_edit", i);
            pause(120);
            let (a, n) = poll(
                || self.app.pixels(Some(rect)),
                |f| Ok(field(f, self.name)? == target),
                5,
            )?;
            edits[i]["after"] = image(self.dir, &format!("panel-{i:02}-after"), &a)?;
            edits[i]["after"]["size"] = json!([152, 24]);
            edits[i]["polls"] = json!(n);
            edits[i]["delta"] = delta(&b, &a)?;
            edits[i]["observed"] = json!(field(&a, self.name)?);
            save(&journal, &edits)?;
            require(edits[i]["observed"] == target && a != b, "key transition")?;
        }
        let after = self.app.pixels(None)?;
        let restored = board(&after, self.grid)?;
        let files = [
            image(self.dir, "panel-board-before", &roi)?,
            image(self.dir, "panel-board-after", &restored)?,
        ];
        require(roi == restored, "panel changed board")?;
        Ok(
            json!({"events":12,"edits":edits,"changed_frame":delta(&before,&after)?,"board_changed_pixels":0,"board_files":files,"latency_status":"NOT_MEASURED: caret and bounded polling"}),
        )
    }
}

fn dense(display: &Display, binary: &Path, name: &str, dir: &Path, profile: bool) -> Result<Value> {
    let mut l = json!({"name":name,"binary_sha256":file_sha(binary)?,"mode":if profile{"intrusive"}else{"untraced"},"stages":[],"captures":[],"status":"INCOMPLETE"});
    let file = dir.join("lane.json");
    save(&file, &l)?;
    let app = display.launch(
        binary,
        &dir.join("stderr.txt"),
        Some(&dir.join("stdout.txt")),
        None,
    )?;
    app.resize(1408, 1056)?;
    app.focus()?;
    app.pointer(1405, 1053)?;
    pause(350);
    let pal = Palette::new(if name == "original" {
        "baseline"
    } else {
        "candidate"
    });
    let grid = wait("grid", 8, || Ok(app.pixels(None)?.grid(pal.grid)))?;
    for y in if name == "original" {
        [325, 416]
    } else {
        [340, 452]
    } {
        app.click(1220, y)?;
        pause(40);
    }
    app.pointer(1405, 1053)?;
    pause(250);
    let mut s = Session {
        app,
        name,
        dir,
        pal,
        grid,
        rng: PythonRandom::new(314159),
        sampler: None,
    };
    s.check(&[])?;
    l["mode_capture"] = s.capture("mode-empty")?;
    let seq = fixture()?;
    let pid = s.app.pid();
    if profile {
        s.sampler = Some(Sampler::new(pid, binary));
    }
    let result = (|| -> Result<()> {
        let mut placed = 0;
        for (label, events) in STAGES.into_iter().zip(EVENTS) {
            let pre = snap_sched(pid)?;
            let start = clock();
            let mut r = match label {
                "populate_64" => {
                    placed = 64;
                    s.moves(label, &seq[..64], 0)?
                }
                "dense_moves" => {
                    placed = 72;
                    s.moves(label, &seq[64..], 64)?
                }
                "panel_edit" => s.panel()?,
                _ => s.hover(label)?,
            };
            s.check(&seq[..placed])?;
            require(r["events"] == events, "wrong stage count")?;
            let post = snap_sched(pid)?;
            r["wall_window_ns"] = json!(clock() - start);
            r["stage"] = json!(label);
            r["sched_delta"] = sched_delta(&pre, &post)?;
            r["sched_before"] = pre;
            r["sched_after"] = post;
            l["stages"].as_array_mut().unwrap().push(r);
            if matches!(label, "populate_64" | "dense_moves") {
                l["captures"]
                    .as_array_mut()
                    .unwrap()
                    .push(s.capture(&format!("dense-{placed}"))?);
            }
            save(&file, &l)?;
        }
        l["status"] = json!("OBSERVATION_COMPLETE");
        Ok(())
    })();
    if let Some(trace) = &mut s.sampler {
        trace.close();
        l["profile"] = trace.evidence();
    }
    if let Err(e) = &result {
        l["error"] = json!(e.to_string());
    }
    save(&file, &l)?;
    result?;
    Ok(l)
}

fn main() -> Result<()> {
    regression()?;
    poll_test()?;
    if env::args().any(|s| s == "--self-test") {
        println!("Attribution regressions passed");
        return Ok(());
    }
    let mut args = caro_tools::Flags::parse()?;
    let archives = args.path("--archives")?;
    let out = args.path("--out")?;
    args.finish()?;
    fs::create_dir_all(&out)?;
    let bins = out
        .parent()
        .ok_or("output parent")?
        .join("p011-pinned-executables");
    let file = out.join("report.json");
    let mut report = json!({"schema":3,"head":env::var("GITHUB_SHA")?,"run":env::var("GITHUB_RUN_ID")?,"attempt":env::var("GITHUB_RUN_ATTEMPT")?,"scope":"DIAGNOSTIC_ONLY","physical_uat":"NOT_RUN","performance_acceptance":"NOT_RUN","status":"INCOMPLETE","timing_schedule":ORDERS,"dense_schedule":DENSE,"profile_schedule":DENSE,"unavailable":{"damage_region_actual":"UNAVAILABLE: no renderer damage counter in pinned executable",
               "cache_hits_misses":"UNAVAILABLE: no hit/miss counter in pinned executable",
               "cache_invalidation_duration":"UNAVAILABLE: no timed cache counter in pinned executable",
               "clip_mask_exact_duration":"UNAVAILABLE: IP observations are not duration",
               "mark_raster_exact_duration":"UNAVAILABLE: IP observations are not duration"},"fixture":fixture()?,"first_move":[],"dense":[],"profile":[]});
    save(&file, &report)?;
    let result = (|| -> Result<()> {
        report["pins"] = binaries(&archives, &bins)?;
        let display = Display::connect()?;
        for (kind, orders) in [
            ("first_move", &ORDERS[..]),
            ("dense", &DENSE[..]),
            ("profile", &DENSE[..]),
        ] {
            for (b, row) in orders.iter().enumerate() {
                for &n in row {
                    let path = format!("{}/{b}/{n}", kind.replace('_', "-"));
                    let d = out.join(&path);
                    fs::create_dir_all(&d)?;
                    println!("{path}");
                    let mut lane = if kind == "first_move" {
                        visual::run_lane_sizes(
                            &display,
                            if n == "original" {
                                "baseline"
                            } else {
                                "candidate"
                            },
                            &bins.join(n),
                            &d,
                            0,
                            &POSITIONS[b * 5..b * 5 + 5],
                            n != "original",
                            &[(1200, 840)],
                        )?
                    } else {
                        let l = dense(&display, &bins.join(n), n, &d, kind == "profile")?;
                        json!({"lane_sha256":file_sha(&d.join("lane.json"))?,"status":l["status"],"profiler":l["profile"]["status"].as_str().unwrap_or("NOT_USED")})
                    };
                    lane["block"] = json!(b);
                    lane["name"] = json!(n);
                    lane["path"] = json!(path);
                    report[kind].as_array_mut().unwrap().push(lane);
                    save(&file, &report)?;
                }
            }
        }
        for n in NAMES {
            let rows: Vec<_> = report["first_move"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|l| l["name"] == n)
                .flat_map(|l| l["raw"].as_array().unwrap())
                .collect();
            require(
                rows.len() == 30
                    && rows
                        .iter()
                        .zip(POSITIONS)
                        .all(|(p, (r, c))| p["row"] == r + 1 && p["col"] == c + 1),
                "position pairing",
            )?;
            let values = rows
                .iter()
                .map(|p| p["click_to_x11_visible_ms"].clone())
                .collect::<Vec<_>>();
            report["first_move_summary"][n] = latency(&values)?;
        }
        report["status"] = json!("DIAGNOSTIC_OBSERVATION_COMPLETE");
        Ok(())
    })();
    if let Err(e) = &result {
        report["error"] = json!(e.to_string());
    }
    save(&file, &report)?;
    result
}
#[test]
fn first_change() {
    poll_test().unwrap()
}
