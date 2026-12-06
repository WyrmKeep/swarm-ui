import math

from calc.errors import CalcError
from calc.parser import Binary, Boolean, Call, Number, Unary, Variable

ARITHMETIC = ("+", "-", "*", "/", "%", "^")
ORDERING = ("<", "<=", ">", ">=")
EQUALITY = ("==", "!=")
LOGIC = ("&&", "||")


def is_number(value):
    return type(value) in (int, float)


def is_boolean(value):
    return type(value) is bool


def type_error(position):
    return CalcError("type error", position)


def power(base, exponent, position):
    if base == 0 and exponent < 0:
        raise CalcError("division by zero", position)
    if base < 0 and exponent != int(exponent):
        raise CalcError("domain error", position)
    if type(base) is int and type(exponent) is int and exponent >= 0:
        return base**exponent
    return float(base) ** exponent


def arithmetic(operator, left, right, position):
    if not (is_number(left) and is_number(right)):
        raise type_error(position)
    if operator in ("/", "%") and right == 0:
        raise CalcError("division by zero", position)
    if operator == "^":
        return power(left, right, position)
    return {
        "+": lambda: left + right,
        "-": lambda: left - right,
        "*": lambda: left * right,
        "/": lambda: left / right,
        "%": lambda: left % right,
    }[operator]()


def ordering(operator, left, right, position):
    if not (is_number(left) and is_number(right)):
        raise type_error(position)
    return {"<": left < right, "<=": left <= right, ">": left > right, ">=": left >= right}[operator]


def equality(operator, left, right, position):
    if not ((is_number(left) and is_number(right)) or (is_boolean(left) and is_boolean(right))):
        raise type_error(position)
    return (left == right) == (operator == "==")


FUNCTIONS = {
    "min": (1, None, lambda values: min(values)),
    "max": (1, None, lambda values: max(values)),
    "abs": (1, 1, lambda values: abs(values[0])),
    "sqrt": (1, 1, lambda values: math.sqrt(values[0])),
    "floor": (1, 1, lambda values: math.floor(values[0])),
    "ceil": (1, 1, lambda values: math.ceil(values[0])),
}


class Evaluator:
    def __init__(self):
        self.variables = {}

    def visit(self, node):
        if isinstance(node, (Number, Boolean)):
            return node.value
        if isinstance(node, Variable):
            if node.name not in self.variables:
                raise CalcError(f"undefined variable: {node.name}", node.position)
            return self.variables[node.name]
        if isinstance(node, Unary):
            return self.unary(node)
        if isinstance(node, Binary):
            return self.binary(node)
        return self.call(node)

    def unary(self, node):
        value = self.visit(node.operand)
        if node.operator == "-" and is_number(value):
            return -value
        if node.operator == "!" and is_boolean(value):
            return not value
        raise type_error(node.position)

    def binary(self, node):
        operator = node.operator
        left = self.visit(node.left)
        if operator in LOGIC:
            if not is_boolean(left):
                raise type_error(node.position)
            if left == (operator == "||"):
                return left
            right = self.visit(node.right)
            if not is_boolean(right):
                raise type_error(node.position)
            return right
        right = self.visit(node.right)
        if operator in ARITHMETIC:
            return arithmetic(operator, left, right, node.position)
        if operator in ORDERING:
            return ordering(operator, left, right, node.position)
        return equality(operator, left, right, node.position)

    def call(self, node):
        if node.name not in FUNCTIONS:
            raise CalcError(f"unknown function: {node.name}", node.position)
        low, high, function = FUNCTIONS[node.name]
        values = [self.visit(argument) for argument in node.arguments]
        too_many = high is not None and len(values) > high
        if len(values) < low or too_many:
            raise CalcError(f"wrong number of arguments for {node.name}", node.position)
        if not all(is_number(value) for value in values):
            raise type_error(node.position)
        if node.name == "sqrt" and values[0] < 0:
            raise CalcError("square root of a negative number", node.position)
        return function(values)


def run(program):
    evaluator = Evaluator()
    for statement in program.lets:
        evaluator.variables[statement.name] = evaluator.visit(statement.value)
    return evaluator.visit(program.result)
