//! Run with: cargo run --release --example expert_bench -- --strict --depth 13
use caro_iced::{board::{Board, Outcome, Side, N}, engine};
use std::{sync::atomic::AtomicBool, time::Instant};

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
    let mut b=Board::default();
    let mut side=Side::X;
    for &p in moves{
        assert!(b.put(p,side),"illegal fixture {name}");
        assert_eq!(b.outcome(p,side),Outcome::Playing,"terminal fixture {name}");
        side=side.other();
    }
    (b,side)
}

fn main() {
    let strict = std::env::args().any(|a| a == "--strict");
    let parallel = std::env::args().any(|a| a == "--parallel");
    let mut args = std::env::args();
    let depth = if args.any(|a| a == "--depth") {
        assert!(!parallel, "--depth requires single-lane search");
        args.next().and_then(|s| s.parse::<u8>().ok())
            .filter(|d| (1..=engine::MAX_DEPTH).contains(d))
            .expect("--depth requires a supported ply count")
    } else {
        engine::MAX_DEPTH
    };
    println!("case,run,kind,depth,proven_plies,nodes,qnodes,tactical_nodes,engine_ms,wall_ms,nodes_per_sec,row,col");
    let mut worst = 0u128;
    let mut searched = 0usize;
    let mut proven = 0usize;
    for &(name,moves) in CASES {
        let (b,side)=setup(name,moves);
        for run in 1..=2 {
            let start=Instant::now();
            let cancel=AtomicBool::new(false);
            let r = if parallel {
                engine::best_move_parallel(&b,side,&cancel)
            } else {
                engine::best_move_with_depth(&b,side,&cancel,depth)
            }.expect("legal move");
            let wall=start.elapsed();
            assert!(b.empty(r.pos));
            assert!(r.depth<=depth);
            if r.nodes>0 { searched+=1; }
            if let Some(plies)=r.proven_plies { assert!(plies<=engine::TACTICAL_MAX_PLY); proven+=1; }
            worst=worst.max(wall.as_millis());
            let nps=((r.nodes+r.tactical_nodes) as f64 / wall.as_secs_f64().max(0.000001)) as u64;
            let proof=r.proven_plies.map(|p|p.to_string()).unwrap_or_default();
            println!("{name},{run},{},{},{proof},{},{},{},{},{},{nps},{},{}",r.kind.label(),r.depth,r.nodes,r.qnodes,r.tactical_nodes,r.elapsed_ms,wall.as_millis(),r.pos/N+1,r.pos%N+1);
        }
    }
    println!("worst_wall_ms={worst}, pvs_runs={searched}, proven_runs={proven}, budget_ms={}",engine::BUDGET_MS);
    assert!(searched>=2,"benchmark must contain nontrivial PVS positions");
    if strict {
        let limit = u128::from(engine::BUDGET_MS) + 100;
        assert!(worst <= limit, "wall time {worst} ms exceeds {limit} ms including scheduling margin");
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn every_benchmark_fixture_is_legal_and_nonterminal(){
        for &(name,moves) in CASES{
            let (b,side)=setup(name,moves);
            assert_eq!(b.count(),moves.len());
            if name.starts_with("quiet-midgame"){
                for s in [side,side.other()]{
                    assert!(!(0..N*N).any(|p|b.empty(p)&&b.would_win(p,s)),"quiet fixture has immediate win: {name}");
                }
            }
        }
    }
}
