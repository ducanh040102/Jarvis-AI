import argparse
import array
import math
import tempfile
import wave
from pathlib import Path

import sounddevice as sd

PROMPTS = Path(__file__).with_name("prompts_vi.txt")


def record(device: int | None, seconds: float) -> tuple[int, bytes]:
    rate = round(sd.query_devices(device, "input")["default_samplerate"])
    with sd.RawInputStream(device=device, samplerate=rate, channels=1, dtype="int16") as stream:
        data, overflow = stream.read(round(seconds * rate))
    if overflow:
        raise ValueError("Mic bị mất mẫu. Hãy thu lại câu này.")
    samples = bytes(data)
    if not has_signal(rate, samples):
        raise ValueError("Tín hiệu mic quá nhỏ. Kiểm tra mic có bị tắt hoặc giảm gain rồi thu lại.")
    return rate, samples


def has_signal(rate: int, data: bytes) -> bool:
    samples = array.array("h", data)
    frames = rate // 10
    # ponytail: a 100 ms RMS floor catches silence, but listening checks speech quality.
    return any(
        sum(value * value for value in samples[start:start + frames]) >= frames * 160**2
        for start in range(0, len(samples) - frames + 1, frames)
    )


def write_wav(path: Path, rate: int, data: bytes) -> None:
    with wave.open(str(path), "wb") as wav:
        wav.setparams((1, 2, rate, 0, "NONE", "not compressed"))
        wav.writeframes(data)


def preview_audio(data: bytes) -> bytes:
    samples = array.array("h", data)
    peak = max(map(abs, samples), default=0)
    if not 0 < peak < 16_384:
        return data
    gain = min(8, 16_384 / peak)
    return array.array("h", (round(value * gain) for value in samples)).tobytes()


def save(sample: Path, reference: str, recording: tuple[int, bytes]) -> None:
    with tempfile.TemporaryDirectory(dir=sample.parent) as temporary:
        pending = Path(temporary) / "sample"
        pending.mkdir()
        write_wav(pending / "audio.wav", *recording)
        (pending / "reference.txt").write_text(reference, encoding="utf-8")
        pending.rename(sample)


def record_window(args: argparse.Namespace, prompts: list[str]) -> None:
    import tkinter as tk
    import winsound
    from concurrent.futures import ThreadPoolExecutor
    from tkinter import ttk

    root = tk.Tk()
    root.title("Jarvis Phase 0 — Chọn đầu vào mic")
    root.resizable(False, False)
    frame = ttk.Frame(root, padding=20)
    frame.grid()
    devices = {index: device for index, device in enumerate(sd.query_devices()) if device["max_input_channels"]}
    host_apis = sd.query_hostapis()
    device_ids = list(devices)
    selected_id = args.device if args.device is not None else sd.default.device[0]
    ttk.Label(frame, text="Đầu vào mic").grid(sticky="w")
    mic = ttk.Combobox(frame, state="readonly", width=62, font=("Segoe UI", 10), values=[
        f"{index} · {device['name']} ({host_apis[device['hostapi']]['name']})"
        for index, device in devices.items()
    ])
    mic.grid(sticky="ew", pady=(4, 0))
    if selected_id in devices:
        mic.current(device_ids.index(selected_id))
    prompt_label = ttk.Label(frame, wraplength=500, font=("Segoe UI", 15), width=45)
    prompt_label.grid(sticky="w", pady=(12, 8))
    status = ttk.Label(frame, wraplength=500, font=("Segoe UI", 10))
    status.grid(sticky="w", pady=(0, 8))
    ttk.Label(frame, text="Sửa dòng này nếu bạn đã đọc khác câu gợi ý.").grid(sticky="w")
    reference = tk.StringVar()
    ttk.Entry(frame, textvariable=reference, font=("Segoe UI", 11)).grid(sticky="ew", pady=4)
    actions = ttk.Frame(frame)
    actions.grid(sticky="w", pady=(8, 0))
    samples = iter((i, prompt, args.output / f"{i:03d}") for i, prompt in enumerate(prompts, 1))
    current = None
    recording = None

    def advance() -> None:
        nonlocal current, recording
        recording = None
        winsound.PlaySound(None, 0)
        play_button.state(["disabled"])
        save_button.state(["disabled"])
        current = next((item for item in samples if not item[2].exists()), None)
        if current is None:
            prompt_label.config(text="Đã thu đủ câu mẫu.")
            status.config(text="Bạn có thể đóng cửa sổ.")
            record_button.state(["disabled"])
            return
        index, prompt, _ = current
        prompt_label.config(text=f"{index}/{len(prompts)}   {prompt}")
        reference.set(prompt)
        status.config(text="Bấm Thu âm và đọc khi thấy dòng Đang thu.")

    def capture() -> None:
        nonlocal recording
        selected = mic.current()
        if selected < 0:
            status.config(text="Hãy chọn đầu vào mic.")
            return
        recording = None
        winsound.PlaySound(None, 0)
        for control in (record_button, play_button, save_button, speaker_button, mic):
            control.state(["disabled"])
        status.config(text="Chuẩn bị…")

        def start() -> None:
            status.config(text=f"Đang thu {args.seconds:g} giây…")
            future = worker.submit(record, device_ids[selected], args.seconds)

            def check() -> None:
                nonlocal recording
                if not future.done():
                    root.after(50, check)
                    return
                record_button.state(["!disabled"])
                speaker_button.state(["!disabled"])
                mic.state(["!disabled"])
                try:
                    recording = future.result()
                    rate, data = recording
                    write_wav(preview_path, rate, preview_audio(data))
                except (OSError, ValueError, sd.PortAudioError) as error:
                    status.config(text=str(error))
                    return
                status.config(text="Đã thu xong. Nút Nghe lại tăng âm cho bản nghe thử.")
                play_button.state(["!disabled"])
                save_button.state(["!disabled"])

            root.after(50, check)

        root.after(500, start)

    def play(path: Path) -> None:
        try:
            winsound.PlaySound(str(path), winsound.SND_FILENAME | winsound.SND_ASYNC | winsound.SND_NODEFAULT)
        except RuntimeError as error:
            status.config(text=f"Không phát được bản thu. {error}")

    def accept() -> None:
        transcript = reference.get().strip()
        if current is None or recording is None or not transcript:
            status.config(text="Hãy nhập câu bạn đã đọc.")
            return
        try:
            save(current[2], transcript, recording)
        except OSError as error:
            status.config(text=f"Không lưu được bản thu. {error}")
            return
        advance()

    record_button = ttk.Button(actions, text="Thu âm / Thu lại", command=capture)
    play_button = ttk.Button(actions, text="Nghe lại", command=lambda: play(preview_path))
    save_button = ttk.Button(actions, text="Lưu và sang câu tiếp", command=accept)
    speaker_button = ttk.Button(actions, text="Thử loa", command=lambda: play(speaker_path))
    for column, button in enumerate((record_button, play_button, save_button, speaker_button)):
        button.grid(row=0, column=column, padx=(0, 6))

    with tempfile.TemporaryDirectory(dir=args.output) as temporary, ThreadPoolExecutor(max_workers=1) as worker:
        preview_path = Path(temporary) / "preview.wav"
        speaker_path = Path(temporary) / "speaker.wav"
        rate = 16_000
        tone = array.array("h", (round(4_000 * math.sin(math.tau * 440 * i / rate)) for i in range(rate // 2)))
        write_wav(speaker_path, rate, tone.tobytes())
        advance()
        try:
            root.mainloop()
        finally:
            winsound.PlaySound(None, 0)


def main() -> None:
    parser = argparse.ArgumentParser(description="Thu WAV và transcript tiếng Việt trên máy.")
    parser.add_argument("--list-devices", action="store_true")
    parser.add_argument("--gui", action="store_true")
    parser.add_argument("--device", type=int)
    parser.add_argument("--seconds", type=float, default=6)
    parser.add_argument("--output", type=Path, default=Path(".local/samples"))
    args = parser.parse_args()
    if args.list_devices:
        print(sd.query_devices())
        return
    if not 1 <= args.seconds <= 30:
        parser.error("--seconds phải từ 1 đến 30.")

    prompts = PROMPTS.read_text(encoding="utf-8").splitlines()
    args.output.mkdir(parents=True, exist_ok=True)
    for sample in args.output.iterdir():
        if sample.name.isdecimal() and not all((sample / name).is_file() for name in ("audio.wav", "reference.txt")):
            parser.error(f"Mẫu ghi dở tại {sample}.")
    if args.gui:
        record_window(args, prompts)
        return

    print("Enter để thu. Nhập q để dừng. Các câu đã lưu sẽ tự bỏ qua khi chạy lại.")
    for index, prompt in enumerate(prompts, 1):
        sample = args.output / f"{index:03d}"
        if sample.is_dir():
            continue
        print(f"\n[{index}/{len(prompts)}] {prompt}")
        while True:
            action = input("Enter để thu hoặc q để dừng: ").strip().casefold()
            if action == "q":
                return
            if action:
                continue
            print(f"Đang thu {args.seconds:g} giây…", flush=True)
            try:
                rate, data = record(args.device, args.seconds)
            except (ValueError, sd.PortAudioError) as error:
                print(error)
                continue
            reference = input("Enter để lưu câu gợi ý, nhập câu thực tế hoặc /r để thu lại: ").strip()
            if reference == "/r":
                continue

            save(sample, reference or prompt, (rate, data))
            print(f"Đã lưu {sample}")
            break


if __name__ == "__main__":
    try:
        main()
    except (EOFError, KeyboardInterrupt):
        raise SystemExit("\nĐã dừng thu âm.") from None
