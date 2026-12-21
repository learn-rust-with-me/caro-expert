//! Diagnostic experiments on pinned binaries and isolated instrumented builds.
#[path = "../../cost_inputs.rs"]
mod inputs;
use caro_tools::{
    Result, file_sha,
    first_move::{self, Cell},
    json_bytes, require, sha, text,
    visual::POSITIONS,
    x11_capture::Display,
};
use inputs::*;
use serde_json::{Value, json};
use std::{collections::BTreeSet, env, fs, path::Path, process::Command};

fn git(reference: &str) -> Result<String> {
    text(Command::new("git").args(["rev-parse", reference]))
}
fn prepare(temp: &Path, out: &Path) -> Result<()> {
    let mut ids = pins();
    require(
        git("HEAD")? == env::var("GITHUB_SHA")?
            && ids["refined"]["src"] == git("HEAD:src")?
            && file_sha(Path::new("Cargo.lock"))? == LOCK,
        "checkout",
    )?;
    for n in VERSIONS {
        let id = &mut ids[n];
        let head = id["head"].as_str().unwrap();
        for rev in ["HEAD", head] {
            require(
                git(&format!("{rev}:Cargo.toml"))? == MANIFEST
                    && git(&format!("{rev}:Cargo.lock"))? == LOCK_ID,
                "cargo objects",
            )?;
        }
        require(id["src"] == git(&format!("{head}:src"))?, "tree")?;
        let mut z = Archive::original(temp, n)?;
        let bytes = z.bytes("candidate-linux-x64")?;
        require(
            id["binary"] == sha(&bytes)
                && bytes.starts_with(b"\x7fELF\x02\x01")
                && bytes.get(18..20) == Some(&[62, 0]),
            "candidate ELF",
        )?;
        let bin = temp.join(n);
        fs::write(&bin, bytes)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(bin, fs::Permissions::from_mode(0o755))?;
        }
        id["entries"] = json!(z.0.len());
        id["rustc"] = json!(z.string("rustc.txt")?);
        id["size"] = json!(fs::metadata(temp.join(format!("{n}.zip")))?.len());
        id["crc"] = json!("PASS");
        id["lock"] = json!(LOCK);
        id["architecture"] = json!("ELF64 x86-64");
    }
    fs::write(out.join("identity.json"), json_bytes(&ids)?)?;
    Ok(())
}
type Plan = Vec<(usize, String, String, Vec<Cell>)>;
fn plan(phase: &str, counter: bool) -> Result<Plan> {
    let native = phase == "native";
    let mut cells = POSITIONS.to_vec();
    cells.extend([(2, 6), (12, 8)]);
    require(
        !cells.contains(&(0, 0)) && cells.iter().collect::<BTreeSet<_>>().len() == 32,
        "cell schedule",
    )?;
    let mut names = vec![];
    for n in if counter {
        ["refined", "compact"]
    } else {
        VERSIONS
    } {
        if native {
            names.extend([format!("{n}-control"), format!("{n}-probe")]);
        } else {
            names.push(n.into());
        }
    }
    let rows = first_move::schedule(&names.iter().map(String::as_str).collect::<Vec<_>>());
    first_move::balanced(&rows)?;
    let width = if native { 2 } else { 8 };
    let mut plan = vec![];
    for (b, row) in rows.into_iter().enumerate() {
        for (n, m) in row {
            plan.push((
                b,
                n.into(),
                m.into(),
                cells[b * width..(b + 1) * width].to_vec(),
            ));
        }
    }
    Ok(plan)
}
fn measure(temp: &Path, out: &Path, phase: &str, counter: bool) -> Result<()> {
    let root = out.join(phase);
    fs::create_dir(&root)?;
    let mut report = json!({"phase":phase,"scope":"DIAGNOSTIC_ONLY","head":git("HEAD")?,"run":env::var("GITHUB_RUN_ID")?,"attempt":env::var("GITHUB_RUN_ATTEMPT")?,"lanes":[],"status":"INCOMPLETE"});
    let save = |r: &Value| -> Result<()> {
        fs::write(root.join("report.json"), json_bytes(r)?)?;
        Ok(())
    };
    save(&report)?;
    let display = Display::connect()?;
    for (b, n, m, positions) in plan(phase, counter)? {
        let path = format!("{b}/{n}-{m}");
        let d = root.join(&path);
        let bin = temp.join(&n);
        println!("{phase} {path}");
        let expected = if phase == "native" {
            json!(file_sha(&out.join(&n))?)
        } else if counter {
            json!(file_sha(&out.join(format!("{n}-control")))?)
        } else {
            pins()[&n]["binary"].clone()
        };
        require(expected == file_sha(&bin)?, "binary identity")?;
        first_move::lane(&display, &bin, &n, &m, phase, b, &positions, &d)?;
        report["lanes"].as_array_mut().unwrap().push(json!({"path":path,"sha256":file_sha(&d.join("lane.json"))?,"stderr":file_sha(&d.join("stderr.txt"))?}));
        save(&report)?;
    }
    report["status"] = json!("OBSERVED");
    save(&report)
}
fn main() -> Result<()> {
    let mut args = env::args().skip(1);
    let action = args.next().ok_or("action")?;
    let temp = args.next().ok_or("root")?;
    let temp = Path::new(&temp);
    let counter = action == "counter";
    let out = Path::new(if counter { "counter" } else { "p011-cost" });
    if counter || action == "prepare" {
        if !counter {
            prepare(temp, out)?;
        }
        let phases: &[&str] = if counter {
            &["timing", "native"]
        } else {
            &STAGES
        };
        for &p in phases {
            fs::write(
                out.join(format!("{p}-plan.json")),
                json_bytes(&plan(p, counter)?)?,
            )?;
        }
        if counter {
            for &p in phases {
                measure(temp, out, p, true)?;
            }
        }
        return Ok(());
    }
    require(STAGES.contains(&action.as_str()), "unknown phase")?;
    measure(temp, out, &action, false)
}
