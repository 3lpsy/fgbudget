use dioxus::prelude::*;
use fgbudget_webui_model::Id;
use fgbudget_webui_provider_backend::sleep;

/// How long a finger rests on a row before the row is selected, in milliseconds.
const HOLD_MS: u32 = 500;

/// The rows selected after a press on `id`: a second press takes the row out again.
pub fn toggled(picked: &[Id], id: &str) -> Vec<Id> {
    let mut next: Vec<Id> = picked.iter().filter(|held| *held != id).cloned().collect();
    if next.len() == picked.len() {
        next.push(id.to_owned());
    }
    next
}

/// The rows selected after a press with Shift on `id`: everything `order` shows from the
/// row pressed last to this one joins what is selected.
pub fn ranged(order: &[Id], picked: &[Id], anchor: Option<&str>, id: &str) -> Vec<Id> {
    let place = |wanted: &str| order.iter().position(|held| held == wanted);
    let (Some(from), Some(to)) = (anchor.and_then(place), place(id)) else {
        return toggled(picked, id);
    };
    let mut next = picked.to_vec();
    for held in &order[from.min(to)..=from.max(to)] {
        if !next.contains(held) {
            next.push(held.clone());
        }
    }
    next
}

/// The rows of one list that are selected, for an action on all of them at once.
#[derive(Clone, Copy, PartialEq)]
pub struct Selection {
    /// `None` while a press on a row opens it; the selected rows while a press selects.
    picking: Signal<Option<Vec<Id>>>,
    /// The row pressed last, where a press with Shift starts from.
    anchor: Signal<Option<Id>>,
    /// The rows on screen in their order, which a press with Shift runs along.
    order: Signal<Vec<Id>>,
    /// Everything the list's filter matches is meant, not only the rows on screen.
    is_everything: Signal<bool>,
    /// Whether a list with a selection bar is on screen: only there can rows be selected.
    is_listed: Signal<bool>,
    /// Counts the fingers put down, so a hold that ended early selects nothing.
    press: Signal<u64>,
    /// A hold selected its row: the click that may follow the finger's lift is not a press.
    was_held: Signal<bool>,
}

/// A selection of its own, for a list that keeps one apart from the transactions'.
pub fn use_selection_here() -> Selection {
    let picking = use_signal(|| None);
    let anchor = use_signal(|| None);
    let order = use_signal(Vec::new);
    let is_everything = use_signal(|| false);
    let is_listed = use_signal(|| false);
    let press = use_signal(|| 0_u64);
    let was_held = use_signal(|| false);
    Selection {
        picking,
        anchor,
        order,
        is_everything,
        is_listed,
        press,
        was_held,
    }
}

/// The transaction lists' selection, shared by everything under `EditorProvider`.
pub fn use_selection() -> Selection {
    use_context::<Selection>()
}

pub(crate) fn use_selection_provider() -> Selection {
    let selection = use_selection_here();
    use_context_provider(|| selection)
}

impl Selection {
    pub fn is_picking(self) -> bool {
        self.picking.read().is_some()
    }

    pub fn picked(self) -> Vec<Id> {
        self.picking.read().clone().unwrap_or_default()
    }

    pub fn is_everything(self) -> bool {
        *self.is_everything.read()
    }

    /// Says whether a list with a selection bar is on screen. Leaving it ends the selecting.
    pub fn set_listed(self, is_on: bool) {
        let mut is_listed = self.is_listed;
        // At a sign-out the signals may be gone before the list that says so.
        if let Ok(mut listed) = is_listed.try_write() {
            *listed = is_on;
        }
        if !is_on {
            self.set_picking(false);
        }
    }

    pub fn set_picking(self, is_on: bool) {
        let (mut picking, mut is_everything) = (self.picking, self.is_everything);
        if let Ok(mut held) = picking.try_write() {
            *held = is_on.then(Vec::new);
        }
        if let Ok(mut everything) = is_everything.try_write() {
            *everything = false;
        }
    }

    /// Selects exactly these rows, as "all shown" does.
    pub fn pick_all(self, ids: Vec<Id>) {
        let (mut picking, mut is_everything) = (self.picking, self.is_everything);
        picking.set(Some(ids));
        is_everything.set(false);
    }

    /// Means everything the filter matches, on screen or not.
    pub fn pick_everything(self, shown: Vec<Id>) {
        let (mut picking, mut is_everything) = (self.picking, self.is_everything);
        picking.set(Some(shown));
        is_everything.set(true);
    }

    /// Tells the selection which rows are on screen, top to bottom.
    pub fn set_order(self, ids: Vec<Id>) {
        let mut order = self.order;
        if *order.peek() != ids {
            order.set(ids);
        }
    }

    /// Selects a row or takes it out; as a range, every row from the last press to this
    /// one. False while rows are not being selected: the press is the row's own.
    pub fn pick(self, id: &str, is_range: bool) -> bool {
        let (mut picking, mut was_held) = (self.picking, self.was_held);
        let (mut anchor, mut is_everything) = (self.anchor, self.is_everything);
        // The click a hold ends with belongs to the hold.
        if *was_held.peek() {
            was_held.set(false);
            return true;
        }
        let Some(held) = picking.peek().clone() else {
            return false;
        };
        let from = anchor.peek().clone();
        let next = if is_range {
            ranged(&self.order.peek(), &held, from.as_deref(), id)
        } else {
            toggled(&held, id)
        };
        picking.set(Some(next));
        anchor.set(Some(id.to_owned()));
        // One row changed by hand: no longer "everything that matches".
        is_everything.set(false);
        true
    }

    /// Starts selecting with this row: a press with Ctrl, Cmd or Shift held, or a hold.
    /// False where rows are not selected.
    pub fn start_with(self, id: &str) -> bool {
        let (mut picking, mut anchor) = (self.picking, self.anchor);
        let can_pick = *self.is_listed.peek();
        if can_pick && picking.peek().is_none() {
            picking.set(Some(vec![id.to_owned()]));
            anchor.set(Some(id.to_owned()));
        }
        can_pick
    }

    /// A finger came down on a row: resting there selects it and starts the selecting.
    pub fn touch(self, id: Id) {
        let (mut press, mut was_held) = (self.press, self.was_held);
        was_held.set(false);
        let count = *press.peek() + 1;
        press.set(count);
        if !*self.is_listed.peek() || self.picking.peek().is_some() {
            return;
        }
        spawn(async move {
            sleep(HOLD_MS).await;
            if *press.peek() == count && self.start_with(&id) {
                was_held.set(true);
            }
        });
    }

    /// The finger left, or the touch became a scroll: no hold.
    pub fn lift(self) {
        let mut press = self.press;
        let count = *press.peek() + 1;
        press.set(count);
    }
}
