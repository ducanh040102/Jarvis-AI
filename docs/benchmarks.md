# Jarvis Phase 0

## Thu giọng của bạn

Trong PowerShell tại `D:\Projects\Jarvis-AI`:

```powershell
$env:UV_CACHE_DIR = "$PWD\.local\uv-cache"vậy
$env:UV_PYTHON_INSTALL_DIR = "$PWD\.local\python"
uv run --locked python -X utf8 tools/record_samples.py --list-devices
uv run --locked python -X utf8 tools/record_samples.py --gui
```

Chọn **PD100X Podcast Microphone** trong cửa sổ. Nếu bản thu từ mục Windows WASAPI bị rè, thử mục MME của cùng mic. Chỉ thu cả bộ sau khi nghe rõ một câu thử.

Đọc câu khi cửa sổ báo đang thu. Mỗi lượt thu 6 giây, có thể đổi bằng `--seconds`. Bấm **Nghe lại** để kiểm tra mic, sửa câu tham chiếu nếu đã đọc khác, rồi bấm **Lưu và sang câu tiếp**. Bạn có thể đóng cửa sổ và chạy lại cùng lệnh để tiếp tục bộ 36 câu. WAV, transcript và báo cáo chi tiết lưu trong `.local/` và được Git bỏ qua. STT chạy trên máy.

## Đo STT trên giọng của bạn

```powershell
uv run --locked python tools/benchmark_stt.py --backend vulkan --model .local/models/ggml-large-v3-turbo-q5_0.bin
uv run --locked python tools/benchmark_stt.py --backend vulkan --model .local/models/ggml-small-q5_1.bin
```

Dùng `--backend cpu` với cùng mô hình để kiểm tra phương án dự phòng. Báo cáo JSON nằm trong `.local/reports/`. Mỗi đoạn WAV chạy qua một tiến trình mới. Thời gian đo gồm khởi chạy, nạp mô hình, nhận dạng và đọc kết quả. WER là tổng số lần chèn, xóa, thay thế chia cho tổng số từ tham chiếu. Khi tính điểm, dấu tiếng Việt được giữ, còn dấu câu và hoa thường được bỏ qua. Kiểm tra thêm tên ứng dụng, số và phần trăm trong từng transcript vì chúng ảnh hưởng trực tiếp đến lệnh.

## Kết quả sơ bộ trên RX 6700 XT

Đo ngày 23/11/2026 với 5 đoạn công khai từ [FLEURS tiếng Việt](https://huggingface.co/datasets/google/fleurs), mỗi đoạn 17–34 từ theo cách tách của bộ dữ liệu. Dùng `whisper.cpp` từ [MSYS2](https://packages.msys2.org/packages/mingw-w64-ucrt-x86_64-whisper.cpp), 6 luồng, CPU i5-12400 và GPU RX 6700 XT.

| Mô hình | Backend | WER | p50 | p90 |
|---|---|---:|---:|---:|
| small Q5_1 | CPU | 18,4% | 3,71 s | 4,36 s |
| small Q5_1 | Vulkan | 19,1% | 1,05 s | 3,61 s |
| large-v3-turbo Q5_0 | CPU | 8,5% | 9,46 s | 10,16 s |
| large-v3-turbo Q5_0 | Vulkan | 8,5% | 1,81 s | 2,57 s |

## Kết quả trên 36 câu của người dùng

Tất cả 36 mẫu có transcript và WAV mono PCM 16-bit ở 44,1 kHz. Chạy trên RX 6700 XT với 6 luồng và ngôn ngữ `vi`. Lượt khởi động mới dùng `whisper-cli` cho từng WAV. Lượt nạp sẵn dùng `whisper-server` qua `127.0.0.1`, bỏ lượt đầu làm nóng và đo từ lúc gửi WAV đến lúc đọc bản chép. Hai chương trình có cấu hình giải mã riêng, nên không thể quy chênh lệch WER cho việc nạp sẵn mô hình.

| Mô hình | Cách chạy | WER | p50 | p90 | Câu chép khớp |
|---|---|---:|---:|---:|---:|
| small Q5_1 | Khởi động mới | 43,9% | 725 ms | 825 ms | 3/36 |
| large-v3-turbo Q5_0 | Khởi động mới | 45,5% | 1.274 ms | 1.341 ms | 13/36 |
| small Q5_1 | Nạp sẵn | 46,6% | 187 ms | 263 ms | 3/36 |
| large-v3-turbo Q5_0 | Nạp sẵn | 19,4% | 594 ms | 604 ms | 16/36 |

Với `large-v3-turbo` nạp sẵn, `CPU` vẫn có thể thành `GPU`, `Vulkan` và `GitHub` có thể bị chép theo âm, và `Edge` có thể thành `S`. WER tính cả khác biệt trình bày như `bốn mươi lăm phần trăm` và `45%`. Số đo chỉ gồm bước nhận dạng giọng nói.

## So sánh tiền xử lý trên 36 câu

Cùng một tiến trình `whisper-server` nạp sẵn `large-v3-turbo Q5_0` trên Vulkan, chạy bốn biến thể của mỗi câu và luân phiên thứ tự. Chuẩn hóa đỉnh đến khoảng −12 dBFS, tăng tối đa 8 lần. Cắt im lặng theo mức tín hiệu ở khung 20 ms và giữ thêm 250 ms ở mỗi đầu. Các biến thể được tạo trong bộ nhớ từ WAV gốc.

| Tiền xử lý | WER | Câu chép khớp | p50 | Độ dài WAV trung vị |
|---|---:|---:|---:|---:|
| WAV gốc | 19,8% | 16/36 | 619 ms | 6,00 s |
| Chuẩn hóa mức âm | 19,0% | 16/36 | 620 ms | 6,00 s |
| Cắt im lặng | 19,0% | 16/36 | 618 ms | 2,99 s |
| Cắt và chuẩn hóa | 19,8% | 15/36 | 616 ms | 2,99 s |

Giữ WAV gốc cho đường nhận dạng hiện tại. Cắt im lặng giảm chiều dài WAV, còn độ trễ nhận dạng và số câu đúng gần như giữ nguyên. Các lỗi `CPU` thành `GPU` và `Edge` thành `S` vẫn xuất hiện ở cả bốn biến thể. Báo cáo chi tiết nằm trong `.local/reports/samples-preprocessing-vulkan.json`.

## Giọng đọc và tiếng loa lọt vào mic

Piper `vi_VN-vais1000-medium` tạo được ba mẫu WAV trên máy. Sau một lượt làm nóng, 9 lần đo cho thời gian đến khối PCM đầu tiên từ 69 đến 168 ms, trung vị 110 ms. Phép đo chưa tính thời gian phát ra loa. Edge `HoaiMy` và `NamMinh` không trả âm thanh trong lượt thử. Các mẫu nghe và số đo nằm trong `.local/tts/`.

Người dùng đã nghe thử và chọn **Hải Đăng** làm giọng mặc định. VieNeu-TTS v3 Turbo (`vieneu` 3.8.5, ONNX INT8 trên CPU) đã tổng hợp cùng ba câu thử. Sau khi làm nóng, khối âm thanh đầu tiên đến trong 155–215 ms, trung vị 191 ms. Toàn bộ câu tạo xong trong 663–1.065 ms. Các tệp `hai-dang-1.wav` đến `hai-dang-3.wav` và kết quả nằm trong `.local/tts/`.

Phát câu Piper dài 2,55 giây qua `Speaker Out` ở mức âm lượng hiện tại và thu bằng PD100X qua MME. RMS lớn nhất trên cửa sổ 100 ms tăng từ −47,4 dBFS lúc lấy mẫu nền lên −39,5 dBFS khi phát, chênh 7,9 dB. WAV và số đo lưu trong `.local/aec/`.

### Thử giọng Hải Đăng qua loa ngoài

Dùng PD100X qua MME. Người dùng đọc “Chuyển sang cửa sổ Discord.”, loa phát câu “Nhiệt độ GPU hiện tại là 62 độ C.”. Chép ba bản thu bằng `whisper-cli`, `large-v3-turbo Q5_0` trên Vulkan. Mức tín hiệu là RMS cao nhất trong khung 100 ms.

| Lượt thu | Mức tín hiệu | Whisper chép |
|---|---:|---|
| Chỉ người dùng | −22,8 dBFS | Chuyển sang cửa tổ Discord |
| Chỉ loa | −35,9 dBFS | Nhiệt độ CPU hiện tại là 62 độ C |
| Người dùng nói đè lên loa | −19,6 dBFS | Chuyển sang cửa sổ Discord |

Tiếng loa đủ rõ để STT chép lại khi người dùng im lặng. Lệnh Discord được nhận ra trong một lượt nói đè lên loa. Phép đo chưa thử AEC, wake word hoặc thời gian ngắt phát. Bản đầu dùng phím để nói và phím ngắt khi chạy qua loa ngoài. Chỉ bật ngắt lời bằng giọng sau khi AEC được triển khai và kiểm tra trên nhiều lượt. Số đo chi tiết nằm trong `.local/aec/hai-dang-y9dgb35l/results.json`.
