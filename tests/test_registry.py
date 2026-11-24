import asyncio
import json
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import AsyncMock, patch

from jarvis.registry import TOOLS, Registry, Tool


class RegistryTests(unittest.IsolatedAsyncioTestCase):
    def setUp(self):
        directory = self.enterContext(tempfile.TemporaryDirectory())
        self.audit = Path(directory) / "audit.jsonl"
        self.executable = str(Path(sys.executable).with_name("example.exe"))
        self.runner = AsyncMock(return_value={"ok": True})
        self.registry = Registry(
            {"example": self.executable},
            self.audit,
            runner=self.runner,
            tools={
                **TOOLS,
                "change": Tool(2, frozenset({"target"})),
                "forbidden": Tool(3),
            },
        )

    async def test_four_tools_pass_only_normalized_arguments(self):
        cases = [
            ("set_volume", {"percent": 40}, {"percent": 40}),
            (
                "set_volume",
                {"percent": 40, "app": "Chrome"},
                {"percent": 40, "app": "chrome.exe"},
            ),
            (
                "launch_or_focus_app",
                {"app": "Example"},
                {
                    "app": "example",
                    "executable": self.executable,
                },
            ),
            ("get_hardware_status", {}, {}),
            (
                "open_url",
                {"url": "https://example.org/"},
                {"url": "https://example.org/"},
            ),
        ]
        for name, requested, expected in cases:
            with self.subTest(name=name, requested=requested):
                self.assertIn("result", await self.registry.dispatch(name, requested))
                self.runner.assert_awaited_with(name, expected)

    async def test_invalid_and_forbidden_requests_never_run(self):
        for name, args in [
            ("set_volume", {"percent": True}),
            ("set_volume", {"percent": 101}),
            ("launch_or_focus_app", {"app": "unknown"}),
            ("launch_or_focus_app", {"app": "example", "executable": "other.exe"}),
            ("open_url", {"url": "file:///C:/file"}),
            ("open_url", {"url": "https://user@example.org/"}),
            ("open_url", {"url": "https://example.org/\n"}),
            ("get_hardware_status", {"extra": True}),
            ("forbidden", {}),
            ("shell", {}),
        ]:
            with self.subTest(name=name, args=args):
                self.assertIn("error", await self.registry.dispatch(name, args))
        self.runner.assert_not_awaited()

    async def test_confirmation_executes_only_the_displayed_arguments(self):
        args = {"target": ["original"]}
        self.assertIn("error", await self.registry.dispatch("change", args))
        denial = AsyncMock(return_value="yes, but change the target")
        self.assertIn("error", await self.registry.dispatch("change", args, denial))
        self.runner.assert_not_awaited()

        async def confirm(action):
            self.assertEqual(json.loads(action), {"tool": "change", "arguments": args})
            self.runner.assert_not_awaited()
            args["target"][0] = "changed"
            return " ĐỒNG Ý "

        self.assertIn("result", await self.registry.dispatch("change", args, confirm))
        self.runner.assert_awaited_once_with("change", {"target": ["original"]})

    async def test_confirmation_expiry_and_execution_timeout(self):
        async def slow(*_):
            await asyncio.sleep(1)

        with patch("jarvis.registry.TIMEOUT", 0.01):
            self.assertIn(
                "error", await self.registry.dispatch("change", {"target": "x"}, slow)
            )
            self.runner.assert_not_awaited()
            self.runner.side_effect = slow
            self.assertIn(
                "error", await self.registry.dispatch("get_hardware_status", {})
            )
        entries = [json.loads(line) for line in self.audit.read_text().splitlines()]
        self.assertEqual(
            [entry["status"] for entry in entries],
            [
                "unconfirmed",
                "started",
                "timeout",
            ],
        )

    @unittest.skipUnless(sys.platform == "win32", "Windows integration")
    async def test_reads_hardware_through_real_worker(self):
        registry = Registry({}, self.audit)
        response = await registry.dispatch("get_hardware_status", {})
        self.assertGreater(response["result"]["memory_total_bytes"], 0)
