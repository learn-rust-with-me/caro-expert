use super::*;
#[test]
fn literal_overlapping_matches() -> Result<()> {
    assert_eq!(offsets(b"aaaa", b"aa")?, [0, 1, 2]);
    assert_eq!(offsets(b"\0.*[x]\0", b".*[x]")?, [1]);
    assert!(offsets(b"\0.*[x]\0", b".*[x]\x01")?.is_empty());
    assert!(offsets(b"", b"").is_err());
    Ok(())
}
#[test]
fn yank_flags() {
    for v in [
        json!(null),
        json!({}),
        json!({"yanked":null}),
        json!({"yanked":"false"}),
        json!({"yanked":0}),
    ] {
        assert!(yank(&v).is_err());
    }
    assert_eq!(yank(&json!({"yanked":true})).unwrap(), "True");
    assert_eq!(yank(&json!({"yanked":false})).unwrap(), "False");
}
#[test]
fn native_checks() -> Result<()> {
    let symbols = "7: 0000 0 FUNC WEAK DEFAULT UND pidfd_getpid@GLIBC_2.39 (18)\n9: 0000 0 FUNC GLOBAL DEFAULT UND hypotf@GLIBC_2.35 (10)\n";
    assert_eq!(
        native::bindings(symbols)?,
        json!({"WEAK":["pidfd_getpid@GLIBC_2.39"],"GLOBAL":["hypotf@GLIBC_2.35"]})
    );
    let report =
        "Entry 4 0000000000000000 00000000 Security Directory\n71f5a4 575 GetCurrentDirectoryW";
    assert_eq!(
        native::directories(report),
        [report.lines().next().unwrap()]
    );
    assert_eq!(native::trial(b"test", b"test")?["byte_equal"], true);
    let partial = native::trial(b"\xf3\x0f\x1e\xfatest", b"test")?;
    assert_eq!(partial["byte_equal"], false);
    assert_eq!(partial["equal_after_endbr64"], true);
    assert!(native::trial(b"", b"").is_err());
    let mut prior = parse(&fs::read(
        caro_tools::root().join("docs/evidence/p0104d/native.json"),
    )?)?;
    native::accept(&prior)?;
    prior["fiat"][0]["byte_equal"] = json!(false);
    assert!(native::accept(&prior).is_err());
    prior["fiat"][0]["byte_equal"] = json!(true);
    prior["bindings"]["GLOBAL"]
        .as_array_mut()
        .unwrap()
        .push(json!("pidfd_getpid@GLIBC_2.39"));
    assert!(native::accept(&prior).is_err());
    Ok(())
}
#[test]
fn zip_crc_and_pin() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let p = dir.path().join("test.zip");
    let mut w = ::zip::ZipWriter::new(fs::File::create(&p)?);
    w.start_file(
        "item",
        ::zip::write::SimpleFileOptions::default()
            .compression_method(::zip::CompressionMethod::Stored),
    )?;
    w.write_all(b"unique-payload")?;
    w.finish()?;
    let mut raw = fs::read(&p)?;
    assert_eq!(
        verified_members(&p, &sha(&raw))?["item"].0,
        b"unique-payload"
    );
    assert!(verified_members(&p, &"f".repeat(64)).is_err());
    let i = offsets(&raw, b"unique-payload")?[0];
    raw[i] ^= 1;
    fs::write(&p, &raw)?;
    assert!(verified_members(&p, &sha(&raw)).is_err());
    Ok(())
}
