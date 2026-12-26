<div align="center">

<img src="desktop/src-tauri/icons/icon.png" alt="Jarvis AI Logo" width="84" height="84" />

# Jarvis AI

**Trợ lý AI Cá nhân & Desktop Agent bản địa cho Windows 10/11**

*Hội thoại giọng nói song ngữ Việt–Anh độ trễ thấp · Chạy linh hoạt Cloud API & 100% Offline · Vòng lặp Agent đa bước · Tự động hóa Windows 2 tầng · Chuẩn mở rộng MCP*

<p>
  <a href="https://github.com/ducanh040102/Jarvis-AI/releases/latest">
    <img src="https://img.shields.io/github/v/release/ducanh040102/Jarvis-AI?style=for-the-badge&color=176649&label=Release" alt="Latest Release" />
  </a>
  <a href="https://github.com/ducanh040102/Jarvis-AI/releases">
    <img src="https://img.shields.io/github/downloads/ducanh040102/Jarvis-AI/total?style=for-the-badge&color=0ea5e9&label=Downloads" alt="Downloads" />
  </a>
  <img src="https://img.shields.io/badge/Platform-Windows%2010%2F11%20x64-0078D6?style=for-the-badge&logo=windows11&logoColor=white" alt="Windows 10/11" />
  <img src="https://img.shields.io/badge/Tauri%20v2-Rust%20%2B%20TypeScript-FFC131?style=for-the-badge&logo=tauri&logoColor=black" alt="Tauri v2" />
  <a href="LICENSE">
    <img src="https://img.shields.io/badge/License-MIT-a6e9d0?style=for-the-badge" alt="MIT License" />
  </a>
</p>

<p>
  <a href="#-tính-năng-nổi-bật">Tính năng</a> •
  <a href="#-giao-diện-ứng-dụng">Giao diện</a> •
  <a href="#-cài-đặt-nhanh">Cài đặt nhanh</a> •
  <a href="#-kiến-trúc--công-nghệ">Kiến trúc</a> •
  <a href="#-phát-triển-từ-mã-nguồn">Build từ mã nguồn</a> •
  <a href="desktop/README.md">Hướng dẫn chi tiết</a>
</p>

<br />

<img src="docs/screenshots/jarvis-home-hologram.png" alt="Jarvis Desktop — Hologram Theme" width="100%" />

</div>

---

## ✨ Tính năng nổi bật

<table>
  <tr>
    <td width="50%" valign="top">
      <h3>⚡ Zero-Setup & Hybrid Cloud / Offline</h3>
      <ul>
        <li><strong>Bộ cài NSIS siêu nhẹ (~4,4 MB):</strong> Không cần cài sẵn Python, Node.js hay CUDA Toolkit.</li>
        <li><strong>Onboarding Wizard 3 bước:</strong> Kết nối nhanh OpenAI, Groq, Gemini, OpenRouter hoặc tải mô hình Offline chỉ trong 2 phút.</li>
        <li><strong>Kho 6 model GGUF cục bộ 1-click:</strong> <code>Llama 3.2 3B</code>, <code>Phi-4 Mini 3.8B</code>, <code>Gemma 3 4B</code>, <code>Qwen 3.5 4B</code>, <code>DeepSeek R1 Distill 7B</code>, <code>Qwen 3.5 9B</code> hỗ trợ <strong>GPU Vulkan / CPU</strong> và tự làm dự phòng khi mất mạng.</li>
      </ul>
    </td>
    <td width="50%" valign="top">
      <h3>🎙️ Giọng nói Song ngữ Việt–Anh & Rảnh tay</h3>
      <ul>
        <li><strong>STT tăng tốc GPU Vulkan đa hãng:</strong> Tải 1-click Whisper chạy mượt trên <strong>NVIDIA, AMD, Intel</strong>, tự chuyển về CPU khi thiếu VRAM; hỗ trợ song song Cloud STT.</li>
        <li><strong>TTS tiếng Việt Zero-Setup:</strong> Chuỗi chuyển tiếp thông minh <code>VieNeu-TTS v3 Turbo (Hải Đăng)</code> → <code>Piper Standalone (~75 MB)</code> → <code>Cloud TTS</code> → <code>Windows SAPI</code>.</li>
        <li><strong>Wake Word & Mini Overlay:</strong> Gọi <em>“Hey Jarvis” / “Jarvis”</em> (openWakeWord ONNX / Whisper), tự động <strong>Audio Ducking</strong> và thanh nổi không chiếm focus khi đang làm việc/chơi game.</li>
      </ul>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <h3>🤖 Desktop Agent Đa bước & Windows Automation</h3>
      <ul>
        <li><strong>Vòng lặp 15 bước/lượt:</strong> Tự lập kế hoạch, hiển thị <strong>Timeline công cụ</strong> trực quan ngay trong khung chat và hỗ trợ <strong>Dừng khẩn cấp</strong> tức thì (<code>Ctrl+Shift+X</code>).</li>
        <li><strong>Dev · File & Terminal an toàn:</strong> Đọc/ghi/sửa tệp, tìm Regex, chạy PowerShell/Git ràng buộc chặt trong thư mục cấp quyền của Workspace, chặn lệnh phá hủy hệ thống.</li>
        <li><strong>Tự động hóa Windows 2 tầng + Vision:</strong> Quản lý cửa sổ, gõ Unicode/phím tắt/chuột, đọc cây <strong>Windows UI Automation</strong> và chụp cửa sổ phân tích bằng Vision.</li>
        <li><strong>Trợ lý hệ thống & cá nhân:</strong> Theo dõi CPU/RAM/GPU VRAM/Disk, chẩn đoán Event Log, chỉnh âm lượng/media, lưu highlight game, Pomodoro, ghi chú, Clipboard & <strong>Auto-Memory</strong>.</li>
      </ul>
    </td>
    <td width="50%" valign="top">
      <h3>🔌 Hệ sinh thái MCP, Bảo mật & Thống kê</h3>
      <ul>
        <li><strong>Chuẩn MCP đầy đủ:</strong> Hỗ trợ <code>stdio</code> & <code>Streamable HTTP / SSE</code>, cài 1-click từ danh mục gợi ý, tìm trên <strong>Official MCP Registry</strong>, dán JSON <code>mcpServers</code> hoặc quét tự động từ <strong>Claude Desktop, Cursor, VS Code, Windsurf, Antigravity</strong>.</li>
        <li><strong>Mã hóa Windows DPAPI:</strong> Toàn bộ API Key, biến môi trường và header bí mật MCP được mã hóa gắn chặt với tài khoản Windows hiện tại.</li>
        <li><strong>Cô lập theo Workspace & Token Analytics:</strong> Mỗi Workspace có riêng model, tính cách, Rules, Skills (<code>SKILL.md</code>), ứng dụng <code>.exe</code>, MCP; tích hợp dashboard theo dõi Token/Chi phí (đồng bộ <code>models.dev</code> / <code>LiteLLM</code>) và <strong>In-App Updater</strong> xác thực <code>SHA-256</code>.</li>
      </ul>
    </td>
  </tr>
</table>

---

## 📸 Giao diện ứng dụng

### Vòng lặp Agent Đa bước & Timeline công cụ (Dark Theme)

<img src="docs/screenshots/jarvis-agent-dark.png" alt="Jarvis Desktop — Multi-Step Agent Timeline" width="100%" />

### Hỗ trợ 3 chủ đề: Hologram · Tối (Dark) · Sáng (Light)

<table>
  <tr>
    <td width="50%">
      <img src="docs/screenshots/jarvis-home-hologram.png" alt="Hologram Theme" width="100%" />
      <p align="center"><em>Chủ đề Hologram — Lấy cảm hứng từ J.A.R.V.I.S</em></p>
    </td>
    <td width="50%">
      <img src="docs/screenshots/jarvis-home-light.png" alt="Light Theme" width="100%" />
      <p align="center"><em>Chủ đề Sáng (Light) — Sạch sẽ cho ban ngày</em></p>
    </td>
  </tr>
</table>

---

## 🚀 Cài đặt nhanh

### 1. Tải & cài đặt trên Windows 10/11
1. Tải bộ cài mới nhất **`Jarvis_<version>_x64-setup.exe`** tại [GitHub Releases](https://github.com/ducanh040102/Jarvis-AI/releases/latest).
2. Chạy tệp cài đặt (cài ở phạm vi người dùng hiện tại, **không cần quyền Administrator**).
3. Mở **Jarvis Desktop** và hoàn tất **Thiết lập nhanh 3 bước**:
   - **Bước 1 — Nguồn AI:** Chọn nhà cung cấp Cloud tương thích OpenAI (OpenAI, Groq, Gemini, OpenRouter…) *hoặc* tải trực tiếp mô hình GGUF chạy **100% Offline**.
   - **Bước 2 — Giọng nói:** Chọn Microphone, tải 1-click **Piper Standalone tiếng Việt (~75 MB)** và **Whisper Vulkan / CPU** nếu muốn nhận dạng giọng nói offline.
   - **Bước 3 — Cá nhân hóa:** Chọn tính cách (Quý ông J.A.R.V.I.S, Người bạn đồng hành, Chiến hữu Giải trí, Cố vấn Sắc bén…) và bắt đầu sử dụng.

### 2. Phím tắt toàn cục mặc định

| Phím tắt | Chức năng | Ghi chú |
| :--- | :--- | :--- |
| `Ctrl + Shift + J` | Mở / Đưa cửa sổ Jarvis lên trước | Hoạt động từ mọi ứng dụng |
| `Ctrl + Shift + Space` | Nhấn giữ để nói *(hoặc bấm bật/tắt)* | Tùy chỉnh chế độ Hold / Toggle trong Cài đặt |
| `Ctrl + Shift + X` | Ngắt phát giọng nói & Dừng khẩn cấp Agent | Hủy ngay lượt thực thi đa bước đang chạy |

> [!TIP]
> Mọi phím tắt đều có thể đổi trực tiếp trong **Cài đặt → Giọng nói**. Toàn bộ dữ liệu và cấu hình người dùng được lưu cục bộ tại `%LOCALAPPDATA%\Jarvis\`.

---

## 🏗️ Kiến trúc & Công nghệ

```mermaid
flowchart LR
    UI["Frontend UI\nTypeScript · Vite · HTML/CSS\n(3 Themes + Mini Overlay)"] <-->|Tauri v2 IPC| Core["Rust Native Core\n(desktop/src-tauri)"]
    Core --> Agent["Multi-Step Agent Loop\n(Max 15 Steps + Timeline)"]
    Core --> Security["Windows DPAPI\n& Workspace Isolation"]
    Core --> Voice["Voice Pipeline\nWhisper Vulkan/CPU · Piper/VieNeu\nopenWakeWord · Audio Ducking"]
    Agent --> Native["Native Windows Tools\nWin32/UIA · Vision · File/Terminal\nHardware & Event Log"]
    Agent --> MCP["MCP Client\nstdio · Streamable HTTP/SSE"]
    Agent --> LLM["Hybrid LLM Router\nCloud API (/chat/completions)\n& Local GGUF Runtime"]
```

### Cấu trúc dự án

```text
Jarvis-AI/
├── desktop/                  # Ứng dụng Jarvis Desktop (Tauri v2 + TypeScript + Rust)
│   ├── src/                  # Giao diện Frontend (main.ts, style.css)
│   ├── src-tauri/            # Backend Rust bản địa (Agent, Voice, MCP, Win32/UIA, DPAPI, Updater)
│   │   └── skills/           # Bộ Skills mặc định (dev-copilot, system-doctor, windows-automation…)
│   └── README.md             # Tài liệu hướng dẫn sử dụng chi tiết
├── jarvis/                   # Module trợ lý Python & tiện ích bổ trợ
├── tools/                    # Script benchmark STT, ghi âm mẫu, bump version, local LLM
├── docs/screenshots/         # Ảnh chụp giao diện phục vụ tài liệu
└── .github/workflows/        # CI/CD tự động test, build NSIS, ký số & phát hành GitHub Release
```

---

## 🛠️ Phát triển từ mã nguồn

### Yêu cầu hệ thống
- **OS:** Windows 10/11 (x64)
- **Node.js:** v22+
- **Rust:** Stable toolchain (`x86_64-pc-windows-msvc`)
- **WebView2 Runtime** (có sẵn trên Windows 10/11)

### Cài đặt & chạy chế độ phát triển

```powershell
# 1. Clone dự án
git clone https://github.com/ducanh040102/Jarvis-AI.git
cd Jarvis-AI/desktop

# 2. Cài dependencies Frontend
npm ci

# 3. Chạy Jarvis Desktop ở chế độ Dev
npm run tauri -- dev
```

### Kiểm thử & đóng gói bộ cài NSIS

```powershell
# Kiểm tra TypeScript & build Frontend
cd desktop
npm run build

# Chạy toàn bộ Rust Unit Tests
cargo test --locked --manifest-path src-tauri/Cargo.toml

# Đóng gói bộ cài Windows NSIS (x64-setup.exe)
npm run tauri -- build --bundles nsis
```

---

## 🔒 Bảo mật & Chẩn đoán

- **Không gửi khóa API ra ngoài trái phép:** Khóa API Cloud LLM, Cloud STT/TTS và token của MCP được mã hóa bằng **Windows DPAPI** trên đĩa cục bộ.
- **Báo cáo chẩn đoán 1-Click:** Trong **Cài đặt**, bấm **Xuất báo cáo chẩn đoán** để xuất thông tin hệ thống và 200 dòng log vận hành gần nhất (đã tự động lọc sạch mọi khóa/token nhạy cảm).
- **Tài liệu chi tiết:** Xem thêm tại [desktop/README.md](desktop/README.md).

---

## 📄 Giấy phép

Dự án được phát hành theo giấy phép **MIT License** — xem chi tiết tại tệp [LICENSE](LICENSE).

<div align="center">
  <sub>Nếu dự án hữu ích, hãy tặng một ⭐ trên <a href="https://github.com/ducanh040102/Jarvis-AI">GitHub</a> để ủng hộ quá trình phát triển!</sub>
</div>
