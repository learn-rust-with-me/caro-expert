use super::*;
#[test]
fn exact_and_fixed() -> Result<()> {
    let body = (0..128u8).collect::<Vec<_>>();
    let doubled = body.repeat(2);
    assert_eq!(
        locate(&body, &[(13, &body)], vec![])?,
        ("UNIQUE_FULL_SPAN", Some(13), None)
    );
    assert_eq!(locate(&body, &[(0, &doubled)], vec![])?.0, "AMBIGUOUS");
    assert_eq!(
        locate(&body, &[(0, &body[..127])], vec![])?.0,
        "NO_FULL_SPAN"
    );
    assert_eq!(
        locate(&body[..4], &[(0, &body)], vec![])?.0,
        "LOW_SPECIFICITY"
    );
    let mut image = body.clone();
    image[40..44].copy_from_slice(b"move");
    assert_eq!(locate(&body, &[(904, &image)], vec![])?.0, "NO_FULL_SPAN");
    assert_eq!(
        locate(&body, &[(904, &image)], vec![40])?,
        ("UNIQUE_FIXED_BYTES", Some(904), Some(124))
    );
    assert_eq!(
        locate(&body, &[(904, &image)], vec![41])?.0,
        "NO_FIXED_MATCH"
    );
    assert_eq!(
        locate(&body, &[(0, &image.repeat(2))], vec![40])?.0,
        "AMBIGUOUS"
    );
    for fields in [vec![126], vec![5, 6], vec![usize::MAX]] {
        assert!(locate(&body, &[(904, &image)], fields).is_err())
    }
    assert!(coff(&[0; 100], false).is_err());
    assert!(elf(&[0; 100], false).is_err());
    Ok(())
}
#[test]
fn custom_build() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path().join("build-cache/custom");
    fs::create_dir_all(&root)?;
    let event = json!({"reason":"build-script-executed","out_dir":root,"linked_libs":["static=ring_core_0_17_14_","static=ring_core_0_17_14__test"]});
    fs::write(root.join("libring_core_0_17_14__test.a"), b"!<arch>\n")?;
    assert!(core(std::slice::from_ref(&event)).is_err());
    let path = root.join("libring_core_0_17_14_.a");
    fs::write(&path, b"!<arch>\n")?;
    assert_eq!(core(std::slice::from_ref(&event))?, path);
    assert!(core(&[event.clone(), event]).is_err());
    Ok(())
}
#[test]
fn replay_reference() -> Result<()> {
    let root = caro_tools::root().join("docs/evidence");
    let mut b = fs::read(root.join("p0104e/ring-sections.csv"))?;
    let rows = frozen(&b)?;
    assert!(frozen(&b[..300]).is_err());
    b[300] ^= 1;
    assert!(frozen(&b).is_err());
    let mut records = csv_rows(&fs::read(root.join("p0104f/relocations.csv"))?)?;
    verify(&rows, &records)?;
    assert!(verify(&rows, &[]).is_err());
    for (k, v) in [
        ("candidate", "1014"),
        ("expected", "1020"),
        ("offset", "99999"),
        ("expected", ""),
    ] {
        let old = records[0].insert(k.into(), v.into()).unwrap();
        assert!(verify(&rows, &records).is_err());
        records[0].insert(k.into(), old);
    }
    records.push(records[0].clone());
    assert!(verify(&rows, &records).is_err());
    Ok(())
}
#[test]
fn arithmetic() -> Result<()> {
    assert_eq!(destination(WIN, 4, 900, -32, 8)?, Some(864));
    for k in [2, 4] {
        assert_eq!(destination(LIN, k, 900, -32, -4)?, Some(872));
    }
    assert_eq!(destination(LIN, 42, 900, 15, -4)?, None);
    assert!(destination(WIN, 7, 900, 15, 0).is_err());
    Ok(())
}
#[test]
fn lookup_slots() -> Result<()> {
    let mut obj = Object::default();
    obj.sections.insert(
        1,
        Section {
            label: ".plt".into(),
            va: 0x100,
            size: 32,
            code: true,
            stored: true,
            ..Default::default()
        },
    );
    let mut b = [0u8; 32];
    b[16..18].copy_from_slice(b"\xff\x25");
    b[18..22].copy_from_slice(&(0x280u32 - 0x116).to_le_bytes());
    let text = "00000280 0000 R_X86_64_JUMP_SLOT 00000 memset@GLIBC_2.2.5 + 0";
    assert_eq!(plt(&b, &obj, text)?["memset"], Set::from([0x110]));
    b[18] += 1;
    assert!(plt(&b, &obj, text)?.is_empty());
    let mut b = [0u8; 1024];
    for (at, v) in [
        (60, 80u32),
        (104, 0x20b),
        (224, 300),
        (228, 40),
        (300, 400),
        (312, 720),
        (316, 500),
        (400, 600),
    ] {
        b[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }
    b[602..608].copy_from_slice(b"memset");
    obj.sections.insert(
        1,
        Section {
            label: ".rdata".into(),
            size: 1024,
            stored: true,
            ..Default::default()
        },
    );
    assert_eq!(iat(&b, &obj)?["__imp_memset"], Set::from([500]));
    obj.sections.insert(2, obj.sections[&1].clone());
    assert!(file_at(&obj, 300, 40).is_err());
    Ok(())
}
#[test]
fn bytes_are_not_address_proof() -> Result<()> {
    let mut obj = Object::default();
    obj.sections.insert(
        1,
        Section {
            label: ".rodata".into(),
            va: 650,
            size: 8,
            stored: true,
            ..Default::default()
        },
    );
    for (addr, b, result) in [
        (650, b"abcd", "EQUAL"),
        (654, b"abcd", "EQUAL"),
        (650, b"abce", "DIFFERENT"),
        (655, b"abcd", "OUT_OF_RANGE"),
    ] {
        assert_eq!(replay::compare(b"abcdabcd", &obj, Some(addr), b)?, result);
    }
    Ok(())
}
