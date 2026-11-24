# Jarvis Desktop cho Windows

## Dùng bản beta

Chạy bộ cài Jarvis, sau đó mở **Jarvis** từ Start Menu. Trong **Cài đặt**, nhập Base URL HTTPS của provider tương thích OpenAI, Model ID và API key. Bấm **Lưu cài đặt** rồi **Thử kết nối đã lưu**. Jarvis tự nối `/chat/completions`.

Trong thanh bên, chọn **Tạo workspace** hoặc đổi workspace từ danh sách. Có thể đổi workspace từ menu **Workspace** ở khay hệ thống. Jarvis mở lại workspace và phiên đang chọn khi khởi động. Lịch sử và kết quả công cụ được lưu riêng dưới `%LOCALAPPDATA%\Jarvis\workspaces`.

Trong **Cài đặt**, lưu Model ID, rules và quyền công cụ cho workspace đang chọn. Workspace **Mặc định** kế thừa model và công cụ của bản beta. Workspace mới khởi tạo với model của workspace đang chọn và quyền công cụ tắt. Base URL, API key, chế độ Qwen và tùy chọn khay dùng chung cho ứng dụng.

Chọn **Cấp quyền thư mục** để cho phép đính kèm tệp UTF-8 từ thư mục đó. Chọn **Nhập skill** và mở thư mục chứa `SKILL.md`, sau đó xem nội dung và bật skill nếu muốn đưa hướng dẫn vào lượt chat. Skill nhập vào ban đầu ở trạng thái tắt. Jarvis lưu bản sao của `SKILL.md` và hỗ trợ đính kèm tài liệu bổ sung vào từng lượt.

**Tải Qwen** cài model và runtime cục bộ. Nếu đã có đúng tệp Qwen3.5 4B Q4_K_M, dùng **Chọn tệp GGUF** để nhập. Có thể bật chế độ chỉ local hoặc dùng Qwen dự phòng. Cài đặt công cụ cho phép chọn từng ứng dụng Windows bằng tệp `.exe`. Đóng cửa sổ thu Jarvis về khay theo tùy chọn. Dùng **Thoát** ở khay để dừng hẳn.

## Build từ mã nguồn

Trên Windows x64 cần Rust MSVC, Visual Studio C++ Build Tools và Windows SDK, Node.js và WebView2. Từ thư mục `desktop`:

```powershell
npm ci
npm run tauri dev
```

Dựng frontend, chạy kiểm thử Rust và tạo bộ cài:

```powershell
npm run build
cargo test --locked --manifest-path src-tauri/Cargo.toml
npm run tauri build -- --bundles nsis
```

Tauri tạo bộ cài trong `src-tauri/target/release/bundle/nsis`. Hồ sơ người dùng, khóa mã hóa DPAPI, nhật ký và gói local lưu dưới `%LOCALAPPDATA%\Jarvis`.

## Nghiệm thu chọn công cụ

Bài kiểm tra gửi 50 câu mẫu tới provider được chỉ định và so sánh công cụ cùng tham số. Bài kiểm tra không thực thi công cụ Windows.

```powershell
$env:JARVIS_BENCH_BASE_URL = Read-Host 'Base URL HTTPS'
$env:JARVIS_BENCH_MODEL = Read-Host 'Model ID'
$env:JARVIS_BENCH_API_KEY = Read-Host 'API key' -MaskInput
cargo test --locked --manifest-path src-tauri/Cargo.toml score_tool_selection -- --ignored --nocapture
Remove-Item Env:JARVIS_BENCH_API_KEY
```
