use caro_tools::{Result, json_bytes, profile::listing, require};
use serde_json::json;
use std::{
    env, fs,
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

struct Worker {
    child: Child,
    input: Option<ChildStdin>,
    output: BufReader<ChildStdout>,
}

impl Worker {
    fn launch(binary: &Path) -> Result<Self> {
        let mut child = Command::new(binary)
            .arg("--serve")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let input = child.stdin.take();
        let output = BufReader::new(child.stdout.take().unwrap());
        let mut worker = Self {
            child,
            input,
            output,
        };
        let mut ready = String::new();
        worker.output.read_line(&mut ready)?;
        require(ready.trim() == "ready", "driver not ready")?;
        Ok(worker)
    }

    fn query(&mut self, kind: &str, case: usize, expected: usize) -> Result<Vec<String>> {
        let stdin = self.input.as_mut().ok_or("driver already closed")?;
        writeln!(stdin, "{kind} {case}")?;
        stdin.flush()?;
        let mut row = String::new();
        self.output.read_line(&mut row)?;
        let fields: Vec<_> = row.trim().split(',').map(str::to_owned).collect();
        require(
            fields.len() == expected && fields[0] == case.to_string() && fields[1] == kind,
            "unexpected driver reply",
        )?;
        Ok(fields)
    }

    fn finish(&mut self) -> Result<()> {
        let mut stdin = self.input.take().ok_or("driver already closed")?;
        writeln!(stdin, "quit")?;
        stdin.flush()?;
        drop(stdin);
        let deadline = Instant::now() + Duration::from_secs(15);
        while Instant::now() < deadline {
            if let Some(status) = self.child.try_wait()? {
                return require(status.success(), format!("driver exited with {status}"));
            }
            thread::sleep(Duration::from_millis(20));
        }
        Err("driver did not quit within 15 seconds".into())
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        if self.child.try_wait().ok().flatten().is_none() {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

fn main() -> Result<()> {
    let [native, symbol, out]: [PathBuf; 3] = env::args_os()
        .skip(1)
        .map(PathBuf::from)
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| "usage: p0068-preflight NATIVE SYMBOL OUTPUT")?;
    fs::create_dir_all(&out)?;
    let ids = listing(&native)?;
    require(
        ids == listing(&symbol)?,
        "native/symbol eligibility differs",
    )?;
    let selected = (0..8)
        .map(|shard| {
            ids.iter()
                .copied()
                .find(|id| id % 8 == shard)
                .ok_or("missing eligible shard")
        })
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let mut workers = [Worker::launch(&native)?, Worker::launch(&symbol)?];
    let names = ["native", "symbol"];
    let mut smoke = fs::File::create(out.join("smoke.csv"))?;
    for &case in &selected {
        let mut fixed = Vec::new();
        for rep in 0..3 {
            let order = (case / 8 + rep) % 2;
            for index in [order, 1 - order] {
                let reply = workers[index].query("fixed", case, 7)?;
                require(reply[6].parse::<u64>()? > 0, "invalid fixed timing")?;
                writeln!(smoke, "{},{rep},{}", names[index], reply.join(","))?;
                smoke.flush()?;
                fixed.push(reply[..6].to_vec());
            }
        }
        require(
            fixed.iter().all(|entry| entry == &fixed[0]),
            format!("case {case}: fixed tuple mismatch"),
        )?;
        let order = (case / 8) % 2;
        for index in [order, 1 - order] {
            let reply = workers[index].query("full", case, 12)?;
            writeln!(smoke, "{},0,{}", names[index], reply.join(","))?;
            smoke.flush()?;
            require(
                (1..=2_000_000_000).contains(&reply[9].parse::<u64>()?)
                    && matches!(
                        (reply[10].as_str(), reply[11].as_str()),
                        ("0", "-") | ("1", "0")
                    ),
                "invalid full-turn timing/profile",
            )?;
        }
    }
    for worker in &mut workers {
        worker.finish()?;
    }
    fs::write(
        out.join("smoke.json"),
        json_bytes(&json!({
            "status":"SMOKE_PASS_ONLY", "cases":selected, "fixed_pairs":24, "full_calls":16,
            "eligible_total":ids.len(), "calibration":"PENDING", "attribution":"PENDING", "promotion":"PROHIBITED"
        }))?,
    )?;
    Ok(())
}
