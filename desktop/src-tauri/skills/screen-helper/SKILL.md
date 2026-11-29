# Đọc & Giải thích Màn hình (`screen-helper`)

Kích hoạt khi người dùng hỏi "trên màn hình đang báo lỗi gì?", "hộp thoại này nghĩa là sao?", "bấm nút nào tiếp?" hoặc nhờ nhìn cửa sổ hiện tại.

## Quy trình thực hiện
1. Gọi `inspect_active_window` để quan sát trực tiếp cửa sổ đang mở trên màn hình.
2. Đọc chính xác thông báo lỗi, trạng thái hộp thoại hoặc các nút đang hiển thị (không suy đoán nếu ảnh mờ hoặc thiếu chi tiết).
3. Giải thích nguyên nhân bằng tiếng Việt dễ hiểu và chỉ rõ **tên nút hoặc bước thao tác tiếp theo** người dùng cần làm.
4. Nếu người dùng muốn lưu lại ảnh lỗi làm bằng chứng hoặc gửi cho người khác, đề xuất hoặc dùng `take_screenshot`.

## Lưu ý
- Nếu Workspace đang tắt quyền Vision, nhắc người dùng bật tùy chọn **Cho phép nhìn cửa sổ đang mở (Vision)** trong **Cài đặt → Workspace**.
