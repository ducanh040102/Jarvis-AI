import sys
import tempfile
import time
import unittest
from pathlib import Path
from unittest.mock import patch


@unittest.skipUnless(sys.platform == "win32", "Windows desktop")
class DesktopTests(unittest.TestCase):
    def test_connection_key_lifecycle_and_streaming(self):
        from tkinter import Tk

        from jarvis import desktop

        directory = Path(self.enterContext(tempfile.TemporaryDirectory()))
        profile = directory / "desktop.dpapi"
        root = Tk()
        root.withdraw()
        self.addCleanup(root.destroy)

        def stream(chat, registry, messages, fallback, *, output, notify):
            output("Xin ")
            output("chào!")

        with (
            patch.object(desktop, "PROFILE", profile),
            patch.object(desktop.messagebox, "showerror", side_effect=AssertionError),
            patch.object(desktop, "chat_turn", side_effect=stream) as turn,
        ):
            app = desktop.Desktop(root)
            self.assertTrue(app.local_only.get())
            app.connection["base_url"].insert(0, "https://example.test/v1")
            app.connection["model"].insert(0, "example-model")
            app.connection["api_key"].insert(0, "example-secret")
            app.save_connection()
            self.assertFalse(app.local_only.get())
            self.assertEqual(app.connection["api_key"].get(), "")
            self.assertNotIn(b"example-secret", profile.read_bytes())
            self.assertEqual(desktop.load_profile(profile)["api_key"], "example-secret")

            app.prompt.insert(0, "Xin chào")
            app.send()
            deadline = time.monotonic() + 3
            while app.busy and time.monotonic() < deadline:
                root.update()
                time.sleep(0.01)
            self.assertFalse(app.busy)
            self.assertIn("Xin chào!", app.transcript.get("1.0", "end"))
            cloud, _, _, fallback = turn.call_args.args
            self.assertEqual(cloud.url.hostname, "example.test")
            self.assertEqual(fallback.model, "qwen3.5-4b")

            app.delete_key()
            self.assertTrue(app.local_only.get())
            self.assertEqual(desktop.load_profile(profile)["api_key"], "")
