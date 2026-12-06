import re


def search(products, query):
    return [product for product in products if re.search(query, product["name"])]
