use crate::board::{Board, DIRS, MIN_SIZE, MAX_SIZE, N, Side, index_for};
#[allow(unused_imports)] // Fixed-size diagnostic examples include this module.
use crate::board::{AREA, index};
const MAX_AREA: usize = MAX_SIZE * MAX_SIZE;
use std::{sync::{Mutex, OnceLock, atomic::{AtomicBool, Ordering}}, time::{Duration, Instant}};

const WIN: i32 = 10_000_000;
const INF: i32 = 20_000_000;
const MATE_THRESHOLD: i32 = WIN - 100;
const TT_SIZE: usize = 1 << 16;
/// Maximum supported strategic search depth in half-moves.
pub const MAX_DEPTH: u8 = 20;
/// Suggested starting depth for callers that expose a depth setting.
pub const DEFAULT_DEPTH: u8 = 12;
/// Search time budget in milliseconds, shared by all stages of a turn.
pub const BUDGET_MS: u64 = 3_000;
const ROOT_WIDTH: usize = 16;
// Use the first iterations to establish move ordering before scouting root
// alternatives. Deeper nodes can spend less work on quiet fork replies.
const SHALLOW_PLIES: u8 = 6;
const ASPIRATION_MARGIN: i32 = 800;
// Shared turn clock: tactical stages never restart the full budget.
/// Maximum number of half-moves examined in the main tactical proof searches.
pub const TACTICAL_MAX_PLY: u8 = 24;
const Q_DEPTH: u8 = 6;
// Aim to finish deepening at 80% of the budget. A depth already in progress can
// still use the rest of the turn if its cost was underestimated.
const SOFT_MS: u64 = BUDGET_MS * 4 / 5;
const VCF_MS: u64 = 140;
const VCT_MS: u64 = 240;
const DEFENSE_MS: u64 = 160;
const MAX_SEARCH_PLY: usize = MAX_DEPTH as usize + Q_DEPTH as usize + 2;

/// The search stage that selected the move.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchKind {
    /// An opening move, a win in one, or a unique block.
    Immediate,
    /// A win proven by a sequence of forcing fours (VCF).
    Vcf,
    /// A win proven by threat search allowing fours and threes (VCT).
    Vct,
    /// A move chosen by strategic search or its ranked fallback.
    Strategic,
}
impl SearchKind {
    /// Returns a short display label for this stage.
    pub fn label(self) -> &'static str {
        match self { Self::Immediate => "Win/block", Self::Vcf => "VCF", Self::Vct => "VCT", Self::Strategic => "PVS" }
    }
}

/// A suggested move with statistics from the search that selected it.
#[derive(Debug, Clone, Copy)]
pub struct SearchResult {
    /// Zero-based row-major index of the suggested move.
    pub pos: usize,
    /// Deepest completed strategic iteration in half-moves. Zero means no
    /// strategic iteration completed.
    pub depth: u8,
    /// Strategic nodes visited, including quiescence nodes.
    pub nodes: u64,
    /// Wall-clock search time in milliseconds.
    pub elapsed_ms: u64,
    /// The stage that selected the move.
    pub kind: SearchKind,
    /// Nodes visited by the tactical proof and defense searches.
    pub tactical_nodes: u64,
    /// Strategic nodes visited during quiescence search, also counted in
    /// [`SearchResult::nodes`].
    pub qnodes: u64,
    /// Proven win length in half-moves, counting the suggested move as one.
    /// `None` means that the result carries no proof of a win.
    pub proven_plies: Option<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Candidate { p: usize, rank: i32, forcing: bool, critical: bool }

impl Candidate {
    fn immediate(p: usize, attack: bool) -> Self {
        Self {
            p,
            rank: if attack { 1_000_000 } else { 900_000 },
            forcing: attack,
            critical: true,
        }
    }

    fn compare(a: &Self, b: &Self) -> std::cmp::Ordering {
        b.rank.cmp(&a.rank).then(a.p.cmp(&b.p))
    }

    fn sort(moves: &mut [Self], preferred: Option<usize>) {
        moves.sort_unstable_by(Self::compare);
        if let Some(q) = preferred {
            if let Some(i) = moves.iter().position(|m| m.p == q) { moves.swap(0, i); }
        }
    }
}

// The eight neighbours of a virtual move are encoded as eight 2-bit cells.
// 0 = empty, 1 = X, 2 = O, 3 = board boundary. Cache both players' patterns.
#[derive(Clone, Copy, Debug, Default)]
struct Pattern { base: u16, fours: u8, three: bool, win: bool }
// Each player's half-word holds four independent sums. Across four directions,
// base <= 4*5*75, fours <= 4*8, and each flag count <= 4. No sum can carry
// into an adjacent field (or the other player's half-word).
const FOUR_SHIFT: u32 = 16;
const THREE_SHIFT: u32 = 24;
const WIN_SHIFT: u32 = 28;
impl Pattern {
    fn pack(self) -> u32 {
        u32::from(self.base)
            | (u32::from(self.fours) << FOUR_SHIFT)
            | (u32::from(self.three) << THREE_SHIFT)
            | (u32::from(self.win) << WIN_SHIFT)
    }
}
fn pattern(code: usize, own: u8) -> Pattern {
    let mut line = [0u8; 9];
    for (i, v) in line.iter_mut().enumerate() {
        *v = if i == 4 { own } else {
            ((code >> (2 * if i < 4 { i } else { i - 1 })) & 3) as u8
        };
    }
    let mut out = Pattern::default();
    let mut winning = 0u16;
    for start in 0..=4 {
        let mut stones = 0;
        let mut hole = 0;
        let mut blocked = false;
        for (i, &v) in line[start..start+5].iter().enumerate() {
            if v == own { stones += 1; }
            else if v == 0 { hole = start+i; }
            else { blocked = true; break; }
        }
        if blocked { continue; }
        match stones {
            5 => { out.win = true; return out; }
            4 => winning |= 1 << hole,
            3 => out.base += 75,
            2 => out.base += 8,
            _ => {},
        }
    }
    out.fours = winning.count_ones() as u8;
    for w in line.windows(6) {
        if w[0] == 0 && w[5] == 0 && w[1..5].contains(&0)
            && w[1..5].iter().filter(|&&v| v == own).count() == 3 {
            out.three = true; break;
        }
    }
    out
}
fn patterns() -> &'static [u64] {
    static TABLE: OnceLock<Vec<u64>> = OnceLock::new();
    TABLE.get_or_init(|| (0..(1 << 16)).map(|i| {
        let x = pattern(i, 1).pack();
        let o = pattern(i, 2).pack();
        u64::from(x) | (u64::from(o) << 32)
    }).collect())
}
#[derive(Default, Clone, Copy)]
struct Threat { base: i32, fours: i32, threes: i32, win: bool }
impl Threat {
    fn unpack(sum: u32) -> Self {
        Self {
            base: (sum & 0xffff) as i32,
            fours: ((sum >> FOUR_SHIFT) & 0xff) as i32,
            threes: ((sum >> THREE_SHIFT) & 0xf) as i32,
            win: sum >> WIN_SHIFT != 0,
        }
    }
    fn score(self) -> i32 {
        if self.win { return 1_000_000; }
        self.base + self.fours * 18_000 + self.threes * 2_700
            + if self.fours >= 2 { 100_000 } else { 0 }
            + if self.fours >= 1 && self.threes >= 1 { 25_000 } else { 0 }
            + if self.threes >= 2 { 16_000 } else { 0 }
    }
    fn forcing(self) -> bool { self.win || self.fours > 0 }
    fn critical(self) -> bool { self.forcing() || self.threes >= 2 }
}
#[derive(Clone, Copy, Default)]
struct LineRef { id: usize, offset: usize }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct CellMask([u64; MAX_AREA.div_ceil(64)]);

impl CellMask {
    fn insert(&mut self, q: usize) {
        self.0[q / 64] |= 1 << (q % 64);
    }

    fn contains(&self, q: usize) -> bool {
        self.0[q / 64] & (1 << (q % 64)) != 0
    }

    fn remove(&mut self, q: usize) {
        self.0[q / 64] &= !(1 << (q % 64));
    }

    fn intersection(mut self, other: Self) -> Self {
        for (word, mask) in self.0.iter_mut().zip(other.0) { *word &= mask; }
        self
    }

    fn merge(&mut self, other: Self) {
        for (word, mask) in self.0.iter_mut().zip(other.0) { *word |= mask; }
    }

    fn indices(self) -> impl Iterator<Item = usize> {
        self.0.into_iter().enumerate().flat_map(|(word, mut bits)| {
            std::iter::from_fn(move || {
                if bits == 0 { return None; }
                let cell = word * 64 + bits.trailing_zeros() as usize;
                bits &= bits - 1;
                Some(cell)
            })
        })
    }
}

// Rows, columns and both sets of diagonals fit in a single line mask.
const _: () = assert!(6 * MAX_SIZE - 2 <= u128::BITS as usize);

fn line_ids(mut mask: u128) -> impl Iterator<Item = usize> {
    std::iter::from_fn(move || {
        if mask == 0 { return None; }
        let id = mask.trailing_zeros() as usize;
        mask &= mask - 1;
        Some(id)
    })
}

// Packed line masks use one bit at the low end of each two-bit cell.
fn line_cells(line: &[usize], mut mask: u64) -> impl Iterator<Item = usize> {
    std::iter::from_fn(move || {
        if mask == 0 { return None; }
        let offset = (mask.trailing_zeros() / 2) as usize;
        mask &= mask - 1;
        Some(line[offset])
    })
}

// Geometry and lookup tables are constructed once and reused between turns.
struct Lines {
    cells: Vec<Vec<usize>>,
    by_cell: Vec<[LineRef; 4]>,
    neighbors: Vec<CellMask>,
    center_bonus: Vec<i32>,
}
impl Lines {
    fn new(size: usize) -> Self {
        let index = |r, c| index_for(size, r, c);
        let area = size * size;
        let mut out = Self {
            cells: Vec::new(),
            by_cell: vec![[LineRef::default(); 4]; area],
            neighbors: vec![CellMask::default(); area],
            center_bonus: Vec::with_capacity(area),
        };
        for (dir, (dr, dc)) in DIRS.into_iter().enumerate() {
            for p in 0..area {
                let (r, c) = ((p/size) as isize, (p%size) as isize);
                if index(r-dr, c-dc).is_some() { continue; }
                let mut line = Vec::new();
                let (mut rr, mut cc) = (r,c);
                while let Some(q) = index(rr, cc) {
                    out.by_cell[q][dir] = LineRef { id: out.cells.len(), offset: line.len() };
                    line.push(q); rr += dr; cc += dc;
                }
                out.cells.push(line);
            }
        }
        for p in 0..area {
            let (r,c) = ((p/size) as isize, (p%size) as isize);
            // Manhattan distance to the nearest central cell (four on even boards).
            let edge = |k: usize| k.min(size - 1 - k);
            out.center_bonus.push((edge(p / size) + edge(p % size)) as i32);
            for dr in -2..=2 { for dc in -2..=2 {
                if dr == 0 && dc == 0 { continue; }
                if let Some(q) = index(r+dr,c+dc) { out.neighbors[p].insert(q); }
            }}
        }
        out
    }
}
fn geometry_for(size: usize) -> &'static Lines {
    const SIZES: usize = MAX_SIZE - MIN_SIZE + 1;
    static GEOMETRY: [OnceLock<Lines>; SIZES] = [const { OnceLock::new() }; SIZES];
    GEOMETRY[size - MIN_SIZE].get_or_init(|| Lines::new(size))
}
#[allow(dead_code)] // Fixed-size replay and profiling examples.
fn geometry() -> &'static Lines { geometry_for(N) }
// Packed line with four boundary cells on both sides.
const _: () = assert!(2 * (MAX_SIZE + 8) <= u64::BITS as usize);
fn pack_line(b: &Board, cells: &[usize]) -> u64 {
    let mut bits = 0xff | (0xffu64 << (2 * (cells.len()+4)));
    for (i, &p) in cells.iter().enumerate() {
        bits |= u64::from(b.cells[p]) << (2*(i+4));
    }
    bits
}
const EVEN: u64 = 0x5555_5555_5555_5555;
// Two bits per cell after stripping the four boundary cells. Holes identify
// winning cells. Seeds identify starts of unblocked windows with >= 3 stones.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct LineTactics {
    holes: [u64; 2],
    seeds: [u64; 2],
}
fn side_tactics(own:u64,blocked:u64,empty:u64)->(u64,u64){
    let (a,b,c,d,e)=(own,own>>2,own>>4,own>>6,own>>8);
    let holes=(empty & b & c & d & e)
        | ((a & (empty>>2) & c & d & e)<<2)
        | ((a & b & (empty>>4) & d & e)<<4)
        | ((a & b & c & (empty>>6) & e)<<6)
        | ((a & b & c & d & (empty>>8))<<8);
    let good=!(blocked | (blocked>>2) | (blocked>>4) | (blocked>>6) | (blocked>>8));
    let triple=(a & b & (c|d|e)) | (a & c & (d|e)) | (a & d & e)
        | (b & c & (d|e)) | (b & d & e) | (c & d & e);
    (holes >> 8, (good & triple) >> 8)
}
fn line_tactics(bits:u64)->LineTactics{
    let x=bits & EVEN;let o=(bits>>1)&EVEN;
    let empty=!(x|o)&EVEN;
    let (hx,sx)=side_tactics(x & !o,o,empty);
    let (ho,so)=side_tactics(o & !x,x,empty);
    LineTactics{holes:[hx,ho],seeds:[sx,so]}
}
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
struct TacticalLines { wins: [u128; 2], seeds: [u128; 2] }

#[derive(Debug, PartialEq, Eq)]
enum WinningHoles {
    None,
    One(usize),
    Multiple,
}

impl TacticalLines {
    fn update(&mut self, id: usize, old: LineTactics, new: LineTactics) {
        let bit = 1u128 << id;
        for side in 0..2 {
            if (new.holes[side] != 0) != (old.holes[side] != 0) { self.wins[side] ^= bit; }
            if (new.seeds[side] != 0) != (old.seeds[side] != 0) { self.seeds[side] ^= bit; }
        }
    }
}
fn line_score(b: &Board, cells: &[usize]) -> i32 {
    if cells.len() < 5 { return 0; }
    let mut line = [3u8; MAX_SIZE+2];
    for (i, &p) in cells.iter().enumerate() { line[i+1] = b.cells[p]; }
    let line = &line[..cells.len()+2];
    let mut score = 0;
    let mut i = 1;
    while i+1 < line.len() {
        let v = line[i];
        if v == 0 { i += 1; continue; }
        let start = i;
        while i+1 < line.len() && line[i] == v { i += 1; }
        let len = i-start;
        let ends = (line[start-1] == 0) as usize + (line[i] == 0) as usize;
        let value = match (len, ends) {
            (5.., _) => 400_000, (4,2) => 80_000, (4,1) => 13_000,
            (3,2) => 2_200, (3,1) => 180, (2,2) => 90, (2,1) => 15,
            (1,2) => 5, (1,1) => 2, _ => 0,
        };
        score += if v == 1 { value } else { -value };
    }
    // Broken fours and open broken threes (do not count straight ones twice).
    for w in line.windows(5) {
        if w[0] == 0 || w[4] == 0 || w[0] != w[4] || w[0] == 3 { continue; }
        let v = w[0];
        if w.iter().filter(|&&x| x == v).count() == 4 && w.contains(&0) {
            score += if v == 1 { 13_000 } else { -13_000 };
        }
    }
    for w in line.windows(6) {
        if w[0] != 0 || w[5] != 0 || w[1] == 0 || w[1] != w[4] { continue; }
        let v = w[1];
        if v != 3 && w[1..5].iter().filter(|&&x| x == v).count() == 3 && w[1..5].contains(&0) {
            score += if v == 1 { 2_200 } else { -2_200 };
        }
    }
    score
}

// Undo restores the previous four line scores without rescanning them.
struct Undo {
    pos: usize, scores: [i32; 4], tactics: [LineTactics;4],
    total: i32, active: TacticalLines, nearby: CellMask,
}
#[derive(Clone, Copy, Default)]
struct CachedLine {
    packed: u64,
    score: i32,
    tactics: LineTactics,
}
struct Position<'a> {
    b: Board, lines: &'a Lines, patterns: &'static [u64],
    scores: Vec<i32>, total: i32, packed: Vec<u64>, tactics: Vec<LineTactics>,
    active: TacticalLines, nearby: CellMask, empty: CellMask, history: Vec<Undo>,
    // Packed cells include both boundaries and determine both the score and the tactics.
    // Entries survive undo and can be reused in sibling variations of this turn.
    line_cache: Vec<CachedLine>,
}
const LINE_CACHE_BITS: u32 = 12;
fn side_idx(side: Side) -> usize { side as usize - 1 }
impl<'a> Position<'a> {
    fn new(b: &Board, lines: &'a Lines) -> Self {
        let scores: Vec<_> = lines.cells.iter().map(|l| line_score(b,l)).collect();
        let total = scores.iter().sum();
        let packed: Vec<_> = lines.cells.iter().map(|l| pack_line(b,l)).collect();
        let tactics:Vec<_>=packed.iter().copied().map(line_tactics).collect();
        let mut active = TacticalLines::default();
        for (id, &line) in tactics.iter().enumerate() {
            active.update(id, LineTactics::default(), line);
        }
        let mut nearby = CellMask::default();
        let mut empty = CellMask::default();
        for p in 0..b.area() {
            if b.empty(p) { empty.insert(p); } else { nearby.merge(lines.neighbors[p]); }
        }
        Self { b: b.clone(), lines, patterns: patterns(), scores, total, packed, tactics, active, nearby, empty,
            history: Vec::with_capacity(MAX_SEARCH_PLY.max(TACTICAL_MAX_PLY as usize + 2)),
            line_cache: vec![CachedLine::default(); 1 << LINE_CACHE_BITS] }
    }
    fn rescore(&mut self, p: usize) {
        for r in self.lines.by_cell[p] {
            let shift = 2*(r.offset+4);
            self.packed[r.id] = (self.packed[r.id] & !(3u64 << shift)) | (u64::from(self.b.cells[p]) << shift);
            let packed = self.packed[r.id];
            let slot = (packed.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> (64 - LINE_CACHE_BITS)) as usize;
            let entry = &mut self.line_cache[slot];
            if entry.packed != packed {
                *entry = CachedLine {
                    packed,
                    score: line_score(&self.b, &self.lines.cells[r.id]),
                    tactics: line_tactics(packed),
                };
            }
            let value = entry.score;
            self.total += value-self.scores[r.id]; self.scores[r.id] = value;
            self.active.update(r.id, self.tactics[r.id], entry.tactics);
            self.tactics[r.id] = entry.tactics;
        }
    }
    fn play(&mut self, p: usize, side: Side) {
        assert!(self.b.put(p,side));
        let refs = self.lines.by_cell[p];
        self.history.push(Undo {
            pos: p, scores: refs.map(|r| self.scores[r.id]),
            tactics:refs.map(|r|self.tactics[r.id]),total:self.total,
            active: self.active, nearby: self.nearby,
        });
        // Restore the union on undo, including overlapping neighborhoods.
        self.nearby.merge(self.lines.neighbors[p]);
        self.empty.remove(p);
        self.rescore(p);
    }
    fn undo(&mut self, p: usize) {
        let old = self.history.pop().expect("search undo must follow play");
        assert_eq!(old.pos,p);
        self.b.remove(p);
        self.nearby = old.nearby;
        self.empty.insert(p);
        for (i,r) in self.lines.by_cell[p].into_iter().enumerate() {
            self.packed[r.id] &= !(3u64 << (2*(r.offset+4)));
            self.scores[r.id] = old.scores[i];
            self.tactics[r.id]=old.tactics[i];
        }
        self.total = old.total;
        self.active = old.active;
    }
    fn nearby_moves(&self) -> impl Iterator<Item = usize> {
        self.nearby.intersection(self.empty).indices()
    }
    fn eval(&self, side: Side) -> i32 {
        (if side == Side::X { self.total } else { -self.total }).clamp(-WIN/2, WIN/2)
    }
    fn has_win(&self, side: Side) -> bool { self.active.wins[side_idx(side)] != 0 }
    fn threats(&self, p: usize) -> [Threat; 2] {
        let mut sum = 0u64;
        for r in self.lines.by_cell[p] {
            let window = self.packed[r.id] >> (2*r.offset);
            // Drop the centre's two bits, leaving exactly eight cells.
            let code = ((window & 0xff) | ((window >> 2) & 0xff00)) as usize;
            sum += self.patterns[code];
        }
        [Threat::unpack(sum as u32), Threat::unpack((sum >> 32) as u32)]
    }
    // Crossings may supply the same winning cell from multiple directions.
    fn line_holes(&self, side: Side) -> impl Iterator<Item = usize> {
        let i = side_idx(side);
        line_ids(self.active.wins[i]).flat_map(move |id| {
            line_cells(&self.lines.cells[id], self.tactics[id].holes[i])
        })
    }
    // A forced response needs only the first two distinct cells, in any order.
    fn winning_holes(&self, side: Side) -> WinningHoles {
        let mut holes = self.line_holes(side);
        let Some(first) = holes.next() else { return WinningHoles::None; };
        if holes.any(|q| q != first) { WinningHoles::Multiple } else { WinningHoles::One(first) }
    }
    fn winning_moves(&self, side: Side) -> Vec<usize> {
        let mut cells = CellMask::default();
        for q in self.line_holes(side) { cells.insert(q); }
        cells.indices().collect()
    }
    // Expand only the five-cell windows that can make a four. With at least
    // three stones in five, each remaining empty is within two of a stone.
    fn seed_cells<const S: usize>(&self, sides: [Side; S]) -> impl Iterator<Item = usize> {
        let indices = sides.map(side_idx);
        let lines = indices.iter().fold(0, |mask, &i| mask | self.active.seeds[i]);
        let mut cells = CellMask::default();
        for id in line_ids(lines) {
            let starts = indices.iter().fold(0, |mask, &i| mask | self.tactics[id].seeds[i]);
            let pairs = starts | (starts << 2);
            let span = pairs | (pairs << 4) | (starts << 8);
            let packed = self.packed[id] >> 8;
            let empty = span & !(packed | (packed >> 1));
            for q in line_cells(&self.lines.cells[id], empty) { cells.insert(q); }
        }
        cells.indices()
    }
    fn can_make_four(&self,side:Side)->bool{self.active.seeds[side_idx(side)] != 0}
    fn rank(&self,p:usize,a:Threat,d:Threat)->Candidate{
        let (attack,defense)=(a.score(),d.score());
        Candidate{p,rank:attack.max(defense)*2+attack+defense+self.lines.center_bonus[p],
            forcing:a.forcing(),critical:a.critical()||d.critical()}
    }
    fn ordered(&self,side:Side,limit:usize,preferred:Option<usize>)->Vec<Candidate>{
        let mut moves=self.selected(side,limit);
        // Immediate moves retain board order and ignore the ordering hint.
        if self.has_win(side)||self.has_win(side.other()){return moves;}
        Candidate::sort(&mut moves, preferred);
        moves
    }
    // Select the same width-limited set without sorting it: search applies its
    // own history/killer ordering immediately afterward.
    fn selected(&self,side:Side,limit:usize)->Vec<Candidate>{
        if self.b.count()==0{return vec![Candidate{p:self.b.center(),rank:0,forcing:false,critical:false}];}
        // Immediate moves supersede the width limit and ordering hints. The
        // line masks already identify every such square in board-index order.
        for player in [side, side.other()] {
            if self.has_win(player) {
                return self.winning_moves(player).into_iter()
                    .map(|p| Candidate::immediate(p, player == side)).collect();
            }
        }
        let mut critical = Vec::new();
        let mut quiet = Vec::with_capacity(self.b.area());
        for p in self.nearby_moves() {
            let t = self.threats(p);
            let m = self.rank(p, t[side_idx(side)], t[side_idx(side.other())]);
            if m.critical { critical.push(m); } else { quiet.push(m); }
        }
        // Width is soft: retain all immediate four/double-three attacks and defenses.
        let keep = limit.saturating_sub(critical.len());
        if keep == 0 { return critical; }
        if quiet.len() > keep {
            quiet.select_nth_unstable_by(keep, Candidate::compare);
            quiet.truncate(keep);
        }
        quiet.extend(critical);
        quiet
    }
    // Called after ruling out immediate wins and blocks. None means we can
    // create two distinct winning holes and win in three plies.
    fn q_candidates(&self,side:Side)->Option<(Vec<Candidate>,Vec<usize>)>{
        let mut moves=Vec::new();let mut builders=Vec::new();
        let own=side_idx(side);let opp=side_idx(side.other());
        for q in self.seed_cells([side, side.other()]) {
            let t=self.threats(q);let a=t[own];let d=t[opp];
            if a.fours>=2{return None;}
            if d.fours>=2{builders.push(q);}
            moves.push(self.rank(q,a,d));
        }
        // A fork's five-cell windows each have three stones and two empty
        // cells: the builder and one future winning hole. Both are already
        // in seed_cells. A quiet reply outside these windows cannot stop
        // even the first fork. Keep counter-fours anywhere on the board.
        moves.retain(|m| m.forcing || builders.first().is_some_and(|&first| {
            affects_builder_on(m.p, first, self.b.size())
        }));
        Some((moves,builders))
    }
    fn builders(&self,side:Side)->Vec<usize>{
        if !self.can_make_four(side){return Vec::new();}
        self.seed_cells([side])
            .filter(|&q|self.threats(q)[side_idx(side)].fours>=2).collect()
    }
    fn builder_survives(&self,side:Side,builders:&[usize])->bool{
        builders.iter().any(|&q|self.b.empty(q)&&self.threats(q)[side_idx(side)].fours>=2)
    }
}

/// Returns a shortlist of empty cell indices in engine priority order.
///
/// Immediate wins take precedence, followed by cells that block an immediate
/// opposing win. Otherwise, tactical and positional heuristics rank nearby
/// moves. `limit` is a soft cap because the shortlist retains critical moves.
pub fn candidates(b: &Board, side: Side, limit: usize) -> Vec<usize> {
    Position::new(b,geometry_for(b.size())).ordered(side,limit,None).into_iter().map(|m| m.p).collect()
}
/// Returns an immediate winning move or, failing that, the only cell that
/// blocks an opposing win in one.
///
/// Returns `None` when there is no such move, including when the opponent
/// threatens to win at two or more distinct cells and the current side has
/// no immediate win.
///
/// # Examples
///
/// ```
/// use caro_expert_core::{board::{Board, Side}, engine::forced};
///
/// let mut board = Board::with_size(9);
/// for col in 0..4 {
///     assert!(board.put(board.index(3, col).unwrap(), Side::X));
///     assert!(board.put(board.index(5, col * 2).unwrap(), Side::O));
/// }
/// assert_eq!(forced(&board, Side::X), board.index(3, 4));
/// assert_eq!(forced(&board, Side::O), board.index(3, 4));
/// ```
pub fn forced(b: &Board, s: Side) -> Option<usize> {
    let near = b.legal_nearby();
    if let Some(p) = near.iter().copied().find(|&p| b.would_win(p, s)) { return Some(p); }
    let mut blocks = near.into_iter().filter(|&p| b.would_win(p, s.other()));
    let p = blocks.next()?;
    if blocks.next().is_none() { Some(p) } else { None }
}

#[derive(Clone, Copy)]
enum Bound { Exact, Lower, Upper }
#[derive(Clone, Copy)]
struct Entry { hash: u64, tag: u8, depth: u8, score: i32, bound: Bound, best: usize }
fn tt_index(hash: u64, tag: u8) -> usize {
    (hash ^ (hash >> 32) ^ u64::from(tag).wrapping_mul(0x9e37_79b9)) as usize & (TT_SIZE-1)
}
// Mate distances are relative to the root; normalize them to the cached node.
fn pack_score(score: i32, ply: i32) -> i32 {
    if score >= MATE_THRESHOLD { score + ply }
    else if score <= -MATE_THRESHOLD { score - ply } else { score }
}
fn unpack_score(score: i32, ply: i32) -> i32 {
    if score >= MATE_THRESHOLD { score - ply }
    else if score <= -MATE_THRESHOLD { score + ply } else { score }
}
// Selective attacker, exhaustive defender. Missing proof is UNKNOWN.
// Every completed positive proof accounts for every legal defensive reply.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct Proof{pos:usize,plies:u8}
struct ProofSearch<'a>{deadline:Instant,cancel:&'a AtomicBool,nodes:u64,cap:u64,allow_three:bool}
impl ProofSearch<'_>{
    fn stopped(&self)->bool{self.nodes>=self.cap||self.cancel.load(Ordering::Relaxed)||Instant::now()>=self.deadline}
    fn tick(&mut self)->bool{if self.stopped(){return false;}self.nodes+=1;true}
    // A long forcing line can exhaust the node cap before we try a short
    // win on another square. Give the shallow pass its own node allowance,
    // sharing the deadline and cumulative node count with the deep pass.
    fn short_then_deep(&mut self, p: &mut Position<'_>, side: Side, depth: u8, short_nodes: u64) -> Option<Proof> {
        let full_cap = self.cap;
        self.cap = short_nodes.min(full_cap);
        let short = self.attack(p, side, 7);
        self.cap = full_cap;
        short.or_else(|| self.attack(p, side, depth))
    }
    fn attack(&mut self,p:&mut Position<'_>,side:Side,remaining:u8)->Option<Proof>{
        if remaining==0||!self.tick()||p.b.full(){return None;}
        if let Some(pos)=p.line_holes(side).min(){return Some(Proof{pos,plies:1});}
        if remaining<3{return None;}
        let blocks=p.winning_holes(side.other());
        if blocks == WinningHoles::Multiple { return None; }
        if !self.allow_three&&!p.can_make_four(side){return None;}
        let attack_threes = self.allow_three && remaining >= 5;
        let own = side_idx(side);
        let mut moves = Vec::new();
        let mut consider = |q| {
            let threat = p.threats(q)[own];
            if threat.fours > 0 || (attack_threes && threat.threes > 0) {
                moves.push((q, threat));
            }
        };
        if let WinningHoles::One(block) = blocks {
            consider(block);
        } else if attack_threes {
            p.nearby_moves().for_each(consider);
        } else {
            p.seed_cells([side]).for_each(consider);
        }
        moves.sort_unstable_by(|(a,t),(b,u)|u.score().cmp(&t.score()).then(a.cmp(b)));
        for (q,t) in moves{
            if let Some(proof)=self.prove_move(p,side,q,t,remaining){return Some(proof);}
            if self.stopped(){break;}
        }
        None
    }
    fn prove_move(&mut self,p:&mut Position<'_>,side:Side,q:usize,t:Threat,remaining:u8)->Option<Proof>{
        if remaining==0||!self.tick()||!p.b.empty(q){return None;}
        if t.win{return Some(Proof{pos:q,plies:1});}
        if remaining<3{return None;}
        p.play(q,side);
        let result=self.after_attack(p,side,t,remaining);
        p.undo(q);
        result.map(|plies|Proof{pos:q,plies})
    }
    fn after_attack(&mut self,p:&mut Position<'_>,side:Side,t:Threat,remaining:u8)->Option<u8>{
        if self.stopped(){return None;}
        let defender=side.other();
        if p.has_win(defender)||p.b.full(){return None;}
        let holes=p.winning_holes(side);
        if holes == WinningHoles::Multiple { return Some(3); }
        if let WinningHoles::One(block) = holes {
            p.play(block,defender);
            let child=self.attack(p,side,remaining-2);
            p.undo(block);
            return child.map(|proof|proof.plies+2);
        }
        if !self.allow_three||t.threes==0||remaining<5{return None;}
        let builders=p.builders(side);
        if builders.is_empty(){return None;}
        // This is a real AND node; enumerate every empty cell including remote
        // counter-fours. No local-defense assumption for three threats.
        let mut replies:Vec<_>=p.ordered(defender,p.b.area(),None).into_iter().map(|m|m.p).collect();
        replies.extend((0..p.b.area()).filter(|&r|p.b.empty(r)&&!p.nearby.contains(r)));
        if replies.len()!=p.b.area()-p.b.count(){return None;}
        let mut worst=0u8;
        for reply in replies{
            if !self.tick(){return None;}
            p.play(reply,defender);
            let child=if p.has_win(side){Some(1)}
                else if !p.has_win(defender)&&p.builder_survives(side,&builders){Some(3)}
                else{self.attack(p,side,remaining-2).map(|proof|proof.plies)};
            p.undo(reply);
            worst=worst.max(child?+2);
        }
        (worst>0&&!self.stopped()).then_some(worst)
    }
}
#[allow(dead_code)] // Fixed-size qsearch diagnostics.
fn affects_builder(q:usize,builder:usize)->bool{affects_builder_on(q,builder,N)}
fn affects_builder_on(q:usize,builder:usize,size:usize)->bool{
    let dr=(q/size).abs_diff(builder/size);let dc=(q%size).abs_diff(builder%size);
    dr.max(dc)<=4&&(dr==0||dc==0||dr==dc)
}
// Reuse exactly one bounded allocation across sequential turns. Cross-turn
// entries are ordering hints only: their depth is reset to zero, so no stale
// exact/lower/upper score is eligible for a cutoff in the next search.
static ORDER_CACHE:Mutex<Option<Vec<Option<Entry>>>>=Mutex::new(None);
fn reset_bound_depths(tt:&mut [Option<Entry>]){
    for e in tt.iter_mut().flatten(){e.depth=0;}
}
fn take_table(reuse:bool)->Vec<Option<Entry>>{
    if reuse{
        if let Ok(mut cache)=ORDER_CACHE.try_lock(){
            if let Some(mut tt)=cache.take(){reset_bound_depths(&mut tt);return tt;}
        }
    }
    vec![None;TT_SIZE]
}
fn return_table(tt:Vec<Option<Entry>>,reuse:bool){
    if reuse{if let Ok(mut cache)=ORDER_CACHE.try_lock(){*cache=Some(tt);}}
}
/// Drops the cached move ordering table if it can acquire the cache lock
/// immediately. Useful for running cold-cache benchmarks.
pub fn clear_order_cache(){
    if let Ok(mut cache)=ORDER_CACHE.try_lock(){*cache=None;}
}
fn lmr_allowed(quiet_node:bool,depth:u8,index:usize,m:Candidate,t:[Threat;2])->bool{
    quiet_node&&depth>=4&&index>=4&&!m.critical&&!m.forcing
        && t.iter().all(|t|!t.win&&t.fours==0&&t.threes==0)
}
// Fixed-size diagnostic examples still construct 225-cell search tables.
struct Search<'a, const CELLS: usize>{
    deadline:Instant,cancel:&'a AtomicBool,nodes:u64,qnodes:u64,
    tt:Vec<Option<Entry>>,killers:[[Option<usize>;2];MAX_SEARCH_PLY],
    history:[[i32;CELLS];2],countermoves:[[Option<usize>;CELLS];2],
}
impl<const CELLS: usize> Search<'_, CELLS>{
    fn stopped(&self)->bool{self.cancel.load(Ordering::Relaxed)||Instant::now()>=self.deadline}
    fn order(&self,list:&mut [Candidate],side:Side,ply:i32,preferred:Option<usize>,previous:Option<usize>){
        if list.len() < 2 { return; }
        let killers=self.killers.get(ply as usize).copied().unwrap_or([None;2]);
        let counter=previous.and_then(|q|self.countermoves[side_idx(side)][q]);
        // Each node owns its candidates. Calculate the priority once per move.
        for m in list.iter_mut() {
            m.rank += self.history[side_idx(side)][m.p];
            if !m.critical {
                if killers.contains(&Some(m.p)) { m.rank += 9000; }
                if counter == Some(m.p) { m.rank += 4000; }
            }
        }
        Candidate::sort(list, preferred);
    }
    fn remember(&mut self,side:Side,m:Candidate,ply:i32,depth:u8,previous:Option<usize>){
        if m.critical{return;}
        if let Some(q)=previous{self.countermoves[side_idx(side)][q]=Some(m.p);}
        let h=&mut self.history[side_idx(side)][m.p];
        *h=(*h+i32::from(depth).pow(2)*16).min(8000);
        if let Some(k)=self.killers.get_mut(ply as usize){if k[0]!=Some(m.p){k[1]=k[0];k[0]=Some(m.p);}}
    }
    // Check the clock and cancellation once at entry to each search node.
    // The caller always undoes its move before propagating an interruption.
    fn quiescence(&mut self,p:&mut Position<'_>,side:Side,left:u8,ply:i32,mut alpha:i32,beta:i32)->Option<i32>{
        self.nodes+=1;self.qnodes+=1;
        if self.stopped(){return None;}
        if p.b.full(){return Some(0);}
        if p.has_win(side){return Some(WIN-ply-1);}
        let blocks=p.winning_holes(side.other());
        if blocks == WinningHoles::Multiple { return Some(-WIN+ply+2); }
        if left==0{return Some(p.eval(side));}
        if let WinningHoles::One(q) = blocks {
            p.play(q,side);
            let v=self.quiescence(p,side.other(),left-1,ply+1,-beta,-alpha);
            p.undo(q);return v.map(|x|-x);
        }
        let own_seed=p.can_make_four(side);let opp_seed=p.can_make_four(side.other());
        if !own_seed&&!opp_seed{return Some(p.eval(side));}
        let Some((mut moves,builders))=p.q_candidates(side) else{return Some(WIN-ply-3);};
        let mut best;
        if !builders.is_empty(){
            best=if moves.len()<p.b.area()-p.b.count(){-WIN+ply+4}else{-INF};
        }else{
            best=p.eval(side);
            if best>=beta{return Some(best);}
            alpha=alpha.max(best);
        }
        self.order(&mut moves,side,ply,None,p.history.last().map(|u|u.pos));
        for m in moves{
            p.play(m.p,side);
            let v=if !builders.is_empty()&&!p.has_win(side)&&p.builder_survives(side.other(),&builders){
                Some(-WIN+ply+4)
            }else{self.quiescence(p,side.other(),left-1,ply+1,-beta,-alpha).map(|v|-v)};
            p.undo(m.p);
            best=best.max(v?);alpha=alpha.max(best);
            if alpha>=beta{break;}
        }
        Some(best)
    }

    // In the child's window, beta is the negated score to beat. Only a
    // result strictly inside the window needs a second, full-window search.
    fn scout(&mut self, p: &mut Position<'_>, side: Side, depth: u8, ply: i32,
             alpha: i32, beta: i32) -> Option<i32> {
        let score = self.negamax(p, side, depth, ply, beta - 1, beta)?;
        if alpha < score && score < beta {
            self.negamax(p, side, depth, ply, alpha, beta)
        } else {
            Some(score)
        }
    }

    fn negamax(&mut self,p:&mut Position<'_>,side:Side,depth:u8,ply:i32,mut alpha:i32,beta:i32)->Option<i32>{
        if depth==0{return self.quiescence(p,side,Q_DEPTH,ply,alpha,beta);}
        self.nodes+=1;
        if self.stopped(){return None;}
        if p.b.full(){return Some(0);}
        if p.has_win(side){return Some(WIN-ply-1);}
        let blocks = p.winning_holes(side.other());
        if blocks == WinningHoles::Multiple { return Some(-WIN+ply+2); }
        let original_alpha=alpha;let hash=p.b.hash;
        let width_class:u8=if ply<=1{0}else if ply<=3{1}else{2};
        let width=[ROOT_WIDTH,10,7][width_class as usize];
        let tag=(side as u8-1)|(width_class<<1);
        let slot=tt_index(hash,tag);
        let entry=self.tt[slot].filter(|e|e.hash==hash&&e.tag==tag);
        if let Some(e)=entry{if e.depth>=depth{
            let score=unpack_score(e.score,ply);
            match e.bound{Bound::Exact=>return Some(score),Bound::Lower if score>=beta=>return Some(score),
                Bound::Upper if score<=alpha=>return Some(score),_=>{}}
        }}
        let previous=p.history.last().map(|u|u.pos);
        let tactical = p.can_make_four(side) || p.can_make_four(side.other());
        let mut list = if let WinningHoles::One(q) = blocks {
            vec![Candidate::immediate(q, false)]
        } else if ply >= i32::from(SHALLOW_PLIES) && tactical {
            // A fork wins before any quiet alternative can help. When the
            // opponent has one, all viable replies are critical moves and
            // must be searched at full depth, including remote counter-fours.
            match p.q_candidates(side) {
                None => return Some(WIN - ply - 3),
                Some((moves, builders)) if !builders.is_empty() => moves,
                _ => p.selected(side, width),
            }
        } else {
            p.selected(side, width)
        };
        self.order(&mut list,side,ply,entry.map(|e|e.best),previous);
        if list.is_empty(){return Some(0);}
        let mut best=-INF;let mut best_p=list[0].p;
        // LMR is restricted to late quiet null-window moves. Never reduce
        // an immediate threat, a tactical candidate, or a three-building move.
        let quiet_node=depth>=4&&beta-alpha<=1&&!tactical;
        for (i,m) in list.into_iter().enumerate(){
            let reduced=quiet_node&&lmr_allowed(quiet_node,depth,i,m,p.threats(m.p));
            p.play(m.p,side);
            let child=if reduced{
                match self.negamax(p,side.other(),depth-2,ply+1,-alpha-1,-alpha){
                    Some(v) if -v>alpha=>self.negamax(p,side.other(),depth-1,ply+1,-beta,-alpha),
                    other=>other,
                }
            }else if i==0||beta-alpha<=1{
                self.negamax(p,side.other(),depth-1,ply+1,-beta,-alpha)
            }else{
                self.scout(p, side.other(), depth - 1, ply + 1, -beta, -alpha)
            };
            p.undo(m.p);
            let val=-child?;
            if val>best{best=val;best_p=m.p;}
            alpha=alpha.max(val);
            if alpha>=beta{self.remember(side,m,ply,depth,previous);break;}
        }
        let bound=if best<=original_alpha{Bound::Upper}else if best>=beta{Bound::Lower}else{Bound::Exact};
        if entry.is_none_or(|old|depth>=old.depth){
            self.tt[slot]=Some(Entry{hash,tag,depth,score:pack_score(best,ply),bound,best:best_p});
        }
        Some(best)
    }
    fn root_iteration(&mut self,p:&mut Position<'_>,side:Side,root:&[Candidate],depth:u8,mut alpha:i32,beta:i32)->Option<(i32,usize)>{
        let mut score=-INF;let mut winner=root.first()?.p;
        for (i, m) in root.iter().enumerate() {
            if self.stopped(){return None;}
            p.play(m.p,side);
            // The previous iteration's winner is first. Scout the other
            // moves at full depth and verify any improvement inside the window.
            let child = if i == 0 || depth <= SHALLOW_PLIES || beta - alpha <= 1 {
                self.negamax(p, side.other(), depth - 1, 1, -beta, -alpha)
            } else {
                self.scout(p, side.other(), depth - 1, 1, -beta, -alpha)
            };
            p.undo(m.p);
            let val=-child?;
            if val>score{score=val;winner=m.p;}
            alpha=alpha.max(val);
            if alpha>=beta{break;}
        }
        Some((score,winner))
    }
}

/// Searches synchronously for a move on a position where play can continue.
///
/// The search uses [`BUDGET_MS`] and allows strategic deepening up to
/// [`MAX_DEPTH`]. It can return a tactical move or a shallower result before
/// reaching that depth. The board is borrowed for reading.
///
/// Returns `None` for a full board or when cancellation is observed. To
/// request cancellation from another thread, set `cancel` to `true`. Check
/// [`Board::outcome`] after each played move before starting another search.
pub fn best_move(b:&Board,side:Side,cancel:&AtomicBool)->Option<SearchResult>{
    best_move_with_budget(b,side,cancel,Duration::from_millis(BUDGET_MS))
}
/// Searches as in [`best_move`] with a caller-supplied strategic depth cap.
///
/// `max_depth` is clamped to `1..=MAX_DEPTH`. Tactical checks still use their
/// own depth limits and share the usual turn budget. The returned
/// [`SearchResult::depth`] can be lower than the requested cap.
///
/// # Examples
///
/// ```
/// use caro_expert_core::{board::{Board, Side}, engine::best_move_with_depth};
/// use std::sync::atomic::{AtomicBool, Ordering};
///
/// let board = Board::default();
/// let cancel = AtomicBool::new(false);
/// let result = best_move_with_depth(&board, Side::X, &cancel, 6).unwrap();
/// assert!(board.empty(result.pos));
/// assert!(result.depth <= 6);
///
/// cancel.store(true, Ordering::Relaxed);
/// assert!(best_move_with_depth(&board, Side::X, &cancel, 6).is_none());
/// ```
pub fn best_move_with_depth(b:&Board,side:Side,cancel:&AtomicBool,max_depth:u8)->Option<SearchResult>{
    let mut limits=SearchLimits::new(Duration::from_millis(BUDGET_MS));
    limits.max_depth=max_depth.clamp(1,MAX_DEPTH);
    search_turn(b,side,cancel,limits,0,true,None)
}
#[derive(Clone, Copy)]
struct SearchLimits {
    start:Instant,
    budget:Duration,
    max_depth:u8,
}
impl SearchLimits {
    fn new(budget:Duration)->Self {
        Self {start:Instant::now(),budget,max_depth:MAX_DEPTH}
    }
}
pub(crate) fn best_move_with_budget(b:&Board,side:Side,cancel:&AtomicBool,budget:Duration)->Option<SearchResult>{
    search_turn(b,side,cancel,SearchLimits::new(budget),0,true,None)
}
/// Searches synchronously using up to two lanes with separate search tables
/// and a shared time budget and cancellation flag.
///
/// Use this to evaluate parallel search. With only one available CPU or if
/// the second thread cannot start, the search runs on the calling thread.
/// Result timing covers both lanes, while node counts describe the selected lane.
pub fn best_move_parallel(b:&Board,side:Side,cancel:&AtomicBool)->Option<SearchResult>{
    best_move_parallel_with_budget(b,side,cancel,Duration::from_millis(BUDGET_MS))
}
pub(crate) fn best_move_parallel_with_budget(b:&Board,side:Side,cancel:&AtomicBool,budget:Duration)->Option<SearchResult>{
    let limits=SearchLimits::new(budget);
    if cancel.load(Ordering::Relaxed){return None;}
    if std::thread::available_parallelism().map(|n|n.get()).unwrap_or(1)<2{
        return search_turn(b,side,cancel,limits,0,true,None);
    }
    std::thread::scope(|scope|{
        let secondary=std::thread::Builder::new().spawn_scoped(scope,||
            search_turn(b,side,cancel,limits,1,false,None)).ok();
        let primary=search_turn(b,side,cancel,limits,0,true,None);
        let other=secondary.and_then(|h|h.join().ok()).flatten();
        if cancel.load(Ordering::Relaxed){return None;}
        let mut selected=select_parallel(primary,other)?;
        // Counts are from the selected lane, elapsed time covers both lanes.
        selected.elapsed_ms=limits.start.elapsed().as_millis() as u64;
        Some(selected)
    })
}
fn select_parallel(a:Option<SearchResult>,b:Option<SearchResult>)->Option<SearchResult>{
    match (a,b){
        (None,b)=>b,(a,None)=>a,
        (Some(a),Some(b))=>{
            let better=match (a.proven_plies,b.proven_plies){
                (Some(x),Some(y))=>y<x,(None,Some(_))=>true,(Some(_),None)=>false,
                (None,None)=>b.depth>a.depth,
            };
            Some(if better{b}else{a})
        }
    }
}
// Opt-in turn-level diagnostics. No per-node logging or I/O on the UI path.
// A probe that returns None is UNKNOWN, even when its local search ends normally.
#[derive(Debug, Clone)]
pub(crate) struct ProbeTelemetry {
    pub elapsed_us:u128, pub nodes:u64, pub proof_pos:Option<usize>,
    pub proof_plies:Option<u8>, pub stop:&'static str,
}
impl ProbeTelemetry {
    fn capture(s:&ProofSearch<'_>,proof:Option<Proof>,started:Instant)->Self{
        let stop=if proof.is_some(){"proof"}else if s.cancel.load(Ordering::Relaxed){"cancel"}
            else if s.nodes>=s.cap{"node_cap"}else if Instant::now()>=s.deadline{"deadline"}else{"unknown"};
        Self{elapsed_us:started.elapsed().as_micros(),nodes:s.nodes,
            proof_pos:proof.map(|p|p.pos),proof_plies:proof.map(|p|p.plies),stop}
    }
}
#[derive(Debug, Default)]
pub(crate) struct TurnTelemetry {
    pub setup_us:u128, pub vcf:Option<ProbeTelemetry>, pub vct:Option<ProbeTelemetry>,
    pub defense_us:u128, pub defense:Vec<(usize,ProbeTelemetry)>,
    pub root_before:Vec<usize>, pub root_after:Vec<usize>,
    pub pvs_us:u128, pub attempted_depth:u8, pub aspiration_retries:u32,
    pub last_score:Option<i32>,
}
#[allow(dead_code)]
pub(crate) fn best_move_traced(b:&Board,side:Side,cancel:&AtomicBool,budget:Duration,trace:&mut TurnTelemetry)->Option<SearchResult>{
    *trace=TurnTelemetry::default();
    search_turn(b,side,cancel,SearchLimits::new(budget),0,true,Some(trace))
}
fn search_turn(b:&Board,side:Side,cancel:&AtomicBool,limits:SearchLimits,lane:u8,reuse:bool,mut trace:Option<&mut TurnTelemetry>)->Option<SearchResult>{
    let SearchLimits {start,budget,max_depth}=limits;
    let deadline=start+budget;let soft=start+budget.min(Duration::from_millis(SOFT_MS));
    if b.full()||cancel.load(Ordering::Relaxed){return None;}
    let shortcut=if b.count()==0{Some(b.center())}else{forced(b,side)};
    if let Some(pos)=shortcut{
        if let Some(t)=trace.as_deref_mut(){t.setup_us=start.elapsed().as_micros();}
        return (!cancel.load(Ordering::Relaxed)).then(||SearchResult{pos,depth:0,nodes:0,elapsed_ms:start.elapsed().as_millis() as u64,
            kind:SearchKind::Immediate,tactical_nodes:0,qnodes:0,proven_plies:b.would_win(pos,side).then_some(1)});
    }
    let mut pos=Position::new(b,geometry_for(b.size()));let mut root=pos.ordered(side,ROOT_WIDTH,None);
    let mut best=root.first()?.p;let mut tactical_nodes=0;
    if let Some(t)=trace.as_deref_mut(){t.root_before=root.iter().map(|m|m.p).collect();t.setup_us=start.elapsed().as_micros();}
    for (allow_three,ms,cap,kind) in [(false,VCF_MS,20_000,SearchKind::Vcf),(true,VCT_MS,34_000,SearchKind::Vct)]{
        if cancel.load(Ordering::Relaxed){return None;}
        if Instant::now()>=soft{break;}
        let stage_start=trace.as_ref().map(|_|Instant::now());
        let mut tactical=ProofSearch{deadline:soft.min(Instant::now()+Duration::from_millis(ms)),cancel,nodes:0,cap,allow_three};
        let proof = if allow_three {
            tactical.short_then_deep(&mut pos, side, TACTICAL_MAX_PLY, 4_000)
        } else {
            tactical.attack(&mut pos, side, TACTICAL_MAX_PLY)
        };
        tactical_nodes+=tactical.nodes;
        if let (Some(t),Some(at))=(trace.as_deref_mut(),stage_start){
            let measured=ProbeTelemetry::capture(&tactical,proof,at);
            if allow_three{t.vct=Some(measured);}else{t.vcf=Some(measured);}
        }
        if let Some(proof)=proof{
            return (!cancel.load(Ordering::Relaxed)).then(||SearchResult{pos:proof.pos,depth:0,nodes:0,
                elapsed_ms:start.elapsed().as_millis() as u64,kind,tactical_nodes,qnodes:0,proven_plies:Some(proof.plies)});
        }
    }
    if root.len()>1&&Instant::now()<soft{
        let defense_start=trace.as_ref().map(|_|Instant::now());
        let until=soft.min(Instant::now()+Duration::from_millis(DEFENSE_MS));let mut losing=[false;MAX_AREA];
        for m in &root{
            if Instant::now()>=until||cancel.load(Ordering::Relaxed){break;}
            let probe_start=trace.as_ref().map(|_|Instant::now());
            let mut probe=ProofSearch{deadline:until.min(Instant::now()+Duration::from_millis(20)),cancel,nodes:0,cap:3500,allow_three:true};
            pos.play(m.p,side);
            let proof=probe.short_then_deep(&mut pos, side.other(), 9, 1_000);
            losing[m.p]=proof.is_some();
            pos.undo(m.p);tactical_nodes+=probe.nodes;
            if let (Some(t),Some(at))=(trace.as_deref_mut(),probe_start){
                t.defense.push((m.p,ProbeTelemetry::capture(&probe,proof,at)));
            }
        }
        if root.iter().any(|m|!losing[m.p]){root.retain(|m|!losing[m.p]);best=root[0].p;}
        if let (Some(t),Some(at))=(trace.as_deref_mut(),defense_start){t.defense_us=at.elapsed().as_micros();}
    }
    if let Some(t)=trace.as_deref_mut(){t.root_after=root.iter().map(|m|m.p).collect();}
    let pvs_start=trace.as_ref().map(|_|Instant::now());
    let mut completed=0;
    let mut previous_score:Option<i32>=None;
    let mut stable_score = false;
    let mut previous_duration = None;
    let mut search=Search{deadline,cancel,nodes:0,qnodes:0,tt:take_table(reuse),
        killers:[[None;2];MAX_SEARCH_PLY],history:[[0;MAX_AREA];2],countermoves:[[None;MAX_AREA];2]};
    if root.len()>1{
        let remaining_moves = (b.area() - b.count()).min(MAX_DEPTH as usize) as u8;
        for depth in 1..=max_depth.min(remaining_moves){
            let iteration_start = Instant::now();
            if cancel.load(Ordering::Relaxed) || iteration_start >= soft { break; }
            if lane!=0&&depth==1{root.swap(0,1);}
            else if let Some(i)=root.iter().position(|m|m.p==best){root.swap(0,i);}
            // Alternating tactical scores often miss the same narrow window
            // at every depth. Resume aspiration once two iterations agree.
            let (lo, hi) = match previous_score {
                Some(score) if stable_score && score.abs() < MATE_THRESHOLD => {
                    (score - ASPIRATION_MARGIN, score + ASPIRATION_MARGIN)
                }
                _ => (-INF, INF),
            };
            if let Some(t)=trace.as_deref_mut(){t.attempted_depth=depth;}
            let Some(mut iteration)=search.root_iteration(&mut pos,side,&root,depth,lo,hi) else{break;};
            if (lo!=-INF||hi!=INF)&&(iteration.0<=lo||iteration.0>=hi){
                // Fail-low/high is not a completed exact aspiration iteration.
                // If the full re-search times out, retain the previous depth.
                if let Some(t)=trace.as_deref_mut(){t.aspiration_retries+=1;}
                let Some(full)=search.root_iteration(&mut pos,side,&root,depth,-INF,INF) else{break;};
                iteration=full;
            }
            stable_score = previous_score.is_some_and(|score| (score - iteration.0).abs() < ASPIRATION_MARGIN);
            previous_score=Some(iteration.0);best=iteration.1;completed=depth;
            // Tree size can grow multiplicatively. A single cheap iteration or
            // aspiration retry is a noisy sample, so bound its growth factor.
            let now = Instant::now();
            let elapsed = now.duration_since(iteration_start);
            let previous = previous_duration.replace(elapsed).unwrap_or(elapsed);
            let growth = (elapsed.as_secs_f64() / previous.as_secs_f64().max(1e-6)).clamp(1.0, 4.0);
            let estimate = elapsed.max(previous).mul_f64(growth);
            // Use the soft target to admit another iteration. Its work can still
            // use the rest of the hard budget if the projection is too low.
            if estimate >= soft.saturating_duration_since(now) {
                break;
            }
            // A selective search score is not a tactical proof.
        }
    }
    let nodes=search.nodes;let qnodes=search.qnodes;
    return_table(search.tt,reuse);
    if let (Some(t),Some(at))=(trace.as_deref_mut(),pvs_start){t.pvs_us=at.elapsed().as_micros();t.last_score=previous_score;}
    if cancel.load(Ordering::Relaxed){return None;}
    Some(SearchResult{pos:best,depth:completed,nodes,elapsed_ms:start.elapsed().as_millis() as u64,
        kind:SearchKind::Strategic,tactical_nodes,qnodes,proven_plies:None})
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_board_sizes_use_complete_line_masks_and_legal_indices() {
        for n in MIN_SIZE..=MAX_SIZE {
            let mut b = Board::with_size(n);
            let center = (n/2)*n + n/2;
            assert_eq!(candidates(&b, Side::X, 1), vec![center]);
            assert_eq!(bot(&b, Side::X), center);
            let lines = geometry_for(n);
            assert_eq!(lines.cells.len(), 6*n-2);
            // The last cell can exceed 255 and its packed offset can exceed 31.
            let last = b.area()-1;
            for q in last-4..last { assert!(b.put(q, Side::O)); }
            let mut p = Position::new(&b, lines);
            assert_eq!(p.nearby_moves().collect::<Vec<_>>(), b.legal_nearby());
            assert_eq!(p.winning_moves(Side::O), vec![last-5,last]);
            assert!(p.seed_cells([Side::O]).any(|q|q == last));
            for (i,line) in lines.cells.iter().enumerate() {
                assert_eq!(p.tactics[i],direct_line_tactics(&b,line));
            }
            p.play(last,Side::X);
            assert_eq!(p.nearby_moves().collect::<Vec<_>>(), p.b.legal_nearby());
            assert_eq!(p.winning_moves(Side::O),vec![last-5]);
            p.undo(last);
            assert_eq!(p.nearby_moves().collect::<Vec<_>>(), b.legal_nearby());
            assert_eq!(p.b,b);
            assert!(b.put(last-5,Side::X));
            assert_eq!(bot(&b,Side::O), last);
            assert_eq!(bot(&b,Side::X), last);
        }
    }
    #[test]
    fn strategic_search_with_256_empty_cells() {
        let mut board = Board::with_size(17);
        for q in 0..29 {
            let side = if (q/17 + (q%17)/2)%2 == 0 { Side::X } else { Side::O };
            assert!(board.put(q, side));
        }
        // Two mandatory blocks beyond the old 225-cell search tables.
        for q in 276..280 { assert!(board.put(q, Side::O)); }
        assert_eq!(board.area() - board.count(), 256);
        let result = best_move_with_depth(&board, Side::X, &AtomicBool::new(false), 2).unwrap();
        assert_eq!(result.depth, 2);
        assert!([275, 280].contains(&result.pos));
    }
    #[test]
    fn strategic_search_honors_selected_depth_through_twenty() {
        // Both blocks lead to an immediate reply. This small search tree can
        // finish each requested iteration even on a debug build.
        let mut board = Board::default();
        for (x, o) in [0, N - 1, AREA - N, AREA - 1].into_iter().zip(5..9) {
            assert!(board.put(x, Side::X));
            assert!(board.put(7 * N + o, Side::O));
        }
        let _ = patterns();
        let cancel = AtomicBool::new(false);
        for requested in 15..=21 {
            let result = best_move_with_depth(&board, Side::X, &cancel, requested).unwrap();
            assert_eq!(result.kind, SearchKind::Strategic);
            assert_eq!(result.depth, requested.min(20));
            assert!([7 * N + 4, 7 * N + 9].contains(&result.pos));
        }
    }
    #[test]
    fn strategic_depth_stops_at_remaining_empty_cells() {
        let mut board = Board::default();
        let empty = [0, 1, N, N + 1];
        for q in 0..AREA {
            if !empty.contains(&q) {
                let side = if (q / N + (q % N) / 2) % 2 == 0 { Side::X } else { Side::O };
                assert!(board.put(q, side));
            }
        }
        let result = best_move_with_depth(&board, Side::O, &AtomicBool::new(false), 20).unwrap();
        assert_eq!(result.kind, SearchKind::Strategic);
        assert_eq!(usize::from(result.depth), empty.len());
        assert!(empty.contains(&result.pos));
    }
    fn bot(b:&Board, s:Side) -> usize { best_move(b,s,&AtomicBool::new(false)).unwrap().pos }
    #[test] fn wins_before_blocking() {
        let mut b=Board::default(); for c in 3..7 { b.put(7*N+c,Side::O); b.put(8*N+c,Side::X); }
        assert!(b.would_win(bot(&b,Side::O),Side::O));
    }
    #[test] fn blocks_unique_gap() {
        let mut b=Board::default(); for c in [3,4,6,7] { b.put(7*N+c,Side::X); }
        assert_eq!(bot(&b,Side::O),7*N+5);
    }
    #[test] fn blocks_edge_four() {
        let mut b=Board::default(); for c in 0..4 { b.put(7*N+c,Side::X); }
        assert_eq!(bot(&b,Side::O),7*N+4);
    }
    #[test] fn incremental_scores_restore() {
        let lines=Lines::new(N); let mut b=Board::default(); b.put(7*N+7,Side::X);
        let mut p=Position::new(&b,&lines); let orig=p.total;
        for q in [0, 1, 16, 115, 220] { p.play(q,Side::O); assert_eq!(p.total, Position::new(&p.b,&lines).total); p.undo(q); assert_eq!(p.total,orig); assert_eq!(p.b,b); }
    }
    #[test] fn cancelled_search_and_opening() {
        let b=Board::default(); assert!(best_move(&b,Side::X,&AtomicBool::new(true)).is_none()); assert_eq!(bot(&b,Side::X),AREA/2);
    }
    #[test] fn expert_finds_open_four() {
        let mut b=Board::default(); for c in 6..9 { b.put(7*N+c,Side::O); }
        let q=bot(&b,Side::O); assert!(b.empty(q)); b.put(q,Side::O);
        assert!((0..AREA).filter(|&p|b.would_win(p,Side::O)).count()>=2);
    }
fn reference_threat(b: &Board, p: usize, s: Side) -> (i32, bool) {
    let (r, c) = ((p/N) as isize, (p%N) as isize);
    let own = s as u8;
    let mut fours = 0;
    let mut threes = 0;
    let mut base = 0;
    for (dr, dc) in DIRS {
        let mut line = [3u8; 9]; // boundary is blocked
        for (j, v) in line.iter_mut().enumerate() {
            let k = j as isize - 4;
            if let Some(q) = index(r + dr*k, c + dc*k) { *v = b.cells[q]; }
        }
        line[4] = own;
        let mut winning = 0u16;
        for start in 0..=4 {
            let w = &line[start..start+5];
            let mut stones = 0;
            let mut hole = 0;
            let mut blocked = false;
            for (i, &v) in w.iter().enumerate() {
                if v == own { stones += 1; } else if v == 0 { hole = start+i; } else { blocked = true; break; }
            }
            if blocked { continue; }
            if stones == 5 { return (1_000_000, true); }
            if stones == 4 { winning |= 1 << hole; }
            if stones == 3 { base += 75; }
            if stones == 2 { base += 8; }
        }
        fours += winning.count_ones() as i32;
        // An open four can be made next turn in a six-cell window.
        let mut open_three = false;
        for start in 0..=3 {
            if start+1 > 4 || start+4 < 4 { continue; }
            let w = &line[start..start+6];
            if w[0] == 0 && w[5] == 0 {
                let middle = &w[1..5];
                if middle.iter().filter(|&&v| v == own).count() == 3 && middle.contains(&0) { open_three = true; }
            }
        }
        if open_three { threes += 1; }
    }
    let score = base + fours * 18_000 + threes * 2_700
        + if fours >= 2 { 100_000 } else { 0 }
        + if fours >= 1 && threes >= 1 { 25_000 } else { 0 }
        + if threes >= 2 { 16_000 } else { 0 };
    (score, fours > 0)
}

    #[test] fn lookup_and_winning_holes_match_reference() {
        let mut seed = 0x7a5b_3c91u32;
        for count in [0, 1, 4, 10, 24, 48, 90, 160] {
            for _ in 0..8 {
                let mut b = Board::default();
                while b.count() < count {
                    seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    let p = (seed >> 8) as usize % AREA;
                    let s = if b.count()%2 == 0 { Side::X } else { Side::O };
                    b.put(p,s);
                }
                let p = Position::new(&b,geometry());
                for s in [Side::X, Side::O] {
                    let expected:Vec<_>=(0..AREA).filter(|&q|b.would_win(q,s)).collect();
                    assert_eq!(p.has_win(s),!expected.is_empty());
                    assert_eq!(p.winning_moves(s),expected);
                    let immediate = if expected.is_empty() {
                        (0..AREA).filter(|&q| b.would_win(q, s.other())).collect()
                    } else {
                        expected
                    };
                    if !immediate.is_empty() {
                        let moves = p.ordered(s, 1, Some(AREA / 2));
                        assert_eq!(moves.iter().map(|m| m.p).collect::<Vec<_>>(), immediate);
                    }
                    for q in 0..AREA {
                        if !b.empty(q) { continue; }
                        let t = p.threats(q)[side_idx(s)];
                        assert_eq!((t.score(),t.forcing()),reference_threat(&b,q,s),"count={count}, cell={q}, side={s:?}");
                        assert_eq!(t.win,b.would_win(q,s));
                    }
                }
            }
        }
    }
    #[test] fn incremental_caches_match_full_rebuild() {
        let mut p = Position::new(&Board::default(),geometry());
        let moves = [112, 113, 97, 127, 82, 142, 67, 129, 224, 0, 15, 16];
        let check = |p: &Position<'_>| {
            let rebuild = Position::new(&p.b,geometry());
            assert_eq!(p.packed,rebuild.packed);
            assert_eq!(p.nearby,rebuild.nearby);
            assert_eq!(p.empty,rebuild.empty);
            assert_eq!(p.total,rebuild.total);
            assert_eq!(p.active,rebuild.active);
            assert_eq!(p.tactics,rebuild.tactics);
            if p.b.count()>0 { assert_eq!(p.nearby_moves().collect::<Vec<_>>(),p.b.legal_nearby()); }
        };
        for (i,q) in moves.into_iter().enumerate() {
            p.play(q,if i%2==0 {Side::X} else {Side::O}); check(&p);
        }
        for q in moves.into_iter().rev() { p.undo(q); check(&p); }
    }
    #[test] fn mandatory_moves_never_truncated() {
        let mut b=Board::default();
        for c in 5..9 { b.put(7*N+c,Side::X); }
        let moves=candidates(&b,Side::O,1);
        assert_eq!(moves,vec![7*N+4,7*N+9]);
        assert_eq!(candidates(&b,Side::X,1),moves);
    }
    #[test] fn expired_budget_returns_legal_fallback() {
        let mut b=Board::default(); b.put(112,Side::X); b.put(113,Side::O);
        let r=best_move_with_budget(&b,Side::X,&AtomicBool::new(false),Duration::ZERO).unwrap();
        assert!(b.empty(r.pos)); assert_eq!(r.depth,0); assert_eq!(r.nodes,0);
    }
    #[test] fn tt_mate_distances_are_node_relative() {
        assert_eq!(unpack_score(pack_score(WIN-8,3),5),WIN-10);
        assert_eq!(unpack_score(pack_score(-WIN+8,3),5),-WIN+10);
        assert_eq!(unpack_score(pack_score(1234,3),5),1234);
    }
    fn at(r:usize,c:usize)->usize{r*N+c}
    fn proof_search(cancel:&AtomicBool,allow_three:bool)->ProofSearch<'_>{
        ProofSearch{deadline:Instant::now()+Duration::from_secs(5),cancel,nodes:0,cap:500_000,allow_three}
    }
    fn crossing_threes()->Board{
        let mut b=Board::default();for (r,c) in [(7,6),(7,8),(6,7),(8,7)]{b.put(at(r,c),Side::X);}b
    }
    #[test] fn vcf_closed_four_then_open_four(){
        let mut b=Board::default();for (r,c) in [(7,4),(7,5),(7,6),(4,7),(5,7)]{b.put(at(r,c),Side::X);}
        b.put(at(7,3),Side::O);
        let mut p=Position::new(&b,geometry());let q=at(7,7);let t=p.threats(q)[side_idx(Side::X)];
        assert_eq!(t.fours,1);let cancel=AtomicBool::new(false);
        assert_eq!(proof_search(&cancel,false).prove_move(&mut p,Side::X,q,t,5),Some(Proof{pos:q,plies:5}));
        assert_eq!(p.b,b);
    }
    #[test] fn vct_double_three_checks_every_defender_reply(){
        let b=crossing_threes();let mut p=Position::new(&b,geometry());
        let q=at(7,7);let t=p.threats(q)[side_idx(Side::X)];
        assert_eq!(t.threes,2);assert_eq!(t.fours,0);
        let cancel=AtomicBool::new(false);let mut solver=proof_search(&cancel,true);
        assert_eq!(solver.prove_move(&mut p,Side::X,q,t,5),Some(Proof{pos:q,plies:5}));
        assert!(solver.nodes>=(AREA-b.count()-1) as u64);assert_eq!(p.b,b);
        assert!(proof_search(&cancel,false).prove_move(&mut p,Side::X,q,t,5).is_none());
    }
    #[test]
    fn short_wins_survive_long_forcing_branches() {
        // P006.2 positions where depth-first VCT exhausted 30,000 nodes.
        let cases: &[(&[usize], usize)] = &[
            (&[112,127,83,97,129,111,143,99,115,101,100,130,84,98,96,85,
               113,116,80,128,82,81,68,54,52,36,66,38], 65),
            (&[112,82,143,81,110,84,83,95,142,109,67,137,123,94], 115),
            (&[112,125,128,142,144,160,98,113,130,114,129,127,116,158], 132),
            (&[112,125,128,142,113,141,143,158,114,111,96,144,97,98], 129),
            (&[112,143,80,110,97,142,82,67,96,128,98,95], 81),
        ];
        let cancel = AtomicBool::new(false);
        for &(moves, expected) in cases {
            let mut board = Board::default();
            for (i, &q) in moves.iter().enumerate() {
                assert!(board.put(q, if i % 2 == 0 { Side::X } else { Side::O }));
            }
            let result = best_move_with_depth(&board, Side::X, &cancel, 12).unwrap();
            assert_eq!(result.kind, SearchKind::Vct);
            assert_eq!((result.pos, result.proven_plies), (expected, Some(7)));
        }
    }
    #[test] fn vct_remote_counter_four_refutes_local_fork(){
        let mut b=crossing_threes();for c in 3..6{b.put(at(0,c),Side::O);}
        let mut p=Position::new(&b,geometry());let q=at(7,7);let t=p.threats(q)[side_idx(Side::X)];
        assert_eq!(t.threes,2);let cancel=AtomicBool::new(false);
        assert!(proof_search(&cancel,true).prove_move(&mut p,Side::X,q,t,5).is_none());assert_eq!(p.b,b);
    }
    #[test] fn opponent_immediate_win_refutes_four(){
        let mut b=Board::default();for c in 3..6{b.put(at(7,c),Side::X);}
        for c in 3..7{b.put(at(0,c),Side::O);}
        let mut p=Position::new(&b,geometry());let q=at(7,6);let t=p.threats(q)[side_idx(Side::X)];
        assert!(t.fours>=2);let cancel=AtomicBool::new(false);
        assert!(proof_search(&cancel,false).prove_move(&mut p,Side::X,q,t,5).is_none());assert_eq!(p.b,b);
    }
    #[test] fn proof_cancellation_and_node_limit_never_claim_win(){
        let b=crossing_threes();let mut p=Position::new(&b,geometry());let q=at(7,7);let t=p.threats(q)[side_idx(Side::X)];
        let cancel=AtomicBool::new(true);assert!(proof_search(&cancel,true).prove_move(&mut p,Side::X,q,t,5).is_none());
        cancel.store(false,Ordering::Relaxed);let mut solver=proof_search(&cancel,true);solver.cap=5;
        assert!(solver.prove_move(&mut p,Side::X,q,t,5).is_none());assert_eq!(p.b,b);assert!(p.history.is_empty());
    }
    #[test] fn screenshot_forcing_counterattack_and_double_three(){
        // Visible crop only, offset into 15x15 board. Outside cells assumed empty.
        let cell=|r:usize,c:usize|at(r+2,c+1);let mut b=Board::default();
        for (r,c) in [(3,6),(4,5),(5,4),(5,6),(6,3),(6,5),(6,7)]{b.put(cell(r,c),Side::X);}
        for (r,c) in [(2,7),(3,4),(4,6),(4,7),(5,5),(6,6),(7,2)]{b.put(cell(r,c),Side::O);}
        let mut p=Position::new(&b,geometry());let (g3,h7,i8)=(cell(3,7),cell(7,8),cell(8,9));
        assert_eq!(p.threats(g3)[side_idx(Side::O)].threes,2);
        assert_eq!(p.threats(h7)[side_idx(Side::X)].fours,1);
        assert_eq!(p.threats(i8)[side_idx(Side::X)].fours,1);
        let shortlisted=candidates(&b,Side::X,1);assert!(shortlisted.contains(&g3)&&shortlisted.contains(&h7)&&shortlisted.contains(&i8));
        p.play(h7,Side::X);assert_eq!(p.winning_moves(Side::X),vec![i8]);assert!(!p.has_win(Side::O));
        p.play(i8,Side::O);p.play(g3,Side::X);for q in [g3,i8,h7]{p.undo(q);}assert_eq!(p.b,b);
    }
    #[test] fn seed_cells_match_all_forcing_moves(){
        let mut seed=0x81ab_77d3u32;
        for count in [0,2,6,12,24,48,96,160]{for _ in 0..8{
            let mut b=Board::default();while b.count()<count{
                seed=seed.wrapping_mul(1664525).wrapping_add(1013904223);let q=(seed>>8) as usize%AREA;
                let side=if b.count()%2==0{Side::X}else{Side::O};b.put(q,side);
            }
            let p=Position::new(&b,geometry());for side in [Side::X,Side::O]{
                let expected: Vec<_> = (0..AREA)
                    .filter(|&q| b.empty(q) && p.threats(q)[side_idx(side)].forcing())
                    .collect();
                assert_eq!(p.seed_cells([side]).collect::<Vec<_>>(), expected, "{side:?}");
            }
        }}
    }
    #[test] fn proof_result_is_not_reported_as_pvs_depth(){
        let mut b=Board::default();for c in 6..9{b.put(at(7,c),Side::X);}
        let _=Position::new(&b,geometry());
        let r=best_move(&b,Side::X,&AtomicBool::new(false)).unwrap();
        assert_eq!(r.kind,SearchKind::Vcf);assert_eq!(r.proven_plies,Some(3));assert_eq!(r.depth,0);assert!(r.tactical_nodes>0);
    }
    fn test_search(cancel: &AtomicBool) -> Search<'_, MAX_AREA> {
        Search {
            deadline: Instant::now() + Duration::from_secs(5),
            cancel, nodes: 0, qnodes: 0, tt: vec![None; TT_SIZE],
            killers: [[None; 2]; MAX_SEARCH_PLY],
            history: [[0; MAX_AREA]; 2], countermoves: [[None; MAX_AREA]; 2],
        }
    }

    #[test]
    fn deep_fork_search_keeps_blocks_and_remote_counter_fours() {
        let cancel = AtomicBool::new(false);
        let mut search = test_search(&cancel);
        let ply = i32::from(SHALLOW_PLIES);
        for size in MIN_SIZE..=MAX_SIZE {
            let mut b = Board::with_size(size);
            let mid = b.center();
            for q in [mid - 1, mid, mid + 1] { assert!(b.put(q, Side::O)); }
            for q in 0..3 { assert!(b.put(q, Side::X)); }
            let mut p = Position::new(&b, geometry_for(size));
            let (moves, builders) = p.q_candidates(Side::X).unwrap();
            assert_eq!(builders, [mid - 2, mid + 2]);
            for q in [3, 4, mid - 2, mid + 2] {
                assert!(moves.iter().any(|m| m.p == q));
            }
            // Every skipped move leaves a winning fork and no counter-four.
            for q in 0..b.area() {
                if !b.empty(q) || moves.iter().any(|m| m.p == q) { continue; }
                p.play(q, Side::X);
                assert!(!p.has_win(Side::X));
                assert!(p.builder_survives(Side::O, &builders));
                p.undo(q);
            }
            assert_eq!(search.negamax(&mut p, Side::O, 1, ply, -INF, INF), Some(WIN - ply - 3));
            // An immediate threat takes priority over the apparent fork.
            p.play(3, Side::X);
            assert_eq!(p.winning_holes(Side::X), WinningHoles::One(4));
            assert!(search.negamax(&mut p, Side::O, 1, ply, -INF, INF).unwrap() < WIN - ply - 3);
            p.undo(3);
            assert_eq!(p.b, b);
            assert!(p.history.is_empty());
        }
    }

    #[test]
    fn deep_root_scout_verifies_a_later_improvement() {
        let mut b = Board::with_size(9);
        let holes = [79, 47, 52, 51, 58, 65, 67, 26, 17, 20];
        for q in 0..b.area() {
            if !holes.contains(&q) {
                let side = if (q / 9 + (q % 9) / 2) % 2 == 0 { Side::X } else { Side::O };
                assert!(b.put(q, side));
            }
        }
        let mut p = Position::new(&b, geometry_for(b.size()));
        let root = p.ordered(Side::O, ROOT_WIDTH, None);
        let cancel = AtomicBool::new(false);
        let depth = SHALLOW_PLIES + 1;
        // Search each root move alone with a full window as a reference.
        let mut reference = test_search(&cancel);
        let expected = root.iter().map(|m| {
            reference.root_iteration(&mut p, Side::O, std::slice::from_ref(m), depth, -INF, INF).unwrap()
        }).max_by_key(|r| r.0).unwrap();
        assert_ne!(root[0].p, expected.1);
        let actual = test_search(&cancel).root_iteration(&mut p, Side::O, &root, depth, -INF, INF);
        assert_eq!(actual, Some(expected));
        assert_eq!(p.b, b);
        assert!(p.history.is_empty());
    }

    #[test] fn qsearch_respects_double_winning_holes(){
        let mut b=Board::default();for c in 5..9{b.put(at(7,c),Side::O);}
        let mut p=Position::new(&b,geometry());let cancel=AtomicBool::new(false);
        let mut s = test_search(&cancel);
        assert_eq!(s.quiescence(&mut p,Side::X,0,1,-INF,INF),Some(-WIN+3));assert_eq!(p.b,b);
    }
    #[test] fn lmr_never_reduces_forcing_or_three_moves(){
        let quiet=Candidate{p:112,rank:0,forcing:false,critical:false};
        assert!(lmr_allowed(true,4,4,quiet,[Threat::default();2]));
        assert!(!lmr_allowed(true,3,4,quiet,[Threat::default();2]));
        assert!(!lmr_allowed(true,4,3,quiet,[Threat::default();2]));
        assert!(!lmr_allowed(false,4,4,quiet,[Threat::default();2]));
        assert!(!lmr_allowed(true,4,4,Candidate{critical:true,..quiet},[Threat::default();2]));
        let three=Threat{threes:1,..Threat::default()};
        assert!(!lmr_allowed(true,4,4,quiet,[three,Threat::default()]));
    }
    #[test] fn previous_turn_tt_cannot_supply_score_bounds(){
        let mut tt=vec![Some(Entry{hash:7,tag:2,depth:12,score:WIN-3,bound:Bound::Exact,best:112}),None];
        reset_bound_depths(&mut tt);let old=tt[0].unwrap();
        assert_eq!(old.depth,0);assert_eq!(old.best,112);assert_eq!(old.hash,7);
        assert!(tt[1].is_none());
    }
    #[test] fn parallel_selection_prefers_real_proof_and_completed_depth(){
        let a=SearchResult{pos:1,depth:10,nodes:10,elapsed_ms:1,kind:SearchKind::Strategic,tactical_nodes:0,qnodes:0,proven_plies:None};
        let b=SearchResult{pos:2,depth:0,kind:SearchKind::Vcf,proven_plies:Some(5),..a};
        assert_eq!(select_parallel(Some(a),Some(b)).unwrap().pos,2);
        assert_eq!(select_parallel(Some(a),Some(SearchResult{pos:3,depth:11,..a})).unwrap().pos,3);
        assert_eq!(select_parallel(Some(a),Some(SearchResult{pos:3,depth:10,..a})).unwrap().pos,1);
    }
    #[test] fn parallel_cancelled_and_legal_fallback(){
        let mut b=Board::default();b.put(112,Side::X);b.put(113,Side::O);
        let cancel=AtomicBool::new(true);
        assert!(best_move_parallel_with_budget(&b,Side::X,&cancel,Duration::ZERO).is_none());
        cancel.store(false,Ordering::Relaxed);
        let r=best_move_parallel_with_budget(&b,Side::X,&cancel,Duration::ZERO).unwrap();
        assert!(b.empty(r.pos));assert_eq!(r.depth,0);
    }
    #[test] fn aspiration_retry_preserves_position(){
        let mut b=Board::default();b.put(112,Side::X);b.put(113,Side::O);
        let mut p=Position::new(&b,geometry());let root=p.ordered(Side::X,ROOT_WIDTH,None);
        let cancel=AtomicBool::new(false);
        let mut s = test_search(&cancel);
        let narrow=s.root_iteration(&mut p,Side::X,&root,1,-INF,-INF+1).unwrap();
        assert!(narrow.0>=-INF+1);assert_eq!(p.b,b);
        let full=s.root_iteration(&mut p,Side::X,&root,1,-INF,INF).unwrap();
        assert!(b.empty(full.1));assert_eq!(p.b,b);assert!(p.history.is_empty());
    }
    // Independent direct five-cell scan (no packed shifts or cache logic).
    fn direct_line_tactics(b:&Board,line:&[usize])->LineTactics{
        let mut result=LineTactics::default();
        for (start,window) in line.windows(5).enumerate(){
            for side in [Side::X,Side::O]{
                let i=side_idx(side);
                if window.iter().any(|&q|b.at(q)==Some(side.other())){continue;}
                let own=window.iter().filter(|&&q|b.at(q)==Some(side)).count();
                if own>=3{result.seeds[i] |= 1 << (2 * start);}
                if own==4{
                    let hole=window.iter().position(|&q|b.empty(q)).unwrap();
                    result.holes[i]|=1<<(2*(start+hole));
                }
            }
        }
        result
    }
    #[test] fn packed_line_tactics_match_all_short_ternary_lines(){
        // 9,840 arrangements of lengths 1..8, including both board edges.
        let mut checked=0;
        for len in 1usize..=8{
            let line:Vec<_>=(0..len).collect();
            for code in 0..3usize.pow(len as u32){
                let mut b=Board::default();let mut v=code;
                for &q in &line{
                    match v%3{1=>{b.put(q,Side::X);},2=>{b.put(q,Side::O);},_=>{}}
                    v/=3;
                }
                assert_eq!(line_tactics(pack_line(&b,&line)),direct_line_tactics(&b,&line),
                    "len={len}, ternary={code}");
                checked+=1;
            }
        }
        assert_eq!(checked,9840);
    }
    #[test] fn incremental_tactics_differential_random_play_and_undo(){
        let mut seed=0x4b76_1cabu32;
        let check=|p:&Position<'_>|{
            if p.b.count() > 0 {
                assert_eq!(p.nearby_moves().collect::<Vec<_>>(), p.b.legal_nearby());
            }
            for (id, cells) in p.lines.cells.iter().enumerate() {
                assert_eq!(p.scores[id], line_score(&p.b, cells));
            }
            let expected:Vec<_>=p.lines.cells.iter().map(|l|direct_line_tactics(&p.b,l)).collect();
            assert_eq!(p.tactics,expected);
            for side in [Side::X,Side::O]{
                let i = side_idx(side);
                let seeds: Vec<_> = expected.iter().enumerate()
                    .filter_map(|(id, line)| (line.seeds[i] != 0).then_some(id)).collect();
                assert_eq!(line_ids(p.active.seeds[i]).collect::<Vec<_>>(), seeds);
                let expected_moves:Vec<_>=(0..AREA).filter(|&q|p.b.would_win(q,side)).collect();
                assert_eq!(p.winning_moves(side),expected_moves);
                assert_eq!(p.winning_holes(side), match expected_moves.as_slice() {
                    [] => WinningHoles::None,
                    [q] => WinningHoles::One(*q),
                    _ => WinningHoles::Multiple,
                });
                assert_eq!(p.can_make_four(side), !seeds.is_empty());
            }
        };
        for _ in 0..16{
            let mut p=Position::new(&Board::default(),geometry());let mut moves=Vec::new();
            while moves.len()<64{
                seed=seed.wrapping_mul(1664525).wrapping_add(1013904223);
                let q=(seed>>8) as usize%AREA;if !p.b.empty(q){continue;}
                p.play(q,if moves.len()%2==0{Side::X}else{Side::O});
                moves.push(q);check(&p);
            }
            for q in moves.into_iter().rev(){p.undo(q);check(&p);}
            assert_eq!(p.b,Board::default());assert!(p.history.is_empty());
        }
    }
    #[test] fn winning_holes_deduplicate_crossings_and_keep_order(){
        let mut b=Board::default();
        for q in [at(7,4),at(7,5),at(7,6),at(7,8),at(4,7),at(5,7),at(6,7),at(8,7)]{b.put(q,Side::X);}
        let p=Position::new(&b,geometry());
        let moves=p.winning_moves(Side::X);
        assert_eq!(moves,vec![at(7,7)]);
        assert_eq!(p.winning_holes(Side::X), WinningHoles::One(at(7, 7)));
        assert!(p.can_make_four(Side::X));
        assert!(p.winning_moves(Side::O).is_empty());
    }
}
