use caro_tools::{
    Result, command,
    p008::{self, TARGETS},
    run, sha, text,
};
use std::{
    collections::BTreeSet,
    fs::{self, File},
    io::Write,
    path::Path,
};
use zip::{ZipWriter, write::SimpleFileOptions};

fn write_zip(path: &Path, names: &[&str], symlink: bool) -> Result<()> {
    let mut zip = ZipWriter::new(File::create(path)?);
    let options = SimpleFileOptions::default().unix_permissions(0o644);
    for &name in names {
        if symlink {
            zip.add_symlink(name, "outside", options)?;
        } else {
            zip.start_file(name, options)?;
            zip.write_all(b"x")?;
        }
    }
    zip.finish()?;
    Ok(())
}

#[test]
fn zip_members_must_be_unique_flat_regular_and_complete() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("bad.zip");
    let expected = BTreeSet::from(["payload"]);
    for names in [&["../payload"][..], &["nested/payload"], &["PAYLOAD"], &[]] {
        write_zip(&path, names, false)?;
        assert!(p008::read_archive(&path, &expected, false).is_err());
    }
    write_zip(&path, &["payload"], true)?;
    assert!(p008::read_archive(&path, &expected, false).is_err());
    write_zip(&path, &["payload", "payloae"], false)?;
    let mut data = fs::read(&path)?;
    let mut count = 0;
    for index in 0..data.len() - 6 {
        if data[index..index + 7] == *b"payloae" {
            data[index + 6] = b'd';
            count += 1;
        }
    }
    assert_eq!(count, 2);
    fs::write(&path, data)?;
    assert!(p008::read_archive(&path, &expected, false).is_err());
    Ok(())
}

#[test]
fn tar_links_are_rejected() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("bad.tar.gz");
    for kind in [tar::EntryType::Symlink, tar::EntryType::Link] {
        let gzip =
            flate2::write::GzEncoder::new(File::create(&path)?, flate2::Compression::default());
        let mut tar = tar::Builder::new(gzip);
        let mut entry = tar::Header::new_ustar();
        entry.set_entry_type(kind);
        entry.set_size(0);
        entry.set_link_name("outside")?;
        tar.append_data(&mut entry, "payload", &[][..])?;
        tar.into_inner()?.finish()?;
        assert!(p008::read_archive(&path, &BTreeSet::from(["payload"]), false).is_err());
    }
    Ok(())
}

#[test]
fn duplicate_json_keys_are_rejected() {
    assert!(p008::strict_json(br#"{"head":"a","head":"b"}"#).is_err());
    assert!(p008::strict_json(br#"{"inner":[{"head":1,"head":2}]}"#).is_err());
}

#[test]
fn sidecar_tamper_is_detected_before_archive_parse() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let head = "a".repeat(40);
    let target = TARGETS[1];
    let name = target.archive(&head)?;
    fs::write(temp.path().join(&name), b"tampered")?;
    fs::write(
        temp.path().join(format!("{name}.sha256")),
        format!("{}  {name}\n", "0".repeat(64)),
    )?;
    let error = p008::verify(temp.path(), temp.path(), target, &head, "1", 1).unwrap_err();
    assert!(error.to_string().contains("digest"));
    Ok(())
}

#[test]
fn checkout_digests_require_raw_git_bytes() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    run(command(root, "git").args(["init", "-q"]))?;
    run(command(root, "git").args(["config", "core.autocrlf", "true"]))?;
    fs::write(root.join(".gitattributes"), "Cargo.lock text eol=lf\n")?;
    let name = "Cargo.lock".to_owned();
    let path = root.join(&name);
    let raw = b"version = 4\n\n[[package]]\nname = \"fixture\"\n";
    fs::write(&path, raw)?;
    run(command(root, "git").args(["add", ".gitattributes", &name]))?;
    let tree = text(command(root, "git").arg("write-tree"))?;
    fs::remove_file(&path)?;
    run(command(root, "git").args(["checkout-index", "--", &name]))?;
    assert_eq!(fs::read(&path)?, raw);
    assert_eq!(
        p008::checkout_digests(root, &tree, [&name])?[&name],
        sha(raw)
    );
    fs::write(&path, std::str::from_utf8(raw)?.replace('\n', "\r\n"))?;
    assert_eq!(p008::git_blob(root, &tree, &name)?, raw);
    let error = p008::checkout_digests(root, &tree, [&name]).unwrap_err();
    assert!(error.to_string().contains("checkout bytes differ"));
    Ok(())
}

#[test]
fn wrong_architecture_is_rejected() {
    let mut elf = [0; 64];
    elf[..7].copy_from_slice(b"\x7fELF\x02\x01\x01");
    elf[16..18].copy_from_slice(&3u16.to_le_bytes());
    elf[18..20].copy_from_slice(&183u16.to_le_bytes());
    assert!(p008::check_binary(&elf, TARGETS[1]).is_err());
    assert!(p008::check_binary(b"not a PE", TARGETS[0]).is_err());
}
