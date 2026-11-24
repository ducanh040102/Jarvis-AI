import unittest

from benchmark_stt import word_errors, words


class WordErrorTests(unittest.TestCase):
    def test_vietnamese_case_and_unicode_normalization(self):
        self.assertEqual(words("ĐA\u0323̆T âm-lượng 30%!"), words("Đặt âm lượng 30"))
        self.assertNotEqual(words("máy"), words("mây"))

    def test_all_edit_types_and_empty_hypothesis(self):
        self.assertEqual(word_errors(words("a b c d e"), words("a x c e f")), 3)
        self.assertEqual(word_errors(words("mở loa"), []), 2)


if __name__ == "__main__":
    unittest.main()
