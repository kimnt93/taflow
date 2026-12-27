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
| `test_faults.py` | The checks notice planted faults, also a second fault of a class with a known one. |
| `test_nightly.py` | The [run of each night](#every-night) has new seeds and says how to replay one. |

`ActiveZoneList` has no series and `from_weights_and_covariance` takes one
matrix, so rule R1 says nothing about them. They have a test of their own.

## Known failures

`known_failures.txt` has one line for each known difference:

```text
class | checks | data | parameters | pin | reason
```

A line is a strict expected failure of exactly the cases that it names, and of
nothing but the difference it was written for. All other cases of the class run
and must pass. The suite fails when a line covers a case that passes, names
something that does not exist, or has another pin than the class gives now.

- **You repaired a class:** delete its lines, or the names that now pass.
- **A test shows a new difference:** its message has the form of a line without
  pin and reason. Repair the class. Add a line only for a bug that stays for
  now, or for a convention of TA-Lib that TAFlow does not follow, and give the
  reason. One line stands for one defect.
- **A test shows another pin:** a class with a known failure now differs in
  another way. See below.
- `talib-refuses` and `taflow-refuses` mean that one side refuses parameters
  that the other one takes. `varies` means that no output ever changes.

### The pin

`3:ae56d4d64e` means that 3 values differ, and `ae56d4d64e` is a digest of all
of them. It holds each case, the part that differs (length, history of one way
to feed the class, or `value`), the output, the bars, and what both sides have
there:

- exactly: an integer such as a signal, NaN, `None`, an infinity, a zero, and a
  number that is a copy of an input;
- in steps of a ten-thousandth of its size: any other number. Its last bits are
  not in the pin, so that every processor gives the same one. An error smaller
  than that, on a bar that already differs, is therefore not noticed.

When the pin is another one, the message has the new pin and the parts that
differ now. **Put the new pin in only after you looked at the difference and
know its cause, never to get a green run.** Run the same test on `main` too, to
see what differed before:

- a second bug: repair it, and the old pin is right again;
- a repair of some of the bars: write the new pin, and check the reason;
- a change of the series or the parameters in this folder: the same.

No line has less than a full pin, also where only rounding decides which bars
differ (still windows, values near zero, constant growth). All pins are the
same on x86-64 with FMA and AVX2 and without them, in the package, numpy and the
C library. On ARM, TA-Lib rounds in another way, and some lines have another pin
there. The release run leaves these out: `tests/release/left_out/` names them
for each system.

## Another seed

The seed is fixed, and the summary of the pytest output has it. To look for new
differences on other series:

```bash
TAFLOW_DIFFERENTIAL_SEED=7 uv run pytest -q tests/differential
```

A line then stands for its class and check with any data and parameters, and its
pin is not compared. Every
difference that is left deserves a look: find the cause, and make a small series
that shows it with the fixed seed before you add its line.

### Where the check is wider

With another seed, and only then, four classes get a bound beside the tolerance. The
result of each is a small difference of large numbers or an average close to zero, so
the tolerance relative to it is narrower than the rounding of what it is made of.
`rounding` in `talib_paths.py` and in `metric_paths.py` works the bound out for each bar
from the numbers in it:

| Class | Bound |
|---|---|
| `AbsolutePriceOscillator` | one rounding of the largest price for each bar so far |
| `AccumulationDistributionOscillator` | one rounding of the largest A/D value for each bar so far |
| `StochasticOscillator` | one rounding of 100 for each bar so far |
| `Alpha.from_equity` | one rounding of both means for each return, times the slope of the year |

The weighted and the triangular average keep a running sum of a running sum. For them
the number of roundings is the square of the bars.

A still window decides more: there an adaptive average (types 6 and 7) divides what
rounding left by itself. So the second line of `StochasticOscillator` is then compared
with the TA-Lib average of the first line of TAFlow. The first line itself is compared
with TA-Lib as always.

`test_faults.py` plants faults with another seed too: the wider checks notice them, and
the fixed seed has no bound.

## Every night

`.github/workflows/nightly.yml` runs the suite with 12 new seeds. They come from the
number of the workflow run, so a run that is repeated has the same ones. The summary and
the log of a failure have the seed, the commit and these commands:

```bash
git fetch origin <commit>
git switch --detach <commit>
TAFLOW_DIFFERENTIAL_SEED=<seed> uv run pytest -q tests/differential
```

You can also start the workflow by hand with one seed. A red night is a new difference:
treat it as above.
