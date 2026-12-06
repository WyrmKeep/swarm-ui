import unittest
from datetime import date

from shopkit.dates import add_months, age_in_years


class AddMonths(unittest.TestCase):
    def test_plain(self):
        self.assertEqual(add_months(date(2024, 1, 15), 2), date(2024, 3, 15))
        self.assertEqual(add_months(date(2024, 5, 20), 0), date(2024, 5, 20))

    def test_clamps_to_the_last_day(self):
        self.assertEqual(add_months(date(2024, 1, 31), 1), date(2024, 2, 29))
        self.assertEqual(add_months(date(2023, 1, 31), 1), date(2023, 2, 28))
        self.assertEqual(add_months(date(2024, 3, 31), 1), date(2024, 4, 30))

    def test_year_rollover(self):
        self.assertEqual(add_months(date(2023, 11, 15), 2), date(2024, 1, 15))
        self.assertEqual(add_months(date(2024, 12, 31), 1), date(2025, 1, 31))
        self.assertEqual(add_months(date(2024, 10, 5), 3), date(2025, 1, 5))

    def test_december_results(self):
        self.assertEqual(add_months(date(2024, 6, 10), 6), date(2024, 12, 10))
        self.assertEqual(add_months(date(2024, 1, 10), 11), date(2024, 12, 10))

    def test_negative_months(self):
        self.assertEqual(add_months(date(2024, 3, 31), -1), date(2024, 2, 29))
        self.assertEqual(add_months(date(2024, 1, 15), -1), date(2023, 12, 15))
        self.assertEqual(add_months(date(2024, 3, 15), -15), date(2022, 12, 15))

    def test_whole_years(self):
        self.assertEqual(add_months(date(2024, 5, 20), 12), date(2025, 5, 20))
        self.assertEqual(add_months(date(2024, 2, 29), 12), date(2025, 2, 28))
        self.assertEqual(add_months(date(2024, 2, 29), 48), date(2028, 2, 29))

    def test_returns_a_date(self):
        self.assertIs(type(add_months(date(2024, 1, 1), 1)), date)


class AgeInYears(unittest.TestCase):
    def test_before_and_on_the_birthday(self):
        born = date(2000, 6, 15)
        self.assertEqual(age_in_years(born, date(2024, 6, 14)), 23)
        self.assertEqual(age_in_years(born, date(2024, 6, 15)), 24)
        self.assertEqual(age_in_years(born, date(2024, 6, 16)), 24)

    def test_earlier_month_and_later_month(self):
        born = date(2000, 6, 15)
        self.assertEqual(age_in_years(born, date(2024, 1, 31)), 23)
        self.assertEqual(age_in_years(born, date(2024, 12, 1)), 24)

    def test_same_day_is_zero(self):
        self.assertEqual(age_in_years(date(2024, 6, 15), date(2024, 6, 15)), 0)
        self.assertEqual(age_in_years(date(2024, 6, 15), date(2025, 6, 14)), 0)


if __name__ == "__main__":
    unittest.main()
