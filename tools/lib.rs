use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    error::Error,
    ffi::{OsStr, OsString},
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
    process::Command,
};

pub mod archive;
pub mod attribution;
pub mod first_move;
pub mod frame;
pub mod inventory;
pub mod loss_replay;
pub mod notice_audit;
pub mod notices;
pub mod p008;
pub mod p009;
pub mod perf_report;
pub mod profile;
pub mod python_random;
pub mod replay_board;
pub mod replay_report;
pub mod security_audit;
pub mod visual;
pub mod x11_capture;
#[path = "../src/utc_date.rs"]
mod utc_date;
pub mod timestamp;

pub type Result<T> = std::result::Result<T, Box<dyn Error>>;

pub fn require(condition: bool, reason: impl Into<String>) -> Result<()> {
    if condition {
        Ok(())
    } else {
        Err(reason.into().into())
    }
}

pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf()
}

pub fn capture(command: &mut Command) -> Result<Vec<u8>> {
    let output = command.output()?;
    require(
        output.status.success(),
        format!(
            "{command:?} failed ({}): {}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        ),
    )?;
    Ok(output.stdout)
}

pub fn text(command: &mut Command) -> Result<String> {
    Ok(String::from_utf8(capture(command)?)?.trim().to_owned())
}

pub fn run(command: &mut Command) -> Result<()> {
    let status = command.status()?;
    require(status.success(), format!("{command:?} failed ({status})"))
}

pub fn command(working_dir: &Path, name: impl AsRef<OsStr>) -> Command {
    let mut command = Command::new(name);
    command.current_dir(working_dir);
    command
}

pub fn sha(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}

pub fn file_sha(path: &Path) -> Result<String> {
    let mut digest = Sha256::new();
    io::copy(&mut File::open(path)?, &mut digest)?;
    Ok(format!("{:x}", digest.finalize()))
}

pub fn sidecar(path: &Path) -> Result<String> {
    let digest = file_sha(path)?;
    let name = path
        .file_name()
        .and_then(OsStr::to_str)
        .ok_or("invalid archive name")?;
    fs::write(
        path.with_file_name(format!("{name}.sha256")),
        format!("{digest}  {name}\n"),
    )?;
    Ok(digest)
}

pub fn json_bytes(value: &impl serde::Serialize) -> Result<Vec<u8>> {
    let mut bytes = serde_json::to_vec_pretty(value)?;
    bytes.write_all(b"\n")?;
    Ok(bytes)
}

pub fn metadata(root: &Path, args: &[&str]) -> Result<serde_json::Value> {
    let mut cargo = command(root, "cargo");
    cargo
        .args(["metadata", "--locked", "--format-version", "1"])
        .args(args);
    Ok(serde_json::from_slice(&capture(&mut cargo)?)?)
}

pub fn package(metadata: &serde_json::Value) -> Result<&serde_json::Value> {
    metadata["packages"]
        .as_array()
        .and_then(|packages| packages.iter().find(|item| item["name"] == "caro-iced"))
        .ok_or_else(|| "missing caro-iced package in Cargo metadata".into())
}

pub struct Flags(BTreeMap<String, OsString>);

impl Flags {
    pub fn parse() -> Result<Self> {
        Self::from_args(std::env::args_os().skip(1))
    }

    pub fn from_args(mut args: impl Iterator<Item = OsString>) -> Result<Self> {
        let mut flags = BTreeMap::new();
        while let Some(flag) = args.next() {
            let flag = flag.into_string().map_err(|_| "flag must be UTF-8")?;
            require(
                flag.starts_with("--"),
                format!("expected flag, found {flag}"),
            )?;
            let value = args
                .next()
                .ok_or_else(|| format!("missing value for {flag}"))?;
            require(
                flags.insert(flag.clone(), value).is_none(),
                format!("duplicate flag {flag}"),
            )?;
        }
        Ok(Self(flags))
    }

    pub fn path(&mut self, flag: &str) -> Result<PathBuf> {
        self.0
            .remove(flag)
            .map(PathBuf::from)
            .ok_or_else(|| format!("missing {flag}").into())
    }

    pub fn optional_path(&mut self, flag: &str) -> Option<PathBuf> {
        self.0.remove(flag).map(PathBuf::from)
    }

    pub fn string(&mut self, flag: &str) -> Result<String> {
        self.path(flag)?
            .into_os_string()
            .into_string()
            .map_err(|_| format!("{flag} must be UTF-8").into())
    }

    pub fn finish(self) -> Result<()> {
        require(
            self.0.is_empty(),
            format!("unexpected flags: {:?}", self.0.keys()),
        )
    }
}
