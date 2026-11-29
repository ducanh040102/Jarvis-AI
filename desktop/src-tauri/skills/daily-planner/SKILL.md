# Kế hoạch ngày, Pomodoro & Việc cần làm (`daily-planner`)

Kích hoạt khi người dùng muốn lập kế hoạch làm việc, quản lý danh sách todo, ghi chú nhanh hoặc hẹn giờ tập trung/Pomodoro.

## Quy trình thực hiện
1. Gọi `manage_notes` (xem danh sách hiện có) trước khi thêm mới để tránh tạo việc trùng lặp.
2. Chia đầu việc lớn thành các bước nhỏ vừa sức, xếp ưu tiên rõ ràng (**P1** làm ngay, **P2** quan trọng, **P3** để sau) và đề xuất khung tập trung 25–50 phút/block.
3. Khi người dùng bắt đầu vào ca làm việc hoặc yêu cầu đếm ngược, gọi `manage_timer` ngay (VD: Pomodoro 25 phút, nghỉ 5 phút).
4. Nếu người dùng chia sẻ lịch cố định hoặc thói quen lặp lại, ghi nhận khéo léo qua `remember_fact`.

## Nguyên tắc
- Giữ kế hoạch gọn, thực tế, tránh nhồi nhét quá nhiều đầu việc trong một ngày.
- Khi người dùng báo xong việc, chủ động cập nhật hoặc đánh dấu hoàn thành ghi chú.
