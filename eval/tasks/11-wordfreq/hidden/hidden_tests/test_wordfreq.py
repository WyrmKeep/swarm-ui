import unittest

from wordfreq import histogram, top_words


class TopWords(unittest.TestCase):
    def test_counts_and_orders_by_count_then_word(self):
        text = "the cat and the dog and the bird"
        self.assertEqual(top_words(text, 3), [("the", 3), ("and", 2), ("bird", 1)])

    def test_case_is_folded(self):
        self.assertEqual(top_words("Apple apple APPLE pear", 2), [("apple", 3), ("pear", 1)])

    def test_punctuation_separates_words(self):
        self.assertEqual(top_words("end. end, end! (start)", 2), [("end", 3), ("start", 1)])

    def test_apostrophes_stay_inside_words(self):
        self.assertEqual(top_words("don't Don't stop", 2), [("don't", 2), ("stop", 1)])

    def test_apostrophe_only_runs_are_not_words(self):
        self.assertEqual(top_words("' '' a", 5), [("a", 1)])

    def test_digits_are_word_characters(self):
        self.assertEqual(top_words("b2 b2 a1", 2), [("b2", 2), ("a1", 1)])

    def test_ties_break_alphabetically(self):
        self.assertEqual(top_words("pear apple fig", 3), [("apple", 1), ("fig", 1), ("pear", 1)])

    def test_n_limits_and_clamps(self):
        self.assertEqual(top_words("a b c", 0), [])
        self.assertEqual(top_words("a b c", -2), [])
        self.assertEqual(len(top_words("a b c", 10)), 3)

    def test_empty_text(self):
        self.assertEqual(top_words("", 3), [])

    def test_non_ascii_letters_separate_words(self):
        self.assertEqual(top_words("caf\u00e9 cafe", 3), [("caf", 1), ("cafe", 1)])


class Histogram(unittest.TestCase):
    def test_example_from_the_task(self):
        self.assertEqual(histogram([("the", 4), ("a", 1)], 8), "the ######## 4\na   ## 1")

    def test_bar_is_never_empty(self):
        self.assertEqual(histogram([("big", 100), ("tiny", 1)], 10), "big  ########## 100\ntiny # 1")

    def test_floor_division(self):
        self.assertEqual(histogram([("x", 3), ("y", 2)], 5), "x ##### 3\ny ### 2")

    def test_empty(self):
        self.assertEqual(histogram([], 10), "")

    def test_no_trailing_newline(self):
        self.assertFalse(histogram([("a", 1)], 3).endswith("\n"))

    def test_pipeline(self):
        pairs = top_words("a a a b b c", 3)
        self.assertEqual(histogram(pairs, 6), "a ###### 3\nb #### 2\nc ## 1")


if __name__ == "__main__":
    unittest.main()
