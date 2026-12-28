# Changelog

All notable changes to this repository are recorded here, newest first.
Format: [Keep a Changelog](https://keepachangelog.com/); versions follow semantic versioning.

## [Unreleased]

## [0.2.0] - 2026-12-27

### Added
- `skip_nan=True` on `indicator` of a pipeline keeps NaN away from a state: the node gives NaN for that bar, and numbers once its input and then the state itself have warmed up ([#25](https://github.com/kimnt93/taflow/pull/25)).
- `node[i]` in a pipeline picks one output of a tuple node, such as `BollingerBands` ([#25](https://github.com/kimnt93/taflow/pull/25)).
- A keyword gives the corrected definition of 13 classes: the first eight below ([#26](https://github.com/kimnt93/taflow/pull/26)) and the last five ([#34](https://github.com/kimnt93/taflow/issues/34)). Without it the result stays, and a `FutureWarning` names both values once per call site: the corrected one is the default from 1.0. Code that turns warnings into errors fails until it passes the keyword.
  - `BarsSince(before_first="nan")`: no count before the first true condition. False, False, True, False give NaN, NaN, 0, 1. Today, `"zero"`: 0, 1, 0, 1.
  - `SessionVolumeLevels(bin_size=1.0)`: bins of a fixed width and place, so volume stays at its price. A volume of 1 at 100.5 and then 1,000,000 at 199.5 gives a point of control of 199.5. Today, `None`: 100.979. From 1.0 a `bin_size` is needed.
  - `RollingCalmar(basis="fraction")`: the mean return of a bar over the drawdown, whatever the scale of the equity. Equity 100, 110, 99, 120 with period 4 gives 0.707. Today, `"absolute"`: 1072.5, and 2145 for twice the equity.
  - `RollingRecoveryFactor(basis="fraction")`: the return over the window over the drawdown. The same equity gives 2. Today, `"absolute"`: 200, and 400 for twice the equity.
  - `BreakOfStructureChangeOfCharacter(structure_from="swings")`: a structure is made of swings that alternate, with any number of bars between them. Prices 10, 9, 8, 10, 12, 11, 9, 11, 14, 13, 12 with `swing_length` 2 give a break of structure at 12. Today, `"bars"`: no event, and none for any `swing_length` above 1.
  - `RollingVarianceRatio(ratio_of="horizons")`: the changes of the spread `a - b` over `q` bars against those over one bar. `a` of 0, 1, 0, 1, 0 and `b` of 0, 0, 0, 0, 1 with period 5 and `q` 2 give 0.074. Today, `"series"`: 1.5, the variance of `a` over that of `b`, whatever `q` is.
  - `AverageDrawdown(peak_tolerance="rounding")`: a drawdown ends where the equity is back at its peak, also when rounding keeps it a last digit below. Equity 100, 95, 100, 90, 105 gives 0.075. Today, `"zero"`: 0.1.
  - `ConditionalDrawdownAtRisk(peak_tolerance="rounding")`: the same. That equity with `confidence` 0.5 gives 0.075. Today, `"zero"`: 0.1.
  - `ProjectionBands(center="bands")`: the middle of the projection bands of the series. 101, 102, 103, 104, 105 with period 5 give 105. Today, `"mean"`: 103, the mean of the window.
  - `OrderBlock(block="candle")`: a block is the candle from which the move starts, with its high, low and volume. A candle from 8.3 to 9.2 before a move to 14.2 gives 9.2 and 8.3. Today, `"leg"`: 14.2 and 8.3, the whole move.
  - `FractalDimension(rescaled_range_of="returns")`: the rescaled range of the log returns. A random walk of 4,000 bars has a mean of 1.41. Today, `"prices"`: 1.11, and exactly 1 on 45 % of the bars.
  - `HighestSince(before_first="nan")` and `LowestSince(before_first="nan")`: no value before the first true condition. False, False, True, False with 9, 5, 3, 4 give NaN, NaN, 3, 4 for the highest. Today, `"start"`: 9, 9, 3, 4.
- `ActiveZoneList.advance_flags()` returns a flag for each zone that was active before the bar ([#26](https://github.com/kimnt93/taflow/pull/26)). Zones 10 to 11 and 20 to 21 with price 20.5 give False, True, and `advance()` gives False. `advance()` changes to this result in 1.0 and until then always gives a `FutureWarning`: `advance_flags(...)[:len(zones)]` is its result of today, without a warning.
- `FairValueGap(max_zones=50)` keeps at most 50 open gaps: a new one takes the place of the oldest, which then has no mitigation event. The default stays: no limit ([#26](https://github.com/kimnt93/taflow/pull/26)).
- The same choices in Rust, without a warning: `BarsSince::with_before_first`, `SessionVolumeLevels::with_bin_size`, `RollingCalmar::with_basis`, `RollingRecoveryFactor::with_basis`, `BreakOfStructureChangeOfCharacter::with_structure_from`, `RollingVarianceRatio::with_ratio_of`, `AverageDrawdown::with_peak_tolerance`, `ConditionalDrawdownAtRisk::with_peak_tolerance`, `ActiveZoneList::advance_flags`, `FairValueGap::with_max_zones` and `stream::session_changes` ([#26](https://github.com/kimnt93/taflow/pull/26)); `ProjectionBands::with_center`, `OrderBlock::with_extent`, `FractalDimension::with_rescaled_range_of`, `HighestSince::with_before_first` and `LowestSince::with_before_first` ([#34](https://github.com/kimnt93/taflow/issues/34)).
- [Definitions of 77 classes](docs/DEFINITIONS.md): the published source of each class that no library of the correctness report has, and where the class differs from it ([#34](https://github.com/kimnt93/taflow/issues/34)).
- `keep_history=N` keeps only the newest N outputs of a Python indicator, so the memory for its outputs stops growing on a live feed ([#35](https://github.com/kimnt93/taflow/issues/35)). By default `FairValueGap`, `OrderBlock` and `Liquidity`, and with `bin_size` also `SessionVolumeLevels`, still keep their [zones, levels or bins](docs/STREAMING.md#zone-lists) without a limit. `SimpleMovingAverage(2, keep_history=2)` after 1, 3, 5, 7 gives `compute()` 4, 6, and `len()` 4. The outputs that stay, `value` and every return are those of an object without a limit. Without the keyword every output stays, as before. All 393 indicators take it; `ActiveZoneList`, the metrics and the pipelines store no outputs. [Streaming](docs/STREAMING.md#keep-only-the-newest-outputs) shows how it works.
- Methods and constructors of the Rust crate `taflow` that refuse bad input ([#18](https://github.com/kimnt93/taflow/pull/18)). The old ones stay, are marked `#[deprecated]` and give the same results.
  - `try_extend_slices_into` of `AverageDirectionalIndex`, `AverageDirectionalIndexRating` and `PlusDirectionalIndicator`, and `try_extend_slice_into` of `ParabolicSar` and `ParabolicSarExtended`: slices of different length give `TaError::LengthMismatch`, and nothing has changed. The old methods cut to the shortest slice.
  - `try_new` of `ParabolicSar`, `ParabolicSarExtended`, `OpeningRange` and `SignedPower`: NaN gives `TaError::InvalidParameter`. The old `new` takes it.
- One wheel serves Python 3.10 and every later version. It is tested on 3.10, 3.13, 3.14 and 3.15 ([#14](https://github.com/kimnt93/taflow/pull/14)).
- A wheel for each of these systems, and a source package for all others ([#31](https://github.com/kimnt93/taflow/issues/31)):
  - Linux with glibc 2.28 or later, on x86-64 and ARM64;
  - Linux with musl 1.2 or later, on x86-64;
  - macOS 11 or later on Apple silicon, and macOS 10.12 or later on Intel;
  - Windows on x86-64.
- The wheels, the source package and both crates are files of the [release on GitHub](https://github.com/kimnt93/taflow/releases). [Install and upgrade](INSTALL.md) has the commands for uv, pip and Cargo ([#33](https://github.com/kimnt93/taflow/issues/33)).
- Each release has `taflow.txt`, with the address of the wheel for each system, and `taflow-musl.txt` for Alpine and other Linux systems with musl. One command with `pip install -r` or `uv pip install -r` installs the newest release and later upgrades it ([#41](https://github.com/kimnt93/taflow/issues/41)).
- [A skill for coding agents](skills/taflow/SKILL.md) tells an agent how to use taflow in your project. [The instructions](INSTALL.md#instructions-for-a-coding-agent) let an agent install and upgrade the package and the skill together ([#41](https://github.com/kimnt93/taflow/issues/41)).
- Type checkers read the annotations of the Python package: it carries `py.typed` ([#31](https://github.com/kimnt93/taflow/issues/31)).
- The wheel, the source package and the two crates carry the licence and the README ([#31](https://github.com/kimnt93/taflow/issues/31)).

### Changed
- **Breaking:** Python 3.10 is the lowest version, before 3.9. NumPy 1.21.2 is the lowest, before 1.20. A build from source needs Rust 1.87, and the crates now say so ([#14](https://github.com/kimnt93/taflow/pull/14)).
- **Breaking:** a constructor refuses a size above 16,777,216 (2^24) ([#18](https://github.com/kimnt93/taflow/pull/18)). `SimpleMovingAverage(2**24 + 1)` raises `ValueError: invalid parameter: timeperiod = 16777217 (must be <= 16777216)`. Before, it was accepted, and `2**63` ended in a `PanicException`.
  - Sizes that are made of several windows hold at most 2^27 values in total: `VariablePeriodMovingAverage` with periods from 1 to 16,384 is refused, 1 to 16,383 is accepted. `RollingCointegration` takes at most 11,584 lags and `RollingGrangerCausality` a lag of at most 5,792.
  - `FracDiff` is refused when it needs more than 2^24 weights, such as `d=0.1` with `threshold=1e-9`.
  - `OpeningRange` is refused with `bars` above the limit. Before, a huge number stood for the whole session: pass a number of bars that no session reaches, such as 1,000,000.
- **Breaking:** a constructor refuses NaN in every parameter ([#18](https://github.com/kimnt93/taflow/pull/18)). `BollingerBands(5, deviations_up=math.nan)` raises a `ValueError`. Before, it was accepted, and the upper band was always NaN.
- **Breaking:** a constructor refuses an infinity in `sigma` of `ArnaudLegouxMovingAverage`, `d` of `FracDiff`, `factor` of `SchaffTrendCycle` and `volume_factor` of `TripleExponentialAverage` ([#18](https://github.com/kimnt93/taflow/pull/18)). Before, an infinite `sigma` or `volume_factor` gave only NaN. The parameters that still take an infinity stand in [the Rust guide](docs/RUST.md#limits-of-the-configuration).
- **Breaking:** `KlingerVolumeOscillator.value` is `(oscillator, nan)` until the signal line starts, before `None`. `value is not None` no longer means that there is a signal: check the second number for NaN ([#19](https://github.com/kimnt93/taflow/pull/19)).
- The text of some errors differs, their type does not. `SimpleMovingAverage("x")` says `'str' object cannot be interpreted as an integer`, and the name of the argument stands in a note, which Python 3.10 does not show. Before, the text began with `argument 'timeperiod':` ([#14](https://github.com/kimnt93/taflow/pull/14)).
- `MetricPipeline` of the Rust crate `taflow-metrics` feeds a metric of your own before those of the crate, and only when none of these refuses the input. Before, it fed all in the order in which they were added ([#22](https://github.com/kimnt93/taflow/pull/22)).

### Deprecated
- Parts of the Rust crate `taflow` that no indicator uses. They stay, and the compiler warns ([#29](https://github.com/kimnt93/taflow/pull/29)):
  - `traits::ParamDefault`, `traits::ParamDef`, `traits::IndicatorFlags` and `traits::IndicatorInfo`: nothing replaces them.
  - `common::OhlcvInputs` with `close_only`, `hlc` and `full`: nothing replaces it. The methods of a class take a slice for each input.
  - `common::fill_nan_prefix`: use `slice::fill` on the first `lookback.min(output.len())` elements. `common::validate_length`: use `len > lookback`.
- `SignedPower::new` of the Rust crate: use `SignedPower::try_new`, which refuses NaN ([#29](https://github.com/kimnt93/taflow/pull/29)).

### Fixed
- A NaN in the window of an extremum gives NaN, and numbers come back once it has left the window. Bulk, chunks and `append` agree ([#15](https://github.com/kimnt93/taflow/pull/15)).
  - `RollingMaximum(3)` on 1, NaN, 5, 2, 3, 4 gives NaN, NaN, NaN, NaN, 5, 4. Before, `extend` gave NaN, NaN, 5, 5, 5, 4 and `append` NaN, NaN, 1, NaN, 5, 4.
  - The same holds for `RollingMinimum`, `RollingMinMax`, `RollingMidpoint`, `RollingMidprice`, `RollingMaximumIndex`, `RollingMinimumIndex`, `RollingMinMaxIndex`, `Donchian`, `WilliamsPercentR`, `Aroon` and `AroonOscillator`. Each output counts only the inputs that it reads: the upper band of `Donchian` reads `high`.
  - `StochasticOscillator` and `FastStochasticOscillator` start their averages again after the gap. With the default periods one missing `high` gives NaN on 9 bars, before on none.
  - `StochasticRelativeStrengthIndex` stays NaN after a NaN or an infinity in the input, before 0. Call `reset` to start again.
  - After the warm-up, `value` is NaN for such a window, not `None`. In Rust, the fields of `RollingMinMaxIndex` hold `usize::MAX` there.
- A class gives the same result whichever way it is fed ([#19](https://github.com/kimnt93/taflow/pull/19)):
  - `CandleHammer`, `CandleStickSandwich`, `CandleThreeInside` and `CandleThreeStarsInSouth`: a second chunk no longer forgets a NaN of the first. With one NaN in `high`, `CandleHammer` could give signals in two chunks and none in one.
  - `CandleDoji`, `CandleLongLeggedDoji` and `CandleRickshawman`: the first output of `extend` is that of `append` and TA-Lib, also when the body is exactly on the limit.
  - `RollingValueAtRisk`, `RollingConditionalValueAtRisk`, `RollingKellyCriterion`, `RollingOmegaRatio`, `RollingProfitFactor` and `RollingTreynorRatio`: `value` is `None` for an observation that is not finite. Before, it kept the result of the bar before, while `compute()` had NaN.
  - `RollingLinearRegression`, its `Angle`, `Intercept` and `Slope`, and `RollingTimeSeriesForecast`: an empty chunk keeps `value`, before `None`.
  - `MovingAverage`: `value` is NaN after a NaN on every way. Before, it was `None` after `extend`.
  - `BollingerBands` with the MESA average (`moving_average_type=7`) and a period above 33: all bands start together. With period 40 the middle band starts on bar 39, before on bar 32.
  - The extrema of a window with 0.0 and -0.0 take the newer one: `RollingMaximum(2)` on -1, -0.0, 0.0 ends with 0.0, before -0.0 in `extend`.
- Metrics of `taflow.metrics` take an input whole or not at all, and the rounding of a constant growth no longer counts as a deviation ([#22](https://github.com/kimnt93/taflow/pull/22)):
  - A refused `append`, `extend` or `from_*` leaves a metric as it was. Before, it had taken the values in front of the bad one: `TotalReturn` with returns of 0.01 and 0.02 stays at 0.0302 after a refused `extend([0.03, inf])`, before 0.0611.
  - After a refused first `from_*` you can choose another input. Before, one with a bad value stayed selected.
  - `MetricPipeline`: when a metric of this package refuses an input, no metric has changed. Before, those in front of it had taken the input. A metric that you wrote, also a subclass, can still refuse after others have taken it: see the documentation of the class.
  - An equity or P&L that grows at a constant rate gives no value in these classes, as its returns do. Before, the rounding gave a number.
    - `SharpeRatio`, `DeflatedSharpeRatio` and `ProbabilisticSharpeRatio`: the equity `100 * 1.01 ** np.arange(61)` had a Sharpe ratio of 1.3e15.
    - `Beta` and `Alpha` when the benchmark grows so, `CoefficientOfDetermination` and `TreynorRatio` when either side does, and `InformationRatio` when both do. `Alpha` gave a number only when the benchmark grew or fell by a very large part on each bar.
  - `AnnualizedVolatility` of such an equity or P&L is 0, before for example 1.9e-15. So is `TrackingError` when both sides grow so.
  - The same holds in these ten classes for any deviation that cannot be told from the rounding of the conversion to returns, also when it is real. With a P&L of 1 on a capital of 1e9 for 250 bars, `SharpeRatio` gives no value, before 2.2e8, and `AnnualizedVolatility` 0, before 1.1e-15.
  - Levels that were rounded, such as to cents, and a P&L that loses nearly the whole capital can still give a number.
- These classes give the results of TA-Lib 0.7.1 on edge cases ([#20](https://github.com/kimnt93/taflow/pull/20)):
  - `CandleEngulfing`: one equal end gives 80 or -80, before 100 or -100. Both ends equal give 0, before 100 or -100. The first output is on the third bar, before on the second.
  - `CandleHarami` and `CandleHaramiCross`: one or two equal ends give 80 or -80, before 0.
  - `CandleThreeOutside`: a second candle with an equal end is no engulfing: 0, before 100 or -100. The first output is on the fourth bar, before on the third.
  - `CandleMatchingLow` and `CandleStickSandwich`: a close exactly on the limit for "equal" counts: 100, before 0.
  - `CandleCounterAttack` and `CandleSeparatingLines`: a price exactly on the limit for "equal" counts: 100 or -100, before 0.
  - `CandleIdenticalThreeCrows` and `CandleOnNeck`: a price exactly on the limit for "equal" counts: -100, before 0.
  - `CandleConcealBabySwall`:
    - The shadows and not the body of the fourth candle must cover the third: 100, before 0.
    - A fourth candle that only touches the high or the low of the third gives 0, before 100.
    - A third candle with a very short upper shadow gives 0, before 100.
  - `CandleHikkake`: a setup that is confirmed on bar 4 or 5 is not confirmed again: 0, before 200 or -200.
  - `CandleHikkakeModified`: a setup of the first bars can be confirmed on bars 11 to 13: 200 or -200, before 0.
  - `CandleRiseFallThreeMethods`: only the bodies of the three small candles must reach into the range of the first, and the first of them may close beyond it: 100 or -100, before 0.
  - `CandleThreeBlackCrows`:
    - The candle before must be white: 0, before -100.
    - The first crow may open above the white candle: -100, before 0.
    - A first crow that closes on the high of the white candle gives 0, before -100.
    - A second or third crow that opens on an end of the body before gives 0, before -100.
    - The average range no longer keeps the first bar of the series: -100, before 0, or 0, before -100.
  - `CandleThreeLineStrike`:
    - A fourth candle that only touches an end gives 0, before 100 or -100.
    - An open near the body before is enough: 100 or -100, before 0.
  - `CandleThreeStarsInSouth`: the second candle opens above the first close, and its low is between the first low and the first close: 100, before 0. With a lower low: 0, before 100.
  - `CandleThreeWhiteSoldiers`: the averages for near and far end before their candle: 100, before 0, or 0, before 100.
  - `IntradayMomentumIndex`: a window without any move gives NaN, before 50.
  - `MoneyFlowIndex`: a window with a money flow below 1 gives 0.
    - Without any flow it was 100 before.
    - Prices 1, 2 and 1 with volumes 0, 0.1 and 0.1 and period 2 gave 66.7 before.
  - `MoneyFlowIndex` with prices or volumes below zero: a falling price is a negative flow. Prices -1, -2 and -3 with volume 10 and period 2 give 0, before 100.
  - `UltimateOscillator`: the order of the periods does not matter: periods of 4, 2 and 3 give 69.754, as 2, 3 and 4 do, before 69.492.
  - `UltimateOscillator`: a range counts as zero when it lies between -1e-14 and 1e-14. Before, every range of 0 or less did, and no other.
    - Closes of 0.1, 0.2, 0.4, 0.4 and 0.4 with periods of 2 give 0, before 100.
    - Closes of 95.5, 16.8, 41.5, 158, 158 and 158 with periods of 2 give 100, before 0: the sums keep an error of -1.4e-14.
  - `UltimateOscillator`: the sums of the shorter periods start later, and all three are full at the first output. This shows in a still window, where only a rounding error is left.
    - Closes of 9.1, 25.9 and six times 163.2 with periods of 2, 2 and 3 give 14.286, before 0.
  - `PlusDirectionalIndicator` and `MinusDirectionalIndicator` with period 1: a ratio of 0 to 1, such as 0.6, before 60.
  - `PlusDirectionalIndicator` and `MinusDirectionalIndicator` with any period: a true range below 1e-14 gives 0.
    A close that moves by 1 for 19 bars and then stands still for 600 ends at 0 with period 14, before 66.7.
  - `PlusDirectionalMovement` and `MinusDirectionalMovement` with period 1: NaN on the first bar, before 0.
  - `MovingAverageConvergenceDivergenceExtended` with equal periods and two average types: the fast average minus the slow one, such as 0.083, before -0.083.
- `append` of a pipeline with a missing field raises the same `KeyError`, and no state has taken the bar. Before, some had ([#25](https://github.com/kimnt93/taflow/pull/25)).
- `extend` of a pipeline with a raw tuple output raises a `ValueError` that names the output and says to pick with `node[i]`. Before, the text was "setting an array element with a sequence", and inside the warm-up the output of a class such as `BollingerBands` was an array of NaN ([#25](https://github.com/kimnt93/taflow/pull/25)).
- `SessionFlags` and `session_flags` compare integer ids exactly, also beside a missing id: 10^18, 10^18 + 1 and `None` give True, True, True, before True, False, True ([#26](https://github.com/kimnt93/taflow/pull/26)).
- Three classes and the pipeline no longer give a wrong result ([#27](https://github.com/kimnt93/taflow/issues/27)):
  - `FairValueGap`: the first signal can come on the third bar. Before, the second bar was compared with the first alone: with the bars (open, high, low, close) of 10, 11, 9, 10.5 and 13, 15, 12, 14 it gave 1, 12, 11, now NaN. Later bars change only where that false gap was filled. The other signals stay.
  - `MaximumDrawdownDuration`: a drawdown ends where the equity is back at its peak. Before, the rounding of the returns could keep it open, and two drawdowns became one: the equity 100, 95, 100, 90, 105 gives 2, before 4, also from returns, log returns and P&L and in a `MetricPipeline`. A loss below about 7e-16 of the equity for each return since the peak no longer counts.
  - `extend` of a pipeline: a node gets integers, `datetime64` and `timedelta64` that float64 would round as exact Python integers, as from `append`. The ids 10^18, 10^18 + 1 and 10^18 + 1 are two sessions for a node that compares them, before one. An expression of such columns is exact too, so its last digits can differ. All other columns reach the nodes as before.
  - `SessionFlags` and `session_flags` compare `datetime64` and `timedelta64` exactly, and so integers beside a null in a pyarrow array: two times one nanosecond apart give True, True, before True, False.
- The first value of `RollSpread` counted a price change of 0 that did not happen. It is NaN now, and `value` is `None` on that bar. All later values stay as they were ([#34](https://github.com/kimnt93/taflow/issues/34)). 10, 12, 11, 13, 12, 14 with period 3 give NaN, NaN, NaN, NaN, 3.4641, 3.4641. Before: NaN, NaN, NaN, 3.1623, 3.4641, 3.4641.
- A window in which all prices are equal could give one rounding error over another. Every other window stays as it was ([#34](https://github.com/kimnt93/taflow/issues/34)).
  - Seven bars of 100.79 for `x` and 50.79 for `y` give a `HedgeRatio(7)` of 0, before -0.5. `SpreadZScore` gives 0 where `y` stands still, and takes a ratio of 0 where only `x` does. `RollingCoefficientOfDetermination` gives 0 for both, before 1 now and then.
  - `OrnsteinUhlenbeckHalfLife` gives NaN there, before now and then a number.
  - `GarmanKlassYangZhang` gives 0, before a rounding error or NaN.
- A `timestamp` with a unit means the same instant in every unit ([#42](https://github.com/kimnt93/taflow/issues/42)). Before, `extend` and the pipeline read every date as nanoseconds, so 09:30 on 2 January 2024 in microseconds was a time on 20 January 1970, and session classes gave wrong values without an error. An integer still is a number of Unix nanoseconds. [Data](docs/DATA.md#timestamps) lists what is taken and what is refused.
  - `AverageDailyRange`, `DayOfWeekReturnProfile`, `IntradayVolatilityProfile`, `OvernightGap`, `OvernightIntradayReturn`, `SessionRange`, `SessionVolumeWeightedAveragePrice`, `TimeOfDayReturnProfile` and `VolumeByTimeProfile` take dates of NumPy, pandas, Polars and Arrow in every unit, with or without a time zone. `append` takes a `datetime64`, a `datetime`, a `date` or a pandas `Timestamp`, and `extend` a list of them. Most of these raised an error before.
  - `NaT` or a null among the timestamps raises a `ValueError`. Before, `NaT` in nanoseconds was the year 1677. No other timestamp that gave a right result is refused now.
  - A time outside 1677-09-21 to 2262-04-11 or with a part below a nanosecond raises a `ValueError`, and the object stays as it was.
  - `extend` of a pipeline gives the nanoseconds to the input `timestamp` of these classes. An expression, an output, a function or a state of your own still gets the count in the unit of the column. If you convert the column in an expression, such as `time * 1000`, the result stays.
  - `AdaptInput` gives a column of dates as nanoseconds in every unit, before as a count in the unit of the column. For a column in nanoseconds nothing changes.
  - `SessionFlags` and `session_flags` take equal times in different units in one list as one session.
  - `AverageDailyRange` and `SessionVolumeWeightedAveragePrice` no longer split a day at the ends of the range of 64 bits when there is an offset.
- The descriptions of `Retracements` and `SwingHighLow` name their outputs in the right order. Those of the candle classes and `HilbertTransformTrendMode` say that the output is `int32`, with 0 during the warm-up. Before, they promised NaN ([#34](https://github.com/kimnt93/taflow/issues/34)).
