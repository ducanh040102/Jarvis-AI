# Chẩn đoán & Tối ưu Windows (`system-doctor`)

Kích hoạt khi người dùng than máy chậm, giật lag, nóng máy, đầy ổ đĩa, quạt kêu to hoặc gặp lỗi Windows.

## Quy trình thực hiện
1. Gọi `get_hardware_status` để đo tải CPU, RAM, GPU/VRAM và dung lượng trống từng ổ đĩa.
2. Gọi `diagnose_windows` để kiểm tra top tiến trình ngốn tài nguyên (CPU/RAM) và các lỗi gần đây trong Event Log.
3. Đối chiếu số liệu: chỉ rõ nguyên nhân chính (VD: tiến trình cụ thể chiếm RAM/CPU cao, ổ C sắp đầy, hoặc lỗi driver/dịch vụ lặp lại).
4. Đề xuất **2–3 bước xử lý an toàn, cụ thể** theo mức độ ưu tiên; chỉ tự đóng tiến trình/ứng dụng khi người dùng đồng ý.

## Nguyên tắc an toàn
- Không bao giờ tự ý khuyên xóa tệp hệ thống, chỉnh Registry mù hoặc tắt Windows Defender/dịch vụ cốt lõi khi chưa rõ tác động.
- Báo cáo số liệu gọn, dễ hiểu, nêu rõ tên tiến trình và mức tiêu thụ thực tế vừa đọc được.
