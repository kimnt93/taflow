"""The seed of every random choice, and its override for a local run."""

from __future__ import annotations

import os
import zlib

import numpy as np

SEED = 20250909
VARIABLE = "TAFLOW_DIFFERENTIAL_SEED"
ACTIVE = int(os.environ.get(VARIABLE) or SEED)


def generator(purpose: str) -> np.random.Generator:
    """Return the generator of one purpose, the same in any test order."""
    return np.random.default_rng([ACTIVE, zlib.crc32(purpose.encode())])
