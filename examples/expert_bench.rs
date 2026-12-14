//! Run with: cargo run --release --example expert_bench -- --strict
use caro_iced::{board::{Board, Outcome, Side, N}, engine};
use std::{sync::atomic::AtomicBool, time::Instant};

fn main() {
    let strict = std::env::args().any(|a| a == "--strict");
    let cases: &[(&str, &[usize])] = &[
        ("opening", &[112, 113]),
        ("early", &[112, 113, 97, 127, 111, 98, 126, 114]),
        ("midgame-a", &[112, 113, 97, 127, 111, 98, 126, 114, 83, 142, 141, 81, 128, 96, 110, 143]),
        ("midgame-b", &[112, 96, 113, 111, 98, 127, 97, 114, 83, 142, 126, 81, 129, 110, 95, 130]),
    ];
    println!("case,run,depth,nodes,engine_ms,wall_ms,nodes_per_sec,row,col");
    let mut worst = 0u128;
    let mut searched = 0usize;
    for &(name,moves) in cases {
        let mut b=Board::default();
        let mut side=Side::X;
        for &p in moves {
            assert!(b.put(p,side));
            assert_eq!(b.outcome(p,side),Outcome::Playing,"fixture {name}");
            side=side.other();
        }
        for run in 1..=2 {
            let start=Instant::now();
            let r=engine::best_move(&b,side,&AtomicBool::new(false)).expect("legal move");
            let wall=start.elapsed();
            assert!(b.empty(r.pos));
            assert!(r.depth<=engine::MAX_DEPTH);
            if r.nodes>0 { searched+=1; }
            worst=worst.max(wall.as_millis());
            let nps=(r.nodes as f64 / wall.as_secs_f64().max(0.000001)) as u64;
            println!("{name},{run},{},{},{},{},{nps},{},{}",r.depth,r.nodes,r.elapsed_ms,wall.as_millis(),r.pos/N+1,r.pos%N+1);
        }
    }
    println!("worst_wall_ms={worst}, searched_runs={searched}, budget_ms={}",engine::BUDGET_MS);
    assert!(searched>=4,"benchmark must contain nontrivial search positions");
    if strict { assert!(worst<=2000,"2 second wall-clock target missed: {worst} ms"); }
}
