import unittest

from shopkit.search import search

PRODUCTS = [
    {"name": "Wireless Mouse"},
    {"name": "C++ Primer"},
    {"name": "abc cable"},
    {"name": "a.c adapter"},
    {"name": "Keyboard (mechanical)"},
]


class Search(unittest.TestCase):
    def test_plain_text_in_any_case(self):
        self.assertEqual(search(PRODUCTS, "Mouse"), [PRODUCTS[0]])
        self.assertEqual(search(PRODUCTS, "mouse"), [PRODUCTS[0]])
        self.assertEqual(search(PRODUCTS, "WIRELESS MOUSE"), [PRODUCTS[0]])

    def test_special_characters_are_plain_text(self):
        self.assertEqual(search(PRODUCTS, "c++"), [PRODUCTS[1]])
        self.assertEqual(search(PRODUCTS, "("), [PRODUCTS[4]])
        self.assertEqual(search(PRODUCTS, "a.c"), [PRODUCTS[3]])
        self.assertEqual(search(PRODUCTS, "[x"), [])
        self.assertEqual(search(PRODUCTS, "*"), [])

    def test_empty_query_returns_everything(self):
        self.assertEqual(search(PRODUCTS, ""), PRODUCTS)

    def test_order_is_kept_and_the_result_is_a_new_list(self):
        found = search(PRODUCTS, "e")
        self.assertEqual(found, [PRODUCTS[0], PRODUCTS[1], PRODUCTS[2], PRODUCTS[3], PRODUCTS[4]])
        everything = search(PRODUCTS, "")
        self.assertIsNot(everything, PRODUCTS)

    def test_no_match(self):
        self.assertEqual(search(PRODUCTS, "zzz"), [])

    def test_only_the_name_counts(self):
        items = [{"name": "Lamp", "description": "bright mouse-grey lamp"}]
        self.assertEqual(search(items, "mouse"), [])


if __name__ == "__main__":
    unittest.main()
