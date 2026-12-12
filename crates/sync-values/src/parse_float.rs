/// JavaScript's `parseFloat`: skip leading white space, read the longest decimal literal the
/// text starts with and ignore the rest. No literal is NaN.
pub(crate) fn js_parse_float(text: &str) -> f64 {
    let text = text.trim_start_matches(is_js_white_space);
    let bytes = text.as_bytes();
    let signed = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
    if text[signed..].starts_with("Infinity") {
        return if bytes.first() == Some(&b'-') {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        };
    }
    let whole_end = skip_digits(bytes, signed);
    let mut end = whole_end;
    let mut has_digits = whole_end > signed;
    if bytes.get(whole_end) == Some(&b'.') {
        let fraction_end = skip_digits(bytes, whole_end + 1);
        has_digits |= fraction_end > whole_end + 1;
        // "1." is a literal, a lone "." is not.
        if has_digits {
            end = fraction_end;
        }
    }
    if !has_digits {
        return f64::NAN;
    }
    // An exponent counts only with at least one digit: "1e" and "1e+" are 1.
    if matches!(bytes.get(end), Some(b'e' | b'E')) {
        let sign_end = end + 1 + usize::from(matches!(bytes.get(end + 1), Some(b'+' | b'-')));
        let exponent_end = skip_digits(bytes, sign_end);
        if exponent_end > sign_end {
            end = exponent_end;
        }
    }
    // Rust rounds a decimal literal to the nearest double, as JavaScript does.
    text[..end].parse().unwrap_or(f64::NAN)
}

fn skip_digits(bytes: &[u8], from: usize) -> usize {
    let digits = bytes.get(from..).unwrap_or_default();
    from + digits
        .iter()
        .take_while(|byte| byte.is_ascii_digit())
        .count()
}

// ECMAScript's WhiteSpace and LineTerminator. Not `char::is_whitespace`: that has U+0085 and
// lacks U+FEFF.
fn is_js_white_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202f}'
                | '\u{205f}'
                | '\u{3000}'
                | '\u{feff}'
    )
}
