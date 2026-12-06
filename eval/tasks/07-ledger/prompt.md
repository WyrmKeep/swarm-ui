# ledger: reports from a plain-text journal

Build a command line tool in the Python package `ledger/` (Python 3.10 or later, standard library only). It reads a plain-text accounting journal and prints reports. It is run as `python -m ledger COMMAND FILE [OPTIONS] [TERM...]` from the repository root.

The entry point is `ledger.main(argv, out, err)`: `argv` is the list of arguments after `python -m ledger`, `out` and `err` are text streams (they only need `write(text)`), and the return value is the exit code. `ledger/__init__.py` has a stub `main` and `ledger/__main__.py` already calls it as `sys.exit(main(sys.argv[1:], sys.stdout, sys.stderr))`; keep `main` importable from `ledger` and implement it, in modules of your own choice. `main` must not exit the process or touch `sys.stdout`/`sys.stderr` itself. `examples/sample.journal` is a small journal you can try. Tests call `main` and compare what it writes and returns, and run `python -m ledger` a few times to check the wiring.

## The journal

A journal is text in `\n` lines (a `\r` before the `\n` is ignored). Blank lines (only spaces and tabs) end the transaction that is open. A line whose first non-space character is `;` is a comment: it is ignored everywhere and does not end a transaction. Spaces and tabs at the end of a line are ignored.

**Transaction.** A header line that starts in the first column with a date `YYYY-MM-DD`, then, after one or more spaces or tabs, an optional status mark and the description. The status mark is `*` or `!`, followed by a space or tab or the end of the line; it is not part of the description. The description is trimmed and may be empty. The header is followed by indented posting lines (they start with a space or a tab).

**Posting.** An account, then, optionally, an amount. The account and the amount are separated by two or more spaces, or by a tab. An account is names joined with `:` (`assets:bank`); no name may be empty or begin or end with a space, and a name may contain single spaces (`assets:savings account`). An amount is an optional `-`, digits, optionally `.` and more digits, one space, and a commodity of one to eight ASCII letters: `12.50 USD`, `-3 EUR`. Nothing may follow it on the line. Amounts are exact decimals. Commodities are compared exactly as written (`usd` and `USD` are different commodities), and "alphabetical order" in this text always means plain character order (`USD` comes before `usd`).

**Balance rule.** In a transaction, the amounts of each commodity add up to exactly zero. At most one posting may leave its amount out. It gets, for every commodity whose other amounts do not add up to zero, one amount that makes the sum zero (in alphabetical order of the commodities). When every commodity already adds up to zero, that posting has no amount at all and never shows up in any report. A transaction needs at least two postings.

**Display precision.** Each commodity is shown with as many decimals as the most precise amount of that commodity written anywhere in the journal. If `1.5 USD` and `2.125 USD` are written, every USD amount is shown with three decimals (`1.500 USD`); if only `7 JPY` is written, with none. Numbers have no thousands separators. Zero never has a sign, so `-0.00 USD` is shown as `0.00 USD`.

## Commands

All commands read the whole file first. If it has an error, `check` reports it as described below and every other command prints nothing on standard output, writes the first error (the one at the lowest line number) to standard error in the same format and exits with 1.

Options may stand anywhere after the command. `FILE` is the first argument that does not begin with `--` and is not the value of an option; the remaining such arguments are the TERMs. `--from DATE`, `--to DATE` take a `YYYY-MM-DD` date, `--depth N` a whole number of 1 or more; the value is the next argument. Each command accepts only the options listed for it. Anything else (no command or an unknown one, a missing FILE or option value, an unknown or misplaced option, a bad date or depth) prints one line starting `usage:` to standard error, nothing to standard output, and exits with 2. A FILE that cannot be read prints `ledger: cannot read FILE` to standard error and exits with 2.

**Selecting postings** (used by `balance`, `register` and `monthly`). A posting is selected when the date of its transaction is not before `--from` and not after `--to` (both inclusive, when given) and, when there are TERMs, its account contains at least one TERM as a substring, ignoring case. Postings keep the order of their transactions sorted by date, transactions with the same date staying in the order of the file, and a transaction's postings staying in their order. Postings left without an amount are not selected.

### `check FILE`

Prints one line `FILE:LINE: MESSAGE` for each error, in the order of the line numbers, and exits with 1. `FILE` is written as it was given. With no error it prints `ok: N transactions, M postings` (always in the plural; M counts all posting lines, also the ones with no amount) and exits with 0. The errors and their messages:

| Where | Message |
| --- | --- |
| a first-column line that is not a header | `unrecognised line` |
| a header whose date does not exist | `invalid date: 2024-02-30` (the date as written) |
| a posting line, the account is bad | `invalid account name: ACCOUNT` (the account part as written) |
| a posting line, the amount is bad | `invalid amount: TEXT` (everything after the separator, trimmed) |
| an indented line not in a transaction | `posting outside a transaction` |
| the header, fewer than two postings | `transaction needs at least two postings` |
| the header, two or more postings without an amount | `more than one posting without an amount` |
| the header, the sum is not zero | `transaction does not balance: ` and, for each commodity with a sum that is not zero, in alphabetical order, `SUM COMMODITY` joined with `, `. The sum is shown with the most decimals any amount of that commodity has in that transaction. |

After a bad header (an unrecognised line or an invalid date), the indented lines that follow it are skipped without any error, up to the next blank line or header. A transaction with a bad posting line reports that error only, none of the transaction-level ones.

For this file `f.journal`:

```
2024-02-30 Dentist
    expenses:health  40 EUR
    assets:cash

2024-03-01 Rent
    expenses:rent   500 EUR
    assets:bank    -400.00 EUR
```

`python -m ledger check f.journal` prints these two lines and exits with 1 (the second transaction has its header on line 5, and its amounts add up to 100.00 EUR, shown with two decimals because `-400.00` has two):

```
f.journal:1: invalid date: 2024-02-30
f.journal:5: transaction does not balance: 100.00 EUR
```

### `balance FILE [--from DATE] [--to DATE] [--depth N] [--zero] [TERM...]`

One line for each pair of account and commodity, summing the selected postings. With `--depth N` an account is first shortened to its first N names (`expenses:food:coffee` becomes `expenses:food` at depth 2; shorter accounts stay as they are). A pair whose sum is zero is left out unless `--zero` is given. Pairs are ordered by account name (plain character order), then by commodity.

A line is the amount with its commodity (`12.50 USD`) right-aligned in a column as wide as the widest amount text printed by this command (the totals included), then two spaces, then the account. If there is no line the output is empty. Otherwise a line of `-` as wide as the column follows, then the totals: for each commodity, in alphabetical order, whose total over all the lines printed is not zero, the total amount right-aligned in the column (no account); when no commodity has a total other than zero, a single line `0`, right-aligned the same way. No line has trailing spaces.

On `examples/sample.journal`, `python -m ledger balance examples/sample.journal --depth 1` prints:

```
 3607.40 EUR  assets
-1580.00 EUR  equity
   72.60 EUR  expenses
-2100.00 EUR  income
------------
           0
```

### `register FILE [--from DATE] [--to DATE] [TERM...]`

One line for each amount of each selected posting, in the order given above. A posting with several amounts (from a left-out amount) gives one line per commodity. A line has five fields joined by tab characters: the date `YYYY-MM-DD`, the description, the account, the amount with its commodity, and the running total of that commodity over the selected postings up to and including this one, also with its commodity.

### `monthly FILE [--from DATE] [--to DATE] [TERM...]`

One line for each month (`YYYY-MM`) and commodity that has at least one selected posting, ordered by month and then by commodity: the month, a tab, the sum of the selected postings of that month in that commodity with the commodity (a sum of zero is printed too).

### `accounts FILE [--depth N]`

Every account that has a posting with an amount (also accounts with a zero sum), shortened to `--depth` names when given, each once, in plain character order, one per line.
