use super::*;
type Counts = BTreeMap<&'static str, usize>;
struct Draw {
    end: usize,
    live: Vec<[u8; 3]>,
    full: Vec<[u8; 3]>,
}
fn delta(a: &[[u8; 3]], b: &[[u8; 3]]) -> Value {
    let (mut n, mut x1, mut y1, mut x2, mut y2) = (0, 150, 100, 0, 0);
    for (i, (p, q)) in a.iter().zip(b).enumerate() {
        if p != q {
            let (x, y) = (i % 150, i / 150);
            x1 = x1.min(x);
            y1 = y1.min(y);
            x2 = x2.max(x);
            y2 = y2.max(y);
            n += 1;
        }
    }
    if n == 0 {
        Value::Null
    } else {
        json!([n, x1 + 1000, y1 + 178, x2 + 1000, y2 + 178])
    }
}
fn history(
    raw: &[u8],
    log: &[u8],
    prefix: &str,
    interventions: &mut Vec<Value>,
) -> Result<Vec<Draw>> {
    const SIZE: usize = 150 * 100 * 4;
    let re = regex::bytes::Regex::new(r"(?s-u)PIX begin\n(.*?)PIX end\n")?;
    let frames: Vec<_> = re.captures_iter(log).collect();
    require(
        !frames.is_empty()
            && frames.len() * 5 * SIZE == raw.len()
            && log.windows(9).filter(|w| *w == b"PIX begin").count() == frames.len(),
        "trace coverage",
    )?;
    let mut draws = vec![];
    for (index, (event, bytes)) in frames.iter().zip(raw.chunks_exact(5 * SIZE)).enumerate() {
        let strip = |i: usize| {
            bytes[i * SIZE..(i + 1) * SIZE]
                .chunks_exact(4)
                .map(|p| [p[2], p[1], p[0]])
                .collect::<Vec<_>>()
        };
        let [prior, live, replay, wide, full] = [0, 1, 2, 3, 4].map(strip);
        require(live == replay, "scratch replay")?;
        let mut targets = vec![];
        for line in String::from_utf8_lossy(&event[1])
            .lines()
            .filter_map(|s| s.strip_prefix("PIX before "))
        {
            let v = line
                .split_whitespace()
                .take(4)
                .map(str::parse::<f64>)
                .collect::<std::result::Result<Vec<_>, _>>()?;
            require(v.len() == 4, "damage")?;
            if (v[1] - 179.6).abs() < 0.01 && v[0] == 876.0 && v[2] > 240.0 {
                targets.push(v);
            }
        }
        if targets.is_empty() {
            require(replay == wide, "unexpected intervention")?;
        } else {
            interventions.push(json!({"lane":prefix,"draw":index,"status_bounds":targets,"live_full":delta(&live,&full),"wide_full":delta(&wide,&full),"live_wide":delta(&live,&wide),"previous_live":delta(&prior,&live)}));
        }
        draws.push(Draw {
            end: event.get(0).unwrap().end(),
            live,
            full,
        });
    }
    Ok(draws)
}
fn empty(frame: &Frame, grid: Grid) -> Result<Frame> {
    require(
        frame.grid(frame::CANDIDATE) == Some(grid)
            && frame.cyan(grid)? == 0
            && stones(frame, grid, &Palette::new("candidate"))? == [vec![], vec![]],
        "empty grid",
    )?;
    board(frame, grid)
}
fn inspect(z: &mut Archive, p: &Value, repair: bool) -> Result<Value> {
    let names = if repair {
        let tree = String::from_utf8(member(z, "repair.tree")?)?;
        let ids: Vec<_> = tree
            .lines()
            .filter(|s| s.ends_with("\tsrc"))
            .filter_map(|s| s.split_whitespace().nth(2))
            .collect();
        match ids.as_slice() {
            ["39032fe164e42bc126147aa559d8a5225fc815e4"] => {
                vec!["compact-control", "slots", "fixed", "right", "probe"]
            }
            ["2d5d9e81fd04d3f73ade314688750acb8c51b9d7"] => {
                vec!["compact-control", "wrapped", "fixed", "right", "probe"]
            }
            ["b925710e832f71ae7d0be1f514de72b3210c0ec3"] => REPAIRS.to_vec(),
            _ => return Err("repair tree".into()),
        }
    } else {
        STANDARD.to_vec()
    };
    require(
        p["cells"] == json!(CELLS) && p["blocks"] == plan(&names, repair),
        "order",
    )?;
    let record = counter::record()?;
    let mut hashes = BTreeSet::new();
    require(
        p["binaries"].as_object().ok_or("binary hashes")?.len() == names.len(),
        "binary count",
    )?;
    for &name in &names {
        let expected = if name.ends_with("-control") {
            record["sha"][name].as_str().ok_or("control")?.to_owned()
        } else {
            counter::elf(&member(z, name)?)?
        };
        require(
            p["binaries"][name] == expected && hashes.insert(expected),
            name,
        )?;
    }
    if repair {
        require(
            member(z, "probe-main.rs")? == member(z, "fixed-main.rs")?,
            "probe application",
        )?;
    }
    let mut counts = Counts::new();
    let (mut interventions, mut observations, mut comparisons) = (vec![], vec![], vec![]);
    let mut expected = BTreeSet::new();
    let grid = Grid(129, 123, 624.);
    let pal = Palette::new("candidate");
    let mut order: Vec<_> = names.iter().flat_map(|n| MODES.map(|m| (*n, m))).collect();
    for b in 0..2 {
        for &(arm, mode) in &order {
            let prefix = format!("{b}/{arm}-{mode}/");
            let mut read = |file: &str| member(z, &format!("{prefix}{file}"));
            expected.insert(format!("{prefix}initial.png"));
            let original = empty(&rgb(&read("initial.png")?)?, grid)?;
            let log = read("stderr.txt")?;
            let probe = arm == "probe" || arm.ends_with("-probe");
            require(
                probe == log.windows(9).any(|w| w == b"PIX begin"),
                "trace isolation",
            )?;
            let draws = if probe {
                history(&read("strips.bgra")?, &log, &prefix, &mut interventions)?
            } else {
                vec![]
            };
            *counts.entry("draws").or_default() += draws.len();
            let entries: Vec<Value> = serde_json::from_slice(&read("frames.json")?)?;
            require(entries.len() == CELLS.len() * STAGES.len(), "frame count")?;
            let mut buttons = vec![];
            for (idx, entry) in entries.iter().enumerate() {
                let (i, stage) = (idx / 5, STAGES[idx % 5]);
                let name = format!("{i}-{stage}");
                let file = format!("{name}.png");
                expected.insert(format!("{prefix}{file}"));
                let data = read(&file)?;
                require(
                    entry["file"] == file && entry["sha256"] == sha(&data),
                    "capture order/digest",
                )?;
                let frame = rgb(&data)?;
                if repair && mode == "Engine" && matches!(stage, "first" | "reply" | "empty") {
                    buttons.push(
                        (230..285)
                            .find(|&y| (1020..1040).any(|x| frame.at(x, y) != [16, 32, 61]))
                            .ok_or("swap button")?,
                    );
                }
                let [x, o] = stones(&frame, grid, &pal)?;
                match stage {
                    "reply" => require(
                        x == [CELLS[i]] && o.len() == 1 && (mode != "TwoPlayers" || o == [(0, 0)]),
                        "reply",
                    )?,
                    "first" | "settled" => require(x == [CELLS[i]] && o.is_empty(), "first X")?,
                    _ => {
                        require(x.is_empty() && o.is_empty(), "unexpected stones")?;
                        if stage == "empty" {
                            require(empty(&frame, grid)? == original, "reset pixels")?;
                        }
                    }
                }
                *counts.entry(stage).or_default() += 1;
                if probe {
                    let end = entry["log_end"].as_u64().ok_or("log end")? as usize;
                    let index = draws
                        .partition_point(|d| d.end <= end)
                        .checked_sub(1)
                        .ok_or("missing draw")?;
                    let draw = &draws[index];
                    require(
                        frame.crop(1000..1150, 178..278)?.pixels == draw.live,
                        "X11 strip",
                    )?;
                    observations.push(json!({"lane":prefix,"frame":name,"draw":index,"live_full":delta(&draw.live,&draw.full)}));
                    *counts.entry("matched_x11").or_default() += 1;
                }
            }
            if names.contains(&"wrapped") {
                for rows in buttons.chunks_exact(3) {
                    require(rows[0] == rows[2], "swap button reset")?;
                    let stable = matches!(arm, "previous" | "fixed" | "right" | "probe");
                    require(
                        if stable {
                            rows[0] == rows[1]
                        } else {
                            rows[1] > rows[0]
                        },
                        "engine result movement",
                    )?;
                    *counts
                        .entry(if stable {
                            "stable_reply"
                        } else {
                            "wrapped_reply"
                        })
                        .or_default() += 1;
                }
            }
            for i in 0..4 {
                let file = format!("reset-{i}.png");
                expected.insert(format!("{prefix}{file}"));
                require(png(&read(&file)?)? == original, "reset image")?;
                *counts.entry("reset").or_default() += 1;
            }
        }
        order.reverse();
        for mode in MODES {
            for shot in shots() {
                if repair {
                    comparisons.push(compare(b, mode, &shot, &names, |key| {
                        rgb(&member(z, key)?)
                    })?);
                } else if shot != "initial" {
                    let [a, b1, c, d] =
                        STANDARD.map(|n| rgb(&member(z, &format!("{b}/{n}-{mode}/{shot}.png"))?));
                    let (a, b1, c, d) = (a?, b1?, c?, d?);
                    comparisons.push(json!({"block":b,"mode":mode,"frame":shot,"refined":difference(&a,&b1,false),"compact":difference(&c,&d,false),"control":difference(&a,&c,true),"probe":difference(&b1,&d,true)}));
                }
            }
        }
    }
    require(
        expected
            == z.file_names()
                .filter(|p| p.ends_with(".png"))
                .map(str::to_owned)
                .collect(),
        "unreviewed PNG",
    )?;
    counts.insert("png", expected.len());
    if repair {
        require(
            comparisons == serde_json::from_slice::<Vec<Value>>(&member(z, "comparisons.json")?)?,
            "independent comparison",
        )?;
    }
    Ok(
        json!({"counts":counts,"interventions":interventions,"observations":observations,"comparisons":comparisons}),
    )
}
pub fn run(args: &[String]) -> Result<()> {
    let arg = |key: &str| {
        args.iter()
            .position(|s| s == key)
            .and_then(|i| args.get(i + 1))
            .map(String::as_str)
            .ok_or("missing argument")
    };
    let repair = args.iter().any(|s| s == "--repair");
    let digest = arg("--sha")?;
    let head = arg("--head")?;
    let mut z = frame::zip(Path::new(args.first().ok_or("ZIP")?), digest)?;
    let p: Value = serde_json::from_slice(&member(&mut z, "plan.json")?)?;
    require(
        p["head"] == head
            && p["run"] == arg("--run")?
            && p["attempt"] == arg("--attempt").unwrap_or("1")
            && std::str::from_utf8(&member(&mut z, "head.txt")?)?.trim() == head,
        "run binding",
    )?;
    let mut data = inspect(&mut z, &p, repair)?;
    data["plan"] = p;
    data["sha256"] = json!(digest);
    data["entries"] = json!(z.len());
    fs::write(arg("--out")?, json_bytes(&data)?)?;
    println!("{}", data["counts"]);
    let rows = data["comparisons"].as_array().unwrap();
    for key in if repair {
        &["outside", "instrumented"][..]
    } else {
        &["refined", "compact", "control", "probe"][..]
    } {
        let mut counts = BTreeMap::new();
        for row in rows.iter().filter(|r| !r[*key].is_null()) {
            let stage = row[if repair { "shot" } else { "frame" }]
                .as_str()
                .unwrap()
                .rsplit('-')
                .next()
                .unwrap();
            *counts
                .entry((row["mode"].as_str().unwrap(), stage))
                .or_insert(0) += 1;
        }
        println!("{key} {counts:?}");
    }
    if repair {
        gate(rows)?;
    }
    Ok(())
}
