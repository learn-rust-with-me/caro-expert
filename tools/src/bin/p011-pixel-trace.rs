use caro_tools::{
    Result, file_sha,
    first_move::{First, MODES, image, pause, stones},
    frame::{self, Frame, Grid, member, png},
    json_bytes, require, root, sha,
    visual::{Palette, board, center},
    x11_capture::{Display, until},
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    path::Path,
    process::Command,
};
use zip::ZipArchive;
#[path = "pixel/counter.rs"]
mod counter;
#[path = "pixel/verify.rs"]
mod verify;
type Archive = ZipArchive<fs::File>;
const CELLS: [(usize, usize); 4] = [(7, 7), (6, 6), (8, 8), (6, 8)];
const STAGES: [&str; 5] = ["hover", "first", "settled", "reply", "empty"];
const VERSIONS: [&str; 2] = ["refined", "compact"];
const KINDS: [&str; 2] = ["control", "probe"];
const REPAIRS: [&str; 6] = [
    "compact-control",
    "wrapped",
    "previous",
    "fixed",
    "right",
    "probe",
];
const STANDARD: [&str; 4] = [
    "refined-control",
    "refined-probe",
    "compact-control",
    "compact-probe",
];
const OUT: &str = "pixel-trace";

fn build(src: &Path, dest: &Path) -> Result<()> {
    caro_tools::run(
        Command::new(
            env::current_exe()?
                .with_file_name(format!("p011-first-build{}", env::consts::EXE_SUFFIX)),
        )
        .arg("--copy-renderer")
        .args([src, dest]),
    )?;
    let file = dest.join("src/lib.rs");
    let mut code = fs::read_to_string(&file)?;
    let signature = "        damage: &[Rectangle],\n        background_color: Color,";
    for (key, value) in [
        ("    pub fn draw(", "    fn paint("),
        (signature, &format!("{signature}\n        trace: bool,")),
        (
            "let damage_bounds = damage_bounds * scale_factor;",
            "let damage_bounds = damage_bounds * scale_factor;\n            if trace { watch(pixels, \"before\", damage_bounds); }",
        ),
        (
            "for layer in self.layers.iter() {",
            "if trace { watch(pixels, \"clear\", damage_bounds); }\n            for layer in self.layers.iter() {",
        ),
    ] {
        require(code.matches(key).count() == 1, key)?;
        code = code.replace(key, value);
    }
    for (kind, bounds) in [
        ("quad", "quad.bounds"),
        ("text", "text.visible_bounds().unwrap_or_default()"),
    ] {
        let start = code
            .find(&format!("self.engine.draw_{kind}("))
            .ok_or("draw marker")?;
        let end = start + code[start..].find(");").ok_or("draw terminator")? + 2;
        code.insert_str(end,&format!(r#"
                        if trace {{
                            let bounds = {bounds};
                            if bounds.intersects(&layer_bounds) && bounds.y < 278.0 &&
                                bounds.y + bounds.height > 178.0 && bounds.x + bounds.width > 1000.0 {{
                                watch(pixels, "{kind}", bounds);
                            }}
                        }}"#));
    }
    code.push_str(include_str!("../../p011-pixel-probe.rs"));
    fs::write(&file, code)?;
    fs::copy(file, Path::new(OUT).join("probe.rs"))?;
    Ok(())
}

fn rgb(bytes: &[u8]) -> Result<Frame> {
    let frame = png(bytes)?;
    require(
        bytes.get(24..26) == Some(&[8, 2]) && (frame.width, frame.height) == (1200, 840),
        "RGB frame",
    )?;
    Ok(frame)
}
fn difference(a: &Frame, b: &Frame, outside: bool) -> Value {
    let (mut left, mut top, mut right, mut bottom) = (a.width, a.height, 0, 0);
    let mut hist = BTreeMap::<u8, usize>::new();
    let mut count = 0;
    for (i, (p, q)) in a.pixels.iter().zip(&b.pixels).enumerate() {
        if p == q {
            continue;
        }
        let (x, y) = (i % a.width, i / a.width);
        if outside && (201..232).contains(&y) && (875..1150).contains(&x) {
            continue;
        }
        left = left.min(x);
        top = top.min(y);
        right = right.max(x);
        bottom = bottom.max(y);
        let delta = (0..3).map(|j| p[j].abs_diff(q[j])).max().unwrap();
        *hist.entry(delta).or_default() += 1;
        count += 1;
    }
    if count == 0 {
        Value::Null
    } else {
        json!({"pixels":count,"bounds":[left,top,right,bottom],"max_channel_delta":hist.keys().last(),"hist":hist})
    }
}
fn extent(frame: &Frame) -> Result<[usize; 2]> {
    let mut xs = vec![];
    for y in 201..232 {
        for x in 875..1150 {
            if frame.at(x, y) == [232, 246, 255] {
                xs.push(x);
            }
        }
    }
    require(xs.len() > 10, "missing counter")?;
    Ok([*xs.iter().min().unwrap(), *xs.iter().max().unwrap()])
}
fn location(before: [usize; 2], after: [usize; 2]) -> Result<()> {
    require(
        before[0] > 1080 && (941..980).contains(&after[0]) && after[1] < 1020,
        "counter location",
    )
}
fn shots() -> impl Iterator<Item = String> {
    std::iter::once("initial".into()).chain(
        (0..4).flat_map(|i| {
            ["hover", "first", "settled", "empty"].map(|stage| format!("{i}-{stage}"))
        }),
    )
}
fn compare(
    block: usize,
    mode: &str,
    shot: &str,
    names: &[&str],
    mut read: impl FnMut(&str) -> Result<Frame>,
) -> Result<Value> {
    let images = names
        .iter()
        .map(|n| read(&format!("{block}/{n}-{mode}/{shot}.png")))
        .collect::<Result<Vec<_>>>()?;
    let [fixed, right, probe] = &images[images.len() - 3..] else {
        unreachable!()
    };
    let (before, after) = (extent(right)?, extent(fixed)?);
    location(before, after)?;
    let mut row = json!({"block":block,"mode":mode,"shot":shot,"before":before,"after":after,"outside":difference(right,fixed,true),"instrumented":difference(fixed,probe,false)});
    let labels = if names.contains(&"slots") {
        &["canvas", "status"][..]
    } else {
        &["both_repairs", "result", "handoff"][..]
    };
    for (pair, key) in images[..images.len() - 2].windows(2).zip(labels) {
        row[*key] = difference(&pair[0], &pair[1], false);
    }
    Ok(row)
}
fn gate(rows: &[Value]) -> Result<()> {
    for row in rows {
        require(
            row["outside"].is_null() && row["instrumented"].is_null(),
            format!("repair gate failed {row}"),
        )?;
    }
    Ok(())
}
fn observe(display: &Display, root: &Path, name: &str, mode: &str, b: usize) -> Result<()> {
    let out = Path::new(OUT).join(format!("{b}/{name}-{mode}"));
    let s = First::start(display, &root.join(name), name, mode, &out, true)?;
    let mut records = vec![];
    for (i, p) in CELLS.into_iter().enumerate() {
        let mut capture = |stage: &str| -> Result<Frame> {
            let frame = s.app.pixels(None)?;
            let mut entry = image(&out, &format!("{i}-{stage}"), &frame)?;
            entry["log_end"] = json!(s.log_size()?);
            records.push(entry);
            fs::write(out.join("frames.json"), json_bytes(&records)?)?;
            Ok(frame)
        };
        let (x, y) = center(s.grid, p.0, p.1);
        s.app.pointer(x, y)?;
        pause(150);
        require(
            stones(&s.app.pixels(None)?, s.grid, &s.pal)? == [vec![], vec![]],
            "hover stones",
        )?;
        capture("hover")?;
        s.app.tap(1)?;
        until("first X", 5, || s.has(p, 0))?;
        capture("first")?;
        s.away()?;
        pause(200);
        require(
            stones(&s.app.pixels(None)?, s.grid, &s.pal)? == [vec![p], vec![]],
            "settled stones",
        )?;
        capture("settled")?;
        if mode == "TwoPlayers" {
            let (x, y) = center(s.grid, 0, 0);
            s.app.click(x, y)?;
            pause(40);
            s.away()?;
        }
        until("reply", 12, || {
            Ok(caro_tools::visual::counts(&s.app.pixels(None)?, s.grid, &s.pal)? == [1, 1])
        })?;
        capture("reply")?;
        s.reset(i as i32)?;
        pause(200);
        require(board(&capture("empty")?, s.grid)? == s.empty, "board reset")?;
    }
    println!("{b} {name} {mode} {}", records.len());
    Ok(())
}
fn plan(names: &[&str], repair: bool) -> Value {
    let mut arms = vec![];
    for name in names {
        for mode in MODES {
            let mut arm = if repair {
                vec![*name]
            } else {
                name.split('-').collect()
            };
            arm.push(mode);
            arms.push(arm);
        }
    }
    json!([arms, arms.iter().rev().collect::<Vec<_>>()])
}
fn measure(root: &Path, repair: bool) -> Result<()> {
    let names = if repair { &REPAIRS[..] } else { &STANDARD[..] };
    let mut hashes = json!({});
    let mut seen = BTreeSet::new();
    for name in names {
        let digest = file_sha(&root.join(name))?;
        require(seen.insert(digest.clone()), "binary collision")?;
        hashes[*name] = json!(digest);
    }
    let out = Path::new(OUT);
    fs::write(
        out.join("plan.json"),
        json_bytes(
            &json!({"blocks":plan(names,repair),"cells":CELLS,"binaries":hashes,"head":env::var("GITHUB_SHA")?,"run":env::var("GITHUB_RUN_ID")?,"attempt":env::var("GITHUB_RUN_ATTEMPT")?}),
        )?,
    )?;
    let display = Display::connect()?;
    let mut order: Vec<_> = names.iter().flat_map(|n| MODES.map(|m| (*n, m))).collect();
    for b in 0..2 {
        for &(name, mode) in &order {
            observe(&display, root, name, mode, b)?;
        }
        order.reverse();
    }
    if repair {
        let mut rows = vec![];
        for b in 0..2 {
            for mode in MODES {
                for shot in shots() {
                    rows.push(compare(b, mode, &shot, names, |file| {
                        rgb(&fs::read(out.join(file))?)
                    })?);
                }
            }
        }
        fs::write(out.join("comparisons.json"), json_bytes(&rows)?)?;
        gate(&rows)?;
    }
    Ok(())
}
fn main() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    match args.as_slice(){
        [cmd,src,dest] if cmd=="build"=>build(Path::new(src),Path::new(dest)),
        [cmd,path] if cmd=="repair"||cmd=="trace"=>measure(Path::new(path),cmd=="repair"),
        [cmd,path] if cmd=="counter"=>counter::run(Path::new(path)),
        [cmd,path] if cmd=="test-counter"=>counter::replay(Path::new(path)),
        [cmd,rest @ ..] if cmd=="verify"=>verify::run(rest),
        _=>Err("expected build SRC DEST, trace ROOT, repair ROOT, counter ROOT, test-counter ZIP or verify ZIP --head SHA --run RUN --sha DIGEST --out FILE [--attempt N] [--repair]".into())
    }
}
#[test]
fn counter_mask() {
    let a = Frame {
        width: 1200,
        height: 840,
        pixels: vec![[0; 3]; 1200 * 840],
    };
    let mut b = a.clone();
    b.pixels[201 * 1200 + 875] = [1, 3, 2];
    assert!(difference(&a, &b, true).is_null());
    b.pixels[200 * 1200 + 875] = [1, 3, 2];
    assert_eq!(difference(&a, &b, true)["pixels"], 1);
    assert_eq!(difference(&a, &b, false)["hist"]["3"], 2);
}
