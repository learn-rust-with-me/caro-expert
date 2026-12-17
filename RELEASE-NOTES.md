# CARO 1.1.0 · Bản ứng viên nội bộ

- Bot Rust hỗ trợ 1–20 ply, mặc định 12, với ngân sách 1.200 ms mỗi lượt.
- Neon dùng ô vuông. Cổ điển dùng giao điểm, quân trắng đen và chấm đỏ trên nước cuối.
- Dùng **Đầu**, **Lùi**, **Tiến**, **Hiện tại** để xem lại ván. Bot tạm dừng khi xem lại và tiếp tục khi trở về lượt hiện tại.
- **Lưu ván** ghi toàn bộ ván đang chơi vào một vị trí cục bộ, kể cả khi đang xem lại. Mỗi lần lưu thay thế bản trước. **Mở ván** khôi phục chế độ chơi, bên người chơi, độ sâu và toàn bộ nước đi.
- Gói nội bộ kèm mã commit và SHA-256. Việc phát hành công khai còn chờ kiểm tra desktop trên máy đích và kết luận rà soát thành phần bên thứ ba cho bản này.
