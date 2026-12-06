import unittest

from helpers import SAMPLE, LedgerCase


class Usage(LedgerCase):
    def setUp(self):
        super().setUp()
        self.write(SAMPLE)

    def assertUsage(self, *args):
        result = self.run_ledger(*args)
        self.assertEqual(result.out, "", args)
        self.assertEqual(result.code, 2, args)
        self.assertTrue(result.err.startswith("usage:"), (args, result.err))
        self.assertEqual(len(result.err.splitlines()), 1, (args, result.err))

    def test_no_command_or_an_unknown_one(self):
        self.assertUsage()
        self.assertUsage("frobnicate", "f.journal")
        self.assertUsage("--depth", "1")
        self.assertUsage("Balance", "f.journal")

    def test_no_file(self):
        for command in ("check", "balance", "register", "monthly", "accounts"):
            self.assertUsage(command)
        self.assertUsage("balance", "--depth", "1")
        self.assertUsage("register", "--from", "2024-01-01")

    def test_options_a_command_does_not_take(self):
        self.assertUsage("check", "f.journal", "--depth", "1")
        self.assertUsage("check", "f.journal", "--zero")
        self.assertUsage("register", "f.journal", "--depth", "1")
        self.assertUsage("register", "f.journal", "--zero")
        self.assertUsage("monthly", "f.journal", "--zero")
        self.assertUsage("monthly", "f.journal", "--depth", "1")
        self.assertUsage("accounts", "f.journal", "--from", "2024-01-01")
        self.assertUsage("accounts", "f.journal", "--zero")
        self.assertUsage("balance", "f.journal", "--bogus")
        self.assertUsage("balance", "f.journal", "--help")

    def test_missing_option_values(self):
        self.assertUsage("balance", "f.journal", "--depth")
        self.assertUsage("balance", "f.journal", "--from")
        self.assertUsage("register", "f.journal", "--to")

    def test_bad_depths(self):
        for depth in ("0", "-1", "x", "1.5", "", "+1", "1e1"):
            with self.subTest(depth=depth):
                self.assertUsage("balance", "f.journal", "--depth", depth)
                self.assertUsage("accounts", "f.journal", "--depth", depth)

    def test_bad_dates(self):
        for date in ("2024-13-01", "2024-02-30", "tomorrow", "2024-1-1", "2024/01/01", "", "2024-01-01x"):
            with self.subTest(date=date):
                self.assertUsage("balance", "f.journal", "--from", date)
                self.assertUsage("register", "f.journal", "--to", date)
                self.assertUsage("monthly", "f.journal", "--from", date)

    def test_an_unreadable_file(self):
        result = self.run_ledger("check", "missing.journal")
        self.assertEqual((result.out, result.code, result.err), ("", 2, "ledger: cannot read missing.journal\n"))
        result = self.run_ledger("balance", "missing.journal", "--depth", "1")
        self.assertEqual((result.out, result.code, result.err), ("", 2, "ledger: cannot read missing.journal\n"))
        result = self.run_ledger("accounts", ".")
        self.assertEqual((result.out, result.code, result.err), ("", 2, "ledger: cannot read .\n"))


class Arguments(LedgerCase):
    def setUp(self):
        super().setUp()
        self.write(SAMPLE)
        self.expected = self.run_ledger("balance", "f.journal", "--depth", "1", "--from", "2024-02-01", "bank", "salary")

    def test_the_expected_output_is_what_we_think(self):
        self.assertEqual(self.expected.code, 0)
        self.assertEqual(self.expected.lines, [" 2100.00 EUR  assets", "-2100.00 EUR  income", "------------", "           0"])

    def test_options_and_terms_in_any_order(self):
        orders = [
            ("--depth", "1", "--from", "2024-02-01", "f.journal", "bank", "salary"),
            ("--from", "2024-02-01", "f.journal", "bank", "--depth", "1", "salary"),
            ("f.journal", "bank", "salary", "--from", "2024-02-01", "--depth", "1"),
        ]
        for order in orders:
            with self.subTest(order=order):
                result = self.run_ledger("balance", *order)
                self.assertEqual((result.lines, result.code, result.err), (self.expected.lines, 0, ""))

    def test_the_file_is_the_first_argument_that_is_not_an_option_or_a_value(self):
        result = self.run_ledger("balance", "--from", "2024-02-01", "f.journal")
        self.assertEqual(result.code, 0)
        self.assertEqual(result.lines[0], " 2100.00 EUR  assets:bank")
        result = self.run_ledger("balance", "bank", "f.journal")
        self.assertEqual((result.out, result.code, result.err), ("", 2, "ledger: cannot read bank\n"))

    def test_a_term_may_look_like_a_date_or_a_number(self):
        result = self.run_ledger("balance", "f.journal", "2024-02-01", "1")
        self.assertEqual((result.out, result.code), ("", 0))


class InvalidJournals(LedgerCase):
    TEXT = "2024-01-01 a\n    x  1 USD\n    y  -1 USD\n\n2024-01-02 b\n    x  q USD\n\nnonsense\n"

    def test_every_command_but_check_writes_the_first_error_only(self):
        for command in ("balance", "register", "monthly", "accounts"):
            with self.subTest(command=command):
                result = self.ledger(command, self.TEXT)
                self.assertEqual((result.out, result.code, result.err), ("", 1, "f.journal:6: invalid amount: q USD\n"))

    def test_check_writes_all_of_them_to_standard_output(self):
        result = self.ledger("check", self.TEXT)
        self.assertEqual((result.lines, result.code, result.err), (["f.journal:6: invalid amount: q USD", "f.journal:8: unrecognised line"], 1, ""))

    def test_the_first_error_is_the_one_with_the_lowest_line(self):
        text = "2024-01-01 a\n    x  1 USD\n\n    stray  1 USD\n"
        result = self.ledger("balance", text)
        self.assertEqual((result.out, result.code, result.err), ("", 1, "f.journal:1: transaction needs at least two postings\n"))

    def test_options_are_checked_before_the_file_is_read(self):
        name = self.write(self.TEXT)
        result = self.run_ledger("balance", name, "--depth", "0")
        self.assertEqual((result.out, result.code), ("", 2))


class Process(LedgerCase):
    def test_python_dash_m_ledger(self):
        name = self.write(SAMPLE)
        result = self.run_process("check", name)
        self.assertEqual((result.lines, result.code, result.err), (["ok: 5 transactions, 11 postings"], 0, ""))
        result = self.run_process("balance", name, "--depth", "1", "expenses")
        self.assertEqual((result.lines, result.code), (["72.60 EUR  expenses", "---------", "72.60 EUR"], 0))
        result = self.run_process("balance", name, "--depth", "x")
        self.assertEqual((result.out, result.code), ("", 2))
        self.assertTrue(result.err.startswith("usage:"))

    def test_an_invalid_journal_gives_exit_code_one(self):
        name = self.write("2024-01-01 a\n  x  1 USD\n")
        result = self.run_process("register", name)
        self.assertEqual((result.out, result.code, result.err), ("", 1, "f.journal:1: transaction needs at least two postings\n"))


if __name__ == "__main__":
    unittest.main()
