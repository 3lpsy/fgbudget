/// What is left of `total` after `parts`: zero when a split is complete. `None` on overflow.
pub fn remainder(total: i64, parts: &[i64]) -> Option<i64> {
    parts
        .iter()
        .try_fold(0_i64, |sum, part| sum.checked_add(*part))
        .and_then(|sum| total.checked_sub(sum))
}

/// A split may be saved only when its parts sum to the total exactly.
pub fn is_balanced(total: i64, parts: &[i64]) -> bool {
    remainder(total, parts) == Some(0)
}

/// Shares `extra` (shipping, tax) across lines in proportion to `weights`, to the cent. The
/// shares always sum to `extra`: leftover cents go to the largest fractions first, earlier
/// lines winning ties. With no weight to go by, the first line takes it all.
pub fn spread(extra: i64, weights: &[i64]) -> Vec<i64> {
    let total: i128 = weights
        .iter()
        .map(|weight| i128::from(weight.unsigned_abs()))
        .sum();
    if weights.is_empty() {
        return Vec::new();
    }
    if total == 0 {
        let mut shares = vec![0; weights.len()];
        shares[0] = extra;
        return shares;
    }
    let magnitude = i128::from(extra.unsigned_abs());
    let mut shares: Vec<i128> = Vec::with_capacity(weights.len());
    let mut fractions: Vec<(i128, usize)> = Vec::with_capacity(weights.len());
    for (index, weight) in weights.iter().enumerate() {
        let scaled = magnitude * i128::from(weight.unsigned_abs());
        shares.push(scaled / total);
        fractions.push((scaled % total, index));
    }
    let mut left = magnitude - shares.iter().sum::<i128>();
    fractions.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    for (_, index) in fractions {
        if left == 0 {
            break;
        }
        shares[index] += 1;
        left -= 1;
    }
    let sign = if extra < 0 { -1 } else { 1 };
    shares
        .into_iter()
        .map(|share| sign * i64::try_from(share).unwrap_or(i64::MAX))
        .collect()
}
