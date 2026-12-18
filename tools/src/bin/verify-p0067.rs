use caro_tools::{
    Flags, Result, json_bytes,
    loss_replay::{self, CORPUS, Oracle, Row},
    replay_report::csv_with_meta,
    require,
};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Write},
    path::Path,
};

const BASE: &str = "ac6feb398c1d3580d5f0801d4ef320e15ba10caf";
const FIELDS: &str = "case,opponent,pair,side,ply,played,order,old_move,new_move,old_us,new_us,old_kind,new_kind,old_depth,new_depth,old_proof,new_proof,old_nodes,new_nodes,old_qnodes,new_qnodes,old_tactical,new_tactical,old_danger,new_danger,escape_count,old_fixed,new_fixed,x_code,x_old_ns,x_new_ns,o_code,o_old_ns,o_new_ns";
type Fixed = [i64; 5];

fn fixed(text: &str) -> Result<Vec<Fixed>> {
    if text.is_empty() {
        return Ok(Vec::new());
    }
    let values = text
        .split(';')
        .map(|item| {
            let fields = item
                .split(':')
                .map(str::parse::<i64>)
                .collect::<std::result::Result<Vec<_>, _>>()?;
            let row: Fixed = fields.try_into().map_err(|_| "fixed tuple")?;
            require(
                (0..225).contains(&row[1]) && (0..=row[2]).contains(&row[3]) && row[4] > 0,
                "fixed tuple",
            )?;
            Ok(row)
        })
        .collect::<Result<Vec<_>>>()?;
    require(values.len() == 3, "fixed tuple")?;
    Ok(values)
}

fn timing(mut values: Vec<u64>) -> Result<Value> {
    require(!values.is_empty(), "empty timing")?;
    values.sort_unstable();
    let n = values.len();
    Ok(
        json!({"samples":n,"p50_ms":(values[(n-1)/2]+values[n/2]) as f64/2000.0,
        "p95_ms":values[(95*n).div_ceil(100)-1] as f64/1000.0,"max_ms":values[n-1] as f64/1000.0,
        "over_2000_ms":values.iter().filter(|&&v|v>2_000_000).count()}),
    )
}

fn verify(root: &Path, head: &str, run: &str, attempt: &str) -> Result<Value> {
    let cases = loss_replay::corpus()?;
    let mut oracle = Oracle::default();
    let mut shards = Vec::new();
    let mut ratios = Vec::new();
    let mut indices = Vec::new();
    let mut old_us = Vec::new();
    let mut new_us = Vec::new();
    let mut old_bad = Vec::new();
    let mut new_bad = Vec::new();
    let mut nodes = [0u64; 2];
    let mut qnodes = [0u64; 2];
    let mut same = 0;
    let mut micro = [[0u64; 3]; 3];
    let directory = |shard| format!("p0067-ab-{shard}-a{attempt}");
    require(
        loss_replay::directory_names(root)? == (0..8).map(directory).collect(),
        "shard inventory",
    )?;
    for shard in 0..8 {
        let folder = root.join(directory(shard));
        loss_replay::verify_manifest(
            &folder,
            &["ab.csv", "head.txt", "run.txt", "cpu.txt", "toolchain.txt"],
        )?;
        require(
            fs::read_to_string(folder.join("head.txt"))?.trim() == head
                && fs::read_to_string(folder.join("run.txt"))?.trim() == format!("{run}:{attempt}"),
            "run/manifest",
        )?;
        for field in ["cpu.txt", "toolchain.txt"] {
            require(
                !fs::read_to_string(folder.join(field))?.trim().is_empty(),
                "host metadata",
            )?;
        }
        let (meta, mut csv) = csv_with_meta(&folder.join("ab.csv"))?;
        let shard_number = shard.to_string();
        require(
            meta.iter()
                .map(|(k, v)| (k.as_str(), v.as_str()))
                .eq(BTreeMap::from([
                    ("head", head),
                    ("corpus", CORPUS),
                    ("baseline", BASE),
                    ("shard", &shard_number),
                    ("budget_ms", "1700"),
                    ("mode", "single"),
                    ("fixed_depth", "4"),
                    ("fixed_repeats", "3"),
                    ("micro_repeats", "2048"),
                ])),
            "meta",
        )?;
        require(csv.headers()?.iter().eq(FIELDS.split(',')), "schema")?;
        let rows = csv.deserialize::<Row>().collect::<csv::Result<Vec<_>>>()?;
        let all = (shard..cases.len()).step_by(8);
        require(all.len() == rows.len(), "shard count")?;
        let count = all.len();
        let (mut fa, mut fb, mut eligible) = (0u64, 0u64, 0);
        for (index, r) in all.zip(rows) {
            let historical = &cases[index];
            let board = &historical.board;
            let player = historical.player;
            let number = |key: &str| -> Result<u64> { Ok(r[key].parse()?) };
            require(
                r["case"].parse::<usize>()? == index
                    && (
                        r["opponent"].as_str(),
                        r["pair"].parse()?,
                        r["side"].as_str(),
                        r["ply"].parse()?,
                        r["played"].parse()?,
                    ) == (
                        historical.opponent,
                        historical.pair,
                        historical.color.as_str(),
                        historical.ply,
                        historical.played,
                    ),
                "case provenance",
            )?;
            require(
                r["order"]
                    == if (index / 8).is_multiple_of(2) {
                        "AB"
                    } else {
                        "BA"
                    },
                "paired order",
            )?;
            let old: usize = r["old_move"].parse()?;
            let new: usize = r["new_move"].parse()?;
            oracle.mandatory(board, player, old)?;
            oracle.mandatory(board, player, new)?;
            let xd = oracle.danger(board, player, old)?;
            let yd = oracle.danger(board, player, new)?;
            require(
                (number("old_danger")?, number("new_danger")?) == (u64::from(xd), u64::from(yd)),
                "bounded danger",
            )?;
            if xd || yd {
                let escapes = oracle.escapes(board, player)?;
                require(
                    number("escape_count")? == escapes as u64,
                    "bounded escape count",
                )?;
                if xd && escapes > 0 {
                    old_bad.push(index);
                }
                if yd && escapes > 0 {
                    new_bad.push(index);
                }
            } else {
                require(r["escape_count"] == "-", "escape NA")?;
            }
            for (arm, (prefix, q)) in [("old", old), ("new", new)].into_iter().enumerate() {
                let n = number(&format!("{prefix}_nodes"))?;
                let qn = number(&format!("{prefix}_qnodes"))?;
                let depth = number(&format!("{prefix}_depth"))?;
                number(&format!("{prefix}_tactical"))?;
                require(qn <= n && depth <= 12, "node/depth accounting")?;
                let kind = &r[&format!("{prefix}_kind")];
                let proof = &r[&format!("{prefix}_proof")];
                require(
                    matches!(kind.as_str(), "Win/block" | "VCF" | "VCT" | "PVS"),
                    "kind",
                )?;
                if proof != "-" {
                    let proof: u64 = proof.parse()?;
                    require(
                        (1..=24).contains(&proof) && proof % 2 == 1 && depth == 0,
                        "proof bound",
                    )?;
                    if proof == 1 {
                        require(
                            oracle.holes(board, player).contains(&q),
                            "false immediate proof",
                        )?;
                    }
                }
                nodes[arm] += n;
                qnodes[arm] += qn;
            }
            old_us.push(number("old_us")?);
            new_us.push(number("new_us")?);
            same += usize::from(old == new);
            let old = fixed(&r["old_fixed"])?;
            let new = fixed(&r["new_fixed"])?;
            if oracle.holes(board, player).is_empty() && oracle.holes(board, 3 - player).is_empty()
            {
                require(
                    old.len() == 3
                        && new.len() == 3
                        && old.iter().zip(&new).all(|(a, b)| a[..4] == b[..4])
                        && old.iter().all(|row| row[..4] == old[0][..4]),
                    "fixed-work equivalence",
                )?;
                oracle.mandatory(board, player, old[0][1] as usize)?;
                let oa = old.iter().map(|v| v[4] as u64).sum::<u64>();
                let nb = new.iter().map(|v| v[4] as u64).sum::<u64>();
                fa += oa;
                fb += nb;
                ratios.push(oa as f64 / nb as f64);
                eligible += 1;
            } else {
                require(old.is_empty() && new.is_empty(), "fixed work eligibility")?;
            }
            for (prefix, side) in [("x", 1), ("o", 2)] {
                let (group, code) = match oracle.holes(board, side) {
                    [] => (0, 225),
                    [q] => (1, *q),
                    _ => (2, 226),
                };
                require(
                    number(&format!("{prefix}_code"))? == code as u64,
                    "micro classifier",
                )?;
                let oa = number(&format!("{prefix}_old_ns"))?;
                let nb = number(&format!("{prefix}_new_ns"))?;
                require(oa.min(nb) > 0, "micro timing")?;
                micro[group][0] += 1;
                micro[group][1] += oa;
                micro[group][2] += nb;
            }
            indices.push(index);
        }
        require(eligible > 0 && fb > 0, "fixed-work samples per shard")?;
        shards.push(json!({"shard":shard,"cases":count,"fixed_cases":eligible,"old_ns":fa,"new_ns":fb,"speedup":fa as f64/fb as f64}));
    }
    indices.sort_unstable();
    require(indices.iter().copied().eq(0..1353), "full case coverage")?;
    let old_total = shards
        .iter()
        .map(|s| s["old_ns"].as_u64().unwrap())
        .sum::<u64>();
    let new_total = shards
        .iter()
        .map(|s| s["new_ns"].as_u64().unwrap())
        .sum::<u64>();
    let aggregate = old_total as f64 / new_total as f64;
    ratios.sort_by(f64::total_cmp);
    let mid = caro_tools::replay_report::median(&ratios);
    let performance = aggregate >= 1.03
        && mid >= 1.0
        && shards
            .iter()
            .filter(|s| s["speedup"].as_f64().unwrap() > 1.0)
            .count()
            >= 6
        && shards
            .iter()
            .all(|s| s["new_ns"].as_f64().unwrap() <= s["old_ns"].as_f64().unwrap() * 1.05);
    let old_timing = timing(old_us)?;
    let new_timing = timing(new_us)?;
    let execution =
        old_timing["over_2000_ms"] == 0 && new_timing["over_2000_ms"] == 0 && new_bad.is_empty();
    let micro:BTreeMap<_,_>=["none","one","multiple"].into_iter().zip(micro).map(|(name,[positions,old,new])|
        (name,json!({"queries":positions*2048,"positions":positions,"old_ns":old,"new_ns":new,"speedup":(new>0).then(||old as f64/new as f64)}))).collect();
    Ok(
        json!({"head":head,"corpus":CORPUS,"baseline":BASE,"cases":indices.len(),"full_turn_calls":2*indices.len(),
        "fixed_cases":ratios.len(),"fixed_comparisons":ratios.len()*3,"aggregate_speedup":aggregate,
        "median_case_speedup":mid,"shards":shards,"micro":micro,"old_timing":old_timing,"new_timing":new_timing,
        "old_nodes":nodes[0],"new_nodes":nodes[1],"old_qnodes":qnodes[0],"new_qnodes":qnodes[1],
        "old_avoidable_bounded_cases":old_bad,"new_avoidable_bounded_cases":new_bad,"same_move":same,
        "execution_gate":if execution{"PASS"}else{"FAIL"},"performance_gate":if performance{"PASS"}else{"NOT_ESTABLISHED"},
        "strength":"NOT_RETESTED","promotion":"NOT_ACCEPTED"}),
    )
}

fn main() -> Result<()> {
    let mut args = Flags::parse()?;
    let root = args.path("--root")?;
    let sha = args.string("--sha")?;
    let run = args.string("--run")?;
    let attempt = args.string("--attempt")?;
    let output = args.path("--output")?;
    args.finish()?;
    let bytes = json_bytes(&verify(&root, &sha, &run, &attempt)?)?;
    if let Some(parent) = output.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    fs::write(output, &bytes)?;
    io::stdout().write_all(&bytes)?;
    Ok(())
}
