import unittest

from textkit.size import human_size


class HumanSize(unittest.TestCase):
    def test_bytes(self):
        self.assertEqual(human_size(0), "0 B")
        self.assertEqual(human_size(1), "1 B")
        self.assertEqual(human_size(1023), "1023 B")

    def test_kibibytes(self):
        self.assertEqual(human_size(1024), "1.0 KiB")
        self.assertEqual(human_size(1536), "1.5 KiB")
        self.assertEqual(human_size(10 * 1024), "10.0 KiB")

    def test_larger_units(self):
        self.assertEqual(human_size(1024**2), "1.0 MiB")
        self.assertEqual(human_size(3 * 1024**2 // 2), "1.5 MiB")
        self.assertEqual(human_size(1024**3), "1.0 GiB")
        self.assertEqual(human_size(5 * 1024**4), "5.0 TiB")
        self.assertEqual(human_size(2 * 1024**5), "2.0 PiB")

    def test_rounding_never_reads_1024(self):
        self.assertEqual(human_size(1024**2 - 1), "1.0 MiB")
        self.assertEqual(human_size(1024**3 - 1), "1.0 GiB")
        self.assertEqual(human_size(1024**3 - 1024), "1.0 GiB")

    def test_rounding_below_the_edge(self):
        self.assertEqual(human_size(1024**2 - 100 * 1024), "924.0 KiB")

    def test_stays_in_pebibytes(self):
        self.assertEqual(human_size(1024**6), "1024.0 PiB")
        self.assertEqual(human_size(2048 * 1024**5), "2048.0 PiB")

    def test_negative(self):
        with self.assertRaises(ValueError):
            human_size(-1)


if __name__ == "__main__":
    unittest.main()
