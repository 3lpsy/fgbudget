/// Splits a group's charges into amount bands, as positions into `magnitudes`. A band reaches
/// `percent` above its lowest amount; each band lists its positions in ascending order.
pub(crate) fn split(magnitudes: &[i64], percent: i64) -> Vec<Vec<usize>> {
    let mut order: Vec<usize> = (0..magnitudes.len()).collect();
    order.sort_by_key(|&at| (magnitudes[at], at));

    let mut bands: Vec<Vec<usize>> = Vec::new();
    let mut ceiling = 0_i64;
    for at in order {
        let magnitude = magnitudes[at];
        if bands.is_empty() || magnitude > ceiling {
            ceiling = magnitude.saturating_add(share(magnitude, percent));
            bands.push(Vec::new());
        }
        if let Some(band) = bands.last_mut() {
            band.push(at);
        }
    }
    for band in &mut bands {
        band.sort_unstable();
    }
    bands
}

/// `percent` of `magnitude`, split so the product cannot overflow.
fn share(magnitude: i64, percent: i64) -> i64 {
    (magnitude / 100)
        .saturating_mul(percent)
        .saturating_add(magnitude % 100 * percent / 100)
}
