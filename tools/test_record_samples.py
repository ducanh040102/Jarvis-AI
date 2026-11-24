import array
import unittest

from record_samples import has_signal, preview_audio


class SignalTests(unittest.TestCase):
    def test_silence_and_single_click_are_rejected(self):
        rate = 48_000
        self.assertFalse(has_signal(rate, bytes(rate * 2)))
        click = array.array("h", [9_000] + [0] * (rate - 1))
        self.assertFalse(has_signal(rate, click.tobytes()))
        signal = array.array("h", [500, -500] * (rate // 2))
        self.assertTrue(has_signal(rate, signal.tobytes()))

    def test_preview_boost_is_bounded(self):
        self.assertEqual(preview_audio(bytes(4)), bytes(4))
        low = array.array("h", [-100, 100]).tobytes()
        self.assertEqual(list(array.array("h", preview_audio(low))), [-800, 800])
        near_limit = array.array("h", [-10_000, 10_000]).tobytes()
        self.assertEqual(list(array.array("h", preview_audio(near_limit))), [-16_384, 16_384])
