//! Untimed first-move panel and hover/scroll regression checks.
use caro_tools::{
    Result, file_sha,
    frame::{Frame, Grid},
    json_bytes, require,
    visual::{self, Palette},
    x11_capture::{App, Display, Rect, until, wait},
};
use serde_json::{Value, json};
use std::{env, fs, path::Path, thread, time::Duration};
fn pause(ms: u64) {
    thread::sleep(Duration::from_millis(ms))
}
fn snap(dir: &Path, key: &str, frame: &Frame) -> Result<Value> {
    let name = format!("{key}.png");
    let path = dir.join(&name);
    frame.save(&path)?;
    Ok(json!({"file":name,"sha256":file_sha(&path)?}))
}
fn clean(app: &App, w: u16, h: u16, pal: &Palette) -> Result<(Frame, Grid)> {
    app.resize(w, h)?;
    app.focus()?;
    app.pointer(w as i16 - 3, h as i16 - 3)?;
    pause(350);
    wait("clean resized board", 8, || {
        let frame = app.pixels(None)?;
        if (frame.width, frame.height) == (w as usize, h as usize)
            && let Some(grid) = frame.grid(pal.grid)
            && frame.cyan(grid)? == 0
        {
            return Ok(Some((frame, grid)));
        }
        Ok(None)
    })
}
fn layout(before: &Frame, after: &Frame) -> Result<Value> {
    require(
        [before, after]
            .iter()
            .all(|f| (f.width, f.height) == (1200, 840)),
        "unexpected viewport",
    )?;
    let label = before.crop(875..1022, 290..311)?;
    require(
        label
            .pixels
            .iter()
            .filter(|&&p| p == [65, 233, 255])
            .count()
            > 100,
        "missing initial label",
    )?;
    let changed = label
        .pixels
        .iter()
        .zip(&after.crop(875..1022, 290..311)?.pixels)
        .filter(|(a, b)| a != b)
        .count();
    let pink: Vec<_> = (118..219)
        .filter(|&y| (874..1160).any(|x| after.at(x, y) == [255, 126, 236]))
        .collect();
    require(pink.len() >= 10, "missing O turn heading")?;
    let last = *pink.last().unwrap();
    Ok(
        json!({"heading_last_row":last,"label_changed_pixels":changed,"stable":last<175&&changed==0}),
    )
}
fn panel(
    display: &Display,
    reference: &Path,
    candidate: &Path,
    out: &Path,
    report: &mut Value,
) -> Result<()> {
    let pins: Value = serde_json::from_str(include_str!("../../p011-references.json"))?;
    require(
        file_sha(reference)? == pins["bound"]["binary"]
            && file_sha(candidate)? != file_sha(reference)?,
        "layout control identity",
    )?;
    let pal = Palette::new("candidate");
    for (name, path) in [("reference", reference), ("candidate", candidate)] {
        let dir = out.join(name);
        fs::create_dir_all(&dir)?;
        let app = display.app(path, &dir.join("app"))?;
        let (initial, grid) = clean(&app, 1200, 840, &pal)?;
        require(
            visual::counts(&initial, grid, &pal)? == [0, 0],
            "occupied board",
        )?;
        let board = visual::board(&initial, grid)?;
        report[name] = json!({"sha256":file_sha(path)?,"initial":snap(&dir,"initial",&initial)?,"observations":[]});
        for (i, &(r, c)) in visual::POSITIONS[..3].iter().enumerate() {
            let (x, y) = visual::center(grid, r, c);
            app.pointer(x, y)?;
            pause(35);
            let roi = visual::region(grid, r, c);
            let patch = app.pixels(Some(roi))?;
            require(
                !pal.marks.iter().any(|&m| visual::matches(&patch, m)),
                "occupied before input",
            )?;
            app.tap(1)?;
            until("first X", 5, || {
                Ok(visual::matches(&app.pixels(Some(roi))?, pal.marks[0]))
            })?;
            app.pointer(1197, 837)?;
            let frame = app.pixels(None)?;
            let saved = snap(&dir, &format!("first-{i}"), &frame)?;
            let Rect(x, y, w, h) = roi;
            let (x, y) = (x as usize, y as usize);
            require(
                visual::matches(
                    &frame.crop(x..x + w as usize, y..y + h as usize)?,
                    pal.marks[0],
                ),
                "missing X",
            )?;
            let mut row = layout(&initial, &frame)?;
            until("automatic O", 10, || {
                Ok(visual::counts(&app.pixels(None)?, grid, &pal)? == [1, 1])
            })?;
            app.click(1134, 42)?;
            app.pointer(1197, 837)?;
            let reset = wait("exact Neon reset", 5, || {
                let image = visual::board(&app.pixels(None)?, grid)?;
                Ok((image == board).then_some(image))
            })?;
            row["position"] = json!([r, c]);
            row["frame"] = saved;
            row["reset"] = snap(&dir, &format!("reset-{i}"), &reset)?;
            report[name]["observations"]
                .as_array_mut()
                .unwrap()
                .push(row);
        }
    }
    for name in ["reference", "candidate"] {
        require(
            report[name]["observations"]
                .as_array()
                .unwrap()
                .iter()
                .all(|x| x["stable"] == (name == "candidate")),
            format!("unexpected panel movement for {name}"),
        )?;
    }
    Ok(())
}
fn refinement(display: &Display, binary: &Path, out: &Path, report: &mut Value) -> Result<()> {
    let pal = Palette::new("candidate");
    *report = json!({"sha256":file_sha(binary)?,"observations":[]});
    for (w, h) in visual::SIZES {
        let dir = out.join(w.to_string());
        fs::create_dir_all(&dir)?;
        let app = display.app(binary, &dir.join("app"))?;
        let (initial, grid) = clean(&app, w, h, &pal)?;
        let board = visual::board(&initial, grid)?;
        let mut row = json!({"size":[w,h],"grid":[grid.0,grid.1,grid.2],"initial":snap(out,&format!("{w}-initial"),&initial)?});
        let width = w as usize;
        require(
            initial
                .crop(width - 50..width - 46, 110..390)?
                .pixels
                .iter()
                .all(|&p| p == [16, 32, 61]),
            "settings intrude into scrollbar gutter",
        )?;
        let (x, y) = visual::center(grid, 7, 7);
        app.pointer(x, y)?;
        let hover = wait("cyan hover dot", 8, || {
            let f = app.pixels(None)?;
            let (x, y) = (x as usize, y as usize);
            Ok(f.crop(x - 3..x + 4, y - 3..y + 4)?
                .pixels
                .contains(&pal.marks[0])
                .then_some(f))
        })?;
        require(
            visual::counts(&hover, grid, &pal)? == [0, 0],
            "hover counted as stone",
        )?;
        row["hover"] = snap(out, &format!("{w}-hover"), &hover)?;
        app.pointer(w as i16 - 3, h as i16 - 3)?;
        let restored = wait("exact hover restore", 8, || {
            let f = app.pixels(None)?;
            Ok((visual::board(&f, grid)? == board).then_some(f))
        })?;
        row["restored"] = snap(out, &format!("{w}-restored"), &restored)?;
        if w == 900 {
            app.pointer(700, 420)?;
            pause(80);
            for _ in 0..10 {
                app.tap(5)?;
                pause(40)
            }
            app.pointer(w as i16 - 3, h as i16 - 3)?;
            let scrolled = wait("history reachable by wheel", 8, || {
                let f = app.pixels(None)?;
                let count = f
                    .crop(width - 324..width - 60, 390..530)?
                    .pixels
                    .iter()
                    .filter(|&&p| p == [255, 202, 104])
                    .count();
                Ok((count > 60).then_some(f))
            })?;
            require(
                visual::board(&scrolled, grid)? == board,
                "scroll changed board",
            )?;
            row["scrolled"] = snap(out, &format!("{w}-scrolled"), &scrolled)?;
        }
        report["observations"].as_array_mut().unwrap().push(row);
    }
    Ok(())
}
fn main() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    let (control, binary, root, dir, file) = match args.as_slice() {
        [mode, control, binary, root] if mode == "panel" => {
            (Some(control), binary, root, "panel-check", "layout.json")
        }
        [mode, binary, root] if mode == "refinement" => {
            (None, binary, root, "refinement", "frames.json")
        }
        _ => return Err("expected panel REF BIN OUT or refinement BIN OUT".into()),
    };
    let root = Path::new(root);
    let binary = Path::new(binary);
    let expected = fs::read_to_string(root.join("candidate-sha256.txt"))?;
    require(
        expected.split_whitespace().next() == Some(file_sha(binary)?.as_str()),
        "unexpected candidate",
    )?;
    let out = root.join(dir);
    fs::create_dir_all(&out)?;
    let display = Display::connect()?;
    let mut report = json!({});
    let result = match control {
        Some(path) => panel(&display, path.as_ref(), binary, &out, &mut report),
        None => refinement(&display, binary, &out, &mut report),
    };
    fs::write(out.join(file), json_bytes(&report)?)?;
    result
}
#[test]
fn detects_panel_shift() -> Result<()> {
    let mut f = Frame {
        width: 1200,
        height: 840,
        pixels: vec![[0; 3]; 1200 * 840],
    };
    assert!(layout(&f, &f).is_err());
    for x in 875..1022 {
        f.pixels[290 * 1200 + x] = [65, 233, 255];
    }
    let mut a = f.clone();
    for y in 120..130 {
        a.pixels[y * 1200 + 900] = [255, 126, 236];
    }
    assert_eq!(layout(&f, &a)?["stable"], true);
    a.pixels[290 * 1200 + 890] = [0; 3];
    assert_eq!(layout(&f, &a)?["stable"], false);
    a.pixels[290 * 1200 + 890] = [65, 233, 255];
    a.pixels[175 * 1200 + 900] = [255, 126, 236];
    assert_eq!(layout(&f, &a)?["stable"], false);
    Ok(())
}
