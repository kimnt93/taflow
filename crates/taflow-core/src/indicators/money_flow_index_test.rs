use super::money_flow_index::MoneyFlowIndex;

#[test]
fn bulk_matches_scalar_mfi() {
    let high: Vec<f64> = (0..128).map(|index| 100.0 + index as f64).collect();
    let low: Vec<f64> = high.iter().map(|value| value - 1.0).collect();
    let close: Vec<f64> = high.iter().map(|value| value - 0.5).collect();
    let volume: Vec<f64> = (0..128).map(|index| 1000.0 + index as f64).collect();
    let mut scalar = MoneyFlowIndex::new(14).unwrap();
    let expected: Vec<f64> = high
        .iter()
        .zip(&low)
        .zip(&close)
        .zip(&volume)
        .map(|(((h, l), c), v)| scalar.append(*h, *l, *c, *v).unwrap_or(f64::NAN))
        .collect();
    let mut bulk = MoneyFlowIndex::new(14).unwrap();
    let mut actual = Vec::new();
    bulk.extend_slices_into(&high, &low, &close, &volume, &mut actual)
        .unwrap();
    assert_eq!(actual.len(), expected.len());
    for (actual, expected) in actual.iter().zip(expected) {
        assert_eq!(actual.to_bits(), expected.to_bits());
    }
}

/// The flow of the window, and the index of TA-Lib 0.7.1 when it comes from a rise
/// and when it comes from a fall.
#[test]
fn the_index_is_zero_below_a_flow_of_one() {
    let below = f64::from_bits(1.0_f64.to_bits() - 1);
    let above = f64::from_bits(1.0_f64.to_bits() + 1);
    for (flow, wanted) in [
        (0.0, [0.0, 0.0]),
        (below, [0.0, 0.0]),
        (1.0, [100.0, 0.0]),
        (above, [100.0, 0.0]),
    ] {
        let got = [[1.0, 2.0, 2.0, 2.0], [2.0, 1.0, 1.0, 1.0]].map(|price| {
            let volume = [5.0, flow / price[1], 7.0, 7.0];
            let mut state = MoneyFlowIndex::new(2).unwrap();
            let ticked: Vec<_> = (0..4)
                .map(|bar| state.append(price[bar], price[bar], price[bar], volume[bar]))
                .collect();
            // The flow has left the window on the last bar.
            assert_eq!(ticked[3], Some(0.0));
            state.reset();
            let mut history = Vec::new();
            state
                .extend_slices_into(&price, &price, &price, &volume, &mut history)
                .unwrap();
            assert_eq!(history[2..], [ticked[2].unwrap(), 0.0]);
            history[2]
        });
        assert_eq!(got, wanted, "a flow of {flow}");
    }
}
