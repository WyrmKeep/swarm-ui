# nodelibs: four libraries

The repository is an empty Node 20 project with no dependencies (only `package.json`). Write four CommonJS modules in `src/`. They are independent. Use only the Node standard library. Where the text says a function throws, it throws an `Error` with exactly the message shown.

## `src/semver.js`

Exports `parse`, `compare`, `satisfies`.

**`parse(text)`** returns `{ major, minor, patch, prerelease }`: three numbers and an array of strings. The grammar is `MAJOR.MINOR.PATCH`, then optionally `-PRERELEASE`, then optionally `+BUILD`, with no spaces and no leading `v`.

- `MAJOR`, `MINOR` and `PATCH` are whole numbers without leading zeros (`0` is fine).
- `PRERELEASE` is one or more non-empty identifiers separated by `.`. An identifier is made of `0-9`, `A-Z`, `a-z` and `-`. An identifier that is only digits has no leading zero. The result keeps every identifier as a string: `1.0.0-alpha.1` has `prerelease` `["alpha", "1"]`. Without a prerelease it is `[]`.
- `BUILD` is one or more non-empty identifiers of the same characters (leading zeros allowed) separated by `.`. It is checked and then ignored.
- Anything else throws `invalid version: TEXT`.

**`compare(a, b)`** takes two version strings and returns `-1`, `0` or `1` by semantic version precedence. Build parts are ignored. A version with a prerelease is lower than the same version without one. Two prereleases compare identifier by identifier from the left: two numeric identifiers by number, two other identifiers by plain string comparison (`<` on strings), a numeric identifier is lower than a non-numeric one; if all shared identifiers are equal, the one with fewer identifiers is lower.

**`satisfies(version, range)`** returns a boolean. An invalid version throws like `parse`. An invalid range throws `invalid range: RANGE`.

A range is one or more sets separated by `||`; the version satisfies the range if it satisfies any set. A set is comparators separated by whitespace (any amount); the version must satisfy all of them. An empty set (the range `""`, or `1.0.0 ||`) means `*`.

A comparator is an optional operator, written directly before a version, with no space between them: `=`, `>`, `>=`, `<`, `<=`, `~` or `^`. The version in it may be partial: `1`, `1.2` or `1.2.3`, with `x`, `X` or `*` allowed in place of the missing numbers (`1.x`, `1.2.x`, and `*` alone). Only a full version may carry `-PRERELEASE` or `+BUILD`. Every comparator is rewritten into plain bounds. Write `V` for the full version where missing parts become `0`:

| Comparator | Same as |
| --- | --- |
| `*`, `x`, `X` (alone) | `>=0.0.0` |
| `1.2.3`, `=1.2.3` | exactly `1.2.3` (a prerelease must match too) |
| `1`, `1.x`, `=1` | `>=1.0.0 <2.0.0` |
| `1.2`, `1.2.x`, `=1.2` | `>=1.2.0 <1.3.0` |
| `>1.2.3`, `>=1.2.3`, `<1.2.3`, `<=1.2.3` | as written |
| `>1.2`, `>1.2.x` | `>=1.3.0` |
| `>1`, `>1.x` | `>=2.0.0` |
| `>=1.2`, `>=1` | `>=V` |
| `<1.2`, `<1` | `<V` |
| `<=1.2` | `<1.3.0` |
| `<=1` | `<2.0.0` |
| `~1.2.3` | `>=1.2.3 <1.3.0` |
| `~1.2` | `>=1.2.0 <1.3.0` |
| `~1` | `>=1.0.0 <2.0.0` |
| `^1.2.3` | `>=1.2.3 <2.0.0` |
| `^0.2.3` | `>=0.2.3 <0.3.0` |
| `^0.0.3` | `>=0.0.3 <0.0.4` |
| `^1.2`, `^1.x` | `>=1.2.0 <2.0.0` and `>=1.0.0 <2.0.0` |
| `^0.2` | `>=0.2.0 <0.3.0` |
| `^0.0` | `>=0.0.0 <0.1.0` |
| `^0`, `^0.x` | `>=0.0.0 <1.0.0` |
| `^0.0.0` | `>=0.0.0 <0.0.1` |

In general `^` raises the leftmost part that is not zero among the parts that are written, and if all written parts are zero it raises the last written part; a wildcard counts as a part that is not written.

`~` and `^` keep a prerelease of a full version in their lower bound: `^1.2.3-beta.2` is `>=1.2.3-beta.2 <2.0.0`. Operators other than `=` before a wildcard-only comparator (`>=*`), a version with a wildcard in a middle position (`1.x.3`), and any other malformed comparator are invalid.

**Prerelease rule.** A version that has a prerelease satisfies a set only if, after rewriting, at least one comparator of that set has a prerelease on the same `major.minor.patch`. So `1.2.3-beta.4` satisfies `>=1.2.3-beta.2 <2.0.0` but `1.2.4-beta.1` does not, and `2.0.0-rc.1` does not satisfy `^1.0.0` or `<2.0.0`. A version without a prerelease is not affected by this rule. Build parts of the version are ignored.

## `src/glob.js`

Exports `match(pattern, path)`, which returns a boolean. Both are strings and use `/` as the separator. The whole path must match. Matching is case-sensitive, and `*` and `?` also match a leading `.`.

- `*`: any number of characters (also none) except `/`.
- `?`: exactly one character except `/`.
- `[abc]`, `[a-z]`, `[!abc]`, `[^abc]`: one character from the set (or, with `!` or `^` first, not from it), never `/`. A `]` as the very first character of the set, or after the `!` or `^`, is a member of the set. A `[` without a closing `]` is just the character `[`.
- `{a,b,c}`: any one of the alternatives; they may contain `*`, `?` and classes but not nested braces. An empty alternative is allowed (`{,x}`). A `{` without a closing `}` is just the character `{`; a `,` outside braces is just a comma.
- `\x`: the character `x` taken literally (also for `*`, `?`, `[`, `{`, `\`). A trailing lone `\` is a literal backslash.
- `**` as a whole path segment is a globstar: at the start or in the middle (`**/b`, `a/**/b`) it matches zero or more whole segments, so `a/**/b` matches `a/b`, `a/x/b` and `a/x/y/b`; at the end (`a/**`) it matches one or more segments below `a`, so `a/**` matches `a/x` and `a/x/y` but not `a`; a pattern that is only `**` matches every path. A `**` that is not a whole segment (`a**b`, `**x`) works like `*`.
- Everything else matches itself.

## `src/cron.js`

Exports `next(expression, after)` and `upcoming(expression, after, count)`. All times are UTC.

`expression` has five fields separated by whitespace: minute (0-59), hour (0-23), day of month (1-31), month (1-12) and day of week (0-7, where 0 and 7 are both Sunday). A field is a comma-separated list of parts. A part is `*`, `*/S`, `A`, `A-B`, `A-B/S` or `A/S` (`A/S` means from `A` to the highest value of the field in steps of `S`). `S` is at least 1. Numbers must be in range, and in `A-B` the number `A` must not be larger than `B` (for the day of week, `7` counts as 7 when checking this, so `5-7` is valid and `0-7` is the whole week). Names are allowed in place of numbers in the month field (`JAN` to `DEC`) and the day-of-week field (`SUN` to `SAT`), in any letter case. Any other expression throws `invalid cron expression: EXPRESSION` (with the text as given).

A day matches in this way: when both the day-of-month field and the day-of-week field are restricted (their text does not start with `*`), the day matches if either of them matches; otherwise it must match both (an unrestricted field matches every day). A day-of-month that does not exist in the month (`31` in April) never matches.

`next(expression, after)` returns a new `Date`: the earliest minute that is strictly later than `after` and matches, with seconds and milliseconds at 0. If nothing matches in the 8 years after `after` it throws `no matching time`. `upcoming(expression, after, count)` returns an array of the next `count` such dates, each strictly after the one before it; `count` 0 gives `[]`.

## `src/duration.js`

Exports `parse(text)`, `toSeconds(parts)` and `format(parts)` for ISO 8601 durations. `parts` is an object with the numbers `years`, `months`, `weeks`, `days`, `hours`, `minutes` and `seconds`.

**`parse(text)`** returns all seven fields (0 for absent ones). The text is `P`, then optionally years `nY`, months `nM`, weeks `nW` and days `nD` in that order, then optionally `T` followed by hours `nH`, minutes `nM` and seconds `nS` in that order. Each `n` is one or more digits; only the seconds may have a fraction, written with `.` and digits on both sides (`PT1.5S`). Letters are upper case. At least one component must be present, and `T` must be followed by at least one time component. No spaces and no signs. Anything else throws `invalid duration: TEXT`.

**`toSeconds(parts)`** counts a year as 365 days, a month as 30 days, a week as 7 days and a day as 86400 seconds. Missing fields count as 0.

**`format(parts)`** writes the canonical text: `P`, then years, months, weeks and days that are not 0, each as number and letter; then, if any of hours, minutes or seconds is not 0, `T` and those that are not 0. If everything is 0 it returns `PT0S`. Missing fields count as 0; the number is written with `String(number)`. A field that is negative or not a finite number throws `invalid duration` (just that text). `format(parse(text))` does not carry between units: `PT90M` stays `PT90M`.
