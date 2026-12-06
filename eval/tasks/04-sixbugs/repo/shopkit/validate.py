import re

EMAIL = re.compile(r"[\w.+-]+@[\w-]+\.[\w.-]+")


def is_valid_email(text):
    return bool(EMAIL.match(text))
