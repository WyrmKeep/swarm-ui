import unittest

from textkit.wrap import wrap


class Wrap(unittest.TestCase):
    def test_greedy_fill(self):
        self.assertEqual(wrap("the quick brown fox jumps", 10), ["the quick", "brown fox", "jumps"])

    def test_exact_fit_stays_on_the_line(self):
        self.assertEqual(wrap("abc def", 7), ["abc def"])
        self.assertEqual(wrap("abc def", 6), ["abc", "def"])

    def test_long_word_gets_its_own_line(self):
        self.assertEqual(wrap("a extraordinarily b", 5), ["a", "extraordinarily", "b"])

    def test_whitespace_is_normalised(self):
        self.assertEqual(wrap("  a \n\n b\t\tc  ", 10), ["a b c"])

    def test_empty_inputs(self):
        self.assertEqual(wrap("", 10), [])
        self.assertEqual(wrap("  \n ", 10), [])

    def test_width_one(self):
        self.assertEqual(wrap("a b c", 1), ["a", "b", "c"])

    def test_invalid_width(self):
        with self.assertRaises(ValueError):
            wrap("a b", 0)
        with self.assertRaises(ValueError):
            wrap("a b", -3)

    def test_no_line_exceeds_width_unless_a_single_word(self):
        lines = wrap("lorem ipsum dolor sit amet consectetur adipiscing elit sed do", 12)
        for line in lines:
            self.assertTrue(len(line) <= 12 or " " not in line)
        self.assertEqual(" ".join(lines), "lorem ipsum dolor sit amet consectetur adipiscing elit sed do")


if __name__ == "__main__":
    unittest.main()
