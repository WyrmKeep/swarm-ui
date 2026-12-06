from calc.errors import CalcError
from calc.evaluator import run
from calc.lexer import tokenize
from calc.parser import parse


def evaluate(source):
    return run(parse(tokenize(source), len(source)))


__all__ = ["CalcError", "evaluate"]
