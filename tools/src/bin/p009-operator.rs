use caro_tools::{Result, file_sha, json_bytes, p009, require, text};
use serde_json::{Value, json};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, ExitCode, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

fn launch(path: &Path, dir: &Path, evidence: &Path, report: &mut Value) -> Result<bool> {
    let interrupted = Arc::new(AtomicBool::new(false));
    let stop = interrupted.clone();
    ctrlc::set_handler(move || stop.store(true, Ordering::Relaxed))?;
    println!("Close the app normally after the manual checklist. Do not enter secrets into logs.");
    let start = Instant::now();
    let mut child = Command::new(path)
        .current_dir(dir)
        .stdout(Stdio::from(fs::File::create(evidence.join("stdout.log"))?))
        .stderr(Stdio::from(fs::File::create(evidence.join("stderr.log"))?))
        .spawn()?;
    report["launch"] = json!("PROCESS_STARTED");
    loop {
        if interrupted.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            report["launch"] = json!("INTERRUPTED");
            report["elapsed_seconds"] =
                json!(format!("{:.3}", start.elapsed().as_secs_f64()).parse::<f64>()?);
            return Err("KeyboardInterrupt".into());
        }
        if let Some(status) = child.try_wait()? {
            report["launch"] = json!("PROCESS_EXITED");
            #[cfg(unix)]
            let code = {
                use std::os::unix::process::ExitStatusExt;
                status
                    .code()
                    .or_else(|| status.signal().map(|signal| -signal))
            };
            #[cfg(not(unix))]
            let code = status.code();
            report["exit_code"] = json!(code);
            report["elapsed_seconds"] =
                json!(format!("{:.3}", start.elapsed().as_secs_f64()).parse::<f64>()?);
            report["runtime_uat"] = json!("OPERATOR_OBSERVATION_PENDING");
            return Ok(status.success());
        }
        thread::sleep(Duration::from_millis(25));
    }
}

fn operator(zipped: &Path, verify_only: bool) -> Result<bool> {
    let out = tempfile::Builder::new()
        .prefix("P009-evidence-")
        .tempdir_in(env::current_dir()?)?
        .keep();
    println!("Evidence: {}", out.display());
    fs::write(out.join("operator.md"), p009::CHECKLIST)?;
    let display = ["DISPLAY", "WAYLAND_DISPLAY"]
        .into_iter()
        .any(|name| env::var_os(name).is_some_and(|value| !value.is_empty()));
    let (system, release) = if cfg!(windows) {
        (
            "Windows",
            text(Command::new("cmd").args(["/C", "ver"])).unwrap_or_default(),
        )
    } else {
        (
            "Linux",
            text(Command::new("uname").arg("-r")).unwrap_or_default(),
        )
    };
    let mut report = json!({"schema":1,"head":p009::HEAD,"accepted_app_head":p009::APP_HEAD,"run":p009::RUN,"attempt":1,
        "utc":OffsetDateTime::now_utc().format(&Rfc3339)?,"system":system,"os_release":release,"machine":env::consts::ARCH,
        "cpu_count":thread::available_parallelism().ok().map(|v|v.get()),"display":display,"verify_only":verify_only,
        "static_verification":"NOT_RUN","launch":"NOT_RUN","runtime_uat":"NOT_RUN","exit_code":null
    });
    let result = (|| {
        let package = p009::verified_package(zipped)?;
        for (field, value) in [
            ("package_platform", json!(package.platform)),
            ("artifact_id", package.pin["artifact_id"].clone()),
            ("original_sha256", package.pin["outer_sha"].clone()),
            ("archive_sha256", package.pin["archive_sha"].clone()),
            ("binary_sha256", package.pin["binary_sha"].clone()),
        ] {
            report[field] = value;
        }
        let temp = tempfile::TempDir::with_prefix("caro-p009-")?;
        package.extract(temp.path(), &out)?;
        report["static_verification"] = json!("PASS");
        if verify_only {
            return Ok(true);
        }
        let native = if cfg!(windows) {
            "windows-x64"
        } else if cfg!(target_os = "linux") {
            "linux-x64"
        } else {
            ""
        };
        require(
            native == package.platform && env::consts::ARCH == "x86_64",
            "native OS/architecture mismatch",
        )?;
        require(
            native != "linux-x64" || display,
            "Linux desktop display unavailable",
        )?;
        launch(
            &temp.path().join(package.binary_name()),
            temp.path(),
            &out,
            &mut report,
        )
    })();
    if let Err(ref error) = result {
        report["error"] = json!(error.to_string());
        if report["static_verification"] == "NOT_RUN" {
            report["static_verification"] = json!("FAIL");
        }
        eprintln!("Blocked/error: {error}");
    }
    fs::write(out.join("report.json"), json_bytes(&report)?)?;
    println!("{}", serde_json::to_string_pretty(&report)?);
    println!(
        "No runtime PASS asserted. Review evidence and complete operator.md after actual tests."
    );
    Ok(result.unwrap_or(false))
}

fn check() -> Result<bool> {
    let mut args = env::args_os().skip(1);
    let original = PathBuf::from(
        args.next()
            .ok_or("usage: p009-operator ORIGINAL_ZIP [--verify-only]")?,
    );
    match args.next() {
        None => operator(&original, false),
        Some(arg) if arg == "--verify-only" => {
            require(args.next().is_none(), "unexpected extra arguments")?;
            operator(&original, true)
        }
        Some(arg) if arg == "--extract-binary" => {
            let out = PathBuf::from(args.next().ok_or("missing extraction destination")?);
            require(args.next().is_none(), "unexpected extra arguments")?;
            let package = p009::verified_package(&original)?;
            fs::write(&out, &package.data[package.binary_name()])?;
            require(
                file_sha(&out)? == package.pin["binary_sha"],
                "extraction rehash mismatch",
            )?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(&out, fs::Permissions::from_mode(0o755))?;
            }
            Ok(true)
        }
        _ => Err("usage: p009-operator ORIGINAL_ZIP [--verify-only]".into()),
    }
}

fn main() -> ExitCode {
    match check() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
