from shipping.aggregate import summarise
from shipping.clean import clean_rows
from shipping.reader import ReaderError, read_rows
from shipping.render import render_report

EXIT_OK = 0
EXIT_BAD_FILE = 1
EXIT_USAGE = 2
USAGE = "usage: python -m shipping FILE\n"


def main(argv, out, err):
    if len(argv) != 1:
        err.write(USAGE)
        return EXIT_USAGE
    path = argv[0]
    try:
        rows = read_rows(path)
    except OSError:
        err.write(f"shipping: cannot read {path}\n")
        return EXIT_USAGE
    except ReaderError as problem:
        err.write(f"shipping: {problem}\n")
        return EXIT_BAD_FILE
    lines, skipped = clean_rows(rows)
    out.write(render_report(summarise(lines), skipped))
    return EXIT_OK
