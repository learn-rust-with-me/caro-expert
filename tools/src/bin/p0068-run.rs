use caro_tools::{
    Result, capture, file_sha, json_bytes,
    profile::{self, ARCHIVE, ARCHIVE_BLOBS, BASE, BUILD, FIELDS, MODES, PINS, SCRIPT, SYMBOL},
    require, run, text,
};
use serde_json::json;
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

fn compile_probe() {
    let mut sum = 0u64;
    for i in 0..20_000_000 {
        sum = std::hint::black_box(sum + i);
    }
    std::hint::black_box(sum);
}

fn wait(child: &mut Child, timeout: Duration) -> Result<std::process::ExitStatus> {
    let until = Instant::now() + timeout;
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(status);
        }
        require(Instant::now() < until, "subprocess timed out")?;
        thread::sleep(Duration::from_millis(20));
    }
}

fn cores() -> Result<Vec<usize>> {
    let proc = fs::read_to_string("/proc/self/status")?;
    let list = proc
        .lines()
        .find_map(|line| line.strip_prefix("Cpus_allowed_list:"))
        .ok_or("missing CPU affinity")?;
    let mut cores = BTreeSet::new();
    for entry in list.trim().split(',') {
        if let Some((start, end)) = entry.split_once('-') {
            cores.extend(start.parse::<usize>()?..=end.parse()?);
        } else {
            cores.insert(entry.parse()?);
        }
    }
    require(!cores.is_empty(), "empty CPU affinity")?;
    Ok(cores.into_iter().collect())
}

fn perf_record(file: &Path, freq: u32) -> Command {
    let mut cmd = Command::new("perf");
    cmd.args([
        "record",
        "-e",
        "cpu-clock",
        "-F",
        &freq.to_string(),
        "--call-graph",
        "fp",
        "--clockid",
        "mono",
        "-o",
    ])
    .arg(file)
    .arg("--");
    cmd
}

fn probe(root: &Path, core: usize) -> Result<bool> {
    let version = text(Command::new("perf").arg("version"));
    let log_path = root.join("perf-probe.txt");
    let mut detail = String::new();
    let available = if version.is_ok() {
        let log = fs::File::create(&log_path)?;
        let mut perf = perf_record(&root.join("probe.perf.data"), 499);
        perf.args(["taskset", "-c", &core.to_string()])
            .arg(env::current_exe()?)
            .arg("--probe-work")
            .stdout(Stdio::from(log.try_clone()?))
            .stderr(Stdio::from(log));
        match perf.spawn() {
            Ok(mut child) => match wait(&mut child, Duration::from_secs(45)) {
                Ok(status) => status.success(),
                Err(error) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    detail = error.to_string();
                    false
                }
            },
            Err(error) => {
                detail = error.to_string();
                false
            }
        }
    } else {
        detail = version.as_ref().unwrap_err().to_string();
        false
    };
    fs::write(
        root.join("perf-version.txt"),
        format!("{}\n", version.unwrap_or_else(|_| "unavailable".to_owned())),
    )?;
    let mut log = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path)?;
    writeln!(log, "{detail}")?;
    fs::write(
        root.join("perf-status.txt"),
        if available {
            "AVAILABLE_PROBE_ONLY\n"
        } else {
            "BLOCKED\n"
        },
    )?;
    Ok(available)
}

struct Worker {
    child: Child,
    input: Option<ChildStdin>,
    output: BufReader<ChildStdout>,
    data: Option<PathBuf>,
}

impl Worker {
    fn launch(
        binary: &Path,
        root: &Path,
        tag: &str,
        core: usize,
        freq: Option<u32>,
    ) -> Result<Self> {
        let data = freq.map(|_| root.join(format!("{tag}.perf.data")));
        let mut command = if let Some((freq, path)) = freq.zip(data.as_deref()) {
            let mut command = perf_record(path, freq);
            command.arg("taskset");
            command
        } else {
            Command::new("taskset")
        };
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        let mut child = command
            .args(["-c", &core.to_string()])
            .arg(binary)
            .arg("--serve-profile")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::from(fs::File::create(
                root.join(format!("{tag}.stderr.txt")),
            )?))
            .spawn()?;
        let input = child.stdin.take();
        let output = BufReader::new(child.stdout.take().unwrap());
        let mut worker = Self {
            child,
            input,
            output,
            data,
        };
        let mut line = String::new();
        worker.output.read_line(&mut line)?;
        require(
            line.trim() == "ready",
            format!("{tag}: driver startup failed"),
        )?;
        Ok(worker)
    }

    fn call(
        &mut self,
        name: &str,
        arm: &str,
        mode: &str,
        case: usize,
        rep: usize,
        writer: &mut csv::Writer<fs::File>,
    ) -> Result<()> {
        let input = self.input.as_mut().ok_or("worker already closed")?;
        writeln!(input, "{mode} {case}")?;
        input.flush()?;
        let mut line = String::new();
        self.output.read_line(&mut line)?;
        let values: Vec<_> = line.trim().split(',').collect();
        let keys: &[usize] = if mode == "fixed" {
            &[5, 6, 7, 8, 9, 10, 11, 12]
        } else {
            &[6, 13, 14, 15, 7, 8, 16, 9, 17, 18, 10, 11, 12]
        };
        let case_number = case.to_string();
        let repeat = rep.to_string();
        require(
            values.len() == keys.len() + 2 && values[..2] == [case_number.as_str(), mode],
            format!("driver response {case}/{rep}/{arm}"),
        )?;
        let mut row = ["-"; FIELDS.len()];
        row[..5].copy_from_slice(&[name, arm, &case_number, &repeat, mode]);
        for (&key, &value) in keys.iter().zip(&values[2..]) {
            row[key] = value;
        }
        writer.write_record(row)?;
        writer.flush()?;
        Ok(())
    }

    fn finish(&mut self) -> Result<()> {
        let mut input = self.input.take().ok_or("worker already closed")?;
        writeln!(input, "quit")?;
        input.flush()?;
        drop(input);
        require(
            wait(&mut self.child, Duration::from_secs(90))?.success(),
            "worker/perf failed",
        )
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        if self.child.try_wait().ok().flatten().is_none() {
            #[cfg(unix)]
            let _ = Command::new("kill")
                .args(["-KILL", "--", &format!("-{}", self.child.id())])
                .status();
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

struct Comparison<'a> {
    name: &'a str,
    left: &'a Path,
    right: &'a Path,
    freq: Option<u32>,
}

fn compare(
    root: &Path,
    matchup: &Comparison<'_>,
    core: usize,
    eligible: &[usize],
    shard: usize,
    mode: &str,
) -> Result<()> {
    let tag = format!("{}-{mode}", matchup.name);
    let mut workers = [
        Worker::launch(matchup.left, root, &format!("{tag}-A"), core, None)?,
        Worker::launch(matchup.right, root, &format!("{tag}-B"), core, matchup.freq)?,
    ];
    let mut writer = csv::WriterBuilder::new()
        .terminator(csv::Terminator::CRLF)
        .from_path(root.join(format!("{tag}.csv")))?;
    writer.write_record(FIELDS)?;
    let fixed = mode == "fixed";
    for case in (shard..1353)
        .step_by(8)
        .filter(|q| !fixed || eligible.binary_search(q).is_ok())
    {
        for rep in 0..if fixed { 3 } else { 1 } {
            let first = (case / 8 + rep) % 2;
            for arm in [first, 1 - first] {
                workers[arm].call(matchup.name, ["A", "B"][arm], mode, case, rep, &mut writer)?;
            }
        }
    }
    for worker in &mut workers {
        worker.finish()?;
    }
    if let Some(ref data) = workers[1].data {
        run(Command::new("perf")
            .args(["script", "-i"])
            .arg(data)
            .args(SCRIPT)
            .stdout(Stdio::from(fs::File::create(
                root.join(format!("{tag}.stacks.txt")),
            )?))
            .stderr(Stdio::from(fs::File::create(
                root.join(format!("{tag}.script.stderr.txt")),
            )?)))?;
    }
    Ok(())
}

fn execute(
    root: &Path,
    shard: usize,
    head: &str,
    run_id: &str,
    attempt: u32,
    profile_requested: bool,
) -> Result<()> {
    require(
        text(Command::new("git").args(["rev-parse", "HEAD"]))? == head,
        "exact HEAD",
    )?;
    run(Command::new("git").args(["diff", "--exit-code", "HEAD", "--"]))?;
    run(Command::new("git").args([
        "diff",
        "--exit-code",
        BASE,
        "HEAD",
        "--",
        "src",
        "Cargo.toml",
        "Cargo.lock",
        "docs/evidence/p0065-403b06b",
        "examples/support/fixed_depth.inc.rs",
    ]))?;
    let pins: BTreeMap<_, _> = PINS.into_iter().collect();
    for (path, expected) in &pins {
        require(
            profile::blob(Path::new(path))? == *expected,
            format!("frozen blob {path}"),
        )?;
    }
    let archive = format!("docs/evidence/p0067-bfe556c/ab/p0067-ab-{shard}-a1/ab.csv");
    let raw = capture(Command::new("git").args(["show", &format!("{ARCHIVE}:{archive}")]))?;
    let archived = root.join("archive.csv");
    fs::write(&archived, raw)?;
    require(
        profile::blob(&archived)? == ARCHIVE_BLOBS[shard],
        "archived tuple blob",
    )?;
    let affinity = cores()?;
    let core = affinity[0];
    fs::write(
        root.join("meta.json"),
        json_bytes(&json!({
            "head":head,"run":run_id,"attempt":attempt,"shard":shard,"worker":1,"budget_ms":1700,"fixed_depth":4,
            "fixed_repeats":3,"corpus":caro_tools::loss_replay::CORPUS,"base":BASE,"archive":ARCHIVE,"pins":pins,"affinity":affinity,
            "worker_cpu":core,"flags":BUILD,"symbol_flags":SYMBOL,"profile_requested":profile_requested
        }))?,
    )?;
    for (name, cmd, args) in [
        ("cpu", "lscpu", &[][..]),
        ("kernel", "uname", &["-a"]),
        ("toolchain", "rustc", &["-Vv"]),
        ("os", "cat", &["/etc/os-release"]),
    ] {
        fs::write(
            root.join(format!("{name}.txt")),
            format!("{}\n", text(Command::new(cmd).args(args))?),
        )?;
    }
    let available = probe(root, core)?;
    require(
        !profile_requested || available,
        "BLOCKED: perf unavailable; use a host with existing permission",
    )?;
    let native = root.join("native.bin");
    let symbol = root.join("symbol.bin");
    run(&mut profile::build_command(&native, false))?;
    run(&mut profile::build_command(&symbol, true))?;
    fs::write(
        root.join("binaries.sha256"),
        format!(
            "{}  native.bin\n{}  symbol.bin\n",
            file_sha(&native)?,
            file_sha(&symbol)?
        ),
    )?;
    let eligible = profile::listing(&native)?;
    require(
        eligible == profile::listing(&symbol)?,
        "native/symbol corpus mismatch",
    )?;
    let mut matchups = vec![Comparison {
        name: "flags",
        left: &native,
        right: &symbol,
        freq: None,
    }];
    if profile_requested {
        matchups.extend([
            Comparison {
                name: "sample499",
                left: &symbol,
                right: &symbol,
                freq: Some(499),
            },
            Comparison {
                name: "sample199",
                left: &symbol,
                right: &symbol,
                freq: Some(199),
            },
        ]);
    }
    for matchup in &matchups {
        for mode in MODES {
            compare(root, matchup, core, &eligible, shard, mode)?;
        }
    }
    Ok(())
}

fn main() -> Result<()> {
    if env::args_os().skip(1).eq(["--probe-second"]) {
        let start = std::time::Instant::now();
        while start.elapsed() < Duration::from_secs(1) {
            compile_probe();
        }
        return Ok(());
    }
    if env::args_os().skip(1).eq(["--probe-work"]) {
        compile_probe();
        return Ok(());
    }
    let (mut args, profile) = profile::args()?;
    let out = profile::absolute(&args.path("--out")?)?;
    let shard = args.string("--shard")?.parse::<usize>()?;
    let head = args.string("--head")?;
    let run = args.string("--run")?;
    let attempt = args.string("--attempt")?.parse::<u32>()?;
    args.finish()?;
    require(
        cfg!(all(target_os = "linux", target_pointer_width = "64")) && shard < 8,
        "64-bit Linux and shard 0..7 required",
    )?;
    if let Some(parent) = out.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::create_dir(&out)?;
    let result = execute(&out, shard, &head, &run, attempt, profile);
    let status = match &result {
        Ok(()) => "COMPLETE_RAW_ONLY\n".to_owned(),
        Err(error) => format!("INCOMPLETE\n{error:?}\n"),
    };
    fs::write(out.join("execution-status.txt"), status)?;
    profile::write_manifest(&out)?;
    result
}
