import unittest

from textkit.slug import slugify


class Slugify(unittest.TestCase):
    def test_basic(self):
        self.assertEqual(slugify("Hello, World!"), "hello-world")

    def test_accents_are_removed(self):
        self.assertEqual(slugify("Hello, W\u00f6rld!"), "hello-world")
        self.assertEqual(slugify("  Cr\u00e8me   Br\u00fbl\u00e9e  "), "creme-brulee")

    def test_non_decomposable_characters_are_dropped(self):
        self.assertEqual(slugify("Stra\u00dfe"), "strae")
        self.assertEqual(slugify("\u4f60\u597d"), "")

    def test_digits_and_runs_of_separators(self):
        self.assertEqual(slugify("a___b---c   d 42"), "a-b-c-d-42")

    def test_edges_are_stripped(self):
        self.assertEqual(slugify("--hello--"), "hello")
        self.assertEqual(slugify("!!!"), "")
        self.assertEqual(slugify(""), "")

    def test_compatibility_forms(self):
        self.assertEqual(slugify("\ufb01nal \u2460"), "final-1")

    def test_max_length_not_needed(self):
        self.assertEqual(slugify("one two", 50), "one-two")
        self.assertEqual(slugify("one two", 7), "one-two")

    def test_max_length_cuts_at_word_boundary(self):
        self.assertEqual(slugify("one two three", 9), "one-two")
        self.assertEqual(slugify("one two three", 11), "one-two")
        self.assertEqual(slugify("one two three", 12), "one-two")

    def test_max_length_keeps_whole_words_when_the_cut_is_clean(self):
        self.assertEqual(slugify("one two three", 7), "one-two")
        self.assertEqual(slugify("one two three", 3), "one")

    def test_max_length_hard_cuts_a_single_long_word(self):
        self.assertEqual(slugify("one two three", 2), "on")
        self.assertEqual(slugify("extraordinary", 5), "extra")

    def test_max_length_strips_trailing_separator(self):
        self.assertEqual(slugify("ab cd ef", 6), "ab-cd")


if __name__ == "__main__":
    unittest.main()
