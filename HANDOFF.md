# Jarvis Desktop cho Windows — Handoff

## Việc tiếp theo

Đọc [kế hoạch hiện hành](jarvis_development_plan_v3.md), [hướng dẫn desktop](desktop/README.md) và [báo cáo benchmark](docs/benchmarks.md). **Mốc 2 đã triển khai nhiều workspace, rules và skills.** Cần nghiệm thu trực tiếp menu khay và trình chọn thư mục/skill.

1. [Lõi session Rust](desktop/src-tauri/src/sessions.rs) và [giao diện](desktop/src/main.ts) đã hỗ trợ tạo, đổi tên, mở lại và xóa session. Lịch sử lưu tại `%LOCALAPPDATA%\Jarvis\workspaces\default\sessions.json`.
2. Đã thử bản debug với hồ sơ beta mô phỏng, giữ cấu hình kết nối và khóa DPAPI. Thử hai session với Qwen qua hai lần khởi động. Đổi session trong lúc chat vẫn ghi kết quả công cụ vào đúng session ban đầu.
3. Workspace có model, tools, allowlist app, rules, quyền thư mục và skill riêng. Bản debug dùng Qwen xác nhận việc chuyển workspace giữa lượt, giữ kết quả công cụ ở workspace gốc, áp dụng rules và khôi phục hai workspace sau khi thoát. Bài Rust kiểm tra cách ly quyền đọc và công cụ. Base URL, khóa DPAPI và runtime Qwen thuộc hồ sơ chung. Skill dùng bản sao `SKILL.md`, mặc định tắt.
4. Ngày 24/11/2026, build lại [bộ cài NSIS Mốc 2](desktop/src-tauri/target/release/bundle/nsis/Jarvis_0.1.0_x64-setup.exe). Cài beta cũ rồi chạy NSIS `/S /UPDATE` vào thư mục thử, xác nhận binary được thay, lịch sử hiện có và cấu hình thử giữ nguyên, khóa DPAPI mẫu giải mã được. Sau cài đè, WebView2 hiển thị lại danh sách session hiện có. Năm bài test Rust đạt.

Bộ 50 câu cloud, nghiệm thu đủ bốn công cụ và máy Windows thứ hai vẫn cần kiểm tra. Các mốc sau theo thứ tự chọn model và usage, nhấn để nói Việt–Anh, chẩn đoán Windows chỉ đọc và nghiệm thu bộ cài.

Jarvis Desktop 1.0 cho Windows 11 x64 có chat và nhấn để nói Việt–Anh, session theo workspace, chọn model cloud/local, usage và chi phí, cài đặt mic/loa, nhiều giọng, phím tắt ở khay và chẩn đoán Windows chỉ đọc. OAuth tùy provider. Qwen3.5 4B là cấu hình dự phòng hiện có. Đánh thức khi chạy nền, điều khiển GUI kiểu Codex, hành động sửa hệ thống, skill chạy script và ngắt lời bằng giọng qua loa ngoài có nhánh phát triển riêng.

## Đã có trong workspace

- Bản Rust nằm trong desktop/. Có giao diện chat, endpoint tùy chỉnh, khóa API DPAPI, công cụ Windows, allowlist, Qwen cục bộ, khay hệ thống và tùy chọn khởi động cùng Windows. Bộ cài chưa ký số nằm ở desktop/src-tauri/target/release/bundle/nsis/Jarvis-Setup.exe.
- Đã thử cài và gỡ bộ cài trên máy hiện tại, đọc phần cứng qua worker đã cài, lưu và xóa khóa mẫu bằng DPAPI, stream Qwen thật từ UI và xác minh log đọc phần cứng. Ba bài kiểm thử Rust đạt, bài cloud 50 câu chờ endpoint được cấu hình.

- Bản thử Tkinter mở từ Jarvis Desktop.cmd, có chat streaming, Base URL/Model ID/API key, lưu hoặc xóa khóa bằng DPAPI và chế độ chỉ local. CLI vẫn dùng được.
- Bốn công cụ Windows gồm chỉnh âm lượng, mở/chuyển app qua allowlist, đọc CPU/RAM/ổ đĩa và mở URL. Registry xác thực tham số, có timeout 15 giây và ghi log. Luồng xác nhận cấp 2 đã được test với công cụ giả lập.
- Qwen chạy qua llama.cpp trên localhost. Đã thử từ desktop và đọc CPU/RAM thật. Bài test desktop đi qua cloud mô phỏng. Đã có 11 bài test chạy đạt, gồm lưu/xóa khóa DPAPI trên tài khoản Windows.
- Mã trong jarvis/ và công cụ trong tools/ là bản tham chiếu Python 3.12 dùng uv. .local/ và .venv/ được Git bỏ qua. Kiểm tra git status trước khi chỉnh vì repo đang có các tệp chưa được theo dõi.

## Build và kiểm thử

- Xem lệnh build chuẩn trong [README desktop](desktop/README.md). Trên máy hiện tại, có thể chạy `.\.local\build-jarvis.ps1 test` từ thư mục dự án để dùng Rust/MSVC toolchain đã chuẩn bị trong `.local`. Script `.local\build-release.ps1` có tác vụ `compile` và `bundle` cho bản release.
- Bản debug hỗ trợ `JARVIS_TEST_DATA_DIR` để dùng hồ sơ tách riêng. Smoke test WebView đã dùng `.local\rust-desktop-smoke.py`. Bộ [50 câu chọn công cụ](desktop/src-tauri/tool-cases.jsonl) chạy theo hướng dẫn trong README và chỉ chấm lựa chọn công cụ cùng tham số.
- Tại thời điểm bàn giao, Git chưa có commit. Mở session sau tại `D:\Projects\Jarvis-AI` để dùng mã nguồn và công cụ cục bộ đang có.

## Dữ liệu tham chiếu cho giọng nói

- Máy tham chiếu là i5-12400, RX 6700 XT 12 GB, RAM 32 GB. Mic PD100X qua MME thu đủ 36 mẫu. So khớp thiết bị theo tên/backend vì ID có thể thay đổi. WASAPI đã gặp lỗi chất lượng trên cấu hình này.
- whisper.cpp large-v3-turbo Q5_0 nạp sẵn trên Vulkan có WER khoảng 19–20% và p50 nhận dạng khoảng 0,6 giây trên 36 mẫu. Vẫn có lỗi nhận dạng từ kỹ thuật. Giữ WAV gốc cho cấu hình benchmark hiện tại.
- Hải Đăng qua VieNeu-TTS v3 Turbo ONNX INT8 trên CPU đã được người dùng chọn. Thời gian đến khối PCM đầu tiên p50 191 ms khi nạp sẵn. Piper là dự phòng. Đây là phép đo từng tầng.
- Mic thu được tiếng loa của Jarvis. Tích hợp nhấn để nói và phím ngắt phát trước. Nghe nền dùng từ đánh thức cục bộ, tạm dừng nhận lệnh khi Jarvis phát và chỉ bật ngắt lời bằng giọng qua loa ngoài sau khi kiểm chứng AEC. Chỉ văn bản được gửi đến endpoint cloud.
