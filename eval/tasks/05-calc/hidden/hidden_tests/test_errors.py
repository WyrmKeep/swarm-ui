import unittest

from calc import CalcError, evaluate


class Errors(unittest.TestCase):
    def assertFails(self, source, position, message=None):
        with self.assertRaises(CalcError) as caught:
            evaluate(source)
        error = caught.exception
        self.assertEqual(error.position, position, f"{source!r}: position")
        self.assertTrue(isinstance(error.message, str) and error.message, f"{source!r}: message")
        self.assertEqual(str(error), error.message)
        if message is not None:
            self.assertEqual(error.message, message, f"{source!r}: message")


class Lexing(Errors):
    def test_unexpected_characters(self):
        self.assertFails("1 + @", 4, "unexpected character '@'")
        self.assertFails("a $ b", 2, "unexpected character '$'")
        self.assertFails("1 & 2", 2, "unexpected character '&'")
        self.assertFails("1 | 2", 2, "unexpected character '|'")
        self.assertFails("#", 0, "unexpected character '#'")

    def test_numbers_must_be_plain(self):
        self.assertFails("1.", 1, "unexpected character '.'")
        self.assertFails(".5", 0, "unexpected character '.'")
        self.assertFails("1.5.2", 3, "unexpected character '.'")

    def test_lexical_errors_come_before_syntax_errors(self):
        self.assertFails("1 2 @", 4, "unexpected character '@'")
        self.assertFails("(1 + ; @", 7, "unexpected character '@'")

    def test_lexical_errors_come_before_runtime_errors(self):
        self.assertFails("1 / 0 + @", 8, "unexpected character '@'")


class Syntax(Errors):
    def test_input_that_ends_too_early(self):
        self.assertFails("1 +", 3)
        self.assertFails("(1 + 2", 6)
        self.assertFails("", 0)
        self.assertFails("   ", 3)
        self.assertFails("let x = 1", 9)
        self.assertFails("let x = 1;", 10)
        self.assertFails("max(1,", 6)
        self.assertFails("max(1", 5)

    def test_a_token_in_the_wrong_place(self):
        self.assertFails("1 2", 2)
        self.assertFails("* 3", 0)
        self.assertFails("1 + * 2", 4)
        self.assertFails("(1 + 2))", 7)
        self.assertFails("foo(1,)", 6)
        self.assertFails("foo(,1)", 4)
        self.assertFails("1 = 2", 2)
        self.assertFails("1 ! 2", 2)
        self.assertFails("2 ^", 3)

    def test_comparisons_do_not_chain(self):
        self.assertFails("1 < 2 < 3", 6)
        self.assertFails("1 <= 2 > 0", 7)
        self.assertFails("(1 < 2 < 3)", 7)

    def test_let_statements(self):
        self.assertFails("let 5 = 1; 5", 4)
        self.assertFails("let x 1; x", 6)
        self.assertFails("let x = ; x", 8)
        self.assertFails("let x = 1 y", 10)
        self.assertFails("let x = 1; let", 14)
        self.assertFails("let true = 1; true", 4)
        self.assertFails("let let = 1; 1", 4)
        self.assertFails("let x == 1; x", 6)

    def test_reserved_words(self):
        self.assertFails("let", 3)
        self.assertFails("1 + let", 4)
        self.assertFails("true(1)", 4)

    def test_syntax_errors_come_before_runtime_errors(self):
        self.assertFails("1 / 0 +", 7)
        self.assertFails("let a = 1 / 0; a +", 18)
        self.assertFails("undefined_name 2", 15)


class Runtime(Errors):
    def test_division_by_zero(self):
        self.assertFails("4 / 0", 2, "division by zero")
        self.assertFails("1 + 8 % 0", 6, "division by zero")
        self.assertFails("0 ^ -1", 2, "division by zero")
        self.assertFails("5 / (3 - 3)", 2, "division by zero")
        self.assertFails("5 / 0.0", 2, "division by zero")

    def test_domain_errors(self):
        self.assertFails("(-8) ^ 0.5", 5, "domain error")
        self.assertFails("sqrt(-1)", 0, "square root of a negative number")
        self.assertFails("1 + sqrt(0 - 4)", 4, "square root of a negative number")

    def test_type_errors_in_operators(self):
        self.assertFails("1 + true", 2, "type error")
        self.assertFails("true * 2", 5, "type error")
        self.assertFails("!1", 0, "type error")
        self.assertFails("-true", 0, "type error")
        self.assertFails("1 && true", 2, "type error")
        self.assertFails("true && 1", 5, "type error")
        self.assertFails("false || false || 2", 15, "type error")
        self.assertFails("true < false", 5, "type error")
        self.assertFails("1 == true", 2, "type error")
        self.assertFails("(1 < 2) != 3", 8, "type error")
        self.assertFails("2 ^ true", 2, "type error")

    def test_type_errors_in_calls(self):
        self.assertFails("min(1, true)", 0, "type error")
        self.assertFails("2 + abs(true)", 4, "type error")
        self.assertFails("floor(1 < 2)", 0, "type error")

    def test_names_and_functions(self):
        self.assertFails("x + 1", 0, "undefined variable: x")
        self.assertFails("1 + y", 4, "undefined variable: y")
        self.assertFails("let a = b; a", 8, "undefined variable: b")
        self.assertFails("foo(1)", 0, "unknown function: foo")
        self.assertFails("1 + bar()", 4, "unknown function: bar")
        self.assertFails("abs + 1", 0, "undefined variable: abs")
        self.assertFails("let x = 1; x(2)", 11, "unknown function: x")

    def test_argument_counts(self):
        self.assertFails("abs()", 0, "wrong number of arguments for abs")
        self.assertFails("abs(1, 2)", 0, "wrong number of arguments for abs")
        self.assertFails("min()", 0, "wrong number of arguments for min")
        self.assertFails("1 + sqrt(1, 2)", 4, "wrong number of arguments for sqrt")
        self.assertFails("floor()", 0, "wrong number of arguments for floor")

    def test_evaluation_order(self):
        self.assertFails("foo(1 / 0)", 0, "unknown function: foo")
        self.assertFails("abs(1 / 0, 2)", 6, "division by zero")
        self.assertFails("abs(true, 2)", 0, "wrong number of arguments for abs")
        self.assertFails("(1 / 0) + (true + 1)", 3, "division by zero")
        self.assertFails("x + (1 / 0)", 0, "undefined variable: x")
        self.assertFails("let a = 1 / 0; let b = c; 1", 10, "division by zero")

    def test_errors_inside_nested_expressions(self):
        self.assertFails("max(1, 2 / 0)", 9, "division by zero")
        self.assertFails("(1 + (2 * (3 / 0)))", 13, "division by zero")


if __name__ == "__main__":
    unittest.main()
