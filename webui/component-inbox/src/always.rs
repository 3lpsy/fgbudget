//! What "Accept always" says before it acts, on a card and on the sheet that answers many,
//! once it knows what the budget's rules already say about the payee, and what it did after.
use fgbudget_webui_model::{Skipped, skipped_words};

use crate::clash::{Clash, is_move};

fn these(more: usize) -> String {
    match more {
        0 => "this one".to_owned(),
        more => format!("this and {more} more"),
    }
}

/// The card's question: the rule it makes and what else it files now, or the rule already
/// there and what is done about it. `named` names a category by its id.
pub(crate) fn always_line(
    payee: &str,
    category: &str,
    more: usize,
    clash: &Clash,
    named: impl Fn(&str) -> String,
) -> String {
    let old = |id: &str| Some(named(id)).filter(|name| !name.is_empty());
    match clash {
        Clash::New if more == 0 => format!("Always file {payee} under {category}?"),
        Clash::New => format!("Always file {payee} under {category}, and {more} more now?"),
        Clash::Same => format!(
            "A rule already files {payee} under {category}. File {} now?",
            these(more)
        ),
        Clash::Other { category_id, .. } => {
            let old = old(category_id).unwrap_or_else(|| "another category".to_owned());
            if is_move(clash) {
                format!(
                    "A rule files {payee} under {old}. Update it to {category} and file {} now?",
                    these(more)
                )
            } else {
                format!(
                    "A rule from another app files {payee} under {old}, and only that app can change it. File {} under {category} without a rule?",
                    these(more)
                )
            }
        }
    }
}

/// The button that says yes to the card's question.
pub(crate) fn always_yes(clash: &Clash) -> &'static str {
    match clash {
        Clash::New => "Always file",
        clash if is_move(clash) => "Update rule",
        Clash::Same | Clash::Other { .. } => "File",
    }
}

/// What the sheet says before its "Accept always" when rules already decide some of its
/// payees: the rules it updates and the payees it makes no other rule for.
pub fn clash_words(clashes: &[(String, Clash)]) -> Option<String> {
    let mut moved: Vec<&str> = Vec::new();
    let mut kept: Vec<&str> = Vec::new();
    for (payee, clash) in clashes {
        let list = match clash {
            Clash::New => continue,
            clash if is_move(clash) => &mut moved,
            Clash::Same | Clash::Other { .. } => &mut kept,
        };
        if !list.contains(&payee.as_str()) {
            list.push(payee);
        }
    }
    let moved = match moved.as_slice() {
        [] => None,
        [payee] => Some(format!(
            "{payee} already has a rule for another category: Accept always updates it."
        )),
        many => Some(format!(
            "{} payees already have a rule for another category: Accept always updates those rules.",
            many.len()
        )),
    };
    let kept = match kept.as_slice() {
        [] => None,
        [payee] => Some(format!(
            "A rule already decides {payee}, so Accept always makes no other."
        )),
        many => Some(format!(
            "Rules already decide {} of these payees, so Accept always makes no others for them.",
            many.len()
        )),
    };
    let words: Vec<String> = [moved, kept].into_iter().flatten().collect();
    (!words.is_empty()).then(|| words.join(" "))
}

/// The card's toast once "always" answered, worded as the sheet's: what it filed, why any were
/// skipped, and that it lasts only when something was filed.
pub(crate) fn filed_words(
    name: &str,
    applied: u32,
    skipped: &[Skipped],
    is_lasting: bool,
) -> String {
    let mut words = format!("Filed {applied} under {name}");
    if !skipped.is_empty() {
        let why = skipped_words(skipped);
        words = format!("{words}, skipped {} ({why})", skipped.len());
    }
    if is_lasting && applied > 0 {
        words.push_str(", now and from now on");
    }
    words
}
