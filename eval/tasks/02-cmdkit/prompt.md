# kit: six text commands

The repository is a small command line tool for Node 20 or later with no dependencies. Run it as `node bin/kit.js COMMAND [ARGS...]`. It has one command today, `cat`. Add six more: `wc`, `head`, `uniq`, `tac`, `nl` and `cut`. Keep the existing `cat` and the usage message for an unknown command working.

## Rules for every command

- **Input.** `FILE` is a path. Without a `FILE` the command reads standard input. A `FILE` that does not exist prints `COMMAND: FILE: No such file` on standard error and exits with code 1 (the existing `Failure` class and `readText` do this).
- **Lines.** For `head`, `uniq`, `tac`, `nl` and `cut`, the lines of a text are what lies between newlines. A final line without a newline is still a line; a trailing newline does not add an empty line. An empty text has no lines. Every line these commands print ends with `\n`.
- **Options.** Options are separate arguments (`-l -w`, never `-lw`) and come before the files. An argument that starts with `-` and is not an option of that command (a lone `-` is not an option, it is a file name) prints `COMMAND: unknown option: ARG` on standard error and exits with code 2. Success exits with code 0.

## `wc [-l] [-w] [-c] [FILE...]`

Counts, in this fixed order: lines, words, bytes. Lines are the number of `\n` characters. Words are maximal runs of non-whitespace characters (whitespace is what JavaScript's `\s` matches). Bytes are the UTF-8 length.

- Print only the counts whose option was given; all three when none was.
- One output line per input: the counts separated by single spaces, then (only for a `FILE`) a space and the file name. Example: `2 5 28 notes.txt`.
- With more than one `FILE`, add a last line with the sums and the name `total`.

## `head [-n N] [FILE]`

The first `N` lines. `N` defaults to 10. `N` must be a whole number of 0 or more written as digits; otherwise print `head: invalid number: N` (with the text given) on standard error and exit with code 1.

## `uniq [-c] [-d] [FILE]`

Collapses runs of identical adjacent lines (compared exactly) into one.

- `-c`: each output line is the run length, right-aligned to 4 characters, then one space, then the line (`   3 apple`).
- `-d`: only runs longer than one are printed (once each).
- `-c -d` together: only the long runs, with their counts.

## `tac [FILE]`

The lines in reverse order.

## `nl [-w WIDTH] [-s SEP] [FILE]`

Numbers the lines. A non-empty line is printed as its number right-aligned to `WIDTH` characters, then `SEP`, then the line. Numbers start at 1 and go up by 1 for each numbered line. An empty line is printed as an empty line and does not use a number. `WIDTH` defaults to 6 and must be a whole number of 1 or more; otherwise print `nl: invalid width: WIDTH` on standard error and exit with code 1. `SEP` defaults to a tab and may be any text, including the empty text.

## `cut -d DELIM -f LIST [FILE]`

Prints selected fields of each line.

- `DELIM` is one character (default tab). `LIST` is required; without it print `cut: you must specify a list of fields` and exit with code 1.
- `LIST` is comma-separated items, each one of `N`, `N-M`, `N-` (field `N` to the end) or `-M` (fields 1 to `M`). Fields count from 1, so `0` is not allowed, and in `N-M` the number `M` must not be smaller than `N`. Empty items, a lone `-` and anything that is not digits are malformed. A malformed list prints `cut: invalid field list: LIST` and exits with code 1.
- A line that does not contain `DELIM` is printed unchanged. Otherwise the line is split on `DELIM`, the selected fields that exist are printed in ascending order, each once, joined with `DELIM`. If none of them exist, an empty line is printed.
