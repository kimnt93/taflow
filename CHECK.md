# CHECK.md — AI implementation review gates

This file is the review contract for taflow. An implementing agent works
through the checklists in `plans/`; a reviewing AI (or the implementer,
before checking any box) walks EVERY gate below for each function. The
checklists in `plans/` are updated continuously — always re-read them and
this file before reviewing. A checklist box may only be `[x]` when every
gate here passes.

---

## 0. Registry-driven public-interface verification

Every canonical lifecycle class is discovered by the shared registry in
[`scripts/verification/registry.py`](scripts/verification/registry.py).
TA-Lib mappings come from this file's master table; explicit Wickra fallback
mappings live beside them. Run the complete correctness and lifecycle pass with:

```bash
uv run python scripts/verification/correctness.py
```

The authoritative aggregate is [`verify/CORRECTNESS.md`](verify/CORRECTNESS.md),
with one JSON evidence file per class below `verify/evidence/correctness/`.
`NO_EXTERNAL_ORACLE` is explicit and is never promoted to numerical parity.


## 1. Module contract

Two public surfaces, ONE implementation:

- **`taflow`** — our style. Descriptive CamelCase indicator classes, persistent state
  objects with continue-update compute:
  `append(...) / extend(...) / value / compute() / reset()`.
- TAFlow has no `taflow.talib` compatibility package. The canonical API is
  native-backed CamelCase classes directly under `taflow`.
- **`taflow.executions`** — explicitly named execution graph and adapter
  helpers (`TAPipeline`, `TAExpr`, `AdaptInput`, `AdaptOutput`, …). These are
  not indicator exports from the root namespace.
- **`taflow.op`** — short execution namespace, re-exporting the graph,
  pipeline, adapter, and conversion helpers from `taflow.executions`.

Rules:

- A numerical kernel exists exactly once, in Rust
  (`crates/taflow-core`). Both surfaces bind the same kernel — never a
  second implementation, never Python math.
- Functions with no TA-Lib counterpart (SMC, rolling_median, …) exist only
  in `taflow` and never get a fake uppercase alias.
- Canonical interface names are descriptive CamelCase words, not TA-Lib
  acronyms.
- Every Python stateful indicator constructor accepts configuration
  parameters only and creates an empty state. Input series (for example
  `high`, `low`, `close`, and `volume`) are never constructor parameters:
  `extend` takes the histories, and `append` one scalar for each series, with
  the same names and order.
- Public Python and Rust names match their canonical descriptive spelling;
  candle-pattern interfaces use `Candle...`/`candle_...`. Each public
  function has a multi-line docstring or Rust documentation comment that
  describes inputs, parameters, and return values.
- Python must remain an adapter only: every numerical operation behind a
  public indicator must be implemented by a Rust kernel in
  `crates/taflow-core` and exposed through the native binding. Pure-Python
  numerical implementations are review failures until ported.

## 2. Grouping and rename map

### Groups

| Group | Contents | taflow naming |
|---|---|---|
| `rolling` | rolling-window math/statistics (from TA-Lib Math Operators + Statistic families and the operator checklist) | **mandatory `rolling_` prefix** |
| `ma` | moving averages: sma, ema, wma, dema, tema, trima, kama, t3, mama, hull_moving_average, zero_lag_exponential_moving_average, arnaud_legoux_moving_average, volume_weighted_moving_average, jma, vidya, mcginley | indicator names (trader vocabulary), lowercase |
| `momentum` | rsi, macd, stoch, adx, cci, willr, true_strength_index, fisher, … | lowercase indicator names |
| `volatility` | atr, natr, true_range, keltner, donchian, ulcer_index, chaikin_volatility + `rv` estimators (parkinson, garman_klass, rogers_satchell, yang_zhang) | lowercase |
| `volume` | ad, adosc, obv, chaikin_money_flow, force_index, eom, kvo, volume_price_trend, negative_volume_index, positive_volume_index, rolling_vwap | lowercase |
| `price` | avg_price, median_price, typical_price, weighted_close | lowercase descriptive |
| `math` | pointwise transforms (acos … tanh) — NOT rolling, no prefix | lowercase |
| `pattern` | 61 candle patterns | `candle_` prefix: `candle_doji`, `candle_engulfing`, … |
| `cycle` | Hilbert family | `ht_` prefix |
| `smc` | fair_value_gap, swing_highs_lows, break_of_structure_change_of_character, order_block, liquidity, … | per recommend checklist P1 |
| `session` | anchored_vwap, pivot_points, opening_range, session volume levels | lowercase |
| `quant` | kalman_hedge_ratio, ornstein_uhlenbeck_half_life, spread_zscore, cumulative_sum_control_chart, frac_diff, amihud, roll_spread | lowercase |
| `ops` | time_series_rank, signed_power, lag, crossover helpers | lowercase |

### Rolling rename rule (the important one)

Rolling-window TA functions use descriptive CamelCase classes in `taflow`;
the un-prefixed name does NOT exist (it would shadow Python builtins).

| taflow (canonical) | TA function |
|---|---|
| `RollingMinimum` | `MIN` |
| `RollingMaximum` | `MAX` |
| `RollingSum` | `SUM` |
| `RollingMinimumIndex` | `MININDEX` |
| `RollingMaximumIndex` | `MAXINDEX` |
| `RollingMinMax` | `MINMAX` |
| `RollingMinMaxIndex` | `MINMAXINDEX` |
| `RollingMidpoint` | `MIDPOINT` |
| `RollingStandardDeviation` | `STDDEV` |
| `RollingVariance` | `VAR` |
| `rolling_avgdev` | `AVGDEV` |
| `rolling_correlation` | `CORREL` |
| `rolling_beta` | `BETA` |
| `rolling_linear_regression` (+ `_slope`, `_intercept`, `_angle`, `rolling_time_series_forecast`) | `LINEARREG` (+ variants, `TSF`) |
| `rolling_median`, `rolling_quantile`, `rolling_rank`, `rolling_zscore`, `rolling_skew`, `rolling_kurtosis`, `rolling_covariance`, … | — (no TA-Lib counterpart) |

Moving averages keep their indicator names (`sma`, not `rolling_mean`) —
they are named indicators, and `SMA`/`EMA`/… remain the talib aliases.

### Duplicate consolidations (found reviewing the plans checklists)

- `swing_high` / `swing_low` (operator checklist, pattern section) and the
  P0 causal swing state (recommend checklist) are the SAME function —
  implement once in `smc`/P0, re-export under `ops` naming if wanted.
- Rolling `VWAP` (operator checklist, volume) vs anchored/session VWAP
  (recommend P4) are two distinct functions in one family: `rolling_vwap`
  and `anchored_vwap`. Never a bare `vwap` (ambiguous).
- Extended MAs are one group: HMA/VWMA/ZLEMA/ALMA (operator checklist) +
  JMA/VIDYA/McGinley (recommend P2) all live in `ma`.
- `hedge_ratio` (rolling OLS, operator checklist) vs `kalman_hedge_ratio`
  (recommend P7) are different estimators — both in `quant`, distinct
  names, docstrings cross-referencing each other.
- Price-transform descriptive names (`typical_price` ↔ `TYPPRICE`, etc.)
  follow the same one-kernel/two-surfaces rule as rolling ops.

The canonical interface also expands common operator abbreviations: cumulative
operators use `CumulativeSum`, `CumulativeProduct`, `CumulativeMaximum`, and
`CumulativeMinimum`; the control-chart accumulator is
`CumulativeSumControlChart`; and structure/rolling names use
`BreakOfStructureChangeOfCharacter`, `RollingInterquartileRange`, and
`RollingZScore`. These canonical names are the only public indicator names.

## 2.5 Master function table (live status)

One row per function: canonical Rust/Python name and TA function (`_` = no
TA counterpart — taflow-only). `[x]` means the persistent Rust state and
Python adapter exist; it does NOT yet certify the §3 gates. The implementing agent updates this table
as functions land; regenerate statuses any time by running the checks in
§5.

### TA-Lib inventory

| Done | implement function rs | implement function py | implement talib |
|---|---|---|---|
| [x] | acceleration_bands | acceleration_bands | ACCBANDS |
| [x] | bollinger_bands | bollinger_bands | BBANDS |
| [x] | double_exponential_moving_average | double_exponential_moving_average | DEMA |
| [x] | exponential_moving_average | exponential_moving_average | EMA |
| [x] | hilbert_transform_trendline | hilbert_transform_trendline | HT_TRENDLINE |
| [x] | kaufman_adaptive_moving_average | kaufman_adaptive_moving_average | KAMA |
| [x] | moving_average | moving_average | MA |
| [x] | mesa_adaptive_moving_average | mesa_adaptive_moving_average | MAMA |
| [x] | variable_period_moving_average | variable_period_moving_average | MAVP |
| [x] | rolling_midpoint | rolling_midpoint | MIDPOINT |
| [x] | rolling_midprice | rolling_midprice | MIDPRICE |
| [x] | parabolic_sar | parabolic_sar | SAR |
| [x] | parabolic_sar_extended | parabolic_sar_extended | SAREXT |
| [x] | simple_moving_average | simple_moving_average | SMA |
| [x] | triple_exponential_average | triple_exponential_average | T3 |
| [x] | triple_exponential_moving_average | triple_exponential_moving_average | TEMA |
| [x] | triangular_moving_average | triangular_moving_average | TRIMA |
| [x] | weighted_moving_average | weighted_moving_average | WMA |
| [x] | average_true_range | average_true_range | ATR |
| [x] | normalized_average_true_range | normalized_average_true_range | NATR |
| [x] | true_range | true_range | TRANGE |
| [x] | rolling_avgdev | rolling_avgdev | AVGDEV |
| [x] | rolling_beta | rolling_beta | BETA |
| [x] | rolling_correlation | rolling_correlation | CORREL |
| [x] | rolling_linear_regression | rolling_linear_regression | LINEARREG |
| [x] | rolling_linear_regression_angle | rolling_linear_regression_angle | LINEARREG_ANGLE |
| [x] | rolling_linear_regression_intercept | rolling_linear_regression_intercept | LINEARREG_INTERCEPT |
| [x] | rolling_linear_regression_slope | rolling_linear_regression_slope | LINEARREG_SLOPE |
| [x] | rolling_std | rolling_std | STDDEV |
| [x] | rolling_time_series_forecast | rolling_time_series_forecast | TSF |
| [x] | rolling_var | rolling_var | VAR |
| [x] | average_directional_index | average_directional_index | ADX |
| [x] | average_directional_index_rating | average_directional_index_rating | ADXR |
| [x] | absolute_price_oscillator | absolute_price_oscillator | APO |
| [x] | aroon | aroon | AROON |
| [x] | aroon_oscillator | aroon_oscillator | AROONOSC |
| [x] | balance_of_power | balance_of_power | BOP |
| [x] | commodity_channel_index | commodity_channel_index | CCI |
| [x] | chande_momentum_oscillator | chande_momentum_oscillator | CMO |
| [x] | directional_movement_index | directional_movement_index | DX |
| [x] | intraday_momentum_index | intraday_momentum_index | IMI |
| [x] | moving_average_convergence_divergence | moving_average_convergence_divergence | MACD |
| [x] | moving_average_convergence_divergence_extended | moving_average_convergence_divergence_extended | MACDEXT |
| [x] | moving_average_convergence_divergence_fixed | moving_average_convergence_divergence_fixed | MACDFIX |
| [x] | money_flow_index | money_flow_index | MFI |
| [x] | minus_directional_indicator | minus_directional_indicator | MINUS_DI |
| [x] | minus_directional_movement | minus_directional_movement | MINUS_DM |
| [x] | momentum | momentum | MOM |
| [x] | plus_directional_indicator | plus_directional_indicator | PLUS_DI |
| [x] | plus_directional_movement | plus_directional_movement | PLUS_DM |
| [x] | percentage_price_oscillator | percentage_price_oscillator | PPO |
| [x] | rate_of_change | rate_of_change | ROC |
| [x] | rate_of_change_percent | rate_of_change_percent | ROCP |
| [x] | rate_of_change_ratio | rate_of_change_ratio | ROCR |
| [x] | rate_of_change_ratio_percent | rate_of_change_ratio_percent | ROCR100 |
| [x] | relative_strength_index | relative_strength_index | RSI |
| [x] | stochastic_oscillator | stochastic_oscillator | STOCH |
| [x] | fast_stochastic_oscillator | fast_stochastic_oscillator | STOCHF |
| [x] | stochastic_relative_strength_index | stochastic_relative_strength_index | STOCHRSI |
| [x] | triple_exponential_rate_of_change | triple_exponential_rate_of_change | TRIX |
| [x] | ultimate_oscillator | ultimate_oscillator | ULTOSC |
| [x] | williams_percent_r | williams_percent_r | WILLR |
| [x] | math_add | math_add | ADD |
| [x] | math_divide | math_divide | DIV |
| [x] | rolling_maximum | rolling_maximum | MAX |
| [x] | rolling_maximum_index | rolling_maximum_index | MAXINDEX |
| [x] | rolling_minimum | rolling_minimum | MIN |
| [x] | rolling_minimum_index | rolling_minimum_index | MININDEX |
| [x] | rolling_min_max | rolling_min_max | MINMAX |
| [x] | rolling_min_max_index | rolling_min_max_index | MINMAXINDEX |
| [x] | math_multiply | math_multiply | MULT |
| [x] | math_subtract | math_subtract | SUB |
| [x] | rolling_sum | rolling_sum | SUM |
| [x] | avg_price | avg_price | AVGPRICE |
| [x] | median_price | median_price | MEDPRICE |
| [x] | typical_price | typical_price | TYPPRICE |
| [x] | weighted_close | weighted_close | WCLPRICE |
| [x] | hilbert_transform_dominant_cycle_period | hilbert_transform_dominant_cycle_period | HT_DCPERIOD |
| [x] | hilbert_transform_dominant_cycle_phase | hilbert_transform_dominant_cycle_phase | HT_DCPHASE |
| [x] | hilbert_transform_phasor | hilbert_transform_phasor | HT_PHASOR |
| [x] | hilbert_transform_sine_wave | hilbert_transform_sine_wave | HT_SINE |
| [x] | hilbert_transform_trend_mode | hilbert_transform_trend_mode | HT_TRENDMODE |
| [x] | candle_two_crows | candle_two_crows | CDL2CROWS |
| [x] | candle_three_black_crows | candle_three_black_crows | CDL3BLACKCROWS |
| [x] | candle_three_inside | candle_three_inside | CDL3INSIDE |
| [x] | candle_three_line_strike | candle_three_line_strike | CDL3LINESTRIKE |
| [x] | candle_three_outside | candle_three_outside | CDL3OUTSIDE |
| [x] | candle_three_stars_in_south | candle_three_stars_in_south | CDL3STARSINSOUTH |
| [x] | candle_three_white_soldiers | candle_three_white_soldiers | CDL3WHITESOLDIERS |
| [x] | candle_abandoned_baby | candle_abandoned_baby | CDLABANDONEDBABY |
| [x] | candle_advance_block | candle_advance_block | CDLADVANCEBLOCK |
| [x] | candle_belt_hold | candle_belt_hold | CDLBELTHOLD |
| [x] | candle_breakaway | candle_breakaway | CDLBREAKAWAY |
| [x] | candle_closing_marubozu | candle_closing_marubozu | CDLCLOSINGMARUBOZU |
| [x] | candle_conceal_baby_swall | candle_conceal_baby_swall | CDLCONCEALBABYSWALL |
| [x] | candle_counterattack | candle_counterattack | CDLCOUNTERATTACK |
| [x] | candle_dark_cloud_cover | candle_dark_cloud_cover | CDLDARKCLOUDCOVER |
| [x] | candle_doji | candle_doji | CDLDOJI |
| [x] | candle_doji_star | candle_doji_star | CDLDOJISTAR |
| [x] | candle_dragonfly_doji | candle_dragonfly_doji | CDLDRAGONFLYDOJI |
| [x] | candle_engulfing | candle_engulfing | CDLENGULFING |
| [x] | candle_evening_doji_star | candle_evening_doji_star | CDLEVENINGDOJISTAR |
| [x] | candle_evening_star | candle_evening_star | CDLEVENINGSTAR |
| [x] | candle_gap_side_side_white | candle_gap_side_side_white | CDLGAPSIDESIDEWHITE |
| [x] | candle_gravestone_doji | candle_gravestone_doji | CDLGRAVESTONEDOJI |
| [x] | candle_hammer | candle_hammer | CDLHAMMER |
| [x] | candle_hanging_man | candle_hanging_man | CDLHANGINGMAN |
| [x] | candle_harami | candle_harami | CDLHARAMI |
| [x] | candle_harami_cross | candle_harami_cross | CDLHARAMICROSS |
| [x] | candle_high_wave | candle_high_wave | CDLHIGHWAVE |
| [x] | candle_hikkake | candle_hikkake | CDLHIKKAKE |
| [x] | candle_hikkake_modified | candle_hikkake_modified | CDLHIKKAKEMOD |
| [x] | candle_homing_pigeon | candle_homing_pigeon | CDLHOMINGPIGEON |
| [x] | candle_identical_three_crows | candle_identical_three_crows | CDLIDENTICAL3CROWS |
| [x] | candle_in_neck | candle_in_neck | CDLINNECK |
| [x] | candle_inverted_hammer | candle_inverted_hammer | CDLINVERTEDHAMMER |
| [x] | candle_kicking | candle_kicking | CDLKICKING |
| [x] | candle_kicking_by_length | candle_kicking_by_length | CDLKICKINGBYLENGTH |
| [x] | candle_ladder_bottom | candle_ladder_bottom | CDLLADDERBOTTOM |
| [x] | candle_long_legged_doji | candle_long_legged_doji | CDLLONGLEGGEDDOJI |
| [x] | candle_long_line | candle_long_line | CDLLONGLINE |
| [x] | candle_marubozu | candle_marubozu | CDLMARUBOZU |
| [x] | candle_matching_low | candle_matching_low | CDLMATCHINGLOW |
| [x] | candle_mat_hold | candle_mat_hold | CDLMATHOLD |
| [x] | candle_morning_doji_star | candle_morning_doji_star | CDLMORNINGDOJISTAR |
| [x] | candle_morning_star | candle_morning_star | CDLMORNINGSTAR |
| [x] | candle_on_neck | candle_on_neck | CDLONNECK |
| [x] | candle_piercing | candle_piercing | CDLPIERCING |
| [x] | candle_rickshawman | candle_rickshawman | CDLRICKSHAWMAN |
| [x] | candle_rise_fall_three_methods | candle_rise_fall_three_methods | CDLRISEFALL3METHODS |
| [x] | candle_separating_lines | candle_separating_lines | CDLSEPARATINGLINES |
| [x] | candle_shooting_star | candle_shooting_star | CDLSHOOTINGSTAR |
| [x] | candle_short_line | candle_short_line | CDLSHORTLINE |
| [x] | candle_spinningtop | candle_spinningtop | CDLSPINNINGTOP |
| [x] | candle_stalled_pattern | candle_stalled_pattern | CDLSTALLEDPATTERN |
| [x] | candle_stick_sandwich | candle_stick_sandwich | CDLSTICKSANDWICH |
| [x] | candle_takuri | candle_takuri | CDLTAKURI |
| [x] | candle_tasuki_gap | candle_tasuki_gap | CDLTASUKIGAP |
| [x] | candle_thrusting | candle_thrusting | CDLTHRUSTING |
| [x] | candle_tri_star | candle_tri_star | CDLTRISTAR |
| [x] | candle_unique_three_river | candle_unique_three_river | CDLUNIQUE3RIVER |
| [x] | candle_upside_gap_two_crows | candle_upside_gap_two_crows | CDLUPSIDEGAP2CROWS |
| [x] | candle_up_down_side_gap_three_methods | candle_up_down_side_gap_three_methods | CDLXSIDEGAP3METHODS |
| [x] | accumulation_distribution | accumulation_distribution | AD |
| [x] | accumulation_distribution_oscillator | accumulation_distribution_oscillator | ADOSC |
| [x] | on_balance_volume | on_balance_volume | OBV |
| [x] | acos | acos | ACOS |
| [x] | asin | asin | ASIN |
| [x] | atan | atan | ATAN |
| [x] | ceil | ceil | CEIL |
| [x] | cos | cos | COS |
| [x] | cosh | cosh | COSH |
| [x] | exp | exp | EXP |
| [x] | floor | floor | FLOOR |
| [x] | ln | ln | LN |
| [x] | log10 | log10 | LOG10 |
| [x] | sin | sin | SIN |
| [x] | sinh | sinh | SINH |
| [x] | sqrt | sqrt | SQRT |
| [x] | tan | tan | TAN |
| [x] | tanh | tanh | TANH |

### taflow-only inventory (no TA-Lib counterpart)

| Done | implement function rs | implement function py | implement talib |
|---|---|---|---|
| [x] | lag | lag | _ |
| [x] | log_return | log_return | _ |
| [x] | cumulative_sum | cumulative_sum | _ |
| [x] | cumulative_product | cumulative_product | _ |
| [x] | rolling_median | rolling_median | _ |
| [x] | rolling_mode | rolling_mode | _ |
| [x] | rolling_quantile | rolling_quantile | _ |
| [x] | rolling_rank | rolling_rank | _ |
| [x] | rolling_zscore | rolling_zscore | _ |
| [x] | rolling_skew | rolling_skew | _ |
| [x] | rolling_kurtosis | rolling_kurtosis | _ |
| [x] | rolling_covariance | rolling_covariance | _ |
| [x] | rolling_winsorize | rolling_winsorize | _ |
| [x] | ewm_var | ewm_var | _ |
| [x] | ewm_std | ewm_std | _ |
| [x] | ewm_cov | ewm_cov | _ |
| [x] | ewm_corr | ewm_corr | _ |
| [x] | drawdown | drawdown | _ |
| [x] | cumulative_maximum | cumulative_maximum | _ |
| [x] | cumulative_minimum | cumulative_minimum | _ |
| [x] | rolling_sharpe | rolling_sharpe | _ |
| [x] | rolling_sortino | rolling_sortino | _ |
| [x] | rolling_calmar | rolling_calmar | _ |
| [x] | rolling_maximum_drawdown | rolling_maximum_drawdown | _ |
| [ ] | rolling_omega_ratio | rolling_omega_ratio | _ |
| [ ] | rolling_value_at_risk | rolling_value_at_risk | _ |
| [ ] | rolling_conditional_value_at_risk | rolling_conditional_value_at_risk | _ |
| [ ] | rolling_profit_factor | rolling_profit_factor | _ |
| [ ] | rolling_kelly_criterion | rolling_kelly_criterion | _ |
| [ ] | rolling_recovery_factor | rolling_recovery_factor | _ |
| [ ] | rolling_treynor_ratio | rolling_treynor_ratio | _ |
| [ ] | volume_oscillator | volume_oscillator | _ |
| [ ] | volume_zone_oscillator | volume_zone_oscillator | _ |
| [ ] | demand_index | demand_index | _ |
| [ ] | volume_relative_strength_index | volume_relative_strength_index | _ |
| [ ] | rolling_average_drawdown | rolling_average_drawdown | _ |
| [ ] | rolling_drawdown_duration | rolling_drawdown_duration | _ |
| [ ] | rolling_gain_loss_ratio | rolling_gain_loss_ratio | _ |
| [ ] | rolling_pain_index | rolling_pain_index | _ |
| [ ] | rolling_variance_ratio | rolling_variance_ratio | _ |
| [ ] | rolling_spearman_correlation | rolling_spearman_correlation | _ |
| [ ] | rolling_kendall_rank_correlation | rolling_kendall_rank_correlation | _ |
| [ ] | rolling_cointegration | rolling_cointegration | _ |
| [ ] | rolling_granger_causality | rolling_granger_causality | _ |
| [ ] | rolling_lead_lag_cross_correlation | rolling_lead_lag_cross_correlation | _ |
| [ ] | rolling_pairwise_beta | rolling_pairwise_beta | _ |
| [ ] | rolling_beta_neutral_spread | rolling_beta_neutral_spread | _ |
| [ ] | rolling_median_absolute_deviation | rolling_median_absolute_deviation | _ |
| [ ] | rolling_standard_error | rolling_standard_error | _ |
| [ ] | rolling_coefficient_of_determination | rolling_coefficient_of_determination | _ |
| [ ] | volume_weighted_moving_average_convergence_divergence | volume_weighted_moving_average_convergence_divergence | _ |
| [ ] | better_volume | better_volume | _ |
| [ ] | intraday_intensity | intraday_intensity | _ |
| [ ] | trade_volume_index | trade_volume_index | _ |
| [ ] | twiggs_money_flow | twiggs_money_flow | _ |
| [ ] | williams_accumulation_distribution | williams_accumulation_distribution | _ |
| [ ] | market_facilitation_index | market_facilitation_index | _ |
| [ ] | time_segmented_volume | time_segmented_volume | _ |
| [ ] | moving_average_envelope | moving_average_envelope | _ |
| [ ] | average_true_range_bands | average_true_range_bands | _ |
| [ ] | linear_regression_channel | linear_regression_channel | _ |
| [ ] | standard_error_bands | standard_error_bands | _ |
| [ ] | double_bollinger_bands | double_bollinger_bands | _ |
| [ ] | projection_bands | projection_bands | _ |
| [ ] | hurst_channel | hurst_channel | _ |
| [ ] | super_smoother | super_smoother | _ |
| [ ] | inverse_fisher_transform | inverse_fisher_transform | _ |
| [ ] | decycler | decycler | _ |
| [ ] | decycler_oscillator | decycler_oscillator | _ |
| [ ] | roofing_filter | roofing_filter | _ |
| [ ] | center_of_gravity | center_of_gravity | _ |
| [ ] | instantaneous_trendline | instantaneous_trendline | _ |
| [ ] | adaptive_cycle | adaptive_cycle | _ |
| [ ] | ehlers_stochastic | ehlers_stochastic | _ |
| [ ] | hilbert_dominant_cycle | hilbert_dominant_cycle | _ |
| [ ] | empirical_mode_decomposition | empirical_mode_decomposition | _ |
| [ ] | zig_zag | zig_zag | _ |
| [ ] | session_volume_weighted_average_price | session_volume_weighted_average_price | _ |
| [ ] | session_range | session_range | _ |
| [ ] | overnight_gap | overnight_gap | _ |
| [ ] | overnight_intraday_return | overnight_intraday_return | _ |
| [ ] | average_daily_range | average_daily_range | _ |
| [ ] | time_of_day_return_profile | time_of_day_return_profile | _ |
| [ ] | day_of_week_return_profile | day_of_week_return_profile | _ |
| [ ] | intraday_volatility_profile | intraday_volatility_profile | _ |
| [ ] | volume_by_time_profile | volume_by_time_profile | _ |
| [ ] | quartile_bands | quartile_bands | _ |
| [ ] | median_channel | median_channel | _ |
| [ ] | absolute_breadth_index | absolute_breadth_index | _ |
| [ ] | cumulative_volume_index | cumulative_volume_index | _ |
| [ ] | bullish_percent_index | bullish_percent_index | _ |
| [ ] | up_down_volume_ratio | up_down_volume_ratio | _ |
| [ ] | percent_above_moving_average | percent_above_moving_average | _ |
| [ ] | high_low_index | high_low_index | _ |
| [ ] | new_highs_new_lows | new_highs_new_lows | _ |
| [ ] | breadth_thrust | breadth_thrust | _ |
| [ ] | arms_index | arms_index | _ |
| [ ] | mc_clellan_summation_index | mc_clellan_summation_index | _ |
| [ ] | mc_clellan_oscillator | mc_clellan_oscillator | _ |
| [ ] | cup_and_handle | cup_and_handle | _ |
| [ ] | rectangle_range | rectangle_range | _ |
| [ ] | flag_pennant | flag_pennant | _ |
| [ ] | wedge_pattern | wedge_pattern | _ |
| [ ] | triangle_pattern | triangle_pattern | _ |
| [ ] | head_and_shoulders | head_and_shoulders | _ |
| [ ] | triple_top_bottom | triple_top_bottom | _ |
| [ ] | three_drives | three_drives | _ |
| [ ] | cypher_pattern | cypher_pattern | _ |
| [ ] | shark_pattern | shark_pattern | _ |
| [ ] | crab_pattern | crab_pattern | _ |
| [ ] | bat_pattern | bat_pattern | _ |
| [ ] | butterfly_pattern | butterfly_pattern | _ |
| [ ] | gartley_pattern | gartley_pattern | _ |
| [ ] | four_point_harmonic_pattern | four_point_harmonic_pattern | _ |
| [ ] | fibonacci_time_zones | fibonacci_time_zones | _ |
| [ ] | fibonacci_channel | fibonacci_channel | _ |
| [ ] | fibonacci_arcs | fibonacci_arcs | _ |
| [ ] | fibonacci_fan | fibonacci_fan | _ |
| [ ] | fibonacci_confluence | fibonacci_confluence | _ |
| [ ] | golden_pocket | golden_pocket | _ |
| [ ] | automatic_fibonacci | automatic_fibonacci | _ |
| [ ] | fibonacci_projection | fibonacci_projection | _ |
| [ ] | fibonacci_extension | fibonacci_extension | _ |
| [x] | hull_moving_average | hull_moving_average | _ |
| [x] | volume_weighted_moving_average | volume_weighted_moving_average | _ |
| [x] | zero_lag_exponential_moving_average | zero_lag_exponential_moving_average | _ |
| [x] | arnaud_legoux_moving_average | arnaud_legoux_moving_average | _ |
| [x] | true_strength_index | true_strength_index | _ |
| [x] | awesome_oscillator | awesome_oscillator | _ |
| [x] | fisher_transform | fisher_transform | _ |
| [x] | keltner_channels | keltner_channels | _ |
| [x] | donchian | donchian | _ |
| [x] | chaikin_volatility | chaikin_volatility | _ |
| [x] | ulcer_index | ulcer_index | _ |
| [x] | rolling_vwap | rolling_vwap | _ |
| [x] | force_index | force_index | _ |
| [x] | ease_of_movement | ease_of_movement | _ |
| [x] | crossover | crossover | _ |
| [x] | crossunder | crossunder | _ |
| [x] | rising | rising | _ |
| [x] | falling | falling | _ |
| [x] | higher_high | higher_high | _ |
| [x] | lower_low | lower_low | _ |
| [x] | inside_bar | inside_bar | _ |
| [x] | outside_bar | outside_bar | _ |
| [x] | gap_up | gap_up | _ |
| [x] | gap_down | gap_down | _ |
| [x] | bars_since | bars_since | _ |
| [x] | value_when | value_when | _ |
| [x] | highest_since | highest_since | _ |
| [x] | lowest_since | lowest_since | _ |
| [x] | signal_delay | signal_delay | _ |
| [x] | swing_high_low | swing_high_low | _ |
| [x] | hedge_ratio | hedge_ratio | _ |
| [x] | rolling_entropy | rolling_entropy | _ |
| [x] | rolling_autocorr | rolling_autocorr | _ |
| [x] | hurst | hurst | _ |
| [x] | fractal_dimension | fractal_dimension | _ |
| [x] | rolling_alpha | rolling_alpha | _ |
| [x] | rolling_information_ratio | rolling_information_ratio | _ |
| [x] | fair_value_gap | fair_value_gap | _ |
| [x] | break_of_structure_change_of_character | break_of_structure_change_of_character | _ |
| [x] | order_block | order_block | _ |
| [x] | liquidity | liquidity | _ |
| [x] | equal_highs_lows | equal_highs_lows | _ |
| [x] | previous_high_low | previous_high_low | _ |
| [x] | sessions | sessions | _ |
| [x] | retracements | retracements | _ |
| [x] | premium_discount | premium_discount | _ |
| [x] | supertrend | supertrend | _ |
| [x] | ichimoku | ichimoku | _ |
| [x] | squeeze | squeeze | _ |
| [x] | squeeze_pro | squeeze_pro | _ |
| [x] | schaff_trend_cycle | schaff_trend_cycle | _ |
| [x] | vortex | vortex | _ |
| [x] | know_sure_thing | know_sure_thing | _ |
| [x] | mass_index | mass_index | _ |
| [x] | detrended_price_oscillator | detrended_price_oscillator | _ |
| [x] | chaikin_money_flow | chaikin_money_flow | _ |
| [x] | kvo | kvo | _ |
| [x] | volume_price_trend | volume_price_trend | _ |
| [x] | negative_volume_index | negative_volume_index | _ |
| [x] | positive_volume_index | positive_volume_index | _ |
| [x] | mcginley | mcginley_dynamic | _ |
| [x] | vidya | vidya | _ |
| [x] | laguerre_rsi | laguerre_rsi | _ |
| [x] | rmi | rmi | _ |
| [x] | jma | jma | _ |
| [x] | ssl_channel | ssl_channel | _ |
| [x] | pmax | pmax | _ |
| [x] | td_sequential | td_sequential | _ |
| [x] | even_better_sinewave | even_better_sinewave | _ |
| [x] | fib_retracement | fib_retracement | _ |
| [x] | heikin_ashi | heikin_ashi | _ |
| [x] | anchored_vwap | anchored_vwap | _ |
| [x] | pivot_points | pivot_points | _ |
| [x] | opening_range | opening_range | _ |
| [x] | session_volume_levels | session_volume_levels | _ |
| [x] | parkinson | parkinson | _ |
| [x] | garman_klass | garman_klass | _ |
| [x] | rogers_satchell | rogers_satchell | _ |
| [x] | garman_klass_yang_zhang | garman_klass_yang_zhang | _ |
| [x] | yang_zhang | yang_zhang | _ |
| [x] | close_to_close_sigma | close_to_close_sigma | _ |
| [x] | time_series_rank | time_series_rank | _ |
| [x] | signed_power | signed_power | _ |
| [x] | decay_linear | decay_linear | _ |
| [x] | cumulative_count | cumulative_count | _ |
| [x] | exponentially_weighted_sum | exponentially_weighted_sum | _ |
| [x] | math_abs | math_abs | _ |
| [x] | math_acosh | math_acosh | _ |
| [x] | math_asinh | math_asinh | _ |
| [x] | math_atanh | math_atanh | _ |
| [x] | math_cbrt | math_cbrt | _ |
| [x] | math_cot | math_cot | _ |
| [x] | math_degrees | math_degrees | _ |
| [x] | math_log1p | math_log1p | _ |
| [x] | math_radians | math_radians | _ |
| [x] | average_daily_dollar_value | average_daily_dollar_value | _ |
| [x] | kalman_hedge_ratio | kalman_hedge_ratio | _ |
| [x] | ornstein_uhlenbeck_half_life | ornstein_uhlenbeck_half_life | _ |
| [x] | spread_zscore | spread_zscore | _ |
| [x] | cumulative_sum_control_chart | cumulative_sum_control_chart | _ |
| [x] | frac_diff | frac_diff | _ |
| [x] | amihud | amihud | _ |
| [x] | roll_spread | roll_spread | _ |

## 3. Per-function review checklist

For every function claimed done, verify ALL of:

### 3.1 Implemented enough?

- [ ] Rust persistent state (`append` O(1), `reset`, `value`)
- [ ] Optimized bulk path (`extend_slice`-style; not per-bar `append` loop)
- [ ] Python class in `taflow` with `append/extend/value/compute/reset`
- [ ] Canonical taflow name per the map above; talib alias if applicable
- [ ] Lifecycle tests (construct, append, extend, compute, reset-replay)
- [ ] Oracle parity test (TA-Lib or the pinned reference impl from the
      recommend checklist); self-oracle (state-vs-batch + chunk
      invariance) where no reference exists
- [ ] Appears in `benches/bench.py` output (auto-discovered; run it) with a
      `reports/<FN>.md` + `.json`
- [ ] Same-size causal contract: N bars in → N values out, NaN warm-up,
      no lookahead, chunk-invariant

### 3.2 Optimized? (see `plans/optimize-methods.md`)

- [ ] No per-bar heap allocation; fixed ring buffers, not VecDeque scans
- [ ] Rolling extrema via monotonic deque (single-sided where only one
      side is consumed — §3.2); never O(period) rescans (§3.3)
- [ ] Recurrences use `mul_add`; bulk loops split warm-up prologue from
      branch-free steady state (§4.5); EMA chains fused in bulk (§4.3)
- [ ] Long-stream drift considered for `sum += new - old` accumulators
      (periodic reseed policy, §6.2)
- [ ] Bench evidence: S2 append latency flat in base size; bulk ops/s not
      below TA-Lib without a noted reason

### 3.3 API and typing

- [ ] **No parameter shadows a Python builtin or keyword.** Prefix with
      underscore: `_input`, `_open`, `_min`, `_max`, `_filter`. Applies to
      Python signatures and `#[pyo3(signature = ...)]`. (`high`, `low`,
      `close`, `volume` are fine — they shadow nothing.)
- [ ] Full static type hints on every public Python signature (inputs
      `ArrayLike`/`np.ndarray`, scalars typed, return types explicit)
- [ ] Selector parameters use enums, not magic ints: `MaType` is an
      `enum.IntEnum` (exported from `taflow`), mirrored by a Rust `MaType`
      enum and converts at the boundary.

### 3.4 Docs and style

- [ ] Rust: `///` doc comments on every public item — one-line summary,
      formula/definition, warm-up rule, complexity, reference matched
- [ ] Python: docstring on every public class/function (NumPy style) with
      the same content; module docstring per file
- [ ] Multi-line formatting only — `rustfmt` and `black`-clean; never
      `def f(self,x):self._s.append(x);return self` one-liners
- [ ] **One function, one file**: Rust
      `crates/taflow-core/src/stream/<name>.rs` with a single public
      state; `mod.rs` contains only `mod`/`pub use` lines. Python
      `python/taflow/<name>.py`, one indicator per file.

## 4. Review notes and resolved parity gates (2026-08-07)

1. The seven penetration-aware patterns now carry the TA-Lib `penetration`
   parameter through the Python gateway into their Rust kernels, including
   the correct TA-Lib defaults (CDLABANDONEDBABY, CDLDARKCLOUDCOVER,
   CDLEVENINGDOJISTAR, CDLEVENINGSTAR, CDLMATHOLD, CDLMORNINGDOJISTAR,
   CDLMORNINGSTAR).
2. Pattern and regression parity are now aligned with TA-Lib at the 10k-bar
   verification size: CDLLADDERBOTTOM, CDLTRISTAR, LINEARREG_SLOPE, and
   LINEARREG_ANGLE use the reference candle predicates and ordered regression
   sums. STDDEV/VAR/CORREL/CCI also pass at this size.
4. SUM batch/state arithmetic order is now aligned: the rolling batch path
   uses the same left-to-right subtract-then-add recurrence as `RollingSum`,
   so a 9k-`extend` + 1k-`append` split is bitwise-identical to one-shot
   output.
5. Rolling skew and kurtosis now use the same online central-moment update
   and population-form conversion as the pandas oracle; both pass the 10k-bar
   verification run.

## 5. How to run the review

```bash
# build current code
source .venv/bin/activate && maturin develop --release -m crates/taflow-python/Cargo.toml
# correctness + performance evidence for changed functions
python benches/bench.py <FN...> --quick
# TA-Lib/Wickra correctness (writes verify/CORRECTNESS.md)
uv run python scripts/verification/correctness.py

# correctness-gated Python-class benchmark (writes verify/BENCHMARK.md)
uv run python scripts/verification/benchmark.py --quick
# style
cargo fmt --check && black --check python/
```

Then walk §3 for each function touched; update the relevant checklist in
`plans/` and this file's §4 as debt is fixed or found.
