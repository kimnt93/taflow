"""Build the extension of this checkout, then run pytest with the given words.

The logic gate keeps one copy of the repository between its runs. The extension in it
may come from a planted fault, so each run of the tests makes sure that it is that of
the sources. An extension that is up to date costs about a second.
"""

import fcntl
import subprocess
import sys

import pytest

if __name__ == "__main__":
    # The tests of one planted fault start side by side.
    with open(__file__, encoding="utf-8") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        subprocess.run(["maturin", "develop", "--locked"], check=True)
    sys.exit(pytest.main(sys.argv[1:]))
