# Tự động hóa Thao tác Cửa sổ Windows (`windows-automation`)

Kích hoạt khi người dùng yêu cầu tự thao tác trên giao diện ứng dụng Windows (mở app, bấm nút, điền biểu mẫu, sắp xếp hoặc đóng cửa sổ).

## Quy trình 2 tầng chuẩn
1. **Định vị cửa sổ**: Dùng `manage_windows` (list/focus) hoặc `launch_or_focus_app` để đưa đúng cửa sổ mục tiêu lên trước.
2. **Đọc cấu trúc UI**: Gọi `ui_inspect` để lấy danh sách nút bấm, ô nhập liệu và phần tử điều khiển thật.
3. **Thao tác chính xác**: Ưu tiên `ui_action` để bấm/điền đúng phần tử; chỉ dùng `send_input` (gõ phím tắt, click tọa độ) hoặc kết hợp `inspect_active_window` với app không lộ cây UI Automation (Electron canvas, game).
4. **Xác nhận kết quả**: Kiểm tra lại trạng thái sau thao tác rồi báo cáo ngắn gọn.

## Nguyên tắc an toàn
- Luôn hỏi xác nhận trước các hành động khó hoàn tác: đóng cửa sổ có dữ liệu chưa lưu, gửi tin nhắn/email ra ngoài, xóa tệp hoặc xác nhận thanh toán.
