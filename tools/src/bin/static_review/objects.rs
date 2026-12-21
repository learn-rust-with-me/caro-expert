//! Read pinned AMD64 objects and images, distinguishing whole sections from fixed spans.
use super::*;
const TABLE: &str = "959b77f8da0ce1d22792214fe407ee2b2083deac562c072097616d5836ad8c69";
const RING: &str = "a4689e6c2294d81e88dc6261c768b63bc4fcdb852be6d1352498b114f61383b7";
const REF: &str = "docs/evidence/p0104e";
#[derive(Default, Clone)]
struct Section {
    label: String,
    va: usize,
    at: usize,
    size: usize,
    code: bool,
    stored: bool,
    flags: usize,
    stride: usize,
}
type Symbol = (String, usize, usize);
struct Fix {
    pos: usize,
    kind: usize,
    symbol: Symbol,
    addend: i64,
}
#[derive(Default)]
struct Object {
    sections: Map<usize, Section>,
    symbols: Map<(usize, usize), Symbol>,
    fixes: Map<usize, Vec<Fix>>,
}
type Slots = Map<String, Set<usize>>;
fn word(b: &[u8], p: usize) -> usize {
    u16::from_le_bytes(b[p..p + 2].try_into().unwrap()) as usize
}
fn dword(b: &[u8], p: usize) -> usize {
    u32::from_le_bytes(b[p..p + 4].try_into().unwrap()) as usize
}
fn qword(b: &[u8], p: usize) -> usize {
    u64::from_le_bytes(b[p..p + 8].try_into().unwrap()) as usize
}
fn label(b: &[u8]) -> Result<String> {
    Ok(std::str::from_utf8(b.split(|&c| c == 0).next().unwrap())?.to_owned())
}
fn elf(b: &[u8], image: bool) -> Result<Object> {
    require(
        b.len() >= 64
            && b.starts_with(b"\x7fELF\x02\x01")
            && word(b, 18) == 62
            && if image {
                matches!(word(b, 16), 2 | 3)
            } else {
                word(b, 16) == 1
            },
        "ELF x64",
    )?;
    let mut obj = Object::default();
    let base = qword(b, 40);
    let count = word(b, 60);
    let idx = word(b, 62);
    require(
        word(b, 58) == 64 && idx > 0 && idx < count && base + 64 * count <= b.len(),
        "ELF headers",
    )?;
    let offset = |i: usize| qword(b, base + 64 * i + 24);
    for i in 0..count {
        let p = base + 64 * i;
        let kind = dword(b, p + 4);
        let flags = qword(b, p + 8);
        let at = offset(i);
        let size = qword(b, p + 32);
        let stride = qword(b, p + 56);
        if flags & 2 != 0 && size != 0 {
            obj.sections.insert(
                i,
                Section {
                    label: label(&b[offset(idx) + dword(b, p)..])?,
                    va: qword(b, p + 16),
                    at,
                    size,
                    code: flags & 4 != 0,
                    stored: kind != 8,
                    flags,
                    stride,
                },
            );
        }
        if kind == 2 {
            require(stride == 24 && size % 24 == 0, "ELF symbol stride")?;
            let names = offset(dword(b, p + 40));
            for j in 0..size / 24 {
                let entry = at + 24 * j;
                obj.symbols.insert(
                    (i, j),
                    (
                        label(&b[names + dword(b, entry)..])?,
                        word(b, entry + 6),
                        qword(b, entry + 8),
                    ),
                );
            }
        }
    }
    for i in 0..count {
        let p = base + 64 * i;
        let kind = dword(b, p + 4);
        let target = dword(b, p + 44);
        if !matches!(kind, 4 | 9) || !obj.sections.get(&target).is_some_and(|x| x.code) {
            continue;
        }
        require(
            kind == 4 && qword(b, p + 56) == 24 && qword(b, p + 32) % 24 == 0,
            "ELF RELA",
        )?;
        for j in 0..qword(b, p + 32) / 24 {
            let a = offset(i) + 24 * j;
            let code = dword(b, a + 8);
            require(
                matches!(code, 2 | 4 | 9 | 10 | 11 | 41 | 42),
                "unsupported relocation",
            )?;
            obj.fixes.entry(target).or_default().push(Fix {
                pos: qword(b, a),
                kind: code,
                symbol: obj.symbols[&(dword(b, p + 40), dword(b, a + 12))].clone(),
                addend: qword(b, a + 16) as i64,
            });
        }
    }
    Ok(obj)
}
fn coff(b: &[u8], image: bool) -> Result<Object> {
    let mut obj = Object::default();
    let p = if image {
        require(b.len() >= 64 && b.starts_with(b"MZ"), "DOS")?;
        let pe = dword(b, 60);
        require(b.get(pe..pe + 4) == Some(b"PE\0\0"), "PE")?;
        pe + 4
    } else {
        0
    };
    require(
        b.len() >= p + 20
            && word(b, p) == 0x8664
            && word(b, p + 2) > 0
            && (word(b, p + 16) > 0) == image,
        "COFF",
    )?;
    let table = dword(b, p + 8);
    let count = dword(b, p + 12);
    let mut i = 0;
    while i < count {
        let a = table + i * 18;
        let name = if dword(b, a) == 0 {
            label(&b[table + count * 18 + dword(b, a + 4)..])?
        } else {
            label(&b[a..a + 8])?
        };
        obj.symbols
            .insert((0, i), (name, word(b, a + 12), dword(b, a + 8)));
        i += 1 + b[a + 17] as usize;
    }
    for j in 1..=word(b, p + 2) {
        let a = p + 20 + word(b, p + 16) + 40 * (j - 1);
        let raw = dword(b, a + 16);
        let at = dword(b, a + 20);
        let code = dword(b, a + 36) & 0x20000000 != 0;
        obj.sections.insert(
            j,
            Section {
                label: label(&b[a..a + 8])?,
                va: dword(b, a + 12),
                at,
                size: if image && dword(b, a + 8) > 0 {
                    dword(b, a + 8)
                } else {
                    raw
                },
                code,
                stored: raw != 0,
                ..Default::default()
            },
        );
        if !image && code {
            for k in 0..word(b, a + 32) {
                let off = dword(b, a + 24) + 10 * k;
                let pos = dword(b, off);
                require(word(b, off + 8) == 4, "COFF REL32")?;
                obj.fixes.entry(j).or_default().push(Fix {
                    pos,
                    kind: 4,
                    symbol: obj.symbols[&(0, dword(b, off + 4))].clone(),
                    addend: dword(b, at + pos) as i32 as i64,
                });
            }
        }
    }
    Ok(obj)
}
fn file_at(obj: &Object, address: usize, size: usize) -> Result<usize> {
    single(
        obj.sections
            .values()
            .filter(|r| r.stored && address >= r.va && address + size <= r.va + r.size)
            .map(|r| r.at + address - r.va),
    )
}
fn iat(image: &[u8], obj: &Object) -> Result<Slots> {
    let pe = dword(image, 60);
    require(word(image, pe + 24) == 0x20b, "PE32+")?;
    let size = dword(image, pe + 148);
    let start = file_at(obj, dword(image, pe + 144), size)?;
    let mut slots = Slots::new();
    for j in 0..size / 20 {
        let p = start + j * 20;
        if dword(image, p + 12) == 0 {
            return Ok(slots);
        }
        let iat = dword(image, p + 16);
        let lookup = match dword(image, p) {
            0 => iat,
            x => x,
        };
        for k in 0..65536 {
            let thunk = qword(image, file_at(obj, lookup + 8 * k, 8)?);
            if thunk == 0 {
                break;
            }
            require(k < 65535, "import list")?;
            if thunk >> 63 == 0 {
                let name = label(&image[file_at(obj, thunk, 3)? + 2..])?;
                slots
                    .entry(format!("__imp_{name}"))
                    .or_default()
                    .insert(iat + k * 8);
            }
        }
    }
    Err("unterminated import table".into())
}
fn plt(image: &[u8], obj: &Object, report: &str) -> Result<Slots> {
    let mut names = Map::new();
    let mut slots = Slots::new();
    for line in report.lines() {
        let words = line.split_whitespace().collect::<Vec<_>>();
        if words.len() >= 5 && words[2] == "R_X86_64_JUMP_SLOT" {
            names.insert(
                i64::from_str_radix(words[0], 16)?,
                words[4].split('@').next().unwrap(),
            );
        }
    }
    for r in obj
        .sections
        .values()
        .filter(|r| matches!(r.label.as_str(), ".plt" | ".plt.sec"))
    {
        for i in (0..r.size.saturating_sub(5)).step_by(16) {
            let mut p = r.at + i;
            if image[p..].starts_with(b"\xf3\x0f\x1e\xfa") {
                p += 4
            }
            if image[p..].starts_with(b"\xff\x25") {
                let cell = (r.va + p - r.at + 6) as i64 + dword(image, p + 2) as i32 as i64;
                if let Some(&name) = names.get(&cell) {
                    slots.entry(name.into()).or_default().insert(r.va + i);
                }
            }
        }
    }
    Ok(slots)
}
fn destination(
    platform: &str,
    kind: usize,
    place: i64,
    encoded: i64,
    addend: i64,
) -> Result<Option<i64>> {
    Ok(match (platform, kind) {
        (WIN, 4) => Some(place + 4 + encoded - addend),
        (LIN, 2 | 4) => Some(place + encoded - addend),
        (LIN, 10) => Some((encoded & 0xffffffff) - addend),
        (LIN, 11) => Some(encoded - addend),
        (LIN, 9 | 41 | 42) => None,
        _ => return Err("unsupported relocation".into()),
    })
}
fn spans(size: usize, mut fields: Vec<usize>) -> Result<Vec<std::ops::Range<usize>>> {
    fields.sort_unstable();
    let mut start = 0;
    let mut result = vec![];
    for p in fields {
        require(p >= start && p < size && size - p >= 4, "relocation bounds")?;
        if start < p {
            result.push(start..p)
        }
        start = p + 4;
    }
    if start < size {
        result.push(start..size)
    }
    Ok(result)
}
fn diverse(data: &[u8]) -> bool {
    let mut seen = [false; 256];
    let mut n = 0;
    for &x in data {
        if !std::mem::replace(&mut seen[x as usize], true) {
            n += 1;
            if n >= 12 {
                return true;
            }
        }
    }
    false
}
fn locate(
    body: &[u8],
    targets: &[(usize, &[u8])],
    fields: Vec<usize>,
) -> Result<(&'static str, Option<usize>, Option<usize>)> {
    let fixed = !fields.is_empty();
    let ranges = spans(body.len(), fields)?;
    let count = ranges.iter().map(|r| r.len()).sum::<usize>();
    let compared = fixed.then_some(count);
    if fixed
        && (count < 64
            || !ranges
                .iter()
                .any(|r| r.len() >= 32 && diverse(&body[r.clone()])))
    {
        return Ok(("LOW_SPECIFICITY", None, compared));
    }
    let anchor = ranges
        .iter()
        .max_by_key(|r| r.len())
        .ok_or("missing section")?;
    let mut hit = None;
    for &(base, target) in targets {
        for cursor in offsets(target, &body[anchor.clone()])? {
            if let Some(start) = cursor.checked_sub(anchor.start)
                && start + body.len() <= target.len()
                && ranges
                    .iter()
                    .all(|r| body[r.clone()] == target[start + r.start..start + r.end])
                && hit.replace(base + start).is_some()
            {
                return Ok(("AMBIGUOUS", None, compared));
            }
        }
    }
    let status = match (fixed, hit) {
        (true, Some(_)) => "UNIQUE_FIXED_BYTES",
        (true, None) => "NO_FIXED_MATCH",
        (false, None) => "NO_FULL_SPAN",
        _ if count < 64 || !diverse(body) => "LOW_SPECIFICITY",
        _ => "UNIQUE_FULL_SPAN",
    };
    Ok((status, hit, compared))
}
pub fn frozen(b: &[u8]) -> Result<Vec<Row>> {
    require(sha(b) == TABLE, "section identity")?;
    let rows = csv_rows(b)?;
    require(
        rows.len() == 108 && rows.iter().map(key).collect::<Set<_>>().len() == 108,
        "sections",
    )?;
    Ok(rows)
}
fn key(r: &Row) -> (&str, &str, &str) {
    (&r["platform"], &r["member"], &r["section"])
}
fn opt<T: ToString>(v: Option<T>) -> String {
    v.map(|x| x.to_string()).unwrap_or_default()
}
fn outcome(addr: Option<i64>, expected: Option<usize>, basis: &str, region: &str) -> String {
    match (addr, expected) {
        (None, _) => "GOT_OR_RELAXATION_OPEN".into(),
        (Some(d), Some(e)) => format!(
            "{basis}_{}",
            if d == e as i64 {
                "MATCH"
            } else {
                "CONFLICT_OPEN"
            }
        ),
        _ if region.is_empty() => "UNMAPPED_OPEN".into(),
        _ => "MAPPED_ONLY".into(),
    }
}
pub fn verify(rows: &[Row], records: &[Row]) -> Result<()> {
    let mut groups = Map::new();
    let hex = Regex::new("^[a-f0-9]{64}$")?;
    for r in records {
        let addr = destination(
            &r["platform"],
            r["kind"].parse()?,
            r["place"].parse()?,
            r["encoded"].parse()?,
            r["addend"].parse()?,
        )?;
        let expected = if r["expected"].is_empty() {
            None
        } else {
            Some(r["expected"].parse()?)
        };
        require(
            r["candidate"] == opt(addr)
                && [
                    "SECTION",
                    "SYMBOL",
                    "DATA",
                    "PLT",
                    "IAT",
                    "EXTERNAL",
                    "SECTION_NAME",
                ]
                .iter()
                .any(|basis| r["outcome"] == outcome(addr, expected, basis, &r["region"])),
            "candidate arithmetic or comparison",
        )?;
        if r["block_check"] == "UNTESTED" {
            require(
                r["block_size"].is_empty() && r["block_sha256"].is_empty(),
                "unexpected block",
            )?
        } else {
            require(
                matches!(
                    r["block_check"].as_str(),
                    "EQUAL" | "DIFFERENT" | "OUT_OF_RANGE"
                ) && r["outcome"] == "MAPPED_ONLY"
                    && r["block_size"].parse::<usize>()? >= 4
                    && hex.is_match(&r["block_sha256"]),
                "block",
            )?
        }
        groups
            .entry(key(r))
            .or_insert_with(Vec::new)
            .push(r["offset"].parse::<usize>()?);
    }
    for r in rows
        .iter()
        .filter(|x| x["relocation_review"] == "UNIQUE_FIXED_BYTES")
    {
        let fields = groups.remove(&key(r)).ok_or("missing section")?;
        require(
            fields.len() == r["relocations"].parse::<usize>()?,
            "field count",
        )?;
        spans(r["size"].parse()?, fields)?;
    }
    require(groups.is_empty(), "unmatched section")
}
fn core(events: &[V]) -> Result<PathBuf> {
    let event = single(events.iter().filter(|e| {
        e["reason"] == "build-script-executed"
            && e["linked_libs"]
                .as_array()
                .is_some_and(|libs| libs.contains(&json!("static=ring_core_0_17_14_")))
    }))?;
    let lib = Path::new(s(&event["out_dir"])?).join("libring_core_0_17_14_.a");
    require(fs::read(&lib)?.starts_with(b"!<arch>\n"), "archive")?;
    Ok(lib)
}
#[path = "replay.rs"]
mod replay;
pub fn review() -> Result<()> {
    replay::review()
}
#[cfg(test)]
#[path = "object_tests.rs"]
mod tests;
