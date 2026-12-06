import sys

from shipping.cli import main

sys.exit(main(sys.argv[1:], sys.stdout, sys.stderr))
