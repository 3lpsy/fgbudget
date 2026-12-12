use crate::{Leg, Refusal};

/// Which two rows a merge of `kept` and `absorbed` really joins.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pairing {
    /// Both are in one account.
    AsGiven,
    /// `kept` is a transfer into the other row's account: its other half there, by this id,
    /// is the row that absorbs.
    HalfOfKept(String),
    /// `absorbed` is a transfer into the kept row's account: its other half there is absorbed.
    HalfOfAbsorbed(String),
}

fn account(leg: &Leg) -> Option<&str> {
    leg.row.account.as_deref()
}

fn half_in<'a>(leg: &'a Leg, wanted: Option<&str>) -> Option<&'a str> {
    let half = leg.other_half.as_ref().filter(|_| leg.is_transfer())?;
    (half.account.as_deref() == wanted && !half.is_child).then_some(half.id.as_str())
}

/// Rows in different accounts are one transaction only as the two sides' duplicates of one
/// transfer: one of them is a transfer whose other half lies in the other's account, and the
/// merge is made there, in one account. Anything else across accounts is refused.
pub fn pairing(kept: &Leg, absorbed: &Leg) -> Result<Pairing, Refusal> {
    if account(kept) == account(absorbed) {
        return Ok(Pairing::AsGiven);
    }
    if let Some(half) = half_in(absorbed, account(kept)) {
        return Ok(Pairing::HalfOfAbsorbed(half.to_owned()));
    }
    if let Some(half) = half_in(kept, account(absorbed)) {
        return Ok(Pairing::HalfOfKept(half.to_owned()));
    }
    Err(Refusal::DifferentAccounts)
}

#[cfg(test)]
mod tests {
    use super::{Pairing, pairing};
    use crate::Refusal;
    use crate::support::{bank, leg, transfer};

    #[test]
    fn rows_in_different_accounts_merge_only_as_one_transfers_two_sides() {
        let moved = transfer("t", -5000, 20_260_301, "savings");
        let mut arrived = leg(bank("s", 5000, 20_260_302));
        arrived.row.account = Some("savings".to_owned());
        assert_eq!(
            pairing(&moved, &arrived),
            Ok(Pairing::HalfOfKept("t-half".to_owned()))
        );
        assert_eq!(
            pairing(&arrived, &moved),
            Ok(Pairing::HalfOfAbsorbed("t-half".to_owned()))
        );
        let same = leg(bank("c", -5000, 20_260_302));
        assert_eq!(pairing(&moved, &same), Ok(Pairing::AsGiven));
        // Two unlinked rows in two accounts, and a transfer into a third, are not one row.
        assert_eq!(pairing(&same, &arrived), Err(Refusal::DifferentAccounts));
        let mut third = leg(bank("x", 5000, 20_260_302));
        third.row.account = Some("brokerage".to_owned());
        assert_eq!(pairing(&moved, &third), Err(Refusal::DifferentAccounts));
    }
}
