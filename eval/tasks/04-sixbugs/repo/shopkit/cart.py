class Cart:
    def __init__(self, items=[]):
        self.items = items

    def add(self, sku, price, quantity=1):
        self.items.append({"sku": sku, "price": price, "quantity": quantity})

    def total(self):
        return sum(item["price"] * item["quantity"] for item in self.items)
