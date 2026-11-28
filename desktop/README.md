# Jarvis Desktop cho Windows — Hướng dẫn sử dụng chi tiết

## 1. Kết nối AI Cloud & AI Cục bộ
Chạy bộ cài Jarvis hoặc mở **Jarvis Desktop**. Trong **Cài đặt → Kết nối AI Cloud**, nhập **Base URL** HTTPS của nhà cung cấp tương thích OpenAI, nhập **API key**, bấm **Tải danh sách model** (hoặc tự gõ Model ID), chọn **Mức suy luận (Reasoning Effort)** nếu cần và bấm **Lưu tất cả cài đặt**. Jarvis mã hóa khóa bằng Windows DPAPI và kết nối qua `/chat/completions`.

Nếu muốn chạy 100% Offline, chuyển sang mục **AI Cục bộ Offline** để tải 1-click các mô hình GGUF (`Llama 3.2 3B`, `Phi-4 Mini 3.8B`, `Gemma 3 4B`, `Qwen 3.5 4B`, `DeepSeek R1 Distill 7B`, `Qwen 3.5 9B`) và chạy trực tiếp trên GPU Vulkan hoặc CPU.

## 2. Quản lý Workspace
Trong thanh bên, bấm **Workspace** để tạo mới, chuyển đổi hoặc chọn **Tạo mẫu Làm việc & Giải trí** (tự động thiết lập sẵn 2 workspace chuyên biệt cùng các ứng dụng cài trên máy). Jarvis nhớ workspace và phiên đang mở qua các lần khởi động, đồng thời cho phép chuyển nhanh từ khay hệ thống.

## 3. Kết nối dịch vụ ngoài qua MCP (Model Context Protocol)
- Trong **Cài đặt → Kết nối MCP Servers (Dịch vụ ngoài)**, bạn có thể khai báo tập trung các MCP server chuẩn (`stdio` chạy qua `npx`/`uvx`/`node`/`python` hoặc `Streamable HTTP / SSE`), hoặc bấm **Dán JSON `mcpServers`** tương thích trực tiếp cấu hình của Claude Desktop / Cursor / Antigravity.
- Mọi biến môi trường (`env`) và header xác thực (`headers`) đều được mã hóa trên đĩa tại `%LOCALAPPDATA%\Jarvis\mcp.json` bằng **Windows DPAPI**.
- Bấm **Kiểm tra** để xác minh kết nối và xem số lượng công cụ tìm thấy; sau đó tích chọn bật/tắt riêng từng MCP server cho mỗi **Workspace**.

## 4. Agent Đa bước, Timeline & Dừng khẩn cấp
- Jarvis tự động thực thi chuỗi tối đa **15 bước công cụ mỗi lượt** và hiển thị **Timeline tiến trình thu gọn được** ngay trong bong bóng hội thoại (kèm cập nhật tiến độ ngắn gọn trên **Mini Overlay**).
- Bấm nút **Dừng ngay** trên thanh nhập liệu (hoặc phím tắt `Ctrl+Shift+X`) bất kỳ lúc nào để hủy tức thì lượt đang chạy, dừng tiến trình lệnh con và ngắt phát âm thanh.
- Khi trả lời bằng giọng nói, Jarvis chỉ đọc phần tóm tắt kết quả cuối cùng sau khi chuỗi công cụ hoàn tất.

## 5. Bộ công cụ Native (Hệ thống, File/Terminal & Windows Automation)
- **Làm việc Dev & File/Terminal (ràng buộc trong thư mục cấp quyền của Workspace):**
  - Đọc, ghi, sửa tệp, tìm kiếm Regex và chạy lệnh PowerShell/Git với timeout an toàn và cơ chế chặn các lệnh phá hủy cấp hệ thống hoặc xóa ngoài thư mục cấp quyền.
- **Windows Desktop Automation 2 tầng:**
  - **Tầng 1 (Window & Input):** Liệt kê, focus, thu nhỏ, phóng to, khôi phục, đóng, chia đôi màn hình trái/phải; gõ tiếng Việt Unicode, gửi tổ hợp phím tắt (`Ctrl+S`, `Alt+Tab`…) và thao tác chuột.
  - **Tầng 2 (Windows UI Automation + Vision):** Đọc cây phần tử giao diện Windows (Button, Edit, MenuItem, TabItem…) để bấm nút/điền ô chính xác; tự động kết hợp chụp ảnh cửa sổ để phân tích bằng Vision khi ứng dụng không lộ cây UI.
- **Hệ thống, Giải trí & Cá nhân hóa:**
  - Xem thông số phần cứng (CPU/RAM/GPU VRAM/Disk), chẩn đoán Windows Event Log, chỉnh âm lượng, điều khiển media, mở/focus ứng dụng, mở URL/thư mục, chụp màn hình, lưu highlight game, hẹn giờ Pomodoro, ghi chú, đọc Clipboard và tự động ghi nhớ thông tin cá nhân.

## 6. Giọng nói Việt–Anh Zero-Setup, GPU Vulkan & Điều khiển rảnh tay
- **Onboarding 3 bước cho máy mới:** Lần đầu mở Jarvis trên máy sạch, hộp thoại thiết lập nhanh giúp chọn **Cloud API** hoặc **Model AI Cục bộ**, kiểm tra Micro, tải nhanh giọng đọc/STT và chọn tính cách chỉ trong 1–2 phút.
- **TTS tiếng Việt Zero-Setup (Không cần Python):** Trong **Cài đặt → Giọng nói**, tải 1-click gói **Piper Standalone tiếng Việt** (~75 MB) hoặc bật **Cloud TTS**. Chế độ `Tự động` thông minh chuyển đổi theo thứ tự: `VieNeu/Python cục bộ` → `Piper Standalone` → `Cloud TTS` → `Windows SAPI`.
- **Tăng tốc STT đa hãng qua GPU Vulkan:** Tải 1-click **Whisper Runtime GPU Vulkan** chạy được trên cả NVIDIA, AMD và Intel Arc (tự động chuyển về CPU nếu thiếu driver/VRAM).
- Mặc định giữ `Ctrl+Shift+Space` để nói (hoặc chuyển sang **Bấm để nói / tự ngắt**), `Ctrl+Shift+X` để ngắt phát / dừng khẩn cấp, `Ctrl+Shift+J` để mở cửa sổ chính.
- Hỗ trợ **Mini Overlay** không chiếm focus khi đang làm việc hay chơi game toàn màn hình, **Audio Ducking** và **Wake Word (“Hey Jarvis” / “Jarvis”)**.

## 7. Chẩn đoán lỗi 1-Click & Cập nhật ứng dụng
- **Báo cáo chẩn đoán 1-click:** Bấm **Xuất báo cáo chẩn đoán** ở thanh dưới cùng trang **Cài đặt** để xuất tệp `.txt` chứa phiên bản Jarvis, Windows, GPU/VRAM, danh sách model/MCP, trạng thái âm thanh và 200 dòng log vận hành gần nhất (đã tự động lọc bỏ mọi API key/token nhạy cảm).
- **Cập nhật tự động:** Kiểm tra và cài đặt phiên bản mới trực tiếp trong **Cài đặt → Cập nhật ứng dụng** với bước xác thực mã kiểm tra toàn vẹn `SHA-256`.
