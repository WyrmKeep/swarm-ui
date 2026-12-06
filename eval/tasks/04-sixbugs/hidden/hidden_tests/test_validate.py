import unittest

from shopkit.validate import is_valid_email


class Email(unittest.TestCase):
    def test_valid_addresses(self):
        for text in ("a@b.co", "a_b+c@d.e.f", "bob.smith@example.com", "x-y@my-host.org", "1@2.3"):
            self.assertTrue(is_valid_email(text), text)

    def test_missing_parts(self):
        for text in ("a@b", "@b.co", "a@", "ab.co", "", "a@b.", "a@.co", "a@b..co"):
            self.assertFalse(is_valid_email(text), text)

    def test_extra_text_and_whitespace(self):
        for text in ("a@b.co\n", "a@b.co extra", " a@b.co", "a@b.co ", "a b@c.co", "a@b.co;x", "x a@b.co", "a@b.co\nb@c.de"):
            self.assertFalse(is_valid_email(text), repr(text))

    def test_non_ascii_letters(self):
        for text in ("\u00e9@b.co", "a@b\u00e9.co", "a@b.c\u00f8"):
            self.assertFalse(is_valid_email(text), text)

    def test_other_characters(self):
        for text in ("a!b@c.co", "a@b_c.co", "a@b.c/d", "a,b@c.co", "a@@b.co"):
            self.assertFalse(is_valid_email(text), text)


if __name__ == "__main__":
    unittest.main()
