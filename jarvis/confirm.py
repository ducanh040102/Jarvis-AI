import asyncio
import json
import unicodedata
from collections.abc import Awaitable, Callable

Confirm = Callable[[str], Awaitable[str]]
ACCEPTED = {"đồng ý", "ừ", "làm đi", "yes"}


async def confirm_action(
    name: str, arguments: str, prompt: Confirm | None, timeout: float = 15
) -> bool:
    if prompt is None:
        return False
    action = json.dumps(
        {"tool": name, "arguments": json.loads(arguments)}, ensure_ascii=False
    )
    loop = asyncio.get_running_loop()
    deadline = loop.time() + timeout
    try:
        answer = await asyncio.wait_for(prompt(action), timeout=timeout)
    except (EOFError, TimeoutError):
        return False
    return (
        loop.time() < deadline
        and unicodedata.normalize("NFC", answer).strip().casefold() in ACCEPTED
    )
