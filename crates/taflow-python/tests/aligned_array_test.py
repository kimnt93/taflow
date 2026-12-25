"""A misaligned array, such as a field of a packed record, is a valid input."""

from __future__ import annotations

import numpy as np
import pytest

from taflow import AnchoredVolumeWeightedAveragePrice, SimpleMovingAverage
from taflow.metrics import EffectiveNumberOfBets, SharpeRatio

VALUES = 100.0 + np.sin(np.arange(64.0))


def misaligned(values: np.ndarray) -> np.ndarray:
    """Return the same values, stored one byte after an aligned address."""
    raw = np.empty(values.nbytes + 1, dtype=np.uint8)
    view = raw[1:].view(values.dtype).reshape(values.shape)
    view[...] = values
    assert not view.flags.aligned
    return view


def test_an_indicator_reads_a_misaligned_series():
    expected = SimpleMovingAverage(5).extend(VALUES).compute()
    actual = SimpleMovingAverage(5).extend(misaligned(VALUES)).compute()
    np.testing.assert_array_equal(actual, expected)


@pytest.mark.parametrize("position", range(4))
def test_one_misaligned_series_among_aligned_ones(position):
    anchor = np.arange(VALUES.size) % 16 == 0
    inputs = [VALUES + 1.0, VALUES - 1.0, VALUES, VALUES * 10.0, anchor]
    expected = AnchoredVolumeWeightedAveragePrice().extend(*inputs).compute()
    inputs[position] = misaligned(inputs[position])
    actual = AnchoredVolumeWeightedAveragePrice().extend(*inputs).compute()
    np.testing.assert_array_equal(actual, expected)


def test_a_metric_reads_a_misaligned_series():
    returns = VALUES / 1000.0 - 0.1
    expected = SharpeRatio().from_returns(returns).value
    assert SharpeRatio().from_returns(misaligned(returns)).value == expected


def test_a_metric_reads_a_misaligned_matrix():
    weights = np.array([0.5, 0.3, 0.2])
    covariance = np.diag([0.04, 0.09, 0.01]) + 0.001
    aligned, moved = EffectiveNumberOfBets(), EffectiveNumberOfBets()
    aligned.from_weights_and_covariance(weights, covariance)
    moved.from_weights_and_covariance(weights, misaligned(covariance))
    assert moved.value == aligned.value
