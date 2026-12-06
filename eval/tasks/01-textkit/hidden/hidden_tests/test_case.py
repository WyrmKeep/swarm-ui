import unittest

from textkit.case import title_case


class TitleCase(unittest.TestCase):
    def test_small_words_stay_lower_in_the_middle(self):
        self.assertEqual(title_case("the lord of the rings"), "The Lord of the Rings")
        self.assertEqual(title_case("a tale of two cities"), "A Tale of Two Cities")

    def test_small_words_are_capitalised_at_the_edges(self):
        self.assertEqual(title_case("what to do in"), "What to Do In")
        self.assertEqual(title_case("of mice and men"), "Of Mice and Men")

    def test_acronyms_are_kept(self):
        self.assertEqual(title_case("state-of-the-art tools for NASA"), "State-Of-The-Art Tools for NASA")
        self.assertEqual(title_case("the U.S. and the USSR"), "The U.S. and the USSR")

    def test_the_rest_is_lowered(self):
        self.assertEqual(title_case("hELLO wORLD"), "Hello World")
        self.assertEqual(title_case("McDonald farm"), "Mcdonald Farm")

    def test_hyphenated_words_capitalise_every_part(self):
        self.assertEqual(title_case("well-known and up-to-date"), "Well-Known and Up-To-Date")

    def test_runs_of_spaces_are_kept(self):
        self.assertEqual(title_case("a  big   day"), "A  Big   Day")
        self.assertEqual(title_case("  leading and trailing  "), "  Leading and Trailing  ")

    def test_single_letters_and_digits(self):
        self.assertEqual(title_case("plan b for 2024"), "Plan B for 2024")
        self.assertEqual(title_case("I"), "I")
        self.assertEqual(title_case("a"), "A")

    def test_empty(self):
        self.assertEqual(title_case(""), "")
        self.assertEqual(title_case("   "), "   ")

    def test_all_small_words(self):
        self.assertEqual(title_case("in the of"), "In the Of")

    def test_one_word(self):
        self.assertEqual(title_case("the"), "The")


if __name__ == "__main__":
    unittest.main()
