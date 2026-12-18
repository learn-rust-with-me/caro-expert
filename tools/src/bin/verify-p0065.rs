use caro_tools::{
    Flags, Result, file_sha, json_bytes,
    python_random::PythonRandom,
    replay_board::{AREA, N, canonical, immediate, play, replay, side, wins},
    replay_report::{csv_with_meta, sequence},
    require, text,
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::Command,
};

const SEED: u32 = 6_502_026;
const BASE: &str = "ac6feb398c1d3580d5f0801d4ef320e15ba10caf";
const OPPONENTS: [(&str, &str); 2] = [
    ("p0063", "445512883ae1f802afc6706aaaf061b095d5f08f"),
    ("p000", "174c920a1eb9321ef1a03da05cef7256d3232223"),
];
const OPENINGS: &str = "examples/support/p0065_openings.csv";
const PINS: [(&str, &str); 11] = [
    ("src/engine.rs", "9232adb759e11f45cf7f14b9d8b30aeae04d7b05"),
    (
        "examples/support/engine_p0063.rs",
        "e8fe59a6cd95a7895a3755736978e58b6d3d0dfe",
    ),
    (
        "examples/support/engine_v02.rs",
        "14e9997f2b4b446eb57b77964a3ce697bbcce159",
    ),
    ("src/board.rs", "0ae2d67fd24059df387801155d4df5136fa69e2d"),
    ("Cargo.lock", "f63d2ccd5e15fe72a0353f2d6d9ad4a217efd3e8"),
    (OPENINGS, "9d3f2a63af70c4ccabede6d80182247cf36fd528"),
    (
        "examples/support/p0062_openings.csv",
        "c2fa2b8ad9a378ed25bfe67d2b0fe90b04fd56e9",
    ),
    (
        "docs/evidence/p0062-ee023f6/games-0.csv",
        "27f0501f6ac56a9e939c9992efac82d07710278f",
    ),
    (
        "docs/evidence/p0062-ee023f6/games-1.csv",
        "ad325bfcca6842cefe43cf3f249bf7664f659d96",
    ),
    (
        "docs/evidence/p0062-ee023f6/games-2.csv",
        "42b22c35c11443691e9f6e33cb524fb5c407397e",
    ),
    (
        "docs/evidence/p0062-ee023f6/games-3.csv",
        "f81101ee65887bf6717dc03e2ace4c8c9247f0e4",
    ),
];
const PIN_FILES: [(&str, &str); 6] = [
    ("engine_blob.txt", PINS[0].1),
    ("p0063_blob.txt", PINS[1].1),
    ("p000_blob.txt", PINS[2].1),
    ("board_blob.txt", PINS[3].1),
    ("lock_blob.txt", PINS[4].1),
    ("opening_blob.txt", PINS[5].1),
];
const LENGTHS: [usize; 10] = [4, 5, 6, 7, 8, 9, 4, 5, 6, 7];
const STRATA: [&str; 4] = ["central-compact", "central-wide", "edge", "split-cluster"];
const FIELDS: [&str; 15] = [
    "pair",
    "candidate_side",
    "result",
    "plies",
    "opening_len",
    "game_wall_us",
    "moves",
    "wall_us",
    "engine_ms",
    "depth",
    "nodes",
    "qnodes",
    "tactical_nodes",
    "proof",
    "kind",
];
type Row = BTreeMap<String, String>;
type OpeningKeys = BTreeSet<[Vec<isize>; 2]>;

fn read_openings(path: &str) -> Result<Vec<Vec<usize>>> {
    fs::read_to_string(path)?
        .lines()
        .filter(|line| !line.is_empty())
        .map(|line| line.split(',').map(|v| Ok(v.parse()?)).collect())
        .collect()
}

fn historical() -> Result<OpeningKeys> {
    let mut keys = read_openings("examples/support/p0062_openings.csv")?
        .iter()
        .map(|m| canonical(m))
        .collect::<OpeningKeys>();
    let mut count = 0;
    for i in 0..4 {
        let (_, mut csv) = csv_with_meta(Path::new(&format!(
            "docs/evidence/p0062-ee023f6/games-{i}.csv"
        )))?;
        for row in csv.deserialize::<Row>() {
            let moves = sequence(&row?["moves"])?;
            require(replay(&moves)?.1.is_some(), "historical game not terminal")?;
            count += 1;
            keys.extend((4..=9.min(moves.len())).map(|n| canonical(&moves[..n])));
        }
    }
    require(
        count == 40 && keys.len() == 153,
        "historical corpus coverage",
    )?;
    Ok(keys)
}

fn rect(a: usize, b: usize, c: usize, d: usize) -> Vec<usize> {
    (a..=b)
        .flat_map(|row| (c..=d).map(move |col| row * N + col))
        .collect()
}

fn regenerate(mut seen: OpeningKeys) -> Result<Vec<Vec<usize>>> {
    let pools = [
        rect(5, 9, 5, 9),
        rect(3, 11, 3, 11),
        rect(0, 4, 4, 10),
        rect(2, 5, 2, 5)
            .into_iter()
            .chain(rect(9, 12, 9, 12))
            .collect(),
    ];
    let mut state = SEED;
    let mut result = Vec::with_capacity(40);
    for (group, pool) in pools.iter().enumerate() {
        for length in LENGTHS {
            let mut accepted = None;
            for _ in 0..10_000 {
                let mut cells = [0; AREA];
                let mut moves = Vec::with_capacity(length);
                for j in 0..length {
                    let pool = if group == 3 {
                        let offset = j / 2 % 2 * 16;
                        &pool[offset..offset + 16]
                    } else {
                        pool.as_slice()
                    };
                    let available: Vec<_> =
                        pool.iter().copied().filter(|&q| cells[q] == 0).collect();
                    let q = if j == 0 && group == 0 {
                        112
                    } else {
                        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                        available[state as usize % available.len()]
                    };
                    cells[q] = 1 + (j % 2) as u8;
                    moves.push(q);
                }
                if moves
                    .iter()
                    .enumerate()
                    .any(|(i, &q)| wins(&cells, q, 1 + (i % 2) as u8))
                    || !immediate(&cells, 1).is_empty()
                    || !immediate(&cells, 2).is_empty()
                {
                    continue;
                }
                if seen.insert(canonical(&moves)) {
                    accepted = Some(moves);
                    break;
                }
            }
            result.push(accepted.ok_or("opening rejection limit")?);
        }
    }
    Ok(result)
}

fn validate(openings: &[Vec<usize>], mut seen: OpeningKeys) -> Result<()> {
    require(openings.len() == 40, "opening count")?;
    for (i, moves) in openings.iter().enumerate() {
        require(moves.len() == LENGTHS[i % 10], "opening length/stratum")?;
        let (cells, result) = replay(moves)?;
        require(
            result.is_none() && immediate(&cells, 1).is_empty() && immediate(&cells, 2).is_empty(),
            "terminal/immediate-win opening",
        )?;
        require(
            seen.insert(canonical(moves)),
            "D4 duplicate (new or historical)",
        )?;
    }
    require(
        openings
            .iter()
            .filter(|m| m.len().is_multiple_of(2))
            .count()
            == 20,
        "side-to-move balance",
    )
}

fn suite() -> Result<Vec<Vec<usize>>> {
    for (path, digest) in PINS {
        let actual = text(Command::new("git").args(["hash-object", "--no-filters", "--", path]))?;
        require(actual == digest, format!("source pin mismatch: {path}"))?;
    }
    let old = historical()?;
    let openings = read_openings(OPENINGS)?;
    validate(&openings, old.clone())?;
    require(
        openings == regenerate(old)?,
        "suite differs from preregistered generator",
    )?;
    Ok(openings)
}

fn files() -> BTreeSet<&'static str> {
    PIN_FILES
        .into_iter()
        .map(|(name, _)| name)
        .chain([
            "games.csv",
            "head.txt",
            "run.txt",
            "cpu.txt",
            "toolchain.txt",
        ])
        .collect()
}

fn manifest(folder: &Path) -> Result<()> {
    let expected = files();
    let names: BTreeSet<_> = fs::read_dir(folder)?
        .map(|entry| entry.map(|entry| entry.file_name().to_string_lossy().into_owned()))
        .collect::<io::Result<_>>()?;
    require(
        names.iter().map(String::as_str).collect::<BTreeSet<_>>()
            == expected
                .iter()
                .copied()
                .chain(["manifest.sha256"])
                .collect(),
        "unexpected/missing artifact files",
    )?;
    let data = fs::read_to_string(folder.join("manifest.sha256"))?;
    let mut seen = BTreeSet::new();
    for line in data.lines() {
        let (digest, name) = line
            .split_once(char::is_whitespace)
            .ok_or("manifest entry")?;
        let name = name.trim_start().trim_start_matches('*');
        require(
            expected.contains(name) && seen.insert(name) && digest.len() == 64,
            "manifest entry",
        )?;
        require(
            file_sha(&folder.join(name))? == digest,
            format!("SHA-256 mismatch: {name}"),
        )?;
    }
    require(seen == expected, "incomplete manifest")
}

#[derive(Default)]
struct Stats {
    wall: Vec<i64>,
    depth: BTreeMap<i64, usize>,
    kind: BTreeMap<String, usize>,
    nodes: i64,
    qnodes: i64,
    tactical_nodes: i64,
    positive: usize,
    immediate: usize,
    longer: usize,
    violations: Vec<Value>,
    telemetry: usize,
}

impl Stats {
    fn report(&self) -> Result<Value> {
        let mut values = self.wall.clone();
        values.sort_unstable();
        let n = values.len();
        require(n > 0, "empty timing data")?;
        let measured = self.telemetry > 0;
        Ok(
            json!({"depth":self.depth, "nodes":self.nodes,"qnodes":measured.then_some(self.qnodes),
            "tactical_nodes":measured.then_some(self.tactical_nodes), "positive_proof_claims":measured.then_some(self.positive),
            "immediate_proof_verified":measured.then_some(self.immediate),"long_proof_claims_unverified":measured.then_some(self.longer),
            "tactical_violations":self.violations,"kind":self.kind,"telemetry_turns":self.telemetry,
            "timing":{"moves":n, "p50_ms":(values[(n-1)/2] + values[n/2]) as f64 / 2000.0,
                "p95_ms":values[(95*n).div_ceil(100)-1] as f64 / 1000.0,
                "p99_ms":values[(99*n).div_ceil(100)-1] as f64 / 1000.0,
                "max_ms":values[n-1] as f64 / 1000.0,
                "over_2000_ms":values.iter().filter(|&&us| us > 2_000_000).count()}}),
        )
    }
}

fn audit(
    row: &Row,
    opening: &[usize],
    opponent: &str,
    stats: &mut [Stats; 2],
    pair: usize,
    color: &str,
) -> Result<&'static str> {
    let moves = sequence(&row["moves"])?;
    require(
        row["opening_len"].parse::<usize>()? == opening.len() && moves.starts_with(opening),
        "opening mismatch",
    )?;
    require(
        row["plies"].parse::<usize>()? == moves.len()
            && opening.len() < moves.len()
            && moves.len() <= AREA,
        "ply trace",
    )?;
    let traces: BTreeMap<_, Vec<_>> = FIELDS[7..]
        .iter()
        .map(|&key| (key, row[key].split(';').collect()))
        .collect();
    require(
        traces
            .values()
            .all(|v| v.len() == moves.len() - opening.len()),
        "turn trace length",
    )?;
    let (mut cells, mut terminal) = replay(opening)?;
    let mut total = 0;
    for (j, &q) in moves[opening.len()..].iter().enumerate() {
        require(
            terminal.is_none() && q < AREA && cells[q] == 0,
            "illegal or post-terminal move",
        )?;
        let index = opening.len() + j;
        let color_id = 1 + (index % 2) as u8;
        let ours = side(index) == color;
        let stats = &mut stats[usize::from(!ours)];
        let number = |k| -> Result<i64> { Ok(traces[k][j].parse()?) };
        let (wall, elapsed, depth, nodes) = (
            number("wall_us")?,
            number("engine_ms")?,
            number("depth")?,
            number("nodes")?,
        );
        require(
            wall >= 0
                && (0..=i128::from(wall) + 1000).contains(&(i128::from(elapsed) * 1000))
                && (0..=12).contains(&depth)
                && nodes >= 0,
            "invalid timing/depth/nodes",
        )?;
        total += wall;
        let own = immediate(&cells, color_id);
        let other = immediate(&cells, 3 - color_id);
        if (!own.is_empty() && !own.contains(&q))
            || (own.is_empty() && other.len() == 1 && other[0] != q)
        {
            stats
                .violations
                .push(json!({"pair":pair,"candidate_side":color,"ply":index,"move":q}));
        }
        let kind = traces["kind"][j];
        if ours || opponent == "p0063" {
            let (qnodes, tactical, proof) = (
                number("qnodes")?,
                number("tactical_nodes")?,
                number("proof")?,
            );
            require(
                (0..=nodes).contains(&qnodes) && tactical >= 0,
                "node accounting",
            )?;
            require(
                proof == 0 || ((1..=24).contains(&proof) && proof % 2 == 1 && depth == 0),
                "proof/depth accounting",
            )?;
            require(
                matches!(kind, "Immediate" | "VCF" | "VCT" | "PVS"),
                "search kind",
            )?;
            require(
                !matches!(kind, "VCF" | "VCT") || proof > 0,
                "tactical kind without proof",
            )?;
            if proof == 1 {
                require(own.contains(&q), "false one-ply proof")?;
                stats.immediate += 1;
            }
            stats.longer += usize::from(proof > 1);
            stats.positive += usize::from(proof > 0);
            stats.qnodes += qnodes;
            stats.tactical_nodes += tactical;
            stats.telemetry += 1;
        } else {
            require(
                ["qnodes", "tactical_nodes", "proof"]
                    .iter()
                    .all(|&key| traces[key][j] == "-")
                    && kind == "NA",
                "P000 unavailable telemetry fabricated",
            )?;
        }
        *stats.kind.entry(kind.into()).or_default() += 1;
        stats.wall.push(wall);
        *stats.depth.entry(depth).or_default() += 1;
        stats.nodes += nodes;
        terminal = play(&mut cells, q, color_id)?;
    }
    require(
        row["game_wall_us"].parse::<i64>()? >= total,
        "invalid total game wall",
    )?;
    let actual = match terminal {
        None => "cap",
        Some("draw") => "draw",
        Some(winner) if winner == color => "win",
        _ => "loss",
    };
    require(row["result"] == actual, "incorrect terminal result")?;
    Ok(actual)
}

fn count<'a>(
    rows: impl Iterator<Item = &'a &'static str> + Clone,
) -> BTreeMap<&'static str, usize> {
    ["win", "loss", "draw", "cap"]
        .into_iter()
        .map(|kind| (kind, rows.clone().filter(|&&value| value == kind).count()))
        .collect()
}

fn bootstrap(pairs: &[f64]) -> Result<[f64; 2]> {
    require(pairs.len() == 40, "paired sample count")?;
    let mut rng = PythonRandom::new(SEED);
    let mut samples: Vec<_> = (0..10_000)
        .map(|_| {
            pairs
                .chunks_exact(10)
                .flat_map(|group| std::iter::repeat_n(group, 10))
                .map(|group| rng.choice(group))
                .sum::<f64>()
                / 40.0
        })
        .collect();
    samples.sort_by(f64::total_cmp);
    Ok([samples[249], samples[9749]])
}

fn verify(root: &Path, sha: &str, run: &str, attempt: &str) -> Result<Value> {
    let openings = suite()?;
    let folders = |opp, shard| format!("p0065-games-{opp}-{shard}-a{attempt}");
    let expected: BTreeSet<_> = OPPONENTS
        .into_iter()
        .flat_map(|(opp, _)| (0..8).map(move |shard| folders(opp, shard)))
        .collect();
    let names: BTreeSet<_> = fs::read_dir(root)?
        .map(|entry| entry.map(|entry| entry.file_name().to_string_lossy().into_owned()))
        .collect::<io::Result<_>>()?;
    require(names == expected, "missing/extra shards or mixed attempts")?;

    let mut matchups = BTreeMap::new();
    for (opp, opponent_sha) in OPPONENTS {
        let mut rows = BTreeMap::new();
        let mut stats = [Stats::default(), Stats::default()];
        for shard in 0..8 {
            let folder = root.join(folders(opp, shard));
            manifest(&folder)?;
            for (name, pin) in PIN_FILES {
                require(
                    fs::read_to_string(folder.join(name))?.trim() == pin,
                    format!("pin mismatch {name}"),
                )?;
            }
            require(
                fs::read_to_string(folder.join("head.txt"))?.trim() == sha,
                "head mismatch",
            )?;
            require(
                fs::read_to_string(folder.join("run.txt"))?.trim() == format!("{run}:{attempt}"),
                "run/attempt mismatch",
            )?;
            for name in ["cpu.txt", "toolchain.txt"] {
                require(
                    !fs::read_to_string(folder.join(name))?.trim().is_empty(),
                    format!("missing {name}"),
                )?;
            }
            let (meta, mut csv) = csv_with_meta(&folder.join("games.csv"))?;
            let shard_id = shard.to_string();
            let seed = SEED.to_string();
            let expected = BTreeMap::from([
                ("head", sha),
                ("candidate", BASE),
                ("opponent", opp),
                ("opponent_sha", opponent_sha),
                ("seed", &seed),
                ("shard", &shard_id),
                ("budget_ms", "1700"),
                ("max_plies", "225"),
                ("mode", "single"),
            ]);
            require(
                meta.iter()
                    .map(|(k, v)| (k.as_str(), v.as_str()))
                    .eq(expected),
                "metadata mismatch",
            )?;
            require(csv.headers()?.iter().eq(FIELDS), "unexpected CSV schema")?;
            let data = csv.deserialize::<Row>().collect::<csv::Result<Vec<_>>>()?;
            require(data.len() == 10, "incomplete shard")?;
            for (i, row) in data.iter().enumerate() {
                let pair = shard * 5 + 1 + i / 2;
                let color = side(i + usize::from(pair.is_multiple_of(2)));
                require(
                    (
                        row["pair"].parse::<usize>()?,
                        row["candidate_side"].as_str(),
                    ) == (pair, color)
                        && !rows.contains_key(&(pair, color)),
                    "pair/order/color mismatch",
                )?;
                rows.insert(
                    (pair, color),
                    audit(row, &openings[pair - 1], opp, &mut stats, pair, color)?,
                );
            }
        }
        require(rows.len() == 80, "missing games")?;
        let counts = count(rows.values());
        let by_color = ["X", "O"]
            .into_iter()
            .map(|color| {
                (
                    color,
                    count(
                        rows.iter()
                            .filter(|((_, side), _)| *side == color)
                            .map(|(_, v)| v),
                    ),
                )
            })
            .collect::<BTreeMap<_, _>>();
        let by_stratum = STRATA
            .into_iter()
            .enumerate()
            .map(|(i, name)| {
                (
                    name,
                    count(
                        rows.iter()
                            .filter(|((p, _), _)| (p - 1) / 10 == i)
                            .map(|(_, v)| v),
                    ),
                )
            })
            .collect::<BTreeMap<_, _>>();
        let losses: Vec<_> = rows
            .iter()
            .filter(|&(_, &value)| value == "loss")
            .map(|(&(pair, color), _)| json!({"pair":pair,"candidate_side":color}))
            .collect();
        let latency = stats
            .iter()
            .all(|s| s.wall.iter().all(|&us| us <= 2_000_000));
        let tactical = stats[0].violations.is_empty();
        let mut report = json!({
            "opponent_sha":opponent_sha,"games_replayed":rows.len(),"counts":counts,
            "by_color":by_color,"by_stratum":by_stratum,"candidate":stats[0].report()?,"opponent":stats[1].report()?,"losses":losses,
            "latency_gate":if latency{"PASS"}else{"FAIL"},"tactical_gate":if tactical{"PASS"}else{"FAIL"},
            "score":null,"paired_bootstrap_95_interval":null,"strength_gate":"NOT_ESTABLISHED"
        });
        if counts["cap"] == 0 {
            let weight = |result| match result {
                "win" => 1.0,
                "draw" => 0.5,
                _ => 0.0,
            };
            let pairs: Vec<_> = (1..=40)
                .map(|pair| (weight(rows[&(pair, "X")]) + weight(rows[&(pair, "O")])) / 2.0)
                .collect();
            let score = pairs.iter().sum::<f64>() / 40.0;
            let interval = bootstrap(&pairs)?;
            let ok = if opp == "p0063" {
                score >= 0.50 && interval[0] >= 0.45
            } else {
                interval[0] > 0.5
            };
            report["pair_scores"] = json!(pairs);
            report["score"] = json!(score);
            report["paired_bootstrap_95_interval"] = json!(interval);
            if ok {
                report["strength_gate"] = json!("PASS");
            }
        }
        matchups.insert(opp, report);
    }
    let games = matchups
        .values()
        .map(|r| r["games_replayed"].as_u64().unwrap())
        .sum::<u64>();
    let execution = matchups.values().all(|r| {
        r["counts"]["cap"] == 0 && r["latency_gate"] == "PASS" && r["tactical_gate"] == "PASS"
    });
    let strength = execution && matchups.values().all(|r| r["strength_gate"] == "PASS");
    Ok(
        json!({"head":sha,"run_id":run,"attempt":attempt,"candidate_source":BASE,
        "opening_blob":PINS[5].1,"seed":SEED,"openings":40,"historical_keys_excluded":153,"games_expected":160,
        "matchups":matchups,"strength_note":"predeclared descriptive stratified paired bootstrap; finite synthetic suite; not Elo",
        "promotion":"NOT_ACCEPTED_PHYSICAL_UAT_REQUIRED","games_replayed":games,
        "execution_gate":if execution{"PASS"}else{"FAIL"},"strength_gate":if strength{"PASS"}else{"NOT_ESTABLISHED"}}),
    )
}

fn self_test() -> Result<()> {
    let openings = suite()?;
    let first = [112, 113, 97, 98];
    require(
        canonical(&first) == canonical(&[112, 127, 113, 128])
            && canonical(&first) != canonical(&[113, 112, 98, 97]),
        "board symmetry regression",
    )?;
    require(
        validate(&openings, BTreeSet::from([canonical(&openings[0])])).is_err(),
        "historical repetition accepted",
    )?;
    let mut duplicate = openings.clone();
    duplicate[6] = duplicate[0].clone();
    require(
        validate(&duplicate, BTreeSet::new()).is_err(),
        "duplicate opening accepted",
    )?;
    for moves in [&[0, 0][..], &[225], &[0, 15, 1, 16, 2, 17, 3, 18, 4, 19]] {
        require(replay(moves).is_err(), "illegal move accepted")?;
    }
    let temp = tempfile::tempdir()?;
    let folder = temp.path();
    let mut hashes = String::new();
    for name in files() {
        let file = folder.join(name);
        fs::write(&file, b"test")?;
        hashes.push_str(&format!("{}  {name}\n", file_sha(&file)?));
    }
    fs::write(folder.join("manifest.sha256"), hashes)?;
    manifest(folder)?;
    fs::write(folder.join("games.csv"), b"corrupt")?;
    require(manifest(folder).is_err(), "modified artifact accepted")?;
    require(
        bootstrap(&[0.5; 40])? == [0.5, 0.5] && bootstrap(&[1.0; 40])? == [1.0, 1.0],
        "bootstrap constant population",
    )?;
    println!("5 regression checks passed");
    Ok(())
}

fn main() -> Result<()> {
    if env::args_os().skip(1).eq(["--self-test"]) {
        return self_test();
    }
    if env::args_os().skip(1).eq(["--check-suite"]) {
        println!(
            "validated {} deterministic openings; 153 historical D4 keys excluded",
            suite()?.len()
        );
        return Ok(());
    }
    let mut flags = Flags::parse()?;
    let root = flags.path("--root")?;
    let sha = flags.string("--sha")?;
    let run = flags.string("--run")?;
    let attempt = flags.string("--attempt")?;
    let output: PathBuf = flags.path("--output")?;
    flags.finish()?;
    let bytes = json_bytes(&verify(&root, &sha, &run, &attempt)?)?;
    if let Some(parent) = output.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    fs::write(output, &bytes)?;
    io::stdout().write_all(&bytes)?;
    Ok(())
}
