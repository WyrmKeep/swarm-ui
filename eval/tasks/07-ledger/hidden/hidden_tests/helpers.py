import io
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))

from ledger import main
RUN_TIMEOUT_SECONDS = 20

SAMPLE = """; a small household journal
2024-01-02 * Opening balances
    assets:bank           1500.00 EUR
    assets:cash             80.00 EUR
    equity:opening

2024-01-05 Groceries
    expenses:food:groceries   42.50 EUR
    assets:cash

2024-01-09 ! Train ticket
    expenses:travel           18.20 EUR
    assets:bank              -18.20 EUR

2024-02-01 Salary
    assets:bank             2100.00 EUR
    income:salary

2024-02-03 Coffee beans
    expenses:food:coffee      11.90 EUR
    assets:cash              -11.90 EUR
"""

MULTI = """2024-03-01 Exchange
    assets:euro      -90.00 EUR
    assets:dollar    100.00 USD
    equity:fx

2024-03-02 Lunch
    expenses:food     12.5 USD
    assets:dollar

2024-03-03 Taxi
    expenses:travel    8 EUR
    assets:euro
"""


class Result:
    def __init__(self, code, out, err):
        self.code = code
        self.out = out
        self.err = err
        self.lines = out.splitlines()


class LedgerCase(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        previous = os.getcwd()
        os.chdir(self.directory.name)
        self.addCleanup(os.chdir, previous)

    def write(self, text, name="f.journal"):
        Path(self.directory.name, name).write_bytes(text.encode("utf-8"))
        return name

    def run_ledger(self, *args):
        out = io.StringIO()
        err = io.StringIO()
        code = main(list(args), out, err)
        return Result(code, out.getvalue(), err.getvalue())

    def run_process(self, *args):
        environment = dict(os.environ, PYTHONPATH=str(ROOT), PYTHONDONTWRITEBYTECODE="1")
        completed = subprocess.run(
            [sys.executable, "-m", "ledger", *args],
            cwd=self.directory.name,
            env=environment,
            capture_output=True,
            text=True,
            timeout=RUN_TIMEOUT_SECONDS,
        )
        return Result(completed.returncode, completed.stdout, completed.stderr)

    def ledger(self, command, text, *args):
        name = self.write(text)
        return self.run_ledger(command, name, *args)

    def assertOutput(self, result, lines, code=0):
        self.assertEqual(result.lines, lines, result.err)
        self.assertEqual(result.code, code, result.err)
        self.assertEqual(result.err, "")

    def assertErrorOnly(self, result, code, prefix):
        self.assertEqual(result.out, "")
        self.assertEqual(result.code, code)
        self.assertTrue(result.err.startswith(prefix), repr(result.err))
        self.assertEqual(len(result.err.splitlines()), 1, repr(result.err))
