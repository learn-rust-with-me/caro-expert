use caro_tools::{Result, command, metadata, package, require, root, run, sidecar, text};
use std::{
    env::consts,
    fs::{self, File},
    io::{self, Write},
    path::Path,
};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

fn main() -> Result<()> {
    let root = root();
    require(
        text(command(&root, "git").args(["status", "--porcelain"]))?.is_empty(),
        "Commit the candidate source before packaging.",
    )?;
    require(
        matches!(consts::OS, "linux" | "windows") && consts::ARCH == "x86_64",
        "This packager supports native Windows/Linux x64 builds.",
    )?;

    let info = metadata(&root, &["--offline", "--no-deps"])?;
    let package = package(&info)?;
    let version = package["version"].as_str().ok_or("missing version")?;
    let revision = text(command(&root, "git").args(["rev-parse", "HEAD"]))?;
    run(command(&root, "cargo").args(["build", "--locked", "--release", "--bin", "caro-iced"]))?;
    let target = Path::new(
        info["target_directory"]
            .as_str()
            .ok_or("missing target directory")?,
    );
    let executable = if cfg!(windows) {
        "caro-iced.exe"
    } else {
        "caro-iced"
    };
    let out = target.join("candidates");
    fs::create_dir_all(&out)?;
    let path = out.join(format!(
        "CARO-{version}-{}-x64-{}.zip",
        consts::OS,
        &revision[..12]
    ));
    let mut temporary = tempfile::NamedTempFile::new_in(&out)?;
    let mut zip = ZipWriter::new(temporary.as_file_mut());
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    zip.start_file(executable, options.unix_permissions(0o755))?;
    io::copy(
        &mut File::open(target.join("release").join(executable))?,
        &mut zip,
    )?;
    for name in ["LICENSE", "RELEASE-NOTES.md"] {
        zip.start_file(name, options.unix_permissions(0o644))?;
        io::copy(&mut File::open(root.join(name))?, &mut zip)?;
    }
    zip.start_file("revision.txt", options.unix_permissions(0o644))?;
    writeln!(zip, "{revision}")?;
    zip.finish()?;
    temporary.persist(&path)?;
    println!("{} {}", path.display(), sidecar(&path)?);
    Ok(())
}
