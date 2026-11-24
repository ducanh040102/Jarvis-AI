"""Run the three speaker-echo recordings on the Windows desktop."""

import tempfile
import tkinter as tk
import wave
import winsound
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from tkinter import ttk

import sounddevice as sd
from record_samples import write_wav

REFERENCE = "Chuyển sang cửa sổ Discord."
STEPS = (
    ("user-only", "Đọc câu bên dưới khi thấy dòng Đang thu.", REFERENCE),
    ("speaker-only", "Giữ im lặng trong lúc loa phát.", ""),
    ("overlap", "Đọc câu bên dưới ngay khi nghe Hải Đăng bắt đầu nói.", REFERENCE),
)


def main() -> None:
    root = tk.Tk()
    root.title("Jarvis — Thử vọng âm Hải Đăng")
    playback = Path(".local/tts/hai-dang-2.wav").resolve()
    with wave.open(str(playback), "rb") as wav:
        duration = wav.getnframes() / wav.getframerate()
    devices = sd.query_devices()
    apis = sd.query_hostapis()
    mic = next((i for i, d in enumerate(devices) if "PD100X" in d["name"]
                and d["max_input_channels"] and apis[d["hostapi"]]["name"] == "MME"), None)
    if mic is None:
        raise SystemExit("PD100X MME unavailable")
    rate = round(devices[mic]["default_samplerate"])
    base = Path(".local/aec")
    base.mkdir(exist_ok=True)
    output = Path(tempfile.mkdtemp(prefix="hai-dang-", dir=base))
    frame = ttk.Frame(root, padding=20)
    frame.grid()
    hint = ttk.Label(frame, wraplength=440, font=("Segoe UI", 11))
    hint.grid(sticky="w")
    status = ttk.Label(frame, wraplength=440)
    status.grid(sticky="w", pady=10)
    index = 0

    def capture(step: int) -> None:
        name, _, transcript = STEPS[step]
        with sd.RawInputStream(device=mic, samplerate=rate, channels=1, dtype="int16") as stream:
            # Start the mic before playback so the first syllable is captured.
            lead, overflow = stream.read(rate // 4)
            lead = bytes(lead)
            if overflow:
                raise ValueError("Mic mất mẫu. Hãy thử lại.")
            try:
                if step:
                    winsound.PlaySound(str(playback), winsound.SND_FILENAME | winsound.SND_ASYNC | winsound.SND_NODEFAULT)
                data, overflow = stream.read(round((duration + 1) * rate))
                data = bytes(data)
            finally:
                if step:
                    winsound.PlaySound(None, 0)
            if overflow:
                raise ValueError("Mic mất mẫu. Hãy thử lại.")
        write_wav(output / f"{name}.wav", rate, lead + data)
        (output / f"{name}.txt").write_text(transcript, encoding="utf-8")

    def show_step() -> None:
        if index == len(STEPS):
            hint.config(text="Đã thu đủ 3 lượt. Bạn có thể đóng cửa sổ.")
            status.config(text="Báo Codex để phân tích kết quả.")
            return
        _, instruction, transcript = STEPS[index]
        hint.config(text=f"{index + 1}/3   {instruction}\n{transcript}")
        button.state(["!disabled"])

    def start() -> None:
        button.state(["disabled"])
        status.config(text="Đang thu…")
        future = worker.submit(capture, index)

        def check() -> None:
            nonlocal index
            if not future.done():
                root.after(50, check)
                return
            try:
                future.result()
            except (OSError, RuntimeError, ValueError, sd.PortAudioError) as error:
                status.config(text=str(error))
                button.state(["!disabled"])
                return
            index += 1
            status.config(text="Đã lưu lượt vừa thu.")
            show_step()

        root.after(50, check)

    button = ttk.Button(frame, text="Bắt đầu lượt thu", command=start)
    button.grid(sticky="w")
    show_step()
    with ThreadPoolExecutor(max_workers=1) as worker:
        root.mainloop()


if __name__ == "__main__":
    main()
