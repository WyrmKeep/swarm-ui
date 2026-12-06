from collections import namedtuple

from calc.errors import CalcError
from calc.lexer import END, NAME, NUMBER, SYMBOL, Token

Number = namedtuple("Number", "value")
Boolean = namedtuple("Boolean", "value")
Variable = namedtuple("Variable", "name position")
Unary = namedtuple("Unary", "operator operand position")
Binary = namedtuple("Binary", "operator left right position")
Call = namedtuple("Call", "name arguments position")
Let = namedtuple("Let", "name value")
Program = namedtuple("Program", "lets result")

RESERVED = ("let", "true", "false")
LEVELS = (("||",), ("&&",), ("==", "!="), ("<", "<=", ">", ">="), ("+", "-"), ("*", "/", "%"))
COMPARISON_LEVEL = 3
UNARY = ("-", "!")


class Parser:
    def __init__(self, tokens, length):
        self.tokens = tokens + [Token(END, "", length)]
        self.index = 0

    def peek(self):
        return self.tokens[self.index]

    def take(self):
        token = self.tokens[self.index]
        self.index += 1
        return token

    def fail(self, token):
        raise CalcError(f"unexpected {token.text or 'end of input'}", token.position)

    def expect(self, text):
        token = self.peek()
        if token.kind != SYMBOL or token.text != text:
            self.fail(token)
        return self.take()

    def program(self):
        lets = []
        while self.peek().kind == NAME and self.peek().text == "let":
            self.take()
            name = self.peek()
            if name.kind != NAME or name.text in RESERVED:
                self.fail(name)
            self.take()
            self.expect("=")
            value = self.expression(0)
            self.expect(";")
            lets.append(Let(name.text, value))
        result = self.expression(0)
        if self.peek().kind != END:
            self.fail(self.peek())
        return Program(lets, result)

    def expression(self, level):
        if level == len(LEVELS):
            return self.unary()
        left = self.expression(level + 1)
        while self.peek().kind == SYMBOL and self.peek().text in LEVELS[level]:
            operator = self.take()
            right = self.expression(level + 1)
            left = Binary(operator.text, left, right, operator.position)
            if level == COMPARISON_LEVEL:
                break
        return left

    def unary(self):
        token = self.peek()
        if token.kind == SYMBOL and token.text in UNARY:
            self.take()
            return Unary(token.text, self.unary(), token.position)
        return self.power()

    def power(self):
        base = self.primary()
        token = self.peek()
        if token.kind == SYMBOL and token.text == "^":
            self.take()
            return Binary("^", base, self.unary(), token.position)
        return base

    def primary(self):
        token = self.take()
        if token.kind == NUMBER:
            return Number(float(token.text) if "." in token.text else int(token.text))
        if token.kind == NAME and token.text in ("true", "false"):
            return Boolean(token.text == "true")
        if token.kind == NAME and token.text != "let":
            if self.peek().kind == SYMBOL and self.peek().text == "(":
                return self.call(token)
            return Variable(token.text, token.position)
        if token.kind == SYMBOL and token.text == "(":
            inner = self.expression(0)
            self.expect(")")
            return inner
        self.fail(token)

    def call(self, name):
        self.take()
        arguments = []
        if not (self.peek().kind == SYMBOL and self.peek().text == ")"):
            arguments.append(self.expression(0))
            while self.peek().kind == SYMBOL and self.peek().text == ",":
                self.take()
                arguments.append(self.expression(0))
        self.expect(")")
        return Call(name.text, arguments, name.position)


def parse(tokens, length):
    return Parser(tokens, length).program()
