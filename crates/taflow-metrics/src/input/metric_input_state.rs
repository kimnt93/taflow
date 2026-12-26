use crate::{MetricError, MetricResult};

/// Missing-value behavior applied before a converter mutates its state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NanPolicy {
    /// Ignore NaNs without advancing conversion or observation state.
    Omit,
    /// Reject the first NaN without advancing conversion state.
    Raise,
}

impl TryFrom<&str> for NanPolicy {
    type Error = MetricError;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        match value {
            "omit" => Ok(Self::Omit),
            "raise" => Ok(Self::Raise),
            _ => Err(MetricError::InvalidParameter {
                name: "nan_policy",
                value: value.to_owned(),
                reason: "expected 'omit' or 'raise'",
            }),
        }
    }
}

/// Semantic domain selected by a metric instance input method.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MetricInputKind {
    /// Decimal simple returns, where `0.01` means one percent.
    Returns,
    /// Logarithmic returns converted with `expm1`.
    LogReturns,
    /// Strictly positive equity, NAV, or adjusted price levels.
    Equity,
    /// Period P&L converted causally to returns from the supplied capital.
    PeriodPnl { initial_capital: f64 },
    /// Raw period P&L for P&L-native metrics.
    RawPnl,
    /// Realized P&L for closed trades.
    Trades,
}

impl MetricInputKind {
    pub(crate) fn domain(self) -> &'static str {
        match self {
            Self::Returns => "return",
            Self::LogReturns => "log-return",
            Self::Equity => "equity",
            Self::PeriodPnl { .. } => "period-P&L",
            Self::RawPnl => "raw-P&L",
            Self::Trades => "trade",
        }
    }

    pub(crate) fn discriminant_matches(self, other: Self) -> bool {
        std::mem::discriminant(&self) == std::mem::discriminant(&other)
    }
}

/// Persistent input converter shared by canonical metric classes.
///
/// `append` returns a normalized simple return for return, log-return, equity,
/// and return-based period-P&L modes. Raw-P&L and trade modes return the input
/// unchanged. `None` means an omitted NaN or the first accepted equity level.
#[derive(Debug, Clone)]
pub struct MetricInputState {
    kind: MetricInputKind,
    bound: bool,
    nan_policy: NanPolicy,
    previous_equity: Option<f64>,
    current_pnl_equity: Option<f64>,
    /// Sum of the running capital before the first and after each period P&L.
    pnl_equity_sum: f64,
    /// A P&L other than zero was seen.
    pnl_moved: bool,
    /// A P&L had digits below the last place of the running capital.
    pnl_is_finer: bool,
    /// The growths that lie within the error of every bar so far: of a P&L by
    /// its own digits, and of a level or of a P&L between two levels.
    common: [[f64; 2]; 2],
    len: usize,
    position: usize,
}

/// The lowest and the highest growth before the first return.
const ANY_GROWTH: [f64; 2] = [f64::NEG_INFINITY, f64::INFINITY];
/// Levels from `1 / SAFE_LEVEL` to `SAFE_LEVEL` have a finite ratio.
const SAFE_LEVEL: f64 = 1.0e150;
/// Every log return up to this one has a finite simple return.
const SAFE_LOG_RETURN: f64 = 709.0;
/// A capital that lost more than this factor makes the limit of a variance no larger.
const LARGEST_CAPITAL_FALL: f64 = 1.0e8;

/// Whether a P&L has a digit below the last place of this capital, the smaller
/// one of those before and after it.
///
/// The difference of two levels has none, also when it is rounded. Adding it to
/// the capital does not tell: that may round when the capital grows.
#[inline]
fn has_finer_digits(pnl: f64, capital: f64) -> bool {
    const EXPONENT: u64 = f64::INFINITY.to_bits();
    // A power of two with the last place of the capital.
    let power = f64::from_bits(capital.to_bits() & EXPONENT);
    let size = pnl.abs();
    size < power && (power + size) - power != size
}

/// A quicker test that a P&L without a NaN keeps the capital a safe level.
///
/// It takes blocks, so that the compiler can add many values at a time: within
/// a block the capital falls at most by the largest loss on every bar. Adding
/// in this order rounds otherwise than one by one. Both ways are wrong by at
/// most half an epsilon of the largest capital for each addition, and `wrong`
/// adds up twice as much.
#[allow(
    clippy::chunks_exact_to_as_chunks,
    reason = "as_chunks needs Rust 1.88, and 1.87 is the lowest version"
)]
fn stays_a_safe_capital(mut capital: f64, pnl: &[f64]) -> bool {
    const BLOCK: usize = 16;
    const LANES: usize = 4;
    let mut wrong = 0.0;
    pnl.chunks(BLOCK).all(|block| {
        let (mut least, mut most, mut sum) = ([0.0; LANES], [0.0; LANES], [0.0; LANES]);
        let mut lanes = block.chunks_exact(LANES);
        let mut add = |lane: usize, value: f64| {
            least[lane] = if value < least[lane] {
                value
            } else {
                least[lane]
            };
            most[lane] = if value > most[lane] {
                value
            } else {
                most[lane]
            };
            sum[lane] += value;
        };
        for values in &mut lanes {
            (0..LANES).for_each(|lane| add(lane, values[lane]));
        }
        lanes.remainder().iter().for_each(|&value| add(0, value));

        let bars = BLOCK as f64;
        let highest = capital + bars * most.into_iter().fold(0.0, f64::max);
        let lowest = capital + bars * least.into_iter().fold(0.0, f64::min);
        wrong += 2.0 * bars * f64::EPSILON * highest;
        capital += sum.into_iter().sum::<f64>();
        // False for a NaN as well, which the sum would keep.
        (lowest > 1.0 / SAFE_LEVEL + wrong) & (highest <= SAFE_LEVEL) & !capital.is_nan()
    })
}

impl MetricInputState {
    /// Construct and validate an input converter.
    pub fn new(kind: MetricInputKind, nan_policy: NanPolicy) -> MetricResult<Self> {
        let current_pnl_equity = match kind {
            MetricInputKind::PeriodPnl { initial_capital }
                if !initial_capital.is_finite() || initial_capital <= 0.0 =>
            {
                return Err(MetricError::InvalidParameter {
                    name: "initial_capital",
                    value: initial_capital.to_string(),
                    reason: "must be finite and greater than zero",
                });
            }
            MetricInputKind::PeriodPnl { initial_capital } => Some(initial_capital),
            _ => None,
        };

        Ok(Self {
            kind,
            bound: true,
            nan_policy,
            previous_equity: None,
            current_pnl_equity,
            pnl_equity_sum: current_pnl_equity.unwrap_or(0.0),
            pnl_moved: false,
            pnl_is_finer: false,
            common: [ANY_GROWTH; 2],
            len: 0,
            position: 0,
        })
    }

    /// Construct a converter whose semantic domain will be selected by the
    /// first `from_*` lifecycle call.
    pub fn unbound(nan_policy: NanPolicy) -> Self {
        Self {
            kind: MetricInputKind::Returns,
            bound: false,
            nan_policy,
            previous_equity: None,
            current_pnl_equity: None,
            pnl_equity_sum: 0.0,
            pnl_moved: false,
            pnl_is_finer: false,
            common: [ANY_GROWTH; 2],
            len: 0,
            position: 0,
        }
    }

    /// Select a semantic input domain without changing metric observations.
    /// Re-selecting the same domain is allowed so repeated `from_*` calls can
    /// extend one stream; changing domains after selection is rejected.
    pub fn bind(&mut self, kind: MetricInputKind) -> MetricResult<()> {
        if self.bound {
            if self.kind == kind {
                return Ok(());
            }
            return Err(MetricError::InvalidParameter {
                name: "input_kind",
                value: format!("{kind:?}"),
                reason: "input domain is already selected for this metric",
            });
        }

        let validated = Self::new(kind, self.nan_policy)?;
        self.kind = validated.kind;
        self.bound = true;
        self.current_pnl_equity = validated.current_pnl_equity;
        self.pnl_equity_sum = validated.pnl_equity_sum;
        Ok(())
    }

    /// Append one value and return its normalized observation when usable.
    pub fn append(&mut self, value: f64) -> MetricResult<Option<f64>> {
        self.check_value(value)?;
        if value.is_nan() {
            self.position += 1;
            return Ok(None);
        }
        Ok(self.append_validated(value))
    }

    /// Return the error of `append` with this value, without a change.
    pub(crate) fn check_value(&self, value: f64) -> MetricResult<()> {
        self.ensure_bound()?;
        self.validate_next(value)
    }

    /// Whether both take the same input. Where they are in it and what a P&L
    /// has added up so far only matter for an error and for a result.
    pub(crate) fn takes_the_same(&self, other: &Self) -> bool {
        self.bound == other.bound
            && self.kind == other.kind
            && self.nan_policy == other.nan_policy
            && self.previous_equity == other.previous_equity
            && self.current_pnl_equity == other.current_pnl_equity
    }

    /// Validate the next value without changing converter state.
    pub(crate) fn validate_next(&self, value: f64) -> MetricResult<()> {
        let position = self.position;
        if value.is_nan() {
            return if self.nan_policy == NanPolicy::Raise {
                Err(self.invalid(value, position, "NaN is forbidden by nan_policy='raise'"))
            } else {
                Ok(())
            };
        }
        if !value.is_finite() {
            return Err(self.invalid(value, position, "infinite values are not supported"));
        }
        if self.kind == MetricInputKind::Returns && value < -1.0 {
            return Err(self.invalid(
                value,
                position,
                "simple returns must be greater than or equal to -1",
            ));
        }
        match self.kind {
            MetricInputKind::LogReturns if !value.exp_m1().is_finite() => Err(self.invalid(
                value,
                position,
                "conversion with expm1 must produce a finite simple return",
            )),
            MetricInputKind::Equity if value <= 0.0 => {
                Err(self.invalid(value, position, "equity must be greater than zero"))
            }
            MetricInputKind::Equity => {
                if let Some(previous) = self.previous_equity {
                    if !(value / previous - 1.0).is_finite() {
                        return Err(self.invalid(
                            value,
                            position,
                            "level conversion must produce a finite simple return",
                        ));
                    }
                }
                Ok(())
            }
            MetricInputKind::PeriodPnl { .. } => {
                let equity = self
                    .current_pnl_equity
                    .expect("validated period-P&L mode owns equity state");
                if equity == 0.0 {
                    return Err(self.invalid(
                        value,
                        position,
                        "P&L cannot continue after equity reaches zero",
                    ));
                }
                let next_equity = equity + value;
                if !next_equity.is_finite() || next_equity < 0.0 {
                    return Err(self.invalid(
                        value,
                        position,
                        "P&L must leave finite non-negative equity",
                    ));
                }
                if !(value / equity).is_finite() {
                    return Err(self.invalid(
                        value,
                        position,
                        "P&L conversion must produce a finite simple return",
                    ));
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    /// Convert a finite, non-missing value already accepted by `validate_next`.
    pub(crate) fn append_validated(&mut self, value: f64) -> Option<f64> {
        let normalized = match self.kind {
            MetricInputKind::Returns | MetricInputKind::RawPnl | MetricInputKind::Trades => {
                Some(value)
            }
            MetricInputKind::LogReturns => Some(value.exp_m1()),
            MetricInputKind::Equity => self.next_equity_return(value),
            MetricInputKind::PeriodPnl { .. } => self.next_pnl_return(value),
        };
        self.position += 1;
        self.len += usize::from(normalized.is_some());
        normalized
    }

    fn next_equity_return(&mut self, level: f64) -> Option<f64> {
        let previous = self.previous_equity.replace(level)?;
        let simple_return = level / previous - 1.0;
        if Self::is_left(self.common[1]) {
            let [_, error] = Self::errors(simple_return, 0.0);
            Self::narrow(&mut self.common[1], simple_return, error);
        }
        Some(simple_return)
    }

    fn next_pnl_return(&mut self, pnl: f64) -> Option<f64> {
        let equity = self
            .current_pnl_equity
            .expect("validated period-P&L mode owns equity state");
        let simple_return = pnl / equity;
        // The second error is the larger one, so its growths are the last to go.
        if Self::is_left(self.common[1]) {
            // What the capital has added up is its error before this P&L.
            let fall = self.pnl_equity_sum / equity;
            self.common = Self::narrowed(self.common, simple_return, fall);
        }
        let next_equity = equity + pnl;
        self.current_pnl_equity = Some(next_equity);
        self.pnl_equity_sum += next_equity;
        self.pnl_moved |= pnl != 0.0;
        self.pnl_is_finer = self.pnl_is_finer || has_finer_digits(pnl, equity.min(next_equity));
        Some(simple_return)
    }

    /// `narrow` for both errors of a P&L. Apart, as it would slow down the loop
    /// over a P&L that moves, which needs it on its first bars only.
    #[cold]
    #[inline(never)]
    fn narrowed(mut common: [[f64; 2]; 2], simple_return: f64, fall: f64) -> [[f64; 2]; 2] {
        for (common, error) in common.iter_mut().zip(Self::errors(simple_return, fall)) {
            Self::narrow(common, simple_return, error);
        }
        common
    }

    /// Whether any growth lies between the lowest and the highest one. Once
    /// there is none, no later bar brings one back.
    #[inline]
    pub(crate) fn is_left([lowest, highest]: [f64; 2]) -> bool {
        lowest <= highest
    }

    /// Leave of the growths `common` those that lie within `error` of `value`.
    #[inline]
    pub(crate) fn narrow(common: &mut [f64; 2], value: f64, error: f64) {
        let (low, high) = (value - error, value + error);
        if low > common[0] {
            common[0] = low;
        }
        if high < common[1] {
            common[1] = high;
        }
    }

    /// Convert a chronological slice and invoke `consume` for every usable
    /// observation.
    ///
    /// The whole slice is checked first: when a value is refused, nothing has
    /// changed and `consume` was not called. An error of `consume` itself ends
    /// the call after the observation that it was given.
    pub fn extend(
        &mut self,
        values: &[f64],
        consume: impl FnMut(f64) -> MetricResult<()>,
    ) -> MetricResult<()> {
        self.ensure_bound()?;
        self.check(values)?;
        // One loop for each kind, so that not every value asks for the kind.
        match self.kind {
            MetricInputKind::Returns | MetricInputKind::RawPnl | MetricInputKind::Trades => {
                self.convert_all(values, consume, |_, value| Some(value))
            }
            MetricInputKind::LogReturns => {
                self.convert_all(values, consume, |_, value| Some(value.exp_m1()))
            }
            MetricInputKind::Equity => self.convert_all(values, consume, Self::next_equity_return),
            MetricInputKind::PeriodPnl { .. } => {
                self.convert_all(values, consume, Self::next_pnl_return)
            }
        }
    }

    /// `extend` for the metrics that take an empty slice without a domain too.
    pub(crate) fn feed(
        &mut self,
        values: &[f64],
        consume: impl FnMut(f64) -> MetricResult<()>,
    ) -> MetricResult<()> {
        if values.is_empty() {
            return Ok(());
        }
        self.extend(values, consume)
    }

    /// Convert values that `check` accepted.
    fn convert_all(
        &mut self,
        values: &[f64],
        mut consume: impl FnMut(f64) -> MetricResult<()>,
        convert: impl Fn(&mut Self, f64) -> Option<f64>,
    ) -> MetricResult<()> {
        for &value in values {
            self.position += 1;
            if value.is_nan() {
                continue;
            }
            if let Some(observation) = convert(self, value) {
                self.len += 1;
                consume(observation)?;
            }
        }
        Ok(())
    }

    /// Return the error that appending these values one by one would end with,
    /// without a change of the state.
    pub(crate) fn check(&self, values: &[f64]) -> MetricResult<()> {
        if self.surely_accepts(values) {
            return Ok(());
        }
        // The converter has a fixed size, so the copy is cheap.
        let mut probe = self.clone();
        for &value in values {
            probe.append(value)?;
        }
        Ok(())
    }

    /// A quick test of a whole slice. `false` only means that each value needs
    /// a look, such as a ratio of levels that could overflow.
    pub(super) fn surely_accepts(&self, values: &[f64]) -> bool {
        if values.is_empty() {
            return true;
        }
        let safe_levels = 1.0 / SAFE_LEVEL..=SAFE_LEVEL;
        let accepted = match self.kind {
            MetricInputKind::Returns => -1.0..=f64::MAX,
            MetricInputKind::RawPnl | MetricInputKind::Trades => f64::MIN..=f64::MAX,
            MetricInputKind::LogReturns => f64::MIN..=SAFE_LOG_RETURN,
            MetricInputKind::Equity => {
                if self
                    .previous_equity
                    .is_some_and(|previous| !safe_levels.contains(&previous))
                {
                    return false;
                }
                safe_levels
            }
            MetricInputKind::PeriodPnl { .. } => return self.surely_accepts_pnl(values),
        };
        let (least, most) = (*accepted.start(), *accepted.end());
        // Counting has no branch, so the compiler can test many at a time. A
        // NaN is neither below nor above.
        let refused = if self.nan_policy == NanPolicy::Omit {
            let outside = |value: &&f64| (**value < least) | (**value > most);
            values.iter().filter(outside).count()
        } else {
            let inside = |value: &f64| (*value >= least) & (*value <= most);
            values.iter().filter(|value| !inside(value)).count()
        };
        self.bound && refused == 0
    }

    /// The same for period P&L: the running capital stays a safe level.
    fn surely_accepts_pnl(&self, pnl: &[f64]) -> bool {
        let capital = self.current_pnl_equity.unwrap_or(0.0);
        if self.bound && stays_a_safe_capital(capital, pnl) {
            return true;
        }
        let omits_nan = self.nan_policy == NanPolicy::Omit;
        let mut capital = capital;
        let mut accepted = self.bound;
        for &value in pnl {
            let missing = value.is_nan();
            let value = if missing { 0.0 } else { value };
            accepted &= (!missing | omits_nan)
                & (1.0 / SAFE_LEVEL..=SAFE_LEVEL).contains(&capital)
                & (value <= SAFE_LEVEL);
            capital += value;
        }
        accepted & (capital >= 0.0)
    }

    /// Whether a variance of simple returns, each less `subtracted`, is only
    /// what the conversion to returns has rounded. `mean` is their mean.
    ///
    /// Then one growth lies within the error of every bar. The variance alone
    /// does not tell: a real move on one of `n` still bars has a deviation of
    /// only the move divided by the root of `n`.
    pub(crate) fn is_rounding(&self, variance: f64, mean: f64, subtracted: f64) -> bool {
        if !Self::is_left(self.common[self.error_in_use()]) {
            return false;
        }
        let conversion = self.rounding(mean + subtracted);
        // The subtraction rounds once more.
        let rounding = conversion + f64::EPSILON * subtracted.abs();
        conversion > 0.0 && variance < rounding * rounding
    }

    /// The error that a simple return of this size would have on the next bar,
    /// or zero for returns as the caller gave them.
    pub(crate) fn rounding(&self, simple_return: f64) -> f64 {
        let fall = match self.kind {
            MetricInputKind::Equity => 0.0,
            MetricInputKind::PeriodPnl { .. } => {
                let capital = self.current_pnl_equity.unwrap_or(0.0);
                (self.pnl_equity_sum / capital).min(LARGEST_CAPITAL_FALL)
            }
            _ => return 0.0,
        };
        Self::errors(simple_return, fall)[self.error_in_use()]
    }

    /// Which of the two `errors` counts, now that all P&L so far are known.
    pub(crate) fn error_in_use(&self) -> usize {
        let is_pnl = matches!(self.kind, MetricInputKind::PeriodPnl { .. });
        usize::from(!is_pnl || self.pnl_moved && !self.pnl_is_finer)
    }

    /// The largest error of the simple return of one bar: of a P&L by its own
    /// digits, and of a level or of a P&L between two levels.
    ///
    /// Equity: the return is `level / previous - 1`. Both levels are right to
    /// their last place and the quotient is rounded once more, so the quotient
    /// is wrong by up to three epsilon of itself, however small the return is:
    /// four, to have a margin.
    ///
    /// Period P&L: the return is `P&L / capital`, so its error is relative to
    /// the return. Each addition rounds the capital by an epsilon of what it was
    /// then, and `fall`, the sum of these capitals over the one of this bar, adds
    /// these up. A P&L that is the difference of two levels has their error as
    /// well. It is told by its digits: none is below the last place of the
    /// capital. Any P&L with such digits gets this bound, so a constant P&L of 1
    /// on a capital of 1e9 has no spread, although its returns do fall by 1e-18
    /// on each bar. The first P&L of a growth of 1e-9 on that capital is exactly 1
    /// as well, so only a later bar can tell which error it has.
    ///
    /// Each has two more epsilon of the return, for the last operation on it
    /// and for the mean. Equal log returns have equal simple returns, so their
    /// conversion adds no spread.
    #[inline]
    pub(crate) fn errors(simple_return: f64, fall: f64) -> [f64; 2] {
        let size = simple_return.abs();
        let capital = size * fall;
        let levels = (4.0 * (1.0 + simple_return)).max(capital);
        [capital, levels].map(|wrong| f64::EPSILON * (wrong + 2.0 * size))
    }

    /// Restore fresh converter behavior while preserving mode and configuration.
    pub fn reset(&mut self) {
        self.previous_equity = None;
        self.current_pnl_equity = match self.kind {
            MetricInputKind::PeriodPnl { initial_capital } => Some(initial_capital),
            _ => None,
        };
        self.pnl_equity_sum = self.current_pnl_equity.unwrap_or(0.0);
        self.pnl_moved = false;
        self.pnl_is_finer = false;
        self.common = [ANY_GROWTH; 2];
        self.len = 0;
        self.position = 0;
    }

    /// Return the number of usable normalized observations emitted.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Return whether no usable observations have been emitted.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Return the configured semantic input domain.
    pub fn kind(&self) -> MetricInputKind {
        self.kind
    }

    /// Return whether a semantic `from_*` lifecycle call selected the domain.
    pub fn is_bound(&self) -> bool {
        self.bound
    }

    /// Return the configured missing-value policy.
    pub fn nan_policy(&self) -> NanPolicy {
        self.nan_policy
    }

    pub(crate) fn skip_missing_pair(&mut self) {
        self.position += 1;
    }

    fn invalid(&self, value: f64, position: usize, reason: &'static str) -> MetricError {
        MetricError::InvalidObservation {
            domain: self.kind.domain(),
            position,
            value: value.to_string(),
            reason,
        }
    }

    fn ensure_bound(&self) -> MetricResult<()> {
        if self.bound {
            Ok(())
        } else {
            Err(MetricError::InvalidParameter {
                name: "input_kind",
                value: "unbound".to_owned(),
                reason: "call a semantic from_* method before append or extend",
            })
        }
    }
}

/// Add the standard return-domain ingestion lifecycle to a metric whose input
/// converter is stored in an `input` field and whose numerical bulk path is
/// its inherent `extend` method.
#[macro_export]
macro_rules! impl_return_metric_lifecycle {
    // For all these macros: select the domain and extend. When the values are
    // refused, the domain is as open as before. The converter that is kept for
    // that has a fixed size; `extend` leaves everything else as it was. One that
    // feeds itself value by value has taken what came before the bad value, and
    // its converter counts that.
    (@select $metric:ident, ($($kind:expr),+ $(,)?), ($($values:expr),+)) => {{
        let before = $metric.input.clone();
        $metric.input.bind($($kind),+)?;
        if let Err(error) = $metric.extend($($values),+) {
            if $metric.input.len() == before.len() {
                $metric.input = before;
            }
            return Err(::core::convert::From::from(error));
        }
        Ok($metric)
    }};
    ($state:ty) => {
        impl $state {
            pub fn from_returns(&mut self, values: &[f64]) -> $crate::MetricResult<&mut Self> {
                $crate::impl_return_metric_lifecycle!(@select self, ($crate::MetricInputKind::Returns), (values))
            }

            pub fn from_log_returns(&mut self, values: &[f64]) -> $crate::MetricResult<&mut Self> {
                $crate::impl_return_metric_lifecycle!(@select self, ($crate::MetricInputKind::LogReturns), (values))
            }

            pub fn from_equity(&mut self, values: &[f64]) -> $crate::MetricResult<&mut Self> {
                $crate::impl_return_metric_lifecycle!(@select self, ($crate::MetricInputKind::Equity), (values))
            }

            pub fn from_pnl(
                &mut self,
                values: &[f64],
                initial_capital: f64,
            ) -> $crate::MetricResult<&mut Self> {
                $crate::impl_return_metric_lifecycle!(@select self, ($crate::MetricInputKind::PeriodPnl { initial_capital }), (values))
            }
        }
    };
}

/// Add raw observation ingestion for metrics that accept returns, period P&L,
/// and closed-trade P&L without capital conversion.
#[macro_export]
macro_rules! impl_observation_metric_lifecycle {
    ($state:ty) => {
        impl $state {
            pub fn from_returns(&mut self, values: &[f64]) -> $crate::MetricResult<&mut Self> {
                $crate::impl_return_metric_lifecycle!(@select self, ($crate::MetricInputKind::Returns), (values))
            }

            pub fn from_pnl(&mut self, values: &[f64]) -> $crate::MetricResult<&mut Self> {
                $crate::impl_return_metric_lifecycle!(@select self, ($crate::MetricInputKind::RawPnl), (values))
            }

            pub fn from_trades(&mut self, values: &[f64]) -> $crate::MetricResult<&mut Self> {
                $crate::impl_return_metric_lifecycle!(@select self, ($crate::MetricInputKind::Trades), (values))
            }
        }
    };
}

/// Add raw P&L and closed-trade ingestion for monetary observation metrics.
#[macro_export]
macro_rules! impl_pnl_trade_metric_lifecycle {
    ($state:ty) => {
        impl $state {
            pub fn from_pnl(&mut self, values: &[f64]) -> $crate::MetricResult<&mut Self> {
                $crate::impl_return_metric_lifecycle!(@select self, ($crate::MetricInputKind::RawPnl), (values))
            }

            pub fn from_trades(&mut self, values: &[f64]) -> $crate::MetricResult<&mut Self> {
                $crate::impl_return_metric_lifecycle!(@select self, ($crate::MetricInputKind::Trades), (values))
            }
        }
    };
}

/// Add return and closed-trade ingestion for metrics defined on either scale.
#[macro_export]
macro_rules! impl_return_trade_metric_lifecycle {
    ($state:ty) => {
        impl $state {
            pub fn from_returns(&mut self, values: &[f64]) -> $crate::MetricResult<&mut Self> {
                $crate::impl_return_metric_lifecycle!(@select self, ($crate::MetricInputKind::Returns), (values))
            }

            pub fn from_trades(&mut self, values: &[f64]) -> $crate::MetricResult<&mut Self> {
                $crate::impl_return_metric_lifecycle!(@select self, ($crate::MetricInputKind::Trades), (values))
            }
        }
    };
}

#[macro_export]
macro_rules! impl_returns_only_metric_lifecycle {
    ($state:ty) => {
        impl $state {
            pub fn from_returns(&mut self, values: &[f64]) -> $crate::MetricResult<&mut Self> {
                $crate::impl_return_metric_lifecycle!(@select self, ($crate::MetricInputKind::Returns), (values))
            }
        }
    };
}

#[macro_export]
macro_rules! impl_trades_only_metric_lifecycle {
    ($state:ty) => {
        impl $state {
            pub fn from_trades(&mut self, values: &[f64]) -> $crate::MetricResult<&mut Self> {
                $crate::impl_return_metric_lifecycle!(@select self, ($crate::MetricInputKind::Trades), (values))
            }
        }
    };
}

#[macro_export]
macro_rules! impl_paired_return_metric_lifecycle {
    ($state:ty) => {
        impl $state {
            pub fn from_returns(
                &mut self,
                primary: &[f64],
                benchmark: &[f64],
            ) -> $crate::MetricResult<&mut Self> {
                $crate::impl_return_metric_lifecycle!(
                    @select
                    self,
                    (
                    $crate::MetricInputKind::Returns,
                    $crate::MetricInputKind::Returns,
                    ),
                    (primary, benchmark)
                )
            }
            pub fn from_log_returns(
                &mut self,
                primary: &[f64],
                benchmark: &[f64],
            ) -> $crate::MetricResult<&mut Self> {
                $crate::impl_return_metric_lifecycle!(
                    @select
                    self,
                    (
                    $crate::MetricInputKind::LogReturns,
                    $crate::MetricInputKind::LogReturns,
                    ),
                    (primary, benchmark)
                )
            }
            pub fn from_equity(
                &mut self,
                primary: &[f64],
                benchmark: &[f64],
            ) -> $crate::MetricResult<&mut Self> {
                $crate::impl_return_metric_lifecycle!(
                    @select
                    self,
                    (
                    $crate::MetricInputKind::Equity,
                    $crate::MetricInputKind::Equity,
                    ),
                    (primary, benchmark)
                )
            }
            pub fn from_pnl(
                &mut self,
                primary: &[f64],
                benchmark: &[f64],
                initial_capital: f64,
                benchmark_initial_capital: f64,
            ) -> $crate::MetricResult<&mut Self> {
                $crate::impl_return_metric_lifecycle!(
                    @select
                    self,
                    (
                    $crate::MetricInputKind::PeriodPnl { initial_capital },
                    $crate::MetricInputKind::PeriodPnl {
                        initial_capital: benchmark_initial_capital,
                    },
                    ),
                    (primary, benchmark)
                )
            }
        }
    };
}
