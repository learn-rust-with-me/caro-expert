//! P006.5: 40 new openings, both colors, two frozen opponents, single-lane 1700 ms.
#[allow(dead_code)]
#[path = "../crates/caro-expert-core/src/board.rs"]
mod board;
#[allow(dead_code)]
#[path = "support/engine_p0064.rs"]
mod candidate;
#[allow(dead_code)]
#[path = "support/engine_p0063.rs"]
mod p0063;
#[allow(dead_code)]
#[path = "support/engine_v02.rs"]
mod p000;
use board::{Board, Outcome, Side, AREA};
use std::{io::{self, Write}, sync::atomic::AtomicBool, time::{Duration, Instant}};

const OPENINGS: usize = 40;
const PER_SHARD: usize = 5;
const SEED: u64 = 6502026;
const CANDIDATE_SHA: &str = "ac6feb398c1d3580d5f0801d4ef320e15ba10caf";
const P0063_SHA: &str = "445512883ae1f802afc6706aaaf061b095d5f08f";
const P000_SHA: &str = "174c920a1eb9321ef1a03da05cef7256d3232223";

#[derive(Clone, Copy)]
enum Opponent { P0063, P000 }
impl Opponent {
    fn parse(s: &str) -> Self { match s { "p0063" => Self::P0063, "p000" => Self::P000, _ => panic!("unknown opponent") } }
    fn name(self) -> &'static str { match self { Self::P0063 => "p0063", Self::P000 => "p000" } }
    fn sha(self) -> &'static str { match self { Self::P0063 => P0063_SHA, Self::P000 => P000_SHA } }
}
fn parse_suite(s: &str) -> Vec<Vec<usize>> {
    s.lines().filter(|l| !l.is_empty()).map(|l| l.split(',').map(|q| q.parse().expect("opening index")).collect()).collect()
}
fn suite() -> Vec<Vec<usize>> { parse_suite(include_str!("support/p0065_openings.csv")) }
fn setup(moves: &[usize]) -> (Board, Side) {
    assert!((4..=9).contains(&moves.len()));
    let mut b = Board::default();
    let mut s = Side::X;
    for &q in moves {
        assert!(b.put(q, s), "illegal opening");
        assert_eq!(b.outcome(q, s), Outcome::Playing, "terminal opening");
        s = s.other();
    }
    for side in [Side::X, Side::O] {
        assert!(!(0..AREA).any(|q| b.would_win(q, side)), "immediate win in opening");
    }
    (b, s)
}
#[derive(Debug)]
struct Turn {
    pos: usize, wall_us: u128, engine_ms: u64, depth: u8, nodes: u64,
    qnodes: Option<u64>, tactical: Option<u64>, proof: Option<u8>, kind: &'static str,
}
fn choose(b: &Board, s: Side, ours: bool, opponent: Opponent, cancel: &AtomicBool) -> Turn {
    let budget = Duration::from_millis(candidate::BUDGET_MS);
    let start = Instant::now();
    if ours {
        let r = candidate::best_move_with_budget(b, s, cancel, budget).expect("candidate move");
        Turn { pos: r.pos, wall_us: start.elapsed().as_micros(), engine_ms: r.elapsed_ms,
            depth: r.depth, nodes: r.nodes, qnodes: Some(r.qnodes), tactical: Some(r.tactical_nodes),
            proof: Some(r.proven_plies.unwrap_or(0)), kind: match r.kind {
                candidate::SearchKind::Immediate => "Immediate", candidate::SearchKind::Vcf => "VCF",
                candidate::SearchKind::Vct => "VCT", candidate::SearchKind::Strategic => "PVS",
            } }
    } else {
        match opponent {
            Opponent::P0063 => {
                let r = p0063::best_move_with_budget(b, s, cancel, budget).expect("P0063 move");
                Turn { pos: r.pos, wall_us: start.elapsed().as_micros(), engine_ms: r.elapsed_ms,
                    depth: r.depth, nodes: r.nodes, qnodes: Some(r.qnodes), tactical: Some(r.tactical_nodes),
                    proof: Some(r.proven_plies.unwrap_or(0)), kind: match r.kind {
                        p0063::SearchKind::Immediate => "Immediate", p0063::SearchKind::Vcf => "VCF",
                        p0063::SearchKind::Vct => "VCT", p0063::SearchKind::Strategic => "PVS",
                    } }
            }
            Opponent::P000 => {
                let r = p000::best_move_with_budget(b, s, cancel, budget).expect("P000 move");
                Turn { pos: r.pos, wall_us: start.elapsed().as_micros(), engine_ms: r.elapsed_ms,
                    depth: r.depth, nodes: r.nodes, qnodes: None, tactical: None, proof: None, kind: "NA" }
            }
        }
    }
}
fn join<T: std::fmt::Display>(items: impl Iterator<Item = T>) -> String {
    items.map(|x| x.to_string()).collect::<Vec<_>>().join(";")
}
fn opt<T: std::fmt::Display>(x: Option<T>) -> String { x.map(|v| v.to_string()).unwrap_or_else(|| "-".into()) }
fn game(pair: usize, opening: &[usize], ours: Side, opponent: Opponent) {
    candidate::clear_order_cache();
    p0063::clear_order_cache();
    let (mut b, mut side) = setup(opening);
    let mut moves = opening.to_vec();
    let mut turns = Vec::new();
    let cancel = AtomicBool::new(false);
    let start = Instant::now();
    let mut result = "cap";
    while b.count() < AREA {
        let t = choose(&b, side, side == ours, opponent, &cancel);
        let q = t.pos;
        assert!(b.put(q, side), "illegal engine move");
        moves.push(q);
        turns.push(t);
        match b.outcome(q, side) {
            Outcome::Won(w) => { result = if w == ours { "win" } else { "loss" }; break; }
            Outcome::Draw => { result = "draw"; break; }
            Outcome::Playing => side = side.other(),
        }
    }
    let wall = start.elapsed().as_micros();
    println!("{pair},{},{result},{},{},{wall},{},{},{},{},{},{},{},{},{}",
        ours.mark(), moves.len(), opening.len(), join(moves.iter()),
        join(turns.iter().map(|t| t.wall_us)), join(turns.iter().map(|t| t.engine_ms)),
        join(turns.iter().map(|t| t.depth)), join(turns.iter().map(|t| t.nodes)),
        join(turns.iter().map(|t| opt(t.qnodes))), join(turns.iter().map(|t| opt(t.tactical))),
        join(turns.iter().map(|t| opt(t.proof))), join(turns.iter().map(|t| t.kind)));
    io::stdout().flush().expect("flush game evidence");
}
fn main() {
    let mut args = std::env::args().skip(1);
    let opponent = Opponent::parse(&args.next().expect("opponent p0063 or p000"));
    let shard: usize = args.next().expect("shard 0..7").parse().expect("shard number");
    assert!(shard < OPENINGS / PER_SHARD && args.next().is_none());
    assert_eq!(candidate::BUDGET_MS, 1700);
    assert_eq!(p0063::BUDGET_MS, candidate::BUDGET_MS);
    assert_eq!(p000::BUDGET_MS, candidate::BUDGET_MS);
    assert_eq!(candidate::MAX_DEPTH, 12);
    assert_eq!(p0063::MAX_DEPTH, 12);
    assert_eq!(p000::MAX_DEPTH, 12);
    assert_eq!(candidate::TACTICAL_MAX_PLY, 24);
    assert_eq!(p0063::TACTICAL_MAX_PLY, 24);
    let suite = suite();
    assert_eq!(suite.len(), OPENINGS);
    let (warm, s) = setup(&suite[0]);
    let _ = candidate::candidates(&warm, s, 16);
    match opponent { Opponent::P0063 => { let _ = p0063::candidates(&warm, s, 16); },
        Opponent::P000 => { let _ = p000::candidates(&warm, s, 16); } }
    let head = std::env::var("GITHUB_SHA").expect("exact head required");
    println!("meta,head={head},candidate={CANDIDATE_SHA},opponent={},opponent_sha={},seed={SEED},shard={shard},budget_ms=1700,max_plies=225,mode=single", opponent.name(), opponent.sha());
    println!("pair,candidate_side,result,plies,opening_len,game_wall_us,moves,wall_us,engine_ms,depth,nodes,qnodes,tactical_nodes,proof,kind");
    for pair in shard * PER_SHARD + 1..=(shard + 1) * PER_SHARD {
        let colors = if pair % 2 == 1 { [Side::X, Side::O] } else { [Side::O, Side::X] };
        for color in colors { game(pair, &suite[pair - 1], color, opponent); }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn canonical(moves: &[usize]) -> [Vec<usize>; 2] {
        let mut keys = Vec::new();
        for mirror in [false, true] {
            for rot in 0..4 {
                let mut k = [Vec::new(), Vec::new()];
                for (i, &q) in moves.iter().enumerate() {
                    let mut y = (q / 15) as i32 - 7;
                    let mut x = (q % 15) as i32 - 7;
                    if mirror { x = -x; }
                    for _ in 0..rot { (x, y) = (-y, x); }
                    k[i % 2].push(((y + 7) * 15 + x + 7) as usize);
                }
                for side in &mut k { side.sort_unstable(); }
                keys.push(k);
            }
        }
        keys.into_iter().min().unwrap()
    }
    #[test]
    fn suite_is_legal_unique_balanced_and_new() {
        let old = parse_suite(include_str!("support/p0062_openings.csv"));
        let mut keys: std::collections::HashSet<_> = old.iter().map(|m| canonical(m)).collect();
        let suite = suite();
        assert_eq!(suite.len(), 40);
        let mut x = 0;
        for m in &suite {
            let (_, side) = setup(m);
            if side == Side::X { x += 1; }
            assert!(keys.insert(canonical(m)));
        }
        assert_eq!(x, 20);
    }
    #[test]
    fn canonical_preserves_colors_and_rotations() {
        assert_eq!(canonical(&[112, 113, 97, 98]), canonical(&[112, 127, 113, 128]));
        assert_ne!(canonical(&[112, 113, 97, 98]), canonical(&[113, 112, 98, 97]));
    }
}
