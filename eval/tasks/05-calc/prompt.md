# calc: a small expression language

Implement `calc.evaluate(source)` in the Python package `calc/` (standard library only, Python 3.10 or later). `calc/__init__.py` has a stub and the `CalcError` class; keep `CalcError(message, position)` as it is (it keeps `message` and `position` as attributes) and make `evaluate` work. You may split the implementation into modules of your own choice inside `calc/`; tests only use `from calc import evaluate, CalcError`.

`evaluate(source: str)` runs a program and returns the value of its last expression: a Python `int`, `float` or `bool`. Any error raises `CalcError(message, position)` where `position` is a 0-based index into `source`.

## The language

A **program** is zero or more `let` statements followed by one expression: `let x = 3; let y = x * 2; y + 1`. A statement is `let NAME = EXPRESSION ;`. A later `let` may reuse a name (it replaces the earlier value from then on). Whitespace (spaces, tabs, newlines) between tokens is ignored. There are no comments.

**Tokens.**
- Numbers: digits, optionally `.` and more digits (`12`, `3.5`). Without a `.` the value is an `int`, with one a `float`. There is no sign, exponent or leading/trailing dot.
- Names: a letter or `_`, then letters, digits or `_`. `let`, `true` and `false` are reserved: `true` and `false` are the booleans, `let` starts a statement, and none of the three can be a variable or function name.
- Operators and punctuation: `+ - * / % ^ == != < <= > >= && || ! = ( ) , ;`. Always take the longest one (`<=` before `<`, `==` before `=`).
- The whole source is split into tokens before anything is parsed. A character that starts no token raises `CalcError("unexpected character 'X'", index)` with `X` the character, and this is reported before any syntax error, even one earlier in the text.

**Expressions**, from the loosest to the tightest binding:

| Level | Operators | Notes |
| --- | --- | --- |
| 1 | `\|\|` | left to right |
| 2 | `&&` | left to right |
| 3 | `==` `!=` | left to right |
| 4 | `<` `<=` `>` `>=` | not chainable: `1 < 2 < 3` is a syntax error |
| 5 | `+` `-` | left to right |
| 6 | `*` `/` `%` | left to right |
| 7 | prefix `-` and `!` | may repeat: `- -3`, `!!true` |
| 8 | `^` | right to left; the exponent may start with a prefix operator: `2^-1`, `2^3^2` is `2^(3^2)` |
| 9 | literals, names, calls `name(arg, ...)`, `( expression )` | |

So `-2^2` is `-(2^2)`, which is `-4`.

**Values and types.** Values are numbers and booleans. An operator or function given a value of the wrong type raises `CalcError("type error", position)`.
- `+ - * / % ^` and prefix `-` take numbers. `<`, `<=`, `>`, `>=` take numbers and give a boolean. `&&`, `||` and `!` take booleans. `==` and `!=` take two numbers or two booleans (not one of each) and give a boolean.
- `+ - * %` give an `int` when both operands are `int`, else a `float`. `/` is true division (`7 / 2` is `3.5`). `%` is the Python remainder (`-7 % 3` is `2`).
- `^` is exponentiation. An `int` base with a non-negative `int` exponent gives an exact `int` (`2^100`); otherwise the result is a `float`. `0^-1` raises `CalcError("division by zero", ...)`. A negative base with an exponent that is not a whole number raises `CalcError("domain error", ...)`.
- `&&` and `||` do not evaluate their right operand when the left one decides (`false` for `&&`, `true` for `||`); the result is then the left value. Otherwise the right operand must be a boolean and is the result.
- Division or remainder by zero raises `CalcError("division by zero", position)`.

**Built-in functions:** `min(a, b, ...)` and `max(a, b, ...)` (at least one argument), `abs(x)`, `sqrt(x)` (a `float`; a negative argument raises `CalcError("square root of a negative number", ...)`), `floor(x)` and `ceil(x)` (both give an `int`). All take numbers. Calling an unknown name raises `CalcError("unknown function: NAME", ...)`; a wrong number of arguments raises `CalcError("wrong number of arguments for NAME", ...)`. A name used as a value that has not been defined by a `let` raises `CalcError("undefined variable: NAME", ...)`. A variable cannot be called and a function cannot be used as a variable.

**Evaluation order.** Statements run in order; operands left to right; for an operator, both operands are evaluated first and then checked for type and zero. For a call, the function name is looked up first, then the arguments are evaluated left to right, then their number is checked, then their types, then the call runs. Names and functions are checked only when they are evaluated.

## Error positions

All syntax is checked before anything runs, so a syntax error is reported even if an earlier part of the program would fail at run time.

- **Syntax errors.** `position` is the index of the first character of the first token that cannot continue a valid program, or `len(source)` if the input ends too early or is empty. The message is any non-empty text. Examples: `"1 +"` fails at `3`; `"(1 + 2"` at `6`; `"1 2"` at `2`; `"1 < 2 < 3"` at `6`; `"let x = 1"` at `9` (a statement needs its `;`); `"let 5 = 1; 5"` at `4`; `"foo(1,)"` at `6`; `""` at `0`.
- **Runtime errors.** `position` is the index of the operator or name that failed: the binary operator (`1 + true` fails at `2`, `4 / 0` at `2`, `0 ^ -1` at `2`), the prefix operator (`!1` at `0`), the function name for call errors and for type errors inside a call (`sqrt(-1)` at `0`, `min(1, true)` at `0`), and the variable name for `undefined variable` (`x + 1` at `0`).

## Examples

```
evaluate("1 + 2 * 3")                       -> 7
evaluate("(1 + 2) * 3")                     -> 9
evaluate("2 ^ 3 ^ 2")                       -> 512
evaluate("-2 ^ 2")                          -> -4
evaluate("7 / 2")                           -> 3.5
evaluate("let a = 4; let b = a * a; b - 1") -> 15
evaluate("max(1, 5, 3) + abs(-2)")          -> 7
evaluate("1 < 2 && 2 < 3")                  -> True
evaluate("false && 1 / 0 == 1")             -> False
```
