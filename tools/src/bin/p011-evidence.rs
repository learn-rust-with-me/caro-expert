use caro_tools::{Result, frame, json_bytes, require, sha};
use serde_json::{Value, json};
use std::{env, fs, path::Path};
#[cfg(target_os = "linux")]
fn xkb() -> Result<()> {
    use std::ffi::{c_char, c_void};
    #[link(name = "dl")]
    unsafe extern "C" {
        fn dlopen(name: *const c_char, flags: i32) -> *mut c_void;
        fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
    }
    // SAFETY: all names are static C strings, handles stay open until process exit.
    // Only inspect symbol addresses on a successfully opened library.
    unsafe {
        require(
            !dlopen(c"libxkbcommon.so.0".as_ptr(), 2).is_null(),
            "missing XKB",
        )?;
        let handle = dlopen(c"libxkbcommon-x11.so.0".as_ptr(), 2);
        require(!handle.is_null(), "missing XKB X11")?;
        for name in [
            c"xkb_x11_setup_xkb_extension",
            c"xkb_x11_get_core_keyboard_device_id",
            c"xkb_x11_keymap_new_from_device",
            c"xkb_x11_state_new_from_device",
        ] {
            require(
                !dlsym(handle, name.as_ptr()).is_null(),
                format!("missing {name:?}"),
            )?;
            println!("Loaded {}", name.to_str()?);
        }
    }
    Ok(())
}
fn sources(out: &Path) -> Result<()> {
    let home = env::var_os("CARGO_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| env::home_dir().map(|p| p.join(".cargo")))
        .ok_or("missing Cargo home")?;
    let mut dirs = vec![];
    for entry in fs::read_dir(home.join("registry/src"))? {
        let dir = entry?.path().join("iced_tiny_skia-0.14.1/src");
        if dir.join("engine.rs").exists() {
            dirs.push(dir);
        }
    }
    require(dirs.len() == 1, "expected one iced_tiny_skia source")?;
    let src = fs::read_to_string(dirs[0].join("engine.rs"))?;
    let start = src
        .find("let shadow = quad.shadow;")
        .ok_or("shadow source")?;
    let end = src[start..].find("pixels.fill_path(").ok_or("shadow end")?;
    fs::write(
        out.join("tiny-skia-shadow-source.txt"),
        &src[start..start + end],
    )?;
    for name in ["primitive.rs", "layer.rs", "lib.rs", "engine.rs"] {
        fs::copy(dirs[0].join(name), out.join(format!("tiny-skia-{name}")))?;
    }
    fs::write(
        out.join("tiny-skia-source.json"),
        json_bytes(
            &json!({"crate":"iced_tiny_skia","version":"0.14.1","engine_rs_sha256":sha(src.as_bytes())}),
        )?,
    )?;
    Ok(())
}
fn reference(kind: &str, path: &Path, dest: &Path) -> Result<()> {
    let refs: Value = serde_json::from_str(include_str!("../../p011-references.json"))?;
    let pin = &refs[kind];
    let mut zip = frame::zip(path, pin["archive"].as_str().ok_or("unknown reference")?)?;
    let report: Value = serde_json::from_slice(&frame::member(&mut zip, "report.json")?)?;
    for (k, v) in pin.as_object().unwrap() {
        if !matches!(k.as_str(), "archive" | "binary") {
            require(report[k] == *v, format!("{kind}: wrong {k}"))?
        }
    }
    let bytes = frame::member(&mut zip, "candidate-linux-x64")?;
    require(sha(&bytes) == pin["binary"], "binary digest")?;
    fs::write(dest, bytes)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(dest, fs::Permissions::from_mode(0o755))?;
    }
    Ok(())
}
fn gate(report: &Value) -> Result<()> {
    let p95 = |key: &str| {
        report["summary"][key]["p95_ms"]
            .as_f64()
            .ok_or("missing p95")
    };
    let b = p95("baseline")?;
    let c = p95("candidate")?;
    require(
        report["status"] == "TECHNICAL_OBSERVATION_COMPLETE"
            && report["performance_proxy"] == "WITHIN_REVIEW_TARGET"
            && c <= 50.
            && c <= (b * 1.25).max(b + 5.),
        format!("visual gate failed: baseline {b}, candidate {c}"),
    )
}
fn main() -> Result<()> {
    let out = Path::new("p011-evidence");
    let args: Vec<_> = env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        #[cfg(target_os = "linux")]
        Some("xkb") => xkb(),
        Some("sources") => sources(out),
        Some("reference") if args.len() == 4 => {
            reference(&args[1], args[2].as_ref(), args[3].as_ref())
        }
        Some("gate") => gate(&serde_json::from_slice(&fs::read(
            out.join("report.json"),
        )?)?),
        _ => Err("expected xkb, sources, reference KIND ZIP DEST or gate".into()),
    }
}
#[test]
fn limits() {
    let mut report = json!({"status":"TECHNICAL_OBSERVATION_COMPLETE","performance_proxy":"WITHIN_REVIEW_TARGET","summary":{"baseline":{"p95_ms":12},"candidate":{"p95_ms":17}}});
    assert!(gate(&report).is_ok());
    report["summary"]["candidate"]["p95_ms"] = json!(17.1);
    assert!(gate(&report).is_err());
    report["summary"]["baseline"]["p95_ms"] = json!(48);
    report["summary"]["candidate"]["p95_ms"] = json!(51);
    assert!(gate(&report).is_err());
}
