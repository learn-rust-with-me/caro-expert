use crate::{Flags, Result, file_sha, require, text};
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs, io,
    path::{Component, Path, PathBuf},
    process::Command,
};

pub const BASE: &str = "a722e481a9ebca5658d616e54b5a68cf6a8db4da";
pub const ARCHIVE: &str = "a531119b5b1faad1a797295b1f4422afbdbbe19b";
pub const ARCHIVE_BLOBS: [&str; 8] = [
    "967bf9a7f231c89d5d68b41b716141516c5b1a7a",
    "129de79608a3f9d8d12016c2d6698bef3cec221d",
    "2bb192b4f9d33c237cb313b694753327d807a7a4",
    "b2f0fd8243ee00f051cdc7599e87147ac39c6492",
    "bfd3aa46502fb29b4bc31fa33238048beb704458",
    "cb55379e3524684098127c10a5ba05f726f093b9",
    "cf5e0fb62de7c1768445a334d21b3c9f5a38322c",
    "6aa34bdce21361472d31a1937f7cdd42d88802f3",
];
pub const PINS: [(&str, &str); 4] = [
    ("src/engine.rs", "9232adb759e11f45cf7f14b9d8b30aeae04d7b05"),
    ("src/board.rs", "0ae2d67fd24059df387801155d4df5136fa69e2d"),
    ("Cargo.lock", "f63d2ccd5e15fe72a0353f2d6d9ad4a217efd3e8"),
    ("Cargo.toml", "cd0ef076810998195c2aade6ad77c8f2f268ae0f"),
];
pub const BUILD: [&str; 7] = [
    "--edition=2024",
    "-C",
    "opt-level=3",
    "-C",
    "lto=thin",
    "-C",
    "codegen-units=1",
];
pub const SYMBOL: [&str; 4] = ["-C", "debuginfo=2", "-C", "force-frame-pointers=yes"];
pub const FIELDS: [&str; 19] = [
    "comparison",
    "arm",
    "case",
    "rep",
    "mode",
    "score",
    "move",
    "nodes",
    "qnodes",
    "wall_ns",
    "cpu_ns",
    "mono_start_ns",
    "mono_end_ns",
    "kind",
    "depth",
    "proof",
    "tactical",
    "danger",
    "escape",
];
pub const MODES: [&str; 2] = ["fixed", "full"];
pub const SCRIPT: [&str; 5] = [
    "--ns",
    "--inline",
    "--show-lost-events",
    "-F",
    "time,period,event,ip,sym,dso",
];

pub fn args() -> Result<(Flags, bool)> {
    let mut options = env::args_os().skip(1).collect::<Vec<_>>();
    let old = options.len();
    options.retain(|flag| flag != "--profile");
    require(old - options.len() <= 1, "duplicate --profile")?;
    let profile = old != options.len();
    Ok((Flags::from_args(options.into_iter())?, profile))
}

pub fn blob(path: &Path) -> Result<String> {
    text(
        Command::new("git")
            .args(["hash-object", "--no-filters", "--"])
            .arg(path),
    )
}

pub fn listing(binary: &Path) -> Result<Vec<usize>> {
    let data = text(Command::new(binary).arg("--list"))?;
    let cases = csv::Reader::from_reader(data.as_bytes())
        .deserialize::<Listing>()
        .collect::<csv::Result<Vec<_>>>()?;
    require(
        cases.len() == 1353
            && cases
                .iter()
                .enumerate()
                .all(|(id, c)| c.case == id && c.eligible <= 1),
        "case order/eligibility",
    )?;
    let eligible: Vec<_> = cases
        .iter()
        .filter(|c| c.eligible == 1)
        .map(|c| c.case)
        .collect();
    require(eligible.len() == 1022, "fixed corpus")?;
    Ok(eligible)
}

#[derive(serde::Deserialize)]
struct Listing {
    case: usize,
    eligible: u8,
}

fn local_files(root: &Path) -> Result<BTreeSet<String>> {
    let mut dirs = vec![root.to_path_buf()];
    let mut names = BTreeSet::new();
    while let Some(dir) = dirs.pop() {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            let ty = entry.file_type()?;
            require(!ty.is_symlink(), "unexpected symlink in evidence")?;
            if ty.is_dir() {
                dirs.push(path);
            } else if ty.is_file() && entry.file_name() != "manifest.sha256" {
                names.insert(
                    path.strip_prefix(root)?
                        .components()
                        .map(|section| section.as_os_str().to_str().ok_or("non-UTF-8 path"))
                        .collect::<std::result::Result<Vec<_>, _>>()?
                        .join("/"),
                );
            }
        }
    }
    Ok(names)
}

pub fn write_manifest(root: &Path) -> Result<()> {
    use io::Write;
    let paths = local_files(root)?;
    let mut file = fs::File::create(root.join("manifest.sha256"))?;
    for name in paths {
        writeln!(file, "{}  {name}", file_sha(&root.join(&name))?)?;
    }
    Ok(())
}

pub fn manifest(root: &Path) -> Result<()> {
    let mut files = BTreeMap::new();
    let data = fs::read_to_string(root.join("manifest.sha256"))?;
    for line in data.lines() {
        let (digest, name) = line.split_once("  ").ok_or("invalid manifest entry")?;
        let path = Path::new(name);
        require(
            !name.is_empty()
                && !name.contains('\\')
                && path
                    .components()
                    .all(|piece| matches!(piece, Component::Normal(_)))
                && path
                    .components()
                    .map(|part| part.as_os_str().to_string_lossy())
                    .collect::<Vec<_>>()
                    .join("/")
                    == name
                && files.insert(name, digest).is_none(),
            "unsafe manifest path",
        )?;
        let file = root.join(path);
        require(
            file.symlink_metadata()?.is_file() && file_sha(&file)? == digest,
            format!("manifest mismatch {name}"),
        )?;
    }
    require(
        files
            .keys()
            .copied()
            .eq(local_files(root)?.iter().map(String::as_str)),
        "manifest completeness",
    )?;
    require(
        fs::read_to_string(root.join("execution-status.txt"))?.trim() == "COMPLETE_RAW_ONLY",
        "incomplete execution",
    )?;
    let mut binaries = BTreeSet::new();
    let binary_data = fs::read_to_string(root.join("binaries.sha256"))?;
    for line in binary_data.lines() {
        let (digest, name) = line.split_once("  ").ok_or("invalid binary hash entry")?;
        require(
            matches!(name, "native.bin" | "symbol.bin")
                && binaries.insert(name)
                && files.get(name) == Some(&digest),
            "binary hash",
        )?;
    }
    require(binaries.len() == 2, "missing binary")
}

pub fn build_command(binary: &Path, symbol: bool) -> Command {
    let mut command = Command::new("rustc");
    command.args(BUILD);
    if symbol {
        command.args(SYMBOL);
    }
    command
        .args(["examples/p0068_profile.rs", "-o"])
        .arg(binary);
    command
}

pub fn absolute(path: &Path) -> Result<PathBuf> {
    Ok(std::path::absolute(path)?)
}
