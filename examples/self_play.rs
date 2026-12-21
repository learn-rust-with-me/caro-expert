//! Color-swapped, equal-budget comparison against the P000 engine.
//! These modules share the exact Board implementation; no dependencies added.
#[allow(dead_code)]
#[path="../crates/caro-expert-core/src/board.rs"]
mod board;
#[allow(dead_code)]
#[path="support/engine_v02.rs"]
mod baseline;
#[allow(dead_code)]
#[path="../crates/caro-expert-core/src/engine.rs"]
mod engine;

use board::{Board,Outcome,Side,AREA};
use std::{sync::atomic::AtomicBool,time::{Duration,Instant}};

const BASELINE_SHA:&str="174c920a1eb9321ef1a03da05cef7256d3232223";
const OPENINGS:&[&[usize]]=&[
    &[112,113], &[112,96,113,111], &[112,97,126,114],
    &[112,128,98,126], &[112,111,127,97], &[112,129,96,113],
    &[112,113,97,127,111,98,126,114],
];

fn next(seed:&mut u64)->u64{
    *seed=seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    *seed>>32
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum ResultKind{Win,Loss,Draw,Cap}
impl ResultKind{
    fn label(self)->&'static str{match self{Self::Win=>"win",Self::Loss=>"loss",Self::Draw=>"draw",Self::Cap=>"cap"}}
    fn score(self)->Option<f64>{match self{Self::Win=>Some(1.0),Self::Loss=>Some(0.0),Self::Draw=>Some(0.5),Self::Cap=>None}}
}
struct Config{pairs:usize,budget_ms:u64,max_plies:usize,seed:u64,parallel:bool}
fn config()->Config{
    let mut c=Config{pairs:4,budget_ms:engine::BUDGET_MS,max_plies:AREA,seed:42,parallel:false};
    let mut args=std::env::args().skip(1);
    while let Some(arg)=args.next(){
        if arg=="--parallel"{c.parallel=true;continue;}
        let value=args.next().unwrap_or_else(||panic!("missing value for {arg}"));
        match arg.as_str(){
            "--pairs"=>c.pairs=value.parse().expect("pairs"),
            "--budget-ms"=>c.budget_ms=value.parse().expect("budget-ms"),
            "--max-plies"=>c.max_plies=value.parse().expect("max-plies"),
            "--seed"=>c.seed=value.parse().expect("seed"),
            _=>panic!("unknown flag {arg}"),
        }
    }
    assert!((1..=100).contains(&c.pairs));
    // Allow replaying the original full-budget comparison as well as the live preset.
    assert!((1..=baseline::BUDGET_MS.max(engine::BUDGET_MS)).contains(&c.budget_ms));
    assert!((8..=AREA).contains(&c.max_plies));
    c
}
struct GameStats{result:ResultKind,plies:usize,max_wall_ms:u128,candidate_nodes:u64,baseline_nodes:u64,wall_ms:u128}
fn opening(moves:&[usize])->(Board,Side){
    let mut b=Board::default();let mut side=Side::X;
    for &q in moves{
        assert!(b.put(q,side));
        assert_eq!(b.outcome(q,side),Outcome::Playing,"terminal opening fixture");
        side=side.other();
    }
    (b,side)
}
fn play(moves:&[usize],candidate:Side,c:&Config)->GameStats{
    engine::clear_order_cache();
    let (mut b,mut side)=opening(moves);
    let cancel=AtomicBool::new(false);let budget=Duration::from_millis(c.budget_ms);
    let start=Instant::now();let mut max_wall_ms=0u128;
    let mut candidate_nodes=0u64;let mut baseline_nodes=0u64;
    let mut result=ResultKind::Cap;
    while b.count()<c.max_plies{
        let turn=Instant::now();
        let q=if side==candidate{
            let r=if c.parallel{engine::best_move_parallel_with_budget(&b,side,&cancel,budget)}
                else{engine::best_move_with_budget(&b,side,&cancel,budget)}.expect("candidate legal move");
            candidate_nodes+=r.nodes+r.tactical_nodes;r.pos
        }else{
            let r=baseline::best_move_with_budget(&b,side,&cancel,budget).expect("baseline legal move");
            baseline_nodes+=r.nodes;r.pos
        };
        max_wall_ms=max_wall_ms.max(turn.elapsed().as_millis());
        assert!(b.put(q,side),"illegal move");
        match b.outcome(q,side){
            Outcome::Won(w)=>{result=if w==candidate{ResultKind::Win}else{ResultKind::Loss};break;},
            Outcome::Draw=>{result=ResultKind::Draw;break;},
            Outcome::Playing=>side=side.other(),
        }
    }
    GameStats{result,plies:b.count(),max_wall_ms,candidate_nodes,baseline_nodes,wall_ms:start.elapsed().as_millis()}
}
fn pair_interval(scores:&[f64],mut seed:u64)->Option<(f64,f64)>{
    if scores.len()<2{return None;}
    let mut samples=Vec::with_capacity(2000);
    for _ in 0..2000{
        let mean=(0..scores.len()).map(|_|scores[next(&mut seed) as usize%scores.len()]).sum::<f64>()/scores.len() as f64;
        samples.push(mean);
    }
    samples.sort_by(f64::total_cmp);
    Some((samples[49],samples[1949]))
}
fn main(){
    let c=config();let mut seed=c.seed;
    let sha=std::env::var("GITHUB_SHA").unwrap_or_else(|_|"record-local-git-head".into());
    println!("baseline={BASELINE_SHA},candidate={sha},seed={},pairs={},budget_ms={},max_plies={},parallel={}",
        c.seed,c.pairs,c.budget_ms,c.max_plies,c.parallel);
    println!("pair,opening,candidate_side,result,plies,max_move_wall_ms,candidate_nodes,baseline_nodes,game_wall_ms");
    let mut counts=[0usize;4];let mut pair_scores=Vec::new();
    for pair in 0..c.pairs{
        let i=next(&mut seed) as usize%OPENINGS.len();
        let mut total=0.0;let mut complete=true;
        for candidate in [Side::X,Side::O]{
            let s=play(OPENINGS[i],candidate,&c);
            counts[match s.result{ResultKind::Win=>0,ResultKind::Loss=>1,ResultKind::Draw=>2,ResultKind::Cap=>3}]+=1;
            if let Some(v)=s.result.score(){total+=v;}else{complete=false;}
            println!("{},{},{},{},{},{},{},{},{}",pair+1,i,candidate.mark(),s.result.label(),s.plies,s.max_wall_ms,
                s.candidate_nodes,s.baseline_nodes,s.wall_ms);
        }
        if complete{pair_scores.push(total/2.0);}
    }
    println!("wins={},losses={},draws={},capped={},completed_pairs={}",counts[0],counts[1],counts[2],counts[3],pair_scores.len());
    if pair_scores.len()!=c.pairs{
        println!("strength_estimate=unavailable_censored_pairs");
    }else{
        let mean=pair_scores.iter().sum::<f64>()/pair_scores.len() as f64;
        println!("candidate_score={mean:.4}");
        if let Some((lo,hi))=pair_interval(&pair_scores,c.seed){
            println!("paired_bootstrap_95_interval={lo:.4},{hi:.4}; descriptive only, small/repeated openings and wall-time variance limit inference");
        }else{println!("paired_bootstrap_95_interval=unavailable_one_pair");}
    }
    if c.parallel{println!("parallel_node_counts=selected_lane_only");}
}
#[cfg(test)]
mod tournament_tests{
    use super::*;
    #[test] fn all_fixed_openings_are_legal(){
        for moves in OPENINGS{let (b,side)=opening(moves);assert_eq!(b.count(),moves.len());assert_eq!(side,Side::X);}
    }
    #[test] fn cap_is_not_a_draw(){
        assert_eq!(ResultKind::Cap.score(),None);assert_eq!(ResultKind::Draw.score(),Some(0.5));
    }
    #[test] fn bootstrap_respects_pair_units(){
        assert_eq!(pair_interval(&[0.5],1),None);
        assert_eq!(pair_interval(&[0.5,0.5],1),Some((0.5,0.5)));
    }
}
