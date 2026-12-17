# CARO 1.2.0 · Bản phát triển

- Lưu nhiều ván có tên và chọn mở theo ngày chơi, số nước. Tên trùng nhau vẫn tạo hai bản riêng. Có thể mở lại ván đã lưu từ 1.1.
- Yêu cầu bot Rust gợi ý nước đi trên một vị trí trong lịch sử, cả ở chế độ toàn màn hình. Kết quả hiển thị tọa độ và độ sâu thực đạt.
- Giải đấu đối chiếu mở rộng lên sáu khai cuộc đổi màu với 12 ply và v1.0.

## CARO 1.1.0

- Bot Rust hỗ trợ 1–20 ply, mặc định 12, với ngân sách 1.200 ms mỗi lượt.
- Neon dùng ô vuông. Cổ điển dùng giao điểm, quân trắng đen và chấm đỏ trên nước cuối.
- Dùng **Đầu**, **Lùi**, **Tiến**, **Hiện tại** để xem lại ván. Bot tạm dừng khi xem lại và tiếp tục khi trở về lượt hiện tại.
- **Lưu ván** ghi toàn bộ ván đang chơi vào một vị trí cục bộ, kể cả khi đang xem lại. Mỗi lần lưu thay thế bản trước. **Mở ván** khôi phục chế độ chơi, bên người chơi, độ sâu và toàn bộ nước đi.
- Gói nội bộ kèm mã commit và SHA-256. Việc phát hành công khai còn chờ kiểm tra desktop trên máy đích và kết luận rà soát thành phần bên thứ ba cho bản này.
