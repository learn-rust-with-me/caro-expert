// Built by depth-match.ps1 with engine sources from the working tree and v1.0.
#![allow(dead_code)]
mod board;
mod current;
mod previous;
mod twelve {
    include!("current.rs");
}
use board::{AREA, Board, Outcome, Side};
use std::{
    sync::atomic::AtomicBool,
    time::{Duration, Instant},
};

fn main() {
    let cancel = AtomicBool::new(false);
    println!(
        "opponent,opening,candidate_color,ply,player,move,depth,ms,missed_win_or_block,result"
    );
    for opponent in ["12ply", "v1.0"] {
        let openings: &[&[usize]] = &[
            &[112, 113],
            &[112, 96, 113, 111],
            &[112, 128, 98, 126],
            &[112, 97, 126, 114],
            &[96, 128, 80, 144],
            &[111, 127, 95, 141],
        ];
        for (opening, moves) in openings.iter().enumerate() {
            for candidate in [Side::X, Side::O] {
                current::clear_order_cache();
                previous::clear_order_cache();
                twelve::clear_order_cache();
                let mut board = Board::default();
                let mut side = Side::X;
                for &q in *moves {
                    assert!(board.put(q, side));
                    side = side.other();
                }
                loop {
                    let forced = current::forced(&board, side);
                    let at = Instant::now();
                    let (q, d) = if side == candidate {
                        let r = current::best_move_with_depth(&board, side, &cancel, 20).unwrap();
                        (r.pos, r.depth)
                    } else if opponent == "12ply" {
                        let r = twelve::best_move_with_depth(&board, side, &cancel, 12).unwrap();
                        (r.pos, r.depth)
                    } else {
                        let r = previous::best_move_with_budget(
                            &board,
                            side,
                            &cancel,
                            Duration::from_millis(current::BUDGET_MS),
                        )
                        .unwrap();
                        (r.pos, r.depth)
                    };
                    let ms = at.elapsed().as_millis();
                    let missed = forced.is_some_and(|p| p != q && !board.would_win(q, side));
                    assert!(board.put(q, side));
                    let result = board.outcome(q, side);
                    println!(
                        "{opponent},{opening},{candidate:?},{},{side:?},{q},{d},{ms},{missed},{result:?}",
                        board.count()
                    );
                    if result != Outcome::Playing {
                        break;
                    }
                    assert!(board.count() < AREA);
                    side = side.other();
                }
            }
        }
    }
}
