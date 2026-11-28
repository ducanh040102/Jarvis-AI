# Jarvis AI — Trợ lý Cá nhân & Desktop Agent cho Windows

**Jarvis Desktop** là trợ lý AI cá nhân và tác nhân tự động hóa (Desktop Agent) bản địa cho **Windows 10/11**. Ứng dụng kết hợp hội thoại giọng nói song ngữ Việt–Anh độ trễ thấp, khả năng chạy linh hoạt giữa **Cloud API** và **100% Offline**, vòng lặp thực thi đa bước (**15 bước/lượt**), tự động hóa giao diện Windows 2 tầng và kết nối mở rộng qua chuẩn **MCP (Model Context Protocol)**.

---

## Tính năng nổi bật

### 1. Cài đặt gọn nhẹ & Thiết lập trong 2 phút (Zero-Setup)
- **Bộ cài NSIS siêu nhẹ (~4,4 MB):** Không yêu cầu cài sẵn Python, Node.js hay CUDA Toolkit trên máy người dùng.
- **Onboarding Wizard 3 bước:** Tự động hướng dẫn người dùng mới chọn nguồn AI (preset nhanh cho OpenAI, Groq, Gemini, OpenRouter hoặc tải trực tiếp mô hình Offline), kiểm tra Microphone, tải gói giọng đọc tiếng Việt và cá nhân hóa phong cách xưng hô.
- **Kho Model AI Cục bộ tích hợp sẵn:** Tải và chuyển đổi 1-click giữa 6 mô hình GGUF (`Llama 3.2 3B`, `Phi-4 Mini 3.8B`, `Gemma 3 4B`, `Qwen 3.5 4B`, `DeepSeek R1 Distill 7B`, `Qwen 3.5 9B`) hỗ trợ tăng tốc GPU Vulkan hoặc CPU, tự động làm phương án dự phòng khi mất mạng.

### 2. Giọng nói Song ngữ Việt–Anh & Điều khiển Rảnh tay
- **Nhận dạng giọng nói (STT) tăng tốc GPU đa hãng:** Tải 1-click Whisper hỗ trợ **GPU Vulkan** (chạy tốt trên cả **NVIDIA, AMD và Intel**) kèm cơ chế tự động chuyển về CPU khi thiếu VRAM; hỗ trợ song song **Cloud STT**.
- **Giọng đọc tiếng Việt tự nhiên (TTS Zero-Setup):**
  - **Offline 100% không cần Python:** Tải 1-click giọng đọc tiếng Việt Piper Standalone.
  - **Gói giọng nâng cao cục bộ:** Hỗ trợ giọng nam **Hải Đăng** (`VieNeu-TTS v3 Turbo`).
  - **Cloud TTS:** Tương thích chuẩn `/v1/audio/speech` với chuỗi chuyển tiếp thông minh: `VieNeu/Python` → `Piper Standalone` → `Cloud TTS` → `Windows SAPI`.
- **Trải nghiệm không gián đoạn khi làm việc & chơi game:**
  - **Mini Overlay:** Thanh trạng thái nổi gọn nhẹ, không chiếm quyền điều khiển bàn phím/chuột của cửa sổ đang mở.
  - **Wake Word (“Hey Jarvis” / “Jarvis”):** Đánh thức rảnh tay tích hợp **Audio Ducking** tự hạ nhỏ nhạc nền khi Jarvis nghe/nói và hỗ trợ ngắt lời nhanh.

### 3. Agent Đa bước, Công cụ Native & Chuẩn MCP
- **Vòng lặp Agent thông minh:** Tự lập chuỗi hành động tối đa **15 bước công cụ/lượt**, hiển thị **Timeline tiến trình** trực quan ngay trong bong bóng chat và hỗ trợ **Dừng khẩn cấp** tức thì (`Ctrl+Shift+X`).
- **Bộ công cụ File & Terminal an toàn:** Đọc, ghi, chỉnh sửa tệp, tìm kiếm Regex và chạy lệnh PowerShell — ràng buộc chặt trong thư mục đã cấp quyền của từng Workspace kèm cơ chế chặn lệnh phá hủy hệ thống.
- **Tự động hóa Windows 2 tầng & Multimodal Vision:**
  - Quản lý cửa sổ (liệt kê, focus, thu nhỏ, phóng to, chia đôi màn hình trái/phải, đóng cửa sổ) và thao tác bàn phím tiếng Việt Unicode/chuột.
  - Đọc cây phần tử giao diện Windows UI Automation để bấm nút/điền ô chính xác; kết hợp chụp cửa sổ hiện tại để mô hình Vision phân tích trực tiếp.
- **Hệ thống, Giải trí & Trợ lý cá nhân:**
  - Theo dõi CPU, RAM, ổ đĩa, GPU/VRAM thực tế và chẩn đoán lỗi Windows Event Log.
  - Điều khiển âm lượng tổng/từng ứng dụng, điều khiển nhạc/video, chụp màn hình, lưu highlight game (Xbox Game Bar / AMD Adrenalin / OBS).
  - Hẹn giờ Pomodoro có nhắc giọng nói, ghi chú/Todo theo Workspace, đọc Clipboard và **Auto-Memory** tự ghi nhớ thói quen, dự án, sở thích xuyên phiên.
- **Hệ sinh thái MCP:**
  - Hỗ trợ đầy đủ 2 giao thức chuẩn `stdio` và `Streamable HTTP / SSE`.
  - Cài nhanh 1-click từ danh mục gợi ý, tìm kiếm trực tiếp trên **Official MCP Registry**, dán nhanh JSON `mcpServers` hoặc quét tự động cấu hình sẵn có từ **Claude Desktop, Cursor, VS Code, Windsurf, Antigravity**.

### 4. Bảo mật, Quyền riêng tư & Chẩn đoán 1-Click
- **Mã hóa khóa bằng Windows DPAPI:** Mọi khóa API (Cloud LLM, Cloud STT, Cloud TTS) và biến môi trường/header bí mật của MCP đều được mã hóa gắn chặt với tài khoản Windows hiện tại.
- **Cô lập theo Workspace:** Mỗi Workspace có cấu hình model, tính cách, Rules, Skills (`SKILL.md`), danh sách ứng dụng `.exe`, thư mục cấp quyền và MCP server riêng biệt.
- **Cập nhật tự động & Chẩn đoán an toàn:** Tích hợp kiểm tra và cập nhật ngay trong ứng dụng; nút **Xuất báo cáo chẩn đoán** giúp gom thông tin hệ thống và log vận hành (đã tự động lọc sạch mọi khóa/token nhạy cảm) khi cần hỗ trợ.

---

## Hướng dẫn Cài đặt & Sử dụng

### 1. Cài đặt và thiết lập ban đầu
1. Tải tệp cài đặt mới nhất **`Jarvis_<version>_x64-setup.exe`** tại mục [GitHub Releases](https://github.com/ducanh040102/Jarvis-AI/releases) và chạy cài đặt (cài ở phạm vi người dùng hiện tại, không cần quyền Administrator).
2. Mở **Jarvis Desktop** và làm theo **Thiết lập nhanh 3 bước**:
   - **Bước 1 (Nguồn AI):** Nhập Base URL + API Key của nhà cung cấp tương thích OpenAI (OpenAI, Groq, Gemini, OpenRouter…), *hoặc* chuyển sang tab **AI Cục bộ Offline** để tải trực tiếp mô hình chạy trên máy (như `Qwen 3.5 4B` / `Llama 3.2 3B`).
   - **Bước 2 (Giọng nói):** Chọn Microphone, bấm **Tải giọng Việt Piper (~75 MB)** để nghe phản hồi tiếng Việt tự nhiên ngay trên máy sạch và tải `Whisper Small Q5_1` (hoặc bản `GPU Vulkan`) nếu muốn nhận dạng giọng nói offline.
   - **Bước 3 (Cá nhân hóa):** Chọn tính cách yêu thích (Quý ông J.A.R.V.I.S, Người bạn đồng hành, Chiến hữu Giải trí, Cố vấn Sắc bén…) và bắt đầu trò chuyện.

### 2. Quản lý Workspace & Kết nối MCP
- **Workspace:** Trong thanh bên, bấm **Workspace** để tạo mới, chuyển đổi hoặc chọn **Tạo mẫu Làm việc & Giải trí**. Mỗi Workspace lưu riêng bộ nhớ, thư mục được cấp quyền, danh sách ứng dụng và các MCP server đang bật; có thể chuyển nhanh từ khay hệ thống.
- **Kết nối MCP Servers:** Vào **Cài đặt → Kết nối MCP Servers** để cài nhanh từ danh mục gợi ý, dán JSON `mcpServers` hoặc nhập tự động từ Claude Desktop / Cursor / VS Code / Antigravity, sau đó bật riêng cho từng Workspace.

### 3. Phím tắt toàn cục mặc định

| Phím tắt | Chức năng | Ghi chú |
| :--- | :--- | :--- |
| `Ctrl + Shift + J` | Mở / Đưa cửa sổ Jarvis lên trước | Hoạt động từ mọi ứng dụng |
| `Ctrl + Shift + Space` | Nhấn giữ để nói (hoặc bấm để bật/tắt thu) | Tùy chỉnh chế độ Hold / Toggle trong Cài đặt |
| `Ctrl + Shift + X` | Ngắt phát giọng nói & Dừng khẩn cấp Agent | Hủy ngay lượt thực thi đa bước đang chạy |

*(Tất cả phím tắt đều có thể đổi lại trực tiếp trong **Cài đặt → Giọng nói**).*

### 4. Lưu trữ dữ liệu & Chẩn đoán
- Toàn bộ dữ liệu người dùng và cấu hình được lưu cục bộ tại `%LOCALAPPDATA%\Jarvis\`.
- Khi cần kiểm tra sự cố, bấm **Xuất báo cáo chẩn đoán** ở cuối trang **Cài đặt** để xuất tệp báo cáo đã ẩn thông tin nhạy cảm.

---

## Tài liệu hướng dẫn chi tiết
- [Hướng dẫn sử dụng chi tiết Jarvis Desktop](desktop/README.md)
