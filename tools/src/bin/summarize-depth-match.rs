use caro_tools::{Result, require};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, HashMap},
    env, fs,
    path::{Path, PathBuf},
};

#[derive(Deserialize)]
struct Move {
    opponent: String,
    opening: String,
    candidate_color: String,
    player: String,
    result: String,
    ply: String,
    #[serde(rename = "move")]
    position: String,
    depth: i64,
    ms: i64,
    missed_win_or_block: String,
}

fn input(path: &Path) -> Result<Vec<Move>> {
    let bytes = fs::read(path)?;
    let utf16 = if let Some(bytes) = bytes.strip_prefix(&[0xff, 0xfe]) {
        require(bytes.len().is_multiple_of(2), "truncated UTF-16 input")?;
        let units: Vec<_> = bytes
            .chunks_exact(2)
            .map(|b| u16::from_le_bytes([b[0], b[1]]))
            .collect();
        Some(String::from_utf16(&units)?)
    } else {
        None
    };
    let data = utf16
        .as_ref()
        .map_or(bytes.as_slice(), |text| text.as_bytes());
    Ok(csv::Reader::from_reader(data)
        .deserialize()
        .collect::<csv::Result<_>>()?)
}

fn summarize(path: &Path, moves: &[Move]) -> Result<()> {
    // Keep the order of each game's first appearance within its opponent.
    let mut opponents = BTreeMap::<&str, Vec<Vec<&Move>>>::new();
    let mut indexes = HashMap::new();
    for turn in moves {
        let games = opponents.entry(&turn.opponent).or_default();
        let index = indexes
            .entry((&turn.opponent, &turn.opening, &turn.candidate_color))
            .or_insert_with(|| {
                games.push(Vec::new());
                games.len() - 1
            });
        games[*index].push(turn);
    }
    require(
        !opponents.is_empty()
            && opponents
                .values()
                .flatten()
                .all(|game| game.last().unwrap().result != "Playing"),
        "Wait for the tournament to complete",
    )?;
    let writer = |name| {
        csv::WriterBuilder::new()
            .terminator(csv::Terminator::CRLF)
            .from_path(path.with_file_name(name))
    };
    let mut summary = writer("summary.csv")?;
    let mut losses = writer("losses.csv")?;
    summary.write_record(
        "opponent role games wins20 draws losses20 turns p50_ms p95_ms depth_min depth_max missed"
            .split_whitespace(),
    )?;
    losses.write_record(
        "opponent opening candidate_color last_defense_ply last_defense_move depth ms winning_move"
            .split_whitespace(),
    )?;
    for (opponent, games) in opponents {
        let (mut wins, mut draws, mut lost) = (0, 0, 0);
        let mut roles: Vec<(&str, Vec<&Move>)> = Vec::new();
        for game in &games {
            let last = game.last().unwrap();
            let color = &last.candidate_color;
            if last.result == "Draw" {
                draws += 1;
            } else if last.result == format!("Won({color})") {
                wins += 1;
            } else {
                lost += 1;
                let defense = game
                    .iter()
                    .rev()
                    .find(|turn| turn.player == *color)
                    .ok_or("loss without a candidate move")?;
                losses.serialize((
                    opponent,
                    &last.opening,
                    color,
                    &defense.ply,
                    &defense.position,
                    defense.depth,
                    defense.ms,
                    &last.position,
                ))?;
            }
            for turn in game {
                let name = if turn.player == *color {
                    "20ply"
                } else {
                    opponent
                };
                if let Some((_, turns)) = roles.iter_mut().find(|(role, _)| *role == name) {
                    turns.push(turn);
                } else {
                    roles.push((name, vec![turn]));
                }
            }
        }
        for (role, turns) in roles {
            let mut times: Vec<_> = turns.iter().map(|turn| turn.ms).collect();
            times.sort_unstable();
            let depths: Vec<_> = turns
                .iter()
                .filter(|turn| turn.depth > 0)
                .map(|turn| turn.depth)
                .collect();
            summary.serialize((
                opponent,
                role,
                games.len(),
                wins,
                draws,
                lost,
                times.len(),
                times[times.len().div_ceil(2) - 1],
                times[(95 * times.len()).div_ceil(100) - 1],
                depths.iter().min().copied().unwrap_or(0),
                depths.iter().max().copied().unwrap_or(0),
                turns
                    .iter()
                    .filter(|turn| turn.missed_win_or_block == "true")
                    .count(),
            ))?;
        }
    }
    summary.flush()?;
    losses.flush()?;
    Ok(())
}

fn main() -> Result<()> {
    let path = PathBuf::from(
        env::args_os()
            .nth(1)
            .ok_or("usage: summarize-depth-match RESULTS.csv")?,
    );
    summarize(&path, &input(&path)?)
}
