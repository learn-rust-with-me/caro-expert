use caro_tools::{
    Result, file_sha,
    loss_replay::{self, Oracle, Row},
    replay_board::play,
    replay_report::{csv_with_meta, sequence},
    require,
};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

fn main() -> Result<()> {
    let cases = loss_replay::corpus()?;
    let directory = Path::new("docs/evidence/p0066-f4d55aa");
    let review: Value = serde_json::from_slice(&fs::read(directory.join("independent.json"))?)?;
    let artifacts = review["artifacts"].as_array().ok_or("missing artifacts")?;
    let mut distribution = BTreeMap::new();
    let mut seen = BTreeSet::new();
    let mut oracle = Oracle::default();
    for shard in 0..8 {
        let name = format!("p0066-replay-{shard}-a1");
        let artifact = artifacts
            .iter()
            .find(|a| a["name"] == name)
            .ok_or("missing replay artifact")?;
        let digest = artifact["files"]
            .as_array()
            .ok_or("missing replay files")?
            .iter()
            .filter_map(Value::as_str)
            .find(|line| line.ends_with("replay.csv"))
            .and_then(|line| line.split_whitespace().next())
            .ok_or("missing replay digest")?;
        let path = directory.join(format!("replay-{shard}.csv"));
        require(file_sha(&path)? == digest, "trace digest")?;
        let (_, mut csv) = csv_with_meta(&path)?;
        for row in csv.deserialize::<Row>() {
            let row = row?;
            let i: usize = row["case"].parse()?;
            let t = row["trial"].parse()?;
            require(i % 8 == shard && seen.insert((i, t)), "trial identity")?;
            let case = cases.get(i).ok_or("invalid case")?;
            let root: Vec<usize> = sequence(&row["root_before"])?;
            let defense = loss_replay::defense(&row["defense"])?;
            require(defense.iter().map(|(q, _)| *q).eq(root), "root coverage")?;
            for (q, probe) in defense {
                if let Some((position, bound)) = probe.proof {
                    *distribution.entry(bound).or_insert(0usize) += 1;
                    if bound > 5 {
                        continue;
                    }
                    let mut child = case.board;
                    require(
                        !play(&mut child, q, case.player)?.is_some_and(|r| r != "draw"),
                        "terminal root",
                    )?;
                    require(
                        oracle.proves(&child, 3 - case.player, position, bound)?,
                        format!("case {i}/{t} defense at {q}"),
                    )?;
                }
            }
        }
    }
    require(
        seen.into_iter()
            .eq((0..1353).flat_map(|i| [(i, 0), (i, 1)])),
        "coverage",
    )?;
    require(
        distribution == BTreeMap::from([(1, 290), (3, 11296), (5, 1334), (7, 740), (9, 788)]),
        "distribution",
    )?;
    println!("12920 short certificates verified, 1528 longer certificates unverified");
    Ok(())
}
