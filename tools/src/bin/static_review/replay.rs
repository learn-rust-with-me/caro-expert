use super::*;

fn block<'a>(raw: &'a [u8], section: Option<&Section>, offset: usize) -> &'a [u8] {
    let Some(r) = section else { return &[] };
    if r.code || !r.stored || !r.label.starts_with(".rodata") || offset >= r.size {
        return &[];
    }
    let n = if r.flags & 16 != 0 {
        if r.flags & 32 != 0
            || r.stride == 0
            || !offset.is_multiple_of(r.stride)
            || offset + r.stride > r.size
        {
            return &[];
        }
        r.stride
    } else {
        r.size - offset
    };
    if n < 4 {
        return &[];
    }
    &raw[r.at + offset..r.at + offset + n]
}
pub(super) fn compare(
    image: &[u8],
    obj: &Object,
    dest: Option<i64>,
    block: &[u8],
) -> Result<&'static str> {
    let Some(d) = dest else { return Ok("UNTESTED") };
    if block.is_empty() {
        return Ok("UNTESTED");
    }
    if !obj.sections.values().any(|r| {
        r.label == ".rodata"
            && r.stored
            && d >= r.va as i64
            && d + block.len() as i64 <= (r.va + r.size) as i64
    }) {
        return Ok("OUT_OF_RANGE");
    }
    let p = file_at(obj, d as usize, block.len())?;
    Ok(if &image[p..p + block.len()] == block {
        "EQUAL"
    } else {
        "DIFFERENT"
    })
}
fn unique(slots: &Slots, name: &str) -> Option<usize> {
    slots
        .get(name)
        .filter(|v| v.len() == 1)
        .and_then(|v| v.first().copied())
}
const HEADER: [&str; 16] = [
    "platform",
    "member",
    "section",
    "offset",
    "kind",
    "symbol",
    "place",
    "encoded",
    "addend",
    "candidate",
    "expected",
    "region",
    "outcome",
    "block_size",
    "block_sha256",
    "block_check",
];
fn replay(
    platform: &str,
    objects: &[(String, Vec<u8>)],
    rows: &[Row],
    sections: &mut csv::Writer<fs::File>,
    records: &mut csv::Writer<fs::File>,
) -> Result<()> {
    let windows = platform == WIN;
    let parse = if windows { coff } else { elf };
    let image = fs::read(format!("{platform}.bin"))?;
    require(
        p009::pins()[platform]["binary_sha"] == sha(&image),
        "image hash",
    )?;
    let obj = parse(&image, true)?;
    let targets = obj
        .sections
        .values()
        .filter(|r| r.code && r.stored)
        .map(|r| (r.at, &image[r.at..r.at + r.size]))
        .collect::<Vec<_>>();
    require(!targets.is_empty(), "no targets")?;
    let mut defined = Slots::new();
    let mut external = Slots::new();
    for (name, index, va) in obj.symbols.values() {
        if !name.is_empty() && obj.sections.contains_key(index) {
            defined.entry(name.clone()).or_default().insert(*va);
        }
    }
    let slots = if windows {
        iat(&image, &obj)?
    } else {
        plt(
            &image,
            &obj,
            &text(Command::new("readelf").args(["-rW", "linux-x64.bin"]))?,
        )?
    };
    let mut matched = Map::new();
    let mut data = Map::new();
    let mut pending = vec![];
    let mut indexed = rows
        .iter()
        .filter(|r| r["platform"] == platform)
        .map(|r| ((r["member"].clone(), r["section"].clone()), r))
        .collect::<Map<_, _>>();
    for (member, raw) in objects {
        let layout = parse(raw, false)?;
        let hash = sha(raw);
        for i in layout
            .fixes
            .values()
            .flatten()
            .map(|f| f.symbol.1)
            .collect::<Set<_>>()
        {
            let Some(r) = layout.sections.get(&i) else {
                continue;
            };
            if r.code || !r.stored || r.size < 32 {
                continue;
            }
            let bytes = &raw[r.at..r.at + r.size];
            if !diverse(bytes) {
                continue;
            }
            let mut hits = vec![];
            for t in obj
                .sections
                .values()
                .filter(|t| t.stored && !t.code && t.size >= r.size)
            {
                let end = (t.at + t.size).min(image.len());
                hits.extend(
                    offsets(&image[t.at..end], bytes)?
                        .into_iter()
                        .map(|x| x + t.va),
                );
            }
            if hits.len() == 1 {
                data.insert((member, i), hits[0]);
            }
        }
        for (&index, section) in &layout.sections {
            if !section.stored || !section.code || section.size == 0 {
                continue;
            }
            let r = indexed
                .remove(&(member.clone(), section.label.clone()))
                .ok_or("unknown section")?;
            let body = raw
                .get(section.at..section.at + section.size)
                .ok_or("truncated section")?;
            let fixes = layout
                .fixes
                .get(&index)
                .map(Vec::as_slice)
                .unwrap_or_default();
            let (status, full, _) = locate(body, &targets, vec![])?;
            let (review, fixed, count) = if fixes.is_empty() {
                ("NO_RELOCATIONS", None, None)
            } else {
                require(
                    full.is_none() && status == "NO_FULL_SPAN",
                    "unexpected full span",
                )?;
                locate(body, &targets, fixes.iter().map(|f| f.pos).collect())?
            };
            let line = [
                platform,
                member,
                &hash,
                &section.label,
                &section.size.to_string(),
                &fixes.len().to_string(),
                &sha(body),
                status,
                &opt(full),
                review,
                &opt(fixed),
                &opt(count),
            ];
            let columns = [
                "platform",
                "member",
                "member_sha256",
                "section",
                "size",
                "relocations",
                "code_sha256",
                "status",
                "file_offset",
                "relocation_review",
                "fixed_offset",
                "bytes_compared",
            ];
            require(
                columns.iter().zip(line).all(|(k, v)| r[*k] == v),
                format!("section drift {member} {}", section.label),
            )?;
            sections.write_record(line)?;
            let Some(at) = full.or(fixed) else { continue };
            let span = &image[at..at + section.size];
            let allowed = fixes
                .iter()
                .flat_map(|f| f.pos..f.pos + 4)
                .collect::<Set<_>>();
            require(
                body.iter()
                    .zip(span)
                    .enumerate()
                    .all(|(i, (a, b))| a == b || allowed.contains(&i))
                    && count.unwrap_or(section.size) == section.size - allowed.len(),
                "fixed drift",
            )?;
            if status == "LOW_SPECIFICITY" {
                require(section.size < 64, "short control")?;
                continue;
            }
            let va = single(
                obj.sections
                    .values()
                    .filter(|x| {
                        x.code && x.stored && at >= x.at && at + section.size <= x.at + x.size
                    })
                    .map(|x| x.va + at - x.at),
            )?;
            matched.insert((member, index), va);
            for f in fixes {
                let section_ref = layout.sections.get(&f.symbol.1);
                pending.push((
                    member,
                    section.label.clone(),
                    f.pos,
                    f.kind,
                    f.symbol.clone(),
                    f.addend,
                    va + f.pos,
                    dword(span, f.pos) as i32 as i64,
                    section_ref.map(|x| x.label.clone()).unwrap_or_default(),
                    block(raw, section_ref, f.symbol.2),
                ));
            }
        }
        for (name, i, value) in layout.symbols.values() {
            if !name.is_empty()
                && let Some(at) = matched.get(&(member, *i))
            {
                external.entry(name.clone()).or_default().insert(at + value);
            }
        }
    }
    require(
        indexed.is_empty()
            && (matched.len(), pending.len()) == if windows { (12, 518) } else { (73, 821) },
        "scope",
    )?;
    for (member, label, pos, kind, (name, i, value), addend, place, encoded, section, bytes) in
        pending
    {
        let dest = destination(platform, kind, place as i64, encoded, addend)?;
        let (basis, expected) = if let Some(at) = matched.get(&(member, i)) {
            ("SECTION", Some(at + value))
        } else if let Some(at) = data.get(&(member, i)) {
            ("DATA", Some(at + value))
        } else if let Some(at) = unique(&defined, &name) {
            ("SYMBOL", Some(at))
        } else if (windows || kind == 4)
            && let Some(at) = unique(&slots, &name)
        {
            (if windows { "IAT" } else { "PLT" }, Some(at))
        } else if windows && i == 0 && name.starts_with("ring_core_") {
            ("EXTERNAL", unique(&external, &name))
        } else if !windows
            && name.is_empty()
            && let Some(sym) = section.strip_prefix(".text.")
        {
            ("SECTION_NAME", unique(&defined, sym).map(|a| a + value))
        } else {
            ("", None)
        };
        let region = obj
            .sections
            .values()
            .filter(|r| dest.is_some_and(|d| d >= r.va as i64 && d < ((r.va + r.size) as i64)))
            .map(|r| r.label.as_str())
            .collect::<Vec<_>>()
            .join("|");
        let comparison = if !windows && expected.is_none() && kind == 2 {
            compare(&image, &obj, dest, bytes)?
        } else {
            "UNTESTED"
        };
        let checked = comparison != "UNTESTED";
        records.write_record([
            platform,
            member,
            &label,
            &pos.to_string(),
            &kind.to_string(),
            &name,
            &place.to_string(),
            &encoded.to_string(),
            &addend.to_string(),
            &opt(dest),
            &opt(expected),
            &region,
            &outcome(dest, expected, basis, &region),
            &opt(checked.then_some(bytes.len())),
            &opt(checked.then(|| sha(bytes))),
            comparison,
        ])?;
    }
    Ok(())
}
pub(super) fn review() -> Result<()> {
    let reference = Path::new(REF);
    let out = Path::new(OUT);
    let rows = frozen(&fs::read(reference.join("ring-sections.csv"))?)?;
    let native = parse(&fs::read(reference.join("native.json"))?)?;
    let events = fs::read_to_string("ring-build.jsonl")?
        .lines()
        .map(|l| parse(l.as_bytes()))
        .collect::<Result<Vec<_>>>()?;
    let lib = core(&events)?;
    let digest = file_sha(&lib)?;
    require(
        native["object_scope"]["linux_probe_archive"] == digest,
        "probe archive identity",
    )?;
    let list = text(Command::new("ar").arg("t").arg(&lib))?;
    let names = list.lines().collect::<Vec<_>>();
    require(
        native["object_scope"]["linux_members"] == json!(names)
            && names.iter().collect::<Set<_>>().len() == names.len(),
        "Linux members",
    )?;
    let linux = names
        .iter()
        .map(|n| {
            Ok((
                n.to_string(),
                capture(Command::new("ar").arg("p").arg(&lib).arg(n))?,
            ))
        })
        .collect::<Result<Vec<_>>>()?;
    let files = unpack("ring-0.17.14", RING)?;
    let map = csv_rows(&fs::read(reference.join("ring-notices.csv"))?)?;
    for r in &map {
        for field in ["candidate", "generator", "notice"] {
            let path = &r[&format!("{field}_path")];
            require(
                r[&format!("{field}_sha256")]
                    == if path.is_empty() {
                        String::new()
                    } else {
                        sha(&files[path])
                    },
                "source map",
            )?
        }
    }
    let mut win = files
        .into_iter()
        .filter(|(k, _)| {
            k.starts_with("pregenerated/") && k.contains("x86_64") && k.ends_with("-nasm.o")
        })
        .collect::<Vec<_>>();
    win.sort_by_key(|(n, _)| rows.iter().position(|r| r["member"] == *n));
    let seen = win
        .iter()
        .map(|(n, _)| (WIN, n))
        .chain(linux.iter().map(|(n, _)| (LIN, n)))
        .collect::<Set<_>>();
    require(
        win.len() == 12
            && seen.len() == 41
            && map.len() == 41
            && seen
                == map
                    .iter()
                    .map(|r| (r["platform"].as_str(), &r["object"]))
                    .collect(),
        "object coverage",
    )?;
    let mut sections = writer("ring-sections.csv")?;
    let mut records = writer("relocations.csv")?;
    sections.write_record([
        "platform",
        "member",
        "member_sha256",
        "section",
        "size",
        "relocations",
        "code_sha256",
        "status",
        "file_offset",
        "relocation_review",
        "fixed_offset",
        "bytes_compared",
    ])?;
    records.write_record(HEADER)?;
    replay(WIN, &win, &rows, &mut sections, &mut records)?;
    replay(LIN, &linux, &rows, &mut sections, &mut records)?;
    sections.flush()?;
    records.flush()?;
    verify(
        &frozen(&fs::read(out.join("ring-sections.csv"))?)?,
        &csv_rows(&fs::read(out.join("relocations.csv"))?)?,
    )?;
    let mut current = parse(&fs::read(out.join("native.json"))?)?;
    current["object_scope"] = json!({"checked_utc":time::OffsetDateTime::now_utc().date().to_string(),"ring_crate_sha256":RING,"windows_locked_coff":win.len(),"linux_probe_archive":digest,"linux_members":names,"historical_linker":"NOT_ATTESTED","scope":"Compare full executable sections and separately record fixed-byte correspondence excluding typed relocation fields. A unique occurrence is not a unique source or proof of execution."});
    put(out, "native.json", &current)?;
    println!("41 objects, 108 sections and 1339 fields. Link history OPEN.");
    Ok(())
}
