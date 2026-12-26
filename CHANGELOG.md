# Changelog

All notable changes to this repository are recorded here, newest first.
Format: [Keep a Changelog](https://keepachangelog.com/); versions follow semantic versioning.

## [Unreleased]

### Added
- `skip_nan=True` on `indicator` of a pipeline keeps NaN away from a state: the node gives NaN for that bar, and numbers once its input and then the state itself have warmed up ([#25](https://github.com/kimnt93/taflow/pull/25)).
- `node[i]` in a pipeline picks one output of a tuple node, such as `BollingerBands` ([#25](https://github.com/kimnt93/taflow/pull/25)).

### Changed
- `MetricPipeline` of the Rust crate `taflow-metrics` feeds a metric of your own before those of the crate, and only when none of these refuses the input. Before, it fed all in the order in which they were added ([#22](https://github.com/kimnt93/taflow/pull/22)).

### Fixed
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
