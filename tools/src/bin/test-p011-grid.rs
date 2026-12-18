use caro_tools::{
    Flags, Result,
    frame::{self, BASELINE, CANDIDATE, Frame, Grid, Rgb},
    require,
};
use std::path::Path;

fn fill(frame: &mut Frame, x: std::ops::Range<usize>, y: std::ops::Range<usize>, color: Rgb) {
    for line in y {
        frame.pixels[line * frame.width + x.start..line * frame.width + x.end].fill(color);
    }
}

fn fixture(rows: usize, cols: usize, cell: usize) -> Frame {
    let mut image = Frame {
        width: 1200,
        height: 840,
        pixels: vec![[0; 3]; 1200 * 840],
    };
    for y in 0..rows {
        for x in 0..cols {
            fill(
                &mut image,
                131 + x * cell..131 + (x + 1) * cell - 2,
                121 + y * cell..121 + (y + 1) * cell - 2,
                CANDIDATE,
            );
        }
    }
    image
}

fn replay(path: &Path, digest: &str, fixtures: &[(&str, Rgb, Option<Grid>)]) -> Result<()> {
    let mut zip = frame::zip(path, digest)?;
    for &(name, color, expected) in fixtures {
        let bytes = frame::member(&mut zip, name)?;
        let got = frame::png(&bytes)?.grid(color);
        require(
            got == expected,
            format!("{name}: got {got:?}, expected {expected:?}"),
        )?;
        println!("Archived screenshot replay: {name} {got:?}");
    }
    Ok(())
}

fn main() -> Result<()> {
    let mut args = Flags::parse()?;
    let original = args.optional_path("--replay");
    let resize = args.optional_path("--resize-replay");
    args.finish()?;
    for cell in [28, 40, 48] {
        let mut image = fixture(15, 15, cell);
        fill(&mut image, 875..959, 440..443, CANDIDATE);
        require(
            image.grid(CANDIDATE) == Some(Grid(130, 120, (cell * 15) as f64)),
            format!("cell {cell}"),
        )?;
    }
    require(fixture(14, 15, 28).grid(CANDIDATE).is_none(), "14 rows")?;
    require(fixture(15, 14, 28).grid(CANDIDATE).is_none(), "14 columns")?;
    let mut solid = Frame {
        width: 1200,
        height: 840,
        pixels: vec![[0; 3]; 1200 * 840],
    };
    fill(&mut solid, 130..550, 120..540, CANDIDATE);
    require(solid.grid(CANDIDATE).is_none(), "solid block")?;
    let mut missing = fixture(15, 15, 28);
    fill(&mut missing, 131..157, 121..147, [0; 3]);
    require(missing.grid(CANDIDATE).is_none(), "missing cell")?;
    let mut extra = fixture(15, 15, 28);
    fill(&mut extra, 850..875, 121..539, CANDIDATE);
    require(extra.grid(CANDIDATE).is_none(), "extra dense column")?;
    println!("8/8 P011 grid detector regression groups PASS (synthetic only)");
    if let Some(path) = original {
        replay(
            &path,
            "4a6ad55c1b21d0def132f7e49cadf0301c730d770b79b680b771e6062680a41d",
            &[
                (
                    "baseline-0-1200x840-empty.png",
                    BASELINE,
                    Some(Grid(117, 117, 656.0)),
                ),
                (
                    "baseline-0-900x620-empty.png",
                    BASELINE,
                    Some(Grid(77, 117, 436.0)),
                ),
                (
                    "baseline-0-1408x1056-empty.png",
                    BASELINE,
                    Some(Grid(113, 117, 872.0)),
                ),
                (
                    "candidate-0-failure.png",
                    CANDIDATE,
                    Some(Grid(129, 122, 624.5)),
                ),
            ],
        )?;
        println!("4/4 archived screenshot detector replays PASS (not live runtime)");
    }
    if let Some(path) = resize {
        replay(
            &path,
            "8b06bcd7fc0e95ce7ed69fb3227edf89ef763881c014ce99396cb68390c635fb",
            &[
                (
                    "candidate-0-1200x840-empty.png",
                    CANDIDATE,
                    Some(Grid(129, 122, 624.5)),
                ),
                (
                    "candidate-0-900x620-empty.png",
                    CANDIDATE,
                    Some(Grid(89, 122, 404.5)),
                ),
                ("candidate-0-failure.png", CANDIDATE, None),
            ],
        )?;
        println!("3/3 resize screenshot detector replays PASS (corrupted framebuffer rejected)");
    }
    Ok(())
}
