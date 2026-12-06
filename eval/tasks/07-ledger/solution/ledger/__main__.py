import sys

from ledger import main

sys.exit(main(sys.argv[1:], sys.stdout, sys.stderr))
