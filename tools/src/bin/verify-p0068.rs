use caro_tools::{
    Result, json_bytes,
    loss_replay::{self, CORPUS, Case, Oracle, Row},
    perf_report::{self, Attribution, Overhead},
    profile::{self, ARCHIVE, ARCHIVE_BLOBS, BASE, BUILD, FIELDS, MODES, PINS, SYMBOL},
    replay_report::{csv_with_meta, median},
    require,
};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    env, fs,
    io::{self, Write},
    path::Path,
};

type Fixed = BTreeMap<usize, [i64; 4]>;

fn archived(root: &Path, shard: usize, cases: &[Case], oracle: &mut Oracle) -> Result<Fixed> {
    let path = root.join("archive.csv");
    require(
        profile::blob(&path)? == ARCHIVE_BLOBS[shard],
        "wrong P006.7 archive",
    )?;
    let (meta, mut input) = csv_with_meta(&path)?;
    require(
        meta.get("head").map(String::as_str) == Some("bfe556cc54385dece4c6b2fcf27286b420c4c1ca")
            && meta.get("fixed_repeats").map(String::as_str) == Some("3"),
        "archive provenance",
    )?;
    let ids = (shard..cases.len()).step_by(8);
    let data = input
        .deserialize::<Row>()
        .collect::<csv::Result<Vec<_>>>()?;
    require(data.len() == ids.len(), "archive case coverage")?;
    let mut old = Fixed::new();
    for (index, r) in ids.zip(data) {
        let case = &cases[index];
        require(
            (
                r["case"].parse::<usize>()?,
                r["opponent"].as_str(),
                r["pair"].parse()?,
                r["side"].as_str(),
                r["ply"].parse()?,
                r["played"].parse()?,
            ) == (
                index,
                case.opponent,
                case.pair,
                case.color.as_str(),
                case.ply,
                case.played,
            ),
            "historical identity",
        )?;
        if oracle.holes(&case.board, case.player).is_empty()
            && oracle.holes(&case.board, 3 - case.player).is_empty()
        {
            let values = r["old_fixed"]
                .split(';')
                .map(|item| {
                    let fields = item
                        .split(':')
                        .map(str::parse::<i64>)
                        .collect::<std::result::Result<Vec<_>, _>>()?;
                    let v: [i64; 5] = fields.try_into().map_err(|_| "archive tuple")?;
                    Ok::<[i64; 4], Box<dyn std::error::Error>>(v[..4].try_into()?)
                })
                .collect::<Result<Vec<_>>>()?;
            require(
                values.len() == 3 && values.iter().all(|v| v == &values[0]),
                "archive tuple",
            )?;
            old.insert(index, values[0]);
        } else {
            require(r["old_fixed"].is_empty(), "archive eligibility")?;
        }
    }
    Ok(old)
}

struct Turn {
    arm: usize,
    index: usize,
    wall: u64,
    cpu: u64,
    start: u64,
    end: u64,
    proof: Option<usize>,
}

fn rows(
    root: &Path,
    name: &str,
    mode: &str,
    shard: usize,
    old: &Fixed,
    cases: &[Case],
    oracle: &mut Oracle,
) -> Result<Vec<Turn>> {
    let fixed = mode == "fixed";
    let expected: Vec<_> = (shard..cases.len())
        .step_by(8)
        .filter(|i| !fixed || old.contains_key(i))
        .flat_map(|i| {
            (0..if fixed { 3 } else { 1 }).flat_map(move |rep| {
                let first = (i / 8 + rep) % 2;
                [(i, rep, first), (i, rep, 1 - first)]
            })
        })
        .collect();
    let mut csv = csv::Reader::from_path(root.join(format!("{name}-{mode}.csv")))?;
    require(csv.headers()?.iter().eq(FIELDS), "schema")?;
    let rows = csv.deserialize::<Row>().collect::<csv::Result<Vec<_>>>()?;
    require(rows.len() == expected.len(), "coverage")?;
    let mut result = Vec::with_capacity(rows.len());
    let mut last_end = [0; 2];
    for (r, (index, rep, arm)) in rows.into_iter().zip(expected) {
        require(
            (
                r["case"].parse::<usize>()?,
                r["rep"].parse::<usize>()?,
                r["arm"].as_str(),
            ) == (index, rep, ["A", "B"][arm])
                && r["mode"] == mode
                && r["comparison"] == name,
            "pair/order",
        )?;
        let case = &cases[index];
        let get = |key: &str| -> Result<u64> { Ok(r[key].parse()?) };
        let (wall, cpu, start, end) = (
            get("wall_ns")?,
            get("cpu_ns")?,
            get("mono_start_ns")?,
            get("mono_end_ns")?,
        );
        require(
            wall > 0 && cpu > 0 && end > start && start >= last_end[arm] && end - start >= wall,
            "invalid clocks",
        )?;
        last_end[arm] = end;
        let (q, n, qn) = (r["move"].parse::<usize>()?, get("nodes")?, get("qnodes")?);
        require(qn <= n, "node accounting")?;
        oracle.mandatory(&case.board, case.player, q)?;
        let proof = if fixed {
            let tuple: [i64; 4] = [
                r["score"].parse()?,
                q.try_into()?,
                n.try_into()?,
                qn.try_into()?,
            ];
            require(
                tuple == old[&index],
                format!("archived fixed tuple mismatch {index}/{rep}/{arm}"),
            )?;
            require(
                ["kind", "depth", "proof", "tactical", "danger", "escape"]
                    .iter()
                    .all(|&key| r[key] == "-"),
                "fixed fields",
            )?;
            None
        } else {
            let depth = get("depth")?;
            get("tactical")?;
            require(
                r["score"] == "-"
                    && matches!(r["kind"].as_str(), "Win/block" | "VCF" | "VCT" | "PVS")
                    && depth <= 12,
                "full fields",
            )?;
            let proof = if r["proof"] == "-" {
                None
            } else {
                Some(r["proof"].parse::<usize>()?)
            };
            if let Some(p) = proof {
                require(depth == 0 && r["kind"] != "PVS", "proof kind")?;
                require((1..=24).contains(&p) && p % 2 == 1, "invalid proof length")?;
                if p <= 5 {
                    require(
                        oracle.proves(&case.board, case.player, q, p)?,
                        "false bounded proof",
                    )?;
                }
            }
            let danger = oracle.danger(&case.board, case.player, q)?;
            let escapes = if danger {
                Some(oracle.escapes(&case.board, case.player)?)
            } else {
                None
            };
            require(
                r["danger"] == usize::from(danger).to_string()
                    && r["escape"] == escapes.map_or("-".to_owned(), |n| n.to_string()),
                "independent bounded oracle",
            )?;
            require(
                !danger || escapes == Some(0),
                format!("avoidable bounded loss {index}/{arm}"),
            )?;
            require(wall <= 2_000_000_000, format!("latency >2s {index}/{arm}"))?;
            proof
        };
        result.push(Turn {
            arm,
            index,
            wall,
            cpu,
            start,
            end,
            proof,
        });
    }
    Ok(result)
}

fn timing(data: &[Turn]) -> Overhead {
    let mut cases = BTreeMap::new();
    for turn in data {
        let sums = cases.entry(turn.index).or_insert([0; 4]);
        sums[turn.arm] += turn.wall;
        sums[turn.arm + 2] += turn.cpu;
    }
    perf_report::overhead(&cases)
}

fn latency(data: &[Turn], arm: usize) -> Value {
    let selected: Vec<_> = data.iter().filter(|turn| turn.arm == arm).collect();
    let mut wall: Vec<_> = selected.iter().map(|r| r.wall as f64 / 1e6).collect();
    let mut cpu: Vec<_> = selected.iter().map(|r| r.cpu as f64 / 1e6).collect();
    wall.sort_by(f64::total_cmp);
    cpu.sort_by(f64::total_cmp);
    let n = wall.len();
    json!({"calls":n,"wall_p50_ms":median(&wall),"wall_p95_ms":wall[(95*n).div_ceil(100)-1],
        "wall_max_ms":wall[n-1],"cpu_p50_ms":median(&cpu),"over_2000_ms":wall.iter().filter(|&&x|x>2000.0).count(),
        "short_verified":selected.iter().filter(|r|r.proof.is_some_and(|p|p<=5)).count(),
        "long_unverified":selected.iter().filter(|r|r.proof.is_some_and(|p|p>5)).count()})
}

fn verify(
    root: &Path,
    head: &str,
    run: &str,
    attempt: u32,
    profile_requested: bool,
) -> Result<Value> {
    let cases = loss_replay::corpus()?;
    let mut oracle = Oracle::default();
    let comparisons = if profile_requested {
        &["flags", "sample499", "sample199"][..]
    } else {
        &["flags"][..]
    };
    let mut overhead = BTreeMap::<&str, Vec<Overhead>>::new();
    let mut turns = BTreeMap::<&str, Vec<Turn>>::new();
    let mut attr = BTreeMap::<(&str, &str), Vec<Attribution>>::new();
    let (mut fixed, mut full) = (0, 0);
    let mut probes = Vec::new();
    let directory = |shard| format!("p0068-{shard}-a{attempt}");
    require(
        loss_replay::directory_names(root)? == (0..8).map(directory).collect(),
        "shard inventory",
    )?;
    for shard in 0..8 {
        let root = root.join(directory(shard));
        profile::manifest(&root)?;
        let meta: Value = serde_json::from_slice(&fs::read(root.join("meta.json"))?)?;
        for (name, value) in [
            ("head", json!(head)),
            ("run", json!(run)),
            ("attempt", json!(attempt)),
            ("shard", json!(shard)),
            ("worker", json!(1)),
            ("budget_ms", json!(1700)),
            ("fixed_depth", json!(4)),
            ("fixed_repeats", json!(3)),
            ("profile_requested", json!(profile_requested)),
        ] {
            require(
                meta[name] == value,
                format!("run/attempt/parameters: {name}"),
            )?;
        }
        require(
            meta["pins"] == json!(PINS.into_iter().collect::<BTreeMap<_, _>>())
                && meta["archive"] == ARCHIVE
                && meta["base"] == BASE
                && meta["corpus"] == CORPUS,
            "pins",
        )?;
        require(
            meta["affinity"]
                .as_array()
                .is_some_and(|cpu| cpu.contains(&meta["worker_cpu"]))
                && meta["flags"] == json!(BUILD)
                && meta["symbol_flags"] == json!(SYMBOL),
            "build flags",
        )?;
        for name in [
            "cpu.txt",
            "kernel.txt",
            "toolchain.txt",
            "os.txt",
            "perf-version.txt",
            "perf-probe.txt",
        ] {
            require(
                !fs::read_to_string(root.join(name))?.trim().is_empty(),
                format!("missing host metadata {name}"),
            )?;
        }
        let probe = fs::read_to_string(root.join("perf-status.txt"))?
            .trim()
            .to_owned();
        require(
            matches!(probe.as_str(), "AVAILABLE_PROBE_ONLY" | "BLOCKED")
                && (!profile_requested || probe == "AVAILABLE_PROBE_ONLY"),
            "perf probe",
        )?;
        probes.push(probe);
        let old = archived(&root, shard, &cases, &mut oracle)?;
        fixed += old.len();
        full += (shard..cases.len()).step_by(8).len();
        for &name in comparisons {
            for mode in MODES {
                let data = rows(&root, name, mode, shard, &old, &cases, &mut oracle)?;
                if name != "flags" {
                    require(
                        root.join(format!("{name}-{mode}-B.perf.data"))
                            .metadata()?
                            .len()
                            > 0,
                        "raw perf.data",
                    )?;
                    perf_report::recheck(&root, name, mode)?;
                    let windows = data
                        .iter()
                        .filter(|t| t.arm == 1)
                        .map(|t| (t.start, t.end))
                        .collect();
                    let stats = perf_report::attribute(
                        &root.join(format!("{name}-{mode}.stacks.txt")),
                        windows,
                    )?;
                    attr.entry((name, mode)).or_default().push(stats);
                }
                if mode == "fixed" {
                    overhead.entry(name).or_default().push(timing(&data));
                } else {
                    turns.entry(name).or_default().extend(data);
                }
            }
        }
    }
    require(fixed == 1022 && full == 1353, "complete corpus")?;
    let overhead: BTreeMap<_, _> = overhead
        .iter()
        .map(|(k, v)| (*k, perf_report::combine(v)))
        .collect();
    let summaries: BTreeMap<_, _> = attr
        .iter()
        .map(|(&(name, mode), v)| {
            (
                format!("{name}/{mode}"),
                perf_report::attribution_summary(v),
            )
        })
        .collect();
    let full_latency: BTreeMap<_, _> = turns
        .iter()
        .map(|(name, data)| (*name, json!({"A":latency(data,0),"B":latency(data,1)})))
        .collect();
    let flag_pass = overhead["flags"]["gate"] == "PASS";
    let calibrated = profile_requested && overhead.values().all(|v| v["gate"] == "PASS");
    let attributed = calibrated && summaries.values().all(|v| v["gate"] == "PASS");
    let targets = if attributed {
        perf_report::candidates(&attr[&("sample499", "full")], &attr[&("sample199", "full")])
    } else {
        Vec::new()
    };
    Ok(
        json!({"head":head,"run":run,"attempt":attempt,"shards":8,"positions":full,"fixed_positions":fixed,
        "fixed_pairs_per_comparison":3*fixed,"full_calls_per_comparison":2*full,
        "exact_tuple_and_tactical_gate":"PASS","flag_calibration":if flag_pass{"PASS"}else{"FAIL"},
        "full_calibration":if calibrated{"PASS"}else if profile_requested||!flag_pass{"FAIL"}else{"PENDING_SAMPLER"},
        "perf_probes":probes,"overheads":overhead,"full_latency":full_latency,"attribution":summaries,
        "attribution_gate":if attributed{"PASS"}else if profile_requested{"NOT_ESTABLISHED"}else{"PENDING_OPERATOR"},
        "remediation":if targets.is_empty(){"NO_SUPPORTED_PATCH"}else{"REVIEW_ONLY"},"targets":targets,
        "strength":"NOT_RETESTED","promotion":"PROHIBITED"}),
    )
}

fn main() -> Result<()> {
    if env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == "--verify-probes")
    {
        let root = env::args_os().nth(2).ok_or("missing probe directory")?;
        for hz in [499, 199] {
            let name = format!("sample{hz}");
            let root = Path::new(&root);
            perf_report::recheck(root, &name, "probe")?;
            let (mut last, mut count) = (0, 0);
            perf_report::samples(
                &root.join(format!("{name}-probe.stacks.txt")),
                |stamp, period, _| {
                    require(
                        stamp >= last && period > 0,
                        "bad sample timestamp or period",
                    )?;
                    last = stamp;
                    count += 1;
                    Ok(())
                },
            )?;
            require(count > 0, "no parseable sample records")?;
            println!("{hz}: {count} real probe samples; format check only");
        }
        return Ok(());
    }
    let (mut args, profile) = profile::args()?;
    let root = args.path("--root")?;
    let output = args.path("--output")?;
    let head = args.string("--head")?;
    let run = args.string("--run")?;
    let attempt = args.string("--attempt")?.parse::<u32>()?;
    args.finish()?;
    let result = match verify(&root, &head, &run, attempt, profile) {
        Ok(value) => value,
        Err(error) => {
            fs::write(
                output,
                json_bytes(
                    &json!({"head":head,"run":run,"attempt":attempt,"execution":"FAIL","reason":format!("{error:?}"),"promotion":"PROHIBITED"}),
                )?,
            )?;
            return Err(error);
        }
    };
    let bytes = json_bytes(&result)?;
    fs::write(output, &bytes)?;
    io::stdout().write_all(&bytes)?;
    require(result["flag_calibration"] == "PASS", "flag overhead gate")?;
    if profile {
        require(
            result["full_calibration"] == "PASS" && result["attribution_gate"] == "PASS",
            "sampling/attribution gates",
        )?;
    }
    Ok(())
}
