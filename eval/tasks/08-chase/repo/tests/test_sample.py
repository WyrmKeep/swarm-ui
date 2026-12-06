import io
import unittest
from pathlib import Path

from shipping.cli import main

DATA = Path(__file__).resolve().parent.parent / "data"


class SampleReport(unittest.TestCase):
    def test_the_sample_orders_give_the_expected_report(self):
        out = io.StringIO()
        err = io.StringIO()
        code = main([str(DATA / "orders.csv")], out, err)
        self.assertEqual(err.getvalue(), "")
        self.assertEqual(code, 0)
        self.assertEqual(out.getvalue(), (DATA / "expected.tsv").read_text())


if __name__ == "__main__":
    unittest.main()
