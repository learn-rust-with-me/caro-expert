use caro_tools::{
    Flags, Result, json_bytes,
    loss_replay::{self, CORPUS, Case, Oracle, Row},
    replay_board::AREA,
    replay_report::{csv_with_meta, sequence},
    require,
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    io::{self, Write},
};

const SOURCE: &str = "ac6feb398c1d3580d5f0801d4ef320e15ba10caf";

struct Trial {
    position: usize,
    wall_us: u64,
    old_bad: bool,
    new_bad: bool,
    escapes: usize,
    own: bool,
    recorded_win: bool,
}

#[derive(Default)]
struct Audit {
    trials: BTreeMap<(usize, usize), Trial>,
    stages: BTreeMap<&'static str, u64>,
    coverage: BTreeMap<&'static str, u64>,
    oracle: Oracle,
}

impl Audit {
    fn check(&mut self, r: Row, index: usize, trial: usize, case: &Case) -> Result<()> {
        let number = |key: &str| -> Result<u64> { Ok(r[key].parse()?) };
        require(
            r["case"].parse::<usize>()? == index
                && r["trial"].parse::<usize>()? == trial
                && !self.trials.contains_key(&(index, trial)),
            "duplicate/order",
        )?;
        require(
            (
                r["opponent"].as_str(),
                r["pair"].parse()?,
                r["side"].as_str(),
                r["ply"].parse()?,
                r["played"].parse()?,
                r["recorded_us"].parse()?,
                r["recorded_depth"].parse()?,
                r["recorded_kind"].as_str(),
            ) == (
                case.opponent,
                case.pair,
                case.color.as_str(),
                case.ply,
                case.played,
                case.recorded_us,
                case.recorded_depth,
                case.recorded_kind.as_str(),
            ),
            "historical mismatch",
        )?;
        let board = &case.board;
        let side = case.player;
        let position = r["move"].parse()?;
        self.oracle.mandatory(board, side, case.played)?;
        self.oracle.mandatory(board, side, position)?;
        let own = self.oracle.win3(board, side);
        let recorded_win = self.oracle.played_win3(board, side, case.played)?;
        let replay_win = self.oracle.played_win3(board, side, position)?;
        let old_bad = self.oracle.danger(board, side, case.played)?;
        let new_bad = self.oracle.danger(board, side, position)?;
        for (key, value) in [
            ("own_win3", own),
            ("recorded_win3", recorded_win),
            ("replay_win3", replay_win),
            ("recorded_danger", old_bad),
            ("replay_danger", new_bad),
        ] {
            require(
                number(key)? == u64::from(value),
                format!("bounded oracle mismatch case {index} {key}"),
            )?;
        }
        let escapes = if old_bad || new_bad {
            let count = self.oracle.escapes(board, side)?;
            require(
                number("escape_count")? == count as u64,
                "escape count mismatch",
            )?;
            count
        } else {
            require(r["escape_count"] == "-", "unexpected escape count")?;
            0
        };
        let wall_us = number("wall_us")?;
        require(
            number("qnodes")? <= number("nodes")?
                && (number("depth")?..=12).contains(&number("attempted_depth")?),
            "search accounting",
        )?;
        let vcf = loss_replay::probe(&r["vcf"])?;
        let vct = loss_replay::probe(&r["vct"])?;
        let root: Vec<usize> = sequence(&r["root_before"])?;
        let after: Vec<usize> = sequence(&r["root_after"])?;
        let defense = loss_replay::defense(&r["defense"])?;
        require(
            root.iter().collect::<BTreeSet<_>>().len() == root.len()
                && root.iter().all(|&z| z < AREA && board[z] == 0),
            "root set",
        )?;
        require(
            root.starts_with(&defense.iter().map(|&(q, _)| q).collect::<Vec<_>>()),
            "root probe coverage/order",
        )?;
        let proven: BTreeSet<_> = defense
            .iter()
            .filter(|(_, v)| v.proof.is_some())
            .map(|&(q, _)| q)
            .collect();
        let is_pvs = r["kind"] == "PVS";
        if is_pvs {
            let expected: Vec<_> = root
                .iter()
                .copied()
                .filter(|q| proven.len() == root.len() || !proven.contains(q))
                .collect();
            require(
                after == expected && after.contains(&position),
                "pruning/selection",
            )?;
        } else {
            require(
                after.is_empty() && defense.is_empty(),
                "shortcut root state",
            )?;
        }
        let probes: Vec<_> = vcf
            .iter()
            .chain(&vct)
            .chain(defense.iter().map(|(_, p)| p))
            .collect();
        require(
            number("tactical_nodes")? == probes.iter().map(|v| v.nodes).sum::<u64>(),
            "tactical nodes",
        )?;
        let short = probes
            .iter()
            .filter(|v| v.proof.is_some_and(|(_, ply)| ply <= 5))
            .count()
            + usize::from(r["kind"] == "Win/block" && r["proof"] == "1");
        let long = probes
            .iter()
            .filter(|v| v.proof.is_some_and(|(_, ply)| ply > 5))
            .count();
        require(
            number("short_proofs_verified")? == short as u64
                && number("long_proofs_unverified")? == long as u64,
            "proof accounting",
        )?;
        for (key, time) in [
            ("setup_us", number("setup_us")?),
            ("vcf_us", vcf.map_or(0, |p| p.us)),
            ("vct_us", vct.map_or(0, |p| p.us)),
            ("defense_us", number("defense_us")?),
            ("pvs_us", number("pvs_us")?),
            ("wall_us", wall_us),
        ] {
            *self.stages.entry(key).or_default() += time;
        }
        for (key, count) in [
            ("root_candidates", root.len()),
            ("root_probed", defense.len()),
            ("proven", proven.len()),
            ("removed", if is_pvs { root.len() - after.len() } else { 0 }),
            ("short_verified", short),
            ("long_unverified", long),
            (
                "q_horizon_checked",
                number("q_horizon_checked")?.try_into()?,
            ),
        ] {
            *self.coverage.entry(key).or_default() += count as u64;
        }
        self.trials.insert(
            (index, trial),
            Trial {
                position,
                wall_us,
                old_bad,
                new_bad,
                escapes,
                own,
                recorded_win,
            },
        );
        Ok(())
    }

    fn finish(self, head: &str, cases: &[Case]) -> Result<Value> {
        require(self.trials.len() == 2706, "replay coverage")?;
        let mut groups = BTreeMap::new();
        for opponent in ["p000", "p0063"] {
            let indices: Vec<_> = cases
                .iter()
                .enumerate()
                .filter(|(_, case)| case.opponent == opponent)
                .map(|(i, _)| i)
                .collect();
            let (mut hist, mut repeat, mut one, mut miss) =
                (Vec::new(), Vec::new(), Vec::new(), Vec::new());
            let mut same = 0;
            let mut timings = Vec::new();
            for &i in &indices {
                let a = &self.trials[&(i, 0)];
                let z = &self.trials[&(i, 1)];
                if a.old_bad && a.escapes > 0 {
                    hist.push(i);
                }
                let bad_a = a.new_bad && a.escapes > 0;
                let bad_z = z.new_bad && z.escapes > 0;
                if bad_a && bad_z {
                    repeat.push(i);
                } else if bad_a || bad_z {
                    one.push(i);
                }
                if a.own && !a.recorded_win {
                    miss.push(i);
                }
                same += usize::from(a.position == z.position);
                timings.extend([a.wall_us, z.wall_us]);
            }
            timings.sort_unstable();
            let n = timings.len();
            groups.insert(opponent,json!({
                "cases":indices.len(),"historical_avoidable_bounded_losses":hist,"repeated_replay_avoidable_bounded_losses":repeat,
                "one_trial_avoidable_bounded_losses":one,"historical_missed_short_opportunities":miss,"same_move_in_both_trials":same,
                "p50_ms":(timings[(n-1)/2]+timings[n/2]) as f64/2000.0,"max_ms":timings[n-1] as f64/1000.0,
                "over_2000_ms":timings.iter().filter(|&&t|t>2_000_000).count()
            }));
        }
        let pass = groups.values().all(|group| group["over_2000_ms"] == 0);
        Ok(
            json!({"head":head,"corpus":CORPUS,"source":SOURCE,"cases":cases.len(),"trials":self.trials.len(),
            "stage_us":self.stages,"root_and_proof_counts":self.coverage,"matchups":groups,
            "latency_gate":if pass{"PASS"}else{"FAIL"},"strength":"NOT_RETESTED","promotion":"NOT_ACCEPTED"}),
        )
    }
}

fn main() -> Result<()> {
    if env::args_os().skip(1).eq(["--check-corpus"]) {
        let cases = loss_replay::corpus()?;
        let mut board = [0; AREA];
        for q in [111, 112, 113] {
            board[q] = 2;
        }
        let mut oracle = Oracle::default();
        require(
            oracle.danger(&board, 1, 0)? && !oracle.danger(&board, 1, 110)?,
            "oracle regression",
        )?;
        println!(
            "{} loss decisions, bounded oracle regression PASS",
            cases.len()
        );
        return Ok(());
    }
    let mut flags = Flags::parse()?;
    let root = flags.path("--root")?;
    let head = flags.string("--sha")?;
    let run = flags.string("--run")?;
    let attempt = flags.string("--attempt")?;
    let output = flags.path("--output")?;
    flags.finish()?;
    let cases = loss_replay::corpus()?;
    let directory = |shard| format!("p0066-replay-{shard}-a{attempt}");
    require(
        loss_replay::directory_names(&root)? == (0..8).map(directory).collect(),
        "missing or mixed shards",
    )?;
    let mut audit = Audit::default();
    for shard in 0..8 {
        let folder = root.join(directory(shard));
        loss_replay::verify_manifest(
            &folder,
            &[
                "replay.csv",
                "head.txt",
                "run.txt",
                "toolchain.txt",
                "cpu.txt",
            ],
        )?;
        require(
            fs::read_to_string(folder.join("head.txt"))?.trim() == head
                && fs::read_to_string(folder.join("run.txt"))?.trim() == format!("{run}:{attempt}"),
            "mixed head/attempt",
        )?;
        let (meta, mut csv) = csv_with_meta(&folder.join("replay.csv"))?;
        let shard_number = shard.to_string();
        require(
            meta.iter()
                .map(|(k, v)| (k.as_str(), v.as_str()))
                .eq(BTreeMap::from([
                    ("head", head.as_str()),
                    ("corpus", CORPUS),
                    ("source", SOURCE),
                    ("shard", &shard_number),
                    ("budget_ms", "1700"),
                    ("mode", "single"),
                    ("repeats", "2"),
                ])),
            "meta mismatch",
        )?;
        let rows = csv.deserialize::<Row>().collect::<csv::Result<Vec<_>>>()?;
        let expected: Vec<_> = (shard..cases.len())
            .step_by(8)
            .flat_map(|i| [(i, 0), (i, 1)])
            .collect();
        require(rows.len() == expected.len(), "shard length")?;
        for (row, (i, t)) in rows.into_iter().zip(expected) {
            audit.check(row, i, t, &cases[i])?;
        }
    }
    let result = audit.finish(&head, &cases)?;
    if let Some(parent) = output.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    let bytes = json_bytes(&result)?;
    fs::write(output, &bytes)?;
    io::stdout().write_all(&bytes)?;
    require(result["latency_gate"] == "PASS", "latency gate")
}
