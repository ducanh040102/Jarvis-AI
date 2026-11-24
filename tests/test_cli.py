import json
import os
import subprocess
import sys
import tempfile
import threading
import unittest
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path


@unittest.skipUnless(sys.platform == "win32", "Windows integration")
class CLITests(unittest.TestCase):
    def test_streamed_tool_call_and_hardware_result(self):
        requests = []

        class Endpoint(BaseHTTPRequestHandler):
            def do_POST(self):
                request = json.loads(
                    self.rfile.read(int(self.headers["Content-Length"]))
                )
                requests.append((self.path, request))
                if len(requests) == 1:
                    first = {
                        "index": 0,
                        "id": "call_1",
                        "function": {"name": "get_hardware_status", "arguments": "{"},
                    }
                    last = {"index": 0, "function": {"arguments": "}"}}
                    chunks = [
                        ({"tool_calls": [first]}, None),
                        ({"tool_calls": [last]}, "tool_calls"),
                    ]
                else:
                    chunks = [
                        ({"content": "Đã đọc "}, None),
                        ({"content": "CPU và RAM."}, "stop"),
                    ]
                self.send_response(200)
                self.send_header("Content-Type", "text/event-stream")
                self.end_headers()
                for delta, finish in chunks:
                    event = {"choices": [{"delta": delta, "finish_reason": finish}]}
                    self.wfile.write(f"data: {json.dumps(event)}\n\n".encode())
                self.wfile.write(b"data: [DONE]\n\n")

            def log_message(self, *args):
                pass

        root = Path(__file__).resolve().parents[1]
        with (
            HTTPServer(("127.0.0.1", 0), Endpoint) as server,
            tempfile.TemporaryDirectory() as cwd,
        ):
            thread = threading.Thread(target=server.serve_forever, daemon=True)
            thread.start()
            try:
                env = {
                    **os.environ,
                    "JARVIS_BASE_URL": f"http://127.0.0.1:{server.server_port}/v1",
                    "JARVIS_MODEL": "test-model",
                    "JARVIS_API_KEY": "",
                    "PYTHONPATH": str(root),
                }
                env.pop("JARVIS_CONFIG", None)
                result = subprocess.run(
                    [
                        sys.executable,
                        "-X",
                        "utf8",
                        "-m",
                        "jarvis",
                        "--ask",
                        "CPU và RAM ra sao?",
                    ],
                    cwd=cwd,
                    env=env,
                    capture_output=True,
                    check=False,
                    encoding="utf-8",
                    timeout=25,
                )
            finally:
                server.shutdown()
                thread.join()

        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("Đã đọc CPU và RAM.", result.stdout)
        self.assertEqual(len(requests), 2)
        path, first = requests[0]
        self.assertEqual(path, "/v1/chat/completions")
        self.assertTrue(first["stream"])
        self.assertEqual(first["messages"][-1]["content"], "CPU và RAM ra sao?")
        tool_message = requests[1][1]["messages"][-1]
        self.assertEqual(tool_message["tool_call_id"], "call_1")
        hardware = json.loads(tool_message["content"])["result"]
        self.assertGreater(hardware["memory_total_bytes"], 0)
