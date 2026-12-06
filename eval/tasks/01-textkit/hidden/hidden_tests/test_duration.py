import unittest

from textkit.duration import format_duration, parse_duration


class ParseDuration(unittest.TestCase):
    def test_single_units(self):
        self.assertEqual(parse_duration("45s"), 45)
        self.assertEqual(parse_duration("2m"), 120)
        self.assertEqual(parse_duration("3h"), 10800)
        self.assertEqual(parse_duration("2d"), 172800)
        self.assertEqual(parse_duration("1w"), 604800)

    def test_combined(self):
        self.assertEqual(parse_duration("1h30m"), 5400)
        self.assertEqual(parse_duration("1w2d3h4m5s"), 604800 + 2 * 86400 + 3 * 3600 + 4 * 60 + 5)
        self.assertEqual(parse_duration("1d12h"), 129600)

    def test_surrounding_whitespace_is_ignored(self):
        self.assertEqual(parse_duration("  10s \n"), 10)

    def test_large_and_zero_values(self):
        self.assertEqual(parse_duration("90m"), 5400)
        self.assertEqual(parse_duration("0s"), 0)

    def test_invalid(self):
        for bad in ("", "   ", "30m1h", "1h1h", "1.5h", "-5s", "90", "h", "1h 30m", "1x", "s30", "1h30"):
            with self.assertRaises(ValueError, msg=repr(bad)):
                parse_duration(bad)


class FormatDuration(unittest.TestCase):
    def test_examples(self):
        self.assertEqual(format_duration(5400), "1h30m")
        self.assertEqual(format_duration(90061), "1d1h1m1s")
        self.assertEqual(format_duration(0), "0s")
        self.assertEqual(format_duration(59), "59s")
        self.assertEqual(format_duration(3600), "1h")

    def test_weeks(self):
        self.assertEqual(format_duration(604800), "1w")
        self.assertEqual(format_duration(604800 * 3 + 86400 * 2 + 5), "3w2d5s")

    def test_negative(self):
        with self.assertRaises(ValueError):
            format_duration(-1)

    def test_round_trip(self):
        for seconds in (0, 1, 59, 60, 61, 3599, 3600, 86399, 86400, 604799, 604800, 1234567):
            self.assertEqual(parse_duration(format_duration(seconds)), seconds)


if __name__ == "__main__":
    unittest.main()
