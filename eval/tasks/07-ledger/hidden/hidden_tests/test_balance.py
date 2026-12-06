import unittest

from helpers import MULTI, SAMPLE, LedgerCase

FULL = [
    " 3581.80 EUR  assets:bank",
    "   25.60 EUR  assets:cash",
    "-1580.00 EUR  equity:opening",
    "   11.90 EUR  expenses:food:coffee",
    "   42.50 EUR  expenses:food:groceries",
    "   18.20 EUR  expenses:travel",
    "-2100.00 EUR  income:salary",
    "------------",
    "           0",
]
FOOD = ["11.90 EUR  expenses:food:coffee", "42.50 EUR  expenses:food:groceries", "---------", "54.40 EUR"]


def rule(width):
    return "-" * width


def zero(width):
    return "0".rjust(width)


class Balance(LedgerCase):
    def test_the_whole_sample(self):
        self.assertOutput(self.ledger("balance", SAMPLE), FULL)

    def test_depth(self):
        self.assertOutput(
            self.ledger("balance", SAMPLE, "--depth", "1"),
            [
                " 3607.40 EUR  assets",
                "-1580.00 EUR  equity",
                "   72.60 EUR  expenses",
                "-2100.00 EUR  income",
                "------------",
                "           0",
            ],
        )
        self.assertOutput(
            self.ledger("balance", SAMPLE, "--depth", "2"),
            [
                " 3581.80 EUR  assets:bank",
                "   25.60 EUR  assets:cash",
                "-1580.00 EUR  equity:opening",
                "   54.40 EUR  expenses:food",
                "   18.20 EUR  expenses:travel",
                "-2100.00 EUR  income:salary",
                "------------",
                "           0",
            ],
        )

    def test_a_depth_larger_than_every_account_changes_nothing(self):
        self.assertOutput(self.ledger("balance", SAMPLE, "--depth", "9"), FULL)

    def test_terms(self):
        self.assertOutput(self.ledger("balance", SAMPLE, "food"), FOOD)

    def test_terms_ignore_case_and_any_term_may_match(self):
        expected = ["11.90 EUR  expenses:food:coffee", "18.20 EUR  expenses:travel", "---------", "30.10 EUR"]
        self.assertOutput(self.ledger("balance", SAMPLE, "COFFEE", "Travel"), expected)
        self.assertOutput(self.ledger("balance", SAMPLE, "travel", "nothing", "cOffee"), expected)

    def test_a_term_is_a_substring_of_the_whole_account_name(self):
        self.assertOutput(self.ledger("balance", SAMPLE, "es:fo"), FOOD)
        self.assertOutput(self.ledger("balance", SAMPLE, "coffee", "--depth", "1"), ["11.90 EUR  expenses", "---------", "11.90 EUR"])

    def test_the_first_date_is_included(self):
        self.assertOutput(
            self.ledger("balance", SAMPLE, "--from", "2024-02-01"),
            [
                " 2100.00 EUR  assets:bank",
                "  -11.90 EUR  assets:cash",
                "   11.90 EUR  expenses:food:coffee",
                "-2100.00 EUR  income:salary",
                "------------",
                "           0",
            ],
        )

    def test_the_last_date_is_included(self):
        self.assertOutput(
            self.ledger("balance", SAMPLE, "--to", "2024-01-05"),
            [
                " 1500.00 EUR  assets:bank",
                "   37.50 EUR  assets:cash",
                "-1580.00 EUR  equity:opening",
                "   42.50 EUR  expenses:food:groceries",
                "------------",
                "           0",
            ],
        )
        self.assertOutput(
            self.ledger("balance", SAMPLE, "--from", "2024-01-05", "--to", "2024-01-05"),
            ["-42.50 EUR  assets:cash", " 42.50 EUR  expenses:food:groceries", "----------", "         0"],
        )

    def test_options_combine_with_terms_and_depth(self):
        self.assertOutput(
            self.ledger("balance", SAMPLE, "cash", "--from", "2024-01-03", "--depth", "1"),
            ["-54.40 EUR  assets", "----------", "-54.40 EUR"],
        )

    def test_nothing_selected_prints_nothing(self):
        self.assertOutput(self.ledger("balance", SAMPLE, "nothing-like-this"), [])
        self.assertOutput(self.ledger("balance", SAMPLE, "--from", "2030-01-01"), [])
        self.assertOutput(self.ledger("balance", SAMPLE, "--to", "2000-01-01"), [])
        self.assertOutput(self.ledger("balance", "", "--zero"), [])
        self.assertEqual(self.ledger("balance", SAMPLE, "--to", "2000-01-01").out, "")

    def test_zero_pairs_are_hidden_unless_asked_for(self):
        text = "2024-01-01 a\n    x  5 USD\n    y  -5 USD\n\n2024-01-02 b\n    x  -5 USD\n    z  5 USD\n"
        self.assertOutput(self.ledger("balance", text), ["-5 USD  y", " 5 USD  z", rule(6), zero(6)])
        self.assertOutput(self.ledger("balance", text, "--zero"), [" 0 USD  x", "-5 USD  y", " 5 USD  z", rule(6), zero(6)])

    def test_an_account_that_sums_to_zero_only_after_shortening(self):
        text = "2024-01-01 a\n    p:q  5.00 USD\n    p:r  -5.00 USD\n"
        self.assertOutput(self.ledger("balance", text, "--depth", "1"), [])
        self.assertOutput(self.ledger("balance", text, "--depth", "1", "--zero"), ["0.00 USD  p", rule(8), zero(8)])
        self.assertOutput(self.ledger("balance", text), [" 5.00 USD  p:q", "-5.00 USD  p:r", rule(9), zero(9)])

    def test_the_totals_can_be_wider_than_every_line(self):
        text = "2024-01-01 a\n    x  600.00 USD\n    y  500.00 USD\n    z  -1100.00 USD\n"
        self.assertOutput(self.ledger("balance", text, "x", "y"), [" 600.00 USD  x", " 500.00 USD  y", rule(11), "1100.00 USD"])

    def test_a_total_that_is_not_zero_for_one_commodity_only(self):
        self.assertOutput(
            self.ledger("balance", MULTI, "food", "travel"),
            ["12.50 USD  expenses:food", " 8.00 EUR  expenses:travel", rule(9), " 8.00 EUR", "12.50 USD"],
        )

    def test_several_commodities_and_left_out_amounts(self):
        self.assertOutput(
            self.ledger("balance", MULTI),
            [
                "  87.50 USD  assets:dollar",
                " -98.00 EUR  assets:euro",
                "  90.00 EUR  equity:fx",
                "-100.00 USD  equity:fx",
                "  12.50 USD  expenses:food",
                "   8.00 EUR  expenses:travel",
                rule(11),
                zero(11),
            ],
        )

    def test_precision_comes_from_the_whole_journal(self):
        text = "2024-01-01 a\n    x  1.5 USD\n    y  -1.5 USD\n\n2024-01-02 b\n    x  2.125 USD\n    y  -2.125 USD\n\n2024-01-03 c\n    j  7 JPY\n    k  -7 JPY\n"
        self.assertOutput(
            self.ledger("balance", text),
            ["     7 JPY  j", "    -7 JPY  k", " 3.625 USD  x", "-3.625 USD  y", rule(10), zero(10)],
        )
        self.assertOutput(
            self.ledger("balance", text, "--from", "2024-01-01", "--to", "2024-01-01"),
            [" 1.500 USD  x", "-1.500 USD  y", rule(10), zero(10)],
        )

    def test_precision_counts_amounts_that_are_not_selected(self):
        text = "2024-01-01 a\n    x  1 USD\n    y  -1 USD\n\n2024-06-01 b\n    x  0.001 USD\n    y  -0.001 USD\n"
        self.assertOutput(self.ledger("balance", text, "--to", "2024-01-31", "x"), ["1.000 USD  x", rule(9), "1.000 USD"])

    def test_precision_is_kept_per_commodity(self):
        text = "2024-01-01 a\n    x  1 EUR\n    y  -1 EUR\n    p  1.25 USD\n    q  -1.25 USD\n"
        self.assertOutput(self.ledger("balance", text, "x", "p"), ["1.25 USD  p", "   1 EUR  x", rule(8), "   1 EUR", "1.25 USD"])

    def test_big_numbers_have_no_separators(self):
        text = "2024-01-01 a\n    x  1234567.89 USD\n    y  -1234567.89 USD\n"
        self.assertOutput(self.ledger("balance", text, "x"), ["1234567.89 USD  x", rule(14), "1234567.89 USD"])

    def test_a_negative_zero_is_shown_without_a_sign(self):
        text = "2024-01-01 a\n    x  -0.00 USD\n    y  5.00 USD\n    z  -5.00 USD\n"
        self.assertOutput(self.ledger("balance", text, "--zero"), [" 0.00 USD  x", " 5.00 USD  y", "-5.00 USD  z", rule(9), zero(9)])
        self.assertOutput(self.ledger("balance", text, "--zero", "x"), ["0.00 USD  x", rule(8), zero(8)])
        self.assertOutput(self.ledger("balance", text, "x"), [])

    def test_accounts_are_ordered_by_character_not_by_alphabet(self):
        text = "2024-01-01 a\n    b  1 USD\n    B  1 USD\n    a b  1 USD\n    a:b  1 USD\n    c  -4 USD\n"
        self.assertOutput(
            self.ledger("balance", text),
            [" 1 USD  B", " 1 USD  a b", " 1 USD  a:b", " 1 USD  b", "-4 USD  c", rule(6), zero(6)],
        )

    def test_a_total_that_is_not_zero(self):
        self.assertOutput(self.ledger("balance", SAMPLE, "expenses"), ["11.90 EUR  expenses:food:coffee", "42.50 EUR  expenses:food:groceries", "18.20 EUR  expenses:travel", rule(9), "72.60 EUR"])

    def test_no_line_has_trailing_spaces(self):
        for line in self.ledger("balance", SAMPLE, "--zero").lines:
            self.assertEqual(line, line.rstrip())


if __name__ == "__main__":
    unittest.main()
