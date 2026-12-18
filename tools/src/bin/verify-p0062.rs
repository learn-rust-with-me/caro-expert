use caro_tools::replay_board::{AREA, canonical, replay, side, wins};
use caro_tools::{
    Flags, Result, json_bytes,
    python_random::PythonRandom,
    replay_report::{csv_with_meta, median, sequence},
    require,
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

const BASELINE: &str = "174c920a1eb9321ef1a03da05cef7256d3232223";
const ENGINE: &str = "3e6a276195f3b17b0a9af903ffbed7831cfa8562";
const BOARD: &str = "0ae2d67fd24059df387801155d4df5136fa69e2d";
const BASELINE_BLOB: &str = "14e9997f2b4b446eb57b77964a3ce697bbcce159";
const LOCK: &str = "f63d2ccd5e15fe72a0353f2d6d9ad4a217efd3e8";
const RESULTS: [&str; 4] = ["win", "loss", "draw", "cap"];

fn suite(path: &Path) -> Result<Vec<Vec<usize>>> {
    let openings = fs::read_to_string(path)?
        .lines()
        .filter(|line| !line.is_empty())
        .map(|line| {
            line.split(',')
                .map(|value| Ok(value.parse()?))
                .collect::<Result<_>>()
        })
        .collect::<Result<Vec<Vec<_>>>>()?;
    require(openings.len() == 20, "opening count")?;
    let mut unique = BTreeSet::new();
    for moves in &openings {
        require(matches!(moves.len(), 4 | 6 | 8), "opening size")?;
        let (cells, result) = replay(moves)?;
        require(result.is_none(), "terminal opening")?;
        require(
            !(0..AREA).any(|q| cells[q] == 0 && (wins(&cells, q, 1) || wins(&cells, q, 2))),
            "opening already has an immediate win",
        )?;
        require(
            unique.insert(canonical(moves)),
            "duplicate under board symmetry",
        )?;
    }
    Ok(openings)
}

fn timing(mut values: Vec<u64>) -> Result<Value> {
    require(!values.is_empty(), "empty timings")?;
    values.sort_unstable();
    let n = values.len();
    let at = |nth: usize| values[nth - 1] as f64 / 1000.0;
    Ok(json!({
        "moves": n, "p50_ms":median(&[values[(n - 1) / 2] as f64, values[n / 2] as f64]) / 1000.0,
        "p95_ms":at((95 * n).div_ceil(100)), "p99_ms":at((99 * n).div_ceil(100)),
        "max_ms":at(n), "over_2000_ms":values.iter().filter(|&&us| us > 2_000_000).count()
    }))
}

fn verify(root: &Path, sha: &str, openings: &[Vec<usize>]) -> Result<Value> {
    let mut rows = BTreeMap::new();
    let (mut candidate, mut baseline) = (Vec::new(), Vec::new());
    let mut depths_count = BTreeMap::new();
    let mut proof_moves = 0;
    for shard in 0..4 {
        let folder = root.join(format!("p0062-games-{shard}"));
        for (name, expected) in [
            ("head.txt", sha),
            ("engine_blob.txt", ENGINE),
            ("board_blob.txt", BOARD),
            ("baseline_blob.txt", BASELINE_BLOB),
            ("lock_blob.txt", LOCK),
        ] {
            require(
                fs::read_to_string(folder.join(name))?.trim() == expected,
                format!("mismatched {}/{name}", folder.display()),
            )?;
        }
        for name in ["cpu.txt", "toolchain.txt"] {
            require(
                !fs::read_to_string(folder.join(name))?.trim().is_empty(),
                format!("missing {name}"),
            )?;
        }
        let (meta, mut csv) = csv_with_meta(&folder.join("games.csv"))?;
        let start = (shard * 5 + 1).to_string();
        let expected = BTreeMap::from([
            ("baseline", BASELINE),
            ("candidate", sha),
            ("seed", "42"),
            ("start_pair", &start),
            ("pairs", "5"),
            ("budget_ms", "1700"),
            ("max_plies", "225"),
            ("mode", "single"),
        ]);
        require(
            meta.iter()
                .map(|(k, v)| (k.as_str(), v.as_str()))
                .eq(expected),
            "unexpected metadata",
        )?;
        let data = csv
            .deserialize::<BTreeMap<String, String>>()
            .collect::<csv::Result<Vec<_>>>()?;
        require(data.len() == 10, format!("incomplete shard {shard}"))?;
        for (i, row) in data.into_iter().enumerate() {
            let pair: usize = row["pair"].parse()?;
            let expected_pair = shard * 5 + 1 + i / 2;
            let color = side(i + usize::from(expected_pair.is_multiple_of(2)));
            require(
                (pair, row["candidate_side"].as_str()) == (expected_pair, color),
                "pair order/color mismatch",
            )?;
            let moves = sequence(&row["moves"])?;
            let times: Vec<u64> = sequence(&row["move_wall_us"])?;
            let opening = &openings[pair - 1];
            require(
                row["opening_len"].parse::<usize>()? == opening.len() && moves.starts_with(opening),
                "opening mismatch",
            )?;
            require(
                row["plies"].parse::<usize>()? == moves.len()
                    && times.len() == moves.len() - opening.len(),
                "trace length",
            )?;
            require(moves.len() <= AREA && !times.is_empty(), "invalid trace")?;
            require(
                row["game_wall_us"].parse::<u64>()? >= times.iter().sum::<u64>(),
                "invalid total time",
            )?;
            row["candidate_nodes"].parse::<u64>()?;
            row["baseline_nodes"].parse::<u64>()?;
            let (_, terminal) = replay(&moves)?;
            let actual = match terminal {
                None => "cap",
                Some("draw") => "draw",
                Some(winner) if winner == color => "win",
                _ => "loss",
            };
            require(
                row["result"] == actual,
                format!("incorrect result {pair} {color}"),
            )?;
            let (mut c_turns, mut b_turns) = (Vec::new(), Vec::new());
            for (index, us) in times.into_iter().enumerate() {
                if side(index + opening.len()) == color {
                    c_turns.push(us);
                } else {
                    b_turns.push(us);
                }
            }
            let depths: Vec<usize> = sequence(&row["candidate_depths"])?;
            let proofs: Vec<usize> = sequence(&row["candidate_proofs"])?;
            let other: Vec<usize> = sequence(&row["baseline_depths"])?;
            require(
                depths.len() == proofs.len()
                    && depths.len() == c_turns.len()
                    && other.len() == b_turns.len(),
                "depth trace mismatch",
            )?;
            require(
                depths.iter().chain(&other).all(|&depth| depth <= 12),
                "depth limit",
            )?;
            require(
                depths
                    .iter()
                    .zip(&proofs)
                    .all(|(&depth, &ply)| ply <= 24 && (ply == 0 || depth == 0)),
                "proof/depth limit",
            )?;
            for depth in depths {
                *depths_count.entry(depth.to_string()).or_insert(0usize) += 1;
            }
            proof_moves += proofs.iter().filter(|&&p| p > 0).count();
            let game = json!({"result":actual, "plies":moves.len(),
                "max_candidate_ms":c_turns.iter().copied().max().unwrap_or(0) as f64 / 1000.0,
                "max_baseline_ms":b_turns.iter().copied().max().unwrap_or(0) as f64 / 1000.0});
            require(rows.insert((pair, color), game).is_none(), "duplicate game")?;
            candidate.extend(c_turns);
            baseline.extend(b_turns);
        }
    }
    require(rows.len() == 40, "missing games")?;
    let counts = |color: Option<&str>| {
        RESULTS
            .into_iter()
            .map(|key| {
                (
                    key,
                    rows.iter()
                        .filter(|((_, side), row)| {
                            color.is_none_or(|color| color == *side) && row["result"] == key
                        })
                        .count(),
                )
            })
            .collect::<BTreeMap<_, _>>()
    };
    let total = counts(None);
    let losses: Vec<_> = rows
        .iter()
        .filter(|(_, row)| row["result"] == "loss")
        .map(|(&(pair, side), row)| {
            let mut row = row.clone();
            row["pair"] = json!(pair);
            row["side"] = json!(side);
            row
        })
        .collect();
    let mut report = json!({
        "candidate_sha":sha, "engine_source_blob":ENGINE, "baseline_sha":BASELINE,
        "seed":42, "pairs":20, "games":40, "distinct_openings_modulo_d4":20, "replay_verified":rows.len(),
        "counts":total, "candidate_timing":timing(candidate)?, "baseline_timing":timing(baseline)?,
        "candidate_depth_counts":depths_count,"candidate_positive_proof_moves":proof_moves,
        "by_color":{"X":counts(Some("X")), "O":counts(Some("O"))},
        "losses":losses, "promotion":"NOT_ACCEPTED_PHYSICAL_UAT_REQUIRED"
    });
    if total["cap"] == 0 {
        let score = |result: &Value| match result.as_str() {
            Some("win") => 1.0,
            Some("draw") => 0.5,
            _ => 0.0,
        };
        let pairs: Vec<_> = (1..=20)
            .map(|pair| {
                (score(&rows[&(pair, "X")]["result"]) + score(&rows[&(pair, "O")]["result"])) / 2.0
            })
            .collect();
        let mut rng = PythonRandom::new(42);
        let mut boot: Vec<_> = (0..10_000)
            .map(|_| pairs.iter().map(|_| rng.choice(&pairs)).sum::<f64>() / pairs.len() as f64)
            .collect();
        boot.sort_by(f64::total_cmp);
        report["pair_scores"] = json!(pairs);
        report["candidate_score"] = json!(pairs.iter().sum::<f64>() / pairs.len() as f64);
        report["paired_bootstrap_95_interval"] = json!([boot[249], boot[9749]]);
        report["strength_note"] = json!(
            "descriptive paired bootstrap; finite opening suite, shared CI runner variation; not Elo"
        );
    } else {
        report["candidate_score"] = Value::Null;
        report["strength_note"] = json!("censored games; no score");
    }
    report["tournament_status"] = json!(if total["cap"] == 0 {
        "COMPLETE"
    } else {
        "CENSORED"
    });
    report["candidate_wall_target"] = json!(if report["candidate_timing"]["over_2000_ms"] == 0 {
        "PASS"
    } else {
        "FAIL"
    });
    Ok(report)
}

fn main() -> Result<()> {
    let mut flags = Flags::parse()?;
    let root = flags.path("--root")?;
    let sha = flags.string("--sha")?;
    let output = flags.path("--output")?;
    let openings = flags
        .optional_path("--openings")
        .unwrap_or_else(|| PathBuf::from("examples/support/p0062_openings.csv"));
    flags.finish()?;
    let report = verify(&root, &sha, &suite(&openings)?)?;
    if let Some(parent) = output.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    let bytes = json_bytes(&report)?;
    fs::write(output, &bytes)?;
    io::stdout().write_all(&bytes)?;
    require(
        report["tournament_status"] == "COMPLETE",
        "tournament incomplete",
    )?;
    require(
        report["candidate_wall_target"] == "PASS",
        "candidate move exceeded 2 seconds",
    )
}
