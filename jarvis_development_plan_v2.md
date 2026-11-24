# JARVIS v2: KẾ HOẠCH THỰC THI (AMD RX 6700 XT, Windows, ưu tiên tiếng Việt)

> Tài liệu lịch sử. Kế hoạch hiện hành là [Jarvis Desktop cho Windows](jarvis_development_plan_v3.md).

> Bản chỉnh lại từ `jarvis_development_plan.md`. Giữ ý tưởng pipeline bất đồng bộ, bỏ mọi giả định CUDA, thêm ngân sách độ trễ thực tế, giai đoạn đo đạc trước khi cam kết, và mô hình bảo mật chặt hơn.

## 0. Ràng buộc và quyết định nền

| Hạng mục | Thực tế | Hệ quả |
|---|---|---|
| GPU | RX 6700 XT (RDNA2, 12GB, không CUDA) | Không dùng `faster-whisper`/CTranslate2 GPU. Dùng backend **Vulkan** (whisper.cpp, llama.cpp) hoặc ONNX Runtime **DirectML**. PyTorch ROCm trên Windows không hỗ trợ chính thức cho card này, nên tránh các mô hình bắt buộc PyTorch GPU. |
| CPU / RAM | i5-12400 (6 nhân/12 luồng), 32GB DDR4 | Đủ chạy VAD, wake word, TTS local và STT cỡ nhỏ/vừa trên CPU; mô hình lớn nên chạy trên GPU qua Vulkan. |
| Âm thanh | Loa ngoài; mic có lọc tiếng (khử ồn) | Đây là trường hợp khó nhất: loa phát ra sẽ lọt vào mic. Khử ồn của mic **không phải** khử vọng âm (AEC), nên vẫn cần giải pháp AEC riêng (Phase 0). |
| Ngôn ngữ | Tiếng Việt là chính, tiếng Anh dự phòng | STT và TTS phải được chọn bằng đo thực tế trên giọng của bạn. |
| Dữ liệu | Chỉ gửi **văn bản** lên cloud; giọng nói xử lý local | STT bắt buộc chạy local. LLM và TTS cloud nhận văn bản, nên vẫn lọc nội dung nhạy cảm (mục 6). |
| Môi trường | Chưa thấy Python; có `uv`, `git`, `node` | Dùng `uv` quản lý Python 3.12 và venv. |

Nguyên tắc: **mọi tầng (STT, LLM, TTS) nằm sau một interface, có ít nhất 2 nhà cung cấp** (một cloud, một local). Đổi nhà cung cấp chỉ cần sửa `settings.yaml`.

## 1. Mục tiêu đo được (thay cho SLA cũ)

Đo từ lúc **bạn ngừng nói** đến lúc **loa phát âm đầu tiên** (TTFA):

| Mốc | p50 | p90 |
|---|---|---|
| Mục tiêu v1 (phản hồi thẳng, không tool) | ≤ 1.6s | ≤ 2.4s |
| Mục tiêu nâng cao (STT streaming) | ≤ 1.2s | ≤ 1.8s |
| Có tool call | Phát câu báo trước trong ≤ 1.5s; kết quả theo sau | |

Ngân sách tham khảo cho mục tiêu v1:

| Tầng | Ngân sách |
|---|---|
| VAD chốt hết câu (hangover) | 350 ms |
| STT trên đoạn vừa nói (3–5s) | 300–500 ms |
| LLM token đầu (cloud, streaming) | 300–500 ms |
| Gom câu đầu tiên | 150–250 ms |
| TTS byte âm thanh đầu | 200–300 ms |
| Phát ra loa (buffer) | 50–80 ms |

Các mục tiêu khác:
- Barge-in: loa dừng ≤ 150 ms sau khi xác nhận giọng người (xác nhận 6 khung × 32 ms). Đo từ lúc xác nhận, không tính thời gian xác nhận.
- Idle: CPU ≤ 5%, GPU không bị chiếm khi bạn chơi game (STT chỉ tải lên GPU khi cần hoặc chạy CPU).
- Tỷ lệ lệnh đúng (intent + tham số) ≥ 90% trên bộ 50 câu lệnh thử của bạn.

Các con số này **chưa được chứng minh**; Giai đoạn 0 sẽ đo và điều chỉnh.

## 2. Kiến trúc

```
Mic → [Audio front-end: resample, (AEC), VAD, wake word / hotkey]
        → STT (Provider: whisper.cpp Vulkan | cloud)
        → Agent (LLM streaming + tool registry + confirmation gate + memory)
        → Sentence chunker → TTS (VieNeu-TTS Hải Đăng | Piper dự phòng)
        → Playback queue (flush được) → Loa
        ↘ Event bus → WebSocket → HUD (sau cùng)
```

- Một event loop `asyncio`, mỗi lượt hội thoại là một `Turn` có ID; hủy Turn = hủy LLM + TTS + xóa hàng đợi phát.
- Audio I/O dùng `sounddevice`, callback chỉ đẩy khung vào hàng đợi thread-safe (callback vẫn chạy Python, nên giữ nó ngắn, không xử lý nặng).
- STT local chạy **process riêng** (server whisper.cpp hoặc subprocess). Lợi ích: tránh tranh GIL, dễ khởi động lại, không rò VRAM vào process chính.
- Mỗi Turn ghi mốc thời gian: `speech_end, stt_done, llm_first_token, tts_first_audio, playback_start` vào log JSONL để vẽ biểu đồ độ trễ.

## 3. Lựa chọn công nghệ (mặc định và dự phòng)

| Tầng | Mặc định đề xuất | Dự phòng / ứng viên cần đo |
|---|---|---|
| VAD | Silero VAD (ONNX, CPU), khung 32 ms | WebRTC VAD |
| Wake word | Hotkey (giữ để nói) ở Phase 2; **openWakeWord "hey jarvis"** ở Phase 3 | Wake word tiếng Việt tùy biến chỉ làm nếu cần, tốn công huấn luyện |
| STT | **Local bắt buộc.** Chọn sau benchmark Phase 0 giữa: whisper.cpp Vulkan trên 6700XT (large-v3-turbo hoặc large-v3 lượng tử hóa), PhoWhisper chuyển sang ggml, sherpa-onnx tiếng Việt trên CPU | STT cloud chỉ như mốc so sánh độ chính xác, không dùng mặc định (gửi giọng lên cloud) |
| LLM | Gemini 2.5 Flash hoặc GPT-4o-mini (streaming + tool calling) | Local: llama.cpp Vulkan với Qwen 7–8B Q4 (chạy được trên 12GB, chậm hơn, tool calling kém hơn) |
| TTS tiếng Việt | **Hải Đăng** qua VieNeu-TTS v3 Turbo, ONNX INT8 trên CPU | Piper `vi_VN-vais1000-medium` chạy trên máy |
| TTS tiếng Anh | Edge/Azure neural hoặc Kokoro-82M (ONNX CPU) | Piper |
| Công cụ | Registry Python trong process (JSON schema) | Bọc thêm MCP ở Phase 4 |
| Bộ nhớ | SQLite (+ FTS5) | Vector DB chỉ khi thật sự cần |

Ghi chú quyết định:
- **Không dùng F5-TTS/XTTS-v2 làm đường chính**: cần PyTorch, trên AMD Windows phải chạy CPU, quá chậm cho hội thoại. Voice clone là tùy chọn cuối, và chỉ dùng giọng bạn có quyền (không clone diễn viên).
- **Phương án thử nghiệm (opt-in)**: Gemini Live / OpenAI Realtime (nói thẳng audio-to-audio, tiếng Việt tốt, độ trễ ~0.6–0.9s, có sẵn ngắt lời). Đổi lại: ít kiểm soát, tốn phí, âm thanh lên cloud. Lưu ý: Live API **gửi âm thanh giọng nói lên cloud**, mâu thuẫn với lựa chọn chỉ gửi văn bản. Vì vậy chỉ thử như một chế độ riêng, tắt mặc định, dùng cho các cuộc trò chuyện không nhạy cảm, để so sánh độ trễ và trải nghiệm. Pipeline local vẫn là đường chính.
- STT cloud có thể chính xác hơn, nhưng bạn đã chọn chỉ gửi văn bản nên STT chạy local. Nếu WER local không đạt ở Phase 0, quyết định lại với số liệu cụ thể.

## 4. Cấu trúc thư mục

```
jarvis/
├── pyproject.toml            # uv, Python 3.12
├── config/settings.yaml      # provider, thiết bị audio, ngưỡng, danh sách tool bật
├── config/persona.md
├── src/jarvis/
│   ├── core/       turn.py, events.py, metrics.py, config.py
│   ├── audio/      stream.py, vad.py, wakeword.py, playback.py, aec.py (tùy chọn)
│   ├── stt/        base.py, whispercpp.py, cloud.py
│   ├── llm/        base.py, gemini.py, openai.py, local.py
│   ├── tts/        base.py, edge.py, piper.py, chunker.py
│   ├── agent/      loop.py, tools/ (registry + từng nhóm), policy.py, confirm.py
│   ├── memory/     store.py
│   └── hud/        ws_server.py
├── tools/          benchmark_stt.py, benchmark_tts.py, latency_report.py
├── tests/          unit + bộ audio mẫu (tests/data/*.wav + transcript chuẩn)
└── main.py
```

## 5. Lộ trình (ước lượng cho 1 người, làm bán thời gian: 8–12 tuần)

### Phase 0: Đo đạc và dựng nền (3–5 ngày)
- Cài `uv`, Python 3.12, ffmpeg; khởi tạo repo, lint, test cơ bản.
- Thu 30–50 câu nói tiếng Việt thật của bạn (có lẫn từ kỹ thuật tiếng Anh, môi trường ồn nhẹ) kèm transcript chuẩn.
- Benchmark STT: WER và độ trễ trên 3–4 ứng viên (mục 3). Ghi vào `docs/benchmarks.md`.
- Benchmark TTS: độ trễ byte đầu và chấm nghe thử (edge, Azure, Piper).
- **AEC cho loa ngoài (rủi ro lớn nhất)**: đo xem mic có lọt tiếng loa không. Thử theo thứ tự: (1) chế độ giao tiếp/khử vọng âm của driver mic nếu có, (2) WebRTC AEC với tín hiệu tham chiếu lấy từ luồng phát của chính Jarvis, (3) giảm âm lượng loa và đặt mic xa loa, hướng ngược. Nếu không đạt, dùng **nhấn-để-nói/hotkey ngắt** khi dùng loa, hoặc đeo tai nghe khi cần ngắt lời.
- **Cổng kết thúc**: chọn STT/TTS mặc định, xác nhận ngân sách độ trễ có khả thi, hoặc quyết định chuyển sang Live API.

### Phase 1: Agent dạng văn bản và công cụ (1–1.5 tuần)
- CLI chat với LLM streaming, persona ngắn gọn.
- Tool registry với 4 công cụ ban đầu: `set_volume` (hệ thống/từng app, `pycaw`), `launch_or_focus_app` (qua **allowlist** trong config), `get_hardware_status` (`psutil`; GPU AMD đọc qua WMI/`pyadl` hoặc bỏ nếu không ổn định), `open_url`.
- Phân cấp quyền (mục 6) và `confirm.py`.
- Timeout cho mọi tool (`asyncio.wait_for`, 15s), log kiểm toán.
- **DoD**: 50 câu lệnh thử gõ bằng văn bản đạt ≥ 90% đúng tool và tham số; tool nguy hiểm luôn bị chặn đến khi xác nhận.

### Phase 2: Voice loop nhấn-để-nói (1.5–2 tuần)
- Bản đầu mặc định dùng push-to-talk. Giữ phím để thu, thả phím để gửi âm thanh sang STT → LLM stream → chunker → TTS → loa.
- Sentence chunker (tách ở `. ? ! ;` và `,` khi cụm dài; không cắt số thập phân, viết tắt) kèm unit test tiếng Việt.
- Hàng đợi phát có `flush()`; hotkey ngắt.
- Ghi metrics độ trễ từng tầng, tạo báo cáo `latency_report.py`.
- **DoD**: TTFA p50 ≤ 1.6s trên 30 lượt thử; ngắt bằng hotkey dừng loa ≤ 150 ms.

### Phase 3: Rảnh tay: VAD, wake word, barge-in (2–3 tuần)
- Silero VAD với pre-roll 300 ms; hangover chỉnh được (bắt đầu 350 ms).
- openWakeWord "hey jarvis" (nhận khung 80 ms, cần bộ đệm riêng khác với VAD 32 ms); cửa sổ chờ lệnh sau wake word.
- Barge-in: khi `speaking`, nâng ngưỡng VAD, cần ≥ 6 khung liên tiếp, rồi hủy Turn.
- Barge-in bằng giọng trên loa ngoài chỉ bật sau khi AEC được triển khai và kiểm chứng qua nhiều lượt. Trong bản đầu, dùng phím tắt để ngắt phát.
- STT streaming (sherpa-onnx) nếu cần hạ TTFA.
- **DoD**: 1 giờ chạy liên tục không tự kích hoạt sai quá 2 lần; barge-in hoạt động ≥ 90% trên 20 lần thử; không crash khi rút tai nghe/đổi thiết bị.

### Phase 4: Bộ nhớ, MCP, thị giác, web (2 tuần)
- SQLite: ghi nhớ sở thích và đường dẫn dự án, cửa sổ hội thoại ngắn hạn; lệnh "quên đi" xóa được.
- Bọc registry thành MCP server/client (stdio) nếu bạn muốn dùng công cụ bên thứ ba. Không làm sớm hơn.
- `inspect_active_screen`: chụp cửa sổ đang chọn (`mss` + `pywin32`), thu nhỏ ≤ 1280px; chỉ gửi khi bạn yêu cầu, có chặn theo tên cửa sổ/tiến trình nhạy cảm (trình quản lý mật khẩu, ngân hàng, email).
- Tra cứu web qua công cụ đọc-chỉ (search/fetch); Playwright điều khiển trình duyệt chỉ khi cần.
- **DoD**: nhớ đúng thông tin sau khi khởi động lại; chụp màn hình bị từ chối với cửa sổ nằm trong danh sách chặn.

### Phase 5: HUD, đóng gói, giọng riêng (tùy chọn, 1–2 tuần)
- HUD: trang web (canvas/WebGL) trong cửa sổ trong suốt luôn nằm trên cùng (Electron/Tauri/pywebview), nhận trạng thái và 16 băng FFT qua WebSocket. Dùng Unity chỉ nếu bạn thật sự muốn.
- Tự khởi động cùng Windows, icon khay, tắt/bật nhanh, chế độ "không làm phiền" khi chơi game.
- Voice clone chỉ khi có mô hình chạy nhanh được trên máy bạn, với giọng bạn có quyền dùng.

## 6. Bảo mật và an toàn

**Phân cấp công cụ**
| Cấp | Ví dụ | Hành vi |
|---|---|---|
| 0: Chỉ đọc | trạng thái phần cứng, giờ, tìm web | Chạy ngay |
| 1: Có thể hoàn tác | chỉnh âm lượng, mở/focus app trong allowlist, mở URL | Chạy ngay, ghi log |
| 2: Tác động thật | kill process, ghi/xóa file, git commit/push, gửi tin nhắn, chạy script | Cần xác nhận |
| 3: Cấm mặc định | shell tùy ý, thay đổi registry, cài phần mềm | Không có trong registry |

**Xác nhận**: Jarvis đọc lại chính xác hành động và tham số; chấp nhận chỉ bằng parser xác định ("đồng ý", "ừ", "làm đi", "yes" hoặc nhấn phím), không để LLM tự phán đoán ý định. Hết hạn sau 15s. Khi thực thi, dùng đúng tham số đã lưu, không để LLM sửa lại.

**Prompt injection**: nội dung từ web, màn hình, file, email là **dữ liệu không đáng tin**. Nội dung đó không được kích hoạt tool cấp 2 trở lên nếu không có xác nhận của bạn; tách rõ trong prompt hệ thống.

**Quyền riêng tư**: giọng nói/ảnh chỉ gửi cloud theo cấu hình; có công tắc "chế độ riêng tư" chuyển sang provider local; khóa API lưu trong biến môi trường hoặc Windows Credential Manager, không để trong repo.

## 7. Rủi ro chính

| Rủi ro | Giảm thiểu |
|---|---|
| STT tiếng Việt kém với từ kỹ thuật | Benchmark thật; `initial_prompt`/từ điển; thử PhoWhisper hoặc STT cloud |
| Độ trễ cao hơn dự tính | Log từng tầng; STT streaming; câu báo trước; phương án Live API |
| Tự kích hoạt do vọng âm (loa ngoài) | AEC có tín hiệu tham chiếu; nâng ngưỡng VAD khi đang nói; tắt mic tạm thời hoặc dùng hotkey ngắt nếu AEC chưa đạt |
| Vulkan/driver AMD không ổn định | Giữ đường CPU và cloud; STT chạy process riêng, tự khởi động lại |
| edge-tts đổi hoặc chặn API | Interface TTS có Azure/Piper thay thế |
| GPU tranh chấp khi chơi game | Mặc định nạp STT theo nhu cầu; cấu hình chạy CPU khi phát hiện game toàn màn hình |
| Phạm vi phình to | Mỗi Phase có DoD đo được; không bắt đầu Phase sau khi Phase trước chưa đạt |

## 8. Quyết định đã chốt

1. Âm thanh: **loa ngoài**, mic có khử ồn (chưa chắc có khử vọng âm, cần đo).
2. CPU: **i5-12400**; GPU: **RX 6700 XT** (Vulkan/DirectML).
3. Quyền riêng tư: **chỉ gửi văn bản lên cloud**; STT chạy local.
4. Live API: **thử như chế độ riêng, tắt mặc định** (vì nó gửi âm thanh lên cloud).
5. Tương tác giọng nói bản đầu: **push-to-talk** và **phím tắt ngắt phát** khi dùng loa ngoài.

## 9. Bước tiếp theo

Bắt đầu Phase 0: dựng khung dự án bằng `uv`, công cụ thu âm mẫu, benchmark STT local, thử AEC với loa ngoài, rồi quyết định STT/TTS mặc định bằng số liệu.
