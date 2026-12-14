use crate::board::{AREA, Board, DIRS, N, Side, index};
use std::{sync::{OnceLock, atomic::{AtomicBool, Ordering}}, time::{Duration, Instant}};

const WIN: i32 = 10_000_000;
const INF: i32 = 20_000_000;
const MATE_THRESHOLD: i32 = WIN - 100;
const TT_SIZE: usize = 1 << 16;
pub const MAX_DEPTH: u8 = 12;
pub const BUDGET_MS: u64 = 1700;
const ROOT_WIDTH: usize = 16;
const EXTENSIONS: u8 = 3;

#[derive(Debug, Clone, Copy)]
pub struct SearchResult { pub pos: usize, pub depth: u8, pub nodes: u64, pub elapsed_ms: u64 }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Candidate { p: usize, rank: i32, forcing: bool }

// The eight neighbours of a virtual move are encoded as eight 2-bit cells.
// 0 = empty, 1 = X, 2 = O, 3 = board boundary. Cache both players' patterns.
#[derive(Clone, Copy, Debug, Default)]
struct Pattern { base: u16, fours: u8, three: bool, win: bool }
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
fn patterns() -> &'static [[Pattern; 2]] {
    static TABLE: OnceLock<Vec<[Pattern; 2]>> = OnceLock::new();
    TABLE.get_or_init(|| (0..(1 << 16)).map(|i| [pattern(i, 1), pattern(i, 2)]).collect())
}
#[derive(Default, Clone, Copy)]
struct Threat { base: i32, fours: i32, threes: i32, win: bool }
impl Threat {
    fn add(&mut self, p: Pattern) {
        self.base += i32::from(p.base);
        self.fours += i32::from(p.fours);
        self.threes += p.three as i32;
        self.win |= p.win;
    }
    fn score(self) -> i32 {
        if self.win { return 1_000_000; }
        self.base + self.fours * 18_000 + self.threes * 2_700
            + if self.fours >= 2 { 100_000 } else { 0 }
            + if self.fours >= 1 && self.threes >= 1 { 25_000 } else { 0 }
            + if self.threes >= 2 { 16_000 } else { 0 }
    }
    fn forcing(self) -> bool { self.win || self.fours > 0 }
}
#[derive(Clone, Copy, Default)]
struct LineRef { id: usize, offset: usize }
// Geometry and lookup tables are constructed once and reused between turns.
struct Lines { cells: Vec<Vec<usize>>, by_cell: [[LineRef; 4]; AREA], neighbors: Vec<Vec<usize>> }
impl Lines {
    fn new() -> Self {
        let mut out = Self { cells: Vec::new(), by_cell: [[LineRef::default(); 4]; AREA], neighbors: Vec::with_capacity(AREA) };
        for (dir, (dr, dc)) in DIRS.into_iter().enumerate() {
            for p in 0..AREA {
                let (r, c) = ((p/N) as isize, (p%N) as isize);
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
        for p in 0..AREA {
            let (r,c) = ((p/N) as isize, (p%N) as isize);
            let mut neighbors = Vec::with_capacity(24);
            for dr in -2..=2 { for dc in -2..=2 {
                if dr == 0 && dc == 0 { continue; }
                if let Some(q) = index(r+dr,c+dc) { neighbors.push(q); }
            }}
            out.neighbors.push(neighbors);
        }
        out
    }
}
fn geometry() -> &'static Lines {
    static GEOMETRY: OnceLock<Lines> = OnceLock::new();
    GEOMETRY.get_or_init(Lines::new)
}
// Packed line with four boundary cells on both sides. Maximum 46 bits.
fn pack_line(b: &Board, cells: &[usize]) -> u64 {
    let mut bits = 0xff | (0xffu64 << (2 * (cells.len()+4)));
    for (i, &p) in cells.iter().enumerate() {
        bits |= u64::from(b.cells[p]) << (2*(i+4));
    }
    bits
}
const EVEN: u64 = 0x5555_5555_5555_5555;
// Does a line contain a five-cell window with four own stones and one empty?
// Boundary cells have both bits set, so they are neither empty nor own.
fn has_winning_hole(own: u64, empty: u64) -> bool {
    let (a,b,c,d,e) = (own, own>>2, own>>4, own>>6, own>>8);
    ((empty & b & c & d & e)
        | (a & (empty>>2) & c & d & e)
        | (a & b & (empty>>4) & d & e)
        | (a & b & c & (empty>>6) & e)
        | (a & b & c & d & (empty>>8))) != 0
}
fn line_wins(bits: u64) -> [bool; 2] {
    let x = bits & EVEN;
    let o = (bits >> 1) & EVEN;
    let empty = !(x | o) & EVEN;
    [has_winning_hole(x & !o, empty), has_winning_hole(o & !x, empty)]
}
fn line_score(b: &Board, cells: &[usize]) -> i32 {
    if cells.len() < 5 { return 0; }
    let mut line = [3u8; N+2];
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
    pos: usize, scores: [i32; 4], wins: [[bool; 2]; 4],
    total: i32, win_counts: [usize; 2],
}
struct Position<'a> {
    b: Board, lines: &'a Lines, patterns: &'static [[Pattern; 2]],
    scores: Vec<i32>, total: i32, packed: Vec<u64>, line_wins: Vec<[bool; 2]>,
    win_counts: [usize; 2], nearby: [u8; AREA], history: Vec<Undo>,
}
fn side_idx(side: Side) -> usize { side as usize - 1 }
impl<'a> Position<'a> {
    fn new(b: &Board, lines: &'a Lines) -> Self {
        let scores: Vec<_> = lines.cells.iter().map(|l| line_score(b,l)).collect();
        let total = scores.iter().sum();
        let packed: Vec<_> = lines.cells.iter().map(|l| pack_line(b,l)).collect();
        let line_wins: Vec<_> = packed.iter().copied().map(line_wins).collect();
        let win_counts = [line_wins.iter().filter(|w| w[0]).count(), line_wins.iter().filter(|w| w[1]).count()];
        let mut nearby = [0u8; AREA];
        for p in 0..AREA {
            if b.cells[p] != 0 { for &q in &lines.neighbors[p] { nearby[q] += 1; } }
        }
        Self { b: b.clone(), lines, patterns: patterns(), scores, total, packed, line_wins, win_counts, nearby, history: Vec::with_capacity((MAX_DEPTH+EXTENSIONS+2) as usize) }
    }
    fn rescore(&mut self, p: usize) {
        for r in self.lines.by_cell[p] {
            let shift = 2*(r.offset+4);
            self.packed[r.id] = (self.packed[r.id] & !(3u64 << shift)) | (u64::from(self.b.cells[p]) << shift);
            let value = line_score(&self.b, &self.lines.cells[r.id]);
            self.total += value-self.scores[r.id]; self.scores[r.id] = value;
            let w = line_wins(self.packed[r.id]);
            for (i, &now) in w.iter().enumerate() {
                self.win_counts[i] -= self.line_wins[r.id][i] as usize;
                self.win_counts[i] += now as usize;
            }
            self.line_wins[r.id] = w;
        }
    }
    fn play(&mut self, p: usize, side: Side) {
        assert!(self.b.put(p,side));
        let refs = self.lines.by_cell[p];
        self.history.push(Undo {
            pos: p, scores: refs.map(|r| self.scores[r.id]),
            wins: refs.map(|r| self.line_wins[r.id]), total: self.total, win_counts: self.win_counts,
        });
        for &q in &self.lines.neighbors[p] { self.nearby[q] += 1; }
        self.rescore(p);
    }
    fn undo(&mut self, p: usize) {
        let old = self.history.pop().expect("search undo must follow play");
        assert_eq!(old.pos,p);
        self.b.remove(p);
        for &q in &self.lines.neighbors[p] { self.nearby[q] -= 1; }
        for (i,r) in self.lines.by_cell[p].into_iter().enumerate() {
            self.packed[r.id] &= !(3u64 << (2*(r.offset+4)));
            self.scores[r.id] = old.scores[i];
            self.line_wins[r.id] = old.wins[i];
        }
        self.total = old.total;
        self.win_counts = old.win_counts;
    }
    fn eval(&self, side: Side) -> i32 {
        (if side == Side::X { self.total } else { -self.total }).clamp(-WIN/2, WIN/2)
    }
    fn has_win(&self, side: Side) -> bool { self.win_counts[side_idx(side)] > 0 }
    fn threats(&self, p: usize) -> [Threat; 2] {
        let mut threats = [Threat::default(); 2];
        for r in self.lines.by_cell[p] {
            let window = self.packed[r.id] >> (2*r.offset);
            // Drop the centre's two bits, leaving exactly eight cells.
            let code = ((window & 0xff) | ((window >> 2) & 0xff00)) as usize;
            let entry = self.patterns[code];
            threats[0].add(entry[0]); threats[1].add(entry[1]);
        }
        threats
    }
    fn ordered(&self, side: Side, limit: usize, preferred: Option<usize>) -> Vec<Candidate> {
        if self.b.count() == 0 { return vec![Candidate { p: AREA/2, rank: 0, forcing: false }]; }
        let mut wins = Vec::new();
        let mut blocks = Vec::new();
        let mut quiet = Vec::with_capacity(AREA);
        for p in 0..AREA {
            if self.b.cells[p] != 0 || self.nearby[p] == 0 { continue; }
            let t = self.threats(p);
            let a = t[side_idx(side)]; let d = t[side_idx(side.other())];
            if a.win { wins.push(Candidate { p, rank: 1_000_000, forcing: true }); }
            else if d.win { blocks.push(Candidate { p, rank: 900_000, forcing: true }); }
            else {
                let (attack, defense) = (a.score(), d.score());
                let center = (N/2) as i32;
                let dist = ((p/N) as i32-center).abs() + ((p%N) as i32-center).abs();
                quiet.push(Candidate { p, rank: attack.max(defense)*2 + attack + defense + 14-dist, forcing: a.forcing() });
            }
        }
        if !wins.is_empty() { return wins; }
        if !blocks.is_empty() { return blocks; }
        let cmp = |a: &Candidate,b: &Candidate| b.rank.cmp(&a.rank).then(a.p.cmp(&b.p));
        // Partial selection avoids sorting discarded candidates. Keep the same
        // deterministic set regardless of TT ordering (important for bounds).
        if limit == 0 { return Vec::new(); }
        if quiet.len() > limit { quiet.select_nth_unstable_by(limit, cmp); quiet.truncate(limit); }
        quiet.sort_unstable_by(cmp);
        if let Some(p) = preferred { if let Some(i) = quiet.iter().position(|m| m.p == p) { quiet.swap(0, i); } }
        quiet
    }
}

pub fn candidates(b: &Board, side: Side, limit: usize) -> Vec<usize> {
    Position::new(b,geometry()).ordered(side,limit,None).into_iter().map(|m| m.p).collect()
}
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
struct Search<'a> { deadline: Instant, cancel: &'a AtomicBool, nodes: u64, tt: Vec<Option<Entry>> }
impl Search<'_> {
    fn stopped(&self) -> bool { self.cancel.load(Ordering::Relaxed) || Instant::now() >= self.deadline }
    #[allow(clippy::too_many_arguments)]
    fn negamax(&mut self, p: &mut Position<'_>, side: Side, mut depth: u8, mut ext: u8, ply: i32, mut alpha: i32, beta: i32) -> Option<i32> {
        self.nodes += 1;
        if self.stopped() { return None; }
        if p.b.full() { return Some(0); }
        // Immediate wins must be recognized even on the depth-zero horizon.
        if p.has_win(side) { return Some(WIN-ply); }
        if depth == 0 {
            if ext > 0 && p.has_win(side.other()) { depth = 1; ext -= 1; }
            else { return Some(p.eval(side)); }
        }
        let original_alpha = alpha;
        let hash = p.b.hash;
        let width_class: u8 = if ply <= 1 { 0 } else if ply <= 3 { 1 } else { 2 };
        let width = [ROOT_WIDTH, 10, 7][width_class as usize];
        // Tag includes the selective width class; different candidate sets
        // must not share a bound, even if the same board is reached.
        let tag = (side as u8 - 1) | (ext << 1) | (width_class << 3);
        let slot = tt_index(hash,tag);
        let entry = self.tt[slot].filter(|e| e.hash == hash && e.tag == tag);
        if let Some(e) = entry {
            if e.depth >= depth {
                let score = unpack_score(e.score,ply);
                match e.bound { Bound::Exact => return Some(score), Bound::Lower if score >= beta => return Some(score), Bound::Upper if score <= alpha => return Some(score), _ => {} }
            }
        }
        let list = p.ordered(side,width,entry.map(|e| e.best));
        if self.stopped() { return None; }
        if list.is_empty() { return Some(0); }
        let mut best = -INF; let mut best_p = list[0].p;
        for (i,m) in list.into_iter().enumerate() {
            if self.stopped() { return None; }
            // All own wins were handled by the incremental winning-hole test.
            p.play(m.p, side);
            let extend = depth == 1 && ext > 0 && m.forcing;
            let (d,e) = if extend { (1,ext-1) } else { (depth-1,ext) };
            // Principal variation search: search later moves with a null
            // window, and re-search any promising move at full width.
            let child = if i == 0 || beta-alpha <= 1 {
                self.negamax(p,side.other(),d,e,ply+1,-beta,-alpha)
            } else {
                match self.negamax(p,side.other(),d,e,ply+1,-alpha-1,-alpha) {
                    Some(v) if -v > alpha && -v < beta => self.negamax(p,side.other(),d,e,ply+1,-beta,-alpha),
                    other => other,
                }
            };
            p.undo(m.p);
            let val = -child?;
            if val > best { best=val; best_p=m.p; }
            alpha = alpha.max(val);
            if alpha >= beta { break; }
        }
        let bound = if best <= original_alpha { Bound::Upper } else if best >= beta { Bound::Lower } else { Bound::Exact };
        if entry.is_none_or(|old| depth >= old.depth) {
            self.tt[slot] = Some(Entry { hash, tag, depth, score: pack_score(best,ply), bound, best: best_p });
        }
        Some(best)
    }
}

pub fn best_move(b: &Board, side: Side, cancel: &AtomicBool) -> Option<SearchResult> {
    best_move_with_budget(b,side,cancel,Duration::from_millis(BUDGET_MS))
}
fn best_move_with_budget(b: &Board, side: Side, cancel: &AtomicBool, budget: Duration) -> Option<SearchResult> {
    let start = Instant::now();
    if b.full() || cancel.load(Ordering::Relaxed) { return None; }
    // Opening / immediate win / single mandatory block need no deep search.
    let shortcut = if b.count() == 0 { Some(AREA/2) } else { forced(b,side) };
    if let Some(pos) = shortcut {
        return (!cancel.load(Ordering::Relaxed)).then(|| SearchResult { pos, depth: 0, nodes: 0, elapsed_ms: start.elapsed().as_millis() as u64 });
    }
    let mut pos = Position::new(b,geometry());
    let mut root = pos.ordered(side,ROOT_WIDTH,None);
    let mut best = root.first()?.p;
    let mut completed = 0;
    let mut search = Search { deadline: start+budget, cancel, nodes: 0, tt: vec![None; TT_SIZE] };
    if root.len() > 1 {
        for depth in 1..=MAX_DEPTH {
            if search.stopped() { break; }
            let mut score = -INF; let mut winner = best; let mut finished = true;
            if let Some(i) = root.iter().position(|m| m.p == best) { root.swap(0,i); }
            for m in &root {
                if search.stopped() { finished=false; break; }
                pos.play(m.p,side);
                let extend = depth == 1 && m.forcing;
                let (d,e) = if extend { (1,EXTENSIONS-1) } else { (depth-1,EXTENSIONS) };
                let val = search.negamax(&mut pos,side.other(),d,e,1,-INF,-score);
                pos.undo(m.p);
                let Some(val) = val.map(|v| -v) else { finished=false; break; };
                if val > score { score=val; winner=m.p; }
            }
            // Never replace the last fully completed iteration with a partial one.
            if !finished { break; }
            best=winner; completed=depth;
            if score >= MATE_THRESHOLD { break; }
        }
    }
    if cancel.load(Ordering::Relaxed) { return None; }
    Some(SearchResult { pos: best, depth: completed, nodes: search.nodes, elapsed_ms: start.elapsed().as_millis() as u64 })
}
#[cfg(test)]
mod tests {
    use super::*;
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
        let lines=Lines::new(); let mut b=Board::default(); b.put(7*N+7,Side::X);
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
                    assert_eq!(p.has_win(s),(0..AREA).any(|q| b.would_win(q,s)));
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
            assert_eq!(p.total,rebuild.total);
            assert_eq!(p.win_counts,rebuild.win_counts);
            assert_eq!(p.line_wins,rebuild.line_wins);
            let near: Vec<_> = (0..AREA).filter(|&q| p.b.empty(q) && p.nearby[q]>0).collect();
            if p.b.count()>0 { assert_eq!(near,p.b.legal_nearby()); }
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
}
