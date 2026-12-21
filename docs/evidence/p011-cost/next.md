# Kế hoạch tiếp theo · Kiểm tra độ phản hồi của Neon Arena trên CARO 1.2.2

**Trạng thái đề xuất.** Mục tiêu là xác định thao tác nào còn gây chậm hoặc để lại pixel cũ trên giao diện ba tab, rồi sửa lỗi tái hiện được. Mốc đối chiếu là mã ứng dụng ở tag `v1.2.2`; dùng bộ công cụ Rust ở tag `tooling-rust-migration`. Kế hoạch nối tiếp [P011](../../P011_NEON_ARENA_UI.md).

## 1. Chạy lại phép đo trên giao diện hiện hành

- Trên Ubuntu x86-64, chạy kiểm thử ứng dụng và bộ công cụ bằng `cargo test --locked --all-targets` và `cargo test --locked --manifest-path tools/Cargo.toml --all-targets`. Dùng Xvfb cho phần ghi hình.
- Đối chiếu tọa độ và vùng ảnh mà công cụ P011 đang đọc với ba tab **Nước đi**, **Thư viện**, **Thiết lập**. Xác nhận bằng ảnh đầu và cuối rằng mỗi thao tác thực sự chọn đúng tab, ô cờ và chế độ chơi trước khi thu số liệu.
- Ghi commit, SHA-256 của từng binary, cấu hình máy, kích thước cửa sổ và nhật ký thao tác. Đặt bot ở mặc định 12 ply, 1.200 ms mỗi lượt. Lưu đường dẫn đến bộ ảnh và kết quả phát lại.

## 2. Khoanh vùng lỗi và kiểm chứng bản sửa

| Thao tác | Dữ liệu cần thu | Điều kiện đạt |
| --- | --- | --- |
| Di chuột vào rồi rời ô trống | Ảnh vùng bàn trước, trong và sau hover ở 900×620, 1200×840 và 1408×1056 | Dấu hover xuất hiện đúng ô. Sau khi rời ô, vùng bàn khớp từng pixel với ảnh ban đầu. |
| Đánh X, chờ bot trả O, đặt lại ván và đánh tiếp | Ảnh sau từng thao tác, tọa độ quân, thời điểm gửi input và thời điểm thấy quân trên X11 | Quân và chỉ báo lượt đúng ở mỗi bước. Ghi riêng thời gian thấy X, thời gian bot suy nghĩ và thời gian cập nhật panel sau khi bot trả lời. |
| Xem lại lịch sử rồi về lượt hiện tại | Chỉ số nước, ảnh bàn và khả năng cuộn ở kích thước nhỏ nhất | Bàn khớp nước được chọn, thao tác về hiện tại khôi phục đúng vị trí, các điều khiển vẫn dùng được. |

Dùng kết quả [đối chiếu pixel trước đây](../P011.2c.1-pixels-e9853c1.md) để chọn vùng cần soi. Nếu thấy sai lệch, lưu ca tái hiện tối thiểu, xác định vùng vẽ liên quan và thêm kiểm thử bắt được lỗi trước khi sửa. Nếu các ca đều đạt, ghi nhận kết quả và chuyển sang kiểm tra desktop.

Khi đánh giá bản sửa, chạy bản đối chiếu và ứng viên trên cùng máy, xen kẽ theo lịch P011. Tính p95 riêng cho 30 mẫu chính của mỗi bản. P95 ứng viên phải đồng thời ≤ 50 ms và ≤ max(1,25 × p95 đối chiếu, p95 đối chiếu + 5 ms). Lưu số đo thô cùng kết quả kiểm tra ảnh.

## 3. Thiết lập kích thước bàn cờ

Người chơi chọn kích thước bàn vuông từ 9×9 đến 19×19 trong tab **Thiết lập**, rồi bấm **Ván mới** để áp dụng. Mặc định là 15×15. Cả hai giao diện và ba chế độ đối thủ dùng cùng kích thước và cùng luật năm quân liên tiếp.

Khi nghiệm thu, thử bàn 9×9, 14×14 và 19×19 ở cửa sổ 900×620. Đánh tại các góc, kiểm tra thắng sát mép, hoàn tác, xem lại lịch sử và mở ván đã lưu. Kiểm tra thêm một ván 15×15 lưu từ phiên bản cũ. Dùng bàn 15×15 cho phép so sánh p95 với bản 1.2.2.

## 4. Nghiệm thu trên desktop

Chạy trên Windows x64 và Ubuntu 24.04 với màn hình thật. Ghi hệ điều hành, độ phân giải và tỷ lệ DPI. Kiểm tra đặt quân bằng chuột và tọa độ, chuyển ba tab, cuộn lịch sử, mở lại ván từ Thư viện và thoát toàn màn hình bằng Esc. Dùng cả bàn Neon và Cổ điển để phát hiện ảnh hưởng lên các điều khiển dùng chung.

**Hoàn thành** khi có bảng kết quả theo nền tảng, ảnh cho các ca giao diện và kết luận cho từng lỗi đã tái hiện. Ghi rõ trường hợp còn thiếu thiết bị hoặc dữ liệu. Nếu có bản sửa, đính kèm kết quả kiểm thử hồi quy và bảng p95 trước/sau.
