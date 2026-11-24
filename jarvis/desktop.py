import http.client
import json
import os
import tempfile
import tomllib
from pathlib import Path
from queue import Empty, SimpleQueue
from threading import Thread
from tkinter import EW, BooleanVar, StringVar, Tk, messagebox, ttk
from tkinter.scrolledtext import ScrolledText
from urllib.parse import urlsplit

import pywintypes
import win32crypt

from jarvis.__main__ import PERSONA, chat_turn
from jarvis.chat import Chat, tool_schemas
from jarvis.registry import Registry

ROOT = Path(__file__).resolve().parents[1]
LOCAL = ROOT / ".local"
PROFILE = LOCAL / "desktop.dpapi"
LOCAL_URL = "http://127.0.0.1:8080/v1"
LOCAL_MODEL = "qwen3.5-4b"
UI_FORBIDDEN = 1


def load_profile(path: Path) -> dict:
    try:
        payload = path.read_bytes()
    except FileNotFoundError:
        return {}
    _, data = win32crypt.CryptUnprotectData(payload, None, None, None, UI_FORBIDDEN)
    return json.loads(data)


def save_profile(path: Path, profile: dict) -> None:
    encrypted = win32crypt.CryptProtectData(
        json.dumps(profile).encode(), "Jarvis Desktop", None, None, None, UI_FORBIDDEN
    )
    path.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as stream:
        temp = Path(stream.name)
        try:
            stream.write(encrypted)
            stream.close()
            temp.replace(path)
        finally:
            temp.unlink(missing_ok=True)


class Desktop:
    def __init__(self, root: Tk):
        self.root = root
        root.title("Jarvis")
        root.geometry("850x650")
        root.minsize(580, 460)
        self.events = SimpleQueue()
        self.busy = False
        profile_error = False
        try:
            self.profile = load_profile(PROFILE)
        except (ValueError, OSError, pywintypes.error):
            self.profile = {}
            profile_error = True

        config_path = Path(os.environ.get("JARVIS_CONFIG", LOCAL / "jarvis.toml"))
        config = (
            tomllib.loads(config_path.read_text("utf-8"))
            if config_path.is_file()
            else {}
        )
        self.registry = Registry(config.get("apps", {}), LOCAL / "jarvis-audit.jsonl")
        self.schemas = tool_schemas(self.registry.allowlist)
        self.local_only = BooleanVar(value=not self.profile.get("api_key"))
        self.status = StringVar()
        self.messages = []

        style = ttk.Style(root)
        style.configure("Jarvis.Title.TLabel", font=("Bahnschrift", 24))
        style.configure("Jarvis.Hint.TLabel", foreground="#395269")
        frame = ttk.Frame(root, padding=20)
        frame.pack(fill="both", expand=True)
        ttk.Label(frame, text="Jarvis", style="Jarvis.Title.TLabel").pack(anchor="w")

        self.tabs = ttk.Notebook(frame)
        self.tabs.pack(fill="both", expand=True, pady=(10, 0))
        conversation = ttk.Frame(self.tabs, padding=12)
        settings = ttk.Frame(self.tabs, padding=16)
        self.tabs.add(conversation, text="Trò chuyện")
        self.tabs.add(settings, text="Kết nối")

        toolbar = ttk.Frame(conversation)
        toolbar.pack(fill="x", pady=(0, 10))
        self.local_toggle = ttk.Checkbutton(
            toolbar,
            text="Chỉ dùng Qwen local",
            variable=self.local_only,
            command=self.reset_chat,
        )
        self.local_toggle.pack(side="left")
        self.new_button = ttk.Button(
            toolbar, text="Cuộc trò chuyện mới", command=self.reset_chat
        )
        self.new_button.pack(side="right")
        self.transcript = ScrolledText(
            conversation,
            wrap="word",
            state="disabled",
            font=("Segoe UI", 11),
            background="#f3f7f8",
            foreground="#142934",
            relief="flat",
            padx=16,
            pady=12,
        )
        self.transcript.tag_configure(
            "speaker", foreground="#085f67", font=("Segoe UI", 11, "bold")
        )
        self.transcript.pack(fill="both", expand=True)
        composer = ttk.Frame(conversation)
        composer.pack(fill="x", pady=(10, 0))
        self.prompt = ttk.Entry(composer, font=("Segoe UI", 11))
        self.prompt.pack(side="left", fill="x", expand=True, ipady=4, padx=(0, 8))
        self.prompt.bind("<Return>", self.send)
        self.send_button = ttk.Button(composer, text="Gửi", command=self.send)
        self.send_button.pack(side="right")
        ttk.Label(
            conversation, textvariable=self.status, style="Jarvis.Hint.TLabel"
        ).pack(anchor="w", pady=(8, 0))

        settings.columnconfigure(1, weight=1)
        self.connection = {}
        for row, (name, label) in enumerate(
            (
                ("base_url", "Base URL"),
                ("model", "Model ID"),
                ("api_key", "API key"),
            )
        ):
            ttk.Label(settings, text=label).grid(
                row=row, column=0, sticky="w", padx=(0, 14)
            )
            entry = ttk.Entry(settings, show="*" if name == "api_key" else "")
            entry.grid(row=row, column=1, sticky=EW, pady=5, ipady=4)
            if name != "api_key":
                entry.insert(0, self.profile.get(name, ""))
            self.connection[name] = entry
        self.key_note = ttk.Label(settings, style="Jarvis.Hint.TLabel")
        self.key_note.grid(row=3, column=1, sticky="w", pady=(4, 12))
        ttk.Label(
            settings,
            wraplength=470,
            justify="left",
            text="Cloud nhận nội dung chat, lịch sử phiên và kết quả công cụ liên quan. "
            "Dùng Base URL của provider, ví dụ https://api.example.com/v1.",
        ).grid(row=4, column=0, columnspan=2, sticky="w", pady=(0, 14))
        buttons = ttk.Frame(settings)
        buttons.grid(row=5, column=1, sticky="w")
        self.save_button = ttk.Button(
            buttons, text="Lưu kết nối", command=self.save_connection
        )
        self.save_button.pack(side="left", padx=(0, 8))
        self.delete_button = ttk.Button(
            buttons, text="Xóa API key", command=self.delete_key
        )
        self.delete_button.pack(side="left")
        self.refresh_key_note()
        self.reset_chat()
        if profile_error:
            self.status.set(
                "Không đọc được kết nối đã lưu. Hãy nhập lại trong tab Kết nối."
            )
        self.root.after(40, self.poll)

    def refresh_key_note(self) -> None:
        hint = "Đã lưu khóa. Để trống nếu giữ khóa của endpoint hiện tại."
        self.key_note.configure(
            text=hint if self.profile.get("api_key") else "Chưa lưu khóa cloud."
        )

    def save_connection(self) -> None:
        profile = {name: field.get().strip() for name, field in self.connection.items()}
        try:
            url = urlsplit(profile["base_url"])
            if url.scheme != "https" or not url.hostname or not profile["model"]:
                raise ValueError("Cần nhập Base URL HTTPS và Model ID.")
            if url.path.rstrip("/").endswith("/chat/completions"):
                raise ValueError("Nhập Base URL trước phần /chat/completions.")
            if (
                profile["base_url"] == self.profile.get("base_url")
                and not profile["api_key"]
            ):
                profile["api_key"] = self.profile.get("api_key", "")
            if not profile["api_key"]:
                raise ValueError("Nhập API key cho endpoint này.")
            if any(not 33 <= ord(c) <= 126 for c in profile["api_key"]):
                raise ValueError("API key chứa ký tự không hợp lệ.")
            Chat(
                profile["base_url"], profile["model"], profile["api_key"], self.schemas
            )
            save_profile(PROFILE, profile)
        except (ValueError, OSError, pywintypes.error) as exc:
            messagebox.showerror("Không lưu được kết nối", str(exc), parent=self.root)
            return
        self.profile = profile
        self.connection["api_key"].delete(0, "end")
        self.refresh_key_note()
        self.local_only.set(False)
        self.reset_chat()
        self.tabs.select(0)

    def delete_key(self) -> None:
        try:
            profile = {**self.profile, "api_key": ""}
            save_profile(PROFILE, profile)
        except (OSError, pywintypes.error) as exc:
            messagebox.showerror("Không xóa được API key", str(exc), parent=self.root)
            return
        self.profile = profile
        self.connection["api_key"].delete(0, "end")
        self.refresh_key_note()
        self.local_only.set(True)
        self.reset_chat()

    def reset_chat(self) -> None:
        if not self.profile.get("api_key"):
            self.local_only.set(True)
        self.messages = [{"role": "system", "content": PERSONA}]
        self.transcript.configure(state="normal")
        self.transcript.delete("1.0", "end")
        self.transcript.configure(state="disabled")
        self.status.set(
            "Qwen3.5 · cục bộ"
            if self.local_only.get()
            else f"{self.profile['model']} · cloud / Qwen3.5 dự phòng"
        )
        self.prompt.focus_set()

    def append(self, text: str, tag: str = "") -> None:
        self.transcript.configure(state="normal")
        self.transcript.insert("end", text, tag)
        self.transcript.see("end")
        self.transcript.configure(state="disabled")

    def set_busy(self, busy: bool) -> None:
        self.busy = busy
        for button in (
            self.send_button,
            self.local_toggle,
            self.new_button,
            self.save_button,
            self.delete_button,
        ):
            button.state(["disabled" if busy else "!disabled"])

    def send(self, _event=None) -> None:
        prompt = self.prompt.get().strip()
        if self.busy or not prompt:
            return
        self.prompt.delete(0, "end")
        self.append("Bạn\n", "speaker")
        self.append(prompt + "\n\n")
        self.append("Jarvis\n", "speaker")
        self.set_busy(True)
        self.status.set("Đang chờ phản hồi…")
        messages = [*self.messages, {"role": "user", "content": prompt}]
        Thread(
            target=self.reply,
            args=(messages, self.local_only.get(), self.profile),
            daemon=True,
        ).start()

    def reply(self, messages: list[dict], local_only: bool, profile: dict) -> None:
        try:
            key_path = LOCAL / "llm" / "api-key"
            key = key_path.read_text("ascii").strip() if key_path.is_file() else ""
            local = Chat(LOCAL_URL, LOCAL_MODEL, key, self.schemas)
            cloud = (
                None
                if local_only
                else Chat(
                    profile["base_url"],
                    profile["model"],
                    profile["api_key"],
                    self.schemas,
                )
            )
            chat_turn(
                cloud or local,
                self.registry,
                messages,
                local if cloud else None,
                output=lambda text: self.events.put(("text", text)),
                notify=lambda notice: self.events.put(("notice", notice)),
            )
            self.events.put(("done", messages))
        except (
            OSError,
            ValueError,
            KeyError,
            TypeError,
            http.client.HTTPException,
        ) as exc:
            self.events.put(("error", str(exc)))

    def poll(self) -> None:
        try:
            while True:
                event, value = self.events.get_nowait()
                if event == "text":
                    self.append(value)
                elif event == "notice":
                    self.status.set(value)
                    self.append(f"[{value}]\n", "speaker")
                else:
                    if event == "done":
                        self.messages = value
                        self.append("\n")
                        if self.status.get() == "Đang chờ phản hồi…":
                            self.status.set("Sẵn sàng.")
                    else:
                        self.append(f"\nLỗi: {value}\n\n")
                        self.status.set("Lượt chat gặp lỗi.")
                    self.set_busy(False)
                    self.prompt.focus_set()
        except Empty:
            pass
        self.root.after(40, self.poll)


def main() -> None:
    root = Tk()
    try:
        Desktop(root)
    except (OSError, ValueError, TypeError) as exc:
        messagebox.showerror("Không mở được Jarvis", str(exc), parent=root)
        root.destroy()
        return
    root.mainloop()


if __name__ == "__main__":
    main()
