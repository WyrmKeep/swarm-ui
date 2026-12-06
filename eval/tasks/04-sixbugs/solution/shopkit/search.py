def search(products, query):
    needle = query.casefold()
    return [product for product in products if needle in product["name"].casefold()]
