use caro_tools::{Result, command, metadata, notices, package, require, root, run, sidecar, text};
use std::{env, fs, path::Path};
use tempfile::TempDir;

const DEPENDENCIES: &str = "libc6 (>= 2.39), libgcc-s1, libwayland-client0, libwayland-cursor0, libx11-6, libx11-xcb1, libxcb1, libxcursor1, libxi6, libxrandr2, libxkbcommon0, libxkbcommon-x11-0";

fn stage_file(tree: &Path, relative: &str) -> Result<std::path::PathBuf> {
    let path = tree.join(relative);
    fs::create_dir_all(path.parent().unwrap())?;
    Ok(path)
}

#[cfg(unix)]
fn mode(path: &Path, permissions: u32) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(permissions))?;
    Ok(())
}

#[cfg(not(unix))]
fn mode(_path: &Path, _permissions: u32) -> Result<()> {
    Err("DEB packaging requires Linux".into())
}

fn main() -> Result<()> {
    let root = root();
    let message = "Build this package on Ubuntu 24.04 amd64.";
    require(cfg!(target_os = "linux"), message)?;
    let release = fs::read_to_string("/etc/os-release")?;
    let property = |name| {
        release
            .lines()
            .filter_map(|line| line.split_once('='))
            .find(|(key, _)| *key == name)
            .map(|(_, value)| value.trim_matches('"'))
    };
    require(
        property("ID") == Some("ubuntu")
            && property("VERSION_ID") == Some("24.04")
            && text(command(&root, "dpkg").arg("--print-architecture"))? == "amd64",
        message,
    )?;

    let info = metadata(&root, &["--no-deps"])?;
    let version = format!(
        "{}-1",
        package(&info)?["version"]
            .as_str()
            .ok_or("missing version")?
    );
    let target = Path::new(
        info["target_directory"]
            .as_str()
            .ok_or("missing target directory")?,
    );
    let destination = target.join("deb");
    fs::create_dir_all(&destination)?;
    let deb = destination.join(format!("caro-expert_{version}_amd64.deb"));
    let revision = text(command(&root, "git").args(["rev-parse", "HEAD"]))?;
    run(command(&root, "cargo").args(["build", "--locked", "--release", "--bin", "caro-iced"]))?;

    let temp = TempDir::with_prefix("caro-deb-")?;
    let tree = temp.path();
    mode(tree, 0o755)?;
    let binary = stage_file(tree, "usr/bin/caro-expert")?;
    let desktop = stage_file(tree, "usr/share/applications/caro-expert.desktop")?;
    let icon = stage_file(
        tree,
        "usr/share/icons/hicolor/scalable/apps/caro-expert.svg",
    )?;
    let control = stage_file(tree, "DEBIAN/control")?;
    fs::copy(target.join("release/caro-iced"), &binary)?;
    mode(&binary, 0o755)?;
    run(command(&root, "strip").arg("--strip-unneeded").arg(&binary))?;
    fs::copy(root.join("snap/gui/caro-expert.svg"), icon)?;
    fs::write(
        desktop,
        fs::read_to_string(root.join("snap/gui/caro-expert.desktop"))?
            .replace("Icon=${SNAP}/meta/gui/caro-expert.svg", "Icon=caro-expert"),
    )?;

    notices::stage(&root, tree, "x86_64-unknown-linux-gnu")?;
    let docs = tree.join("usr/share/doc/caro-expert");
    fs::write(docs.join("revision.txt"), format!("{revision}\n"))?;
    fs::rename(docs.join("LICENSE"), docs.join("copyright"))?;
    fs::write(
        control,
        format!(
            concat!(
                "Package: caro-expert\nVersion: {}\nArchitecture: amd64\n",
                "Section: games\nPriority: optional\nMaintainer: Caro Expert maintainers <vhgcuong95@gmail.com>\n",
                "Depends: {}\nHomepage: https://github.com/learn-rust-with-me/caro-expert\n",
                "Description: Freestyle Caro board game\n",
                " Play on boards from 9 by 9 to 19 by 19 against an offline Rust bot, a second\n",
                " player, or a compatible local AI provider. Save games and review\n",
                " or replay their move history.\n"
            ),
            version, DEPENDENCIES
        ),
    )?;
    let mut dpkg = command(&root, "dpkg-deb");
    dpkg.args(["--root-owner-group", "--build"])
        .arg(tree)
        .arg(&deb);
    if env::var_os("SOURCE_DATE_EPOCH").is_none() {
        dpkg.env(
            "SOURCE_DATE_EPOCH",
            text(command(&root, "git").args(["show", "-s", "--format=%ct", "HEAD"]))?,
        );
    }
    run(&mut dpkg)?;
    sidecar(&deb)?;
    println!("{}", deb.display());
    Ok(())
}
