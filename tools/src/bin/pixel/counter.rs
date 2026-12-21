use super::*;
const ARCHIVE: &str = "f8ef2f254ffc3ebc956246ee355098762f75db3476a4dd6f4252612ab4dc088f";
const COST: &str = "887f4aca51ed324c2a50536000e6d834213f77e198bfa7e9a229d4ea9a2d3778";
pub fn record() -> Result<Value> {
    let data: Value = serde_json::from_slice(&fs::read(
        root().join("docs/evidence/p011-cost/counter-review.json"),
    )?)?;
    Ok(data["counter"].clone())
}
pub fn elf(data: &[u8]) -> Result<String> {
    require(
        data.len() >= 64
            && data.starts_with(b"\x7fELF\x02\x01\x01")
            && data[16..20] == [3, 0, 62, 0],
        "ELF",
    )?;
    let field = |i: usize| u64::from_le_bytes(data[i..i + 8].try_into().unwrap());
    let offset = usize::try_from(field(32))?;
    let n = u16::from_le_bytes([data[56], data[57]]) as usize;
    require(
        data[54..56] == [56, 0]
            && offset
                .checked_add(56 * n)
                .is_some_and(|end| end <= data.len()),
        "program headers",
    )?;
    let mut executable = false;
    for i in (offset..offset + n * 56).step_by(56) {
        if data[i..i + 4] == [1, 0, 0, 0] {
            executable |= data[i + 4] & 1 != 0;
            require(
                field(i + 32) <= field(i + 40)
                    && field(i + 8)
                        .checked_add(field(i + 32))
                        .is_some_and(|end| end <= data.len() as u64),
                "load segment",
            )?;
        }
    }
    require(executable, "executable segment")?;
    Ok(sha(data))
}
fn compare_all(
    mut read: impl FnMut(&str) -> Result<Frame>,
    expected: Option<&Value>,
) -> Result<Vec<Value>> {
    let mut results = vec![];
    for mode in MODES {
        let mut outside = vec![];
        let mut unequal = vec![];
        for b in 0..4 {
            for shot in
                std::iter::once("initial".to_string()).chain((-1..8).map(|i| format!("first-{i}")))
            {
                let [old, new] =
                    VERSIONS.map(|n| read(&format!("timing/{b}/{n}-{mode}/{shot}.png")));
                let (old, new) = (old?, new?);
                require(old != new, "missing counter movement")?;
                let mut diff = difference(&old, &new, true);
                if !diff.is_null() {
                    diff["block"] = json!(b);
                    diff["image"] = json!(shot);
                    outside.push(diff);
                }
                if expected.is_none() {
                    let (before, after) = (extent(&old)?, extent(&new)?);
                    location(before, after)?;
                    let pixels = old
                        .pixels
                        .iter()
                        .zip(&new.pixels)
                        .filter(|(a, b)| a != b)
                        .count();
                    results.push(json!([mode, b, shot, before, after, pixels]));
                }
            }
        }
        for version in VERSIONS {
            for b in 0..8 {
                for i in -1..=1 {
                    let shot = format!("first-{i}");
                    let [a, binary] =
                        KINDS.map(|k| read(&format!("native/{b}/{version}-{k}-{mode}/{shot}.png")));
                    let mut diff = difference(&a?, &binary?, false);
                    if !diff.is_null() {
                        diff["version"] = json!(version);
                        diff["block"] = json!(b);
                        diff["image"] = json!(shot);
                        unequal.push(diff);
                    }
                }
            }
        }
        if let Some(record) = expected {
            let target = &record["modes"][mode];
            require(
                outside.len() == 36 && target["outside_count"] == json!(outside),
                "non-counter replay",
            )?;
            require(
                unequal.len() == if mode == "Engine" { 9 } else { 0 }
                    && target["control_probe_mismatches"] == json!(unequal),
                "native replay",
            )?;
        } else {
            require(
                outside.is_empty() && unequal.is_empty(),
                "unexpected counter or probe pixels",
            )?;
        }
        println!(
            "{mode}: {} outside-count changes and {} probe differences",
            outside.len(),
            unequal.len()
        );
    }
    Ok(results)
}
pub fn replay(path: &Path) -> Result<()> {
    let record = record()?;
    let mut z = frame::zip(path, ARCHIVE)?;
    require(
        record["head"] == std::str::from_utf8(&member(&mut z, "head.txt")?)?.trim(),
        "commit",
    )?;
    for (name, digest) in record["sha"].as_object().ok_or("binary hashes")? {
        require(*digest == elf(&member(&mut z, name)?)?, name)?;
    }
    for phase in ["timing", "native"] {
        let report: Value =
            serde_json::from_slice(&member(&mut z, &format!("{phase}/report.json"))?)?;
        require(
            report["head"] == record["head"]
                && report["run"] == "49725863457"
                && report["attempt"] == "1"
                && report["status"] == "OBSERVED",
            "run",
        )?;
    }
    compare_all(|name| rgb(&member(&mut z, name)?), Some(&record))?;
    Ok(())
}
pub fn run(dir: &Path) -> Result<()> {
    let out = Path::new("counter");
    let mut z = frame::zip(&dir.join("frozen.zip"), COST)?;
    require(
        std::str::from_utf8(&member(&mut z, "head.txt")?)?.trim()
            == "165289b5594a28a6aba90234aab6134bf67ede5d",
        "cost run",
    )?;
    require(
        member(&mut z, "rustc.txt")? == fs::read(out.join("rustc.txt"))?,
        "compiler mismatch",
    )?;
    let parse = |data: &[u8]| serde_json::from_slice::<Value>(data);
    require(
        parse(&member(&mut z, "refined-source/instrumentation.json")?)?
            == parse(&fs::read(out.join("compact-source/instrumentation.json"))?)?,
        "instrumentation mismatch",
    )?;
    for (kind, pin) in KINDS.into_iter().zip([
        "7bf2dbc97d6ac583b442cc86365a02023b1021ceb114324a9ce1886cbc911c8b",
        "8deb9c9fa376f3c1098de391eadcff86f58b2d3800bd6efbb50e0570027a0871",
    ]) {
        let name = format!("refined-{kind}");
        let bytes = member(&mut z, &name)?;
        require(sha(&bytes) == pin, "binary digest")?;
        fs::write(dir.join(&name), bytes)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(dir.join(name), fs::Permissions::from_mode(0o755))?;
        }
    }
    let mut hashes = json!({});
    let mut seen = BTreeSet::new();
    for name in STANDARD {
        let path = dir.join(name);
        let digest = elf(&fs::read(&path)?)?;
        require(seen.insert(digest.clone()), "binary collision")?;
        hashes[name] = json!(digest);
        fs::copy(&path, out.join(name))?;
        if let Some(version) = name.strip_suffix("-control") {
            fs::copy(path, dir.join(version))?;
        }
    }
    fs::write(out.join("builds.json"), json_bytes(&hashes)?)?;
    caro_tools::run(
        Command::new(
            env::current_exe()?.with_file_name(format!("p011-cost{}", env::consts::EXE_SUFFIX)),
        )
        .arg("counter")
        .arg(dir),
    )?;
    let rows = compare_all(|name| rgb(&fs::read(out.join(name))?), None)?;
    fs::write(out.join("counter-regression.json"), json_bytes(&rows)?)?;
    Ok(())
}
