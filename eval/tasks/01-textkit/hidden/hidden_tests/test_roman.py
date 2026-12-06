import unittest

from textkit.roman import from_roman, to_roman


class ToRoman(unittest.TestCase):
    def test_known_values(self):
        known = {1: "I", 4: "IV", 9: "IX", 14: "XIV", 40: "XL", 90: "XC", 400: "CD", 1994: "MCMXCIV", 2024: "MMXXIV", 3999: "MMMCMXCIX"}
        for number, numeral in known.items():
            self.assertEqual(to_roman(number), numeral)

    def test_out_of_range(self):
        for bad in (0, -1, 4000):
            with self.assertRaises(ValueError):
                to_roman(bad)

    def test_not_an_integer(self):
        for bad in (1.5, "12", None):
            with self.assertRaises(ValueError):
                to_roman(bad)


class FromRoman(unittest.TestCase):
    def test_known_values(self):
        self.assertEqual(from_roman("MCMXCIV"), 1994)
        self.assertEqual(from_roman("XLII"), 42)
        self.assertEqual(from_roman("MMMCMXCIX"), 3999)

    def test_round_trip_for_every_number(self):
        for number in range(1, 4000):
            self.assertEqual(from_roman(to_roman(number)), number)

    def test_non_canonical_forms_are_rejected(self):
        for bad in ("IIII", "VX", "IC", "IIX", "XM", "VV", "LC", "MMMM", "IVI"):
            with self.assertRaises(ValueError, msg=bad):
                from_roman(bad)

    def test_empty_and_lower_case_and_junk(self):
        for bad in ("", "mmxxiv", "Mm", "ABC", "X I"):
            with self.assertRaises(ValueError, msg=bad):
                from_roman(bad)


if __name__ == "__main__":
    unittest.main()
