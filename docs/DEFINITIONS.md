# Definitions of 77 classes

These classes have no counterpart in the libraries that the correctness report
compares with. Their reference there is a formula of this repository or NumPy. Such a
reference can repeat a mistake of the class. So each class was compared with a
definition that somebody else has published.

[`tests/formulas`](../tests/formulas) holds the check of each row. It is written from the
source, works on plain lists, and looks through the whole window again at each bar. It
runs in CI with several parameters, on random walks and on series with equal, flat,
large and missing values. A row says so where a source left a choice open and the
check follows this class.

A number of the correctness report is still a number of this repository. The count of
external references does not change by this page.

## How to read it

| Verdict | Meaning |
|---|---|
| same | The class gives what the source says. |
| variant | The class gives one of several usual definitions. The last column says which, and what the source or others do. |
| wrong | The default of 0.1.2 does not give what its name says. The keyword in the row gives the corrected definition. The default stays until 1.0. |
| no source | No published definition was found. The check follows the docstring. |

A name in brackets, such as [Pine], is a link; [Sources](#sources) lists author, title
and year.

The checks compare the bars before the first missing input. What a class gives after a
NaN stands in [NaN in the input](STREAMING.md#nan-in-the-input).

"The window" is the last `timeperiod` bars. "Still" means that all its values are equal.

## One value at a time

| Class | What it computes | Source | Verdict | What the source leaves open, or does otherwise |
|---|---|---|---|---|
| `MathAbs` | the size of a number | [NumPy absolute] | same | |
| `MathAcosh` | the inverse hyperbolic cosine | [DLMF 4.37], equation 19 | same | NaN below 1 |
| `MathAsinh` | the inverse hyperbolic sine | [DLMF 4.37], equation 16 | same | |
| `MathAtanh` | the inverse hyperbolic tangent | [DLMF 4.37], equation 24 | same | an infinity at 1 and -1, NaN beyond them |
| `MathCbrt` | the real cube root | [NumPy cbrt] | same | |
| `MathCot` | the cotangent, cos x / sin x | [DLMF 4.14], equation 7 | same | an infinity with the sign of the zero at 0 |
| `MathDegrees` | radians to degrees | [NumPy degrees] | same | |
| `MathRadians` | degrees to radians | [NumPy radians] | same | |
| `MathLog1p` | the natural logarithm of 1 + x | [DLMF 4.2] | same | minus infinity at -1, NaN below it |
| `SignedPower` | sign(x) times abs(x) to the power a | [Kakushadze], appendix A.1, `signedpower` | variant | The source writes `x^a`. That loses the sign for an even power, against the name. |

## All values so far

| Class | What it computes | Source | Verdict | What the source leaves open, or does otherwise |
|---|---|---|---|---|
| `CumulativeSum` | the sum of all values | [NumPy cumsum] | same | |
| `CumulativeProduct` | the product of all values | [NumPy cumprod] | same | |
| `CumulativeMaximum` | the largest value | [NumPy accumulate] | same | A NaN gives NaN on its own bar only, as in Polars. NumPy keeps the NaN. |
| `CumulativeMinimum` | the smallest value | [NumPy accumulate] | same | as `CumulativeMaximum` |
| `CumulativeCount` | the number of values, from 1 | [Polars cum_count] | same | The source counts all but nulls. A NaN counts. |
| `Drawdown` | the loss from the highest value, as a fraction of it | [Magdon-Ismail], introduction | variant | The source names the largest loss from a peak and leaves its unit open. The class gives the loss at each bar, 0 or negative. It gives 0 while the peak is 0. |

## Order in a window

| Class | What it computes | Source | Verdict | What the source leaves open, or does otherwise |
|---|---|---|---|---|
| `RollingPercentile` | a percentile of the window | [NumPy percentile], method `linear` | same | NumPy has twelve other methods; this one is its default. |
| `RollingWinsorize` | the last value, held between two quantiles of the window | [SciPy winsorize] | variant | SciPy replaces a number of values at each end by the next value that stays. Here the limits are quantiles between the closest values, and only the last value is given. |
| `RollingRank` | the rank of the last value, divided by the length of the window | [pandas rank] | variant | Equal values take the highest rank: `method="max", pct=True`. The default of pandas is the mean rank. |
| `TimeSeriesRank` | the same as `RollingRank` | [Kakushadze], appendix A.1, `ts_rank` | same | The source says "time-series rank in the past d days". The scale from 1/d to 1 and the rule for equal values are ours. |
| `RollingMode` | the most frequent value of the window | [pandas mode] | variant | pandas gives all values that are equally frequent. The class gives the first one in the window, [Pine] the smallest. |
| `RollingEntropy` | the entropy of the distinct values, -sum p ln p | [Shannon], section 6, theorem 2 | same | The source leaves the base open: the class takes the natural logarithm. Two values are the same only when they are equal. |

## Weighted means

| Class | What it computes | Source | Verdict | What the source leaves open, or does otherwise |
|---|---|---|---|---|
| `DecayLinear` | a mean with the weights d, d - 1, ..., 1 | [Kakushadze], appendix A.1, `decay_linear` | same | |
| `AverageDailyDollarValue` | the mean of price times volume | [Kakushadze], appendix A.2, `adv{d}` | same | The source does not name the price: the class takes the close. |
| `ExponentiallyWeightedSum` | a sum with the weights (1 - alpha)^i | [pandas ewm sum] | same | the weights of `adjust=True`; alpha is 2 / (`timeperiod` + 1) |
| `ExponentiallyWeightedVariance` | the variance with exponential weights | [pandas window], exponentially weighted | variant | `adjust=False` and `bias=True`. The defaults of pandas are the opposite. |
| `ExponentiallyWeightedStandardDeviation` | its square root | [pandas window], exponentially weighted | variant | as the variance |
| `ExponentiallyWeightedCovariance` | the covariance with exponential weights | [pandas ewm cov] | variant | as the variance |
| `ExponentiallyWeightedCorrelation` | the correlation with exponential weights | [pandas window], exponentially weighted | variant | `adjust=False`; 0 while one series is still, where pandas gives NaN |

## Lines through a window

| Class | What it computes | Source | Verdict | What the source leaves open, or does otherwise |
|---|---|---|---|---|
| `HedgeRatio` | the slope of the least-squares line of `y` on `x` | [Robot Wealth]; [NIST least squares] | same | The source fits one line to all prices, the class one to each window. A still `x` gives 0. |
| `SpreadZScore` | the distance of the spread `y - ratio * x` from its mean, in standard deviations | [Robot Wealth] | variant | The source enters a trade at a number of deviations and leaves the window and the divisor open. The class takes one window for the line and the deviation, and the divisor n. A still `y` gives 0. Where the line meets every point, only rounding is left: a number near 1 or -1, or 0. |
| `RollingCoefficientOfDetermination` | the share of the variance of `y` that a line on `x` explains | [NIST R2]; [scikit-learn r2_score] | same | A still `x` or `y` gives 0. scikit-learn gives 1 for a still `y` that is met exactly, unless told otherwise. |
| `OrnsteinUhlenbeckHalfLife` | -ln 2 over the slope of the price change on the price before it | [Robot Wealth] | same | No value when the slope is 0 or above, or the price is still. |
| `RollSpread` | 2 times the root of minus the covariance of a price change with the one before | [Roll], equations 1 and 2 | same | A covariance above 0 has no root: the class gives 0. It takes the covariance of a sample over `timeperiod` pairs, in units of the price. |
| `ProjectionBands` | the middle between the projection bands of one series | [FM Labs], after M. Widner, 1995 | wrong; corrected by `center="bands"` | The default is the mean of the window. Widner's bands move each high and each low of the window along its regression line to the last bar, and take the largest and the smallest. The class has one series and one output, so it cannot give his upper and lower band. |

## Volatility and memory

| Class | What it computes | Source | Verdict | What the source leaves open, or does otherwise |
|---|---|---|---|---|
| `CloseToCloseSigma` | the standard deviation of log returns, in percent for a year of 252 bars | [TTR volatility], `calc="close"` | variant | The class divides by n, the source by n - 1. The source gives a fraction, for 260 bars unless told otherwise. |
| `GarmanKlassYangZhang` | the volatility from candles and gaps, in percent for a year of 252 bars | [TTR volatility], `calc="gk.yz"` | same | The source gives a fraction, for 260 bars unless told otherwise. |
| `FractalDimension` | 2 - H, where H is the slope of the rescaled range on the length | [Norouzzadeh], section 3.1, equations 1 to 7; [Gneiting] for 2 - H | wrong; corrected by `rescaled_range_of="returns"` | The default takes the range of prices. The source takes log returns: a random walk then has 1.5, less a known error of short windows. The source fits many lengths. The class takes two, the window and its halves, and holds H between 0 and 1. A price at or below 0 gives no value. |
| `FracDiff` | the difference of order d, with weights cut off at a size | [mlfinpy differencing], after M. López de Prado, 2018 | same | A weight of exactly the threshold is kept. |

## Equity

| Class | What it computes | Source | Verdict | What the source leaves open, or does otherwise |
|---|---|---|---|---|
| `RollingCalmar` | the mean return of a bar over the largest drawdown of the window | [Magdon-Ismail], introduction | wrong; corrected by `basis="fraction"` | The default takes the mean equity in place of the return. The source takes the return over the whole time. The class takes the mean of the returns of the bars and does not scale it to a year. |
| `RollingRecoveryFactor` | the return of the window over its largest drawdown | [MetaTrader report] | wrong; corrected by `basis="fraction"` | The default divides an amount by a fraction. The source divides the profit by the drawdown, both in money. The class takes both as fractions. |

## Ranges

| Class | What it computes | Source | Verdict | What the source leaves open, or does otherwise |
|---|---|---|---|---|
| `Ichimoku` | the five lines of the cloud | [StockCharts Ichimoku] | variant | Each line stands on the bar whose prices it is made of. The source draws the spans 26 bars ahead and the close 26 bars back. |
| `FibonacciRetracement` | seven levels between the highest and the lowest close of the window | [StockCharts Fibonacci] | variant | The source draws the levels between a peak and a trough that one picks. The class takes the range of the closes and always counts from the top. The source names 23.6, 38.2, 50 and 61.8 %. The class adds 0, 78.6 and 100 %. It has no warm-up. |
| `PremiumDiscount` | the middle of the range of closes, and the side of the close | [LuxAlgo] | variant | The source takes the range since the last swings, and calls the outer 5 % premium and discount. The class takes a window of closes and calls each side so. It has no warm-up. |

## Signals

| Class | What it computes | Source | Verdict | What the source leaves open, or does otherwise |
|---|---|---|---|---|
| `Cross` | 1 on a crossing in either direction | [Pine], `ta.cross` | same | 0 on the first bar |
| `Crossover` | 1 when `left` goes above `right` | [Pine], `ta.crossover` | same | 0 on the first bar |
| `Crossunder` | 1 when `left` goes below `right` | [Pine], `ta.crossunder` | same | 0 on the first bar |
| `Rising` | 1 when the value is above the one `timeperiod` bars back | [pandas-ta], `increasing` with `strict=False` | variant | `ta.rising` of [Pine] asks that it is above each of the values between, too. With `timeperiod` 1 both are the same. |
| `Falling` | 1 when the value is below the one `timeperiod` bars back | [pandas-ta], `decreasing` with `strict=False` | variant | as `Rising`; `ta.falling` of [Pine] |
| `HigherHigh` | 1 when the high is above the high before | none | no source | Texts on trends use the words for swings, not for bars. |
| `LowerLow` | 1 when the low is below the low before | none | no source | as `HigherHigh` |
| `InsideBar` | 1 when the bar lies inside the one before | [AmiBroker Inside] | same | An equal high or low does not count. |
| `OutsideBar` | 1 when the bar reaches beyond the one before at both ends | [StockCharts glossary], outside day | same | An equal high or low does not count. |
| `GapUp` | 1 when the low is above the high before | [AmiBroker GapUp] | same | |
| `GapDown` | 1 when the high is below the low before | [AmiBroker GapDown] | same | |
| `BarsSince` | the bars since a condition was true | [Pine], `ta.barssince` | wrong; corrected by `before_first="nan"` | The default counts from 0 before the first true condition. |
| `ValueWhen` | the value on the last bar where a condition was true | [Pine], `ta.valuewhen` with occurrence 0 | same | |
| `HighestSince` | the highest value since a condition was true | [AmiBroker HighestSince] | wrong; corrected by `before_first="nan"` | The default takes the first bar for a true condition. The source does not say what stands before one; `ta.barssince` of [Pine] has no value there. |
| `LowestSince` | the lowest value since a condition was true | [AmiBroker LowestSince] | wrong; corrected by `before_first="nan"` | as `HighestSince` |
| `Lag` | the value `timeperiod` bars back | [pandas shift] | same | |
| `SignalDelay` | the same as `Lag` | [Kakushadze], appendix A.1, `delay` | same | |
| `PositionHold` | the last position that is not 0 | none | no source | 0 before the first one |
| `EntryExit` | 1 from an entry on, -1 from an exit on | none | no source | `Flip` of [AmiBroker Flip] is the nearest: it gives 0 after an exit. An entry and an exit on one bar change nothing. |
| `CumulativeSumControlChart` | 1 or -1 when the sum of the changes in one direction passes a threshold | [mlfinpy filter], after M. López de Prado, 2018 | same | The class takes the changes, the source the prices. The text of the source counts a sum equal to the threshold, its code and the class do not. The control chart of [NIST CUSUM] takes a constant off each change; here it is 0. |

## Sessions

| Class | What it computes | Source | Verdict | What the source leaves open, or does otherwise |
|---|---|---|---|---|
| `SessionExtrema` | the highest high and the lowest low of the session so far | none | no source | The first bar starts a session. |
| `PreviousHighLow` | the high and the low of the session before, and the bars beyond them | [smartmoneyconcepts], `previous_high_low` | variant | The class marks each bar that is beyond a level. The source keeps the mark once a level is broken. |
| `PivotPoints` | the pivot and two levels on each side, from the session before | [StockCharts pivots], standard pivot points | same | The source has other kinds too. |
| `OpeningRange` | the high and the low of the first bars of a session, and the side of the close | [LuxAlgo opening range] | variant | The source takes minutes, the class a number of bars. The source marks the bar of a breakout, the class each bar outside the range. |
| `AnchoredVolumeWeightedAveragePrice` | the mean price by volume since an anchor, with bands | [Pine], `ta.vwap` | same | The source does not write out the deviation. The class weights it by volume too. The price is (high + low + close) / 3, the default of [TradingView VWAP]. |
| `SessionVolumeLevels` | the price with the most volume, and the range that holds a share of it | [TradingView profile] | wrong; corrected by `bin_size` | With the default the bins move with each new low. The source uses the volume of the bars of a lower timeframe, the class puts all volume of a bar at its close. The source stops before the share is passed and goes up on a tie. The class stops once it is reached and goes down. |
| `SmoothedTrendChannel` | the means of the highs and of the lows, which change places when the close leaves them | [technical], `SSLChannels` | same | after the script SSL channel of ErwinBeckers |

## Swings

A swing high is a bar without a higher high within `swing_length` bars on either side. It
is known `swing_length` bars later, and stands on that bar here.

| Class | What it computes | Source | Verdict | What the source leaves open, or does otherwise |
|---|---|---|---|---|
| `SwingHighLow` | the kind and the price of a swing, and the bars since one | [smartmoneyconcepts], `swing_highs_lows` | variant | The source puts a swing on its own bar, which needs later bars, and drops swings until highs and lows alternate. The class drops only a bar that is both. Equal prices count. |
| `Retracements` | how far the close has gone back over the last leg, now and at most | [smartmoneyconcepts], `retracements` | variant | The class takes the close, the source the low or the high of the bar. Two swings of one kind in a row start a new leg. A close beyond the swing gives 0. |
| `EqualHighsLows` | two swings of one kind in a row at nearly one price | [LuxAlgo] | variant | The rule of the distance is that of the source: less than a part of the average true range. The source takes a bar as a swing when only the bars after it are lower. The code was read for both. |
| `OrderBlock` | the candle from which a move starts that breaks the structure | [LuxAlgo] | wrong; corrected by `block="candle"` | The default gives the whole move as the block. The source gives the event when a close passes the level, the class when the next swing is confirmed. [smartmoneyconcepts] has one candle too. The code of both was read. |
| `Liquidity` | swings of one kind near one price, and the bar that reaches it | [smartmoneyconcepts], `liquidity` | variant | "Near" is a part of the price here, a part of the range of the whole series there. The price of a group is its outermost swing. A bar can make one pool and reach another: the level is then that of the pool that is reached. The code was read. |
| `BreakOfStructureChangeOfCharacter` | a structure of four swings, its level, and the close beyond it | [smartmoneyconcepts], `bos_choch` | wrong; corrected by `structure_from="swings"` | The default finds nothing when `swing_length` is above 1. The class names a structure a change of character when it goes against the last one that was broken. The source has a pattern of its own for it. The code was read. |

## Not opened

These would have been closer to the origin, but could not be read. No row rests on them:

- M. Widner, "Projection Bands", Technical Analysis of Stocks & Commodities, July 1995:
  paid. [FM Labs] gives its formula.
- T. W. Young, "Calmar Ratio: A Smoother Tool", Futures, 1991.
- M. B. Garman and M. J. Klass, "On the Estimation of Security Price Volatilities from
  Historical Data", 1980: the server refused it. [TTR volatility] gives the formula.
- M. López de Prado, "Advances in Financial Machine Learning", 2018, chapters 2 and 5: a
  book. The two pages of mlfinpy say that they follow it.
- E. P. Chan, "Algorithmic Trading", 2013: a book. [Robot Wealth] follows it.

## Sources

All were read on 27 December 2026.

| Name | Author, title, year |
|---|---|
| [AmiBroker Inside], [AmiBroker GapUp], [AmiBroker GapDown], [AmiBroker HighestSince], [AmiBroker LowestSince], [AmiBroker Flip] | AmiBroker, AFL Function Reference |
| [DLMF 4.2], [DLMF 4.14], [DLMF 4.37] | NIST, Digital Library of Mathematical Functions, chapter 4 |
| [FM Labs] | FM Labs, Technical Indicator Reference, Projection Bands, 2020; the formula is a picture |
| [Gneiting] | T. Gneiting and M. Schlather, Stochastic models which separate fractal dimension and Hurst effect, 2001 |
| [Kakushadze] | Z. Kakushadze, 101 Formulaic Alphas, 2015 |
| [LuxAlgo] | LuxAlgo, Smart Money Concepts, script on TradingView |
| [LuxAlgo opening range] | LuxAlgo, Opening Range with Breakouts & Targets, 2024 |
| [Magdon-Ismail] | M. Magdon-Ismail and A. Atiya, An Analysis of the Maximum Drawdown Risk Measure, 2004 |
| [MetaTrader report] | MetaQuotes, MetaTrader 5 Help, Testing Report |
| [mlfinpy differencing], [mlfinpy filter] | mlfinpy, documentation, Fractional Differentiated and Filtering |
| [NIST CUSUM], [NIST least squares], [NIST R2] | NIST/SEMATECH, e-Handbook of Statistical Methods, sections 6.3.2.3, 4.4.3.1 and 4.4.4 |
| [Norouzzadeh] | P. Norouzzadeh and G. R. Jafari, Application of Multifractal Measures to Tehran Price Index, 2004 |
| [NumPy absolute], [NumPy accumulate], [NumPy cbrt], [NumPy cumprod], [NumPy cumsum], [NumPy degrees], [NumPy percentile], [NumPy radians] | NumPy, reference manual, 2.5 |
| [pandas ewm cov], [pandas ewm sum], [pandas mode], [pandas rank], [pandas shift], [pandas window] | pandas, API reference and user guide, 3.1 |
| [pandas-ta] | pandas-ta-classic 0.6.52 |
| [Pine] | TradingView, Pine Script reference manual, version 6 |
| [Polars cum_count] | Polars, Python API reference |
| [Robot Wealth] | Robot Wealth, Exploring Mean Reversion and Cointegration, part 2 |
| [Roll] | R. Roll, A Simple Implicit Measure of the Effective Bid-Ask Spread in an Efficient Market, Journal of Finance 39(4), 1984, pages 1127 to 1139 |
| [scikit-learn r2_score] | scikit-learn, API reference |
| [SciPy winsorize] | SciPy, reference manual, 1.18 |
| [Shannon] | C. E. Shannon, A Mathematical Theory of Communication, Bell System Technical Journal 27, 1948 |
| [smartmoneyconcepts] | J. Attridge, smartmoneyconcepts 0.0.27 |
| [StockCharts Fibonacci], [StockCharts glossary], [StockCharts Ichimoku], [StockCharts pivots] | StockCharts, ChartSchool |
| [technical] | freqtrade, technical, `indicators.py` |
| [TradingView profile], [TradingView VWAP] | TradingView, help center |
| [TTR volatility] | J. Ulrich, TTR, manual page `volatility` |

[AmiBroker Flip]: https://www.amibroker.com/guide/afl/flip.html
[AmiBroker GapDown]: https://www.amibroker.com/guide/afl/gapdown.html
[AmiBroker GapUp]: https://www.amibroker.com/guide/afl/gapup.html
[AmiBroker HighestSince]: https://www.amibroker.com/guide/afl/highestsince.html
[AmiBroker Inside]: https://www.amibroker.com/guide/afl/inside.html
[AmiBroker LowestSince]: https://www.amibroker.com/guide/afl/lowestsince.html
[DLMF 4.14]: https://dlmf.nist.gov/4.14
[DLMF 4.2]: https://dlmf.nist.gov/4.2
[DLMF 4.37]: https://dlmf.nist.gov/4.37
[FM Labs]: https://www.fmlabs.com/reference/ProjectionBands.htm
[Gneiting]: https://arxiv.org/abs/physics/0109031
[Kakushadze]: https://arxiv.org/abs/1601.00991
[LuxAlgo]: https://www.tradingview.com/script/CnB3fSph-Smart-Money-Concepts-SMC-LuxAlgo/
[LuxAlgo opening range]: https://www.luxalgo.com/library/indicator/opening-range-with-breakouts-targets/
[Magdon-Ismail]: https://www.cs.rpi.edu/~magdon/ps/journal/drawdown_RISK04.pdf
[MetaTrader report]: https://www.metatrader5.com/en/terminal/help/algotrading/testing_report
[mlfinpy differencing]: https://mlfinpy.readthedocs.io/en/latest/FractionalDifferentiated.html
[mlfinpy filter]: https://mlfinpy.readthedocs.io/en/latest/Filtering.html
[NIST CUSUM]: https://www.itl.nist.gov/div898/handbook/pmc/section3/pmc323.htm
[NIST least squares]: https://www.itl.nist.gov/div898/handbook/pmd/section4/pmd431.htm
[NIST R2]: https://www.itl.nist.gov/div898/handbook/pmd/section4/pmd44.htm
[Norouzzadeh]: https://arxiv.org/abs/physics/0412067
[NumPy absolute]: https://numpy.org/doc/stable/reference/generated/numpy.absolute.html
[NumPy accumulate]: https://numpy.org/doc/stable/reference/generated/numpy.ufunc.accumulate.html
[NumPy cbrt]: https://numpy.org/doc/stable/reference/generated/numpy.cbrt.html
[NumPy cumprod]: https://numpy.org/doc/stable/reference/generated/numpy.cumprod.html
[NumPy cumsum]: https://numpy.org/doc/stable/reference/generated/numpy.cumsum.html
[NumPy degrees]: https://numpy.org/doc/stable/reference/generated/numpy.degrees.html
[NumPy percentile]: https://numpy.org/doc/stable/reference/generated/numpy.percentile.html
[NumPy radians]: https://numpy.org/doc/stable/reference/generated/numpy.radians.html
[pandas ewm cov]: https://pandas.pydata.org/docs/reference/api/pandas.api.typing.ExponentialMovingWindow.cov.html
[pandas ewm sum]: https://pandas.pydata.org/docs/reference/api/pandas.api.typing.ExponentialMovingWindow.sum.html
[pandas mode]: https://pandas.pydata.org/docs/reference/api/pandas.Series.mode.html
[pandas rank]: https://pandas.pydata.org/docs/reference/api/pandas.api.typing.Rolling.rank.html
[pandas shift]: https://pandas.pydata.org/docs/reference/api/pandas.Series.shift.html
[pandas window]: https://pandas.pydata.org/docs/user_guide/window.html
[pandas-ta]: https://github.com/xgboosted/pandas-ta-classic
[Pine]: https://www.tradingview.com/pine-script-reference/v6/
[Polars cum_count]: https://docs.pola.rs/api/python/stable/reference/series/api/polars.Series.cum_count.html
[Robot Wealth]: https://robotwealth.com/exploring-mean-reversion-and-cointegration-part-2/
[Roll]: https://www.bauer.uh.edu/rsusmel/phd/roll1984.pdf
[scikit-learn r2_score]: https://scikit-learn.org/stable/modules/generated/sklearn.metrics.r2_score.html
[SciPy winsorize]: https://docs.scipy.org/doc/scipy/reference/generated/scipy.stats.mstats.winsorize.html
[Shannon]: https://people.math.harvard.edu/~ctm/home/text/others/shannon/entropy/entropy.pdf
[smartmoneyconcepts]: https://github.com/joshyattridge/smart-money-concepts
[StockCharts Fibonacci]: https://chartschool.stockcharts.com/table-of-contents/chart-analysis/chart-annotation-tools/fibonacci-retracements
[StockCharts glossary]: https://chartschool.stockcharts.com/table-of-contents/glossary/glossary-o
[StockCharts Ichimoku]: https://chartschool.stockcharts.com/table-of-contents/technical-indicators-and-overlays/technical-overlays/ichimoku-cloud
[StockCharts pivots]: https://chartschool.stockcharts.com/table-of-contents/technical-indicators-and-overlays/technical-overlays/pivot-points
[technical]: https://github.com/freqtrade/technical/blob/main/technical/indicators/indicators.py
[TradingView profile]: https://www.tradingview.com/support/solutions/43000502040-volume-profile-indicators-basic-concepts/
[TradingView VWAP]: https://www.tradingview.com/support/solutions/43000502018-volume-weighted-average-price-vwap/
[TTR volatility]: https://github.com/joshuaulrich/TTR/blob/master/man/volatility.Rd
