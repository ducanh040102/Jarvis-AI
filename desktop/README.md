# Jarvis Desktop cho Windows

## Hướng dẫn sử dụng (Jarvis v5 — MCP, Agent Đa bước & Windows Automation)

Chạy bộ cài Jarvis hoặc `jarvis-desktop.exe`. Trong **Cài đặt → Kết nối AI Cloud**, nhập **Base URL** HTTPS của provider tương thích OpenAI, nhập **API key**, bấm **Tải danh sách model** (hoặc tự gõ Model ID), chọn **Mức suy luận (Reasoning Effort)** nếu cần và bấm **Lưu tất cả cài đặt**. Jarvis mã hóa khóa bằng Windows DPAPI và kết nối qua `/chat/completions`.

Trong thanh bên, bấm **Workspace** để tạo mới, chuyển đổi hoặc chọn **Tạo mẫu Làm việc & Giải trí** (tự động thiết lập sẵn 2 workspace chuyên biệt cùng các ứng dụng cài trên máy). Jarvis nhớ workspace và phiên đang mở qua các lần khởi động, đồng thời cho phép chuyển nhanh từ khay hệ thống.

### Kết nối dịch vụ ngoài qua MCP (Model Context Protocol)
- Trong **Cài đặt → Kết nối MCP Servers (Dịch vụ ngoài)**, bạn có thể khai báo tập trung các MCP server chuẩn (`stdio` chạy qua `npx`/`uvx`/`node`/`python` hoặc `Streamable HTTP / SSE`), hoặc bấm **Dán JSON `mcpServers`** tương thích trực tiếp cấu hình của Claude Desktop / Cursor / Antigravity.
- Mọi biến môi trường (`env`) và header xác thực (`headers`) đều được mã hóa trên đĩa tại `%LOCALAPPDATA%\Jarvis\mcp.json` bằng **Windows DPAPI**.
- Bấm **Kiểm tra** để xác minh kết nối và xem số lượng công cụ tìm thấy; sau đó tích chọn bật/tắt riêng từng MCP server cho mỗi **Workspace** (các tool tự động gắn namespace `mcp__<server>__<tool>`).

### Agent Đa bước (15 bước/lượt), Timeline & Dừng khẩn cấp
- Jarvis tự động thực thi chuỗi tối đa **15 bước công cụ mỗi lượt** và hiển thị **Timeline tiến trình thu gọn được** ngay trong bong bóng hội thoại (kèm cập nhật tiến độ ngắn gọn trên **Mini Overlay**).
- Bấm nút **Dừng ngay** trên thanh nhập liệu (hoặc phím tắt `Ctrl+Shift+X`) bất kỳ lúc nào để hủy tức thì lượt đang chạy, dừng tiến trình lệnh con và ngắt phát âm thanh.
- Khi trả lời bằng giọng nói, Jarvis chỉ đọc phần tóm tắt kết quả cuối cùng sau khi chuỗi công cụ hoàn tất.

### 26 Công cụ Native (Hệ thống, Dev File/Terminal & Windows Automation 2 tầng)
- **Làm việc Dev & File/Terminal (ràng buộc trong thư mục cấp quyền của Workspace):**
  - `list_dir`, `read_file`, `write_file`, `edit_file`, `search_files` (hỗ trợ regex), và `run_command` (chạy PowerShell/Git/build/test với timeout an toàn và **blocklist cứng** chặn mọi lệnh phá hủy cấp hệ thống hoặc xóa ngoài thư mục cấp quyền; ghi toàn bộ vào `audit.jsonl`).
- **Windows Desktop Automation 2 tầng:**
  - **Tầng 1 (Window & Input):** `manage_windows` (`list`, `focus`, `minimize`, `maximize`, `restore`, `close`, `snap_left`, `snap_right`) và `send_input` (gõ tiếng Việt Unicode qua `KEYEVENTF_UNICODE`, gửi tổ hợp phím tắt `Ctrl+S`/`Alt+Tab`, click/cuộn chuột theo tọa độ màn hình).
  - **Tầng 2 (Windows UI Automation + Vision):** `ui_inspect` và `ui_action` đọc cây giao diện `IUIAutomation` (Button, Edit, MenuItem, TabItem…) để bấm nút/điền ô chính xác; tự động kết hợp `inspect_active_window` (Vision) khi ứng dụng không lộ cây UI.
- **Hệ thống, Giải trí & Cá nhân hóa:**
  - `get_hardware_status` (CPU/RAM/GPU DXGI VRAM/Disk), `diagnose_windows`, `set_volume`, `control_media`, `launch_or_focus_app`, `open_url`, `search_content`, `take_screenshot`, `game_capture`, `open_folder`, `manage_timer`, `manage_notes`, `read_clipboard`, `remember_fact`, `forget_fact`.

### Giọng nói Việt–Anh & Điều khiển rảnh tay
- Trong **Giọng nói Việt–Anh & Phím tắt**, bấm **Tự nhận gói cục bộ** (hoặc **Chọn thư mục gói**) để nạp `whisper-server.exe` cùng giọng đọc tiếng Việt **Hải Đăng** (`VieNeu-TTS v3 Turbo`) và tiếng Anh `Piper`.
- Mặc định giữ `Ctrl+Shift+Space` để nói (hoặc chuyển sang **Bấm để nói / tự ngắt**), `Ctrl+Shift+X` để ngắt phát / dừng khẩn cấp, `Ctrl+Shift+J` để mở cửa sổ chính.
- Hỗ trợ **Mini Overlay** không chiếm focus khi đang code hay chơi game toàn màn hình, **Audio Ducking** và **Wake Word linh hoạt (“Jarvis”)**.

## Build từ mã nguồn

Trên máy phát triển có sẵn `.local` (offline toolchain `clang-cl` + crates):

```powershell
Stop-Process -Name "jarvis-desktop", "whisper-server" -Force -ErrorAction SilentlyContinue
powershell -ExecutionPolicy Bypass -File .\.local\build-jarvis.ps1 test
powershell -ExecutionPolicy Bypass -File .\.local\build-release.ps1 compile
powershell -ExecutionPolicy Bypass -File .\.local\build-release.ps1 bundle
```

Trên môi trường Windows x64 tiêu chuẩn:

```powershell
npm ci
npm run build
cargo test --locked --manifest-path src-tauri/Cargo.toml
npm run tauri build -- --bundles nsis
```
