use crate::{
    Result, file_sha,
    replay_board::{AREA, N, immediate, play, side},
    replay_report::{csv_with_meta, sequence},
    require,
};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fs, io,
    path::Path,
    sync::LazyLock,
};

pub type Board = [u8; AREA];
pub type Row = BTreeMap<String, String>;
pub const CORPUS: &str = "403b06b904246d12cc046985e1b823a7b363964d";
const DIRECTIONS: [(isize, isize); 4] = [(0, 1), (1, 0), (1, 1), (1, -1)];
static WINDOWS: LazyLock<Vec<[usize; 5]>> = LazyLock::new(|| {
    (0..N * N)
        .flat_map(|start| {
            let r = (start / N) as isize;
            let c = (start % N) as isize;
            DIRECTIONS
                .into_iter()
                .filter(move |&(dr, dc)| {
                    (0..N as isize).contains(&(r + 4 * dr))
                        && (0..N as isize).contains(&(c + 4 * dc))
                })
                .map(move |(dr, dc)| {
                    std::array::from_fn(|i| {
                        ((r + dr * i as isize) * N as isize + c + dc * i as isize) as usize
                    })
                })
        })
        .collect()
});

pub struct Case {
    pub opponent: &'static str,
    pub pair: usize,
    pub color: String,
    pub ply: usize,
    pub played: usize,
    pub recorded_us: u64,
    pub recorded_depth: u32,
    pub recorded_kind: String,
    pub board: Board,
    pub player: u8,
}

pub fn corpus() -> Result<Vec<Case>> {
    let mut cases = Vec::new();
    let mut games = BTreeSet::new();
    let mut losses = 0;
    for opponent in ["p000", "p0063"] {
        for shard in 0..8 {
            let (_, mut csv) = csv_with_meta(Path::new(&format!(
                "docs/evidence/p0065-403b06b/games-{opponent}-{shard}.csv"
            )))?;
            let rows = csv.deserialize::<Row>().collect::<csv::Result<Vec<_>>>()?;
            require(rows.len() == 10, "archive shard count")?;
            for r in rows {
                let pair = r["pair"].parse()?;
                let color = &r["candidate_side"];
                require(
                    games.insert((opponent, pair, color.clone())),
                    "duplicate game",
                )?;
                let moves = sequence(&r["moves"])?;
                let opening: usize = r["opening_len"].parse()?;
                let times: Vec<u64> = sequence(&r["wall_us"])?;
                let depth: Vec<u32> = sequence(&r["depth"])?;
                let kinds: Vec<_> = r["kind"].split(';').collect();
                let mut board = [0; AREA];
                let mut terminal = None;
                for (index, q) in moves.into_iter().enumerate() {
                    require(terminal.is_none(), "post-terminal historical move")?;
                    let player = 1 + (index % 2) as u8;
                    if r["result"] == "loss" && index >= opening && color == side(index) {
                        let j = index - opening;
                        cases.push(Case {
                            opponent,
                            pair,
                            color: color.clone(),
                            ply: index + 1,
                            played: q,
                            recorded_us: *times.get(j).ok_or("missing recorded time")?,
                            recorded_depth: *depth.get(j).ok_or("missing recorded depth")?,
                            recorded_kind: kinds.get(j).ok_or("missing recorded kind")?.to_string(),
                            board,
                            player,
                        });
                    }
                    terminal = play(&mut board, q, player)?;
                }
                let actual = match terminal {
                    None => "cap",
                    Some("draw") => "draw",
                    Some(winner) if winner == color => "win",
                    _ => "loss",
                };
                require(
                    actual == r["result"] && actual != "cap",
                    "historical result",
                )?;
                losses += usize::from(actual == "loss");
            }
        }
    }
    require(
        games.len() == 160 && losses == 72 && cases.len() == 1353,
        "corpus coverage",
    )?;
    Ok(cases)
}

#[derive(Default)]
pub struct Oracle {
    holes: HashMap<(Board, u8), Vec<usize>>,
    win3: HashMap<(Board, u8), bool>,
}

impl Oracle {
    pub fn holes(&mut self, board: &Board, side: u8) -> &[usize] {
        if self.holes.len() >= 4096 && !self.holes.contains_key(&(*board, side)) {
            self.holes.clear();
        }
        self.holes
            .entry((*board, side))
            .or_insert_with(|| immediate(board, side))
    }

    fn calculate_win3(&mut self, board: &Board, side: u8) -> bool {
        if !self.holes(board, side).is_empty() {
            return true;
        }
        let enemy = self.holes(board, 3 - side);
        if enemy.len() >= 2 {
            return false;
        }
        let only_block = enemy.first().copied();
        let mut forks = [None; AREA];
        for window in WINDOWS.iter() {
            if window.iter().filter(|&&q| board[q] == side).count() != 3 {
                continue;
            }
            let mut empty = window.iter().copied().filter(|&q| board[q] == 0);
            let (Some(a), Some(z)) = (empty.next(), empty.next()) else {
                continue;
            };
            for (q, h) in [(a, z), (z, a)] {
                if only_block.is_none_or(|block| block == q) {
                    if forks[q].is_some_and(|other| other != h) {
                        return true;
                    }
                    forks[q] = Some(h);
                }
            }
        }
        false
    }

    pub fn win3(&mut self, board: &Board, side: u8) -> bool {
        if let Some(&result) = self.win3.get(&(*board, side)) {
            return result;
        }
        let value = self.calculate_win3(board, side);
        if self.win3.len() >= 4096 {
            self.win3.clear();
        }
        self.win3.insert((*board, side), value);
        value
    }

    pub fn played_win3(&mut self, board: &Board, side: u8, q: usize) -> Result<bool> {
        let mut after = *board;
        let won = play(&mut after, q, side)?.is_some_and(|r| r != "draw");
        Ok(won || (self.holes(&after, 3 - side).is_empty() && self.holes(&after, side).len() >= 2))
    }

    pub fn danger(&mut self, board: &Board, side: u8, q: usize) -> Result<bool> {
        let mut after = *board;
        Ok(play(&mut after, q, side)?.is_none() && self.win3(&after, 3 - side))
    }

    pub fn escapes(&mut self, board: &Board, side: u8) -> Result<usize> {
        let mut count = 0;
        for (q, &cell) in board.iter().enumerate() {
            if cell == 0 && !self.danger(board, side, q)? {
                count += 1;
            }
        }
        Ok(count)
    }

    pub fn mandatory(&mut self, board: &Board, side: u8, q: usize) -> Result<()> {
        require(q < AREA && board[q] == 0, "illegal replay")?;
        let own = self.holes(board, side);
        if own.is_empty() {
            let other = self.holes(board, 3 - side);
            require(other.len() != 1 || other[0] == q, "missed unique block")
        } else {
            require(own.contains(&q), "missed immediate win")
        }
    }

    pub fn proves(&mut self, board: &Board, side: u8, q: usize, bound: usize) -> Result<bool> {
        let mut after = *board;
        match play(&mut after, q, side)? {
            Some("draw") => return Ok(false),
            Some(_) => return Ok(true),
            None => (),
        }
        let defender = 3 - side;
        if bound == 1 || !self.holes(&after, defender).is_empty() {
            return Ok(false);
        }
        let targets = self.holes(&after, side);
        if targets.len() >= 2 {
            return Ok(true);
        }
        if bound == 3 {
            return Ok(false);
        }
        let replies = if targets.is_empty() {
            (0..AREA).filter(|&q| after[q] == 0).collect()
        } else {
            targets.to_vec()
        };
        for reply in replies {
            let mut child = after;
            if play(&mut child, reply, defender)?.is_some_and(|r| r != "draw")
                || !self.win3(&child, side)
            {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

pub struct Probe {
    pub us: u64,
    pub nodes: u64,
    pub proof: Option<(usize, usize)>,
}

pub fn probe(text: &str) -> Result<Option<Probe>> {
    if text == "-" {
        return Ok(None);
    }
    let [us, nodes, stop, move_position, plies]: [_; 5] = text
        .split(':')
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| "invalid probe fields")?;
    let proof = if stop == "proof" {
        let plies: usize = plies.parse()?;
        require(
            (1..=24).contains(&plies) && plies % 2 == 1,
            "bad proof fields",
        )?;
        Some((move_position.parse()?, plies))
    } else {
        require(move_position == "-" && plies == "-", "claim without proof")?;
        None
    };
    Ok(Some(Probe {
        us: us.parse()?,
        nodes: nodes.parse()?,
        proof,
    }))
}

pub fn defense(text: &str) -> Result<Vec<(usize, Probe)>> {
    text.split(';')
        .filter(|entry| !entry.is_empty())
        .map(|entry| {
            let (q, data) = entry.split_once('@').ok_or("invalid defense probe")?;
            Ok((q.parse()?, probe(data)?.ok_or("missing defense probe")?))
        })
        .collect()
}

pub fn directory_names(path: &Path) -> Result<BTreeSet<String>> {
    Ok(fs::read_dir(path)?
        .map(|entry| entry.map(|entry| entry.file_name().to_string_lossy().into_owned()))
        .collect::<io::Result<_>>()?)
}

pub fn verify_manifest(path: &Path, files: &[&str]) -> Result<()> {
    let expected: BTreeSet<_> = files.iter().copied().collect();
    require(
        directory_names(path)?
            == expected
                .iter()
                .copied()
                .chain(["manifest.sha256"])
                .map(str::to_owned)
                .collect(),
        "artifact membership",
    )?;
    let manifest = fs::read_to_string(path.join("manifest.sha256"))?;
    let mut checked = BTreeSet::new();
    for line in manifest.lines() {
        let fields: [_; 2] = line
            .split_whitespace()
            .collect::<Vec<_>>()
            .try_into()
            .map_err(|_| "invalid manifest line")?;
        let [hash, name] = fields;
        require(
            expected.contains(name) && checked.insert(name),
            "manifest entry",
        )?;
        require(
            file_sha(&path.join(name))? == hash,
            format!("manifest mismatch {name}"),
        )?;
    }
    require(checked == expected, "manifest completeness")
}
