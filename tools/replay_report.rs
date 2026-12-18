use crate::{Flags, Result, json_bytes, require};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
};

const CORPUS: &str = "614414570e8ee84cc8c82828e1356e751ed75926";
const CORPUS_SOURCE: &str = "ee023f6ba0c4308a3afe222cff4df87a95a4a4a5";
const BOARD: &str = "0ae2d67fd24059df387801155d4df5136fa69e2d";
const LOCK: &str = "f63d2ccd5e15fe72a0353f2d6d9ad4a217efd3e8";

type Row = BTreeMap<String, String>;
type Counts = BTreeMap<String, usize>;

struct Case {
    pair: usize,
    side: String,
    ply: usize,
    played: usize,
    occupied: BTreeSet<usize>,
}

#[derive(Clone, Copy)]
struct Probe<'a> {
    us: u64,
    nodes: u64,
    stop: &'a str,
    position: Option<usize>,
    plies: Option<usize>,
}

struct Fixed {
    shard: usize,
    old: u64,
    new: u64,
}

#[derive(Default)]
struct Report {
    rows: BTreeMap<usize, Row>,
    stages: BTreeMap<String, Vec<i64>>,
    stops: Counts,
    defense: Counts,
    kinds: Counts,
    depths: Counts,
    fixed: Vec<Fixed>,
    details: Vec<Value>,
}

pub fn csv_with_meta(path: &Path) -> Result<(Row, csv::Reader<BufReader<File>>)> {
    let mut file = BufReader::new(File::open(path)?);
    let mut header = String::new();
    file.read_line(&mut header)?;
    let mut fields = header.trim().split(',');
    require(fields.next() == Some("meta"), "missing metadata")?;
    let metadata = fields
        .map(|field| {
            let (key, value) = field.split_once('=').ok_or("invalid metadata field")?;
            Ok((key.to_owned(), value.to_owned()))
        })
        .collect::<Result<_>>()?;
    Ok((metadata, csv::Reader::from_reader(file)))
}

pub fn sequence<T: std::str::FromStr>(text: &str) -> Result<Vec<T>>
where
    T::Err: std::error::Error + 'static,
{
    text.split(';')
        .filter(|_| !text.is_empty())
        .map(|part| Ok(part.parse()?))
        .collect()
}

pub fn median(values: &[f64]) -> f64 {
    (values[(values.len() - 1) / 2] + values[values.len() / 2]) / 2.0
}

fn legal(position: usize, occupied: &BTreeSet<usize>) -> bool {
    position < 225 && !occupied.contains(&position)
}

fn proof_len(plies: usize) -> bool {
    (1..=24).contains(&plies) && plies % 2 == 1
}

fn probe(text: &str) -> Result<Option<Probe<'_>>> {
    if text == "-" {
        return Ok(None);
    }
    let fields: [_; 5] = text
        .split(':')
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| "invalid probe format")?;
    let [us, nodes, stop, pos, plies] = fields;
    let optional = |text: &str| -> Result<Option<usize>> {
        if text == "-" {
            Ok(None)
        } else {
            Ok(Some(text.parse()?))
        }
    };
    let p = Probe {
        us: us.parse()?,
        nodes: nodes.parse()?,
        stop,
        position: optional(pos)?,
        plies: optional(plies)?,
    };
    require(
        matches!(
            stop,
            "proof" | "unknown" | "deadline" | "node_cap" | "cancel"
        ),
        "bad stop",
    )?;
    require(
        (stop == "proof") == p.position.is_some() && p.position.is_some() == p.plies.is_some(),
        "proof fields",
    )?;
    if let Some(plies) = p.plies {
        require(
            p.position.unwrap() < 225 && proof_len(plies),
            "proof limits",
        )?;
    }
    Ok(Some(p))
}

fn corpus() -> Result<Vec<Case>> {
    let mut cases = Vec::new();
    for shard in 0..4 {
        let path = PathBuf::from(format!("docs/evidence/p0062-ee023f6/games-{shard}.csv"));
        let (_, mut csv) = csv_with_meta(&path)?;
        for row in csv.deserialize::<Row>() {
            let row = row?;
            if row["result"] != "loss" {
                continue;
            }
            let moves: Vec<usize> = sequence(&row["moves"])?;
            for index in row["opening_len"].parse::<usize>()?..moves.len() {
                let side = if index.is_multiple_of(2) { "X" } else { "O" };
                if row["candidate_side"] == side {
                    cases.push(Case {
                        pair: row["pair"].parse()?,
                        side: side.to_owned(),
                        ply: index + 1,
                        played: moves[index],
                        occupied: moves[..index].iter().copied().collect(),
                    });
                }
            }
        }
    }
    require(cases.len() == 244, "frozen corpus size")?;
    Ok(cases)
}

fn timing(values: &[i64]) -> Value {
    if values.is_empty() {
        return Value::Null;
    }
    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    let n = sorted.len();
    let ms = |us| us as f64 / 1000.0;
    json!({"count":n, "p50_ms":(sorted[(n - 1) / 2] as f64 + sorted[n / 2] as f64) / 2.0 / 1000.0,
        "p95_ms":ms(sorted[(95 * n).div_ceil(100) - 1]), "p99_ms":ms(sorted[(99 * n).div_ceil(100) - 1]),
        "max_ms":ms(sorted[n - 1]), "total_ms":ms(sorted.iter().sum::<i64>())})
}

impl Report {
    fn stage(&mut self, name: String, elapsed: i64) {
        self.stages.entry(name).or_default().push(elapsed);
    }

    fn check(&mut self, row: Row, shard: usize, cases: &[Case]) -> Result<()> {
        let value = |key: &str| -> Result<i64> { Ok(row[key].parse()?) };
        let index: usize = row["case"].parse()?;
        require(
            index < cases.len() && index % 4 == shard && !self.rows.contains_key(&index),
            "case identity",
        )?;
        let case = &cases[index];
        require(
            (
                row["pair"].parse()?,
                row["side"].as_str(),
                row["ply"].parse()?,
                row["played"].parse()?,
            ) == (case.pair, case.side.as_str(), case.ply, case.played),
            "historical identity",
        )?;
        require(
            row["order"]
                == if (index / 4).is_multiple_of(2) {
                    "AB"
                } else {
                    "BA"
                },
            "AB order",
        )?;
        let new_move = row["new_move"].parse()?;
        require(
            legal(row["old_move"].parse()?, &case.occupied) && legal(new_move, &case.occupied),
            "illegal replay move",
        )?;
        for key in ["old", "new"] {
            require(
                (0..=12).contains(&value(&format!("{key}_depth"))?),
                "depth limit",
            )?;
            require(
                (0..=value(&format!("{key}_nodes"))?).contains(&value(&format!("{key}_qnodes"))?),
                "node counts",
            )?;
            require(
                value(&format!("{key}_us"))? >= 0 && value(&format!("{key}_tactical"))? >= 0,
                "negative stats",
            )?;
            let proof = &row[&format!("{key}_proof")];
            if proof != "-" {
                require(proof_len(proof.parse()?), "proof limit")?;
            }
        }
        let before: Vec<usize> = sequence(&row["root_before"])?;
        let after: Vec<usize> = sequence(&row["root_after"])?;
        for positions in [&before, &after] {
            require(
                positions.iter().collect::<BTreeSet<_>>().len() == positions.len(),
                "duplicate root",
            )?;
            require(
                positions.iter().all(|&q| legal(q, &case.occupied)),
                "illegal root",
            )?;
        }
        let vcf = probe(&row["vcf"])?;
        let vct = probe(&row["vct"])?;
        let defense: Vec<(usize, Probe)> = row["defense"]
            .split(';')
            .filter(|_| !row["defense"].is_empty())
            .map(|item| {
                let (position, data) = item.split_once('@').ok_or("missing defense probe")?;
                Ok((
                    position.parse()?,
                    probe(data)?.ok_or("missing defense probe")?,
                ))
            })
            .collect::<Result<_>>()?;
        let checked: Vec<_> = defense.iter().map(|&(q, _)| q).collect();
        require(before.starts_with(&checked), "defense order")?;
        let proofs: BTreeSet<_> = defense
            .iter()
            .filter(|(_, p)| p.stop == "proof")
            .map(|&(q, _)| q)
            .collect();
        let all: Vec<_> = vcf
            .into_iter()
            .chain(vct)
            .chain(defense.iter().map(|&(_, p)| p))
            .collect();
        require(
            all.iter().map(|p| p.nodes).sum::<u64>() == u64::try_from(value("new_tactical")?)?,
            "tactical node accounting",
        )?;
        let kind = &row["new_kind"];
        match kind.as_str() {
            "PVS" => {
                let retained = proofs.len() == before.len();
                let expected: Vec<_> = before
                    .iter()
                    .copied()
                    .filter(|q| retained || !proofs.contains(q))
                    .collect();
                require(
                    after == expected && after.contains(&new_move),
                    "root pruning",
                )?;
                require(
                    (value("new_depth")?..=12).contains(&value("attempted_depth")?),
                    "attempted depth",
                )?;
                let removed = before.len() - after.len();
                for (key, count) in [
                    ("root_candidates", before.len()),
                    ("probed", defense.len()),
                    ("unprobed", before.len() - defense.len()),
                    ("proved_losing", proofs.len()),
                    ("removed", removed),
                    (
                        "all_proven_retained",
                        usize::from(retained && !before.is_empty()),
                    ),
                ] {
                    *self.defense.entry(key.into()).or_default() += count;
                }
                for (_, p) in &defense {
                    *self.stops.entry(format!("defense_{}", p.stop)).or_default() += 1;
                }
                for stage in ["setup_us", "defense_us", "pvs_us"] {
                    self.stage(format!("PVS_{stage}"), value(stage)?);
                }
                self.details.push(json!({"case":index,"pair":case.pair,"side":case.side,"ply":case.ply,
                    "defense_us":value("defense_us")?, "root_count":before.len(),"probed":defense.len(),"removed":removed}));
            }
            "Win/block" => {
                require(
                    after.is_empty() && defense.is_empty(),
                    "unexpected defense/root stage",
                )?;
                require(
                    before.is_empty() && vcf.is_none() && vct.is_none(),
                    "unexpected shortcut stage",
                )?;
            }
            "VCF" | "VCT" => {
                require(
                    after.is_empty() && defense.is_empty(),
                    "unexpected defense/root stage",
                )?;
                let p = (if kind == "VCF" { vcf } else { vct }).ok_or("missing proof result")?;
                require(
                    p.position == Some(new_move)
                        && p.plies
                            .is_some_and(|plies| plies.to_string() == row["new_proof"]),
                    "proof result",
                )?;
            }
            _ => return Err("unknown kind".into()),
        }
        for (label, p) in [("vcf", vcf), ("vct", vct)] {
            if let Some(p) = p {
                *self.stops.entry(format!("{label}_{}", p.stop)).or_default() += 1;
                let us = i64::try_from(p.us)?;
                self.stage(label.to_owned(), us);
                if kind == "PVS" {
                    self.stage(format!("PVS_{label}"), us);
                }
            }
        }
        let short = all
            .iter()
            .filter(|p| p.plies.is_some_and(|n| n <= 5))
            .count()
            + usize::from(kind == "Win/block" && row["new_proof"] == "1");
        let long = all
            .iter()
            .filter(|p| p.plies.is_some_and(|n| n > 5))
            .count();
        require(
            short == row["short_proofs_verified"].parse::<usize>()?
                && long == row["long_proofs_unverified"].parse::<usize>()?,
            "proof count",
        )?;
        *self.kinds.entry(kind.to_owned()).or_default() += 1;
        *self.depths.entry(row["new_depth"].clone()).or_default() += 1;
        let fixed = [
            "fixed_new_ns",
            "fixed_score",
            "fixed_move",
            "fixed_nodes",
            "fixed_qnodes",
        ];
        if row["fixed_old_ns"] == "-" {
            require(fixed.iter().all(|&k| row[k] == "-"), "partial fixed skip")?;
        } else {
            require(fixed.iter().all(|&k| row[k] != "-"), "partial fixed result")?;
            let old = row["fixed_old_ns"].parse()?;
            let new = row["fixed_new_ns"].parse()?;
            require(old > 0 && new > 0, "fixed timing")?;
            require(
                (0..=value("fixed_nodes")?).contains(&value("fixed_qnodes")?),
                "fixed nodes",
            )?;
            self.fixed.push(Fixed { shard, old, new });
        }
        self.rows.insert(index, row);
        Ok(())
    }

    fn finish(mut self, sha: &str, frozen: &str, qsearch: bool) -> Result<Value> {
        require(self.rows.keys().copied().eq(0..244), "incomplete corpus")?;
        require(
            if qsearch {
                self.fixed.len() == 174
            } else {
                !self.fixed.is_empty()
            },
            "fixed-work position coverage",
        )?;
        let timings = |key| {
            self.rows
                .values()
                .map(|r| Ok(r[key].parse::<i64>()?))
                .collect::<Result<Vec<_>>>()
        };
        let sum = |key| Ok::<i64, Box<dyn std::error::Error>>(timings(key)?.iter().sum());
        let old = timings("old_us")?;
        let new = timings("new_us")?;
        let stages: BTreeMap<_, _> = self
            .stages
            .iter()
            .map(|(key, values)| (key, timing(values)))
            .collect();
        self.details
            .sort_by_key(|value| std::cmp::Reverse(value["defense_us"].as_i64()));
        self.details.truncate(10);
        let old_ns: u64 = self.fixed.iter().map(|sample| sample.old).sum();
        let new_ns: u64 = self.fixed.iter().map(|sample| sample.new).sum();
        let aggregate = old_ns as f64 / new_ns as f64;
        let count = self.fixed.len();
        let mut out = json!({
            "head":sha,"frozen":frozen,"corpus":CORPUS,"cases":self.rows.len(),"historical_losses":20,
            "old_turn":timing(&old),"new_turn":timing(&new),
            "old_over_2000_ms":old.iter().filter(|&&t|t>2_000_000).count(),
            "new_over_2000_ms":new.iter().filter(|&&t|t>2_000_000).count(),
            "old_new_move_matches":self.rows.values().filter(|r|r["old_move"]==r["new_move"]).count(),
            "historical_new_move_matches":self.rows.values().filter(|r|r["played"]==r["new_move"]).count(),
            "new_kinds":self.kinds,"new_depth_counts":self.depths,
            "q_horizon_checks":sum("q_horizon_checked")?,
            "short_proofs_verified":sum("short_proofs_verified")?,"long_proofs_unverified":sum("long_proofs_unverified")?,
            "old_nodes":sum("old_nodes")?,"new_nodes":sum("new_nodes")?,
            "old_qnodes":sum("old_qnodes")?,"new_qnodes":sum("new_qnodes")?,
            "new_tactical_nodes":sum("new_tactical")?,"aspiration_retries":sum("aspiration_retries")?,
            "defense_counts":self.defense,"probe_stops":self.stops,"stages":stages,"largest_defense_stages":self.details,
        });
        if qsearch {
            let mut ratios: Vec<_> = self
                .fixed
                .iter()
                .map(|r| r.old as f64 / r.new as f64)
                .collect();
            ratios.sort_by(f64::total_cmp);
            let mid = median(&ratios);
            let per_shard: BTreeMap<_, _> = (0..4)
                .map(|shard| {
                    let (old, new) = self
                        .fixed
                        .iter()
                        .filter(|r| r.shard == shard)
                        .fold((0, 0), |(a, b), r| (a + r.old, b + r.new));
                    (shard.to_string(), old as f64 / new as f64)
                })
                .collect();
            let pass = aggregate >= 1.03
                && mid >= 1.0
                && per_shard.values().filter(|&&x| x > 1.0).count() >= 3
                && per_shard.values().all(|&x| x >= 1.0 / 1.05);
            out["fixed_depth"] = json!({"depth":4,"positions":count,"repeats":3,"comparisons":count*3,"exact_matches":count*3,
                "old_ns":old_ns,"new_ns":new_ns,"aggregate_old_over_new":aggregate,"median_case_ratio":mid,"per_shard_ratio":per_shard});
            out["performance_screen"] = json!(if pass { "PASS" } else { "NOT_MET" });
            out["limitations"] = json!(
                "Frozen historical boards; both full-turn engines traced. Independently verified positive proofs only <=5 plies. Fixed-work bypasses turn scheduler; each timing sums three repeats, exact equality asserted on each. Timing screen is descriptive, not significance or strength. No physical UAT or promotion verdict."
            );
        } else {
            out["fixed_depth"] = json!({"depth":3,"comparisons":count,"exact_matches":count,
                "old_ns":old_ns,"new_ns":new_ns,"aggregate_old_over_new":aggregate});
            out["limitations"] = json!(
                "Frozen historical boards; independently verified positive proofs only <=5 plies; longer proofs and UNKNOWN not certified. Fixed-work bypasses turn scheduler. Time-limited A/B can vary by move/depth. No strength, physical UAT or promotion verdict."
            );
        }
        Ok(out)
    }
}

pub fn verify(qsearch: bool) -> Result<()> {
    let mut flags = Flags::parse()?;
    let root = flags.path("--root")?;
    let sha = flags.string("--sha")?;
    let engine_blob = flags.string("--engine-blob")?;
    let output = flags.path("--output")?;
    flags.finish()?;
    let (label, frozen, engine, depth) = if qsearch {
        (
            "p0064",
            "445512883ae1f802afc6706aaaf061b095d5f08f",
            "e8fe59a6cd95a7895a3755736978e58b6d3d0dfe",
            "4",
        )
    } else {
        (
            "p0063",
            CORPUS_SOURCE,
            "3e6a276195f3b17b0a9af903ffbed7831cfa8562",
            "3",
        )
    };
    let cases = corpus()?;
    let mut report = Report::default();
    for shard in 0..4 {
        let folder = root.join(format!("{label}-replay-{shard}"));
        for (key, value) in [
            ("head", sha.as_str()),
            ("engine_blob", engine_blob.as_str()),
            ("frozen_blob", engine),
            ("board_blob", BOARD),
            ("lock_blob", LOCK),
        ] {
            require(
                fs::read_to_string(folder.join(format!("{key}.txt")))?.trim() == value,
                format!("bad {key} shard {shard}"),
            )?;
        }
        for key in ["cpu", "toolchain"] {
            require(
                !fs::read_to_string(folder.join(format!("{key}.txt")))?
                    .trim()
                    .is_empty(),
                format!("missing {key}"),
            )?;
        }
        let (meta, mut csv) = csv_with_meta(&folder.join("replay.csv"))?;
        let shard_number = shard.to_string();
        let mut expected = BTreeMap::from([
            ("head", sha.as_str()),
            ("corpus", CORPUS),
            ("source", frozen),
            ("shard", shard_number.as_str()),
            ("budget_ms", "1700"),
            ("mode", "single"),
            ("fixed_depth", depth),
        ]);
        if qsearch {
            expected.extend([("corpus_source", CORPUS_SOURCE), ("fixed_repeats", "3")]);
        }
        require(
            meta.iter()
                .map(|(k, v)| (k.as_str(), v.as_str()))
                .eq(expected),
            "metadata mismatch",
        )?;
        let rows = csv.deserialize::<Row>().collect::<csv::Result<Vec<_>>>()?;
        require(rows.len() == 61, format!("shard {shard} size"))?;
        for row in rows {
            report.check(row, shard, &cases)?;
        }
    }
    let result = report.finish(&sha, frozen, qsearch)?;
    if let Some(parent) = output.parent().filter(|path| !path.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    let bytes = json_bytes(&result)?;
    fs::write(&output, &bytes)?;
    std::io::stdout().write_all(&bytes)?;
    require(
        result["new_over_2000_ms"] == 0,
        "candidate wall-clock gate failed",
    )
}
