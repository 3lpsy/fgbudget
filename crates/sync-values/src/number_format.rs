use crate::ValueError;

/// JavaScript's `String(number)` for a finite double, by ECMAScript's `Number::toString`:
/// the shortest digits that read back as the same double, laid out by the decimal exponent.
pub(crate) fn js_number_to_string(number: f64) -> Result<String, ValueError> {
    if !number.is_finite() {
        return Err(ValueError::NonFinite);
    }
    // Both zeros print as "0".
    if number == 0.0 {
        return Ok("0".to_owned());
    }
    let sign = if number < 0.0 { "-" } else { "" };
    // Rust's exponent form already holds the shortest round-trip digits: "1.5e-7", "1e21".
    let scientific = format!("{:e}", number.abs());
    let (mantissa, exponent) = scientific
        .split_once('e')
        .ok_or(ValueError::Unformattable)?;
    let exponent: i32 = exponent.parse().map_err(|_| ValueError::Unformattable)?;
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    if digits.is_empty() || !digits.bytes().all(|digit| digit.is_ascii_digit()) {
        return Err(ValueError::Unformattable);
    }
    Ok(format!("{sign}{}", layout(&digits, exponent)))
}

// `point` is the spec's n: the value is 0.digits times ten to the n.
fn layout(digits: &str, exponent: i32) -> String {
    let count = digits.len() as i32;
    let point = exponent + 1;
    if (count..=21).contains(&point) {
        format!("{digits}{}", zeros(point - count))
    } else if (1..=21).contains(&point) {
        let (whole, fraction) = digits.split_at(point as usize);
        format!("{whole}.{fraction}")
    } else if (-5..=0).contains(&point) {
        format!("0.{}{digits}", zeros(-point))
    } else {
        let sign = if exponent < 0 { '-' } else { '+' };
        let (first, rest) = digits.split_at(1);
        let fraction = if rest.is_empty() {
            String::new()
        } else {
            format!(".{rest}")
        };
        format!("{first}{fraction}e{sign}{}", exponent.abs())
    }
}

fn zeros(count: i32) -> String {
    "0".repeat(count.max(0) as usize)
}
