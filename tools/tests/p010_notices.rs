use caro_tools::{
    Result,
    notice_audit::{obligations, parse_tree, scan_archive},
    security_audit::REGISTRY,
    sha,
};
use serde_json::json;
use std::collections::BTreeSet;

fn fixture(extra: &[(&str, &[u8])], license_file: &str) -> Result<Vec<u8>> {
    let mut manifest =
        b"[package]\nname=\"fixture\"\nversion=\"1.0.0\"\nlicense=\"MIT OR Apache-2.0\"\n".to_vec();
    if !license_file.is_empty() {
        manifest.extend_from_slice(format!("license-file=\"{license_file}\"\n").as_bytes());
    }
    let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(
        Vec::new(),
        flate2::Compression::default(),
    ));
    for (name, data) in [
        ("fixture-1.0.0/Cargo.toml", manifest.as_slice()),
        ("fixture-1.0.0/LICENSE-MIT", &b"example fixture only"[..]),
        (
            "fixture-1.0.0/licenses/NOTICE.txt",
            &b"notice fixture only"[..],
        ),
    ]
    .into_iter()
    .chain(extra.iter().copied())
    {
        let mut header = tar::Header::new_ustar();
        // Write the exact synthetic member name, including traversal cases.
        header.as_mut_bytes()[..name.len()].copy_from_slice(name.as_bytes());
        header.set_size(data.len() as u64);
        header.set_cksum();
        tar.append(&header, data)?;
    }
    Ok(tar.into_inner()?.finish()?)
}

#[test]
fn notice_archive_paths_and_classifier() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let store = temp.path();
    let mut row = json!({"name":"fixture","version":"1.0.0","source":REGISTRY,"license":"MIT OR Apache-2.0",
        "license_file_declared":false,"platforms":["linux-x64"]});
    let raw = fixture(&[], "")?;
    let got = scan_archive(&raw, &row, &sha(&raw), store)?;
    assert_eq!(got["legal_text_candidates"].as_array().unwrap().len(), 2);
    assert_eq!(got["legal_clearance"], "NOT_ESTABLISHED");
    assert_eq!(got["license_selection"], "NOT_SELECTED");
    assert_eq!(got["evidence_flags"], json!([]));
    assert!(scan_archive(&raw, &row, &"0".repeat(64), store).is_err());
    for (name, data) in [
        ("fixture-1.0.0/../escape", &b"x"[..]),
        ("fixture-1.0.0/LICENSE-MIT", &b"duplicate"[..]),
    ] {
        let bad = fixture(&[(name, data)], "")?;
        assert!(scan_archive(&bad, &row, &sha(&bad), store).is_err());
    }
    row["license_file_declared"] = json!(true);
    let explicit = fixture(
        &[("fixture-1.0.0/terms/custom.txt", b"custom fixture")],
        "terms/custom.txt",
    )?;
    assert!(
        scan_archive(&explicit, &row, &sha(&explicit), store)?["legal_text_candidates"]
            .as_array()
            .unwrap()
            .iter()
            .any(|x| x["explicit_license_file"] == true)
    );
    let unresolved = fixture(&[], "../missing")?;
    assert!(
        scan_archive(&unresolved, &row, &sha(&unresolved), store)?["evidence_flags"]
            .as_array()
            .unwrap()
            .contains(&json!("DECLARED_LICENSE_FILE_UNRESOLVED"))
    );
    assert!(obligations(Some("MIT/Apache-2.0")).contains(&"ALTERNATIVE_SELECTION_UNRESOLVED"));
    assert!(
        obligations(Some("Apache-2.0 WITH LLVM-exception")).contains(&"EXCEPTION_SCOPE_REVIEW")
    );
    assert!(
        obligations(Some("Apache-2.0 OR GPL-2.0-only"))
            .contains(&"COPYLEFT_AND_SOURCE_OBLIGATION_REVIEW")
    );
    Ok(())
}

#[test]
fn feature_parser_accepts_sgr_and_deduplicates() -> Result<()> {
    assert_eq!(
        parse_tree("fixture v1.0.0 (/tmp/fixture)|a,b\nlru v0.16.4| (*)\nlru v0.16.4|foo\n")?
            [&("lru".into(), "0.16.4".into())],
        BTreeSet::from(["foo".into()])
    );
    assert_eq!(
        parse_tree("ttf-parser v0.25.1|variable-fonts \x1b[33m\x1b[2m(*)\x1b[39m\x1b[22m\n")?
            [&("ttf-parser".into(), "0.25.1".into())],
        BTreeSet::from(["variable-fonts".into()])
    );
    assert!(
        parse_tree("foo v1.0.0| (*)\nfoo v1.0.0|\n")?[&("foo".into(), "1.0.0".into())].is_empty()
    );
    assert!(parse_tree("foo v1.0.0|a\x1b[2J").is_err());
    Ok(())
}
