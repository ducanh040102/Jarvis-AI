import asyncio
import json
import os
import re
import subprocess
import sys
from collections.abc import Awaitable, Callable
from dataclasses import dataclass
from datetime import UTC, datetime
from pathlib import Path
from urllib.parse import urlsplit

from jarvis.confirm import Confirm, confirm_action

TIMEOUT = 15


@dataclass(frozen=True)
class Tool:
    level: int
    required: frozenset[str] = frozenset()
    optional: frozenset[str] = frozenset()


TOOLS = {
    "set_volume": Tool(1, frozenset({"percent"}), frozenset({"app"})),
    "launch_or_focus_app": Tool(1, frozenset({"app"})),
    "get_hardware_status": Tool(0),
    "open_url": Tool(1, frozenset({"url"})),
}

Runner = Callable[[str, dict], Awaitable[dict]]


async def run_windows(name: str, args: dict) -> dict:
    executable = Path(sys.executable)
    if executable.name.casefold() == "pythonw.exe":
        executable = executable.with_name("python.exe")
    process = await asyncio.create_subprocess_exec(
        executable,
        "-m",
        "jarvis.windows",
        stdin=asyncio.subprocess.PIPE,
        stdout=asyncio.subprocess.PIPE,
        stderr=asyncio.subprocess.DEVNULL,
        creationflags=subprocess.CREATE_NO_WINDOW if sys.platform == "win32" else 0,
    )
    try:
        output, _ = await process.communicate(json.dumps([name, args]).encode())
    finally:
        if process.returncode is None:
            try:
                process.kill()
            except ProcessLookupError:
                pass
            await process.wait()
    if process.returncode:
        raise ValueError(f"Windows không thực thi được {name}.")
    response = json.loads(output)
    if "error" in response:
        raise ValueError(response["error"])
    return response["result"]


class Registry:
    def __init__(
        self,
        allowlist: dict[str, str],
        audit_path: Path,
        *,
        runner: Runner = run_windows,
        tools: dict[str, Tool] | None = None,
    ):
        self.allowlist = {name.casefold(): value for name, value in allowlist.items()}
        self.audit_path = audit_path
        self.runner = runner
        self.tools = dict(TOOLS if tools is None else tools)

    def _validate(self, name: str, tool: Tool, args: dict) -> dict:
        if not isinstance(args, dict) or not tool.required <= args.keys() <= (
            tool.required | tool.optional
        ):
            raise ValueError("Tham số không khớp công cụ.")
        args = args.copy()
        if name == "set_volume":
            percent = args["percent"]
            if type(percent) is not int or not 0 <= percent <= 100:
                raise ValueError("percent phải là số nguyên từ 0 đến 100.")
            if "app" in args:
                app = args["app"]
                if not isinstance(app, str) or not re.fullmatch(
                    r"[\w.-]+(?: [\w.-]+)*", app
                ):
                    raise ValueError("app phải là tên tiến trình, ví dụ chrome.exe.")
                app = app.casefold()
                args["app"] = app if app.endswith(".exe") else app + ".exe"
        elif name == "launch_or_focus_app":
            app = args["app"]
            if not isinstance(app, str) or app.casefold() not in self.allowlist:
                raise ValueError("Ứng dụng chưa có trong allowlist.")
            app = app.casefold()
            path = Path(self.allowlist[app])
            if not path.is_absolute() or path.suffix.casefold() != ".exe":
                raise ValueError("Allowlist cần đường dẫn tuyệt đối tới tệp .exe.")
            args = {"app": app, "executable": os.path.normpath(path)}
        elif name == "open_url":
            url = args["url"]
            if not isinstance(url, str) or re.search(r"[\s\\\x00-\x1f\x7f]", url):
                raise ValueError("URL không hợp lệ.")
            parts = urlsplit(url)
            if (
                parts.scheme not in {"http", "https"}
                or not parts.hostname
                or parts.username is not None
                or parts.port == 0
            ):
                raise ValueError(
                    "Chỉ chấp nhận URL HTTP(S) không kèm thông tin đăng nhập."
                )
        return args

    def _audit(self, name: str, level: int | None, status: str) -> None:
        self.audit_path.parent.mkdir(parents=True, exist_ok=True)
        entry = {
            "time": datetime.now(UTC).isoformat(),
            "tool": name,
            "level": level,
            "status": status,
        }
        with self.audit_path.open("a", encoding="utf-8") as stream:
            stream.write(json.dumps(entry) + "\n")

    async def dispatch(
        self, name: str, args: dict, confirm: Confirm | None = None
    ) -> dict:
        tool = self.tools.get(name)
        level = tool.level if tool else None
        status = "blocked"
        try:
            if level not in (0, 1, 2):
                return {"error": "Công cụ không được phép."}
            status = "invalid"
            arguments = json.dumps(self._validate(name, tool, args), allow_nan=False)
            if level == 2:
                status = "unconfirmed"
                if not await confirm_action(name, arguments, confirm, TIMEOUT):
                    return {"error": "Hành động chưa được xác nhận."}

            self._audit(name, level, "started")
            status = "error"
            result = await asyncio.wait_for(
                self.runner(name, json.loads(arguments)), TIMEOUT
            )
            status = "ok"
            return {"result": result}
        except TimeoutError:
            status = "timeout"
            return {"error": "Công cụ vượt quá 15 giây."}
        except ValueError as exc:
            return {"error": str(exc)}
        finally:
            self._audit(name, level, status)
