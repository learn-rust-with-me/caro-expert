use super::*;
pub(super) fn bindings(report: &str) -> Result<V> {
    let mut out = json!({"WEAK":[],"GLOBAL":[]});
    for line in report
        .lines()
        .filter(|l| l.contains(" UND ") && l.contains("@GLIBC_"))
    {
        let p = line.split_whitespace().collect::<Vec<_>>();
        require(p.len() >= 8 && p[6] == "UND", "ELF binding")?;
        out[p[4]]
            .as_array_mut()
            .ok_or("unknown binding")?
            .push(json!(p[7]));
    }
    Ok(out)
}
pub(super) fn directories(pe: &str) -> Vec<&str> {
    let pattern = Regex::new(r"^\s*Entry\s+[\da-fA-F]+\s+[\da-fA-F]+\s+[\da-fA-F]+\s+").unwrap();
    pe.lines()
        .filter(|l| pattern.is_match(l))
        .map(str::trim)
        .collect()
}
pub fn inspect(images: &Files) -> Result<V> {
    let dump = |exe: &str, args: &[&str], platform: &str| -> Result<String> {
        Ok(String::from_utf8_lossy(&capture(
            Command::new(exe).args(args).arg(format!("{platform}.bin")),
        )?)
        .into_owned())
    };
    let pe = dump("objdump", &["-p"], WIN)?;
    let mut imports = Map::<&str, Vec<&str>>::new();
    for block in pe.split("DLL Name: ").skip(1) {
        let (dll, rest) = block.split_once('\n').ok_or("DLL")?;
        imports.entry(dll.trim()).or_default().extend(
            rest.split("\n\n")
                .next()
                .unwrap()
                .lines()
                .map(str::trim)
                .filter(|x| !x.is_empty()),
        );
    }
    require(
        imports
            .keys()
            .any(|k| k.eq_ignore_ascii_case("vcruntime140.dll")),
        "CRT",
    )?;
    let elf = |arg| dump("readelf", &[arg], LIN);
    let find = |arg, re: &str| -> Result<Vec<String>> {
        Ok(Regex::new(re)?
            .captures_iter(&elf(arg)?)
            .map(|c| c[1].to_owned())
            .collect())
    };
    let symbols = dump("readelf", &["-W", "--dyn-syms"], LIN)?;
    let ring = Regex::new("ring_core_|fiat_|curve25519|p256_mul")?;
    let mut out = json!({"pe_imports":imports,"pe_directories":directories(&pe),"needed":find("-Wd",r"Shared library: \[(.*?)\]")?,"interpreter":find("-Wl",r"Requesting program interpreter: (.*?)\]")?,"bindings":bindings(&symbols)?,
"undefined":symbols.lines().filter_map(|l|l.split_once(" UND ").map(|(_,x)|x.trim())).collect::<Vec<_>>(),
"version_needs":elf("-WV")?.split("Version needs section").last().unwrap().lines().collect::<Vec<_>>(),
"ring_symbol_candidates":elf("-Ws")?.lines().filter(|l|ring.is_match(l)).map(str::trim).collect::<Vec<_>>(),
"dynamic_closure":"NOT_RUN","host_vulnerabilities":"NOT_ASSESSED","literal_scope":"String candidates only, neither loaded nor exhaustive","fiat":[],"fonts":{}});
    let pattern = regex::bytes::Regex::new(
        r"(?i-u)(?:lib[A-Za-z0-9_.+-]{2,64}\.so(?:\.[0-9]+)*|[A-Za-z0-9_.-]{2,60}\.dll)\x00",
    )?;
    for (platform, b) in images {
        out[platform] = json!(
            pattern
                .find_iter(b)
                .map(|m| std::str::from_utf8(&b[m.start()..m.end() - 1]).unwrap())
                .collect::<Set<_>>()
        );
    }
    Ok(out)
}
fn imports(raw: &[u8], pe: &V) -> Result<V> {
    require(raw.starts_with(b"!<arch>\n"), "import library")?;
    let mut pos = 8;
    let mut exports = Set::new();
    let mut count = 0;
    while pos < raw.len() {
        let hdr = raw.get(pos..pos + 60).ok_or("member")?;
        require(hdr.ends_with(b"\x60\n"), "ar header")?;
        let size = std::str::from_utf8(&hdr[48..58])?.trim().parse::<usize>()?;
        let b = raw.get(pos + 60..pos + 60 + size).ok_or("member size")?;
        if b.starts_with(b"\0\0\xff\xff") {
            let mut parts = b[20..].split(|&v| v == 0);
            let symbol = std::str::from_utf8(parts.next().unwrap())?;
            let dll = std::str::from_utf8(parts.next().ok_or("dll")?)?;
            exports.insert((dll.to_lowercase(), symbol));
        }
        pos += 60 + size + size % 2;
        count += 1;
    }
    let mut pairs = Set::new();
    for (dll, lines) in pe.as_object().ok_or("imports")? {
        for line in rows(lines)? {
            let line = s(line)?;
            if !line.starts_with("vma:") {
                pairs.insert((
                    dll.to_lowercase(),
                    line.split_whitespace().last().ok_or("name")?,
                ));
            }
        }
    }
    let overlap = exports.intersection(&pairs).collect::<Vec<_>>();
    require(pairs.len() == 282 && overlap.len() == 221, "import scope")?;
    Ok(
        json!({"members":count,"distinct_short_imports":exports.len(),"pairs":pairs.len(),"overlap":overlap,"archive_linkage":"NOT_ESTABLISHED"}),
    )
}
pub(super) fn trial(actual: &[u8], probe: &[u8]) -> Result<V> {
    require(!actual.is_empty() && !probe.is_empty(), "empty symbol")?;
    Ok(
        json!({"sha256":sha(probe),"size":probe.len(),"byte_equal":actual==probe,"equal_after_endbr64":actual.strip_prefix(b"\xf3\x0f\x1e\xfa")==Some(probe)}),
    )
}
fn fiat(path: &str, files: &Files, image: &[u8]) -> Result<V> {
    let symbol = Path::new(path).file_stem().unwrap().to_str().unwrap();
    require(
        matches!(
            symbol,
            "fiat_curve25519_adx_mul" | "fiat_curve25519_adx_square"
        ),
        "unexpected source",
    )?;
    let name = format!("ring_core_0_17_14__{symbol}");
    let report = text(Command::new("readelf").args(["-Ws", "linux-x64.bin"]))?;
    let fields = single(report.lines().filter(|l| l.ends_with(&format!(" {name}"))))?
        .split_whitespace()
        .collect::<Vec<_>>();
    let va = usize::from_str_radix(fields[1], 16)?;
    let size = fields[2].parse::<usize>()?;
    let mut positions = vec![];
    for line in text(Command::new("readelf").args(["-Wl", "linux-x64.bin"]))?.lines() {
        let words = line.split_whitespace().collect::<Vec<_>>();
        if words.first() == Some(&"LOAD") {
            let hex = |i: usize| usize::from_str_radix(words[i].trim_start_matches("0x"), 16);
            let base = hex(2)?;
            if base <= va && va + size <= base + hex(4)? {
                positions.push(va - base + hex(1)?);
            }
        }
    }
    let at = single(positions.into_iter())?;
    let actual = &image[at..at + size];
    let scratch = tempfile::tempdir()?;
    let root = scratch.path();
    let stub = root.join("ring-core");
    fs::create_dir(&stub)?;
    fs::write(root.join("probe.S"), &files[path])?;
    fs::write(
        stub.join("asm_base.h"),
        "#define OPENSSL_X86_64 1\n#define _CET_ENDBR\n",
    )?;
    let assemble = |mode: &str| -> Result<V> {
        let mut gcc = Command::new("gcc");
        gcc.current_dir(root)
            .args(["-c", "-I.", "probe.S", "-o", "probe.o"]);
        if mode != "initial_stub" {
            gcc.arg(format!("-fcf-protection={mode}"));
        }
        run(&mut gcc)?;
        run(Command::new("objcopy").current_dir(root).args([
            "-O",
            "binary",
            "-j",
            ".text",
            "probe.o",
            "probe.text",
        ]))?;
        trial(actual, &fs::read(root.join("probe.text"))?)
    };
    let mut trials = json!({"initial_stub":assemble("initial_stub")?});
    let mut headers = json!({});
    for h in ["asm_base.h", "target.h"] {
        let b = &files[&format!("include/ring-core/{h}")];
        headers[h] = json!(sha(b));
        fs::write(stub.join(h), b)?;
    }
    fs::create_dir(root.join("ring_core_generated"))?;
    fs::write(
        root.join("ring_core_generated/prefix_symbols_asm.h"),
        format!("#define {symbol} {name}\n"),
    )?;
    for mode in ["none", "branch"] {
        trials[mode] = assemble(mode)?
    }
    Ok(
        json!({"source":sha(&files[path]),"symbol":name,"file_offset":at,"size":size,"headers":headers,"observed":sha(actual),"byte_equal":trials.as_object().unwrap().values().any(|v|v["byte_equal"]==true),"trials":trials,"assembler":text(Command::new("gcc").arg("--version"))?.lines().next(),"historical_toolchain":"NOT_ATTESTED"}),
    )
}
pub fn resource(out: &mut V, path: &str, files: &Files, image: &[u8]) -> Result<&'static str> {
    let raw = &files[path];
    if path.ends_with("Iced-Icons.ttf") {
        fonts::blob(raw, "f6b5a4edf585e8118f8fd28644719be0beacb1a7")?;
    }
    if path.ends_with("windows.0.52.0.lib") {
        out["import_library"] = imports(raw, &out["pe_imports"])?;
        return Ok("221_IMPORT_PAIR_OVERLAPS_ARCHIVE_ORIGIN_OPEN");
    }
    if path.starts_with("third_party/fiat/asm/") && path.ends_with(".S") {
        let result = fiat(path, files, image)?;
        require(result["byte_equal"] == true, "Fiat mismatch")?;
        out["fiat"].as_array_mut().unwrap().push(result);
        return Ok("ELF_SYMBOL_BODY_BYTE_MATCH");
    }
    if [
        "Cantarell-Regular.ttf",
        "FiraSans-Regular.ttf",
        "Iced-Icons.ttf",
    ]
    .iter()
    .any(|n| path.ends_with(n))
    {
        out["fonts"][path] = fonts::names(raw)?;
    }
    Ok("NOT_ESTABLISHED")
}
pub fn accept(data: &V) -> Result<()> {
    let list = rows(&data["fiat"])?;
    require(
        list.len() == 2 && data["fonts"].as_object().ok_or("fonts")?.len() == 3,
        "native scope",
    )?;
    for (name, size) in [("mul", 691), ("square", 504)] {
        let item =
            single(list.iter().filter(|x| {
                x["symbol"] == format!("ring_core_0_17_14__fiat_curve25519_adx_{name}")
            }))?;
        let control = &item["trials"]["branch"];
        require(
            item["size"] == size
                && item["byte_equal"] == true
                && control["byte_equal"] == true
                && control["sha256"] == item["observed"]
                && control["size"] == size,
            "Fiat span",
        )?;
    }
    let version = |v: &&V| v.as_str().is_some_and(|x| x.ends_with("@GLIBC_2.39"));
    let global = rows(&data["bindings"]["GLOBAL"])?;
    require(
        rows(&data["bindings"]["WEAK"])?
            .iter()
            .filter(version)
            .map(|x| x.as_str().unwrap())
            .collect::<Set<_>>()
            == Set::from(["pidfd_getpid@GLIBC_2.39", "pidfd_spawnp@GLIBC_2.39"])
            && global.contains(&json!("hypotf@GLIBC_2.35"))
            && !global.iter().any(|x| version(&x)),
        "binding drift",
    )
}
