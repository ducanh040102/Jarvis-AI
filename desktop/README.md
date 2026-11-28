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

### Giọng nói Việt–Anh Zero-Setup, GPU Vulkan & Điều khiển rảnh tay
- **Onboarding 3 bước cho máy mới:** Lần đầu mở Jarvis trên máy sạch, hộp thoại thiết lập nhanh giúp chọn **Cloud API** hoặc **Model AI Cục bộ** (Llama 3.2 3B / Qwen 3.5 4B / Gemma 3 4B / Qwen 3.5 9B), kiểm tra Micro, tải nhanh giọng đọc/STT và chọn tính cách chỉ trong 1–2 phút.
- **TTS tiếng Việt Zero-Setup (Không cần Python):** Trong **Cài đặt → Giọng nói**, tải 1-click gói **Piper Standalone tiếng Việt** (`piper.exe` + `vi_VN-vais1000-medium.onnx`, ~75 MB) hoặc bật **Cloud TTS** (`/v1/audio/speech`). Chế độ `Tự động` thông minh chuyển đổi theo thứ tự: `VieNeu/Python cục bộ` → `Piper Standalone` → `Cloud TTS` → `Windows SAPI`.
- **Tăng tốc STT đa hãng qua GPU Vulkan:** Tải 1-click **Whisper Runtime GPU Vulkan** chạy được trên cả NVIDIA, AMD và Intel Arc (tự động fallback sang CPU nếu thiếu driver/VRAM).
- Mặc định giữ `Ctrl+Shift+Space` để nói (hoặc chuyển sang **Bấm để nói / tự ngắt**), `Ctrl+Shift+X` để ngắt phát / dừng khẩn cấp, `Ctrl+Shift+J` để mở cửa sổ chính.
- Hỗ trợ **Mini Overlay** không chiếm focus khi đang code hay chơi game toàn màn hình, **Audio Ducking** và **Wake Word linh hoạt (“Jarvis”)**.

### Chẩn đoán lỗi 1-Click & Phát hành Tự động (Release / In-App Update)
- **Báo cáo chẩn đoán 1-click:** Bấm **Xuất báo cáo chẩn đoán** ở thanh dưới cùng trang **Cài đặt** để xuất tệp `.txt` chứa phiên bản Jarvis, Windows, GPU/VRAM, danh sách model/MCP, trạng thái âm thanh và 200 dòng log vận hành gần nhất (`%LOCALAPPDATA%\Jarvis\diagnostics.log` tự xoay vòng 512 KB và lọc bỏ mọi API key/token nhạy cảm).
- **Đồng bộ phiên bản & Phát hành qua GitHub Actions:**
  ```powershell
  powershell -ExecutionPolicy Bypass -File .\tools\bump-version.ps1 0.1.1
  git commit -am "chore(release): v0.1.1"
  git tag v0.1.1
  git push origin master --tags
  ```
  Workflow `.github/workflows/release.yml` tự động chạy kiểm thử, đóng gói `Jarvis_<ver>_x64-setup.exe`, tạo `latest.json` và đính kèm mã kiểm tra `SHA256: <hash>` vào GitHub Release để trình **Cập nhật trong ứng dụng** xác thực toàn vẹn.
- **Ký số ứng dụng (Code Signing chống cảnh báo SmartScreen):**
  - Với dự án mã nguồn mở: đăng ký miễn phí qua **SignPath Foundation**, hoặc dùng chứng chỉ Authenticode OV/EV / Azure Trusted Signing.
  - Để ký tự động trên GitHub Actions, thêm 2 Repository Secrets: `WINDOWS_CERTIFICATE_P12_BASE64` (nội dung tệp `.pfx`/`.p12` mã hóa Base64) và `WINDOWS_CERTIFICATE_PASSWORD`.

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
