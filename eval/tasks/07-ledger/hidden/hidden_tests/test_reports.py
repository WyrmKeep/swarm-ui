import unittest

from helpers import MULTI, SAMPLE, LedgerCase

TAB = "\t"


def row(*fields):
    return TAB.join(fields)


SAMPLE_REGISTER = [
    row("2024-01-02", "Opening balances", "assets:bank", "1500.00 EUR", "1500.00 EUR"),
    row("2024-01-02", "Opening balances", "assets:cash", "80.00 EUR", "1580.00 EUR"),
    row("2024-01-02", "Opening balances", "equity:opening", "-1580.00 EUR", "0.00 EUR"),
    row("2024-01-05", "Groceries", "expenses:food:groceries", "42.50 EUR", "42.50 EUR"),
    row("2024-01-05", "Groceries", "assets:cash", "-42.50 EUR", "0.00 EUR"),
    row("2024-01-09", "Train ticket", "expenses:travel", "18.20 EUR", "18.20 EUR"),
    row("2024-01-09", "Train ticket", "assets:bank", "-18.20 EUR", "0.00 EUR"),
    row("2024-02-01", "Salary", "assets:bank", "2100.00 EUR", "2100.00 EUR"),
    row("2024-02-01", "Salary", "income:salary", "-2100.00 EUR", "0.00 EUR"),
    row("2024-02-03", "Coffee beans", "expenses:food:coffee", "11.90 EUR", "11.90 EUR"),
    row("2024-02-03", "Coffee beans", "assets:cash", "-11.90 EUR", "0.00 EUR"),
]


class Register(LedgerCase):
    def test_the_whole_sample(self):
        self.assertOutput(self.ledger("register", SAMPLE), SAMPLE_REGISTER)

    def test_terms_change_the_running_total(self):
        self.assertOutput(
            self.ledger("register", SAMPLE, "cash"),
            [
                row("2024-01-02", "Opening balances", "assets:cash", "80.00 EUR", "80.00 EUR"),
                row("2024-01-05", "Groceries", "assets:cash", "-42.50 EUR", "37.50 EUR"),
                row("2024-02-03", "Coffee beans", "assets:cash", "-11.90 EUR", "25.60 EUR"),
            ],
        )

    def test_dates_limit_the_postings_and_the_running_total_starts_over(self):
        self.assertOutput(
            self.ledger("register", SAMPLE, "--from", "2024-01-09", "--to", "2024-02-01", "bank"),
            [
                row("2024-01-09", "Train ticket", "assets:bank", "-18.20 EUR", "-18.20 EUR"),
                row("2024-02-01", "Salary", "assets:bank", "2100.00 EUR", "2081.80 EUR"),
            ],
        )

    def test_nothing_selected(self):
        self.assertOutput(self.ledger("register", SAMPLE, "zzz"), [])
        self.assertOutput(self.ledger("register", "", "--from", "2024-01-01"), [])

    def test_postings_follow_the_dates_not_the_file(self):
        text = (
            "2024-02-01 b\n    x  1 USD\n    y  -1 USD\n\n"
            "2024-01-01 a\n    x  2 USD\n    y  -2 USD\n\n"
            "2024-02-01 c\n    x  3 USD\n    y  -3 USD\n"
        )
        self.assertOutput(
            self.ledger("register", text, "x"),
            [
                row("2024-01-01", "a", "x", "2 USD", "2 USD"),
                row("2024-02-01", "b", "x", "1 USD", "3 USD"),
                row("2024-02-01", "c", "x", "3 USD", "6 USD"),
            ],
        )

    def test_the_postings_of_a_transaction_stay_in_order(self):
        text = "2024-01-01 t\n    z  1 USD\n    a  1 USD\n    m  -2 USD\n"
        self.assertOutput(
            self.ledger("register", text),
            [row("2024-01-01", "t", "z", "1 USD", "1 USD"), row("2024-01-01", "t", "a", "1 USD", "2 USD"), row("2024-01-01", "t", "m", "-2 USD", "0 USD")],
        )

    def test_descriptions(self):
        text = (
            "2024-01-01 *   Big   shop  \n    a  1 USD\n    b\n\n"
            "2024-01-02 !\n    a  1 USD\n    b\n\n"
            "2024-01-03\n    a  1 USD\n    b\n\n"
            "2024-01-04 *Star\n    a  1 USD\n    b\n\n"
            "2024-01-05\t!\tTabbed ! note\n    a  1 USD\n    b\n"
        )
        result = self.ledger("register", text, "a")
        self.assertEqual([line.split(TAB)[1] for line in result.lines], ["Big   shop", "", "", "*Star", "Tabbed ! note"])

    def test_several_commodities_and_left_out_amounts(self):
        self.assertOutput(
            self.ledger("register", MULTI),
            [
                row("2024-03-01", "Exchange", "assets:euro", "-90.00 EUR", "-90.00 EUR"),
                row("2024-03-01", "Exchange", "assets:dollar", "100.00 USD", "100.00 USD"),
                row("2024-03-01", "Exchange", "equity:fx", "90.00 EUR", "0.00 EUR"),
                row("2024-03-01", "Exchange", "equity:fx", "-100.00 USD", "0.00 USD"),
                row("2024-03-02", "Lunch", "expenses:food", "12.50 USD", "12.50 USD"),
                row("2024-03-02", "Lunch", "assets:dollar", "-12.50 USD", "0.00 USD"),
                row("2024-03-03", "Taxi", "expenses:travel", "8.00 EUR", "8.00 EUR"),
                row("2024-03-03", "Taxi", "assets:euro", "-8.00 EUR", "0.00 EUR"),
            ],
        )

    def test_a_posting_with_no_amount_is_not_shown(self):
        text = "2024-01-01 t\n    a  1 USD\n    b  -1 USD\n    c\n"
        self.assertOutput(self.ledger("register", text), [row("2024-01-01", "t", "a", "1 USD", "1 USD"), row("2024-01-01", "t", "b", "-1 USD", "0 USD")])
        self.assertOutput(self.ledger("register", text, "c"), [])

    def test_the_running_total_of_one_commodity_ignores_the_others(self):
        text = "2024-01-01 t\n    a  1 USD\n    a  5 EUR\n    a  2 USD\n    b  -3 USD\n    b  -5 EUR\n"
        self.assertOutput(
            self.ledger("register", text, "a"),
            [
                row("2024-01-01", "t", "a", "1 USD", "1 USD"),
                row("2024-01-01", "t", "a", "5 EUR", "5 EUR"),
                row("2024-01-01", "t", "a", "2 USD", "3 USD"),
            ],
        )

    def test_precision_and_signs(self):
        text = "2024-01-01 t\n    a  -0.00 USD\n    b  5.00 USD\n    c  -5.0 USD\n    d  0.125 USD\n    e  -0.125 USD\n"
        self.assertOutput(
            self.ledger("register", text),
            [
                row("2024-01-01", "t", "a", "0.000 USD", "0.000 USD"),
                row("2024-01-01", "t", "b", "5.000 USD", "5.000 USD"),
                row("2024-01-01", "t", "c", "-5.000 USD", "0.000 USD"),
                row("2024-01-01", "t", "d", "0.125 USD", "0.125 USD"),
                row("2024-01-01", "t", "e", "-0.125 USD", "0.000 USD"),
            ],
        )


class Monthly(LedgerCase):
    def test_a_term(self):
        self.assertOutput(self.ledger("monthly", SAMPLE, "cash"), [row("2024-01", "37.50 EUR"), row("2024-02", "-11.90 EUR")])

    def test_zero_sums_are_printed(self):
        self.assertOutput(self.ledger("monthly", SAMPLE), [row("2024-01", "0.00 EUR"), row("2024-02", "0.00 EUR")])

    def test_dates(self):
        self.assertOutput(self.ledger("monthly", SAMPLE, "bank", "--from", "2024-01-06"), [row("2024-01", "-18.20 EUR"), row("2024-02", "2100.00 EUR")])
        self.assertOutput(self.ledger("monthly", SAMPLE, "bank", "--to", "2024-01-31"), [row("2024-01", "1481.80 EUR")])

    def test_several_commodities(self):
        self.assertOutput(self.ledger("monthly", MULTI), [row("2024-03", "0.00 EUR"), row("2024-03", "0.00 USD")])
        self.assertOutput(self.ledger("monthly", MULTI, "expenses"), [row("2024-03", "8.00 EUR"), row("2024-03", "12.50 USD")])

    def test_months_are_ordered_across_years_and_empty_months_are_left_out(self):
        text = (
            "2024-01-31 c\n    x  1 USD\n    y  -1 USD\n\n"
            "2023-12-01 a\n    x  2 USD\n    y  -2 USD\n\n"
            "2023-03-15 b\n    x  4 USD\n    y  -4 USD\n\n"
            "2024-01-01 d\n    x  8 USD\n    y  -8 USD\n"
        )
        self.assertOutput(self.ledger("monthly", text, "x"), [row("2023-03", "4 USD"), row("2023-12", "2 USD"), row("2024-01", "9 USD")])

    def test_nothing_selected(self):
        self.assertOutput(self.ledger("monthly", SAMPLE, "zzz"), [])


class Accounts(LedgerCase):
    def test_every_account_once(self):
        self.assertOutput(
            self.ledger("accounts", SAMPLE),
            ["assets:bank", "assets:cash", "equity:opening", "expenses:food:coffee", "expenses:food:groceries", "expenses:travel", "income:salary"],
        )

    def test_depth(self):
        self.assertOutput(self.ledger("accounts", SAMPLE, "--depth", "1"), ["assets", "equity", "expenses", "income"])
        self.assertOutput(
            self.ledger("accounts", SAMPLE, "--depth", "2"),
            ["assets:bank", "assets:cash", "equity:opening", "expenses:food", "expenses:travel", "income:salary"],
        )

    def test_accounts_without_an_amount_and_with_a_zero_sum(self):
        text = "2024-01-01 a\n    z  1 USD\n    y  -1 USD\n    w\n\n2024-01-02 b\n    z  -1 USD\n    y  1 USD\n"
        self.assertOutput(self.ledger("accounts", text), ["y", "z"])

    def test_an_empty_journal(self):
        self.assertOutput(self.ledger("accounts", ""), [])


if __name__ == "__main__":
    unittest.main()
