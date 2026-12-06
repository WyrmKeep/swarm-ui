import unittest

from shopkit.money import format_price, split_evenly


class FormatPrice(unittest.TestCase):
    def test_examples(self):
        self.assertEqual(format_price(1999), "$19.99")
        self.assertEqual(format_price(5), "$0.05")
        self.assertEqual(format_price(0), "$0.00")
        self.assertEqual(format_price(100), "$1.00")

    def test_thousands_separators(self):
        self.assertEqual(format_price(123456789), "$1,234,567.89")
        self.assertEqual(format_price(100000), "$1,000.00")
        self.assertEqual(format_price(99999), "$999.99")

    def test_negative_prices(self):
        self.assertEqual(format_price(-5), "-$0.05")
        self.assertEqual(format_price(-123456), "-$1,234.56")

    def test_exact_for_huge_values(self):
        self.assertEqual(format_price(9007199254740993), "$90,071,992,547,409.93")
        self.assertEqual(format_price(10**20 + 7), "$1,000,000,000,000,000,000.07")


class SplitEvenly(unittest.TestCase):
    def test_remainder_goes_to_the_first_parts(self):
        self.assertEqual(split_evenly(100, 3), [34, 33, 33])
        self.assertEqual(split_evenly(101, 3), [34, 34, 33])
        self.assertEqual(split_evenly(10, 4), [3, 3, 2, 2])

    def test_even_split(self):
        self.assertEqual(split_evenly(90, 3), [30, 30, 30])
        self.assertEqual(split_evenly(7, 1), [7])

    def test_more_parts_than_cents(self):
        self.assertEqual(split_evenly(2, 5), [1, 1, 0, 0, 0])
        self.assertEqual(split_evenly(0, 3), [0, 0, 0])

    def test_negative_amounts(self):
        self.assertEqual(split_evenly(-100, 3), [-34, -33, -33])
        self.assertEqual(sum(split_evenly(-7, 4)), -7)

    def test_the_parts_always_add_up(self):
        for cents in (0, 1, 99, 100, 12345, -12345):
            for parts in (1, 2, 3, 7, 10):
                self.assertEqual(sum(split_evenly(cents, parts)), cents)
                self.assertEqual(len(split_evenly(cents, parts)), parts)

    def test_parts_below_one_is_an_error(self):
        with self.assertRaises(ValueError):
            split_evenly(100, 0)
        with self.assertRaises(ValueError):
            split_evenly(100, -1)


if __name__ == "__main__":
    unittest.main()
