use crate::{
    Result, file_sha,
    frame::{self, Frame, Grid, Rgb},
    json_bytes, require,
    x11_capture::{App, Display, Rect, until, wait},
};
use serde_json::{Value, json};
use std::{
    env, fs,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

pub const BASELINE_SHA: &str = "9076c35a6dd1a23b60e25b131297bc6489b22aaa217f8004dd1f5b3a97b1222a";
pub const SIZES: [(u16, u16); 3] = [(1200, 840), (900, 620), (1408, 1056)];
pub const POSITIONS: [(usize, usize); 30] = [
    (7, 7),
    (6, 6),
    (8, 8),
    (6, 8),
    (8, 6),
    (5, 7),
    (7, 5),
    (9, 7),
    (7, 9),
    (5, 5),
    (9, 9),
    (5, 9),
    (9, 5),
    (4, 7),
    (7, 4),
    (10, 7),
    (7, 10),
    (4, 4),
    (10, 10),
    (4, 10),
    (10, 4),
    (3, 7),
    (7, 3),
    (11, 7),
    (7, 11),
    (3, 3),
    (11, 11),
    (3, 11),
    (11, 3),
    (7, 8),
];

pub struct Palette {
    pub grid: Rgb,
    pub marks: [Rgb; 2],
}

impl Palette {
    pub fn new(variant: &str) -> Self {
        if variant == "baseline" {
            Self {
                grid: frame::BASELINE,
                marks: [[101, 193, 255], [255, 178, 108]],
            }
        } else {
            Self {
                grid: frame::CANDIDATE,
                marks: [[65, 233, 255], [255, 126, 236]],
            }
        }
    }
}

pub fn center(Grid(x, y, span): Grid, row: usize, col: usize) -> (i16, i16) {
    let cell = span / 15.0;
    (
        (x as f64 + (col as f64 + 0.5) * cell).round_ties_even() as i16,
        (y as f64 + (row as f64 + 0.5) * cell).round_ties_even() as i16,
    )
}

pub fn region(grid: Grid, row: usize, col: usize) -> Rect {
    let (x, y) = center(grid, row, col);
    let radius = 3.max((grid.2 / 15.0 * 0.31).round_ties_even() as i16);
    Rect(
        x - radius,
        y - radius,
        (2 * radius + 1) as u16,
        (2 * radius + 1) as u16,
    )
}

fn patch(frame: &Frame, Rect(x, y, w, h): Rect) -> Result<Frame> {
    let (x, y) = (usize::try_from(x)?, usize::try_from(y)?);
    frame.crop(x..x + usize::from(w), y..y + usize::from(h))
}

pub fn matches(frame: &Frame, color: Rgb) -> bool {
    let r = 2.max((frame.width.min(frame.height) as f64 * 0.14).round_ties_even() as usize);
    let (x, y) = (frame.width / 2, frame.height / 2);
    frame
        .pixels
        .chunks_exact(frame.width)
        .enumerate()
        .flat_map(|(row, line)| {
            line.iter()
                .enumerate()
                .map(move |(col, mark)| (row, col, mark))
        })
        .filter(|&(row, col, mark)| *mark == color && (row.abs_diff(y) > r || col.abs_diff(x) > r))
        .take(5)
        .count()
        == 5
}

pub fn counts(frame: &Frame, grid: Grid, palette: &Palette) -> Result<[usize; 2]> {
    let mut counts = [0, 0];
    for row in 0..15 {
        for col in 0..15 {
            let tile = patch(frame, region(grid, row, col))?;
            for (side, color) in palette.marks.into_iter().enumerate() {
                counts[side] += usize::from(matches(&tile, color));
            }
        }
    }
    Ok(counts)
}

pub fn board(frame: &Frame, grid: Grid) -> Result<Frame> {
    let (x, y) = frame.roi(grid)?;
    frame.crop(x, y)
}

pub fn stats(mut values: Vec<f64>) -> Value {
    values.sort_by(f64::total_cmp);
    let n = values.len();
    let rounded = |p: usize| {
        format!("{:.3}", values[(p * n).div_ceil(100) - 1])
            .parse::<f64>()
            .unwrap()
    };
    json!({"count":n,"p50_ms":rounded(50),"p95_ms":rounded(95),"p99_ms":rounded(99),"max_ms":rounded(100)})
}

fn park(app: &App<'_>, w: u16, h: u16) -> Result<()> {
    app.pointer(w as i16 - 3, h as i16 - 3)
}

#[derive(Default)]
struct Lane {
    raw: Vec<Value>,
    read_ms: Vec<f64>,
    captures: Vec<Value>,
    empty_checks: usize,
    strict_checks: usize,
    restore: Value,
}

struct Setup<'a> {
    app: &'a App<'a>,
    prefix: &'a Path,
    strict: bool,
    palette: Palette,
}

impl Setup<'_> {
    fn image_path(&self, label: &str) -> PathBuf {
        self.prefix.with_file_name(format!(
            "{}-{label}.png",
            self.prefix.file_name().unwrap().to_string_lossy()
        ))
    }

    fn resize(&self, lane: &mut Lane, w: u16, h: u16) -> Result<Grid> {
        self.app.resize(w, h)?;
        park(self.app, w, h)?;
        thread::sleep(Duration::from_millis(250));
        let grid = wait("square rendered grid without cyan residual", 8, || {
            let img = self.app.pixels(None)?;
            let Some(grid) = img.grid(self.palette.grid) else {
                return Ok(None);
            };
            if self.strict && img.cyan(grid)? != 0 {
                return Ok(None);
            }
            Ok(Some(grid))
        })?;
        lane.strict_checks += usize::from(self.strict);
        Ok(grid)
    }

    fn check_empty(&self, lane: &mut Lane, grid: Grid, label: &str) -> Result<()> {
        until(label, 8, || {
            let image = self.app.pixels(None)?;
            let Some(observed) = image.grid(self.palette.grid) else {
                return Ok(false);
            };
            Ok(observed.0.abs_diff(grid.0) <= 1
                && observed.1.abs_diff(grid.1) <= 1
                && (observed.2 - grid.2).abs() <= 1.0
                && counts(&image, grid, &self.palette)? == [0, 0]
                && (!self.strict || image.cyan(grid)? == 0))
        })?;
        lane.empty_checks += 1;
        lane.strict_checks += usize::from(self.strict);
        Ok(())
    }

    fn capture(
        &self,
        lane: &mut Lane,
        label: &str,
        w: u16,
        h: u16,
        grid: Grid,
        extra: Option<[usize; 2]>,
    ) -> Result<()> {
        let path = self.image_path(label);
        let image = self.app.pixels(None)?;
        image.save(&path)?;
        if self.strict && label.ends_with("-empty") {
            require(
                image.cyan(grid)? == 0,
                "captured empty board has cyan residual",
            )?;
        }
        let mut entry = json!({"size":[w,h],"grid":[grid.0,grid.1,grid.2],
            "file":path.file_name().unwrap().to_string_lossy(),"sha256":file_sha(&path)?});
        if let Some([x, o]) = extra {
            entry["counts"] = json!({"x":x,"o":o});
        }
        lane.captures.push(entry);
        Ok(())
    }

    fn hover(&self, lane: &mut Lane, grid: Grid, w: u16, h: u16) -> Result<()> {
        let before = if self.strict {
            Some(board(&self.app.pixels(None)?, grid)?)
        } else {
            None
        };
        let (b0, b1) = (region(grid, 7, 7), region(grid, 7, 8));
        let (initial0, initial1) = (self.app.pixels(Some(b0))?, self.app.pixels(Some(b1))?);
        let (x, y) = center(grid, 7, 7);
        self.app.pointer(x, y)?;
        until("hover enter", 8, || {
            Ok(self.app.pixels(Some(b0))? != initial0)
        })?;
        let (x, y) = center(grid, 7, 8);
        self.app.pointer(x, y)?;
        until("adjacent hover redraw", 8, || {
            Ok(self.app.pixels(Some(b0))? == initial0 && self.app.pixels(Some(b1))? != initial1)
        })?;
        park(self.app, w, h)?;
        until("hover leave", 8, || {
            Ok(self.app.pixels(Some(b1))? == initial1)
        })?;
        self.check_empty(lane, grid, "full empty grid intact after hover leave")?;
        if let Some(before) = before {
            let before_path = self.image_path("hover-before");
            let after_path = self.image_path("hover-after");
            before.save(&before_path)?;
            let restored = until("whole board pixels restored after hover leave", 8, || {
                Ok(board(&self.app.pixels(None)?, grid)? == before)
            });
            let after = board(&self.app.pixels(None)?, grid)?;
            after.save(&after_path)?;
            let (mut changed, mut max) = (0, 0);
            for (a, b) in before.pixels.iter().zip(&after.pixels) {
                let delta = a.iter().zip(b).map(|(&u, &v)| u.abs_diff(v)).max().unwrap();
                changed += usize::from(delta > 0);
                max = max.max(delta);
            }
            lane.restore = json!({"before":before_path.file_name().unwrap().to_string_lossy(),"after":after_path.file_name().unwrap().to_string_lossy(),
                "before_sha256":file_sha(&before_path)?,"after_sha256":file_sha(&after_path)?,"changed_pixels":changed,"max_channel_delta":max});
            restored?;
            require(
                changed == 0 && max == 0,
                "full-board restoration snapshot mismatch",
            )?;
        }
        Ok(())
    }

    fn observe(
        &self,
        lane: &mut Lane,
        positions: &[(usize, usize)],
        sizes: &[(u16, u16)],
    ) -> Result<()> {
        for &(w, h) in sizes {
            let grid = self.resize(lane, w, h)?;
            self.capture(lane, &format!("{w}x{h}-empty"), w, h, grid, None)?;
        }
        let (w, h) = SIZES[0];
        let grid = self.resize(lane, w, h)?;
        self.hover(lane, grid, w, h)?;
        for (index, (row, col)) in [POSITIONS[0]]
            .into_iter()
            .chain(positions.iter().copied())
            .enumerate()
        {
            let tile = region(grid, row, col);
            require(
                !matches(&self.app.pixels(Some(tile))?, self.palette.marks[0]),
                "sample begins occupied",
            )?;
            let (x, y) = center(grid, row, col);
            self.app.pointer(x, y)?;
            thread::sleep(Duration::from_millis(35));
            require(
                !matches(&self.app.pixels(Some(tile))?, self.palette.marks[0]),
                "hover mistaken for X",
            )?;
            let now = Instant::now();
            self.app.pixels(Some(tile))?;
            lane.read_ms.push(now.elapsed().as_secs_f64() * 1000.0);
            let start = Instant::now();
            self.app.tap(1)?;
            until("visible X", 5, || {
                Ok(matches(
                    &self.app.pixels(Some(tile))?,
                    self.palette.marks[0],
                ))
            })?;
            let elapsed = start.elapsed().as_secs_f64() * 1000.0;
            park(self.app, w, h)?;
            until("real Rust opponent visible O", 12, || {
                Ok(counts(&self.app.pixels(None)?, grid, &self.palette)? == [1, 1])
            })?;
            if index == 1 {
                self.capture(lane, "played", w, h, grid, Some([1, 1]))?;
            }
            if index > 0 {
                lane.raw.push(json!({"row":row+1,"col":col+1,"click_to_x11_visible_ms":format!("{elapsed:.4}").parse::<f64>()?}));
            }
            self.app.click(w as i16 - 66, 42)?;
            park(self.app, w, h)?;
            self.check_empty(
                lane,
                grid,
                "new game clears pieces and preserves exact grid colors",
            )?;
        }
        for n in 1..=4 {
            let image = self.app.pixels(None)?;
            let mut chosen = None;
            for (row, col) in POSITIONS {
                let tile = patch(&image, region(grid, row, col))?;
                if !self
                    .palette
                    .marks
                    .into_iter()
                    .any(|color| matches(&tile, color))
                {
                    chosen = Some(center(grid, row, col));
                    break;
                }
            }
            let (x, y) = chosen.ok_or("no visible empty fixture cell")?;
            self.app.click(x, y)?;
            park(self.app, w, h)?;
            until(&format!("real gameplay pair {n}"), 12, || {
                Ok(counts(&self.app.pixels(None)?, grid, &self.palette)? == [n, n])
            })?;
        }
        self.capture(lane, "eight-stones", w, h, grid, Some([4, 4]))?;
        self.app.click(w as i16 - 66, 42)?;
        park(self.app, w, h)?;
        self.check_empty(
            lane,
            grid,
            "reset after gameplay preserves exact grid colors",
        )
    }
}

pub fn run_lane(
    display: &Display,
    variant: &str,
    binary: &Path,
    out: &Path,
    lane_id: usize,
    positions: &[(usize, usize)],
    strict: bool,
) -> Result<Value> {
    run_lane_sizes(
        display, variant, binary, out, lane_id, positions, strict, &SIZES,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn run_lane_sizes(
    display: &Display,
    variant: &str,
    binary: &Path,
    out: &Path,
    lane_id: usize,
    positions: &[(usize, usize)],
    strict: bool,
    sizes: &[(u16, u16)],
) -> Result<Value> {
    let prefix = out.join(format!("{variant}-{lane_id}"));
    let mut lane = Lane::default();
    let run = (|| {
        let app = display.app(binary, &prefix)?;
        let setup = Setup {
            app: &app,
            prefix: &prefix,
            strict,
            palette: Palette::new(variant),
        };
        let status = setup.observe(&mut lane, positions, sizes);
        if status.is_err() {
            if let Ok(frame) = app.pixels(None) {
                let _ = frame.save(&setup.image_path("failure"));
            }
        }
        status
    })();
    if run.is_err() {
        fs::write(
            prefix.with_file_name(format!("{variant}-{lane_id}-partial.json")),
            json_bytes(&json!({
                "raw":lane.raw,"captures":lane.captures,"strict_empty_trace_checks":lane.strict_checks,"hover_restore_evidence":lane.restore
            }))?,
        )?;
    }
    run?;
    Ok(
        json!({"variant":variant,"lane":lane_id,"binary_sha256":file_sha(binary)?,"captures":lane.captures,"hover_transitions":3,
        "warmup_excluded":1,"empty_grid_checks":lane.empty_checks,"strict_empty_trace_checks":lane.strict_checks,
        "full_hover_restore":strict,"hover_restore_evidence":lane.restore,"raw":lane.raw,"roi_read_overhead":stats(lane.read_ms),
        "actual_physical_uat":"NOT_RUN"}),
    )
}

pub fn report(scope: &str) -> Value {
    json!({"schema":1,"scope":scope,"head":env::var("GITHUB_SHA").ok(),"run":env::var("GITHUB_RUN_ID").ok(),
        "attempt":env::var("GITHUB_RUN_ATTEMPT").ok(),"lanes":[],"status":"INCOMPLETE","physical_uat":"NOT_RUN"})
}

pub fn save_report(path: &Path, mut report: Value, result: Result<()>) -> Result<()> {
    if let Err(ref error) = result {
        report["error"] = json!(error.to_string());
    }
    fs::write(path, json_bytes(&report)?)?;
    report.as_object_mut().unwrap().remove("lanes");
    println!("{}", serde_json::to_string_pretty(&report)?);
    result
}
