import re
from collections import namedtuple

from calc.errors import CalcError

Token = namedtuple("Token", "kind text position")

NUMBER = "number"
NAME = "name"
SYMBOL = "symbol"
END = "end"

PATTERN = re.compile(
    r"\s*(?:(?P<number>\d+(?:\.\d+)?)|(?P<name>[A-Za-z_][A-Za-z0-9_]*)|(?P<symbol>==|!=|<=|>=|&&|\|\||[-+*/%^(),;=<>!]))"
)
WHITESPACE = re.compile(r"\s*")


def tokenize(source):
    tokens = []
    index = 0
    while True:
        index = WHITESPACE.match(source, index).end()
        if index >= len(source):
            return tokens
        found = PATTERN.match(source, index)
        if not found:
            raise CalcError(f"unexpected character '{source[index]}'", index)
        kind = found.lastgroup
        tokens.append(Token(kind, found.group(kind), found.start(kind)))
        index = found.end()
