//! P006.2: forty full-budget games in twenty color-swapped opening pairs.
#[allow(dead_code)]
#[path="../crates/caro-expert-core/src/board.rs"]
mod board;
#[allow(dead_code)]
#[path="support/engine_v02.rs"]
mod baseline;
#[allow(dead_code)]
#[path="support/engine_p0061.rs"]
mod engine;
use board::{Board,Side,Outcome,AREA};
use std::{io::{self,Write},sync::atomic::AtomicBool,time::{Duration,Instant}};
const BASELINE_SHA:&str="174c920a1eb9321ef1a03da05cef7256d3232223";
const OPENING_SEED:u64=42;
const OPENING_COUNT:usize=20;
fn openings()->Vec<Vec<usize>>{
    include_str!("support/p0062_openings.csv").lines().filter(|l|!l.is_empty())
        .map(|line|line.split(',').map(|s|s.parse().expect("opening index")).collect()).collect()
}
fn setup(moves:&[usize])->(Board,Side){
    assert!(matches!(moves.len(),4|6|8));
    let mut b=Board::default();let mut side=Side::X;
    for &q in moves{
        assert!(b.put(q,side),"illegal opening");assert_eq!(b.outcome(q,side),Outcome::Playing,"terminal opening");
        side=side.other();
    }
    for s in [Side::X,Side::O]{
        assert!(!(0..AREA).any(|q|b.would_win(q,s)),"opening has immediate win");
    }
    (b,side)
}
struct Config{start_pair:usize,pairs:usize,budget_ms:u64,max_plies:usize}
fn config()->Config{
    let mut c=Config{start_pair:1,pairs:OPENING_COUNT,budget_ms:engine::BUDGET_MS,max_plies:AREA};
    let mut args=std::env::args().skip(1);
    while let Some(arg)=args.next(){
        let v=args.next().unwrap_or_else(||panic!("missing value for {arg}"));
        match arg.as_str(){
            "--start-pair"=>c.start_pair=v.parse().expect("start pair"),
            "--pairs"=>c.pairs=v.parse().expect("pairs"),
            "--budget-ms"=>c.budget_ms=v.parse().expect("budget"),
            "--max-plies"=>c.max_plies=v.parse().expect("cap"),
            _=>panic!("unknown option {arg}"),
        }
    }
    assert!((1..=OPENING_COUNT).contains(&c.start_pair));
    assert!((1..=OPENING_COUNT+1-c.start_pair).contains(&c.pairs));
    assert!((1..=engine::BUDGET_MS).contains(&c.budget_ms));
    assert!((8..=AREA).contains(&c.max_plies));c
}
fn join<T:std::fmt::Display>(items:&[T])->String{
    items.iter().map(ToString::to_string).collect::<Vec<_>>().join(";")
}
fn game(pair:usize,opening:&[usize],candidate:Side,c:&Config){
    engine::clear_order_cache();
    let (mut b,mut side)=setup(opening);
    let mut moves=opening.to_vec();let mut times=Vec::new();
    let mut c_depths=Vec::new();let mut c_proofs=Vec::new();let mut b_depths=Vec::new();
    let mut c_nodes=0u64;let mut b_nodes=0u64;
    let cancel=AtomicBool::new(false);let budget=Duration::from_millis(c.budget_ms);
    let start=Instant::now();let mut result="cap";
    while b.count()<c.max_plies{
        let t=Instant::now();
        let q=if side==candidate{
            let r=engine::best_move_with_budget(&b,side,&cancel,budget).expect("candidate move");
            times.push(t.elapsed().as_micros());
            c_nodes+=r.nodes+r.tactical_nodes;c_depths.push(r.depth);c_proofs.push(r.proven_plies.unwrap_or(0));r.pos
        }else{
            let r=baseline::best_move_with_budget(&b,side,&cancel,budget).expect("baseline move");
            times.push(t.elapsed().as_micros());
            b_nodes+=r.nodes;b_depths.push(r.depth);r.pos
        };
        assert!(b.put(q,side),"illegal engine move");
        moves.push(q);
        match b.outcome(q,side){
            Outcome::Won(w)=>{result=if w==candidate{"win"}else{"loss"};break;}
            Outcome::Draw=>{result="draw";break;}
            Outcome::Playing=>side=side.other(),
        }
    }
    let wall=start.elapsed().as_micros();
    println!("{pair},{},{result},{},{},{wall},{c_nodes},{b_nodes},{},{},{},{},{}",
        candidate.mark(),moves.len(),opening.len(),join(&moves),join(&times),
        join(&c_depths),join(&c_proofs),join(&b_depths));
    io::stdout().flush().expect("flush game evidence");
}
fn main(){
    let c=config();let suite=openings();assert_eq!(suite.len(),OPENING_COUNT);
    // Warm shared immutable pattern tables on both engines before timing.
    let (warm,side)=setup(&suite[0]);let _=baseline::candidates(&warm,side,16);let _=engine::candidates(&warm,side,16);
    let sha=std::env::var("GITHUB_SHA").unwrap_or_else(|_|"local-unpinned".into());
    println!("meta,baseline={BASELINE_SHA},candidate={sha},seed={OPENING_SEED},start_pair={},pairs={},budget_ms={},max_plies={},mode=single",
        c.start_pair,c.pairs,c.budget_ms,c.max_plies);
    println!("pair,candidate_side,result,plies,opening_len,game_wall_us,candidate_nodes,baseline_nodes,moves,move_wall_us,candidate_depths,candidate_proofs,baseline_depths");
    for pair in c.start_pair..c.start_pair+c.pairs{
        // Counterbalance which candidate color is played first.
        let colors=if pair%2==1{[Side::X,Side::O]}else{[Side::O,Side::X]};
        for side in colors{game(pair,&suite[pair-1],side,&c);}
    }
}
#[cfg(test)]
mod suite_tests{
    use super::*;
    #[test] fn twenty_balanced_openings_are_legal(){
        let suite=openings();assert_eq!(suite.len(),20);
        let mut hashes=std::collections::HashSet::new();
        for opening in suite{let (b,s)=setup(&opening);assert_eq!(s,Side::X);assert!(hashes.insert(b.hash));}
    }
}
