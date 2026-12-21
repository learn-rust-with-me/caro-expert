#![doc = include_str!("../README.md")]

/// Board state, placement, and freestyle Caro win and draw detection.
///
/// Use [`Board::index`](board::Board::index) to convert coordinates for a
/// particular board size. Use [`Board::outcome`](board::Board::outcome) after
/// placing a move to decide whether play continues.
///
/// Dùng [`Board::index`](board::Board::index) để đổi tọa độ hàng, cột
/// sang chỉ số ô. Sau khi đặt quân, gọi [`Board::outcome`](board::Board::outcome)
/// để kiểm tra ván còn tiếp tục hay đã kết thúc.
pub mod board;
/// Move ranking, immediate tactics, and cancellable synchronous search.
///
/// Start with [`best_move`](engine::best_move) or use
/// [`best_move_with_depth`](engine::best_move_with_depth) to cap strategic
/// search. [`forced`](engine::forced) checks immediate wins and unique blocks,
/// while [`candidates`](engine::candidates) returns a ranked shortlist.
///
/// Dùng [`best_move`](engine::best_move) để tìm nước đi, hoặc
/// [`best_move_with_depth`](engine::best_move_with_depth) để giới hạn độ sâu
/// tìm kiếm chiến lược. [`forced`](engine::forced) kiểm tra nước thắng ngay
/// và nước chặn duy nhất. [`candidates`](engine::candidates) xếp hạng các ô gợi ý.
pub mod engine;
