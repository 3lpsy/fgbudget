use num_bigint::BigInt;
use num_integer::Integer;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Averages {
    pub weekly: i64,
    pub monthly: i64,
    pub yearly: i64,
}

/// An annual amount in fractional minor units. A range retains its half-cent midpoint.
#[derive(Clone, Copy)]
pub struct Rate {
    numerator: i128,
    denominator: u64,
}

impl Rate {
    pub fn new(low: i64, high: i64, cycles: u16, every: u32) -> Option<Self> {
        if every == 0 || cycles == 0 || low > high || (low < 0 && high > 0) {
            return None;
        }
        Some(Self {
            numerator: (i128::from(low) + i128::from(high)) * i128::from(cycles),
            denominator: 2 * u64::from(every),
        })
    }

    pub fn is_expense(self) -> bool {
        self.numerator < 0
    }

    pub fn averages(self) -> Option<Averages> {
        let mut sum = Sum::default();
        sum.add(self);
        sum.averages()
    }
}

/// A sum of annual fractions. Different custom intervals need not have a common native-width denominator.
pub struct Sum {
    numerator: BigInt,
    denominator: BigInt,
}

impl Default for Sum {
    fn default() -> Self {
        Self {
            numerator: 0.into(),
            denominator: 1.into(),
        }
    }
}

impl Sum {
    pub fn add(&mut self, rate: Rate) {
        let other = BigInt::from(rate.denominator);
        let divisor = self.denominator.gcd(&other);
        let multiplier = other / &divisor;
        self.numerator =
            &self.numerator * &multiplier + (&self.denominator / divisor) * rate.numerator;
        self.denominator *= multiplier;
    }

    pub fn averages(&self) -> Option<Averages> {
        let rounded = |periods: u8| {
            let divisor = &self.denominator * periods;
            let magnitude =
                (self.numerator.magnitude() + divisor.magnitude() / 2u8) / divisor.magnitude();
            i64::try_from(BigInt::from_biguint(self.numerator.sign(), magnitude)).ok()
        };
        Some(Averages {
            weekly: rounded(52)?,
            monthly: rounded(12)?,
            yearly: rounded(1)?,
        })
    }
}
