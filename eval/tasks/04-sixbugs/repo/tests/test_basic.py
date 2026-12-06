import unittest
from datetime import date

from shopkit.cart import Cart
from shopkit.dates import add_months
from shopkit.money import format_price
from shopkit.search import search
from shopkit.validate import is_valid_email


class Basics(unittest.TestCase):
    def test_price(self):
        self.assertEqual(format_price(1999), "$19.99")

    def test_add_months(self):
        self.assertEqual(add_months(date(2024, 1, 15), 2), date(2024, 3, 15))

    def test_cart_total(self):
        cart = Cart()
        cart.add("a", 250, 2)
        self.assertEqual(cart.total(), 500)

    def test_search(self):
        self.assertEqual(search([{"name": "mouse"}], "mouse"), [{"name": "mouse"}])

    def test_email(self):
        self.assertTrue(is_valid_email("bob@example.com"))


if __name__ == "__main__":
    unittest.main()
