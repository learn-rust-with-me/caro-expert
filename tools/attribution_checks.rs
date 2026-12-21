use caro_tools::{
    Result,
    attribution::{NAMES, Sampler, sched_delta},
    first_move::Cell,
    frame::Frame,
    python_random::PythonRandom,
    require,
    visual::stats,
};
use serde_json::{Value, json};
use std::collections::BTreeSet;
pub const STAGES: [&str; 6] = [
    "empty_hover",
    "populate_64",
    "dense_empty_hover",
    "occupied_hover",
    "dense_moves",
    "panel_edit",
];
pub const EVENTS: [usize; 6] = [12, 64, 12, 12, 8, 12];
pub const ORDERS: [[&str; 3]; 6] = [
    NAMES,
    ["original", "cache", "overdraw"],
    ["overdraw", "original", "cache"],
    ["overdraw", "cache", "original"],
    ["cache", "original", "overdraw"],
    ["cache", "overdraw", "original"],
];
pub const DENSE: [[&str; 3]; 3] = [NAMES, ORDERS[3], ORDERS[4]];
pub fn fixture() -> Result<Vec<Cell>> {
    let mut rng = PythonRandom::new(20261216);
    let mut sides = [vec![], vec![]];
    for r in 0..15 {
        for c in 0..15 {
            if r != 7 || !matches!(c, 7 | 8) {
                sides[(r + 2 * c) % 4 / 2].push((r, c));
            }
        }
    }
    for (i, v) in sides.iter_mut().enumerate() {
        let indices: Vec<_> = (0..v.len()).collect();
        for j in (1..v.len()).rev() {
            v.swap(j, rng.choice(&indices[..=j]));
        }
        v.retain(|&p| p != (0, i));
        v.insert(0, (0, i));
    }
    let seq: Vec<_> = (0..72).map(|i| sides[i % 2][i / 2]).collect();
    require(
        seq.iter().collect::<BTreeSet<_>>().len() == 72,
        "duplicate cell",
    )?;
    for (i, &(r, c)) in seq.iter().enumerate() {
        require((r + 2 * c) % 4 / 2 == i % 2, "turn")?;
        for (dr, dc) in [(1, 0), (0, 1), (1, 1), (1, -1)] {
            require(
                !(1..5).all(|k| {
                    seq.iter().skip(i % 2).step_by(2).any(|&(a, b)| {
                        a as i32 == r as i32 + k * dr && b as i32 == c as i32 + k * dc
                    })
                }),
                "terminal fixture",
            )?;
        }
    }
    for rows in [&ORDERS[..], &DENSE[..]] {
        for n in NAMES {
            for i in 0..3 {
                require(
                    rows.iter().filter(|r| r[i] == n).count() == rows.len() / 3,
                    "schedule",
                )?;
            }
        }
    }
    Ok(seq)
}
pub fn latency(xs: &[Value]) -> Result<Value> {
    let values = xs
        .iter()
        .map(|x| x.as_f64().ok_or("latency"))
        .collect::<std::result::Result<Vec<_>, _>>()?;
    require(
        !values.is_empty() && values.iter().all(|x| x.is_finite() && *x > 0.),
        "invalid timing",
    )?;
    Ok(stats(values))
}
pub fn delta(a: &Frame, b: &Frame) -> Result<Value> {
    require(
        (a.width, a.height) == (b.width, b.height),
        "frame dimensions",
    )?;
    let mut bounds = [a.width, a.height, 0, 0];
    let mut n = 0;
    for (i, (u, v)) in a.pixels.iter().zip(&b.pixels).enumerate() {
        if u != v {
            n += 1;
            let (x, y) = (i % a.width, i / a.width);
            bounds = [
                bounds[0].min(x),
                bounds[1].min(y),
                bounds[2].max(x + 1),
                bounds[3].max(y + 1),
            ];
        }
    }
    Ok(json!({"changed_pixels":n,"bbox":(n>0).then_some(bounds)}))
}
pub fn field(f: &Frame, name: &str) -> Result<&'static str> {
    require((f.width, f.height) == (152, 24), "field shape")?;
    let left = if name == "original" { 20 } else { 24 };
    let ink = |x: &usize| (0..24).any(|y| f.at(*x, y) != f.at(100, y));
    Ok(match (left..left + 8).filter(ink).count() {
        5.. => "empty",
        0 if (4..left).filter(ink).count() >= 3 => "typed",
        _ => "unknown",
    })
}
pub fn regression() -> Result<()> {
    fixture()?;
    require(
        latency(&[json!(1), json!(2), json!(3), json!(4)])?["p95_ms"] == 4.
            && latency(&[]).is_err()
            && latency(&[json!(0)]).is_err()
            && latency(&[Value::Null]).is_err(),
        "percentiles",
    )?;
    let blank = Frame {
        width: 152,
        height: 24,
        pixels: vec![[0; 3]; 152 * 24],
    };
    for n in NAMES {
        let mut empty = blank.clone();
        let mut typed = blank.clone();
        let left = if n == "original" { 20 } else { 24 };
        empty.pixels[left..left + 8].fill([1; 3]);
        typed.pixels[8..14].fill([1; 3]);
        let mut blink = empty.clone();
        blink.pixels[4] = [1; 3];
        require(
            field(&blank, n)? == "unknown"
                && field(&empty, n)? == "empty"
                && field(&blink, n)? == "empty"
                && field(&typed, n)? == "typed",
            "field transition",
        )?;
        require(
            delta(&empty, &blink)? == json!({"changed_pixels":1,"bbox":[4,0,5,1]})
                && delta(&empty, &empty)?["changed_pixels"] == 0,
            "pixel bounds",
        )?;
    }
    require(
        Sampler::default().evidence()["status"] == "UNAVAILABLE_OR_PARTIAL",
        "partial trace",
    )?;
    require(
        sched_delta(
            &json!({"voluntary_ctxt_switches":2}),
            &json!({"voluntary_ctxt_switches":5}),
        )?["voluntary_ctxt_switches"]
            == 3,
        "counter",
    )
}
#[test]
fn self_test() {
    regression().unwrap();
}
