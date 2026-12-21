//! Same-process, alternating-order fixed-depth A/B benchmark.
#[allow(dead_code)]
#[path="../crates/caro-expert-core/src/board.rs"]
mod board;
#[allow(dead_code)]
mod before{
    include!("support/engine_p006.rs");
    include!("support/fixed_depth.inc.rs");
}
#[allow(dead_code)]
mod after{
    include!("../crates/caro-expert-core/src/engine.rs");
    include!("support/fixed_depth.inc.rs");
}
use board::{Board,Side,Outcome};
use std::time::Instant;
const CASES: &[(&str, &[usize])] = &[
        ("opening", &[112, 113]),
        ("early", &[112, 113, 97, 127, 111, 98, 126, 114]),
        ("midgame-a", &[112, 113, 97, 127, 111, 98, 126, 114, 83, 142, 141, 81, 128, 96, 110, 143]),
        ("midgame-b", &[112, 96, 113, 111, 98, 127, 97, 114, 83, 142, 126, 81, 129, 110, 95, 130]),
        ("screenshot", &[82, 68, 96, 80, 110, 97, 112, 98, 124, 111, 126, 127, 128, 138]),
        ("vcf-chain", &[109,108,110,0,111,14,67,210,82,224]),
        ("vct-cross", &[111,0,113,14,97,210,127,224]),
        ("quiet-midgame-16", &[112,113,129,130,146,116,82,125,93,138,100,99,114,101,66,84]),
        ("quiet-midgame-22", &[112,113,84,142,85,56,97,174,125,111,153,108,66,158,70,141,127,78,95,81,138,48]),
        ("quiet-midgame-28", &[112,113,126,84,116,114,69,53,71,81,56,70,96,98,54,141,170,154,127,85,159,97,50,160,143,125,153,146]),
    ];

fn setup(name:&str,moves:&[usize])->(Board,Side){
    let mut b=Board::default();let mut side=Side::X;
    for &q in moves{assert!(b.put(q,side),"illegal {name}");assert_eq!(b.outcome(q,side),Outcome::Playing);side=side.other();}
    (b,side)
}
type Fixed=(i32,usize,u64,u64);
fn timed(f:impl FnOnce()->Fixed)->(Fixed,u128){
    let start=Instant::now();let r=f();(r,start.elapsed().as_nanos().max(1))
}
fn main(){
    let (warm,side)=setup("warm",CASES[0].1);
    assert_eq!(before::fixed_depth(&warm,side,2),after::fixed_depth(&warm,side,2));
    println!("baseline_engine=4fb87af40843996454664175e3bd39c3e5191863,cache_engine=fb17bc77cf5db40c1e754be76e0cc515cec20229,depth=6,repeats=5,protocol=alternating_ab_ba");
    println!("case,repeat,order,depth,score,pos,nodes,qnodes,before_ns,after_ns,speedup");
    let mut total_before=0u128;let mut total_after=0u128;let mut comparisons=0;
    for &(name,moves) in CASES{
        if !matches!(name,"opening"|"early"|"screenshot"|"quiet-midgame-16"){continue;}
        let (b,side)=setup(name,moves);
        let mut ratios=Vec::new();
        for run in 0..5{
            let ((a,ta),(z,tz))=if run%2==0{
                let a=timed(||before::fixed_depth(&b,side,6));
                let z=timed(||after::fixed_depth(&b,side,6));(a,z)
            }else{
                let z=timed(||after::fixed_depth(&b,side,6));
                let a=timed(||before::fixed_depth(&b,side,6));(a,z)
            };
            assert_eq!(a,z,"fixed-depth score/move/node mismatch {name} repeat {run}");
            total_before+=ta;total_after+=tz;comparisons+=1;
            let ratio=ta as f64/tz as f64;ratios.push(ratio);
            println!("{name},{},{},6,{},{},{},{},{ta},{tz},{ratio:.6}",run+1,if run%2==0{"AB"}else{"BA"},a.0,a.1,a.2,a.3);
        }
        ratios.sort_by(f64::total_cmp);
        println!("case_median_speedup,{name},{:.6}",ratios[2]);
    }
    assert_eq!(comparisons,20);
    println!("cache_ab_comparisons={comparisons},exact_score_move_node_matches={comparisons},before_ns={total_before},after_ns={total_after},aggregate_speedup={:.6}",total_before as f64/total_after as f64);
}
#[cfg(test)]
mod ab_tests{
    use super::*;
    #[test] fn shallow_fixed_depth_identical(){
        let (b,side)=setup("opening",CASES[0].1);
        assert_eq!(before::fixed_depth(&b,side,2),after::fixed_depth(&b,side,2));
    }
}
