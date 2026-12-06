import unittest

from helpers import ShippingCase, total_and_skipped


def line(order="A1", placed="2024-03-01", customer="c", sku="s", qty="1", unit="100"):
    return ",".join([order, placed, customer, sku, qty, unit])


class Dates(ShippingCase):
    def accepted(self, placed):
        lines = self.report([line(placed=placed)])
        return lines[-1] == "skipped\t0"

    def test_valid_dates_and_times(self):
        for placed in ("2024-03-01", "2024-02-29", "2023-12-31", "2024-03-01T00:00:00", "2024-03-01T23:59:59", "2024-03-01T12:30:45", "  2024-03-01  ", " 2024-03-01T01:02:03 "):
            with self.subTest(placed=placed):
                self.assertTrue(self.accepted(placed))

    def test_invalid_dates_and_times(self):
        cases = [
            "2024-02-30",
            "2023-02-29",
            "2024-13-01",
            "2024-00-10",
            "2024-04-31",
            "2024-01-00",
            "",
            "2024-3-1",
            "24-03-01",
            "2024/03/01",
            "01-03-2024",
            "2024-03-01 10:00:00",
            "2024-03-01T10:00",
            "2024-03-01T24:00:00",
            "2024-03-01T12:60:00",
            "2024-03-01T12:00:60",
            "2024-03-01T10:00:00Z",
            "2024-03-01T10:00:00.5",
            "2024-03-01T",
            "2024-03-01t10:00:00",
            "2024-03-01X",
        ]
        for placed in cases:
            with self.subTest(placed=placed):
                self.assertFalse(self.accepted(placed))

    def test_the_time_does_not_move_a_line_to_another_month(self):
        lines = [line(placed="2023-12-31T23:59:59"), line(order="A2", placed="2024-01-01T00:00:00")]
        self.assertEqual(self.report(lines), ["month\torders\tunits\trevenue", "2023-12\t1\t1\t1.00", "2024-01\t1\t1\t1.00", *total_and_skipped(2, 2, "2.00", 0)])


class Numbers(ShippingCase):
    def skipped(self, **fields):
        return self.report([line(**fields)])[-1] == "skipped\t1"

    def test_quantities_that_are_not_valid(self):
        for qty in ("0", "00", "-1", "1.5", "+3", "", "x", "1e2", "1 0", "0x10", "x1"):
            with self.subTest(qty=qty):
                self.assertTrue(self.skipped(qty=qty))

    def test_quantities_that_are_valid(self):
        for qty in ("1", " 7 ", "007", "\t3\t", "100000"):
            with self.subTest(qty=qty):
                self.assertFalse(self.skipped(qty=qty))

    def test_unit_prices_that_are_not_valid(self):
        for unit in ("", "-5", "1.50", "+5", "abc", "5 0"):
            with self.subTest(unit=unit):
                self.assertTrue(self.skipped(unit=unit))

    def test_a_unit_price_of_zero_is_valid(self):
        self.assertEqual(self.report([line(unit="0", qty="5")]), ["month\torders\tunits\trevenue", "2024-03\t1\t5\t0.00", *total_and_skipped(1, 5, "0.00", 0)])

    def test_text_fields_may_not_be_empty(self):
        for fields in ({"order": ""}, {"order": "  "}, {"customer": ""}, {"sku": " "}):
            with self.subTest(fields=fields):
                self.assertTrue(self.skipped(**fields))

    def test_fields_are_trimmed(self):
        lines = [line(order=" A1 ", customer=" c ", sku=" s ", qty=" 2 ", unit=" 100 "), line(order="A1\t")]
        self.assertEqual(self.report(lines), ["month\torders\tunits\trevenue", "2024-03\t1\t3\t3.00", *total_and_skipped(1, 3, "3.00", 0)])

    def test_order_ids_are_case_sensitive(self):
        lines = [line(order="a1"), line(order="A1")]
        self.assertEqual(self.report(lines)[1], "2024-03\t2\t2\t2.00")


class Revenue(ShippingCase):
    def revenue(self, qty, unit):
        lines = self.report([line(qty=str(qty), unit=str(unit))])
        return lines[-2].split("\t")[3]

    def test_the_tier_boundaries(self):
        self.assertEqual(self.revenue(1, 1000), "10.00")
        self.assertEqual(self.revenue(9, 1000), "90.00")
        self.assertEqual(self.revenue(10, 1000), "90.00")
        self.assertEqual(self.revenue(11, 1000), "99.00")
        self.assertEqual(self.revenue(49, 1000), "441.00")
        self.assertEqual(self.revenue(50, 1000), "400.00")
        self.assertEqual(self.revenue(51, 1000), "408.00")
        self.assertEqual(self.revenue(500, 100), "400.00")

    def test_halves_round_up(self):
        self.assertEqual(self.revenue(11, 15), "1.48")
        self.assertEqual(self.revenue(13, 5), "0.58")
        self.assertEqual(self.revenue(11, 895), "88.60")
        self.assertEqual(self.revenue(11, 5), "0.49")
        self.assertEqual(self.revenue(15, 3), "0.40")
        self.assertEqual(self.revenue(10, 1), "0.09")

    def test_rounding_is_applied_to_each_line_before_summing(self):
        lines = [line(order="A1", qty="11", unit="15"), line(order="A2", qty="13", unit="5"), line(order="A3", qty="11", unit="895")]
        self.assertEqual(self.report(lines)[-2], "total\t3\t35\t" + self.format_cents(148 + 58 + 8860))

    def format_cents(self, cents):
        return f"{cents // 100}.{cents % 100:02d}"

    def test_no_rounding_for_discounts_on_the_other_tier(self):
        self.assertEqual(self.revenue(50, 7), "2.80")
        self.assertEqual(self.revenue(60, 33), "15.84")
        self.assertEqual(self.revenue(70, 1), "0.56")
        self.assertEqual(self.revenue(55, 3), "1.32")

    def test_money_is_exact_for_any_size(self):
        unit = 123456789012345678
        gross = 10 * unit
        expected = gross - (gross * 10 + 50) // 100
        self.assertEqual(self.revenue(10, unit), self.format_cents(expected))
        unit = 99999999999999999
        self.assertEqual(self.revenue(1, unit), self.format_cents(unit))
        self.assertEqual(self.revenue(3, 333333333333333333), self.format_cents(999999999999999999))


class Money(ShippingCase):
    def test_cents_have_two_digits(self):
        for cents, text in ((0, "0.00"), (1, "0.01"), (5, "0.05"), (9, "0.09"), (10, "0.10"), (99, "0.99"), (100, "1.00"), (101, "1.01"), (1005, "10.05"), (1050, "10.50"), (123456, "1234.56"), (100000000, "1000000.00")):
            with self.subTest(cents=cents):
                lines = self.report([line(qty="1", unit=str(cents))])
                self.assertEqual(lines[1], f"2024-03\t1\t1\t{text}")
                self.assertEqual(lines[2], f"total\t1\t1\t{text}")


class Grouping(ShippingCase):
    def test_orders_are_counted_once_per_month_and_once_in_total(self):
        lines = [
            line(order="A1", placed="2024-01-31", qty="1", unit="100"),
            line(order="A1", placed="2024-02-01", qty="2", unit="100"),
            line(order="A1", placed="2024-02-02", qty="3", unit="100"),
            line(order="A2", placed="2024-02-02", qty="1", unit="50"),
        ]
        self.assertEqual(
            self.report(lines),
            ["month\torders\tunits\trevenue", "2024-01\t1\t1\t1.00", "2024-02\t2\t6\t5.50", *total_and_skipped(2, 7, "6.50", 0)],
        )

    def test_duplicate_lines_both_count(self):
        lines = [line(order="A1"), line(order="A1")]
        self.assertEqual(self.report(lines)[1], "2024-03\t1\t2\t2.00")

    def test_months_are_in_calendar_order_and_empty_months_are_left_out(self):
        placed = ["2024-10-05", "2024-09-30", "2023-12-31", "2024-01-01", "2024-02-29", "2024-11-11", "2024-12-01", "2023-01-15"]
        lines = [line(order=f"O{index}", placed=date, qty="1", unit="100") for index, date in enumerate(placed)]
        months = [row.split("\t")[0] for row in self.report(lines)[1:-2]]
        self.assertEqual(months, ["2023-01", "2023-12", "2024-01", "2024-02", "2024-09", "2024-10", "2024-11", "2024-12"])

    def test_a_year_is_not_merged_with_the_next(self):
        lines = [line(order="A1", placed="2023-05-01"), line(order="A2", placed="2024-05-01")]
        self.assertEqual(self.report(lines)[1:3], ["2023-05\t1\t1\t1.00", "2024-05\t1\t1\t1.00"])

    def test_skipped_rows_are_not_counted_anywhere_else(self):
        lines = [line(order="A1"), line(order="A2", qty="0"), line(order="A3", placed="2024-02-30"), line(order="A4", unit="x")]
        self.assertEqual(self.report(lines), ["month\torders\tunits\trevenue", "2024-03\t1\t1\t1.00", *total_and_skipped(1, 1, "1.00", 3)])

    def test_a_large_file(self):
        lines = [line(order=f"O{index % 500}", placed=f"2024-{index % 12 + 1:02d}-15", qty=str(index % 60 + 1), unit=str(index % 97 + 1)) for index in range(5000)]
        result = self.report(lines)
        self.assertEqual(len(result), 1 + 12 + 2)
        self.assertEqual(result[-1], "skipped\t0")


if __name__ == "__main__":
    unittest.main()
