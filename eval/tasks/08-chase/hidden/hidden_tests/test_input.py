import subprocess
import sys
import unittest

from helpers import HEADER, REPORT_HEADER, ROOT, ShippingCase, total_and_skipped

SAMPLE = [
    "A100,2023-12-29,Acme,bolt,4,250",
    "A100,2023-12-29,Acme,nut,4,120",
    "A101,2023-12-31T23:59:59,Birch,washer,10,300",
    "A102,2024-01-03,Cobalt,bolt, 12 ,250",
    "A103,2024-01-04,Acme,gear,11,895",
    "A104,2024-01-15T08:30:00,Delta,bolt,50,199",
    "A105,2024-01-20,Echo,nut,x,100",
    "A106,2024-02-01,Echo,nut,3,100",
    "A107,2024-02-09,Acme,bolt,1,5",
    "A108,2024-02-11,Birch,washer,10,33",
    "A108,2024-02-11,Birch,nut,2,1",
]
SAMPLE_REPORT = [
    "2023-12\t2\t18\t41.80",
    "2024-01\t3\t73\t195.20",
    "2024-02\t3\t16\t6.04",
    *total_and_skipped(8, 107, "243.04", 1),
]


class Files(ShippingCase):
    def test_the_sample(self):
        self.assertReport(SAMPLE, SAMPLE_REPORT)

    def test_a_byte_order_mark_and_windows_line_endings(self):
        for bom in (False, True):
            for newline in ("\n", "\r\n"):
                with self.subTest(bom=bom, newline=newline):
                    self.assertReport(SAMPLE, SAMPLE_REPORT, bom=bom, newline=newline)

    def test_no_final_newline_and_blank_lines(self):
        data = ("\n".join([HEADER, "", *SAMPLE[:3], "", "", *SAMPLE[3:]]) + "\n\n\n").encode()
        name = self.write_bytes(data)
        result = self.run_args(name)
        self.assertEqual(result.lines, [REPORT_HEADER, *SAMPLE_REPORT])
        data = ("\n".join([HEADER, *SAMPLE])).encode()
        self.assertEqual(self.run_args(self.write_bytes(data)).lines, [REPORT_HEADER, *SAMPLE_REPORT])

    def test_a_line_of_spaces_is_a_skipped_row(self):
        self.assertReport(["A1,2024-01-01,c,s,1,100", "   ", "A2,2024-01-01,c,s,1,100"], ["2024-01\t2\t2\t2.00", *total_and_skipped(2, 2, "2.00", 1)])

    def test_columns_in_another_order_and_extra_columns(self):
        header = "note,unit_cents,sku,qty,customer,placed,order_id,extra"
        lines = ["hello,250,bolt,4,Acme,2024-03-01,A1,x", "n,120,nut,4,Acme,2024-03-01,A1,y"]
        self.assertReport(lines, ["2024-03\t1\t8\t14.80", *total_and_skipped(1, 8, "14.80", 0)], header=header)

    def test_extra_fields_after_the_last_column_are_ignored(self):
        self.assertReport(["A1,2024-03-01,c,s,2,100,more,fields", "A2,2024-03-01,c,s,1,100"], ["2024-03\t2\t3\t3.00", *total_and_skipped(2, 3, "3.00", 0)])

    def test_short_rows_are_skipped(self):
        lines = ["A1,2024-03-01,c,s,2", "A2,2024-03-01,c,s", "A3,2024-03-01", "A4", "A5,2024-03-01,c,s,1,100"]
        self.assertReport(lines, ["2024-03\t1\t1\t1.00", *total_and_skipped(1, 1, "1.00", 4)])

    def test_a_short_row_is_fine_when_only_extra_columns_are_missing(self):
        self.assertReport(["A1,2024-03-01,c,s,2,100"], ["2024-03\t1\t2\t2.00", *total_and_skipped(1, 2, "2.00", 0)], header=HEADER + ",note,more")

    def test_quoted_fields(self):
        lines = ['A1,2024-03-01,"Acme, Inc.",s,1,100', '"A2",2024-03-01,"say ""hi""",s,1,100', 'A3,2024-03-01,"two\nlines",s,1,100']
        self.assertReport(lines, ["2024-03\t3\t3\t3.00", *total_and_skipped(3, 3, "3.00", 0)])

    def test_no_valid_line(self):
        self.assertReport([], total_and_skipped(0, 0, "0.00", 0))
        self.assertReport(["A1,2024-03-01,c,s,x,100"], total_and_skipped(0, 0, "0.00", 1))

    def test_the_output_ends_with_one_newline_and_has_tabs(self):
        name = self.write(SAMPLE)
        result = self.run_args(name)
        self.assertTrue(result.out.endswith("\n") and not result.out.endswith("\n\n"))
        self.assertEqual(result.out.count("\t"), 3 * 5 + 1)


class Columns(ShippingCase):
    def test_a_missing_column_is_named(self):
        for column in ("order_id", "placed", "customer", "sku", "qty", "unit_cents"):
            with self.subTest(column=column):
                header = ",".join(name for name in HEADER.split(",") if name != column)
                result = self.run_args(self.write(["x"], header=header))
                self.assertEqual((result.out, result.code, result.err), ("", 1, f"shipping: missing column {column}\n"))

    def test_the_first_missing_column_in_the_documented_order(self):
        result = self.run_args(self.write([], header="unit_cents,qty"))
        self.assertEqual(result.err, "shipping: missing column order_id\n")
        result = self.run_args(self.write([], header="qty,sku,order_id"))
        self.assertEqual(result.err, "shipping: missing column placed\n")
        result = self.run_args(self.write([], header="order_id,placed,qty,sku,customer"))
        self.assertEqual(result.err, "shipping: missing column unit_cents\n")

    def test_names_are_exact(self):
        result = self.run_args(self.write([], header="Order_ID,placed,customer,sku,qty,unit_cents"))
        self.assertEqual((result.out, result.code, result.err), ("", 1, "shipping: missing column order_id\n"))
        result = self.run_args(self.write([], header="order_id, placed,customer,sku,qty,unit_cents"))
        self.assertEqual(result.err, "shipping: missing column placed\n")

    def test_an_empty_file(self):
        result = self.run_args(self.write_bytes(b""))
        self.assertEqual((result.out, result.code, result.err), ("", 1, "shipping: missing column order_id\n"))

    def test_a_missing_column_even_with_a_byte_order_mark(self):
        header = "placed,customer,sku,qty,unit_cents"
        result = self.run_args(self.write([], header=header, bom=True))
        self.assertEqual(result.err, "shipping: missing column order_id\n")


class Usage(ShippingCase):
    def test_wrong_number_of_arguments(self):
        for args in ((), ("a", "b")):
            result = self.run_args(*args)
            self.assertEqual(result.out, "")
            self.assertEqual(result.code, 2)
            self.assertTrue(result.err.startswith("usage:"))

    def test_a_file_that_cannot_be_read(self):
        result = self.run_args("missing.csv")
        self.assertEqual((result.out, result.code, result.err), ("", 2, "shipping: cannot read missing.csv\n"))

    def test_python_dash_m_shipping(self):
        name = self.write(SAMPLE, bom=True)
        completed = subprocess.run([sys.executable, "-m", "shipping", name], cwd=self.directory.name, env={"PYTHONPATH": str(ROOT), "PATH": "", "PYTHONDONTWRITEBYTECODE": "1"}, capture_output=True, text=True, timeout=20)
        self.assertEqual(completed.returncode, 0, completed.stderr)
        self.assertEqual(completed.stdout.splitlines(), [REPORT_HEADER, *SAMPLE_REPORT])
        self.assertEqual(completed.stderr, "")


if __name__ == "__main__":
    unittest.main()
