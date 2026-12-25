"""The seed in the output of every run, also of one in which all passes."""

from __future__ import annotations

import pytest
import seeds
import suite
import talib


def pytest_terminal_summary(
    terminalreporter: pytest.TerminalReporter,
) -> None:
    terminalreporter.write_line(
        f"differential tests: seed {seeds.ACTIVE} "
        f"(another one: {seeds.VARIABLE}=1), "
        f"TA-Lib {talib.__version__}, "
        f"{sum(suite.COMPARED.values())} cases "
        f"of {len(suite.COMPARED)} subjects, "
        f"{len(suite.KNOWN)} lines of known failures"
    )
