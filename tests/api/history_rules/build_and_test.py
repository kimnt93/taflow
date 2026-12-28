"""Build the extension of this checkout, then run pytest with the given words.

The logic gate keeps one copy of the repository between its runs. The extension in it
may come from a planted fault, so each run of the tests makes sure that it is that of
the sources. An extension that is up to date costs about a second.
"""

import os
import subprocess
import sys

if __name__ == "__main__":
    # Windows has no such module, and pytest imports this file there because of its name.
    import fcntl

    # The tests of one planted fault start side by side.
    with open(__file__, encoding="utf-8") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        subprocess.run(["maturin", "develop", "--locked"], check=True)
    # A new process: this one started before the package was installed.
    os.execv(sys.executable, [sys.executable, "-m", "pytest", *sys.argv[1:]])
