use std::collections::HashMap;

// Bank text shortens words (`GROC` for `GROCERY`); a shared start this long is the same word.
const MIN_PREFIX: usize = 4;

// Unrelated names share stray letter pairs worth up to about this much; less is no likeness.
const NOISE_FLOOR: usize = 30;

/// How alike a merchant name and a bank payee text are, 0 to 100: the larger of the share of
/// the merchant's words found in the payee and the overlap of their letter pairs, or 0 when
/// that is below the noise floor. Case, punctuation, store numbers and single letters are
/// ignored.
pub fn similarity(merchant: &str, payee: &str) -> u8 {
    let merchant = words(merchant);
    let payee = words(payee);
    if merchant.is_empty() || payee.is_empty() {
        return 0;
    }
    let found = merchant
        .iter()
        .filter(|word| payee.iter().any(|other| is_same_word(word, other)))
        .count();
    let contained = found * 100 / merchant.len();
    let score = contained.max(pair_overlap(&merchant.concat(), &payee.concat()));
    if score < NOISE_FLOOR {
        return 0;
    }
    u8::try_from(score.min(100)).unwrap_or(100)
}

fn words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| word.chars().count() > 1 && !word.chars().all(|c| c.is_ascii_digit()))
        .map(str::to_owned)
        .collect()
}

fn is_same_word(one: &str, other: &str) -> bool {
    let (short, long) = if one.len() <= other.len() {
        (one, other)
    } else {
        (other, one)
    };
    short == long || (short.chars().count() >= MIN_PREFIX && long.starts_with(short))
}

// The Dice coefficient over adjacent letter pairs, as a percentage.
fn pair_overlap(one: &str, other: &str) -> usize {
    let pairs = |text: &str| {
        let letters: Vec<char> = text.chars().collect();
        let mut counts: HashMap<(char, char), usize> = HashMap::new();
        for pair in letters.windows(2) {
            if let [first, second] = pair {
                *counts.entry((*first, *second)).or_default() += 1;
            }
        }
        counts
    };
    let (one, other) = (pairs(one), pairs(other));
    let total: usize = one.values().sum::<usize>() + other.values().sum::<usize>();
    if total == 0 {
        return 0;
    }
    let shared: usize = one
        .iter()
        .map(|(pair, count)| (*count).min(other.get(pair).copied().unwrap_or(0)))
        .sum();
    2 * shared * 100 / total
}
