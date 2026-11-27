# Jarvis Desktop cho Windows (Kế hoạch v4)

Kế hoạch hiện hành, cập nhật ngày 26/11/2026. Thay thế [kế hoạch v3](jarvis_development_plan_v3.md), [kế hoạch v2](jarvis_development_plan_v2.md) và [bản gốc](jarvis_development_plan.md). Trạng thái hiện tại nằm trong [handoff](HANDOFF.md), số liệu giọng nói nằm trong [báo cáo benchmark](docs/benchmarks.md).

## 1. Tầm nhìn & Sản phẩm bàn giao

**Jarvis Desktop 1.0** là trợ lý AI cá nhân đa năng tiếng Việt và tiếng Anh cho Windows 11 x64, điều khiển tự nhiên bằng giọng nói và hỗ trợ xuyên suốt trong lúc **Làm việc** cũng như **Giải trí / Chơi game**, phát hành bằng `Jarvis-Setup.exe`. Chat cloud dùng provider tương thích OpenAI do người dùng chọn; gói AI local và gói giọng nói cài riêng hoặc nhập trực tiếp từ máy.

| Tính năng | Phạm vi 1.0 |
|---|---|
| Chat, session & Persona | Phản hồi theo luồng, bản chép lời và trạng thái công cụ. Tạo, đổi tên, mở lại và xóa session. Chat chữ và giọng nói dùng chung lịch sử. Tùy chỉnh phong cách giao tiếp/xưng hô kiểu JARVIS. |
| Bộ nhớ cá nhân | Lưu cục bộ các thông tin, sở thích và thói quen khi người dùng dặn ghi nhớ (phạm vi chung toàn ứng dụng hoặc riêng theo workspace). Cho phép xem, sửa và xóa minh bạch trong Cài đặt. |
| Workspace | Tạo và chuyển workspace từ giao diện hoặc khay hệ thống. Có sẵn mẫu cấu hình **Làm việc** và **Giải trí**. Mỗi workspace có session, model mặc định, mức suy luận, cài đặt giọng đọc, rules, skills, quyền công cụ và thư mục riêng. |
| Giọng nói Việt–Anh & Wake Word | Phím tắt toàn cục hỗ trợ **Giữ để nói (Push-to-Talk)** và **Bấm để nói (Toggle-to-Talk)**, kèm tùy chọn đánh thức rảnh tay **“Hey Jarvis”** chạy cục bộ (opt-in). Chọn Tự động, Tiếng Việt hoặc English cho STT. Giọng **Hải Đăng** (`VieNeu-TTS v3 Turbo`) mặc định cho tiếng Việt, `Piper` cho tiếng Anh/dự phòng. Tự lược bỏ khối code/URL dài khi đọc và hỗ trợ **Audio Ducking** (tự hạ nhỏ nhạc nền khi nghe/nói rồi khôi phục mức cũ). |
| Mini Overlay & Khay | Giữ nguyên cửa sổ đang làm việc/chơi game (không cướp focus): phát âm báo ngắn (earcon) kèm **Mini Overlay** nổi nhỏ gọn báo trạng thái *Đang nghe · Đang xử lý · Đang nói* và nhận xác nhận nhanh cho thao tác cấp 2. Chạy nền ở khay, tùy chọn khởi động cùng Windows, phát hiện xung đột phím tắt, ngắt phát tức thì bằng phím (trên loa ngoài) hoặc giọng nói (khi đeo tai nghe). |
| AI cloud & AI local | Base URL, API key (mã hóa DPAPI) và Model ID tùy chỉnh; tải danh sách model (`GET /models`), thử kết nối, mức suy luận và OAuth khi provider hỗ trợ. Quản lý nhiều model GGUF local qua `llama.cpp` loopback (dự phòng hoặc chỉ local). Quản lý VRAM thông minh cho cả LLM và STT (keep-warm kèm idle timeout hoặc ép STT chạy CPU khi chơi game nặng). |
| Giải trí & Gaming | Điều khiển Media toàn cục (`Play/Pause`, `Next/Previous`, xem bài đang phát qua Windows Media Session). Âm lượng tuyệt đối, tương đối và `Mute/Unmute` cho hệ thống hoặc từng app. Mở và tìm kiếm nhanh nội dung YouTube, Spotify, Web bằng lời nói. Theo dõi tải CPU, RAM, tất cả các ổ đĩa (`C:`, `D:`...) cùng mức dùng GPU/VRAM/nhiệt độ. Tự chụp màn hình PNG trực tiếp và điều phối Quay màn hình / Lưu highlight (*“30 giây vừa rồi”*) qua Xbox Game Bar, AMD Adrenalin hoặc OBS. |
| Làm việc & Vision | Hẹn giờ, Pomodoro và nhắc việc bằng giọng nói. Đọc và xử lý văn bản trong Clipboard khi được gọi lệnh. Ghi chú nhanh và danh sách việc cần làm (Markdown/Todo) trong workspace/thư mục cấp quyền. Mở nhanh thư mục hệ thống/dự án và kích hoạt combo chế độ làm việc. **Active Window Vision**: chụp đúng cửa sổ đang mở gửi tới model có Vision khi người dùng hỏi trực tiếp về nội dung trên màn hình. |
| Chẩn đoán Windows | Đọc mức dùng tài nguyên theo tiến trình, dung lượng ổ đĩa và sự kiện hệ thống/ứng dụng (Windows Event Log) quanh thời điểm xảy ra lỗi kèm nguồn và mốc thời gian. |
| Rules, skills & Usage | Sửa rules, nhập thư mục có `SKILL.md`, xem nội dung và bật/tắt theo workspace. Hiện số token và chi phí theo lượt, session, workspace và model; xuất log kiểm toán đã lọc dữ liệu nhạy cảm. |

---

## 2. Cách triển khai kỹ thuật

### 2.1. Giọng nói, Mini Overlay và quản lý tài nguyên (Mốc 3)
- **Thu/phát và Gói giọng nói (`%LOCALAPPDATA%\Jarvis\voice`):**
  - Hỗ trợ tải về hoặc nhập trực tiếp từ kho cục bộ (tương tự gói Qwen).
  - **STT:** Chạy `whisper-server.exe` (`large-v3-turbo Q5_0` trên Vulkan hoặc CPU) trên loopback. Truyền động danh sách tên ứng dụng trong allowlist cùng từ vựng kỹ thuật vào `initial_prompt` để giảm lỗi nhận dạng tên riêng (`CPU`/`GPU`, `Edge`).
  - **TTS:** Worker `VieNeu-TTS v3 Turbo` đóng gói kèm môi trường Python portable tự chứa cho tiếng Việt (mặc định giọng Hải Đăng và các preset tuyển chọn) cùng `Piper` cho tiếng Anh và dự phòng. Bộ lọc văn bản tách bỏ code block, bảng lớn và URL thô trước khi tổng hợp tiếng nói.
  - **Audio Ducking:** Dùng `IAudioSessionManager2` / `ISimpleAudioVolume` lưu mức âm lượng hiện tại của các phiên âm thanh khác, hạ nhẹ trong lúc Jarvis thu/đọc (khi bật tùy chọn) và khôi phục nguyên trạng ngay khi kết thúc hoặc hủy lượt.
  - **Quản lý tiến trình & VRAM:** Mặc định giữ ấm (keep-warm) worker STT/TTS để đạt độ trễ nhận dạng p50 ~0,6 s; hỗ trợ tự giải phóng sau khoảng nghỉ (*idle timeout*) và chế độ ép STT chạy CPU theo cấu hình hoặc theo Workspace Chơi game nặng.
- **Mini Overlay & Không cướp Focus:**
  - Cửa sổ phụ không khung của Tauri đặt cờ Windows `WS_EX_NOACTIVATE | WS_EX_TOPMOST` (và `WS_EX_TRANSPARENT` khi chỉ hiển thị trạng thái) để game fullscreen borderless và trình soạn thảo code không bị mất tiêu điểm bàn phím/chuột.
  - Khi dùng loa ngoài, tạm dừng bộ nghe từ đánh thức `"Hey Jarvis"` trong lúc Jarvis phát âm thanh để tránh tự kích hoạt; phím tắt ngắt phát xóa ngay hàng đợi âm thanh trong `<= 150 ms`.

### 2.2. Session, Workspace, Bộ nhớ cá nhân và Quyền riêng tư
- Lưu cấu hình có phiên bản, lịch sử chat, bộ nhớ cá nhân (`memory.json`), ghi chú nhanh, usage, log và các gói runtime dưới `%LOCALAPPDATA%\Jarvis`. Nâng cấp từ bản trước giữ nguyên hồ sơ, khóa DPAPI và các workspace hiện có.
- **Phân quyền theo Workspace:** Ngoài allowlist ứng dụng và danh sách thư mục văn bản, mỗi workspace quản lý quyền riêng cho *Clipboard*, *Active Window Vision*, *Ghi chú nhanh*, *Media* và *Gaming Capture*.
- **Cơ chế xác nhận không bung hộp thoại chặn màn hình:**
  - Cấp 0–1 (đọc phần cứng, chỉnh âm lượng/media, hẹn giờ, chụp màn hình lưu máy, kích hoạt phím quay highlight, ghi chú trong vùng cấp quyền) chạy ngay và ghi audit log.
  - Cấp 2 (thao tác nhạy cảm như tắt tiến trình hoặc gửi ảnh chụp cửa sổ lên Cloud ở workspace yêu cầu hỏi trước) hiển thị lời nhắc gọn ngay trên **Mini Overlay** để người dùng chốt bằng phím tắt hoặc giọng nói (*“Xác nhận” / “Hủy”*).
- **Active Window Vision:** Chỉ chụp cửa sổ foreground (`GetForegroundWindow`) thông qua Windows Graphics Capture / GDI khi lượt hỏi có yêu cầu nhìn màn hình và workspace cho phép, không chụp tràn các màn hình phụ.

### 2.3. Kết nối Model, Usage và Chẩn đoán Windows
- Giữ nguyên chuẩn Chat Completions tương thích OpenAI với streaming, gọi công cụ đa vòng, tải danh sách `GET /models`, mức suy luận khi tương thích, fallback sang model local trước khi phát nội dung/chạy công cụ và thống kê token/chi phí theo lượt, session, workspace, model.
- Đánh giá và mở rộng thư viện GGUF local (**Qwen3.5 9B Q4_K_M**, **Gemma 4 E4B IT Q4_0**, **Ministral 3 8B Instruct Q4_K_M**) cùng OAuth theo provider chính thức.
- Chẩn đoán Windows chỉ đọc thu thập số liệu tiến trình, ổ đĩa và Windows Event Log trong khung thời gian yêu cầu, trích dẫn nguồn dữ liệu và thời điểm rõ ràng.

---

## 3. Lộ trình và tiêu chí nghiệm thu

### Mốc 0–2 · Nền tham chiếu, Beta Rust, Session & Workspace (Đã hoàn thành)
- Đã có benchmark giọng nói, bản Rust/Tauri 2 với bộ cài NSIS, khóa DPAPI, Qwen local, 4 công cụ cơ bản, khay hệ thống, nhiều workspace, lịch sử session, `rules` và `SKILL.md`. Hoàn tất nghiệm thu trực tiếp menu khay và trình chọn thư mục/skill song song khi vào Mốc 3.

### Mốc 3 · Giọng nói Việt–Anh, Mini Overlay & Wake Word
- Tích hợp Gói giọng nói (tải về hoặc nhập từ `.local/`), chọn mic/loa, Push-to-Talk, Toggle-to-Talk, phím ngắt phát, opt-in `"Hey Jarvis"`, giọng Hải Đăng + Piper, lọc văn bản đọc, Audio Ducking, Mini Overlay + earcon và quản lý VRAM/idle timeout.
- **Qua mốc khi:**
  - Nhấn phím nói từ nền khi đang mở IDE hoặc ứng dụng toàn màn hình cửa sổ không làm mất focus, Mini Overlay hiện đúng trạng thái và kết quả nối vào đúng session đang hoạt động.
  - Thử ít nhất 30 lượt tiếng Việt, tiếng Anh và câu trộn ngôn ngữ (gồm tên app kỹ thuật nhờ `initial_prompt`); p50 từ thả phím tới âm đầu `<= 1,6 s` cho lượt không gọi công cụ trên máy tham chiếu và ngắt phát bằng phím `<= 150 ms`.
  - Audio Ducking khôi phục đúng âm lượng gốc sau lượt nói; `"Hey Jarvis"` (khi bật) không tự kích hoạt bởi tiếng loa của Jarvis; quay về chat chữ an toàn nếu thiếu mic hoặc gói giọng nói.

### Mốc 4 · Chọn model, thư viện local và Usage/Chi phí
- Thêm danh sách model cloud, thử model, mức suy luận theo khả năng, quản lý nhiều model local GGUF, thống kê token/chi phí và OAuth khi có provider phù hợp.
- **Qua mốc khi:** Chọn được model từ danh sách hoặc nhập thủ công khi API lỗi, chuyển mượt giữa ít nhất hai model local, tính đúng usage cho lượt streaming/gọi công cụ và xử lý sạch các ca mất mạng, đổi khóa, chỉ local.

### Mốc 5 · Chẩn đoán Windows chỉ đọc
- Thêm công cụ đọc tiến trình ngốn tài nguyên, toàn bộ ổ đĩa và sự kiện Windows liên quan trong khoảng thời gian yêu cầu.
- **Qua mốc khi:** Trả lời kèm nguồn và thời điểm, chặn công cụ bị tắt, xử lý lỗi quyền/timeout và đạt ít nhất 45/50 câu của bộ chọn công cụ gốc cùng bộ ca chẩn đoán mở rộng.

### Mốc 6 · Công cụ Đa năng kiểu JARVIS (Làm việc, Giải trí/Gaming, Vision & Bộ nhớ)
- Bổ sung điều khiển Media toàn cục, âm lượng tương đối/mute, tìm kiếm nhanh bằng lời nói, theo dõi GPU/VRAM/đa ổ đĩa, chụp màn hình PNG + điều phối quay/highlight game (Game Bar / Adrenalin / OBS), hẹn giờ/Pomodoro, đọc Clipboard, ghi chú nhanh Markdown, Active Window Vision, Bộ nhớ cá nhân xuyên phiên, tùy chỉnh Persona và 2 mẫu Workspace **Làm việc** / **Giải trí**.
- **Qua mốc khi:** Thực thi ổn định bằng giọng nói các kịch bản thực tế trong lúc code và trong lúc chơi game mà không tụt FPS hay cướp focus; quyền Clipboard/Vision cách ly đúng theo workspace; xác nhận cấp 2 hoạt động ngay trên Mini Overlay; Bộ nhớ cá nhân lưu, áp dụng và xóa chính xác.

### Mốc 7 · Jarvis Desktop 1.0
- Nghiệm thu trọn bộ từ `Jarvis-Setup.exe` trên máy tham chiếu và một máy Windows 11 x64 sạch không có GPU rời; xác minh nâng cấp giữ dữ liệu, gỡ cài đặt sạch, kèm tài liệu hướng dẫn và báo cáo nghiệm thu phát hành.

---

## 4. Nhánh phát triển sau 1.0

| Tính năng | Hướng tiếp cận |
|---|---|
| Ngắt lời bằng giọng qua loa ngoài (Full-duplex AEC) | Triển khai khử vọng âm thời gian thực trên dòng loopback loa để cho phép nói cắt ngang không cần tai nghe. |
| Computer use tự động hóa giao diện | Thao tác chuột/phím có kiểm chứng qua Windows UI Automation trên cửa sổ người dùng chỉ định. |
| Skill chạy script & MCP | Môi trường thực thi script giới hạn quyền theo workspace, kết nối máy chủ MCP và tra cứu web trực tiếp. |
| Nhân bản giọng nói cá nhân | Tinh chỉnh / nạp speaker embedding tùy chỉnh trên nền `VieNeu-TTS` cục bộ. |
