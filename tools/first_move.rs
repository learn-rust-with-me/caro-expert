use crate::{
    Result,
    attribution::{Sampler, clock, sched_delta, snap_sched},
    file_sha,
    frame::{Frame, Grid},
    json_bytes, require,
    visual::{Palette, board, center, counts, matches, region},
    x11_capture::{App, Display, until, wait},
};
use serde_json::{Value, json};
use std::{collections::BTreeSet, fs, path::Path, thread::sleep, time::Duration};

pub const MODES: [&str; 2] = ["Engine", "TwoPlayers"];
pub type Cell = (usize, usize);
pub fn schedule<'a>(names: &[&'a str]) -> Vec<Vec<(&'a str, &'static str)>> {
    // Williams design balances both slots and adjacent ordered pairs.
    let n = names.len() * 2;
    (0..n)
        .map(|block| {
            (0..n)
                .map(|slot| {
                    let i = (block
                        + if slot % 2 == 1 {
                            slot.div_ceil(2)
                        } else {
                            n - slot / 2
                        })
                        % n;
                    (names[i / 2], MODES[i % 2])
                })
                .collect()
        })
        .collect()
}
pub fn balanced<T: Ord + Copy>(blocks: &[Vec<T>]) -> Result<()> {
    let n = blocks.len();
    require(n > 0 && blocks.iter().all(|b| b.len() == n), "block size")?;
    let set: BTreeSet<_> = blocks[0].iter().copied().collect();
    require(
        set.len() == n
            && (0..n).all(|i| {
                blocks[i].iter().copied().collect::<BTreeSet<_>>() == set
                    && blocks.iter().map(|b| b[i]).collect::<BTreeSet<_>>() == set
            }),
        "unbalanced order",
    )?;
    require(
        blocks
            .iter()
            .flat_map(|b| b.windows(2))
            .collect::<BTreeSet<_>>()
            .len()
            == n * (n - 1),
        "carryover imbalance",
    )
}
pub fn image(dir: &Path, name: &str, frame: &Frame) -> Result<Value> {
    let file = format!("{name}.png");
    let path = dir.join(&file);
    frame.save(&path)?;
    Ok(json!({"file":file,"sha256":file_sha(&path)?}))
}
pub fn stones(frame: &Frame, grid: Grid, pal: &Palette) -> Result<[Vec<Cell>; 2]> {
    let mut found = [vec![], vec![]];
    for r in 0..15 {
        for c in 0..15 {
            let visual_rect = region(grid, r, c);
            let crate::x11_capture::Rect(x, y, w, h) = visual_rect;
            let (x, y) = (usize::try_from(x)?, usize::try_from(y)?);
            let patch = frame.crop(x..x + w as usize, y..y + h as usize)?;
            for (side, color) in pal.marks.iter().enumerate() {
                if matches(&patch, *color) {
                    found[side].push((r, c));
                }
            }
        }
    }
    Ok(found)
}
pub struct First<'a> {
    pub app: App<'a>,
    pub out: &'a Path,
    pub grid: Grid,
    pub pal: Palette,
    pub empty: Frame,
    pub initial: Value,
    original: bool,
    manual: bool,
}
pub fn pause(ms: u64) {
    sleep(Duration::from_millis(ms))
}
impl<'a> First<'a> {
    pub fn start(
        display: &'a Display,
        binary: &Path,
        name: &str,
        mode: &str,
        out: &'a Path,
        trace: bool,
    ) -> Result<Self> {
        fs::create_dir_all(out)?;
        let strips = out.canonicalize()?.join("strips.bgra");
        let app = display.launch(
            binary,
            &out.join("stderr.txt"),
            None,
            trace.then_some(strips.as_path()),
        )?;
        app.resize(1200, 840)?;
        app.focus()?;
        app.pointer(1197, 837)?;
        pause(350);
        let original = name == "original";
        let pal = Palette::new(if original { "baseline" } else { "candidate" });
        let grid = wait("empty grid", 8, || Ok(app.pixels(None)?.grid(pal.grid)))?;
        let manual = mode == "TwoPlayers";
        if manual {
            for y in if original { [325, 416] } else { [340, 452] } {
                app.click(1012, y)?;
                pause(40);
            }
        }
        app.pointer(1197, 837)?;
        pause(250);
        let frame = app.pixels(None)?;
        require(
            (frame.width, frame.height) == (1200, 840)
                && frame.grid(pal.grid) == Some(grid)
                && counts(&frame, grid, &pal)? == [0, 0],
            "initial board",
        )?;
        require(original || frame.cyan(grid)? == 0, "empty cyan trace")?;
        Ok(Self {
            app,
            out,
            grid,
            pal,
            original,
            manual,
            empty: board(&frame, grid)?,
            initial: image(out, "initial", &frame)?,
        })
    }
    pub fn away(&self) -> Result<()> {
        self.app.pointer(1197, 837)
    }
    pub fn log_size(&self) -> Result<u64> {
        Ok(fs::metadata(self.out.join("stderr.txt"))?.len())
    }
    pub fn has(&self, (r, c): Cell, side: usize) -> Result<bool> {
        Ok(matches(
            &self.app.pixels(Some(region(self.grid, r, c)))?,
            self.pal.marks[side],
        ))
    }
    pub fn reset(&self, index: i32) -> Result<Value> {
        self.app.click(1134, 42)?;
        pause(40);
        self.away()?;
        let reset = wait("board reset", 5, || {
            let frame = self.app.pixels(None)?;
            let roi = board(&frame, self.grid)?;
            let valid = if self.original {
                frame.grid(self.pal.grid) == Some(self.grid)
                    && counts(&frame, self.grid, &self.pal)? == [0, 0]
            } else {
                roi == self.empty
            };
            Ok(valid.then_some(roi))
        })?;
        image(self.out, &format!("reset-{index}"), &reset)
    }
    fn move_once(
        &self,
        p: Cell,
        index: i32,
        phase: &str,
        sampler: &mut Option<Sampler>,
        rng: &mut crate::python_random::PythonRandom,
    ) -> Result<Value> {
        let rect = region(self.grid, p.0, p.1);
        let (x, y) = center(self.grid, p.0, p.1);
        self.app.pointer(x, y)?;
        let hover = clock();
        pause(35);
        require(
            !self.has(p, 0)? && !self.has(p, 1)?,
            "occupied before input",
        )?;
        let offset = self.log_size()?;
        let before = snap_sched(self.app.pid())?;
        let mut reads = Vec::new();
        let t = clock();
        self.app.tap(1)?;
        let sync = clock();
        if matches!(phase, "roi1" | "roi3") {
            loop {
                let start = clock();
                let roi = self.app.pixels(Some(rect))?;
                let end = clock();
                let hit = matches(&roi, self.pal.marks[0]);
                let tested = clock();
                reads.push(json!([start, end, tested, end - start, hit]));
                if hit {
                    break;
                }
                if tested - t > 5_000_000_000 {
                    fs::write(
                        self.out.join("timeout.json"),
                        json_bytes(&json!({"input_ns":t,"sync_ns":sync,"reads":reads}))?,
                    )?;
                    return Err("ROI timeout".into());
                }
                pause(if phase == "roi1" { 1 } else { 3 });
            }
        } else if let Some(s) = sampler {
            while !self.has(p, 0)? {
                require(clock() - t < 5_000_000_000, "profile timeout")?;
                s.sample("first_x", index as usize);
                require(s.error.is_none(), format!("{:?}", s.error))?;
                sleep(Duration::from_secs_f64(0.0006 * (1. + rng.random())));
            }
        } else {
            until("first X", 5, || self.has(p, 0))?
        }
        let detected = clock();
        let after = snap_sched(self.app.pid())?;
        let stop = self.log_size()?;
        self.away()?;
        let frame = image(self.out, &format!("first-{index}"), &self.app.pixels(None)?)?;
        let mut row = json!({"index":index,"position":p,"box":[rect.0,rect.1,rect.2,rect.3],"before":before,"after":after,"delta":sched_delta(&before,&after)?,
            "hover_ns":hover,"input_ns":t,"sync_ns":sync,"detected_ns":detected,"frame":frame,"log_offsets":[offset,stop]});
        for key in [
            "/schedstat/runtime_ns",
            "/schedstat/runqueue_wait_ns",
            "/schedstat/timeslices",
            "/voluntary_ctxt_switches",
            "/nonvoluntary_ctxt_switches",
        ] {
            require(
                row["delta"].pointer(key).is_some_and(Value::is_u64),
                "missing scheduler counter",
            )?;
        }
        if phase == "timing" {
            row["latency_ms"] = json!((detected - t) as f64 / 1e6);
        }
        if !reads.is_empty() {
            row["poll_count"] = json!(reads.len());
            row["first_hit"] = reads.last().unwrap().clone();
            row["last_miss"] = json!(reads.iter().rev().nth(1));
            row["reads"] = Value::Array(reads);
        }
        fs::write(
            self.out.join(format!("input-{index}.json")),
            json_bytes(&row)?,
        )?;
        if self.manual {
            require(
                stones(&self.app.pixels(None)?, self.grid, &self.pal)? == [vec![p], vec![]],
                "unexpected reply",
            )?;
            let (x, y) = center(self.grid, 0, 0);
            self.app.click(x, y)?;
            pause(40);
            self.away()?;
            until("manual O", 5, || self.has((0, 0), 1))?;
            require(
                stones(&self.app.pixels(None)?, self.grid, &self.pal)? == [vec![p], vec![(0, 0)]],
                "manual reply",
            )?;
        } else {
            until("automatic O", 12, || {
                Ok(counts(&self.app.pixels(None)?, self.grid, &self.pal)? == [1, 1])
            })?;
        }
        if index == -1 {
            row["reply"] = image(self.out, "mode-proof", &self.app.pixels(None)?)?;
        }
        row["reset"] = self.reset(index)?;
        Ok(row)
    }
}
#[allow(clippy::too_many_arguments)]
pub fn lane(
    display: &Display,
    binary: &Path,
    name: &str,
    mode: &str,
    phase: &str,
    block: usize,
    positions: &[Cell],
    out: &Path,
) -> Result<()> {
    let mut report = json!({"name":name,"mode":mode,"phase":phase,"block":block,"sha256":file_sha(binary)?,"rows":[],"status":"INCOMPLETE"});
    let path = out.join("lane.json");
    let mut rng = crate::python_random::PythonRandom::new(314159);
    let mut sampler = None;
    let s = First::start(display, binary, name, mode, out, false)?;
    let result = (|| -> Result<()> {
        report["initial"] = s.initial.clone();
        report["grid"] = json!([s.grid.0, s.grid.1, s.grid.2]);
        report["pid"] = json!(s.app.pid());
        report["warmup"] = s.move_once((7, 7), -1, "warmup", &mut sampler, &mut rng)?;
        if phase == "profile" {
            sampler = Some(Sampler::new(s.app.pid(), binary));
            require(
                sampler.as_ref().unwrap().attached,
                "failed to attach sampler",
            )?;
        }
        for (i, &p) in positions.iter().enumerate() {
            report["rows"].as_array_mut().unwrap().push(s.move_once(
                p,
                i as i32,
                phase,
                &mut sampler,
                &mut rng,
            )?);
            fs::write(&path, json_bytes(&report)?)?;
        }
        report["status"] = json!("COMPLETE");
        Ok(())
    })();
    if let Some(mut sampler) = sampler {
        sampler.close();
        let mut trace = sampler.evidence();
        trace.as_object_mut().unwrap().remove("status");
        report["trace"] = trace;
    }
    if let Err(e) = &result {
        report["error"] = json!(e.to_string());
        if let Ok(frame) = s.app.pixels(None) {
            let _ = image(out, "failure", &frame);
        }
    }
    drop(s);
    report["stderr_sha256"] = json!(file_sha(&out.join("stderr.txt"))?);
    fs::write(path, json_bytes(&report)?)?;
    result
}
