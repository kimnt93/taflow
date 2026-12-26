"""Try the installed package as a user has it: no other file of the repository.

    python tests/release/try_package.py
"""

import importlib.metadata
import sys
from pathlib import Path

import numpy as np

import taflow
from taflow.metrics import TotalReturn

folder = Path(taflow.__file__).parent
print(sys.version, folder, sep="\n")
assert folder.is_relative_to(sys.prefix), "not the installed package"

package = importlib.metadata.distribution("taflow")
assert package.version == taflow.__version__
assert (folder / "py.typed").is_file(), "py.typed is missing"

metadata = package.metadata
assert metadata["License-Expression"] == "MIT"
assert metadata["Requires-Python"] == ">=3.10"
links = {line.split(", ")[0] for line in metadata.get_all("Project-URL")}
assert links == {"Repository", "Documentation", "Changelog", "Issues"}
assert "# TAFlow" in metadata.get_payload() or ">TAFlow<" in metadata.get_payload()

files = {str(path) for path in package.files}
licence = [name for name in files if name.endswith("licenses/LICENSE")]
licence += [name for name in files if name.endswith("licenses\\LICENSE")]
assert licence, "the licence is missing"
# auditwheel puts libgcc_s into a wheel for musl, where Rust needs it to unwind.
strange = [
    name
    for name in files
    if not name.startswith("taflow.libs/libgcc_s-")
    and Path(name).suffix not in {".py", ".pyi", ".so", ".pyd", ".pyc", ".json"}
    and ".dist-info" not in name
    and Path(name).name != "py.typed"
]
assert not strange, f"does not belong into the package: {strange}"

average = taflow.SimpleMovingAverage(timeperiod=3).extend([1.0, 2.0, 3.0, 4.0])
average.append(5.0)
np.testing.assert_array_equal(average.compute(), [np.nan, np.nan, 2.0, 3.0, 4.0])
assert TotalReturn().from_returns([0.01, 0.02]).value is not None
print(f"taflow {package.version} works.")
