# TÀI LIỆU ĐẶC TẢ KỸ THUẬT & KẾ HOẠCH PHÁT TRIỂN DỰ ÁN: J.A.R.V.I.S (MODULAR HYBRID ARCHITECTURE)

> Tài liệu lịch sử. Kế hoạch hiện hành là [Jarvis Desktop cho Windows](jarvis_development_plan_v3.md).

* **Kiến trúc mục tiêu:** Modular Local/Hybrid Pipeline (Phương án B)
* **Mục tiêu hiệu năng (SLA):**
  * **Time-To-First-Audio (TTFA):** `< 900ms` (Tính từ thời điểm kết thúc câu nói đến khi phát âm thanh đầu tiên).
  * **Tài nguyên chế độ chờ (Idle/Listening):** `< 1.5GB VRAM`, `< 3% CPU`.
  * **Tính năng tương tác:** Hỗ trợ ngắt lời tự nhiên theo thời gian thực (**Full-Duplex Barge-in**) và thực thi tác vụ hệ điều hành đa luồng.

---

## 1. Kiến trúc Luồng Dữ liệu & Tối ưu Phần cứng (Hardware Allocation)

Hệ thống được thiết kế theo mô hình **Event-Driven Asynchronous Pipeline** (Đường ống bất đồng bộ hướng sự kiện). Thay vì xử lý tuần tự (chờ xong bước này mới làm bước kia), dữ liệu được chia nhỏ thành các gói tin (Chunks/Frames) và đẩy qua các hàng đợi bộ nhớ (`asyncio.Queue`) hoạt động song song.

```
[Microphone Input] 
   │ (Raw PCM 16-bit, 16kHz, Mono, 512 samples/frame = 32ms)
   ▼
[Tầng 1: Audio Front-End (CPU Thread)]
   ├──► AEC (Lọc vọng âm từ loa) ──► Wake Word (openWakeWord ONNX)
   └──► Silero VAD (Phát hiện biên độ giọng nói & khoảng lặng)
          │ (Đóng gói Ring Buffer -> Audio Segment)
          ▼
[Tầng 2: Ears / STT Engine (Dedicated GPU - CUDA INT8)]
   │ (Faster-Whisper CTranslate2 -> Streaming Text Transcript)
   ▼
[Tầng 3: Brain / LLM Agent Orchestrator (Async IO)]
   ├──► Memory Retrieval (SQLite / Vector DB)
   ├──► Tool Calling via MCP (JSON-RPC 2.0 over Stdio/SSE)
   └──► Token Stream ──► Sentence Chunker (Tách câu theo ngữ nghĩa/dấu câu)
          │ (Từng câu hoàn chỉnh ngắn)
          ▼
[Tầng 4: Mouth / TTS Engine (GPU/CPU)]
   │ (Kokoro-82M / F5-TTS -> PCM Audio Chunks + FFT Spectrum)
   ▼
[Tầng 5: Output & Presence (Audio Out + WebSocket HUD)]
   ├──► Speaker Playback Queue (Hỗ trợ Flush tức thì khi Barge-in)
   └──► WebSocket Server (localhost:8765) ──► Unity/WPF HUD Overlay
```

### Chiến lược phân bổ phần cứng (Hardware Offloading):
* **Tách tải đa GPU (Multi-GPU Pinning):** Trong môi trường máy trạm hoặc PC cấu hình cao có 2 GPU (ví dụ: 1 GPU chính xử lý đồ họa/game/render và 1 GPU NVIDIA phụ), hệ thống sử dụng biến môi trường `CUDA_VISIBLE_DEVICES` và tham số `device_index` để khóa chặt `Faster-Whisper` và `Local TTS` vào GPU phụ. Điều này đảm bảo GPU chính giữ nguyên 100% băng thông và VRAM cho công việc chính.
* **Tách luồng Audio khỏi Python GIL:** Thư viện `sounddevice` (bọc trên PortAudio C++) chạy callback thu/phát âm thanh trên một luồng C cấp thấp riêng biệt, giao tiếp với `asyncio` event loop của Python thông qua `loop.call_soon_threadsafe()`, loại bỏ hoàn toàn hiện tượng giật/rè tiếng do Global Interpreter Lock (GIL) của Python.

---

## 2. Phân tích Chuyên sâu Công nghệ Lõi (Deep-Dive Tech Stack)

### 2.1. Tầng Thu Âm & Tiền Xử Lý (Audio Front-End)
* **PortAudio / `sounddevice`:**
  * *Cơ chế:* Thiết lập luồng **Full-Duplex** (thu và phát đồng thời) với định dạng `int16`, tần số lấy mẫu `16000Hz` (chuẩn tối ưu cho các mô hình nhận diện giọng nói), kích thước khung (blocksize) `512 samples` (tương đương độ trễ phần cứng chỉ `32ms` mỗi khung).
* **Wake Word Detection (`openWakeWord`):**
  * *Cơ chế:* Sử dụng kiến trúc mạng nơ-ron tích chập siêu nhẹ chạy trên **ONNX Runtime** (CPU). Thay vì phân tích âm thanh thô, nó trích xuất đặc trưng Mel-spectrogram mỗi `80ms` và đưa qua mô hình phân loại nhị phân.
  * *Lý do chọn:* Hoạt động hoàn toàn offline, không gửi dữ liệu lên cloud khi chưa gọi từ khóa, tiêu tốn chưa tới 1% CPU và cho phép huấn luyện từ khóa tùy chỉnh (như *"Jarvis"*, *"Ê Jarvis"*) bằng dữ liệu giọng nói tổng hợp (Synthetic TTS data).
* **Voice Activity Detection (`Silero VAD v5`):**
  * *Cơ chế:* Mô hình mạng nơ-ron hồi quy (RNN) nhẹ (~2MB) chạy trên ONNX, đánh giá xác suất có tiếng người ($P_{speech} \in [0, 1]$) trên từng khung `32ms`.
  * *Kỹ thuật Ring Buffer (Bộ đệm vòng):* Hệ thống luôn giữ lại `300ms` âm thanh *trước* thời điểm VAD kích hoạt (`speech_pad_ms=300`) để không bao giờ bị mất âm tiết đầu tiên của câu nói (ví dụ: chữ "Mở..." trong "Mở trình duyệt").

### 2.2. Tầng Nhận Diện Giọng Nói (`Faster-Whisper` + `CTranslate2`)
* **Kiến trúc bên dưới:** Không dùng thư viện `openai-whisper` gốc (chạy trên PyTorch nặng nề), hệ thống sử dụng `Faster-Whisper` được viết lại trên engine suy luận **CTranslate2** (C++).
* **Kỹ thuật tối ưu độ trễ:**
  * **Quantization (Lượng tử hóa):** Sử dụng `compute_type="int8_float16"`. Các trọng số mạng được nén xuống 8-bit integer giúp giảm 50% dung lượng VRAM (chỉ chiếm ~1.1GB cho bản `large-v3-turbo`) và tăng tốc độ nhân ma trận trên Tensor Cores lên gấp 2–3 lần mà độ chính xác gần như không đổi.
  * **Greedy Decoding (`beam_size=1`):** Thay vì tìm kiếm chùm (beam search) tốn kém, dùng giải mã tham lam kết hợp `vad_filter=True` nội bộ để bỏ qua các khoảng lặng thừa.
  * **Code-switching Prompting:** Truyền danh sách từ vựng kỹ thuật vào `initial_prompt` để định hướng bộ giải mã xác suất của Whisper nhận diện chính xác câu tiếng Việt có chêm từ tiếng Anh chuyên ngành.

### 2.3. Tầng Bộ Não & Điều Phối (`LLM Router` + `Sentence Chunker`)
* **Mô hình ngôn ngữ (Hybrid LLM):**
  * Sử dụng `Gemini 2.5 Flash` hoặc `GPT-4o-mini` qua giao thức **Server-Sent Events (SSE) Streaming**. Tốc độ phản hồi token đầu tiên (TTFT) chỉ khoảng `250-350ms`.
  * Hỗ trợ **Native Parallel Tool Calling**: Cho phép LLM gọi nhiều công cụ cùng lúc trong một lượt suy nghĩ (ví dụ: *"Kiểm tra nhiệt độ GPU và mở Spotify"* -> LLM sinh ra 2 lời gọi hàm song song).
* **Thuật toán `Sentence Chunker` (Bộ đệm tách câu thông minh):**
  * Nếu đợi LLM sinh xong toàn bộ đoạn văn 100 chữ mới đưa vào TTS, độ trễ sẽ lên tới 3–4 giây.
  * *Giải pháp:* Bộ đệm nhận từng token từ luồng stream. Ngay khi phát hiện ranh giới ngắt nghỉ tự nhiên (dấu `.`, `?`, `!`, `;`, hoặc dấu `,` nếu độ dài cụm từ đã vượt quá 40 ký tự — tránh cắt vụn các từ viết tắt như `v.v.`, `1.5`), nó lập tức đẩy cụm từ đó sang hàng đợi TTS. Nhờ vậy, Jarvis bắt đầu đọc câu đầu tiên trong khi LLM vẫn đang viết câu thứ hai.

### 2.4. Tầng Tổng Hợp Giọng Nói (`Kokoro-82M` / `F5-TTS` / `Piper`)
* **Phân loại theo nhu cầu ngôn ngữ:**
  * **Tiếng Anh chuẩn giọng Jarvis (Điện ảnh):** Sử dụng **Kokoro-82M** (mô hình TTS 82 triệu tham số đột phá về tốc độ, đạt tốc độ nhanh hơn thời gian thực tới 50x trên GPU) hoặc **F5-TTS** (kiến trúc Diffusion + Flow Matching cho phép nhân bản giọng nói Zero-shot từ một đoạn mẫu 10 giây của Paul Bettany với ngữ điệu tự nhiên như người thật).
  * **Tiếng Việt tự nhiên độ trễ thấp:** Sử dụng **Piper TTS** (kiến trúc VITS chạy trên ONNX, độ trễ sinh âm thanh dưới `50ms` cho mỗi câu) hoặc tinh chỉnh **XTTS-v2** / **F5-TTS Vietnamese**.
* **Trích xuất dữ liệu sóng âm (FFT Analysis):** Trước khi đẩy mảng dữ liệu âm thanh (PCM float32) ra loa, hệ thống chạy phép biến đổi Fourier nhanh (**Fast Fourier Transform - `numpy.fft.rfft`**) chia dải tần thành 16–32 băng tần (frequency bands) và gửi sang giao diện HUD qua WebSocket để tạo hiệu ứng sóng âm đồng bộ từng nhịp nhả chữ.

### 2.5. Tầng Thực Thi Hành Động (`MCP - Model Context Protocol`)
* **Kiến trúc Client-Host-Server:**
  * Thay vì hard-code các hàm Python trực tiếp vào code của AI, Jarvis đóng vai trò là một **MCP Host**. Các nhóm chức năng được đóng gói thành các **MCP Server** độc lập giao tiếp qua chuẩn JSON-RPC 2.0.
  * *Lợi ích kỹ thuật:* Khi bạn viết thêm một tính năng mới (ví dụ: điều khiển nhà thông minh hoặc tự động hóa Git), bạn chỉ cần cắm thêm một file MCP Server mới vào file cấu hình mà không cần sửa đổi hay khởi động lại lõi âm thanh của Jarvis.
* **Các thư viện tương tác hệ điều hành Windows cấp thấp:**
  * `pycaw` (Python Core Audio Windows Library): Điều khiển trực tiếp COM interface của Windows Audio Session API để tăng/giảm âm lượng từng ứng dụng riêng biệt (ví dụ: *"Giảm nhỏ tiếng nhạc trên Chrome xuống 20% để tôi nghe rõ hơn"*).
  * `psutil` & `pynvml`: Truy xuất trực tiếp thông số phần cứng từ driver NVIDIA và nhân hệ điều hành (nhiệt độ GPU, VRAM, xung nhịp CPU, danh sách tiến trình).
  * `mss` + `Playwright`: Chụp màn hình siêu tốc qua Windows Desktop Duplication API (`mss`) và điều khiển trình duyệt không đầu (Headless/Headed browser) bằng `Playwright`.

---

## 3. Thiết kế Cấu trúc Thư mục Dự án (Project Skeleton)

```text
jarvis-core/
├── config/
│   ├── settings.yaml          # Cấu hình thiết bị Audio, ngưỡng VAD, GPU ID, MCP Servers
│   └── persona_prompt.txt     # System Prompt định hình nhân cách, phong cách trả lời ngắn gọn
├── src/
│   ├── audio/
│   │   ├── stream_manager.py  # Quản lý Full-Duplex PortAudio & cơ chế ngắt lời (Barge-in)
│   │   ├── wakeword.py        # Wrapper cho openWakeWord (ONNX)
│   │   └── vad_detector.py    # Silero VAD + Ring Buffer quản lý đoạn thoại
│   ├── pipeline/
│   │   ├── stt_engine.py      # Faster-Whisper (CTranslate2) + Warm-up routine
│   │   ├── llm_router.py      # Quản lý hội thoại, Streaming API & điều phối MCP Tools
│   │   ├── sentence_buffer.py # Thuật toán tách câu thông minh từ luồng Token
│   │   └── tts_engine.py      # Bộ tổng hợp giọng nói + tính toán phổ tần số FFT
│   ├── mcp_servers/           # Các Server công cụ độc lập chuẩn Model Context Protocol
│   │   ├── os_control.py      # Quản lý tiến trình, âm lượng từng app (pycaw), phần cứng
│   │   ├── dev_workflow.py    # Đọc log, thao tác Git, chạy kịch bản build tự động
│   │   ├── vision_screen.py   # Chụp màn hình tức thời (mss) phục vụ Vision LLM
│   │   └── web_automation.py  # Điều khiển trình duyệt & tra cứu thông tin (Playwright)
│   ├── memory/
│   │   └── context_store.py   # Lưu trữ lịch sử hội thoại ngắn hạn & bộ nhớ dài hạn (SQLite)
│   └── bridge/
│       └── websocket_hud.py   # WebSocket Server phát trạng thái & dữ liệu FFT cho UI
└── main.py                    # Điểm khởi chạy & điều phối Asyncio Event Loop
```

---

## 4. Lộ trình Phát triển Chi tiết 5 Giai đoạn (Development Roadmap)

### Giai đoạn 1: Dựng "Khung xương" Voice Loop & Barge-in (Tuần 1)
* **Mục tiêu:** Thiết lập đường ống âm thanh 2 chiều hoạt động ổn định, độ trễ TTFA `< 900ms`, ngắt lời mượt mà.
* **Chi tiết triển khai:**
  1. Xây dựng `stream_manager.py` với hai `asyncio.Queue`: `mic_queue` và `speaker_queue`.
  2. Tích hợp `Silero VAD` đọc từng khung 32ms từ `mic_queue`. Khi phát hiện giọng nói, gom các khung vào bộ đệm; khi khoảng lặng đạt `400ms`, đóng gói thành mảng `numpy` gửi sang `stt_engine.py`.
  3. Viết hàm `warmup()` cho `Faster-Whisper` chạy một đoạn nhiễu trắng 1 giây ngay lúc khởi động để nạp sẵn nhân CUDA vào VRAM.
  4. Triển khai `sentence_buffer.py` nối giữa `llm_router.py` và `tts_engine.py`.
  5. **Cơ chế Barge-in (Ngắt lời):** Tạo một cờ trạng thái `is_speaking = True` khi loa đang phát. Nếu trong lúc này `Silero VAD` phát hiện giọng người dùng liên tục trong `8 frames` (`256ms`), hệ thống lập tức phát tín hiệu `asyncio.Event()` để: (a) Xóa sạch `speaker_queue`, (b) Hủy tác vụ (Cancel Task) đang gọi API LLM, (c) Chuyển ngay sang trạng thái lắng nghe câu nói mới của bạn.
* **Tiêu chí nghiệm thu (DoD):** Có thể trò chuyện tự nhiên, chen ngang bất cứ lúc nào mà Jarvis dừng nói ngay lập tức trong vòng `< 100ms`.

### Giai đoạn 2: Xây dựng "Đôi tay" với MCP Action Layer (Tuần 2)
* **Mục tiêu:** Kết nối Jarvis với hệ điều hành Windows thông qua chuẩn MCP.
* **Chi tiết triển khai:**
  1. Tích hợp `mcp` Python SDK vào `llm_router.py` để tự động đọc danh sách công cụ (Tool Schemas) từ các server khai báo trong `settings.yaml`.
  2. Xây dựng `os_control.py` với các hàm chuẩn hóa:
     * `set_app_volume(app_name: str, level: int)`: Dùng `pycaw` tìm đúng tiến trình (ví dụ `chrome.exe`, `spotify.exe`) và chỉnh âm lượng.
     * `launch_or_focus_app(app_name: str)`: Tìm cửa sổ đang mở để đưa lên trên cùng (Focus) hoặc khởi chạy file thực thi nếu chưa mở.
     * `get_hardware_status()`: Trả về JSON chứa % CPU, nhiệt độ GPU, dung lượng VRAM trống.
  3. **Cơ chế Filler Audio (Âm thanh lấp khoảng trống):** Nếu một công cụ mất hơn `1.5s` để thực thi, ngay tại thời điểm LLM trả về yêu cầu `tool_call`, Jarvis tự động phát ngẫu nhiên một file âm thanh thu sẵn cực ngắn (ví dụ: *"Đang kiểm tra..."*, *"Để tôi xem..."*) từ ổ cứng để che giấu độ trễ xử lý.

### Giai đoạn 3: Cơ chế Bảo mật & Quản lý Bộ nhớ (Tuần 3)
* **Mục tiêu:** Đảm bảo an toàn tuyệt đối khi thực thi lệnh hệ thống và tạo khả năng ghi nhớ ngữ cảnh.
* **Chi tiết triển khai:**
  1. **Voice Confirmation Gate (Cổng xác nhận giọng nói):** Định nghĩa danh sách các tool nguy hiểm (`destructive_tools = ["kill_process", "delete_file", "execute_shell"]`). Khi LLM yêu cầu gọi các hàm này, `llm_router.py` chặn lại, lưu tham số hàm vào trạng thái chờ (`pending_action`) và yêu cầu Jarvis hỏi xác nhận bằng giọng nói. Chỉ khi lượt thoại tiếp theo của bạn được phân loại ý định (Intent) là đồng ý, hàm mới được kích hoạt.
  2. **Hybrid Memory (`context_store.py`):**
     * *Short-term:* Giữ 10 lượt hội thoại gần nhất trong RAM (Sliding Window) để duy trì mạch trò chuyện.
     * *Long-term:* Dùng `SQLite` lưu các cặp Key-Value về thói quen và đường dẫn dự án (ví dụ: `project_chinh -> D:/Projects/JarvisCore`), giúp Jarvis hiểu các lệnh tắt.

### Giai đoạn 4: Thị giác máy tính - "Đôi mắt" cho Jarvis (Tuần 4)
* **Mục tiêu:** Cho phép Jarvis quan sát và phân tích nội dung trên màn hình theo thời gian thực.
* **Chi tiết triển khai:**
  1. Xây dựng `vision_screen.py` dùng `mss` để chụp vùng màn hình đang chứa cửa sổ active (`GetForegroundWindow` qua `pywin32`), giảm kích thước cạnh dài xuống tối đa `1280px` và nén định dạng `WebP` (chất lượng 80%) để tối ưu dung lượng truyền tải.
  2. Khi người dùng đặt câu hỏi liên quan đến nội dung hiển thị, LLM gọi tool `inspect_active_screen()`. Ảnh chụp được mã hóa Base64 và gửi kèm vào luồng hội thoại đa phương thức (Multimodal Vision) để phân tích lỗi code, đọc tài liệu hoặc tóm tắt nội dung.

### Giai đoạn 5: Giao diện HUD Overlay & Nhân bản Giọng nói (Tuần 5)
* **Mục tiêu:** Hoàn thiện giao diện trực quan chuẩn điện ảnh và cá nhân hóa âm sắc.
* **Chi tiết triển khai:**
  1. **Voice Cloning:** Sử dụng **F5-TTS** hoặc **XTTS-v2** với tập dữ liệu mẫu (15–30 giây âm thanh sạch) để tạo giọng nói đặc trưng, lưu trữ sẵn vector đặc trưng giọng nói (Speaker Embedding) trên VRAM để không phải tính toán lại mỗi lần đọc.
  2. **HUD Overlay:** Xây dựng ứng dụng hiển thị lớp phủ trong suốt (dùng **Unity** cấu hình cửa sổ không viền, xuyên thấu chuột `WS_EX_TRANSPARENT` hoặc **WPF**). Ứng dụng kết nối tới `ws://localhost:8765`, nhận gói tin JSON 30 lần/giây chứa trạng thái (`IDLE`, `LISTENING`, `THINKING`, `SPEAKING`) và mảng 16 giá trị biên độ tần số `fft_bands` để điều khiển hiệu ứng Shader quả cầu năng lượng.

---

## 5. Phân tích Rủi ro Kỹ thuật & Giải pháp Xử lý (Engineering Mitigations)

| Vấn đề kỹ thuật | Nguyên nhân gốc rễ | Giải pháp khắc phục triệt để |
| :--- | :--- | :--- |
| **Tự kích hoạt do vọng âm (Acoustic Echo)** | Micro thu lại chính tiếng của Jarvis phát ra từ loa ngoài, khiến Silero VAD hiểu nhầm là người dùng đang ngắt lời. | 1. Bật **AEC (Acoustic Echo Cancellation)** cấp độ driver âm thanh của Windows.<br>2. Áp dụng **Dynamic VAD Thresholding**: Tự động nâng ngưỡng kích hoạt của Silero VAD từ `0.5` lên `0.85` trong suốt thời gian `is_speaking == True`. |
| **Sai lệch thuật ngữ Anh - Việt (Code-switching)** | Các mô hình STT thường phiên âm từ tiếng Anh kỹ thuật sang từ tiếng Việt đồng âm khi nói lẫn lộn trong một câu. | Truyền chuỗi từ khóa chuyên ngành vào tham số `initial_prompt` của `Faster-Whisper` và thiết lập `language="vi"` cố định thay vì để mô hình tự đoán ngôn ngữ mỗi lần nghe. |
| **Rò rỉ bộ nhớ VRAM khi chạy 24/7** | Các thư viện suy luận CUDA đôi khi giữ lại bộ nhớ đệm (cached allocator) sau hàng nghìn lượt chạy liên tiếp. | Thiết lập tác vụ dọn dẹp định kỳ (Garbage Collection) mỗi 60 phút lúc hệ thống ở trạng thái `IDLE`: gọi `gc.collect()` và giải phóng cache của engine suy luận. |
| **Tắc nghẽn luồng khi Tool bị treo** | Một kịch bản hệ thống hoặc truy vấn mạng bị treo vô thời hạn làm kẹt toàn bộ vòng lặp hội thoại. | Bọc mọi lời gọi thực thi MCP Tool trong `asyncio.wait_for(tool_task, timeout=15.0)`. Nếu quá 15 giây, tự động hủy tác vụ và báo cáo lỗi bằng giọng nói cho người dùng. |