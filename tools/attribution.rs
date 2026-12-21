//! Frozen Linux executables and main-thread counters shared by P011 experiments.
use crate::{Result, capture, frame, p009, require, sha};
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

pub const NAMES: [&str; 3] = ["original", "overdraw", "cache"];
pub fn pins() -> Value {
    json!({
      "original": {
        "kind": "original",
        "id": 16858296275i64,
        "zip_sha256": "5c3b89f54c70d0d6eb7ffaff5dc76ab8646e6fc25e6d5d0107b9418dac3fc568",
        "binary_sha256": "9076c35a6dd1a23b60e25b131297bc6489b22aaa217f8004dd1f5b3a97b1222a",
        "manifest_entries_verified": 5
      },
      "overdraw": {
        "kind": "overdraw",
        "id": 16908862557i64,
        "zip_sha256": "a438d1036a9af99d8fd997d77bff1ce2abe100fe86bca35efd810b6a45928128",
        "binary_sha256": "85617123854442f06d86c6143ba4ea3add29b0d67aa32891a8974772215d74d2"
      },
      "cache": {
        "id": 16942741842i64,
        "zip_sha256": "438c94fbb196eadbb48757f212213aa6d0dd0631c845a06c4266351c70825d91",
        "binary_sha256": "b93b663ac92782f1bc779b5c51660100f8416c102a35963751fc4712b41a02af"
      }
    })
}
pub fn binaries(archives: &Path, out: &Path) -> Result<Value> {
    fs::create_dir_all(out)?;
    let mut records = pins();
    for name in NAMES {
        let pin = &mut records[name];
        let path = archives.join(format!("{name}.zip"));
        let mut z = frame::zip(&path, pin["zip_sha256"].as_str().unwrap())?;
        let data = if name == "original" {
            let package = p009::verified_package(&path)?;
            require(package.platform == "linux-x64", "wrong original platform")?;
            package.data[package.binary_name()].clone()
        } else {
            let (head, run) = if name == "cache" {
                ("86d826b936044ae9a616fb95e70b6d62a3a0c33d", "49671696480")
            } else {
                ("50f920f701f82294e3370e7f5b1280b3ed642394", "49600104523")
            };
            let r: Value = serde_json::from_slice(&frame::member(&mut z, "report.json")?)?;
            require(
                r["head"] == head
                    && r["run"] == run
                    && r["attempt"] == "1"
                    && r["status"] == "TECHNICAL_OBSERVATION_COMPLETE",
                "archive identity",
            )?;
            frame::member(&mut z, "candidate-linux-x64")?
        };
        require(
            pin["binary_sha256"] == sha(&data)
                && data.starts_with(b"\x7fELF\x02\x01")
                && data.get(18..20) == Some(&[62, 0]),
            "binary pin",
        )?;
        let bin = out.join(name);
        fs::write(&bin, &data)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(bin, fs::Permissions::from_mode(0o755))?;
        }
        pin["archive_size"] = json!(fs::metadata(path)?.len());
        pin["binary_size"] = json!(data.len());
        pin["verified"] = json!("PASS");
    }
    Ok(records)
}

pub fn clock() -> u64 {
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        unsafe extern "C" {
            fn clock_gettime(id: i32, t: *mut [i64; 2]) -> i32;
        }
        let mut t = [0; 2];
        // Linux x86_64 timespec has two signed 64-bit fields. CLOCK_MONOTONIC
        // is shared across processes, including separately invoked phase runs.
        assert_eq!(unsafe { clock_gettime(1, &mut t) }, 0);
        t[0] as u64 * 1_000_000_000 + t[1] as u64
    }
    #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
    {
        use std::{sync::OnceLock, time::Instant};
        static START: OnceLock<Instant> = OnceLock::new();
        START.get_or_init(Instant::now).elapsed().as_nanos() as u64
    }
}

pub fn snap_sched(pid: u32) -> Result<Value> {
    let dir = Path::new("/proc")
        .join(pid.to_string())
        .join("task")
        .join(pid.to_string());
    let mut r = json!({});
    match fs::read_to_string(dir.join("schedstat")) {
        Ok(data) => {
            let a = data
                .split_whitespace()
                .map(str::parse::<u64>)
                .collect::<std::result::Result<Vec<_>, _>>()?;
            require(a.len() == 3, "schedstat")?;
            r["schedstat"] = json!({"runtime_ns":a[0],"runqueue_wait_ns":a[1],"timeslices":a[2]});
        }
        Err(e) => r["schedstat_unavailable"] = json!(e.to_string()),
    }
    match fs::read_to_string(dir.join("status")) {
        Ok(data) => {
            for line in data.lines() {
                if let Some((k, v)) = line.split_once(':')
                    && matches!(k, "voluntary_ctxt_switches" | "nonvoluntary_ctxt_switches")
                {
                    r[k] = json!(v.trim().parse::<u64>()?);
                }
            }
        }
        Err(e) => r["status_unavailable"] = json!(e.to_string()),
    }
    Ok(r)
}
pub fn sched_delta(a: &Value, b: &Value) -> Result<Value> {
    let mut d = json!({});
    for k in [
        "voluntary_ctxt_switches",
        "nonvoluntary_ctxt_switches",
        "schedstat",
    ] {
        if a.get(k).is_none() || b.get(k).is_none() {
            continue;
        }
        let diff = |x: &Value, y: &Value| -> Result<Value> {
            Ok(json!(
                y.as_u64()
                    .ok_or("counter")?
                    .checked_sub(x.as_u64().ok_or("counter")?)
                    .ok_or("counter decreased")?
            ))
        };
        if k == "schedstat" {
            for key in ["runtime_ns", "runqueue_wait_ns", "timeslices"] {
                d[k][key] = diff(&a[k][key], &b[k][key])?;
            }
        } else {
            d[k] = diff(&a[k], &b[k])?;
        }
    }
    if d == json!({}) {
        d["status"] = json!("UNAVAILABLE");
    }
    Ok(d)
}

// Profile only the diagnostic app launched by this process. Never use
// interrupted samples as latency measurements.
#[derive(Default)]
pub struct Sampler {
    pid: u32,
    binary: String,
    stopped: bool,
    pub attached: bool,
    pub error: Option<String>,
    maps: Vec<(u64, u64, u64, String)>,
    symbols: Vec<(u64, u64, String)>,
    delta: Option<i64>,
    raw: Vec<Value>,
}
fn basename(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}
impl Sampler {
    pub fn new(pid: u32, binary: &Path) -> Self {
        let mut s = Self::default();
        s.pid = pid;
        if let Err(e) = s.attach(binary) {
            s.error = Some(e.to_string());
        }
        s
    }
    fn attach(&mut self, binary: &Path) -> Result<()> {
        self.binary = binary.canonicalize()?.to_str().ok_or("path")?.to_owned();
        let bytes = fs::read(binary)?;
        let word = |i: usize| -> Result<u64> {
            Ok(u64::from_le_bytes(
                bytes.get(i..i + 8).ok_or("ELF")?.try_into()?,
            ))
        };
        let offset = usize::try_from(word(32)?)?;
        let headers = word(54)?;
        require(headers & 65535 == 56, "ELF header size")?;
        for i in 0..((headers >> 16) & 65535) as usize {
            let at = offset + i * 56;
            if word(at)? & 0x1ffffffff == 0x100000001 {
                require(self.delta.is_none(), "multiple executable loads")?;
                self.delta = Some(word(at + 16)? as i64 - word(at + 8)? as i64);
            }
        }
        require(self.delta.is_some(), "no executable load")?;
        let nm = capture(
            Command::new("nm")
                .args(["-n", "-S", "--defined-only", "-C"])
                .arg(binary),
        )?;
        for line in String::from_utf8_lossy(&nm).lines() {
            let mut it = line.split_whitespace();
            if let (Some(a), Some(b), Some("T" | "t")) = (it.next(), it.next(), it.next()) {
                self.symbols.push((
                    u64::from_str_radix(a, 16)?,
                    u64::from_str_radix(b, 16)?,
                    it.collect::<Vec<_>>().join(" "),
                ));
            }
        }
        self.symbols.sort();
        for line in fs::read_to_string(format!("/proc/{}/maps", self.pid))?.lines() {
            let p: Vec<_> = line.split_whitespace().collect();
            if !p[1].contains('x') {
                continue;
            }
            let (a, b) = p[0].split_once('-').ok_or("map")?;
            self.maps.push((
                u64::from_str_radix(a, 16)?,
                u64::from_str_radix(b, 16)?,
                u64::from_str_radix(p[2], 16)?,
                if p.len() > 5 {
                    p[5..].join(" ")
                } else {
                    p[0].into()
                },
            ));
        }
        self.trace(0x4206, None)?;
        self.attached = true;
        Ok(())
    }
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    fn trace(&self, req: u32, regs: Option<&mut [u64; 27]>) -> Result<()> {
        unsafe extern "C" {
            fn ptrace(req: u32, ...) -> i64;
        }
        let data = regs.map_or(std::ptr::null_mut(), |r| r.as_mut_ptr());
        // GETREGS accepts exactly 27 words on Linux x86_64. Other requests
        // used here take no data and receive a null pointer.
        if unsafe { ptrace(req, self.pid as i32, 0usize, data) } == -1 {
            return Err(std::io::Error::last_os_error().into());
        }
        Ok(())
    }
    #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
    fn trace(&self, _: u32, _: Option<&mut [u64; 27]>) -> Result<()> {
        Err("requires Linux x86_64".into())
    }
    fn stop(&mut self) -> Result<()> {
        self.trace(0x4207, None)?;
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        {
            unsafe extern "C" {
                fn waitpid(pid: i32, status: *mut i32, options: i32) -> i32;
            }
            let mut status = 0;
            // Wait only for our own traced child and keep status live for this call.
            require(
                unsafe { waitpid(self.pid as i32, &mut status, 0x40000000) } == self.pid as i32
                    && status & 255 == 127,
                "tracee did not stop",
            )?;
        }
        self.stopped = true;
        Ok(())
    }
    pub fn sample(&mut self, stage: &str, event: usize) {
        if !self.attached || self.error.is_some() {
            return;
        }
        if let Err(e) = self.record(stage, event) {
            self.error = Some(e.to_string());
        }
    }
    fn record(&mut self, stage: &str, event: usize) -> Result<()> {
        self.stop()?;
        let mut regs = [0; 27];
        let read = self.trace(12, Some(&mut regs));
        self.trace(7, None)?;
        self.stopped = false;
        read?;
        let ip = regs[16];
        let mut row = json!({"ip":ip,"event":event,"stage":stage,"monotonic_ns":clock(),"mapping":"UNMAPPED","symbol":"UNRESOLVED","elf_address":null});
        for (a, b, offset, path) in &self.maps {
            if *a <= ip && ip < *b {
                row["mapping"] = json!(basename(path));
                if path == &self.binary {
                    let addr = (ip - a + offset)
                        .checked_add_signed(self.delta.ok_or("load delta")?)
                        .ok_or("IP")?;
                    row["elf_address"] = json!(addr);
                    let ix = self.symbols.partition_point(|s| s.0 <= addr);
                    if ix > 0 && addr - self.symbols[ix - 1].0 < self.symbols[ix - 1].1 {
                        row["symbol"] = json!(self.symbols[ix - 1].2);
                    }
                }
                break;
            }
        }
        self.raw.push(row);
        Ok(())
    }
    pub fn close(&mut self) {
        if !self.attached {
            return;
        }
        let stopped = if self.stopped { Ok(()) } else { self.stop() };
        match stopped.and_then(|_| self.trace(17, None)) {
            Ok(()) => {
                self.attached = false;
                self.stopped = false;
            }
            Err(e) => self.error = Some(e.to_string()),
        }
    }
    pub fn evidence(&self) -> Value {
        let maps: Vec<_> = self
            .maps
            .iter()
            .map(|(a, b, o, p)| json!([a, b, o, basename(p)]))
            .collect();
        json!({"status":if self.raw.len()==480&&self.error.is_none(){"COMPLETE"}else{"UNAVAILABLE_OR_PARTIAL"},"mappings":maps,"error":self.error,"symbol_count":self.symbols.len(),"elf_load_delta":self.delta,"raw":self.raw})
    }
}
impl Drop for Sampler {
    fn drop(&mut self) {
        self.close();
    }
}
