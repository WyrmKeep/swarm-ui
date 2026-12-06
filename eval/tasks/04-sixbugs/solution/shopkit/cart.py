class Cart:
    def __init__(self, items=None):
        self.items = [dict(item) for item in items] if items else []

    def add(self, sku, price, quantity=1):
        self.items.append({"sku": sku, "price": price, "quantity": quantity})

    def total(self):
        return sum(item["price"] * item["quantity"] for item in self.items)
