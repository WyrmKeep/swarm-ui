import math
import unittest

from calc import evaluate


class Arithmetic(unittest.TestCase):
    def test_precedence_and_parentheses(self):
        self.assertEqual(evaluate("1 + 2 * 3"), 7)
        self.assertEqual(evaluate("(1 + 2) * 3"), 9)
        self.assertEqual(evaluate("10 - 4 - 3"), 3)
        self.assertEqual(evaluate("100 / 10 / 5"), 2)
        self.assertEqual(evaluate("2 * 3 % 4"), 2)

    def test_whitespace_is_free(self):
        self.assertEqual(evaluate("  1\n+\t2  "), 3)
        self.assertEqual(evaluate("1+2*3"), 7)

    def test_int_and_float_results(self):
        self.assertIs(type(evaluate("2 + 3")), int)
        self.assertIs(type(evaluate("2 * 3")), int)
        self.assertIs(type(evaluate("7 % 4")), int)
        self.assertIs(type(evaluate("2.5 + 1")), float)
        self.assertIs(type(evaluate("12")), int)
        self.assertIs(type(evaluate("3.0")), float)

    def test_division_is_true_division(self):
        self.assertEqual(evaluate("7 / 2"), 3.5)
        self.assertEqual(evaluate("1 / 4"), 0.25)
        self.assertIs(type(evaluate("6 / 3")), float)

    def test_remainder_follows_python(self):
        self.assertEqual(evaluate("7 % 3"), 1)
        self.assertEqual(evaluate("-7 % 3"), 2)
        self.assertEqual(evaluate("7 % -3"), -2)
        self.assertEqual(evaluate("7.5 % 2"), 1.5)

    def test_unary_minus(self):
        self.assertEqual(evaluate("-3"), -3)
        self.assertEqual(evaluate("- -3"), 3)
        self.assertEqual(evaluate("-3 * -2"), 6)
        self.assertEqual(evaluate("2 - -3"), 5)
        self.assertEqual(evaluate("-(1 + 2)"), -3)

    def test_unary_minus_binds_tighter_than_multiplication(self):
        self.assertEqual(evaluate("-7 % 3"), 2)
        self.assertEqual(evaluate("-2 * 3"), -6)

    def test_power(self):
        self.assertEqual(evaluate("2 ^ 10"), 1024)
        self.assertEqual(evaluate("2 ^ 3 ^ 2"), 512)
        self.assertEqual(evaluate("-2 ^ 2"), -4)
        self.assertEqual(evaluate("(-2) ^ 2"), 4)
        self.assertEqual(evaluate("2 ^ -1"), 0.5)
        self.assertEqual(evaluate("2 ^ 0.5"), math.sqrt(2))
        self.assertEqual(evaluate("2 * 3 ^ 2"), 18)
        self.assertEqual(evaluate("0 ^ 0"), 1)

    def test_power_of_ints_is_exact(self):
        self.assertEqual(evaluate("2 ^ 100"), 1267650600228229401496703205376)
        self.assertIs(type(evaluate("2 ^ 10")), int)
        self.assertIs(type(evaluate("2 ^ -1")), float)
        self.assertIs(type(evaluate("2.0 ^ 2")), float)

    def test_negative_base_with_whole_exponent(self):
        self.assertEqual(evaluate("(-8) ^ 3"), -512)
        self.assertEqual(evaluate("(-2) ^ -2"), 0.25)
        self.assertEqual(evaluate("(-2.0) ^ 3"), -8.0)


class Variables(unittest.TestCase):
    def test_let_statements(self):
        self.assertEqual(evaluate("let a = 4; let b = a * a; b - 1"), 15)
        self.assertEqual(evaluate("let x = 3; x"), 3)

    def test_a_name_can_be_defined_again(self):
        self.assertEqual(evaluate("let x = 1; let x = x + 1; let x = x * 10; x"), 20)

    def test_names_with_underscores_and_digits(self):
        self.assertEqual(evaluate("let _a1 = 2; let b_2 = _a1 + 1; b_2"), 3)

    def test_variables_may_share_a_function_name(self):
        self.assertEqual(evaluate("let min = 3; min + 1"), 4)

    def test_booleans_can_be_stored(self):
        self.assertIs(evaluate("let ok = 1 < 2; ok"), True)
        self.assertIs(evaluate("let ok = 1 < 2; !ok"), False)


class Functions(unittest.TestCase):
    def test_min_and_max(self):
        self.assertEqual(evaluate("max(1, 5, 3)"), 5)
        self.assertEqual(evaluate("min(4, 2, 8)"), 2)
        self.assertEqual(evaluate("min(7)"), 7)
        self.assertEqual(evaluate("max(1, 2.5)"), 2.5)

    def test_abs_floor_ceil_sqrt(self):
        self.assertEqual(evaluate("abs(-2)"), 2)
        self.assertEqual(evaluate("abs(-2.5)"), 2.5)
        self.assertEqual(evaluate("floor(2.7)"), 2)
        self.assertEqual(evaluate("floor(-2.1)"), -3)
        self.assertEqual(evaluate("ceil(2.1)"), 3)
        self.assertEqual(evaluate("ceil(-2.9)"), -2)
        self.assertEqual(evaluate("sqrt(16)"), 4.0)
        self.assertIs(type(evaluate("sqrt(16)")), float)
        self.assertIs(type(evaluate("floor(2.7)")), int)
        self.assertIs(type(evaluate("ceil(2.1)")), int)

    def test_arguments_are_expressions(self):
        self.assertEqual(evaluate("max(1 + 1, 3 * 3) + abs(-2)"), 11)
        self.assertEqual(evaluate("let x = 2; max(x, min(10, x * 4))"), 8)
        self.assertEqual(evaluate("abs(abs(-3))"), 3)

    def test_trailing_whitespace_in_calls(self):
        self.assertEqual(evaluate("max( 1 ,\n 2 )"), 2)


class Booleans(unittest.TestCase):
    def test_literals_and_not(self):
        self.assertIs(evaluate("true"), True)
        self.assertIs(evaluate("false"), False)
        self.assertIs(evaluate("!true"), False)
        self.assertIs(evaluate("!!true"), True)

    def test_comparisons(self):
        self.assertIs(evaluate("1 < 2"), True)
        self.assertIs(evaluate("2 <= 2"), True)
        self.assertIs(evaluate("3 > 4"), False)
        self.assertIs(evaluate("4 >= 5"), False)
        self.assertIs(evaluate("1 + 1 < 3"), True)

    def test_equality(self):
        self.assertIs(evaluate("1 == 1.0"), True)
        self.assertIs(evaluate("1 != 2"), True)
        self.assertIs(evaluate("true == true"), True)
        self.assertIs(evaluate("true != false"), True)
        self.assertIs(evaluate("1 < 2 == true"), True)
        self.assertIs(evaluate("(1 < 2) == (2 < 3)"), True)

    def test_logic_precedence(self):
        self.assertIs(evaluate("true || false && false"), True)
        self.assertIs(evaluate("(true || false) && false"), False)
        self.assertIs(evaluate("1 < 2 && 2 < 3"), True)
        self.assertIs(evaluate("1 < 2 && 2 > 3 || 5 == 5"), True)

    def test_short_circuit(self):
        self.assertIs(evaluate("false && 1 / 0 == 1"), False)
        self.assertIs(evaluate("true || 1 / 0 == 1"), True)
        self.assertIs(evaluate("false && undefined_name"), False)
        self.assertIs(evaluate("true || nope(1)"), True)
        self.assertIs(evaluate("false && 5"), False)

    def test_right_operand_is_used_when_the_left_does_not_decide(self):
        self.assertIs(evaluate("true && false"), False)
        self.assertIs(evaluate("false || true"), True)
        self.assertIs(evaluate("true && 1 < 2"), True)


class Examples(unittest.TestCase):
    def test_the_examples_from_the_task(self):
        self.assertEqual(evaluate("1 + 2 * 3"), 7)
        self.assertEqual(evaluate("(1 + 2) * 3"), 9)
        self.assertEqual(evaluate("2 ^ 3 ^ 2"), 512)
        self.assertEqual(evaluate("-2 ^ 2"), -4)
        self.assertEqual(evaluate("7 / 2"), 3.5)
        self.assertEqual(evaluate("let a = 4; let b = a * a; b - 1"), 15)
        self.assertEqual(evaluate("max(1, 5, 3) + abs(-2)"), 7)
        self.assertIs(evaluate("1 < 2 && 2 < 3"), True)
        self.assertIs(evaluate("false && 1 / 0 == 1"), False)

    def test_a_longer_program(self):
        source = "let rate = 5; let years = 3; let principal = 1000; let growth = (1 + rate / 100) ^ years; floor(principal * growth)"
        self.assertEqual(evaluate(source), 1157)


if __name__ == "__main__":
    unittest.main()
