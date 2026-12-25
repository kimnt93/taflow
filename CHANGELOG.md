# Changelog

All notable changes to this repository are recorded here, newest first.
Format: [Keep a Changelog](https://keepachangelog.com/); versions follow semantic versioning.

## [Unreleased]

### Fixed
- These classes give the results of TA-Lib 0.7.1 on edge cases ([#20](https://github.com/kimnt93/taflow/pull/20)):
  - `CandleEngulfing`: one equal end gives 80 or -80, before 100 or -100. Both ends equal give 0, before 100 or -100. The first output is on the third bar, before on the second.
  - `CandleHarami` and `CandleHaramiCross`: one or two equal ends give 80 or -80, before 0.
  - `CandleThreeOutside`: a second candle with an equal end is no engulfing: 0, before 100 or -100. The first output is on the fourth bar, before on the third.
  - `CandleCounterAttack`, `CandleMatchingLow` and `CandleStickSandwich`: a close exactly on the limit for "equal" counts: 100, before 0.
  - `CandleIdenticalThreeCrows`, `CandleOnNeck` and `CandleSeparatingLines`: a price exactly on the limit for "equal" or "near" counts, such as -100, before 0.
  - `CandleConcealBabySwall`: the shadows and not the body of the fourth candle must cover the third: 100, before 0. The third candle needs more than a very short upper shadow.
  - `CandleHikkake`: a setup that is confirmed on bar 4 or 5 is not confirmed again: 0, before -200.
  - `CandleHikkakeModified`: a setup of the first bars can be confirmed on bars 11 to 13: 200, before 0.
  - `CandleRiseFallThreeMethods`: only the bodies of the three small candles must reach into the range of the first, and the first of them may close beyond it: 100 or -100, before 0.
  - `CandleThreeBlackCrows`: the candle before must be white: 0, before -100. The first crow may open above it: -100, before 0. The average range no longer keeps the first bar of the series: -100, before 0.
  - `CandleThreeLineStrike`: a fourth candle that only touches an end gives 0, before -100. An open near the body before is enough: 100, before 0.
  - `CandleThreeStarsInSouth`: the second candle opens above the first close, and its low is between the first low and the first close: 100, before 0. With a lower low: 0, before 100.
  - `CandleThreeWhiteSoldiers`: the averages for near and far end before their candle: 100, before 0.
  - `CandleStickSandwich` and `CandleThreeStarsInSouth`: a series in chunks gives the same signals as at once, also after a NaN or a huge price.
  - `IntradayMomentumIndex`: a window without any move gives NaN, before 50.
  - `MoneyFlowIndex`: a window with a money flow below 1 gives 0, before 100 without any flow.
  - `UltimateOscillator`: the order of the periods does not matter: periods of 4, 2 and 3 give 69.754, as 2, 3 and 4 do, before 69.492.
  - `PlusDirectionalIndicator` and `MinusDirectionalIndicator` with period 1: a ratio of 0 to 1, such as 0.6, before 60.
  - `PlusDirectionalMovement` and `MinusDirectionalMovement` with period 1: NaN on the first bar, before 0.
  - `MovingAverageConvergenceDivergenceExtended` with equal periods and two average types: the fast average minus the slow one, such as 0.083, before -0.083.
