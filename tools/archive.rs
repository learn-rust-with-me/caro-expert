use crate::{Result, require};
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::Path,
};
use zip::ZipArchive;

pub fn open_zip(path: &Path) -> Result<ZipArchive<File>> {
    let file = File::open(path)?;
    let mut zip = ZipArchive::new(file)?;
    let mut central = File::open(path)?;
    central.seek(SeekFrom::Start(zip.central_directory_start()))?;
    // The ZIP reader indexes entries by name. Inspect the records in order
    // to catch duplicates before reading any payload bytes.
    for index in 0..zip.len() {
        let offset = central.stream_position()?;
        let raw = zip.by_index_raw(index)?;
        require(
            raw.central_header_start() == offset,
            "duplicate or disordered ZIP member",
        )?;
        let mut header = [0; 46];
        central.read_exact(&mut header)?;
        require(
            header.starts_with(b"PK\x01\x02"),
            "invalid ZIP central header",
        )?;
        let length: i64 = [28, 30, 32]
            .into_iter()
            .map(|pos| i64::from(u16::from_le_bytes([header[pos], header[pos + 1]])))
            .sum();
        central.seek(SeekFrom::Current(length))?;
    }
    let mut following = [0; 4];
    central.read_exact(&mut following)?;
    require(following != *b"PK\x01\x02", "duplicate ZIP member")?;
    Ok(zip)
}

pub fn verified_members(
    path: &Path,
    digest: &str,
) -> Result<std::collections::BTreeMap<String, (Vec<u8>, u32)>> {
    require(crate::file_sha(path)? == digest, "ZIP digest mismatch")?;
    let mut zip = open_zip(path)?;
    let mut result = std::collections::BTreeMap::new();
    for index in 0..zip.len() {
        let mut member = zip.by_index(index)?;
        let name = std::str::from_utf8(member.name_raw())?.to_owned();
        require(
            !name.is_empty()
                && !name.contains('\\')
                && !name.starts_with('/')
                && !name.split('/').any(|part| part == ".." || part == ".")
                && !member.is_symlink(),
            "unsafe ZIP member",
        )?;
        if member.is_dir() {
            continue;
        }
        let mut data = Vec::new();
        member.read_to_end(&mut data)?;
        require(
            member.size() == data.len() as u64,
            "ZIP member size mismatch",
        )?;
        result.insert(name, (data, member.crc32()));
    }
    Ok(result)
}
