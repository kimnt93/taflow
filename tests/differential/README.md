# Differential tests

Every class of `taflow.indicators` and `taflow.metrics` is compared with itself
and with TA-Lib, on made-up series and several choices of parameters.

```bash
uv run pytest -q tests/differential
```

| File | Rule |
|---|---|
| `indicator_paths.py` | R1: a whole series at once, in random chunks, bar by bar and again after `reset` gives the same bits, dtype, shape, number of arrays and NaN places. `value` after each `append` is that row. |
| `metric_paths.py` | R1 for a metric, which gives one number: after each observation it is the number of a new state with the same observations. `from_equity` agrees with `from_returns`. |
| `talib_paths.py` | R5: the classes with a TA-Lib function equal it within `RTOL` and `ATOL` of `scripts/verification/correctness.py`, and refuse the same parameters. |
| `test_completeness.py` | No class of the package is missing here. |
| `test_references.py` | Each reference in the registry is an external library or a formula written in this repository, and says which. |
| `test_faults.py` | The checks notice planted faults. |

`ActiveZoneList` has no series and `from_weights_and_covariance` takes one
matrix, so rule R1 says nothing about them. They have a test of their own.

## Known failures

`known_failures.txt` has one line for each known difference:

```text
class | checks | data | parameters | reason
```

A line is a strict expected failure of exactly the cases that it names. All
other cases of the class run and must pass. The suite fails when a line covers
a case that passes, or names something that does not exist.

- **You repaired a class:** delete its lines, or the names that now pass.
- **A test shows a new difference:** its message has the form of a line. Repair
  the class. Add a line only for a bug that stays for now, or for a convention
  of TA-Lib that TAFlow does not follow, and give the reason.
- `talib-refuses` and `taflow-refuses` mean that one side refuses parameters
  that the other one takes. `varies` means that no output ever changes.

## Another seed

The seed is fixed, and the summary of the pytest output has it. To look for new
differences on other series:

```bash
TAFLOW_DIFFERENTIAL_SEED=7 uv run pytest -q tests/differential
```

A line then stands for its class and check with any data and parameters. Every
difference that is left deserves a look: find the cause, and make a small series
that shows it with the fixed seed before you add its line.

Only a tolerance explains these reports, so they have no line:

- against TA-Lib on the `long` series: `AbsolutePriceOscillator`,
  `AccumulationDistributionOscillator` and `StochasticOscillator`;
- `Alpha.from_equity` on the `spike` series.

Each result is the small difference of large numbers, so the tolerance relative
to it is narrower than the rounding of what it is made of.
