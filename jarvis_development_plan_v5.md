# Kế hoạch phát triển Jarvis Desktop v5 (MCP Client, Agent Đa bước & Windows Automation)

Ngày chốt thiết kế: 28/11/2026 (đã thống nhất đầy đủ qua `/grill-me`).

## 1. Mục tiêu
Biến Jarvis từ trợ lý lệnh đơn giản thành **trợ lý làm việc thực sự trên Windows**, có thể:
1. **Làm việc dev & quản lý file/thư mục:** đọc, sửa, tìm kiếm code/log và chạy lệnh terminal/git ngay trong các thư mục được cấp quyền của Workspace.
2. **Kết nối hệ sinh thái dịch vụ ngoài qua MCP:** GitHub, Notion, Google Drive/Calendar/Gmail, Slack/Discord, Database, Playwright… theo chuẩn Model Context Protocol.
3. **Tự động hóa thao tác trên Windows (2 tầng):** quản lý cửa sổ, gửi phím tắt/gõ chữ Unicode, click chuột, đọc và tương tác cây UI Windows (UI Automation) kết hợp Vision.
4. **Thực thi tác vụ đa bước thông minh:** chạy chuỗi tới 15 bước/lượt, hiển thị timeline tiến trình trên Chat & Mini Overlay, hỗ trợ dừng khẩn cấp.

## 2. Các quyết định kiến trúc đã chốt

| Hạng mục | Quyết định đã chốt |
|---|---|
| Kiến trúc tổng thể | **Hybrid:** Xây **MCP Client chuẩn trong Rust** (`stdio` + `Streamable HTTP / SSE`) cho dịch vụ ngoài, đồng thời tích hợp sẵn **công cụ Native trong Rust** cho File/Terminal và Windows Automation để chạy tức thì không phụ thuộc Node/Python. |
| Quản lý MCP & Workspace | **Khai báo tập trung 1 lần tại Cài đặt** (hỗ trợ form + dán JSON `mcpServers` tương thích Claude Desktop / Cursor / Antigravity, mã hóa biến môi trường & header bí mật bằng **Windows DPAPI**), sau đó **bật/tắt từng MCP server riêng cho mỗi Workspace**. |
| Kiểm soát an toàn | **Tự động tối đa** trong phạm vi thư mục (`folders`) và MCP server đã bật của Workspace (không làm phiền xác nhận lặp lại khi làm việc/dùng giọng nói), **chỉ chặn cứng lệnh phá hủy cấp hệ thống** (`format`, `diskpart`, `bcdedit`, xóa ngoài thư mục cấp quyền, xóa `Windows`/`System32`…) và ghi toàn bộ vào `audit.jsonl`. |
| Windows Automation | **Đầy đủ 2 tầng:** Tầng 1 (Window + SendInput phím/chữ Unicode/chuột) + Tầng 2 (**Windows UI Automation** đọc cây nút bấm/ô nhập liệu để thao tác chính xác) + tự kết hợp `inspect_active_window` (Vision) cho app không lộ cây UI. |
| Agent Loop & UX | **Trực tiếp đa bước tối đa 15 bước/lượt:** hiển thị timeline từng công cụ đang chạy ngay trong Chat & Mini Overlay, có nút **Dừng ngay lập tức**, và chỉ đọc tóm tắt kết quả cuối bằng giọng nói. |

## 3. Lộ trình triển khai liên tục (Mốc 8 → Mốc 12)

### Mốc 8: MCP Client chuẩn (`desktop/src-tauri/src/mcp.rs`) & Quản lý MCP
- Implement JSON-RPC 2.0 MCP client trong Rust hỗ trợ 2 transport:
  - `stdio`: spawn tiến trình cục bộ (`npx`, `uvx`, `node`, `python`, `.exe`) kèm `CREATE_NO_WINDOW`, quản lý `stdin`/`stdout`, `initialize` → `notifications/initialized` → `tools/list` → `tools/call`.
  - `Streamable HTTP / SSE`: gửi JSON-RPC qua HTTP POST (kèm session header `Mcp-Session-Id`, custom auth headers) và hỗ trợ đọc phản hồi JSON hoặc `text/event-stream`.
- Lưu cấu hình MCP tập trung tại `%LOCALAPPDATA%\Jarvis\mcp.json` (tách phần `env` / `headers` nhạy cảm mã hóa bằng Windows DPAPI giống API key).
- Thêm trường `mcp_servers: Vec<String>` vào `workspaces::Config` để bật/tắt từng server theo Workspace.
- Ghép tool từ các MCP server đang bật vào danh sách OpenAI tool definitions với namespace `mcp__<server_id>__<tool_name>` (có chuẩn hóa ký tự hợp lệ cho OpenAI function name).
- UI Cài đặt & Workspace (`desktop/index.html`, `desktop/src/main.ts`):
  - Tab/mục **MCP Servers**: thêm mới, sửa, xóa, **dán JSON `mcpServers`**, nút **Kiểm tra kết nối** hiển thị trạng thái & số lượng tool tìm thấy.
  - Mục Workspace: danh sách checkbox bật/tắt từng MCP server cho Workspace hiện tại.

### Mốc 9: Agent Loop 15 bước, Timeline UI & Nút Dừng khẩn cấp
- Nâng giới hạn vòng lặp tool trong `execute_chat_turn` (`main.rs`) lên **15 bước/lượt** (kèm cắt gọn output tool quá dài để không tràn context).
- Bổ sung cơ chế hủy lượt đang chạy (`AtomicBool` / cancel token theo turn) gắn vào nút **Dừng** trên thanh Chat và phím tắt ngắt.
- Emit sự kiện tiến trình từng bước (`tool-step`: tên công cụ, tham số rút gọn, trạng thái `running`/`done`/`error`, thời lượng ms) để hiển thị **timeline thu gọn được** ngay trong bong bóng trả lời và cập nhật trạng thái ngắn trên **Mini Overlay**.
- Giọng nói TTS chỉ đọc phần tóm tắt kết quả cuối cùng sau khi chuỗi tool hoàn tất.

### Mốc 10: Bộ công cụ Dev & File/Terminal Native (`windows_tools.rs` / `dev_tools.rs`)
- Bổ sung 6 công cụ native chạy trực tiếp trong Rust, ràng buộc chặt vào danh sách `folders` đã cấp quyền của Workspace:
  1. `list_dir`: liệt kê file/thư mục theo độ sâu giới hạn, bỏ qua `.git`, `node_modules`, `target`, `.venv`.
  2. `read_file`: đọc nội dung file theo khoảng dòng (`start_line`, `end_line`), giới hạn dung lượng an toàn.
  3. `write_file`: tạo mới hoặc ghi đè file trong thư mục được cấp quyền.
  4. `edit_file`: sửa chính xác đoạn văn bản (`target` → `replacement`) tránh ghi đè hỏng file lớn.
  5. `search_files`: tìm chuỗi/regex nhanh trong thư mục dự án của Workspace.
  6. `run_command`: chạy lệnh PowerShell/Git/build/test với `cwd` trong thư mục cấp quyền, timeout mặc định 60s, giới hạn output, và **blocklist chặn lệnh phá hủy hệ thống** (`format`, `diskpart`, `bcdedit`, `cipher /w`, `Remove-Item`/`rm`/`del` nhắm vào ổ đĩa gốc hoặc `C:\Windows`, `Stop-Computer`, `Restart-Computer`, v.v.).
- Ghi toàn bộ lệnh thực thi & đường dẫn bị tác động vào `audit.jsonl`.

### Mốc 11: Windows Desktop Automation 2 tầng (`automation.rs`)
- **Tầng 1 (Window & Input):**
  - `manage_windows`: liệt kê cửa sổ đang mở (title, process, HWND, kích thước), `focus`, `minimize`, `maximize`, `close`, `snap_left`, `snap_right`.
  - `send_input`: gõ văn bản Unicode qua Win32 `SendInput` (`KEYEVENTF_UNICODE`), gửi tổ hợp phím tắt (`Ctrl+S`, `Alt+Tab`, `Enter`…), di chuyển/click/double-click/right-click/cuộn chuột theo tọa độ màn hình.
- **Tầng 2 (Windows UI Automation):**
  - `ui_inspect`: dùng Windows `IUIAutomation` (qua crate `windows` COM) trích xuất cây phần tử tương tác (Button, Edit, MenuItem, TabItem, ListItem, Text…) của cửa sổ mục tiêu gồm `id`, `control_type`, `name`, `value`, `rect`.
  - `ui_action`: thực hiện `invoke` (bấm nút), `set_value` (điền ô nhập liệu), `focus`, hoặc click vào tâm `rect` theo `element_id` / `name` vừa đọc được.
  - Hướng dẫn system prompt kết hợp `ui_inspect` + `ui_action` trước, và tự chuyển sang `inspect_active_window` (Vision) + `send_input` khi app không lộ cây UI.

### Mốc 12: Kiểm thử tổng thể, Tài liệu hóa & Build Release
- Viết unit test cho:
  - MCP JSON-RPC framing, namespace tool, import JSON `mcpServers`, DPAPI encrypt/decrypt secrets.
  - Sandbox đường dẫn `folders` & blocklist lệnh phá hủy hệ thống.
  - Parser/validation cho `manage_windows`, `send_input`, `ui_inspect`, `ui_action`.
- Chạy `.\.local\build-jarvis.ps1 test`, `.\.local\build-release.ps1 compile`, và đóng gói NSIS nếu cần.
- Cập nhật `HANDOFF.md` & `desktop/README.md`.
