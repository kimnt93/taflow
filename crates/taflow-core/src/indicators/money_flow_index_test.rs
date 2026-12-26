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

/// A flow at a price below zero is below zero too, and stays on the side of its move.
/// The numbers are those of TA-Lib 0.7.1.
#[test]
fn a_negative_price_keeps_the_side_of_its_flow() {
    let falls = [-1.0, -2.0, -3.0];
    assert_eq!(on_every_way(&falls, &[10.0; 3], 2)[2], 0.0);
    let price = [1.0, -2.0, 3.0, -1.0, -3.0, 2.0, -1.5, -2.5, 4.0, 5.0];
    let volume = [10.0, 8.0, 4.0, 6.0, 2.0, 16.0, 8.0, 4.0, 2.0, 2.0];
    let wanted = [
        (
            2,
            vec![0.0, 200.0, 0.0, 1600.0 / 13.0, 160.0, 0.0, 0.0, 100.0],
        ),
        (3, vec![0.0, 0.0, 160.0, 1600.0 / 7.0, 320.0, 0.0, 225.0]),
    ];
    for (period, wanted) in wanted {
        let history = on_every_way(&price, &volume, period);
        assert!(history[..period].iter().all(|value| value.is_nan()));
        for (got, wanted) in history[period..].iter().zip(&wanted) {
            assert!((got - wanted).abs() < 1e-10, "period {period}: {history:?}");
        }
    }
}

/// A price below zero changes the order of the arithmetic, until a reset.
#[test]
fn a_reset_forgets_a_price_below_zero() {
    let price = [1.0, 3.0, 2.0, 5.0, 4.0, 7.0, 6.0, 9.0];
    let volume = [1.0, 7.0, 3.0, 6.0, 9.0, 5.0, 8.0, 2.0];
    let run = |state: &mut MoneyFlowIndex| {
        let mut bulk = Vec::new();
        state
            .extend_slices_into(&price, &price, &price, &volume, &mut bulk)
            .unwrap();
        bulk.iter().map(|value| value.to_bits()).collect::<Vec<_>>()
    };
    let mut used = MoneyFlowIndex::new(2).unwrap();
    used.append(1.0, 1.0, 1.0, 1.0);
    used.append(-2.0, -2.0, -2.0, 1.0);
    used.reset();
    assert_eq!(run(&mut used), run(&mut MoneyFlowIndex::new(2).unwrap()));
}

/// The history on every split into two chunks and bar by bar, which must agree.
fn on_every_way(price: &[f64], volume: &[f64], period: usize) -> Vec<f64> {
    let mut state = MoneyFlowIndex::new(period).unwrap();
    let bits = |values: &[f64]| values.iter().map(|v| v.to_bits()).collect::<Vec<_>>();
    let ticked: Vec<f64> = price
        .iter()
        .zip(volume)
        .map(|(&price, &volume)| state.append(price, price, price, volume))
        .map(|value| value.unwrap_or(f64::NAN))
        .collect();
    for cut in 0..=price.len() {
        state.reset();
        let mut history = Vec::new();
        for part in [0..cut, cut..price.len()] {
            let (price, volume) = (&price[part.clone()], &volume[part]);
            state
                .extend_slices_into(price, price, price, volume, &mut history)
                .unwrap();
        }
        assert_eq!(bits(&history), bits(&ticked), "a cut at {cut}");
    }
    ticked
}
