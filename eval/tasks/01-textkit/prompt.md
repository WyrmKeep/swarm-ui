# textkit: six small text utilities

The repository has an empty Python package `textkit/`. Write six modules in it. Use only the Python standard library (Python 3.10 or later). Each module is independent of the others. Raise `ValueError` for invalid input where the text below says so.

## `textkit/slug.py`

`slugify(text: str, max_length: int | None = None) -> str`

- Normalise `text` with Unicode NFKD, then drop every character that is not ASCII.
- Lower-case it. Every run of characters other than `a-z` and `0-9` becomes a single `-`. Strip `-` from both ends. If nothing is left, return `""`.
- If `max_length` is given and the slug is longer, take its first `max_length` characters. If the character right after them in the full slug is not `-`, and the cut text contains a `-`, drop everything from the last `-` of the cut text onward. Strip trailing `-`.
- Examples: `slugify("Hello, Wörld!")` is `"hello-world"`. `slugify("  Crème   Brûlée  ")` is `"creme-brulee"`. `slugify("Straße")` is `"strae"`. `slugify("one two three", 9)` is `"one-two"`; with `7` it is `"one-two"`; with `2` it is `"on"`.

## `textkit/wrap.py`

`wrap(text: str, width: int) -> list[str]`

- Words are runs of non-whitespace characters. All whitespace, newlines included, is a separator and is not kept.
- Fill each line greedily with as many words as fit, joined by one space, without exceeding `width` characters. A word longer than `width` gets a line of its own and is not split.
- No words gives `[]`. `width < 1` raises `ValueError`.

## `textkit/roman.py`

- `to_roman(n: int) -> str`: for `1 <= n <= 3999`, the standard subtractive Roman numeral in capitals (`4` is `IV`, `1994` is `MCMXCIV`). Anything else, including a non-integer, raises `ValueError`.
- `from_roman(s: str) -> int`: the inverse. Only the canonical form that `to_roman` produces is valid. `IIII`, `VX`, `IC`, `""` and lower-case text raise `ValueError`.

## `textkit/size.py`

`human_size(n: int) -> str`

- Units are `B`, `KiB`, `MiB`, `GiB`, `TiB`, `PiB`, each 1024 times the one before. `n < 0` raises `ValueError`.
- Below 1024 the result is the whole number and `B`: `"0 B"`, `"1023 B"`.
- Otherwise divide by the largest unit that leaves a value of at least 1, and write one decimal: `"1.0 KiB"`, `"1.5 MiB"`. Use Python's `f"{value:.1f}"` rounding. If the rounded value would read `1024.0`, use the next unit instead, so `1048575` is `"1.0 MiB"`. Values of 1024 PiB or more stay in `PiB`.

## `textkit/duration.py`

- `parse_duration(text: str) -> int`: seconds. The text is one or more groups of digits followed by a unit: `w` (604800 seconds), `d` (86400), `h` (3600), `m` (60), `s` (1). Units appear at most once and in that order, from large to small, with no spaces inside. Surrounding whitespace is ignored. `"1h30m"` is `5400`, `"2d"` is `172800`. `""`, `"30m1h"`, `"1h1h"`, `"1.5h"`, `"-5s"`, `"90"` and `"h"` raise `ValueError`.
- `format_duration(seconds: int) -> str`: the inverse, using the largest units first and leaving out units that are zero: `5400` is `"1h30m"`, `90061` is `"1d1h1m1s"`, `0` is `"0s"`. A negative number raises `ValueError`. Weeks are used for 604800 seconds or more.

## `textkit/case.py`

`title_case(text: str) -> str`

- Split `text` on single space characters (`" "`), so runs of spaces give empty words that are kept, and join the result with single spaces again.
- The first and the last non-empty word are the edge words.
- For each non-empty word, the first rule that applies decides:
  1. The word has more than one character and `word.isupper()` is true (an acronym such as `NASA` or `U.S.`): leave it as it is.
  2. The word, lower-cased, is one of `a an and as at but by for in nor of on or the to`, and it is not an edge word: write it in lower case.
  3. Otherwise split it on `-`, write each part with its first character upper case and the rest lower case, and join the parts with `-`.
- Examples: `"the lord of the rings"` is `"The Lord of the Rings"`. `"a tale of two cities"` is `"A Tale of Two Cities"`. `"state-of-the-art tools for NASA"` is `"State-Of-The-Art Tools for NASA"`. `"what to do in"` is `"What to Do In"`.
