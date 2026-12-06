import unittest

from shopkit.paginate import page, page_count


class Paginate(unittest.TestCase):
    def test_first_page_starts_at_the_first_item(self):
        self.assertEqual(page(list(range(10)), 1, 4), [0, 1, 2, 3])

    def test_middle_and_last_pages(self):
        self.assertEqual(page(list(range(10)), 2, 4), [4, 5, 6, 7])
        self.assertEqual(page(list(range(10)), 3, 4), [8, 9])

    def test_pages_outside_the_range_are_empty(self):
        self.assertEqual(page(list(range(10)), 0, 4), [])
        self.assertEqual(page(list(range(10)), -1, 4), [])
        self.assertEqual(page(list(range(10)), 4, 4), [])
        self.assertEqual(page([], 1, 4), [])

    def test_page_count_rounds_up(self):
        self.assertEqual(page_count(10, 4), 3)
        self.assertEqual(page_count(8, 4), 2)
        self.assertEqual(page_count(1, 4), 1)
        self.assertEqual(page_count(0, 4), 0)

    def test_exact_multiple_has_no_empty_last_page(self):
        self.assertEqual(page(list(range(8)), 2, 4), [4, 5, 6, 7])
        self.assertEqual(page(list(range(8)), 3, 4), [])

    def test_page_returns_a_list(self):
        self.assertIsInstance(page((1, 2, 3), 1, 2), list)
        self.assertEqual(page((1, 2, 3), 2, 2), [3])

    def test_size_below_one_is_an_error(self):
        with self.assertRaises(ValueError):
            page([1], 1, 0)
        with self.assertRaises(ValueError):
            page_count(5, 0)
        with self.assertRaises(ValueError):
            page_count(5, -2)


if __name__ == "__main__":
    unittest.main()
