import unittest

from helpers import MULTI, SAMPLE, LedgerCase


class Valid(LedgerCase):
    def test_sample(self):
        self.assertOutput(self.ledger("check", SAMPLE), ["ok: 5 transactions, 11 postings"])

    def test_empty_and_comment_only_files(self):
        self.assertOutput(self.ledger("check", ""), ["ok: 0 transactions, 0 postings"])
        self.assertOutput(self.ledger("check", "; nothing\n\n   \n\t\n; more\n"), ["ok: 0 transactions, 0 postings"])

    def test_one_transaction(self):
        self.assertOutput(self.ledger("check", "2024-01-01 x\n  a  1 USD\n  b\n"), ["ok: 1 transactions, 2 postings"])

    def test_the_file_name_in_the_output_is_as_given(self):
        name = self.write("2024-01-01 x\n  a  1 USD\n  b  1 USD\n", "dir.journal")
        result = self.run_ledger("check", name)
        self.assertEqual(result.lines, ["dir.journal:1: transaction does not balance: 2 USD"])

    def test_crlf_line_endings(self):
        text = "2024-01-01 x\r\n  a  1 USD\r\n  b\r\n\r\n2024-01-02 y\r\n  a  2 USD\r\n  b\r\n"
        self.assertOutput(self.ledger("check", text), ["ok: 2 transactions, 4 postings"])

    def test_no_final_newline_and_extra_blank_lines(self):
        self.assertOutput(self.ledger("check", "\n\n2024-01-01 x\n  a  1 USD\n  b"), ["ok: 1 transactions, 2 postings"])
        self.assertOutput(self.ledger("check", "2024-01-01 x\n  a  1 USD\n  b\n\n\n\n2024-01-02 y\n  a  1 USD\n  b\n\n\n"), ["ok: 2 transactions, 4 postings"])

    def test_comments_do_not_end_a_transaction(self):
        text = "2024-01-01 x\n; between\n  a  1 USD\n    ; indented comment\n  b\n"
        self.assertOutput(self.ledger("check", text), ["ok: 1 transactions, 2 postings"])

    def test_a_header_needs_no_description(self):
        self.assertOutput(self.ledger("check", "2024-01-01\n  a  1 USD\n  b\n"), ["ok: 1 transactions, 2 postings"])
        self.assertOutput(self.ledger("check", "2024-01-01 *\n  a  1 USD\n  b\n"), ["ok: 1 transactions, 2 postings"])

    def test_leap_day(self):
        self.assertOutput(self.ledger("check", "2024-02-29 x\n  a  1 USD\n  b\n"), ["ok: 1 transactions, 2 postings"])

    def test_amount_forms(self):
        text = "2024-01-01 x\n  a  -3 EUR\n  b  3.250 EUR\n  c  -0.25 EUR\n"
        self.assertOutput(self.ledger("check", text), ["ok: 1 transactions, 3 postings"])
        text = "2024-01-01 x\n  a  1 u\n  b  -1 u\n"
        self.assertOutput(self.ledger("check", text), ["ok: 1 transactions, 2 postings"])
        text = "2024-01-01 x\n  a  1 ABCDEFGH\n  b  -1 ABCDEFGH\n"
        self.assertOutput(self.ledger("check", text), ["ok: 1 transactions, 2 postings"])

    def test_decimal_sums_are_exact(self):
        text = "2024-01-01 x\n  a  0.1 USD\n  b  0.2 USD\n  c  -0.3 USD\n"
        self.assertOutput(self.ledger("check", text), ["ok: 1 transactions, 3 postings"])
        text = "2024-01-01 x\n  a  0.1 USD\n  b  0.2 USD\n  c  -0.30000000000000001 USD\n"
        result = self.ledger("check", text)
        self.assertEqual(result.lines, ["f.journal:1: transaction does not balance: -0.00000000000000001 USD"])

    def test_separators(self):
        text = "2024-01-01\tx\n\ta\t1 USD\n\tb\t\t-1 USD\n"
        self.assertOutput(self.ledger("check", text), ["ok: 1 transactions, 2 postings"])
        text = "2024-01-01 x\n  a      1 USD   \n  b  -1 USD\t\n"
        self.assertOutput(self.ledger("check", text), ["ok: 1 transactions, 2 postings"])

    def test_account_names_may_hold_single_spaces(self):
        text = "2024-01-01 x\n  assets:savings account  5 USD\n  income:big prize\n"
        self.assertOutput(self.ledger("check", text), ["ok: 1 transactions, 2 postings"])
        text = "2024-01-01 x\n  assets:cash 5 USD\n  b  5 USD\n"
        self.assertOutput(self.ledger("check", text), ["ok: 1 transactions, 2 postings"])

    def test_a_posting_with_nothing_to_balance_counts(self):
        text = "2024-01-01 x\n  a  1 USD\n  b  -1 USD\n  c\n"
        self.assertOutput(self.ledger("check", text), ["ok: 1 transactions, 3 postings"])

    def test_several_commodities_with_a_left_out_amount(self):
        self.assertOutput(self.ledger("check", MULTI), ["ok: 3 transactions, 7 postings"])


class Errors(LedgerCase):
    def check(self, text):
        result = self.ledger("check", text)
        self.assertEqual(result.code, 1, result.err)
        self.assertEqual(result.err, "")
        return result.lines

    def test_unrecognised_lines(self):
        self.assertEqual(self.check("hello\n"), ["f.journal:1: unrecognised line"])
        self.assertEqual(self.check("2024-01-01x y\n"), ["f.journal:1: unrecognised line"])
        self.assertEqual(self.check("2024-1-1 y\n"), ["f.journal:1: unrecognised line"])
        self.assertEqual(self.check("24-01-01 y\n"), ["f.journal:1: unrecognised line"])
        self.assertEqual(self.check("2024-01-01 *x\n  a  1 USD\n  b\n2024-01-01y\n"), ["f.journal:4: unrecognised line"])

    def test_invalid_dates(self):
        self.assertEqual(self.check("2024-02-30 x\n"), ["f.journal:1: invalid date: 2024-02-30"])
        self.assertEqual(self.check("2023-02-29 x\n"), ["f.journal:1: invalid date: 2023-02-29"])
        self.assertEqual(self.check("2024-13-01\n"), ["f.journal:1: invalid date: 2024-13-01"])
        self.assertEqual(self.check("2024-00-10 x\n"), ["f.journal:1: invalid date: 2024-00-10"])
        self.assertEqual(self.check("2024-04-31 x\n"), ["f.journal:1: invalid date: 2024-04-31"])
        self.assertEqual(self.check("0000-01-01 x\n"), ["f.journal:1: invalid date: 0000-01-01"])

    def test_the_indented_lines_after_a_bad_header_are_skipped(self):
        text = "2024-02-30 x\n  a  1 USD\n  not an amount here  zzz\n  b\n\n2024-01-01 ok\n  a  1 USD\n  b\n"
        self.assertEqual(self.check(text), ["f.journal:1: invalid date: 2024-02-30"])
        text = "bad line\n  a  1 USD\n2024-01-01 ok\n  a  1 USD\n  b\n"
        self.assertEqual(self.check(text), ["f.journal:1: unrecognised line"])

    def test_a_blank_line_ends_the_skipping(self):
        text = "2024-02-30 x\n  a  1 USD\n\n  b  2 USD\n"
        self.assertEqual(self.check(text), ["f.journal:1: invalid date: 2024-02-30", "f.journal:4: posting outside a transaction"])

    def test_postings_outside_a_transaction(self):
        self.assertEqual(self.check("  a  1 USD\n"), ["f.journal:1: posting outside a transaction"])
        text = "2024-01-01 x\n  a  1 USD\n  b\n\n  c  1 USD\n\td  2 USD\n"
        self.assertEqual(self.check(text), ["f.journal:5: posting outside a transaction", "f.journal:6: posting outside a transaction"])
        self.assertEqual(self.check("; c\n    b  1 USD\n"), ["f.journal:2: posting outside a transaction"])

    def test_bad_accounts(self):
        text = "2024-01-01 x\n  a::b  1 USD\n  c\n"
        self.assertEqual(self.check(text), ["f.journal:2: invalid account name: a::b"])
        self.assertEqual(self.check("2024-01-01 x\n  a:  1 USD\n  c\n"), ["f.journal:2: invalid account name: a:"])
        self.assertEqual(self.check("2024-01-01 x\n  :a  1 USD\n  c\n"), ["f.journal:2: invalid account name: :a"])
        self.assertEqual(self.check("2024-01-01 x\n  a: b  1 USD\n  c\n"), ["f.journal:2: invalid account name: a: b"])
        self.assertEqual(self.check("2024-01-01 x\n  a :b\n  c\n"), ["f.journal:2: invalid account name: a :b"])

    def test_bad_amounts(self):
        cases = ["12.5USD", "1,000 USD", "+5 USD", "5. USD", ".5 USD", "5 US D", "5 USDXXXXXX", "5 US1", "5", "USD 5", "5 USD x", "1e3 USD", "- 5 USD", "5 $"]
        for amount in cases:
            with self.subTest(amount=amount):
                text = f"2024-01-01 x\n  a  {amount}\n  c\n"
                self.assertEqual(self.check(text), [f"f.journal:2: invalid amount: {amount}"])

    def test_the_amount_text_is_trimmed(self):
        self.assertEqual(self.check("2024-01-01 x\n  a  \t 5,5 USD  \n  c\n"), ["f.journal:2: invalid amount: 5,5 USD"])

    def test_a_transaction_with_a_bad_posting_reports_only_that(self):
        text = "2024-01-01 x\n  a  1 USD\n  b  zzz\n  c  5 USD\n  d  7 USD\n"
        self.assertEqual(self.check(text), ["f.journal:3: invalid amount: zzz"])
        text = "2024-01-01 x\n  a  zzz\n  b  yyy\n"
        self.assertEqual(self.check(text), ["f.journal:2: invalid amount: zzz", "f.journal:3: invalid amount: yyy"])

    def test_too_few_postings(self):
        self.assertEqual(self.check("2024-01-01 x\n"), ["f.journal:1: transaction needs at least two postings"])
        self.assertEqual(self.check("2024-01-01 x\n  a  1 USD\n"), ["f.journal:1: transaction needs at least two postings"])
        text = "2024-01-01 x\n\n2024-01-02 y\n  a  1 USD\n  b\n"
        self.assertEqual(self.check(text), ["f.journal:1: transaction needs at least two postings"])

    def test_two_postings_without_an_amount(self):
        text = "2024-01-01 x\n  a  1 USD\n  b\n  c\n"
        self.assertEqual(self.check(text), ["f.journal:1: more than one posting without an amount"])
        self.assertEqual(self.check("2024-01-01 x\n  a\n  b\n"), ["f.journal:1: more than one posting without an amount"])

    def test_a_sum_that_is_not_zero(self):
        self.assertEqual(self.check("2024-01-01 x\n  a  5 USD\n  b  -4 USD\n"), ["f.journal:1: transaction does not balance: 1 USD"])
        self.assertEqual(self.check("2024-01-01 x\n  a  5 USD\n  b  -4.50 USD\n"), ["f.journal:1: transaction does not balance: 0.50 USD"])
        self.assertEqual(self.check("2024-01-01 x\n  a  5.0 USD\n  b  -9.25 USD\n"), ["f.journal:1: transaction does not balance: -4.25 USD"])
        self.assertEqual(self.check("2024-01-01 x\n  a  5 USD\n  b  5 USD\n"), ["f.journal:1: transaction does not balance: 10 USD"])

    def test_several_commodities_out_of_balance(self):
        text = "2024-01-01 x\n  a  5 USD\n  b  -4.5 EUR\n  c  2.25 JPY\n"
        self.assertEqual(self.check(text), ["f.journal:1: transaction does not balance: -4.5 EUR, 2.25 JPY, 5 USD"])

    def test_commodities_are_balanced_separately(self):
        text = "2024-01-01 x\n  a  5 USD\n  b  -5 EUR\n"
        self.assertEqual(self.check(text), ["f.journal:1: transaction does not balance: -5 EUR, 5 USD"])
        text = "2024-01-01 x\n  a  5 USD\n  b  -5 usd\n"
        self.assertEqual(self.check(text), ["f.journal:1: transaction does not balance: 5 USD, -5 usd"])

    def test_errors_come_in_line_order(self):
        text = "\n".join(
            [
                "2024-01-01 a",
                "  x  1 USD",
                "",
                "2024-02-31 b",
                "  x  1 USD",
                "",
                "oops",
                "",
                "2024-03-01 c",
                "  x  1 USD",
                "  y  zzz",
                "",
                "2024-04-01 d",
                "  x  1 USD",
                "  y  -2 USD",
                "",
                "  stray  1 USD",
                "",
                "2024-05-01 e",
                "  x  1 USD",
                "  y",
                "",
            ]
        )
        self.assertEqual(
            self.check(text),
            [
                "f.journal:1: transaction needs at least two postings",
                "f.journal:4: invalid date: 2024-02-31",
                "f.journal:7: unrecognised line",
                "f.journal:11: invalid amount: zzz",
                "f.journal:13: transaction does not balance: -1 USD",
                "f.journal:17: posting outside a transaction",
            ],
        )

    def test_valid_transactions_around_errors_do_not_matter(self):
        text = "2024-01-01 ok\n  a  1 USD\n  b\n\n2024-01-02 bad\n  a  1 USD\n"
        self.assertEqual(self.check(text), ["f.journal:5: transaction needs at least two postings"])


if __name__ == "__main__":
    unittest.main()
