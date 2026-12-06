import unittest

from shopkit.cart import Cart


class CartTests(unittest.TestCase):
    def test_new_carts_start_empty_and_do_not_share(self):
        first = Cart()
        first.add("a", 100)
        second = Cart()
        self.assertEqual(second.items, [])
        self.assertEqual(second.total(), 0)
        self.assertIsNot(first.items, second.items)

    def test_adding_and_totals(self):
        cart = Cart()
        cart.add("a", 250, 2)
        cart.add("b", 100)
        self.assertEqual(cart.total(), 600)
        self.assertEqual(cart.items[0], {"sku": "a", "price": 250, "quantity": 2})
        self.assertEqual(cart.items[1], {"sku": "b", "price": 100, "quantity": 1})

    def test_starting_items_are_copied_in(self):
        start = [{"sku": "a", "price": 100, "quantity": 1}]
        cart = Cart(start)
        self.assertEqual(cart.total(), 100)
        cart.add("b", 50)
        self.assertEqual(len(start), 1)
        start.append({"sku": "c", "price": 999, "quantity": 1})
        self.assertEqual(len(cart.items), 2)
        self.assertEqual(cart.total(), 150)

    def test_starting_items_are_copied_deeply(self):
        start = [{"sku": "a", "price": 100, "quantity": 1}]
        cart = Cart(start)
        start[0]["quantity"] = 50
        self.assertEqual(cart.total(), 100)

    def test_two_carts_from_the_same_list_are_independent(self):
        start = [{"sku": "a", "price": 100, "quantity": 1}]
        one, two = Cart(start), Cart(start)
        one.add("b", 1)
        self.assertEqual(len(two.items), 1)

    def test_items_is_a_list(self):
        self.assertIsInstance(Cart().items, list)
        self.assertIsInstance(Cart([]).items, list)


if __name__ == "__main__":
    unittest.main()
