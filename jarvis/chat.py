import http.client
import json
from collections.abc import Callable
from urllib.parse import urlsplit

from jarvis.registry import TOOLS

PROPERTIES = {
    "percent": {"type": "integer", "minimum": 0, "maximum": 100},
    "app": {"type": "string"},
    "url": {"type": "string"},
}
DESCRIPTIONS = {
    "set_volume": "Đặt âm lượng tuyệt đối. Bỏ app để chỉnh hệ thống, hoặc dùng tên file tiến trình.",
    "launch_or_focus_app": "Mở hoặc chuyển sang ứng dụng. app là tên trong allowlist.",
    "get_hardware_status": "Đọc tải CPU, RAM và dung lượng ổ đĩa.",
    "open_url": "Mở địa chỉ HTTP(S) trong trình duyệt. Cần URL đầy đủ.",
}


def tool_schemas(allowed_apps: dict[str, str]) -> list[dict]:
    schemas = []
    for name, tool in TOOLS.items():
        properties = {
            key: PROPERTIES[key] for key in sorted(tool.required | tool.optional)
        }
        if name == "launch_or_focus_app":
            if not allowed_apps:
                continue
            properties["app"] = {"type": "string", "enum": sorted(allowed_apps)}
        schemas.append(
            {
                "type": "function",
                "function": {
                    "name": name,
                    "description": DESCRIPTIONS[name],
                    "parameters": {
                        "type": "object",
                        "properties": properties,
                        "required": sorted(tool.required),
                        "additionalProperties": False,
                    },
                },
            }
        )
    return schemas


class ProviderUnavailable(ValueError):
    pass


class Chat:
    def __init__(
        self, base_url: str, model: str, api_key: str | None, tools: list[dict]
    ):
        url = urlsplit(base_url)
        loopback = url.hostname in {"localhost", "127.0.0.1", "::1"}
        if (
            not url.hostname
            or url.username is not None
            or url.query
            or url.fragment
            or (url.scheme != "https" and not (url.scheme == "http" and loopback))
        ):
            raise ValueError("JARVIS_BASE_URL cần HTTPS hoặc HTTP loopback.")
        self.url = url
        self.model = model
        self.api_key = api_key
        self.tools = tools

    def stream(self, messages: list[dict], emit: Callable[[str], None]) -> dict:
        if self.api_key is None:
            raise ProviderUnavailable("Chưa cấu hình khóa API cloud.")
        connection_class = (
            http.client.HTTPSConnection
            if self.url.scheme == "https"
            else http.client.HTTPConnection
        )
        connection = connection_class(self.url.hostname, self.url.port, timeout=60)
        headers = {"Content-Type": "application/json", "Accept": "text/event-stream"}
        if self.api_key:
            headers["Authorization"] = f"Bearer {self.api_key}"
        body = {"model": self.model, "messages": messages, "stream": True}
        if self.tools:
            body["tools"] = self.tools
        content = []
        calls = {}
        finish = None
        try:
            connection.request(
                "POST",
                self.url.path.rstrip("/") + "/chat/completions",
                json.dumps(body),
                headers,
            )
            response = connection.getresponse()
            if response.status != 200:
                error = f"Provider trả về HTTP {response.status}."
                if (
                    response.status in {401, 403, 404, 408, 429}
                    or response.status >= 500
                ):
                    raise ProviderUnavailable(error)
                raise ValueError(error)
            for line in response:
                if not line.startswith(b"data:"):
                    continue
                data = line[5:].strip()
                if data == b"[DONE]":
                    break
                event = json.loads(data)
                if "error" in event:
                    raise ValueError("Provider báo lỗi trong luồng phản hồi.")
                for choice in event.get("choices", []):
                    finish = choice.get("finish_reason") or finish
                    delta = choice["delta"]
                    text = delta.get("content") or ""
                    if text:
                        content.append(text)
                        emit(text)
                    for chunk in delta.get("tool_calls") or []:
                        call = calls.setdefault(
                            chunk["index"],
                            {
                                "id": "",
                                "type": "function",
                                "function": {"name": "", "arguments": ""},
                            },
                        )
                        call["id"] += chunk.get("id") or ""
                        function = chunk.get("function") or {}
                        for key in ("name", "arguments"):
                            call["function"][key] += function.get(key) or ""
        except (OSError, http.client.HTTPException) as exc:
            raise ProviderUnavailable("Mất kết nối với provider.") from exc
        finally:
            connection.close()

        if finish not in {"stop", "tool_calls"}:
            raise ValueError("Luồng phản hồi kết thúc trước khi hoàn tất.")
        message = {"role": "assistant", "content": "".join(content) or None}
        if finish == "tool_calls":
            if not calls or any(
                not call["id"] or not call["function"]["name"]
                for call in calls.values()
            ):
                raise ValueError("Provider trả về lời gọi công cụ thiếu thông tin.")
            message["tool_calls"] = [calls[index] for index in sorted(calls)]
        elif calls:
            raise ValueError("Provider chưa hoàn tất lời gọi công cụ.")
        return message
