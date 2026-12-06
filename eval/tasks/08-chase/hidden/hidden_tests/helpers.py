import io
import os
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))

from shipping.cli import main

HEADER = "order_id,placed,customer,sku,qty,unit_cents"
BOM = b"\xef\xbb\xbf"
REPORT_HEADER = "month\torders\tunits\trevenue"


class Result:
    def __init__(self, code, out, err):
        self.code = code
        self.out = out
        self.err = err
        self.lines = out.splitlines()


class ShippingCase(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        previous = os.getcwd()
        os.chdir(self.directory.name)
        self.addCleanup(os.chdir, previous)

    def write_bytes(self, data, name="orders.csv"):
        Path(self.directory.name, name).write_bytes(data)
        return name

    def write(self, lines, name="orders.csv", header=HEADER, newline="\n", bom=False):
        text = newline.join([header, *lines]) + newline if header is not None else newline.join(lines) + newline
        return self.write_bytes((BOM if bom else b"") + text.encode("utf-8"), name)

    def run_args(self, *args):
        out = io.StringIO()
        err = io.StringIO()
        code = main(list(args), out, err)
        return Result(code, out.getvalue(), err.getvalue())

    def report(self, lines, **options):
        name = self.write(lines, **options)
        result = self.run_args(name)
        self.assertEqual(result.err, "")
        self.assertEqual(result.code, 0)
        return result.lines

    def assertReport(self, lines, expected, **options):
        self.assertEqual(self.report(lines, **options), [REPORT_HEADER, *expected])


def total_and_skipped(orders, units, revenue, skipped):
    return [f"total\t{orders}\t{units}\t{revenue}", f"skipped\t{skipped}"]
