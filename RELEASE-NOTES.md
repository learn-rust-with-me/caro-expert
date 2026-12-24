# CARO 1.2.4

- Bot Rust tìm nước đi nhanh hơn ở độ sâu trên 12 ply. Giới hạn mỗi lượt vẫn là 3 giây.
- Trong **Thư viện**, cuộn để chọn ván rồi nhấn **Mở ván**. Tên dài tự xuống dòng, ngày giờ, cỡ bàn và số nước nằm ở dòng riêng.
- Chọn **Xuất dữ liệu chơi…** để lưu thư viện và ván hiện tại vào một tệp ZIP mới ở nơi bạn chọn. Sau khi bạn xác nhận **Xuất và xóa**, CARO ghi và kiểm tra tệp ZIP trước khi xóa các ván đã xuất và làm trống bàn. Thiết lập được giữ nguyên.
- Trên bàn **Cổ điển**, diện tích quân đen và trắng tăng gấp đôi. Các quân liền kề vẫn tách nhau và đường thắng hiện rõ trên quân.

# CARO 1.2.3

- Chọn kích thước bàn từ 9×9 đến 19×19 trong **Thiết lập**, rồi bấm **Ván mới**. Kích thước mặc định vẫn là 15×15.
- Chuyển giữa tiếng Việt và tiếng Anh ngay trong ván. CARO ghi nhớ ngôn ngữ cho lần mở sau.
- CARO tự lưu sau mỗi nước đi và khi hoàn tác. Mở lại ứng dụng để tiếp tục ván gần nhất hoặc tìm ván cũ trong **Thư viện**.
- Định dạng `.caro` mới giúp giảm dung lượng lưu ván. CARO vẫn mở được các tệp JSON và `.caro` cũ.
- Bot Rust ưu tiên tìm các chuỗi thắng ngắn trước khi tìm sâu hơn. Thời gian suy nghĩ mỗi lượt tăng từ 1,2 giây lên tối đa 3 giây.

# CARO 1.2.2

- Icon CARO mới dùng quân X xanh ngọc và O tím hồng của Neon Arena.
- Trang Snap Store có mô tả mới và ảnh chụp chế độ đấu với bot Rust, xem lại nước đi và đấu hai người trên bàn Cổ điển.
- Bản phát hành có gói DEB cho Ubuntu 24.04 LTS amd64 và EXE cho Windows x64. Gói ZIP Windows đi kèm giấy phép và thông báo của các thành phần bên thứ ba.

# CARO 1.2.1

- Neon Arena có giao diện mới với ba tab **Nước đi**, **Thư viện** và **Thiết lập**.
- Lịch sử hiển thị toàn bộ nước đi. Bấm một dòng để xem lại nước tương ứng hoặc dùng bốn nút **Trước**, **Dừng**, **Chạy**, **Sau**. Khi cuộn, ứng dụng chỉ vẽ các dòng đang hiện.
- Gói `.deb` dành cho Ubuntu 24.04 LTS amd64 cài lệnh `caro-expert` và mục **CARO** trong menu ứng dụng.

```sh
sudo apt install ./caro-expert_1.2.1-1_amd64.deb
caro-expert
```

# CARO 1.2.0

- Bot Rust xét ít ô hơn khi tìm đòn ép. Sau mỗi vòng, bot ước lượng xem có thể tìm sâu thêm trước mốc 750 ms hay không. Giới hạn mỗi lượt vẫn là 1.200 ms.
- Trên bàn Neon Arena, nét X hoặc O vừa đánh sáng và dày hơn. Vòng khoanh và chấm vàng đã được bỏ.
- Lưu nhiều ván có tên và chọn mở theo ngày chơi, số nước. Tên trùng nhau vẫn tạo hai bản riêng. Có thể mở lại ván đã lưu từ 1.1.
- Yêu cầu bot Rust gợi ý nước đi trên một vị trí trong lịch sử, cả ở chế độ toàn màn hình. Kết quả hiển thị tọa độ và độ sâu thực đạt.
- Giải đấu đối chiếu mở rộng lên sáu khai cuộc đổi màu với 12 ply và v1.0.

## Chạy bản 1.2.0

- **Windows x64** — Giải nén gói ZIP và mở `caro-iced.exe`.
- **Linux x64** — Giải nén gói TAR.GZ rồi chạy `./caro-iced` trong thư mục đã giải nén. Cần môi trường đồ họa X11 hoặc Wayland.

## CARO 1.1.0

- Bot Rust hỗ trợ 1–20 ply, mặc định 12, với ngân sách 1.200 ms mỗi lượt.
- Neon dùng ô vuông. Cổ điển dùng giao điểm, quân trắng đen và chấm đỏ trên nước cuối.
- Dùng **Đầu**, **Lùi**, **Tiến**, **Hiện tại** để xem lại ván. Bot tạm dừng khi xem lại và tiếp tục khi trở về lượt hiện tại.
- **Lưu ván** ghi toàn bộ ván đang chơi vào một vị trí cục bộ, kể cả khi đang xem lại. Mỗi lần lưu thay thế bản trước. **Mở ván** khôi phục chế độ chơi, bên người chơi, độ sâu và toàn bộ nước đi.
- Gói nội bộ kèm mã commit và SHA-256. Việc phát hành công khai còn chờ kiểm tra desktop trên máy đích và kết luận rà soát thành phần bên thứ ba cho bản này.
