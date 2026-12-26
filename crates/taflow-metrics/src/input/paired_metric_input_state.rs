use super::{MetricInputKind, MetricInputState, NanPolicy};
use crate::{MetricError, MetricResult};

/// Two aligned input converters with transactional pairwise missing handling.
#[derive(Debug, Clone)]
pub struct PairedMetricInputState {
    primary: MetricInputState,
    benchmark: MetricInputState,
    len: usize,
}

impl PairedMetricInputState {
    /// Construct paired converters without selecting their semantic domain.
    pub fn unbound(nan_policy: NanPolicy) -> Self {
        Self {
            primary: MetricInputState::unbound(nan_policy),
            benchmark: MetricInputState::unbound(nan_policy),
            len: 0,
        }
    }

    /// Bind both aligned streams to matching semantic domains.
    pub fn bind(
        &mut self,
        primary_kind: MetricInputKind,
        benchmark_kind: MetricInputKind,
    ) -> MetricResult<()> {
        if !primary_kind.discriminant_matches(benchmark_kind) {
            return Err(MetricError::InputDomainMismatch {
                primary: primary_kind.domain(),
                benchmark: benchmark_kind.domain(),
            });
        }
        let mut primary = self.primary.clone();
        primary.bind(primary_kind)?;
        self.benchmark.bind(benchmark_kind)?;
        self.primary = primary;
        Ok(())
    }

    /// Construct paired converters whose semantic domains match.
    pub fn new(
        primary_kind: MetricInputKind,
        benchmark_kind: MetricInputKind,
        nan_policy: NanPolicy,
    ) -> MetricResult<Self> {
        if !primary_kind.discriminant_matches(benchmark_kind) {
            return Err(MetricError::InputDomainMismatch {
                primary: primary_kind.domain(),
                benchmark: benchmark_kind.domain(),
            });
        }
        Ok(Self {
            primary: MetricInputState::new(primary_kind, nan_policy)?,
            benchmark: MetricInputState::new(benchmark_kind, nan_policy)?,
            len: 0,
        })
    }

    /// Append one aligned pair without partially mutating either converter.
    pub fn append(&mut self, primary: f64, benchmark: f64) -> MetricResult<Option<(f64, f64)>> {
        if !self.primary.is_bound() || !self.benchmark.is_bound() {
            return Err(MetricError::InvalidParameter {
                name: "input_kind",
                value: "unbound".to_owned(),
                reason: "call a semantic from_* method before append or extend",
            });
        }
        if primary.is_nan() || benchmark.is_nan() {
            if self.primary.nan_policy() == NanPolicy::Raise {
                let rejected = if primary.is_nan() { primary } else { benchmark };
                // A temporary converter gives the same domain-specific diagnostic
                // while preserving both live converter states.
                let mut probe = if primary.is_nan() {
                    self.primary.clone()
                } else {
                    self.benchmark.clone()
                };
                return probe.append(rejected).map(|_| None);
            }
            self.primary.skip_missing_pair();
            self.benchmark.skip_missing_pair();
            return Ok(None);
        }

        // Validate both sides before either converter mutates. This preserves
        // pair transactionality without cloning two converter states per row.
        self.primary.validate_next(primary)?;
        self.benchmark.validate_next(benchmark)?;
        self.append_validated(primary, benchmark)
    }

    /// Convert a pair without a missing side that both sides accept.
    fn append_validated(
        &mut self,
        primary: f64,
        benchmark: f64,
    ) -> MetricResult<Option<(f64, f64)>> {
        let primary_value = self.primary.append_validated(primary);
        let benchmark_value = self.benchmark.append_validated(benchmark);
        let pair = match (primary_value, benchmark_value) {
            (Some(primary), Some(benchmark)) => Some((primary, benchmark)),
            (None, None) => None,
            _ => {
                return Err(MetricError::InputDomainMismatch {
                    primary: self.primary.kind().domain(),
                    benchmark: self.benchmark.kind().domain(),
                });
            }
        };
        if pair.is_some() {
            self.len += 1;
        }
        Ok(pair)
    }

    /// Append equal-length slices and invoke `consume` for each usable pair.
    ///
    /// Both slices are checked first: when a pair is refused, nothing has
    /// changed and `consume` was not called.
    pub fn extend_slices(
        &mut self,
        primary: &[f64],
        benchmark: &[f64],
        mut consume: impl FnMut(f64, f64),
    ) -> MetricResult<()> {
        self.check(primary, benchmark)?;
        for (&primary, &benchmark) in primary.iter().zip(benchmark) {
            if primary.is_nan() || benchmark.is_nan() {
                self.primary.skip_missing_pair();
                self.benchmark.skip_missing_pair();
            } else if let Some((primary, benchmark)) = self.append_validated(primary, benchmark)? {
                consume(primary, benchmark);
            }
        }
        Ok(())
    }

    /// Return the error that appending these pairs one by one would end with,
    /// without a change of the state.
    pub(crate) fn check(&self, primary: &[f64], benchmark: &[f64]) -> MetricResult<()> {
        if primary.len() != benchmark.len() {
            return Err(MetricError::LengthMismatch {
                expected: primary.len(),
                got: benchmark.len(),
            });
        }
        // A pair that misses one side moves neither, so with a NaN the running
        // capital of a side is not the one that this side alone would have.
        let is_pnl = matches!(self.primary.kind(), MetricInputKind::PeriodPnl { .. });
        let in_step = !is_pnl || !primary.iter().chain(benchmark).any(|value| value.is_nan());
        if in_step
            && self.primary.surely_accepts(primary)
            && self.benchmark.surely_accepts(benchmark)
        {
            return Ok(());
        }
        let mut probe = self.clone();
        for (&primary, &benchmark) in primary.iter().zip(benchmark) {
            probe.append(primary, benchmark)?;
        }
        Ok(())
    }

    /// The converter of the first side.
    pub(crate) fn primary(&self) -> &MetricInputState {
        &self.primary
    }

    /// The converter of the second side.
    pub(crate) fn benchmark(&self) -> &MetricInputState {
        &self.benchmark
    }

    /// Restore both converters to their configured fresh states.
    pub fn reset(&mut self) {
        self.primary.reset();
        self.benchmark.reset();
        self.len = 0;
    }

    /// Return the number of usable aligned pairs emitted.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Return whether no usable aligned pairs have been emitted.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}
