# Fix the word counter and add a histogram

`wordfreq.py` in the repository root has a function `top_words` that gives wrong results. Fix it, and add a new function `histogram` to the same file. Use only the Python standard library.

## `top_words(text, n)`

Returns the `n` most frequent words in `text` as a list of `(word, count)` tuples.

- A word is a maximal run of ASCII letters, digits and apostrophes. Everything else separates words.
- Words are compared in lower case and returned in lower case.
- A run made only of apostrophes is not a word.
- Order: higher count first; equal counts in alphabetical order of the word.
- If `n` is 0 or negative, return an empty list. If there are fewer than `n` distinct words, return them all.

## `histogram(pairs, width)`

Takes a list of `(word, count)` tuples, like the result of `top_words`, and returns a string with one line per pair, in the same order.

- Each line is: the word, padded with spaces on the right to the length of the longest word; one space; a bar of `#` characters; one space; the count.
- The bar for the largest count has exactly `width` characters. Any other bar has `count * width // largest` characters, but never fewer than 1.
- Lines are joined with `\n`. There is no newline after the last line. An empty list gives an empty string.

Example: `histogram([("the", 4), ("a", 1)], 8)` returns these two lines:

```
the ######## 4
a   ## 1
```
