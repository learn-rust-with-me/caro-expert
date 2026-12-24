<div align="center">
  <img src="snap/store/caro-expert-icon.png" width="144" alt="Biểu tượng CARO" />
  <h1>CARO</h1>
  <p><strong>Cờ Caro với kích thước bàn tùy chọn cho Windows và Linux, viết bằng Rust và Iced</strong></p>
  <p>
    <a href="https://github.com/learn-rust-with-me/caro-expert/releases/latest"><img src="https://img.shields.io/github/v/release/learn-rust-with-me/caro-expert" alt="Phiên bản mới nhất" /></a>
    <a href="https://snapcraft.io/caro-expert"><img src="https://snapcraft.io/caro-expert/badge.svg" alt="CARO trên Snap Store" /></a>
    <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache--2.0-blue" alt="Apache 2.0" /></a>
  </p>
  <p>
    <a href="#cài-đặt">Cài đặt</a> ·
    <a href="#phát-triển">Phát triển</a> ·
    <a href="RELEASE-NOTES.md">Ghi chú phát hành</a> ·
    <a href="https://github.com/learn-rust-with-me/caro-expert/issues">Báo lỗi</a>
  </p>
</div>

## Giới thiệu

**CARO** là ứng dụng desktop tiếng Việt cho cờ Caro tự do. X đi trước, bên nào xếp được ít nhất năm quân liên tiếp theo hàng ngang, dọc hoặc chéo sẽ thắng.

- Chơi với bot Rust offline, chơi hai người trên cùng máy hoặc kết nối một AI Provider tương thích.
- Chuyển giữa quân X/O trên bàn **Neon Arena** và quân đen/trắng trên bàn **Cổ điển**.
- Lưu nhiều ván theo tên, chọn một nước trong lịch sử để xem lại, phát lại ván hoặc hỏi gợi ý từ bot Rust.
- Chỉnh độ sâu bot từ 1 đến 20 ply. Mặc định là 12 ply với tối đa 3 giây suy nghĩ mỗi lượt. Độ sâu thực tế phụ thuộc thế cờ và máy.

<div align="center">
  <img src="snap/store/01-vs-rust-bot.png" width="760" alt="CARO ở chế độ Neon Arena, đấu với bot Rust" />
</div>

[Xem lại ván đấu](snap/store/02-review-game.png) · [Bàn Cổ điển](snap/store/03-classic-local-match.png)

## Cài đặt

| Nền tảng | Cách cài |
| --- | --- |
| Ubuntu 24.04 LTS amd64 | Tải gói `.deb` từ [GitHub Releases](https://github.com/learn-rust-with-me/caro-expert/releases/latest), sau đó chạy `sudo apt install ./caro-expert_1.2.4-1_amd64.deb`. |
| Linux amd64 có Snap | Chạy `sudo snap install caro-expert`. |
| Windows x64 | Tải tệp `.exe` và mở trực tiếp hoặc giải nén bản ZIP có kèm giấy phép. [GitHub Releases](https://github.com/learn-rust-with-me/caro-expert/releases/latest) |

## Sử dụng

Trong **Thiết lập → Ngôn ngữ**, chọn **Tiếng Việt** hoặc **English**. Giao diện đổi ngay trong ván đang chơi và ghi nhớ lựa chọn cho lần mở sau.

Trong tab **Thiết lập**, chọn kích thước bàn vuông từ 9×9 đến 19×19 (mặc định 15×15), rồi bấm **Ván mới** để áp dụng. Tại đây bạn cũng có thể chọn đối thủ và độ sâu bot. Tab **Nước đi** cho phép xem lịch sử và điều khiển phát lại. Trong tab **Thư viện**, đặt tên rồi lưu ván để mở lại sau. Phím **Esc** thoát chế độ toàn màn hình.

CARO tự lưu sau mỗi nước đi của người chơi, nước trả lời của bot và lần hoàn tác. Mở lại ứng dụng để tiếp tục ván tự lưu gần nhất. Khi bắt đầu ván khác, bạn có thể tìm lại ván trước trong **Thư viện** qua nhãn **(tự lưu)**. Nút **Lưu ván** vẫn cho phép giữ một bản riêng theo tên. Nếu khôi phục đúng lượt AI Provider, hãy kiểm tra cấu hình kết nối rồi nhấn **Thử lại AI**.

Ván mới lưu trong Thư viện dùng tệp `.caro`. Khi bàn dần đầy, ứng dụng có thể lưu số thứ tự của ô được chọn trong danh sách ô còn trống để tiết kiệm dung lượng. Ứng dụng tự chọn định dạng nhỏ hơn và vẫn mở được các ván JSON hoặc `.caro` cũ. Tệp dùng cách mã hóa mới cần phiên bản ứng dụng hỗ trợ `.caro` v2.

Chế độ **AI Provider (local)** hỗ trợ Ollama và API tương thích OpenAI. Khi cần cấu hình URL, model hoặc timeout, xem [hướng dẫn AI Provider](docs/P007_AI_PROVIDER.md).

### Xuất dữ liệu chơi và dọn thư viện

Trong **Thư viện**, chọn **Xuất dữ liệu chơi…**, chọn nơi lưu và đặt tên tệp ZIP mới. Kiểm tra đường dẫn rồi chọn **Xuất và xóa**. CARO lưu các ván trong thư viện, kể cả bản tự lưu và ván JSON cũ, cùng ván đang chơi. Khi đang xem lại, ứng dụng vẫn lưu đầy đủ cả ván.

CARO đọc lại tệp ZIP và đối chiếu từng bản lưu trước khi xóa các bản gốc và làm trống bàn cờ. Nếu bạn hủy, tệp đích đã tồn tại hoặc quá trình xuất hay kiểm tra thất bại, các ván gốc vẫn được giữ nguyên. Ứng dụng giữ lại thiết lập và báo số tệp chưa xóa được nếu có.

Để khôi phục, đóng CARO rồi giải nén thư mục `games/` và tệp `game.json` (nếu có) vào thư mục cấu hình CARO. Trên Windows, thư mục này là `%LOCALAPPDATA%\Caro`. Trên Linux, mặc định là `~/.config/Caro` hoặc `~/snap/caro-expert/common/.config/Caro` với bản Snap. Giữ lại các ván mới nếu có tệp trùng tên.

## Phát triển

[Kế hoạch hiện tại · P011](docs/P011_NEON_ARENA_UI.md) · [Kế hoạch tiếp theo · Kiểm tra độ phản hồi Neon Arena](docs/evidence/p011-cost/next.md)

Cài Rust stable. Trên Windows, dùng toolchain MSVC và Visual Studio Build Tools có C++. Trên Ubuntu, cài thư viện phát triển cho font, X11 và Wayland:

```sh
sudo apt install build-essential pkg-config libfontconfig1-dev libxkbcommon-dev libwayland-dev libx11-dev libx11-xcb-dev
```

Từ thư mục gốc:

```sh
cargo test --locked --all-targets
cargo run --locked --release
```

Công cụ Rust có manifest riêng. Chạy kiểm thử với `cargo test --locked --manifest-path tools/Cargo.toml --all-targets`. Để tạo gói DEB trên Ubuntu 24.04 amd64, chạy `cargo run --locked --manifest-path tools/Cargo.toml --bin package-deb`.

| Thư mục | Nội dung |
| --- | --- |
| [src](src) | Ứng dụng Iced, điều phối bot và AI Provider |
| [crates/caro-expert-core](crates/caro-expert-core) | Luật Caro, bàn cờ và engine Rust |
| [examples](examples) | Benchmark và chương trình đối chiếu engine |
| [tools](tools) | Đóng gói, kiểm tra bản build và phân tích kết quả |
| [snap](snap) | Cấu hình Snap, icon và ảnh chụp |
| [docs](docs) | Thiết kế, hướng dẫn và kết quả kiểm thử |

### Thư viện Rust

[caro-expert-core](crates/caro-expert-core) cung cấp bàn cờ, luật Caro tự do và engine tìm nước đi. Dự án Rust khác có thể trỏ dependency đến thư mục crate bằng `path` để dùng thử trước khi phát hành.

```sh
cargo test --locked -p caro-expert-core
cargo publish --dry-run --locked -p caro-expert-core
```

Khi phát hành, chạy `cargo publish --locked -p caro-expert-core` từ checkout sạch đã cấu hình xác thực crates.io.

## Đóng góp

Khi báo lỗi, ghi phiên bản CARO, hệ điều hành, chế độ chơi và các bước tái hiện. Nếu lỗi phụ thuộc thế cờ, hãy đính kèm ván đã lưu hoặc ảnh bàn cờ. [Mở issue trên GitHub](https://github.com/learn-rust-with-me/caro-expert/issues/new)

Nếu gửi pull request, mô tả thay đổi và cách đã kiểm tra. Với thay đổi engine, ưu tiên kèm thế cờ hoặc số liệu đối chiếu. Với thay đổi giao diện, kèm ảnh chụp khi phù hợp.

Xem [ghi chú phát hành](RELEASE-NOTES.md), [tài liệu Neon Arena](docs/P011_NEON_ARENA_UI.md) và [lịch sử phát triển](https://github.com/learn-rust-with-me/caro-expert/blob/87fc03d41d2554ba1e791e3dc7b68dfef1b4fbf9/README.md).

## Giấy phép

Mã nguồn CARO dùng giấy phép [Apache 2.0](LICENSE). Các thành phần bên thứ ba tuân theo giấy phép đi kèm gói phát hành.
