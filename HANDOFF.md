# Jarvis Desktop cho Windows — Handoff

## Trạng thái hiện tại (28/11/2026)

Đọc [kế hoạch phát triển v5](jarvis_development_plan_v5.md), [hướng dẫn desktop](desktop/README.md) và [báo cáo benchmark](docs/benchmarks.md).

### Đã hoàn thiện trong phiên gần nhất (28/11/2026 — Hoàn thành trọn vẹn Lộ trình Jarvis v5: Mốc 8 → Mốc 12)
- **Mốc 8 — MCP Client chuẩn (`desktop/src-tauri/src/mcp.rs`) & Quản lý MCP Server:**
  - Xây dựng JSON-RPC 2.0 MCP Client hỗ trợ đầy đủ 2 transport: `stdio` (`CREATE_NO_WINDOW`, tự nhận diện shim `.cmd` của `npx`/`uvx`/`npm`, giữ kết nối sống theo pool, đọc cả JSON-line và `Content-Length`) và `Streamable HTTP / SSE` (hỗ trợ `Mcp-Session-Id`, custom auth headers và phản hồi JSON hoặc `text/event-stream`).
  - Lưu cấu hình tập trung tại `%LOCALAPPDATA%\Jarvis\mcp.json`, mã hóa toàn bộ biến môi trường (`env`) và `headers` nhạy cảm bằng **Windows DPAPI**.
  - Bổ sung giao diện quản lý MCP Servers tại **Cài đặt** (thêm/sửa/xóa, **Dán nhanh JSON `mcpServers`** tương thích Claude Desktop / Cursor / Antigravity, nút **Kiểm tra** hiển thị số lượng & danh sách tool) và checkbox bật/tắt riêng từng MCP server theo **Workspace** (`mcp__<server>__<tool>`).
- **Mốc 9 — Agent Loop 15 bước, Timeline UI & Nút Dừng khẩn cấp:**
  - Nâng vòng lặp thực thi công cụ trong `execute_chat_turn` lên **15 bước/lượt** kèm rút gọn kết quả dài thông minh (giữ phần đầu + phần cuối log).
  - Thêm cờ hủy tức thì (`cancel_turn` gắn với nút **Dừng ngay** trên thanh Chat và phím tắt `Ctrl+Shift+X`), tự động ngắt luồng streaming LLM, dừng tiến trình lệnh con và giữ toàn vẹn lịch sử `sessions.json`.
  - Hiển thị **Timeline tiến trình thu gọn được** ngay trong bong bóng hội thoại (lưu bền vững qua `_jarvis_steps`) và cập nhật tiến độ từng bước trên **Mini Overlay**; giọng nói TTS chỉ đọc tóm tắt kết quả cuối cùng sau khi hoàn tất chuỗi công cụ.
- **Mốc 10 — Bộ công cụ Dev & File/Terminal Native (`desktop/src-tauri/src/dev_tools.rs`):**
  - Bổ sung 6 công cụ native chạy trực tiếp trong Rust, ràng buộc chặt vào `folders` đã cấp quyền của Workspace: `list_dir`, `read_file`, `write_file`, `edit_file` (tự bảo toàn CRLF/LF), `search_files` (chuỗi & regex), và `run_command` (PowerShell UTF-8, timeout an toàn, ngắt tức thì theo nút Dừng).
  - Tích hợp **blocklist cứng** chặn lệnh phá hủy cấp hệ thống (`format`, `diskpart`, `bcdedit`, `cipher /w`, `Stop-Computer`, `Restart-Computer`, xóa thư mục hệ thống hoặc xóa ngoài phạm vi `folders`) và ghi chi tiết vào `audit.jsonl`.
- **Mốc 11 — Windows Desktop Automation 2 tầng (`desktop/src-tauri/src/automation.rs`):**
  - **Tầng 1:** `manage_windows` (`list`, `focus`, `minimize`, `maximize`, `restore`, `close`, `snap_left`, `snap_right`) và `send_input` (gõ văn bản tiếng Việt Unicode qua `KEYEVENTF_UNICODE`, gửi tổ hợp phím tắt, click/double-click/right-click/move/scroll chuột theo màn hình ảo).
  - **Tầng 2:** `ui_inspect` và `ui_action` dùng COM `IUIAutomation` (`Win32_UI_Accessibility`) trích xuất cây nút bấm/ô nhập liệu và thao tác chính xác (`invoke`, `set_value`, `focus`, `toggle`, `select`, `click_center` kèm fallback tự động), kết hợp mượt với `inspect_active_window` (Vision).
- **Mốc 12 — Kiểm thử tổng thể, Tài liệu hóa & Build Release:**
  - Bổ sung đầy đủ unit test cho MCP framing/namespace/import/DPAPI/HTTP end-to-end, sandbox thư mục & blocklist lệnh phá hủy, và Windows Automation (**12/12 unit tests pass**).
  - Đã biên dịch bản release mới nhất tại `desktop\src-tauri\target\release\jarvis-desktop.exe`.

### Các nền tảng Mốc 0 → 12 hiện có
1. **Sessions, Workspaces, Rules, Skills & MCP:** `%LOCALAPPDATA%\Jarvis\workspaces`, `%LOCALAPPDATA%\Jarvis\mcp.json`, DPAPI cho khóa API & MCP secrets, Qwen3.5 4B dự phòng cục bộ, menu khay hệ thống.
2. **Giọng nói song ngữ Việt–Anh, Mini Overlay & Wake Word:** `whisper-server.exe` (tự động tối ưu GPU/CPU), giọng **Hải Đăng** (`VieNeu-TTS v3 Turbo` ONNX INT8) + `Piper` (`tts_worker.py`), Mini Overlay `WS_EX_NOACTIVATE`, Audio Ducking.
3. **Agent Đa bước (15 bước/lượt) + 26 công cụ Native + Hệ sinh thái MCP:** phần cứng DXGI VRAM, chẩn đoán Windows, media/volume/game capture, hẹn giờ/ghi chú/bộ nhớ cá nhân, Dev File/Terminal (`list_dir`, `read_file`, `write_file`, `edit_file`, `search_files`, `run_command`), và Windows Automation 2 tầng (`manage_windows`, `send_input`, `ui_inspect`, `ui_action`, `inspect_active_window`).

## Build và kiểm thử nhanh

Trên máy hiện tại (đã cấu hình sẵn `clang-cl` và offline crates trong `.local`):

```powershell
Stop-Process -Name "jarvis-desktop", "whisper-server" -Force -ErrorAction SilentlyContinue
powershell -ExecutionPolicy Bypass -File .\.local\build-jarvis.ps1 test
powershell -ExecutionPolicy Bypass -File .\.local\build-release.ps1 compile
powershell -ExecutionPolicy Bypass -File .\.local\build-release.ps1 bundle
```
