# Jarvis Desktop cho Windows

Kế hoạch hiện hành, cập nhật ngày 23/11/2026. Thay thế [kế hoạch v2](jarvis_development_plan_v2.md) và [bản gốc](jarvis_development_plan.md). Trạng thái bản beta nằm trong [handoff](HANDOFF.md), số liệu giọng nói nằm trong [báo cáo benchmark](docs/benchmarks.md).

## 1. Sản phẩm bàn giao

**Jarvis Desktop 1.0** là trợ lý tiếng Việt và tiếng Anh cho Windows 11 x64, phát hành bằng `Jarvis-Setup.exe`. Người dùng mở từ Start Menu và cấu hình các tính năng từ giao diện. Chat cloud dùng provider tương thích OpenAI do người dùng chọn. Gói AI local và gói giọng nói cài riêng.

| Tính năng | Phạm vi 1.0 |
|---|---|
| Chat và session | Phản hồi theo luồng, bản chép lời và trạng thái công cụ. Tạo, đổi tên, mở lại và xóa session. Chat chữ và giọng nói dùng chung lịch sử. Mỗi session lưu và gửi ngữ cảnh riêng, trong giới hạn ngữ cảnh của model. |
| Workspace | Tạo và chuyển workspace, kể cả từ khay. Mỗi workspace có các session, model mặc định, mức suy luận nếu hỗ trợ, rules, skills, công cụ và thư mục được cấp quyền riêng. **Làm việc** và **Giải trí** là ví dụ cấu hình. |
| AI cloud | Base URL, API key và Model ID tùy chỉnh. Tải danh sách model, làm mới, chọn từ danh sách hoặc nhập Model ID. Thử kết nối với model đã chọn. Mức suy luận xuất hiện khi provider và model hỗ trợ. |
| AI local | Tải nhiều gói, nhập GGUF, xem dung lượng và gỡ từng model. Thử chạy, chọn backend tự động/CPU/Vulkan theo hỗ trợ, chọn model dự phòng hoặc chỉ local. Qwen3.5 4B Q4_K_M là cấu hình dự phòng đã có trong beta. |
| Giọng nói Việt–Anh | Nhấn để nói từ cửa sổ hoặc bằng phím tắt ở khay. Chọn Tự động, Tiếng Việt hoặc English cho nhận dạng. Chọn và thử mic, loa, tốc độ đọc và giọng riêng cho mỗi ngôn ngữ. Có nhiều giọng, giữ Hải Đăng làm mặc định tiếng Việt. |
| Khay và phím tắt | Chạy nền, khởi động cùng Windows theo tùy chọn, mở cửa sổ, chuyển workspace và thoát. Đổi phím mở Jarvis, nhấn để nói và ngắt phát. Hiện trạng thái mic, phát hiện xung đột phím và nhả mic khi dừng thu hoặc thoát. |
| Windows | Giữ chỉnh âm lượng, mở/chuyển ứng dụng trong allowlist, đọc CPU/RAM/ổ đĩa và mở URL HTTP(S). Thêm chẩn đoán chỉ đọc về tiến trình, tài nguyên và sự kiện hệ thống hoặc ứng dụng quanh thời điểm xảy ra lỗi. |
| Rules và skills | Sửa rules, nhập thư mục có `SKILL.md`, xem nội dung và bật/tắt theo workspace. Bản 1.0 đọc hướng dẫn và tài liệu đi kèm trong phạm vi đã cấp quyền. |
| Usage và chi phí | Hiện số token và chi phí theo lượt, session, workspace và model. Dùng số liệu provider khi có. Dùng bảng giá phù hợp để ước tính và ghi rõ đơn vị tiền. Hiện **Chưa có số liệu** nếu thiếu usage hoặc giá tương ứng. |
| Dữ liệu và chẩn đoán app | Xóa session, quản lý gói đã tải, xem hoặc xuất log đã loại dữ liệu nhạy cảm và đặt lại tùy chọn. Hiển thị loại dữ liệu gửi tới endpoint đã chọn. |

**OAuth** triển khai theo từng provider có luồng đăng nhập desktop chính thức. Xác minh khả năng hỗ trợ khi xác định được provider. Có thể triển khai song song với chọn model. Base URL và API key là luồng cài đặt có sẵn cho mọi endpoint tương thích đã kiểm thử.

## 2. Cách triển khai

### Session, workspace và dữ liệu

- Lưu cấu hình có phiên bản, lịch sử chat, usage, log và gói model dưới `%LOCALAPPDATA%\Jarvis`. Nâng cấp từ bản beta giữ kết nối, khóa và cài đặt hiện có. Mã hóa thông tin xác thực bằng DPAPI theo tài khoản Windows, gắn với endpoint và dùng khóa trong lõi Rust.
- Tạo workspace mặc định cho người nâng cấp. Session giữ ngữ cảnh của chính nó qua các lần mở lại. Quyền đọc thư mục và gọi công cụ lấy từ workspace của session. Chuyển workspace trong khi có lượt đang chạy vẫn giữ phản hồi, usage và kết quả công cụ gắn đúng session ban đầu.
- Cloud nhận tin nhắn, bản chép lời, ngữ cảnh cần cho lượt hiện tại và kết quả công cụ được phép gửi. Lọc dữ liệu nhạy cảm trong báo cáo chẩn đoán trước khi gửi. STT, TTS và chế độ chỉ local xử lý trên máy. Log mặc định loại API key, bản ghi âm và bản chép lời. Lịch sử chat được quản lý từ giao diện session.

### Kết nối và model

- Dùng Chat Completions tương thích OpenAI với streaming và gọi công cụ. Lấy danh sách qua `GET /models` hoặc API danh sách theo tài khoản khi provider hỗ trợ. Trường hợp danh sách thiếu, lỗi hoặc bị hạn chế quyền vẫn cho nhập Model ID. Kiểm tra quyền truy cập bằng một lượt thử với model đã chọn. Khi đổi endpoint, chọn thông tin xác thực của endpoint mới và bắt đầu session mới.
- Chỉ gửi tham số mức suy luận khi có thông tin tương thích. Gắn usage với provider và model thực sự trả lời. Phân biệt chi phí provider báo với chi phí tính từ bảng giá. Khi có nhiều yêu cầu cloud trong một lượt do gọi công cụ, cộng các yêu cầu có số liệu và đánh dấu phần thiếu.
- Chỉ chuyển sang model local đã chọn khi lượt chưa phát nội dung và chưa chạy công cụ. Hiện model đang trả lời và trạng thái gói dự phòng. Giữ `llama.cpp` trên loopback, kiểm tra dung lượng, giấy phép và checksum của gói trong danh mục trước khi phân phối.
- Trên máy tham chiếu i5-12400, RX 6700 XT 12 GB, RAM 32 GB, đánh giá **Qwen3.5 9B Q4_K_M**, **Gemma 4 E4B IT Q4_0** và **Ministral 3 8B Instruct Q4_K_M**. Đo tốc độ, RAM/VRAM, chat Việt–Anh, độ đúng công cụ và tham số, kể cả khi dùng cùng nhận dạng giọng nói. Đưa model vào danh mục phân phối sau khi đạt kiểm thử tương thích. Ghi rõ model hoặc bản quantization đã thử.

### Giọng nói và khay

- Thu/phát do Rust quản lý. Dùng `whisper.cpp` cho nhận dạng tại máy. Dùng cấu hình `large-v3-turbo Q5_0` Vulkan làm mốc đo và kiểm tra đường CPU trên máy thứ hai. Đánh giá riêng câu Việt–Anh trộn lẫn, tên ứng dụng và thuật ngữ kỹ thuật.
- Dùng Hải Đăng cùng các giọng VieNeu-TTS được kiểm thử cho tiếng Việt và đánh giá giọng Piper cho tiếng Anh. Gói giọng nói đi kèm runtime cần thiết. Phím ngắt phát xóa hàng đợi âm thanh và bỏ kết quả đến muộn của lượt đã hủy.
- Duy trì một tiến trình Jarvis chính trên mỗi tài khoản Windows. Kiểm tra đổi thiết bị, rút mic, khóa máy, sleep/resume và Explorer khởi động lại. Tự khởi động cùng Windows tắt mặc định.

### Quyền công cụ và chẩn đoán Windows

- Registry công cụ hiện có đảm nhiệm quyền theo workspace, xác thực đầu vào, timeout 15 giây và log kiểm toán. Công cụ đọc thu thập số liệu trong khoảng thời gian cần thiết. Giải thích kèm nguồn dữ liệu và mốc thời gian, phân biệt quan sát với giả thuyết về nguyên nhân.
- Các thao tác có sẵn như chỉnh âm lượng, mở app trong allowlist và mở URL tiếp tục dùng quyền hiện hành. Các hành động sửa hệ thống sau này cần hiển thị đúng hành động và tham số để người dùng xác nhận trên giao diện. Rules, skills, transcript và phản hồi từ công cụ không cấp thêm quyền.

### Nền tảng và bộ cài

- Rust + Tauri 2, giao diện HTML/CSS/TypeScript chạy qua WebView2. Giữ bản desktop và CLI Python để đối chiếu hành vi và chạy benchmark.
- Build bộ cài NSIS cho tài khoản Windows thường. Kiểm tra WebView2 trên máy sạch, tách các gói lớn khỏi bộ cài và công bố phiên bản, checksum, trạng thái ký số cùng cấu hình đã thử. Chat cloud phải chạy được trên máy có mạng chỉ dùng iGPU hoặc CPU.

## 3. Lộ trình và nghiệm thu

### Mốc 0–1 · Nền tham chiếu và beta Windows

Đã có bản tham chiếu Python, benchmark giọng nói và bản beta Rust/Tauri với bộ cài NSIS, chat streaming, thiết lập cloud, Qwen local, bốn công cụ Windows và khay hệ thống. Người dùng xác nhận đã cài và thử thành công. Ghi nhận đây là kết quả dùng thử beta. Các ca lỗi, đủ bốn công cụ, bộ 50 câu và máy thứ hai vẫn thuộc danh sách nghiệm thu.

### Mốc 2 · Session, workspace, rules và skills

- Tạo, mở lại và xóa session. Lưu lịch sử. Tạo workspace, chuyển workspace từ app hoặc khay, chọn model mặc định, cấp quyền công cụ/thư mục và nạp rules hoặc hướng dẫn từ `SKILL.md`.
- **Qua mốc khi** phiên chat mở lại đúng sau khi khởi động app. Hai workspace dùng hai cấu hình riêng và giữ ngữ cảnh đúng khi chuyển workspace trong lúc có lượt đang chạy. Nâng cấp từ beta giữ cấu hình và khóa đã lưu. Rules và skill có hiệu lực đúng workspace, với quyền công cụ và tệp đã cấp.

### Mốc 3 · Chọn model, model local và usage

- Thêm danh sách model cloud, thử model, mức suy luận theo khả năng, thư viện model local, thống kê token và chi phí. Triển khai OAuth song song khi có provider phù hợp.
- **Qua mốc khi** chọn được model từ danh sách hoặc nhập thủ công khi API danh sách lỗi, xử lý đúng model không hỗ trợ mức suy luận, tải và chuyển giữa ít nhất hai model local đã kiểm thử. Xác minh usage với lượt streaming, lượt gọi công cụ và lượt báo thiếu dữ liệu. Thử mất mạng, khóa sai, đổi/xóa khóa và chỉ local. Xác minh fallback chỉ chạy trước khi phát nội dung hoặc thực thi công cụ.

### Mốc 4 · Nhấn để nói Việt–Anh

- Tích hợp gói giọng nói, lựa chọn mic/loa, keybind và giọng đọc. Transcript và phản hồi nối tiếp đúng session từ cửa sổ và khay.
- **Qua mốc khi** thử ít nhất 30 lượt với cả tiếng Việt và tiếng Anh, có mẫu trộn ngôn ngữ, và đo đường CPU trên máy thứ hai. Ghi p50/p90 từ thả phím tới âm đầu và tỷ lệ đúng lệnh/tham số. Giữ mục tiêu p50 ≤ 1,6 giây cho lượt không gọi công cụ trên máy tham chiếu và ngắt phát bằng phím ≤ 150 ms. Thử loa ngoài, tai nghe, đổi/rút mic, xung đột phím và quay về chat chữ khi gói giọng nói lỗi.

### Mốc 5 · Chẩn đoán Windows chỉ đọc

- Thêm đọc mức dùng tài nguyên theo tiến trình, dung lượng ổ đĩa và sự kiện Windows liên quan trong khoảng thời gian được yêu cầu. Kiểm tra với ca tiến trình dùng tài nguyên cao, ổ đĩa gần đầy và ứng dụng bị treo.
- **Qua mốc khi** trả lời có nguồn và thời điểm, báo rõ khi thiếu dữ liệu, chặn công cụ bị tắt và xử lý lỗi quyền/timeout. Chạy lại bộ 50 câu gốc, mục tiêu ít nhất 45/50 đúng công cụ và tham số. Bổ sung ca tiếng Anh và ca chẩn đoán để đánh giá phạm vi mới.

### Mốc 6 · Jarvis Desktop 1.0

- Nghiệm thu từ bộ cài trên máy tham chiếu và một máy Windows 11 x64 sạch không có GPU rời. Kiểm tra nâng cấp giữ cài đặt và session, gỡ cài đặt có lựa chọn xóa dữ liệu, cloud, local, workspace, giọng nói song ngữ, khay, keybind và chẩn đoán.
- Bàn giao `Jarvis-Setup.exe`, hướng dẫn, dung lượng gói, cấu hình đã thử và báo cáo nghiệm thu.

## 4. Nhánh phát triển riêng

| Tính năng | Bước thử đầu tiên |
|---|---|
| Đánh thức khi chạy nền | Sau mốc nhấn để nói, thử opt-in “Hey Jarvis”, phát hiện hết câu và tạm dừng nghe trong lúc đọc phản hồi. Đưa vào bản ổn định sau khi đạt ít nhất 18/20 lượt đánh thức đúng, tối đa 2 kích hoạt nhầm mỗi giờ thử nền, và kiểm chứng tự phục hồi sau đổi mic hoặc sleep/resume. Lịch phát hành lõi 1.0 độc lập với kết quả thử này. |
| Computer use kiểu Codex | Thử UI Automation trên cửa sổ do người dùng chọn, bắt đầu bằng đọc trạng thái rồi mới thử các thao tác có thể kiểm chứng. Xem trước ảnh cửa sổ khi cần gửi cloud. Đánh giá độ ổn định, quyền và khả năng dừng trước khi mở rộng phạm vi. |
| Hành động sửa Windows | Thử xác nhận trên giao diện cho từng thao tác giới hạn, hiển thị trước hành động và tham số, lưu audit và kiểm tra kết quả sau khi chạy. |
| Skill chạy script | Thử môi trường thực thi giới hạn, quyền theo workspace và khả năng dừng. Tách nghiệm thu khỏi skill dạng hướng dẫn. |
| Ngắt lời bằng giọng qua loa ngoài | Kiểm chứng khử vọng âm (AEC) và khả năng tránh tự kích hoạt do tiếng Jarvis trước khi bật. |
| Tính năng đã ghi nhận sau 1.0 | Bộ nhớ dài hạn xuyên session, MCP, tra cứu web, HUD và nhân bản giọng nói. |

## 5. Việc triển khai tiếp theo

Bắt đầu **Mốc 2** từ bản Rust hiện tại. Làm lưu session và workspace mặc định trước, kiểm tra mở lại sau khi thoát app và kiểm tra nâng cấp từ beta. Sau đó thêm cấu hình riêng, rules, skill dạng hướng dẫn và chuyển workspace từ khay.
