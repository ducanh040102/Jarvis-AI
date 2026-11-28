# Jarvis AI — Trợ lý Cá nhân & Desktop Agent cho Windows

**Jarvis Desktop** là trợ lý AI cá nhân và tác nhân tự động hóa (Desktop Agent) bản địa cho **Windows 10/11**, được xây dựng bằng **Rust + Tauri v2 + TypeScript**. Ứng dụng kết hợp hội thoại giọng nói song ngữ Việt–Anh độ trễ thấp, khả năng chạy linh hoạt giữa **Cloud API** và **100% Offline (GGUF Vulkan/CPU)**, vòng lặp thực thi đa bước (**15 bước/lượt**), tự động hóa giao diện Windows 2 tầng và kết nối mở rộng qua chuẩn **MCP (Model Context Protocol)**.

---

## Tính năng nổi bật

### 1. Cài đặt gọn nhẹ & Thiết lập trong 2 phút (Zero-Setup)
- **Bộ cài NSIS siêu nhẹ (~4,4 MB):** Không yêu cầu cài sẵn Python, Node.js hay CUDA Toolkit trên máy người dùng.
- **Onboarding Wizard 3 bước:** Tự động hướng dẫn người dùng mới chọn nguồn AI (preset nhanh cho OpenAI, Groq, Gemini, OpenRouter hoặc tải trực tiếp mô hình Offline), kiểm tra Microphone, tải gói giọng đọc tiếng Việt và cá nhân hóa phong cách xưng hô.
- **Kho Model AI Cục bộ tích hợp sẵn:** Tải và chuyển đổi 1-click giữa 6 mô hình GGUF (`Llama 3.2 3B`, `Phi-4 Mini 3.8B`, `Gemma 3 4B`, `Qwen 3.5 4B`, `DeepSeek R1 Distill 7B`, `Qwen 3.5 9B`) chạy qua `llama-server.exe` với tăng tốc GPU Vulkan hoặc CPU, tự động làm phương án dự phòng khi mất mạng.

### 2. Giọng nói Song ngữ Việt–Anh & Điều khiển Rảnh tay
- **Nhận dạng giọng nói (STT) tăng tốc GPU đa hãng:** Tải 1-click `whisper-server.exe` hỗ trợ **GPU Vulkan** (chạy tốt trên cả **NVIDIA, AMD và Intel**) kèm cơ chế tự động chuyển về CPU khi thiếu VRAM; hỗ trợ song song **Cloud STT** (`/audio/transcriptions`).
- **Giọng đọc tiếng Việt tự nhiên (TTS Zero-Setup):**
  - **Offline 100% không cần Python:** Tải 1-click `piper.exe` standalone + giọng Việt `vi_VN-vais1000-medium`.
  - **Gói giọng nâng cao cục bộ:** Hỗ trợ giọng nam **Hải Đăng** (`VieNeu-TTS v3 Turbo` ONNX INT8) khi nạp gói Python cục bộ.
  - **Cloud TTS:** Tương thích chuẩn `/v1/audio/speech` với chuỗi chuyển tiếp thông minh: `VieNeu/Python` → `Piper Standalone` → `Cloud TTS` → `Windows SAPI`.
- **Trải nghiệm không gián đoạn khi làm việc & chơi game:**
  - **Mini Overlay (`WS_EX_NOACTIVATE`):** Thanh trạng thái nổi gọn nhẹ, không chiếm quyền điều khiển bàn phím/chuột của cửa sổ đang mở.
  - **Wake Word (“Hey Jarvis” / “Jarvis”):** Đánh thức rảnh tay qua `openWakeWord` ONNX (<80 ms, CPU <1%) hoặc Whisper linh hoạt, tích hợp **Audio Ducking** tự hạ nhỏ nhạc nền khi Jarvis nghe/nói và chế độ nói đè qua tai nghe.

### 3. Agent Đa bước (15 bước/lượt), 27 Công cụ Native & Chuẩn MCP
- **Vòng lặp Agent thông minh:** Tự lập chuỗi hành động tối đa **15 bước công cụ/lượt**, hiển thị **Timeline tiến trình** trực quan ngay trong bong bóng chat và hỗ trợ **Dừng khẩn cấp** tức thì (`Ctrl+Shift+X`).
- **Bộ công cụ Dev · File & Terminal (`dev_tools.rs`):** `list_dir`, `read_file`, `write_file`, `edit_file` (bảo toàn CRLF/LF), `search_files` (hỗ trợ Regex) và `run_command` (PowerShell UTF-8) — ràng buộc chặt trong thư mục đã cấp quyền của từng Workspace kèm **blocklist cứng** chặn lệnh phá hủy hệ thống.
- **Tự động hóa Windows 2 tầng (`automation.rs`) & Multimodal Vision:**
  - **Tầng 1 (Window & Input):** `manage_windows` (liệt kê, focus, thu nhỏ, phóng to, chia đôi màn hình trái/phải, đóng cửa sổ) và `send_input` (gõ tiếng Việt Unicode qua `KEYEVENTF_UNICODE`, tổ hợp phím tắt, thao tác chuột).
  - **Tầng 2 (UI Automation + Vision):** `ui_inspect` và `ui_action` đọc cây phần tử giao diện qua COM `IUIAutomation` để bấm nút/điền ô chính xác; kết hợp `inspect_active_window` chụp cửa sổ hiện tại gửi cho mô hình Vision phân tích trực tiếp.
- **Hệ thống, Giải trí & Trợ lý cá nhân:**
  - Đọc tải CPU, RAM, ổ đĩa và **GPU/VRAM thực tế qua DXGI** (`get_hardware_status`), chẩn đoán sự kiện lỗi Windows Event Log (`diagnose_windows`).
  - Điều khiển âm lượng tổng/từng ứng dụng (`set_volume`), điều khiển nhạc/video (`control_media`), chụp màn hình (`take_screenshot`), lưu highlight game qua Xbox Game Bar / AMD Adrenalin / OBS (`game_capture`).
  - Hẹn giờ Pomodoro có nhắc giọng nói (`manage_timer`), ghi chú/Todo theo Workspace (`manage_notes`), đọc Clipboard (`read_clipboard`) và **Auto-Memory** tự ghi nhớ thói quen, dự án, sở thích xuyên phiên.
- **Hệ sinh thái MCP (`mcp.rs`):**
  - Hỗ trợ đầy đủ 2 giao thức chuẩn `stdio` và `Streamable HTTP / SSE`.
  - Cài nhanh 1-click từ danh mục gợi ý, tìm kiếm trực tiếp trên **Official MCP Registry**, dán nhanh JSON `mcpServers` hoặc quét tự động cấu hình sẵn có từ **Claude Desktop, Cursor, VS Code, Windsurf, Antigravity**.

### 4. Bảo mật, Quyền riêng tư & Chẩn đoán 1-Click
- **Mã hóa khóa bằng Windows DPAPI:** Mọi khóa API (Cloud LLM, Cloud STT, Cloud TTS) và biến môi trường/header bí mật của MCP đều được mã hóa gắn chặt với tài khoản Windows hiện tại.
- **Cô lập theo Workspace:** Mỗi Workspace có cấu hình model, tính cách, Rules, Skills (`SKILL.md`), danh sách ứng dụng `.exe`, thư mục cấp quyền và MCP server riêng biệt; toàn bộ lịch sử gọi công cụ được ghi vào `audit.jsonl`.
- **Cập nhật tự động & Gỡ lỗi an toàn:** Tích hợp **In-App Updater** tự động đối chiếu mã băm `SHA-256` trước khi nâng cấp; nút **Xuất báo cáo chẩn đoán** gom thông tin phần cứng & 200 dòng log vận hành gần nhất (`diagnostics.log` xoay vòng 512 KB) sau khi đã lọc sạch mọi chuỗi khóa/token nhạy cảm.

---

## Cài đặt & Bắt đầu nhanh

1. Tải tệp cài đặt mới nhất **`Jarvis_<version>_x64-setup.exe`** tại mục [GitHub Releases](https://github.com/ducanh040102/Jarvis-AI/releases) và chạy cài đặt (cài ở phạm vi người dùng hiện tại, không cần quyền Administrator).
2. Mở **Jarvis Desktop** và làm theo **Thiết lập nhanh 3 bước**:
   - **Bước 1:** Nhập Base URL + API Key của nhà cung cấp tương thích OpenAI, *hoặc* chuyển sang tab **AI Cục bộ Offline** để tải trực tiếp mô hình `Qwen 3.5 4B` / `Llama 3.2 3B`.
   - **Bước 2:** Chọn Microphone, bấm **Tải giọng Việt Piper (~75 MB)** để nghe phản hồi tiếng Việt tự nhiên ngay trên máy sạch và tải `Whisper Small Q5_1` (hoặc bản `GPU Vulkan`) nếu muốn nhận dạng giọng nói offline.
   - **Bước 3:** Chọn tính cách yêu thích (Quý ông J.A.R.V.I.S, Người bạn đồng hành, Chiến hữu Giải trí, Cố vấn Sắc bén…) và bắt đầu trò chuyện.

### Phím tắt toàn cục mặc định

| Phím tắt | Chức năng | Ghi chú |
| :--- | :--- | :--- |
| `Ctrl + Shift + J` | Mở / Đưa cửa sổ Jarvis lên trước | Hoạt động từ mọi ứng dụng |
| `Ctrl + Shift + Space` | Nhấn giữ để nói (hoặc bấm để bật/tắt thu) | Tùy chỉnh chế độ Hold / Toggle trong Cài đặt |
| `Ctrl + Shift + X` | Ngắt phát giọng nói & Dừng khẩn cấp Agent | Hủy ngay lượt thực thi đa bước đang chạy |

*(Tất cả phím tắt đều có thể đổi lại trực tiếp trong **Cài đặt → Giọng nói**).*

---

## Cấu trúc thư mục dự án

```text
Jarvis-AI/
├── desktop/                        # Ứng dụng chính Jarvis Desktop (Tauri v2 + TypeScript + Rust)
│   ├── index.html                  # Giao diện chính, Cài đặt đa tab, Mini Overlay & Onboarding
│   ├── src/
│   │   ├── main.ts                 # Logic giao diện, streaming Markdown, Timeline công cụ & MCP UI
│   │   └── style.css               # Hệ thống giao diện 3 chủ đề: Tối (Dark), Sáng (Light), Hologram
│   └── src-tauri/
│       ├── Cargo.toml              # Cấu hình crate Rust & Windows Win32/COM features
│       ├── tauri.conf.json         # Cấu hình cửa sổ, CSP bảo mật & đóng gói bộ cài NSIS
│       └── src/
│           ├── main.rs             # Quản lý trạng thái, vòng lặp Agent 15 bước, DPAPI & Tauri IPC
│           ├── chat.rs             # Client OpenAI SSE streaming, tính cách & xử lý tool calls
│           ├── local.rs            # Quản lý danh mục GGUF & tiến trình llama-server.exe cục bộ
│           ├── voice.rs            # Thu âm MME, VAD, Whisper STT, Piper/VieNeu/Cloud TTS, Wake Word
│           ├── overlay.rs          # Cửa sổ Mini Overlay không cướp focus & phím tắt toàn cục Win32
│           ├── mcp.rs              # MCP Client chuẩn JSON-RPC 2.0 (stdio + HTTP/SSE), Catalog & Registry
│           ├── dev_tools.rs        # Bộ công cụ đọc/ghi/sửa tệp, tìm kiếm Regex & PowerShell sandbox
│           ├── automation.rs       # Tự động hóa cửa sổ, phím/chuột Unicode & COM UI Automation
│           ├── windows_tools.rs    # Công cụ phần cứng, âm lượng WASAPI, media, chụp màn hình, quét app
│           ├── assistant.rs        # Bộ nhớ cá nhân dài hạn, ghi chú, hẹn giờ, DXGI GPU & Event Log
│           ├── workspaces.rs       # Đa không gian làm việc, phân quyền thư mục & nạp SKILL.md
│           ├── sessions.rs         # Lưu trữ bền vững lịch sử hội thoại theo từng phiên
│           ├── diagnostics.rs      # Xoay vòng log 512 KB, lọc khóa nhạy cảm & xuất báo cáo chẩn đoán
│           └── updater.rs          # Kiểm tra GitHub Releases, xác thực SHA-256 & cập nhật tự động
├── jarvis/                         # Nguyên mẫu CLI/Python thử nghiệm ban đầu (Phase 0–1)
├── tools/
│   ├── bump-version.ps1            # Script đồng bộ phiên bản trên toàn bộ tệp cấu hình trước khi release
│   └── ...                         # Các công cụ thu mẫu âm thanh & đo kiểm WER/độ trễ STT/TTS
├── docs/
│   └── benchmarks.md               # Số liệu đo thực nghiệm STT (Whisper Vulkan/CPU) & TTS tiếng Việt
├── .github/workflows/
│   └── release.yml                 # Pipeline CI/CD tự động test, ký số & đăng GitHub Release (NSIS + SHA-256)
└── HANDOFF.md                      # Nhật ký bàn giao kỹ thuật chi tiết qua từng mốc phát triển
```

Dữ liệu người dùng khi vận hành được lưu tách biệt tại `%LOCALAPPDATA%\Jarvis\` (gồm `profile.json`, `mcp.json`, `memories.json`, `usage.json`, `audit.jsonl`, `diagnostics.log`, `workspaces/`, `voice/`, `qwen/`).

---

## Xây dựng & Kiểm thử từ mã nguồn

### Yêu cầu môi trường (Windows 10/11 x64)
- **Node.js** >= 20 (kèm `npm`)
- **Rust** toolchain (`stable-x86_64-pc-windows-msvc`)
- **Visual Studio Build Tools** (Desktop development with C++) & **WebView2 Runtime** (có sẵn trên Windows 10/11)

### Chạy ở chế độ phát triển & Đóng gói chuẩn
```powershell
cd desktop
npm ci
npm run build

# Chạy toàn bộ unit tests Rust (MCP, Sandbox, Automation, DPAPI, Updater, Diagnostics...)
cargo test --locked --manifest-path src-tauri/Cargo.toml

# Chạy thử ứng dụng ở chế độ dev
npm run tauri dev

# Đóng gói bộ cài phát hành NSIS (.exe)
npm run tauri -- build --bundles nsis
```
Bộ cài sau khi đóng gói nằm tại: `desktop/src-tauri/target/release/bundle/nsis/Jarvis_<version>_x64-setup.exe`.

*(Nếu làm việc trên máy đã cấu hình sẵn toolchain offline trong `.local/`, bạn có thể dùng trực tiếp `.\.local\build-jarvis.ps1 test` và `.\.local\build-release.ps1 bundle`).*

---

## Quy trình Phát hành Phiên bản Mới (CI/CD & In-App Update)

1. Chạy script đồng bộ phiên bản (cập nhật đồng thời `package.json`, `tauri.conf.json`, `Cargo.toml` và `pyproject.toml`):
   ```powershell
   powershell -ExecutionPolicy Bypass -File .\tools\bump-version.ps1 0.1.1
   ```
2. Commit thay đổi và đẩy tag phiên bản lên GitHub:
   ```powershell
   git add desktop/package.json desktop/src-tauri/tauri.conf.json desktop/src-tauri/Cargo.toml pyproject.toml
   git commit -m "chore(release): v0.1.1"
   git tag v0.1.1
   git push origin master --tags
   ```
3. GitHub Actions (`.github/workflows/release.yml`) sẽ tự động biên dịch Frontend, chạy toàn bộ `cargo test`, đóng gói bộ cài NSIS (tự động ký số Authenticode nếu kho chứa đã khai báo `WINDOWS_CERTIFICATE_P12_BASE64` và `WINDOWS_CERTIFICATE_PASSWORD`), tính mã `SHA256` và tạo bản phát hành kèm `latest.json` để người dùng đang mở ứng dụng nhận thông báo **Cập nhật ngay** tự động.

---

## Tài liệu tham khảo thêm
- [Hướng dẫn chi tiết Jarvis Desktop](desktop/README.md)
- [Báo cáo đo kiểm hiệu năng STT/TTS tiếng Việt](docs/benchmarks.md)
- [Nhật ký kiến trúc & bàn giao kỹ thuật (Handoff)](HANDOFF.md)
