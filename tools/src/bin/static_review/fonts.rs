//! Compare pinned TrueType outlines and foreground SVG paths in sampled font units.
use super::*;
const ICED: &str = "3997291f318a8bc06fa522f5579836fb3feb94df";
const FONT: &str = "29d4e3ff028fc850a21b5eaafde0a83f22f59cf1";
const FONTELLO: &str = "fontello/awesome-uni.font";
const GLYPHS: [(&str, &str); 7] = [
    ("down-dir", "ba315b0d1e5ee26ec75c4a970b710321e9cc0e3f"),
    ("logo", "459b7fbb5a5a676f53dd7561814167576fcaca55"),
    ("up-open", "c41627e79f3ca1caa288ad59658066e40ac66c2e"),
    ("down-open", "29ae2ed277db85fdec0502ecc7674a6ed5574233"),
    ("left-open", "be6aa57538261c6a94fa6149d16f7c08993c7b0e"),
    ("right-open", "ee7831f91a5ee33ecb1c8adc2666556763f6ef5b"),
    ("ok", "8343533f51edef14cd72f78d8f909e8c7fa18a9a"),
];
pub fn blob(data: &[u8], pin: &str) -> Result<()> {
    let mut file = tempfile::NamedTempFile::new()?;
    file.write_all(data)?;
    require(
        text(
            Command::new("git")
                .args(["hash-object", "--no-filters"])
                .arg(file.path()),
        )? == pin,
        "Git blob mismatch",
    )
}
fn fetch(repo: &str, rev: &str, path: &str, pin: &str) -> Result<Vec<u8>> {
    let b = capture(Command::new("curl").args([
        "-fsSL",
        "--max-time",
        "45",
        &format!("https://raw.githubusercontent.com/{repo}/{rev}/{path}"),
    ]))?;
    blob(&b, pin)?;
    Ok(b)
}
fn short(b: &[u8], i: usize) -> usize {
    u16::from_be_bytes(b[i..i + 2].try_into().unwrap()) as usize
}
fn long(b: &[u8], i: usize) -> usize {
    u32::from_be_bytes(b[i..i + 4].try_into().unwrap()) as usize
}
type Tables<'a> = Map<&'a str, &'a [u8]>;
fn tables(b: &[u8]) -> Tables<'_> {
    (0..short(b, 4))
        .map(|i| {
            let p = 12 + 16 * i;
            let at = long(b, p + 8);
            (
                std::str::from_utf8(&b[p..p + 4]).unwrap(),
                &b[at..at + long(b, p + 12)],
            )
        })
        .collect()
}
pub fn names(b: &[u8]) -> Result<V> {
    let t = tables(b)["name"];
    let mut found = json!({});
    for j in 0..short(t, 2) {
        let at = 6 + j * 12;
        let id = short(t, at + 6);
        if short(t, at) == 3 && matches!(id, 0 | 1 | 5 | 13 | 14) {
            let start = short(t, 4) + short(t, at + 10);
            let words = t[start..start + short(t, at + 8)]
                .chunks_exact(2)
                .map(|a| short(a, 0) as u16)
                .collect::<Vec<_>>();
            let text = String::from_utf16(&words)?;
            found[id.to_string()] = json!(if text.chars().count() > 400 {
                format!("long text sha256 {}", sha(text.as_bytes()))
            } else {
                text
            });
        }
    }
    Ok(found)
}
pub fn sources() -> Result<V> {
    let catalog = String::from_utf8(fetch(
        FONTELLO,
        FONT,
        "config.yml",
        "6ad82cd0ff274d80c19acb5ad4c888d0704a7fec",
    )?)?;
    let mut ids = Map::new();
    let uid = Regex::new(r"uid: ([a-f0-9]{32})")?;
    for (key, _) in GLYPHS {
        if key == "logo" {
            continue;
        }
        let record = Regex::new(&format!(r"(?m)^  - css: {key}\n((?:    .*\n)+)"))?;
        let section = single(record.captures_iter(&catalog))?;
        ids.insert(key, single(uid.captures_iter(&section[1]))?[1].to_string());
    }
    require(ids.values().collect::<Set<_>>().len() == 6, "catalog")?;
    let rev = "1bac4ae1b449617f6db961da7b2fa9d1297d5c94";
    let cant = fetch(
        "GNOME/cantarell-fonts",
        rev,
        "ttf/Cantarell-Regular.ttf",
        "0d4fd9add3eba3cf0a038b22f5a54dee72eb647c",
    )?;
    let terms = fetch(
        "GNOME/cantarell-fonts",
        rev,
        "COPYING",
        "1c603c58746e8f83f2cc112dc17765ace7e3af2e",
    )?;
    require(
        sha(&cant) == "d15f25bcdaba2e25f54c32d4e29e68fedeb1b7a1d8fbc83f7c4475916e93b55f"
            && String::from_utf8_lossy(&terms).contains("SIL OPEN FONT LICENSE Version 1.1"),
        "Cantarell",
    )?;
    let actual = fetch(
        "iced-rs/iced",
        ICED,
        "graphics/fonts/FiraSans-Regular.ttf",
        "6f806474948b2cfc5f8fb3fcea4b49e67c49031a",
    )?;
    require(
        sha(&actual) == "3dabf3d48bf4599f95cffd92f99ea426a014d5311f52a5eb5ec3af265e97cd97",
        "Fira",
    )?;
    let mut candidates = vec![];
    for (repo, commit, path, pin) in [
        (
            "bBoxType/FiraSans",
            "60345166f6d51597264bed5b5570a895e951c45e",
            "Fira_Sans_4_2/Fonts/FiraSans_WEB_4203/Normal/Roman/FiraSans-Regular.ttf",
            "c93f9fcd2166dc4f7c23341874f9b95bb951654f",
        ),
        (
            "google/fonts",
            "ed7143b8f0c9587f9dcfbcdf5b34ec1a7bc07fca",
            "ofl/firasans/FiraSans-Regular.ttf",
            "7544de9cc8d102e1597dac2fb71951c2019a08cd",
        ),
    ] {
        let candidate = fetch(repo, commit, path, pin)?;
        let a = tables(&actual);
        let b = tables(&candidate);
        let (same, different): (Vec<_>, Vec<_>) = a
            .keys()
            .chain(b.keys())
            .copied()
            .collect::<Set<_>>()
            .into_iter()
            .partition(|k| a.get(k) == b.get(k));
        candidates.push(json!({"repo":repo,"commit":commit,"path":path,"git_blob":pin,"sha256":sha(&candidate),"exact":candidate==actual,"same_tables":same,"different_or_missing":different}));
    }
    Ok(
        json!({"catalog_candidates":ids,"rights":"OPEN","cantarell_commit":rev,"cantarell_sha256":sha(&cant),"copying_sha256":sha(&terms),"fira_candidates":candidates}),
    )
}
type Point = (f64, f64);
type Contour = Vec<Vec<Point>>;
fn codes(a: &[u8]) -> Map<usize, usize> {
    let mut result = Map::new();
    for i in 0..short(a, 2) {
        let b = &a[long(a, 8 + i * 8)..];
        if short(b, 0) != 4 {
            continue;
        }
        let n = short(b, 6) / 2;
        for j in 0..n {
            let start = short(b, 16 + 2 * n + 2 * j);
            let delta = short(b, 16 + 4 * n + 2 * j);
            let off = 16 + 6 * n + 2 * j;
            let r = short(b, off);
            for cp in start..(short(b, 14 + 2 * j) + 1).min(65535) {
                let gid = if r == 0 {
                    cp
                } else {
                    short(b, off + r + 2 * (cp - start))
                };
                result.insert(cp, (gid + delta) % 65536);
            }
        }
        break;
    }
    result
}
fn outline(t: &Tables, id: usize) -> Result<Vec<Contour>> {
    let at = |i| {
        if short(t["head"], 50) == 0 {
            2 * short(t["loca"], i * 2)
        } else {
            long(t["loca"], i * 4)
        }
    };
    let b = &t["glyf"][at(id)..at(id + 1)];
    let n = short(b, 0);
    require((1..32768).contains(&n), "simple glyph")?;
    let ends = (0..n).map(|i| short(b, 10 + 2 * i)).collect::<Vec<_>>();
    let mut j = 12 + 2 * n + short(b, 10 + 2 * n);
    let mut flags = vec![];
    while flags.len() <= ends[n - 1] {
        let f = b[j];
        j += 1;
        let repeat = if f & 8 != 0 {
            j += 1;
            b[j - 1] as usize
        } else {
            0
        };
        flags.extend(std::iter::repeat_n(f, repeat + 1));
    }
    let mut axis = |bit: u8| {
        let mut pos = 0.;
        flags
            .iter()
            .map(|&f| {
                if f & bit != 0 {
                    pos += b[j] as f64 * if f & (bit * 8) != 0 { 1. } else { -1. };
                    j += 1
                } else if f & (bit * 8) == 0 {
                    pos += short(b, j) as i16 as f64;
                    j += 2
                }
                pos
            })
            .collect::<Vec<_>>()
    };
    let pts = axis(2).into_iter().zip(axis(4)).collect::<Vec<_>>();
    let mut start = 0;
    let mut result = vec![];
    for end in ends {
        require(flags[start] & 1 != 0, "first control")?;
        let mut a = pts[start];
        let mut control: Option<Point> = None;
        let mut contour = vec![];
        for i in (start + 1..=end).chain([start]) {
            let p = pts[i];
            if flags[i] & 1 != 0 {
                contour.push(match control.take() {
                    Some(q) => vec![a, q, p],
                    None => vec![a, p],
                });
                a = p
            } else if let Some(q) = control.replace(p) {
                let mid = ((p.0 + q.0) / 2., (p.1 + q.1) / 2.);
                contour.push(vec![a, q, mid]);
                a = mid
            }
        }
        result.push(contour);
        start = end + 1
    }
    Ok(result)
}
fn svg(doc: &str) -> Result<Vec<Contour>> {
    let path = doc
        .split_once("<path d=\"")
        .ok_or("path")?
        .1
        .split('"')
        .next()
        .unwrap();
    let re = Regex::new(r"[a-zA-Z]|-?[0-9.]+")?;
    let mut tokens = re.find_iter(path).map(|m| m.as_str()).peekable();
    let mut cmd = ' ';
    let zero = (0., 0.);
    let (mut start, mut prev, mut here) = (zero, zero, zero);
    let mut result: Vec<Contour> = vec![];
    while let Some(token) = tokens.peek() {
        if token.as_bytes()[0].is_ascii_alphabetic() {
            cmd = tokens.next().unwrap().chars().next().unwrap();
        }
        let origin = if cmd.is_lowercase() { here } else { zero };
        let mut num = || tokens.next().unwrap().parse::<f64>().unwrap();
        let mut pair = || (origin.0 + num(), origin.1 + num());
        let key = cmd.to_ascii_uppercase();
        let seg = match key {
            'M' => {
                here = pair();
                start = here;
                result.push(vec![]);
                cmd = if cmd == 'm' { 'l' } else { 'L' };
                continue;
            }
            'Z' => {
                if here != start {
                    result.last_mut().unwrap().push(vec![here, start]);
                }
                here = start;
                continue;
            }
            'H' => vec![here, (origin.0 + num(), here.1)],
            'L' => vec![here, pair()],
            'Q' => vec![here, pair(), pair()],
            'T' => vec![here, (2. * here.0 - prev.0, 2. * here.1 - prev.1), pair()],
            'C' => vec![here, pair(), pair(), pair()],
            _ => return Err("unexpected SVG command".into()),
        };
        here = *seg.last().unwrap();
        prev = if matches!(key, 'Q' | 'T') {
            seg[1]
        } else {
            here
        };
        result.last_mut().unwrap().push(seg);
    }
    Ok(result)
}
fn dist(a: Point, b: Point) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}
fn points(contour: Contour, transform: impl Fn(Point) -> Point) -> Vec<Point> {
    let mut result = vec![];
    for seg in contour {
        let nodes = seg.into_iter().map(&transform).collect::<Vec<_>>();
        let n = (2. * nodes.windows(2).map(|w| dist(w[0], w[1])).sum::<f64>())
            .ceil()
            .max(1.) as usize;
        for i in 0..n {
            let u = i as f64 / n as f64;
            let mut tmp = nodes.clone();
            while tmp.len() > 1 {
                for j in 0..tmp.len() - 1 {
                    let (a, b) = (tmp[j], tmp[j + 1]);
                    tmp[j] = (a.0 + u * (b.0 - a.0), a.1 + u * (b.1 - a.1));
                }
                tmp.pop();
            }
            result.push(tmp[0]);
        }
    }
    result
}
fn distance(a: &[Point], b: &[Point]) -> Result<f64> {
    let cell = |(x, y): Point| ((x / 8.).floor() as i32, (y / 8.).floor() as i32);
    let mut grid = Map::new();
    for &p in b {
        grid.entry(cell(p)).or_insert_with(Vec::new).push(p)
    }
    let mut worst = 0f64;
    for &p in a {
        let (x, y) = cell(p);
        let mut best = f64::INFINITY;
        for i in x - 1..=x + 1 {
            for j in y - 1..=y + 1 {
                for &q in grid.get(&(i, j)).into_iter().flatten() {
                    best = best.min(dist(p, q));
                }
            }
        }
        require(best < 8., "outside grid")?;
        worst = worst.max(best);
    }
    Ok(worst)
}
pub fn compare() -> Result<()> {
    let raw = fetch(
        "iced-rs/iced",
        ICED,
        "graphics/fonts/Iced-Icons.ttf",
        "f6b5a4edf585e8118f8fd28644719be0beacb1a7",
    )?;
    let t = tables(&raw);
    let mapping = codes(t["cmap"]);
    require(
        mapping.keys().copied().eq((0xe800..0xe806).chain([0xf00c])),
        "cmap",
    )?;
    for ((cp, id), (key, pin)) in mapping.into_iter().zip(GLYPHS) {
        let target = outline(&t, id)?;
        let logo = key == "logo";
        let doc = if logo {
            fetch("iced-rs/iced", ICED, "docs/logo-no-shadow.svg", pin)?
        } else {
            fetch(FONTELLO, FONT, &format!("src/svg/{key}.svg"), pin)?
        };
        let source = svg(std::str::from_utf8(&doc)?)?;
        let count = source.len();
        require(count == target.len(), "contours")?;
        let mut worst = 0f64;
        for (a, b) in source.into_iter().zip(target) {
            let left = points(a, |(x, y)| {
                if logo {
                    (
                        928. + (x - 182.62) * 856. / 111.34,
                        736. - (y - 65.747) * 856. / 111.34,
                    )
                } else {
                    (x, 850. - y)
                }
            });
            let right = points(b, |p| p);
            worst = worst
                .max(distance(&left, &right)?)
                .max(distance(&right, &left)?);
        }
        println!("U+{cp:04X} {key} {count} {worst:.4} sampled units, rights OPEN");
    }
    Ok(())
}
