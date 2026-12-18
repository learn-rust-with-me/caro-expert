use crate::{Result, file_sha, profile::SCRIPT, replay_report::median, require, run, text};
use regex::Regex;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    io::{BufRead, BufReader},
    path::Path,
    process::{Command, Stdio},
    sync::LazyLock,
};

static HEADER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*(\d+)\.(\d{9}):\s+(\d+)\s+cpu-clock(?::[A-Za-z]+)?:\s*$").unwrap()
});
static FRAME: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*[0-9a-fA-F]+\s+(.+?)\s+\(([^()]*)\)(?:\s+\(inlined\))?\s*$").unwrap()
});
static INLINE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s*[0-9a-fA-F]+\s+(.+?)\s+\(inlined\)\s*$").unwrap());
const BUCKETS: [&str; 12] = [
    "play_undo",
    "rescore_line",
    "threat_lookup",
    "q_candidates",
    "ordered_root",
    "ordering_sort",
    "winning_holes",
    "tt",
    "evaluation",
    "deadline_cancel",
    "allocator",
    "other_unresolved",
];

static LEAF: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    [
    r"Position.*::(?:play|undo)(?:::|[<(+]|$)|board.*Board.*::(?:put|remove)(?:::|[<(+]|$)",
    r"::(?:rescore|line_score|line_tactics|side_tactics|pack_line|count_line_tactics)(?:::|[<(+]|$)",
    r"::(?:threats|pattern|patterns)(?:::|[<(+]|$)",
    r"::q_candidates",
    r"::(?:ordered|rank|candidates)(?:::|[<(+]|$)",
    r"::(?:order|remember|sort|sort_unstable|select_nth_unstable)(?:::|[<(+]|$)|sort::",
    r"::(?:winning_moves|has_win|can_make_four|would_win)(?:::|[<(+]|$)",
    r"::(?:tt_index|pack_score|unpack_score|take_table|return_table|reset_bound_depths)(?:::|[<(+]|$)",
    r"::eval(?:::|[<(+]|$)",
    r"::stopped|clock_gettime|Instant::now|atomic_load",
    r"(?:^|::|__)(?:malloc|calloc|realloc|free|alloc|dealloc)(?:\b|_)|alloc::alloc",
].into_iter().map(|pattern|Regex::new(pattern).unwrap()).collect()
});

fn leaf(symbol: &str) -> &'static str {
    LEAF.iter()
        .position(|regex| regex.is_match(symbol))
        .map_or("other_unresolved", |i| BUCKETS[i])
}

fn context(frames: &[String]) -> &'static str {
    if frames
        .iter()
        .any(|x| x.contains("Search") && x.contains("::quiescence"))
    {
        "qsearch"
    } else if frames.iter().any(|x| {
        x.contains("Search") && (x.contains("::negamax") || x.contains("::root_iteration"))
    }) {
        "pvs"
    } else if frames.iter().any(|x| x.contains("ProofSearch")) {
        "tactical_combined"
    } else if frames.iter().any(|x| {
        (x.contains("Position") && x.contains("::new"))
            || x.contains("::forced")
            || x.contains("::geometry")
    }) {
        "setup"
    } else if frames
        .iter()
        .any(|x| x.contains("::search_turn") || x.contains("::fixed_depth"))
    {
        "setup_or_stage_unresolved"
    } else {
        "context_unresolved"
    }
}

pub fn samples(
    path: &Path,
    mut record: impl FnMut(u64, u64, &[String]) -> Result<()>,
) -> Result<()> {
    let mut current = None;
    let mut frames = Vec::new();
    for line in BufReader::new(fs::File::open(path)?).lines() {
        let raw = line?;
        if raw.trim().is_empty() {
            continue;
        }
        require(
            !raw.contains("PERF_RECORD_LOST") && !raw.contains("LOST_SAMPLES"),
            "perf lost samples",
        )?;
        if let Some(cap) = HEADER.captures(&raw) {
            if let Some((stamp, period)) = current {
                record(stamp, period, &frames)?;
            }
            let seconds: u64 = cap[1].parse()?;
            let nanos: u64 = cap[2].parse()?;
            let stamp = seconds
                .checked_mul(1_000_000_000)
                .and_then(|s| s.checked_add(nanos))
                .ok_or("perf timestamp overflow")?;
            current = Some((stamp, cap[3].parse()?));
            frames.clear();
        } else {
            require(current.is_some(), "unexpected perf header")?;
            let parsed = FRAME.captures(&raw).or_else(|| INLINE.captures(&raw));
            frames.push(parsed.map_or_else(|| "[unresolved]".into(), |f| f[1].to_owned()));
        }
    }
    if let Some((stamp, period)) = current {
        record(stamp, period, &frames)?;
    }
    Ok(())
}

pub fn recheck(root: &Path, name: &str, mode: &str) -> Result<()> {
    let tag = format!("{name}-{mode}");
    let raw = root.join(format!("{tag}-B.perf.data"));
    let evlist = text(
        Command::new("perf")
            .args(["evlist", "-i"])
            .arg(&raw)
            .arg("-v"),
    )?;
    let frequency: u32 = name
        .strip_prefix("sample")
        .ok_or("missing sample frequency")?
        .parse()?;
    let sample = Regex::new(&format!(r"\bsample_(?:freq|period):\s*{frequency}\b"))?;
    require(
        evlist.contains("cpu-clock")
            && Regex::new(r"\bfreq:\s*1\b")?.is_match(&evlist)
            && sample.is_match(&evlist),
        "perf event/frequency metadata",
    )?;
    let file = tempfile::NamedTempFile::new()?;
    run(Command::new("perf")
        .args(["script", "-i"])
        .arg(raw)
        .args(SCRIPT)
        .stdout(Stdio::from(file.reopen()?)))?;
    require(
        file_sha(file.path())? == file_sha(&root.join(format!("{tag}.stacks.txt")))?,
        "raw perf re-symbolization mismatch",
    )
}

#[derive(Default)]
pub struct Attribution {
    pub counts: BTreeMap<String, u64>,
    pub weights: BTreeMap<String, u64>,
    pub outside_count: u64,
    pub outside_weight: u64,
}

pub fn attribute(path: &Path, mut windows: Vec<(u64, u64)>) -> Result<Attribution> {
    windows.sort_unstable();
    require(
        windows.windows(2).all(|pair| pair[0].1 <= pair[1].0),
        "overlapping windows",
    )?;
    let mut data = Attribution::default();
    let mut last = 0;
    samples(path, |stamp, period, frames| {
        require(period > 0 && stamp >= last, "invalid sample time/period")?;
        last = stamp;
        let index = windows.partition_point(|&(start, _)| start <= stamp);
        if index == 0 || stamp >= windows[index - 1].1 {
            data.outside_count += 1;
            data.outside_weight += period;
        } else {
            let key = format!(
                "{}/{}",
                context(frames),
                frames
                    .first()
                    .map_or("other_unresolved", |first| leaf(first))
            );
            *data.counts.entry(key.clone()).or_default() += 1;
            *data.weights.entry(key).or_default() += period;
        }
        Ok(())
    })?;
    require(!data.counts.is_empty(), "no on-window perf samples")?;
    Ok(data)
}

#[derive(Clone, Default)]
pub struct Overhead {
    pub totals: [u64; 4],
    pub wall_ratios: Vec<f64>,
    pub cpu_ratios: Vec<f64>,
}

pub fn overhead(arms: &BTreeMap<usize, [u64; 4]>) -> Overhead {
    let mut o = Overhead::default();
    for &[aw, bw, ac, bc] in arms.values() {
        for (total, value) in o.totals.iter_mut().zip([aw, bw, ac, bc]) {
            *total += value;
        }
        o.wall_ratios.push(bw as f64 / aw as f64);
        o.cpu_ratios.push(bc as f64 / ac as f64);
    }
    o
}

pub fn combine(values: &[Overhead]) -> Value {
    let [aw, bw, ac, bc] = std::array::from_fn(|i| values.iter().map(|v| v.totals[i]).sum::<u64>());
    let wall = bw as f64 / aw as f64;
    let mut case_wall: Vec<_> = values
        .iter()
        .flat_map(|v| v.wall_ratios.iter().copied())
        .collect();
    let mut case_cpu: Vec<_> = values
        .iter()
        .flat_map(|v| v.cpu_ratios.iter().copied())
        .collect();
    case_wall.sort_by(f64::total_cmp);
    case_cpu.sort_by(f64::total_cmp);
    let mid = median(&case_wall);
    let shard: Vec<_> = values
        .iter()
        .map(|v| v.totals[1] as f64 / v.totals[0] as f64)
        .collect();
    let pass = wall <= 1.05 && mid <= 1.05 && shard.iter().all(|&ratio| ratio <= 1.10);
    json!({"aggregate_wall_ratio":wall,"median_case_wall_ratio":mid,"shard_wall_ratios":shard,
        "aggregate_cpu_ratio":bc as f64/ac as f64,"median_case_cpu_ratio":median(&case_cpu),"gate":if pass{"PASS"}else{"FAIL"}})
}

fn resolved(key: &str) -> bool {
    key.split_once('/').is_some_and(|(phase, bucket)| {
        matches!(phase, "pvs" | "qsearch" | "tactical_combined" | "setup")
            && bucket != "other_unresolved"
    })
}

pub fn attribution_summary(shards: &[Attribution]) -> Value {
    let mut counts = BTreeMap::<String, u64>::new();
    let mut weights = BTreeMap::<String, u64>::new();
    let mut per_shard_usable = Vec::new();
    let mut per_shard = Vec::new();
    for (i, a) in shards.iter().enumerate() {
        for (key, value) in &a.counts {
            *counts.entry(key.clone()).or_default() += value;
        }
        for (key, value) in &a.weights {
            *weights.entry(key.clone()).or_default() += value;
        }
        let usable = a
            .counts
            .iter()
            .filter(|(k, _)| resolved(k))
            .map(|(_, n)| n)
            .sum::<u64>();
        per_shard_usable.push(usable);
        let weight = a.weights.values().sum::<u64>();
        let fractions: BTreeMap<_, _> = a
            .weights
            .iter()
            .map(|(k, &v)| (k, v as f64 / weight as f64))
            .collect();
        per_shard.push(json!({"shard":i,"samples":a.counts.values().sum::<u64>(),"usable":usable,
            "exclusive_counts":a.counts,"exclusive_period_weights":a.weights,"exclusive_weight_fractions":fractions}));
    }
    let total = counts.values().sum::<u64>();
    let usable = per_shard_usable.iter().sum::<u64>();
    let share = usable as f64 / total as f64;
    let weight = weights.values().sum::<u64>();
    let attributed_weight = weights
        .iter()
        .filter(|(key, _)| resolved(key))
        .map(|(_, v)| v)
        .sum::<u64>();
    let weight_share = attributed_weight as f64 / weight as f64;
    let pass = per_shard_usable.iter().all(|&n| n >= 1000)
        && usable >= 10000
        && share.min(weight_share) >= 0.85;
    json!({"samples":total,"usable_samples":usable,"usable_per_shard":per_shard_usable,
        "attributable_count_fraction":share,"attributable_weight_fraction":weight_share,
        "exclusive_counts":counts,"exclusive_period_weights":weights,"per_shard":per_shard,
        "outside_counts":shards.iter().map(|a|a.outside_count).collect::<Vec<_>>(),
        "outside_weights":shards.iter().map(|a|a.outside_weight).collect::<Vec<_>>(),
        "gate":if pass{"PASS"}else{"NOT_ESTABLISHED"}})
}

fn bucket_weights(weights: &BTreeMap<String, u64>) -> [u64; 11] {
    std::array::from_fn(|i| {
        ["pvs", "qsearch"]
            .into_iter()
            .filter_map(|node| weights.get(&format!("{node}/{}", BUCKETS[i])))
            .sum()
    })
}

pub fn candidates(primary: &[Attribution], sensitivity: &[Attribution]) -> Vec<Value> {
    let total = |shards: &[Attribution]| {
        let mut weights = BTreeMap::<String, u64>::new();
        for a in shards {
            for (k, v) in &a.weights {
                *weights.entry(k.clone()).or_default() += v;
            }
        }
        (bucket_weights(&weights), weights.values().sum::<u64>())
    };
    let (aw, all_a) = total(primary);
    let (zw, all_z) = total(sensitivity);
    let ad = aw.iter().sum::<u64>();
    let zd = zw.iter().sum::<u64>();
    if ad == 0 || zd == 0 {
        return Vec::new();
    }
    let top = |shards: &[Attribution], i| {
        shards
            .iter()
            .filter(|s| {
                let weights = bucket_weights(&s.weights);
                weights[i] > 0 && weights.iter().filter(|&&v| v >= weights[i]).count() <= 3
            })
            .count()
    };
    (0..11).filter_map(|i|{
        let(sa,sz)=(aw[i]as f64/ad as f64,zw[i]as f64/zd as f64);
        let(ta,tz)=(top(primary,i),top(sensitivity,i));
        let(all_a,all_z)=(aw[i]as f64/all_a as f64,zw[i]as f64/all_z as f64);
        let potential=1.0/(1.0-0.25*all_a.min(all_z));
        (sa.min(sz)>=0.10&&ta.min(tz)>=6&&potential>=1.03).then(||json!({
            "bucket":BUCKETS[i],"primary_pvs_share":sa,"sensitivity_pvs_share":sz,"primary_all_share":all_a,
            "sensitivity_all_share":all_z,"primary_top3_shards":ta,"sensitivity_top3_shards":tz,
            "assumed_bucket_cost_reduction":0.25,"conservative_scenario_speedup":potential
        }))
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaf_and_context() {
        assert_eq!(
            leaf("p0068_profile::traced::Position::rescore+0x3"),
            "rescore_line"
        );
        assert_eq!(leaf("[unknown]"), "other_unresolved");
        assert_eq!(
            context(&[
                "x::Position::play".into(),
                "x::Search::quiescence".into(),
                "x::Search::negamax".into()
            ]),
            "qsearch"
        );
        assert_eq!(
            context(&["x::ProofSearch::attack".into()]),
            "tactical_combined"
        );
    }

    #[test]
    fn exclusive_sample_window() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let path = temp.path().join("sample499-full.stacks.txt");
        fs::write(
            &path,
            concat!(
                " 1.000000000: 100 cpu-clock:u:\n    123 x::Position::rescore (inlined)\n    456 x::Search::quiescence+0x1 (/tmp/symbol.bin)\n\n",
                " 2.000000000: 200 cpu-clock:u:\n    123 x::Position::rescore+0x1 (/tmp/symbol.bin)\n",
                " 3.000000000: 300 cpu-clock:u:\n    999 [unknown] ([unknown])\n"
            ),
        )?;
        let summary = attribute(
            &path,
            vec![
                (1_000_000_000, 2_000_000_000),
                (3_000_000_000, 4_000_000_000),
            ],
        )?;
        assert_eq!(
            summary.counts,
            BTreeMap::from([
                ("qsearch/rescore_line".into(), 1),
                ("context_unresolved/other_unresolved".into(), 1)
            ])
        );
        assert_eq!(summary.outside_count, 1);
        assert_eq!(summary.outside_weight, 200);
        Ok(())
    }

    #[test]
    fn overhead_thresholds() {
        let sample = Overhead {
            totals: [100, 105, 100, 105],
            wall_ratios: vec![1.05],
            cpu_ratios: vec![1.05],
        };
        let mut shards = vec![sample; 8];
        assert_eq!(combine(&shards)["gate"], "PASS");
        shards[7].totals[1] = 111;
        assert_eq!(combine(&shards)["gate"], "FAIL");
    }

    #[test]
    fn attribution_requires_more_than_small_samples() {
        let shards: Vec<_> = (0..8)
            .map(|_| Attribution {
                counts: BTreeMap::from([("qsearch/play_undo".into(), 100)]),
                weights: BTreeMap::from([("qsearch/play_undo".into(), 100)]),
                ..Attribution::default()
            })
            .collect();
        assert_eq!(attribution_summary(&shards)["gate"], "NOT_ESTABLISHED");
    }
}
