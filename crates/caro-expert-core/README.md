# caro-expert-core

[Hướng dẫn tiếng Việt](#tiếng-việt)

Board rules and a Rust search engine for freestyle Caro (Gomoku). The library
uses only the Rust standard library. Board sizes range from 9×9 to 19×19, with
15×15 as the default. Five or more consecutive stones win in any direction.

## Add the dependency

From another Rust project, point Cargo to the crate in your local checkout.
Adjust the path relative to that project's manifest.

```toml
[dependencies]
caro-expert-core = { path = "../caro-iced/crates/caro-expert-core" }
```

## Play a turn

```rust
use caro_expert_core::{
    board::{Board, Outcome, Side},
    engine,
};
use std::sync::atomic::AtomicBool;

let mut board = Board::with_size(15);
let cancel = AtomicBool::new(false);
let opening = board.index(7, 7).unwrap();
assert!(board.put(opening, Side::X));
assert_eq!(board.outcome(opening, Side::X), Outcome::Playing);

let turn = Side::X.other();
let suggestion = engine::best_move_with_depth(&board, turn, &cancel, 2)
    .expect("an uncancelled search on this open board returns a move");
assert!(board.put(suggestion.pos, turn));
assert_eq!(board.outcome(suggestion.pos, turn), Outcome::Playing);
```

Move positions are zero-based row-major indices. Use `Board::index(row, col)`
to convert coordinates for the current board size. To convert an index back,
use `pos / board.size()` for the row and `pos % board.size()` for the column.

The caller tracks whose turn it is, checks `Board::outcome` after each move,
and ends play on a win or draw. Use `Board::remove` to undo a placement and
update the caller's turn and move history accordingly.

## Search for a move

| API | Purpose |
| --- | --- |
| `engine::best_move` | Choose a move with the standard search budget. |
| `engine::best_move_with_depth` | Cap the strategic depth while keeping the standard budget and tactical checks. |
| `engine::forced` | Find a win in one move or the unique block against an opponent's win in one. |
| `engine::candidates` | Get a ranked shortlist of candidate cells. Critical moves can make it longer than the requested limit. |

Search is synchronous. Run it off the UI thread in an interactive program.
Start each search with a clear cancellation flag and set it from the controlling
thread to stop the search. A search that observes cancellation returns `None`.

`SearchResult::depth` reports the last completed strategic iteration.
Immediate and tactical results can return depth zero. `SearchResult::proven_plies`
is populated only when the engine has a proof of a win.

## Build the API reference

Run these commands from the repository root to open the API documentation
and to test the Rust examples.

```sh
cargo doc --locked -p caro-expert-core --no-deps --open
cargo test --locked -p caro-expert-core --doc
```

The crate is licensed under Apache-2.0.

## Tiếng Việt

`caro-expert-core` cung cấp bàn cờ, luật Caro tự do và engine tìm nước đi.
Crate chỉ dùng thư viện chuẩn Rust. Bàn cờ vuông có kích thước từ 9×9 đến 19×19,
mặc định là 15×15. Bên nào xếp được ít nhất năm quân liên tiếp theo hàng ngang,
dọc hoặc chéo sẽ thắng.

### Thêm dependency

Trong `Cargo.toml` của dự án sử dụng thư viện, trỏ `path` đến thư mục crate
trong bản sao mã nguồn trên máy. Đường dẫn tính từ tệp `Cargo.toml` đó.

```toml
[dependencies]
caro-expert-core = { path = "../caro-iced/crates/caro-expert-core" }
```

### Chơi một lượt

```rust
use caro_expert_core::{board::{Board, Outcome, Side}, engine};
use std::sync::atomic::AtomicBool;

let mut board = Board::with_size(9);
let first = board.index(4, 4).unwrap();
assert!(board.put(first, Side::X));
assert_eq!(board.outcome(first, Side::X), Outcome::Playing);

let side = Side::X.other();
let cancel = AtomicBool::new(false);
let reply = engine::best_move_with_depth(&board, side, &cancel, 2).unwrap();
assert!(board.put(reply.pos, side));
assert_eq!(board.outcome(reply.pos, side), Outcome::Playing);
```

`Board::index(hàng, cột)` nhận tọa độ bắt đầu từ 0 và trả về chỉ số ô theo
thứ tự từng hàng. Đổi ngược một chỉ số `pos` bằng phép chia `pos / board.size()`
để lấy hàng và phép chia dư `pos % board.size()` để lấy cột. Ứng dụng quản lý
lượt chơi, kiểm tra `Board::outcome` sau mỗi lần đặt quân và dừng ván khi có
bên thắng hoặc hòa. Khi hoàn tác, gọi `Board::remove` rồi cập nhật lượt chơi
và lịch sử nước đi.

### Tìm nước đi

| API | Cách dùng |
| --- | --- |
| `engine::best_move` | Tìm nước đi với ngân sách thời gian mặc định. |
| `engine::best_move_with_depth` | Giới hạn độ sâu tìm kiếm chiến lược và vẫn kiểm tra chiến thuật. |
| `engine::forced` | Tìm nước thắng ngay hoặc ô duy nhất chặn đối thủ thắng ngay. |
| `engine::candidates` | Lấy danh sách ô gợi ý theo thứ tự ưu tiên. Số ô có thể vượt giới hạn yêu cầu khi có nước quan trọng về chiến thuật. |

Tìm kiếm chạy đồng bộ. Với ứng dụng có giao diện, chạy engine trên luồng xử lý
riêng và đặt cờ `AtomicBool` thành `true` để yêu cầu hủy. Hàm tìm kiếm trả về
`None` khi nhận được yêu cầu hủy.

`SearchResult::depth` là độ sâu chiến lược đã hoàn tất. Kết quả từ nước đi
tức thời hoặc tìm kiếm chiến thuật có thể có độ sâu bằng 0.
`SearchResult::proven_plies` chỉ có giá trị khi engine chứng minh được đường thắng.

### Mở Rustdoc và kiểm tra ví dụ

Chạy từ thư mục gốc của kho mã nguồn.

```sh
cargo doc --locked -p caro-expert-core --no-deps --open
cargo test --locked -p caro-expert-core --doc
```

Crate dùng giấy phép Apache-2.0.
